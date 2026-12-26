//! Build settings shared by discovery, compilation and native artifact exchange.
use crate::{
    Selection, bridge, native,
    tools::{self, Tools},
};
use anyhow::{Result, ensure};
use clap::Args;
use serde::Serialize;
use std::{path::PathBuf, process::Command};

#[derive(Args)]
pub(crate) struct Build {
    #[command(flatten)]
    selection: Selection,
    /// Compile a host-only development JAR with the dev profile.
    #[arg(long, conflicts_with_all = ["native", "target", "from_dir", "profile"])]
    debug: bool,
    /// Restrict the release to this host and optimize for its CPU.
    #[arg(long, conflicts_with_all = ["target", "from_dir"])]
    native: bool,
    /// Build one portable platform, e.g. windows-x86_64.
    #[arg(long, conflicts_with = "from_dir", value_parser = platform)]
    target: Option<String>,
    /// Assemble matching libraries exported by cargo fabric native.
    #[arg(long)]
    from_dir: Option<PathBuf>,
    #[command(flatten)]
    compiler: Compiler,
}

#[derive(Args, Clone, Debug, Default, Serialize)]
pub(crate) struct Compiler {
    /// Use an existing Cargo profile instead of the optimized release defaults.
    #[arg(long, value_parser = profile)]
    pub profile: Option<String>,
    /// Preserve full native debug information, including in release builds.
    #[arg(long)]
    pub debuginfo: bool,
    /// Repeatable rustc codegen option, e.g. --rustc-arg=-Ccodegen-units=2.
    #[arg(long = "rustc-arg", value_parser = rustc_option, allow_hyphen_values = true)]
    pub args: Vec<String>,
}

pub(crate) fn platform(input: &str) -> Result<String, String> {
    let name = match input {
        "x86_64-unknown-linux-gnu" => "linux-x86_64",
        "x86_64-pc-windows-gnullvm" | "x86_64-pc-windows-gnu" | "x86_64-pc-windows-msvc" => {
            "windows-x86_64"
        }
        "x86_64-apple-darwin" => "macos-x86_64",
        "aarch64-apple-darwin" => "macos-aarch64",
        other if native::PLATFORMS.contains(&other) => other,
        _ => return Err(format!("expected one of {:?}", native::PLATFORMS)),
    };
    Ok(name.into())
}

fn profile(input: &str) -> Result<String, String> {
    if !input.is_empty()
        && !input.starts_with('-')
        && input
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
    {
        Ok(input.to_owned())
    } else {
        Err("expected a Cargo profile name".into())
    }
}

fn rustc_option(input: &str) -> Result<String, String> {
    // Do not allow the final crate to change its ABI, replace Cargo's output
    // path, turn off warnings or bring host-specific CPU features into a JAR.
    if let Some((name, value)) = input.strip_prefix("-C").and_then(|s| s.split_once('='))
        && !value.is_empty()
        && !value.contains(['\x1f', '\n', '\r'])
        && matches!(
            name,
            "opt-level"
                | "codegen-units"
                | "force-frame-pointers"
                | "debug-assertions"
                | "overflow-checks"
                | "debuginfo"
                | "dwarf-version"
                | "force-unwind-tables"
                | "symbol-mangling-version"
                | "no-vectorize-loops"
                | "no-vectorize-slp"
                | "remark"
        )
    {
        return Ok(input.to_owned());
    }
    Err("expected a supported -Cname=value option affecting optimization or diagnostics".into())
}

/// Effective profile and target mode, separate from optional CLI overrides.
/// Never infer these from a file name or the presence of debug information.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub(crate) struct Compilation {
    profile: String,
    native_cpu: bool,
}

impl Compiler {
    pub fn compilation(&self, release: bool, native_cpu: bool) -> Compilation {
        let fallback = if release { "release" } else { "dev" };
        Compilation {
            profile: self.profile.as_deref().unwrap_or(fallback).to_owned(),
            native_cpu,
        }
    }
}

impl Compilation {
    pub fn configure(&self, cmd: &mut Command, compiler: &Compiler) {
        let name = &self.profile;
        let key = format!(
            "CARGO_PROFILE_{}",
            name.to_ascii_uppercase().replace('-', "_")
        );
        cmd.args(["--profile", name])
            .env(format!("{key}_PANIC"), "unwind");
        if name == "release" {
            cmd.env("CARGO_PROFILE_RELEASE_OPT_LEVEL", "3")
                .env("CARGO_PROFILE_RELEASE_LTO", "fat")
                .env("CARGO_PROFILE_RELEASE_CODEGEN_UNITS", "1")
                .env("CARGO_PROFILE_RELEASE_STRIP", "debuginfo");
        }
        if compiler.debuginfo || compiler.args.iter().any(|s| s.starts_with("-Cdebuginfo=")) {
            cmd.env(format!("{key}_STRIP"), "none");
            if compiler.debuginfo {
                cmd.env(format!("{key}_DEBUG"), "2");
            }
        }
    }
}

impl Build {
    pub fn execute(self, tools: &Tools) -> Result<()> {
        let mut project = self.selection.project()?;
        project.compiler = self.compiler;
        let host = tools::platform();
        let native = self.debug || self.native;
        let platforms = if native {
            vec![host.as_str()]
        } else if let Some(target) = self.target.as_deref() {
            vec![target]
        } else {
            native::PLATFORMS.to_vec()
        };
        let mut libraries = Vec::with_capacity(platforms.len());
        for platform in platforms {
            libraries.push(if let Some(dir) = &self.from_dir {
                project.import(platform, dir)?
            } else {
                project.build(tools, platform, !self.debug, native)?
            });
        }
        let mut suffix = if self.debug {
            "-dev".into()
        } else if native {
            "-native".into()
        } else {
            self.target.map(|p| format!("-{p}")).unwrap_or_default()
        };
        if let Some(profile) = &project.compiler.profile {
            suffix.push_str(&format!("-{profile}"));
        }
        if project.compiler.debuginfo && !self.debug {
            suffix.push_str("-debuginfo");
        }
        ensure!(!libraries.is_empty(), "no supported targets specified");
        bridge::package(tools, &project, &libraries, &suffix)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use crate::{Action, Cli};
    use clap::{CommandFactory, Parser};

    #[test]
    fn receipts_describe_the_profile_used_by_cargo_even_with_debug_symbols() {
        use super::Compiler;
        use std::process::Command;
        for (release, native_cpu, profile, expected) in [
            (false, true, None, "dev"),
            (true, true, None, "release"),
            (true, false, None, "release"),
            (true, false, Some("bench-local"), "bench-local"),
        ] {
            let compiler = Compiler {
                profile: profile.map(str::to_owned),
                debuginfo: true,
                ..Compiler::default()
            };
            let compilation = compiler.compilation(release, native_cpu);
            let mut cmd = Command::new("cargo");
            compilation.configure(&mut cmd, &compiler);
            assert_eq!(cmd.get_args().collect::<Vec<_>>(), ["--profile", expected]);
            assert_eq!(
                serde_json::to_value(compilation).unwrap(),
                serde_json::json!({"profile":expected, "native_cpu":native_cpu})
            );
        }
    }

    #[test]
    fn build_and_package_share_the_same_portable_defaults() {
        Cli::command().debug_assert();
        for command in ["package", "build"] {
            let Action::Build(build) = Cli::try_parse_from(["fabric", command]).unwrap().action
            else {
                panic!()
            };
            assert!(!build.debug && !build.native && build.target.is_none());
            assert!(build.compiler.profile.is_none());
        }
    }

    #[test]
    fn debug_is_host_only_and_dangerous_overrides_are_rejected() {
        for value in [
            "--target=linux-x86_64",
            "--native",
            "--from-dir=artifacts",
            "--profile=dev",
        ] {
            assert!(Cli::try_parse_from(["fabric", "build", "--debug", value]).is_err());
        }
        for arg in [
            "-Cpanic=abort",
            "-Ctarget-cpu=native",
            "--crate-type=bin",
            "-Awarnings",
            "-Clinker=cc",
        ] {
            assert!(Cli::try_parse_from(["fabric", "build", "--rustc-arg", arg]).is_err());
        }
        assert!(
            Cli::try_parse_from([
                "fabric",
                "build",
                "--target=x86_64-apple-darwin",
                "--debuginfo",
                "--rustc-arg=-Ccodegen-units=2",
                "--rustc-arg",
                "-Cforce-frame-pointers=yes"
            ])
            .is_ok()
        );
    }
}
