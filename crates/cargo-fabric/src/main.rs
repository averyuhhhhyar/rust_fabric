//! Cargo subcommand for building Fabric mods.
#![forbid(unsafe_code)]
mod bridge;
mod build;
mod coverage;
mod file_lock;
mod hooks;
#[cfg(test)]
mod jvm_tests;
mod launcher;
mod loom;
mod native;
mod publication;
mod scaffold;
#[cfg(test)]
mod static_tests;
mod tools;
#[cfg(test)]
mod usage_tests;

use anyhow::Result;
use clap::{Args, Parser, Subcommand, ValueEnum};
use std::{env, path::PathBuf};
use tools::Tools;

#[derive(Clone, Copy, ValueEnum)]
enum ToolPath {
    JavaHome,
    GradleHome,
    GameRunner,
}

#[derive(Parser)]
#[command(
    name = "cargo fabric",
    version,
    about = "Build Rust mods for Minecraft Fabric"
)]
struct Cli {
    /// Use previously cached toolchains and dependencies.
    #[arg(long, global = true)]
    offline: bool,
    #[command(subcommand)]
    action: Action,
}

#[derive(Args)]
struct Setup {
    /// Override Cargo's package name inferred from the directory.
    #[arg(long)]
    name: Option<String>,
    /// Path to the Rust Fabric library crate.
    #[arg(long)]
    fabric_path: Option<PathBuf>,
}

#[derive(Args)]
struct Selection {
    #[arg(short = 'p', long)]
    package: Option<String>,
    #[arg(long)]
    manifest_path: Option<PathBuf>,
    /// Forward comma-separated Cargo features to discovery, build and tests.
    #[arg(long, short = 'F', value_delimiter = ',')]
    features: Vec<String>,
    #[arg(long)]
    no_default_features: bool,
    /// Retain the entire validated Fabric API for dynamic usage.
    #[arg(long)]
    full_api: bool,
}

impl Selection {
    fn project(&self, offline: bool) -> Result<native::Project> {
        let mut project = native::Project::resolve(
            self.package.as_deref(),
            self.manifest_path.as_deref(),
            offline,
        )?;
        project.features.clone_from(&self.features);
        project.no_default_features = self.no_default_features;
        project.full_api |= self.full_api;
        Ok(project)
    }
}

#[derive(Subcommand)]
enum Action {
    /// Initialize a Rust Fabric mod here, including the agent skill.
    Init {
        #[arg(default_value = ".")]
        path: PathBuf,
        #[command(flatten)]
        setup: Setup,
    },
    /// Create a new mod directory with the same setup as init.
    New {
        path: PathBuf,
        #[command(flatten)]
        setup: Setup,
    },
    /// Install the cargo-fabric agent skill without changing the crate.
    Skill {
        #[arg(default_value = ".")]
        path: PathBuf,
        /// Replace an edited skill with the built-in version.
        #[arg(long)]
        force: bool,
    },
    /// Inspect shared downloads or clean interrupted operations. Always offline.
    Cache {
        #[command(subcommand)]
        action: tools::CacheAction,
    },
    /// Provision and check the managed Java and cross-build tools.
    Doctor {
        /// Provision one tool and print its directory for a build script.
        #[arg(long, value_enum)]
        print: Option<ToolPath>,
        /// Print a verified, platform-separated development classpath from a lock file.
        #[arg(
            long,
            value_name = "LOCK.json",
            requires = "group",
            conflicts_with = "print"
        )]
        classpath: Option<PathBuf>,
        /// Select one dependency group, resolving only its pinned closure.
        #[arg(long, requires = "classpath")]
        group: Option<String>,
    },
    /// Search validated event signatures, game types and helpers, even offline.
    Api {
        /// Scan public static methods instead of the event projection.
        #[arg(long)]
        statics: bool,
        /// Filter by Rust name, Java name, module or callback argument.
        #[arg(default_value = "")]
        query: String,
        /// Include Java descriptors and binding keys in machine-readable output.
        #[arg(long)]
        json: bool,
    },
    /// Inspect native static translations, event bindings or the public Fabric API.
    Coverage {
        /// Compare generated registrations with the pinned Fabric API bundle.
        #[arg(long)]
        events: bool,
        /// List public Fabric declarations and their direct generated Rust bindings.
        #[arg(long, conflicts_with = "events")]
        fabric: bool,
        /// Show Fabric members without an indexed Rust operation, listener or binding.
        #[arg(long, requires = "fabric", conflicts_with = "events")]
        gaps: bool,
        /// Emit individual fields and methods, including missing bindings.
        #[arg(long)]
        json: bool,
    },
    /// Generate or verify the Rust API against Loom's sources and bytecode.
    Generate {
        #[arg(long)]
        check: bool,
        #[arg(long)]
        output: Option<PathBuf>,
    },
    /// Export the selected Rust server data through Fabric to a fresh directory.
    Datagen {
        #[command(flatten)]
        selection: Selection,
        /// Reuse a host-compatible mod JAR instead of building for the host.
        #[arg(long)]
        jar: Option<PathBuf>,
    },
    /// Launch the mod in an isolated Minecraft instance.
    Run {
        #[arg(value_parser = ["client","server"])]
        side: String,
        #[command(flatten)]
        selection: Selection,
    },
    /// Test Rust, native loading and optional Fabric GameTests.
    #[command(after_help = "Set RUST_FABRIC_TEST_ROOT to an absolute GameTest directory.")]
    Test {
        #[command(flatten)]
        selection: Selection,
        /// Exercise the universal release JAR.
        #[arg(long, conflicts_with = "jar")]
        production: bool,
        /// Exercise an existing JAR from the selected mod.
        #[arg(long)]
        jar: Option<PathBuf>,
        #[arg(long)]
        client: bool,
        /// Require this renderer and keep its test settings isolated.
        #[arg(long, requires = "client", value_parser = ["vulkan", "opengl"])]
        renderer: Option<String>,
        #[arg(long)]
        server: bool,
    },
    /// Build a universal optimized JAR, or use --debug for host-only development.
    #[command(visible_alias = "package")]
    Build(build::Build),
    /// Export one portable release library for later assembly.
    Native {
        #[command(flatten)]
        selection: Selection,
        #[command(flatten)]
        compiler: build::Compiler,
        /// Choose a platform, defaulting to the current host.
        #[arg(long, value_parser = build::platform)]
        target: Option<String>,
        #[arg(long)]
        out: PathBuf,
    },
}

fn main() -> Result<()> {
    let mut argv: Vec<_> = env::args_os().collect();
    if argv.get(1).is_some_and(|arg| arg == "fabric") {
        argv.remove(1);
    }
    let cli = Cli::parse_from(&argv);
    if let Some(runner) = launcher::command(&cli.action, &argv[1..])? {
        return launcher::run(runner);
    }
    match cli.action {
        Action::Skill { path, force } => scaffold::skill(&path, force),
        Action::Init { path, setup } => scaffold::init(
            &path,
            setup.name.as_deref(),
            setup.fabric_path.as_deref(),
            false,
            cli.offline,
        ),
        Action::New { path, setup } => scaffold::init(
            &path,
            setup.name.as_deref(),
            setup.fabric_path.as_deref(),
            true,
            cli.offline,
        ),
        Action::Coverage {
            events,
            fabric,
            json,
            gaps,
        } => {
            let tools = Tools::new(cli.offline)?;
            if fabric {
                coverage::fabric::members::report(&tools, json, gaps)
            } else if events {
                coverage::fabric::report(&tools, json)
            } else {
                coverage::report(&tools, None, json)
            }
        }
        Action::Api {
            query,
            json,
            statics,
        } => {
            if statics {
                return coverage::report(&Tools::new(cli.offline)?, Some(&query), json);
            }
            let entries = fabric_codegen::lookup(&query)?;
            let mut out = std::io::stdout().lock();
            use std::io::Write;
            if json {
                serde_json::to_writer_pretty(&mut out, &entries)?;
                writeln!(out)?;
            } else if entries.is_empty() {
                writeln!(out, "No Fabric bindings match {query:?}")?;
            } else {
                for entry in entries {
                    if let Some(policy) = entry.behavior {
                        writeln!(out, "{}  [{policy:?}]", entry.rust)?;
                    } else {
                        writeln!(out, "{}", entry.rust)?;
                    }
                }
            }
            Ok(())
        }
        Action::Generate { check, output } => {
            loom::generate(&Tools::new(cli.offline)?, check, output)
        }
        Action::Datagen { selection, jar } => {
            let tools = Tools::new(cli.offline)?;
            let project = selection.project(cli.offline)?;
            let jar = match jar {
                Some(jar) => jar.canonicalize()?,
                None => {
                    let lib = project.build(&tools, &tools::platform(), false, true)?;
                    bridge::package(&tools, &project, &[lib], "-dev")?
                }
            };
            let verified = bridge::verify(&tools, &project, &jar)?;
            let output = loom::datagen::generate(&tools, &project, &verified)?;
            verified.close()?;
            println!("Generated server data in {}", output.display());
            Ok(())
        }
        Action::Run { selection, side } => {
            let tools = Tools::new(cli.offline)?;
            let project = selection.project(cli.offline)?;
            let lib = project.build(&tools, &tools::platform(), false, true)?;
            let jar = bridge::package(&tools, &project, &[lib], "-dev")?;
            loom::launch(&tools, &project, &jar, &side, false, None)
        }
        Action::Test {
            selection,
            production,
            jar,
            client,
            renderer,
            server,
        } => {
            let tools = Tools::new(cli.offline)?;
            let project = selection.project(cli.offline)?;
            coverage::run_tests(&tools, &project)?;
            let jar = match jar {
                Some(jar) => jar.canonicalize()?,
                None if production => {
                    let libs = native::PLATFORMS
                        .into_iter()
                        .map(|p| project.build(&tools, p, true, false))
                        .collect::<Result<Vec<_>>>()?;
                    bridge::package(&tools, &project, &libs, "")?
                }
                None => {
                    let lib = project.build(&tools, &tools::platform(), false, true)?;
                    bridge::package(&tools, &project, &[lib], "-dev")?
                }
            };
            let verified = bridge::verify(&tools, &project, &jar)?;
            let jar = verified.path();
            if client {
                loom::launch(&tools, &project, jar, "client", true, renderer.as_deref())?;
            }
            if server {
                loom::launch(&tools, &project, jar, "server", true, None)?;
            }
            verified.close()
        }
        Action::Build(args) => args.execute(&Tools::new(cli.offline)?),
        Action::Native {
            selection,
            compiler,
            target,
            out,
        } => {
            let mut project = selection.project(cli.offline)?;
            project.compiler = compiler;
            let target = target.unwrap_or_else(tools::platform);
            let lib = project.build(&Tools::new(cli.offline)?, &target, true, false)?;
            project.export(&lib, &out)
        }
        Action::Cache { action } => Tools::new(true)?.cache(action),
        Action::Doctor {
            print,
            classpath,
            group,
        } => {
            let tools = Tools::new(cli.offline)?;
            if let (Some(lock), Some(group)) = (classpath, group) {
                let paths = tools.locked_classpath(&lock, &group)?;
                let cp = env::join_paths(paths)?;
                println!(
                    "{}",
                    cp.into_string()
                        .map_err(|_| anyhow::anyhow!("non-UTF-8 classpath"))?
                );
                return Ok(());
            }
            let path = match print {
                None => return tools.doctor(),
                Some(ToolPath::JavaHome) => tools.jdk()?,
                Some(ToolPath::GradleHome) => tools.gradle_home()?,
                Some(ToolPath::GameRunner) => {
                    launcher::configured(std::path::Path::new("."))?.unwrap_or_default()
                }
            };
            println!("{}", path.display());
            Ok(())
        }
    }
}
