// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! Port subset of WorldEditCommands.report. The diagnostic is local.
//! Do not include JVM arguments, thread names, player IDs or configured paths.
use super::{
    Arguments, Call, Result,
    feedback::{ERROR, PRIMARY, span},
};
use crate::settings::Settings;
use cap_std::{
    ambient_authority,
    fs::{Dir, OpenOptions},
};
use fabric::java::Java;
use std::{
    io::{self, Write},
    path::Path,
    sync::atomic::{AtomicUsize, Ordering},
};

#[fabric::java_method(
    class = "dev.rustfabric.worldedit.RuntimeReport",
    name = "system",
    descriptor = "()Ljava/lang/String;"
)]
fn system(java: &mut Java) -> fabric::Result<String> {}

fn render(runtime: &str, settings: &Settings) -> String {
    use std::fmt::Write;
    const RULE: &str = "================================";
    let mut report = format!(
        "{RULE}\nSystem Information\n{RULE}\n\n{runtime}\n\n{RULE}\nRustEdit Configuration\n{RULE}\n\nConfiguration: \n"
    );
    writeln!(report, "\tFabric-Rust: {}", env!("CARGO_PKG_VERSION")).unwrap();
    macro_rules! line {
        ($key:literal,$name:ident) => {
            writeln!(report, concat!("\t", $key, ": {}"), settings.$name).unwrap()
        };
    }
    line!("defaultChangeLimit", default_change_limit);
    line!("maxChangeLimit", max_change_limit);
    line!("maxRadius", max_radius);
    line!("maxBrushRadius", max_brush_radius);
    line!("maxSuperPickaxeSize", max_super_pickaxe_size);
    line!("butcherDefaultRadius", butcher_default_radius);
    line!("butcherMaxRadius", butcher_max_radius);
    line!("defaultVerticalHeight", vertical_height);
    line!("calculationTimeout", calculation_timeout);
    line!("maxCalculationTimeout", max_calculation_timeout);
    line!("serverSideCUI", server_cui);
    line!("navigationWandMaxDistance", navigation_distance);
    report.push('\n');
    report
}

const FILE: &str = "report.txt";

fn write_report(base: &Path, text: &str) -> io::Result<()> {
    // Open the managed root once and resolve only the two fixed children
    // below it. Refuse directory redirects and special file destinations.
    let root = Dir::open_ambient_dir(base, ambient_authority())?;
    match root.create_dir("worldedit") {
        Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {}
        result => result?,
    }
    if !root.symlink_metadata("worldedit")?.is_dir() {
        return Err(io::Error::other("Invalid report directory"));
    }
    let folder = root.open_dir("worldedit")?;
    match folder.symlink_metadata(FILE) {
        Ok(meta) if !meta.is_file() => return Err(io::Error::other("Invalid report destination")),
        Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(e),
        _ => {}
    }
    // A failed write must preserve the previous report. Never truncate or
    // append to the destination itself, which might be a hard link.
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let tmp = format!(
        ".report-{}-{}.tmp",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    );
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use cap_std::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut output = folder.open_with(&tmp, &options)?;
    let outcome = (|| {
        output.write_all(text.as_bytes())?;
        output.flush()?;
        drop(output);
        folder.rename(&tmp, &folder, FILE)
    })();
    if outcome.is_err() {
        let _ = folder.remove_file(&tmp);
    }
    outcome
}

pub(super) fn run(call: &mut Call, args: &mut Arguments) -> Result<()> {
    args.finish()?;
    let cfg = crate::settings::load(call.source)?;
    let path = call.source.config_dir()?;
    let summary = call.source.with_java(system)?;
    match write_report(&path, &render(&summary, &cfg)) {
        Ok(()) => call.source.reply_styled(&[
            span("RustEdit report written to ", PRIMARY),
            span(
                &path.join("worldedit").join(FILE).to_string_lossy(),
                PRIMARY,
            ),
        ])?,
        Err(error) => call.source.reply_styled(&[
            span("Failed to write report: ", ERROR),
            span(&error.to_string(), ERROR),
        ])?,
    }
    if args.flag('p') {
        let msg = if call.source.has_permission("worldedit:report.pastebin")? {
            "Report uploads are unavailable on Fabric-Rust."
        } else {
            "You are not permitted to do that. Are you in the right mode?"
        };
        call.source.reply(msg, ERROR)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn report_omits_identifying_configuration() {
        let config = Settings {
            snapshot_dir: "private_path".into(),
            ..Settings::default()
        };
        let text = render("Java: Synthetic", &config);
        assert!(!text.contains("private_path"));
        assert!(text.contains(
            "Java: Synthetic\n\n================================\nRustEdit Configuration"
        ));
        assert!(text.contains("maxBrushRadius: 6"));
    }
    #[test]
    fn atomic_replacement_preserves_linked_source() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("worldedit");
        write_report(tmp.path(), "test").unwrap();
        std::fs::hard_link(dir.join(FILE), dir.join("prior")).unwrap();
        write_report(tmp.path(), "second").unwrap();
        assert_eq!(std::fs::read_to_string(dir.join("prior")).unwrap(), "test");
        assert_eq!(std::fs::read_to_string(dir.join(FILE)).unwrap(), "second");
        assert_eq!(dir.read_dir().unwrap().count(), 2);
    }
    #[cfg(unix)]
    #[test]
    fn redirected_report_is_refused() {
        use std::os::unix::fs::symlink;
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("worldedit");
        let other = tmp.path().join("elsewhere");
        std::fs::create_dir(&other).unwrap();
        symlink(&other, &dir).unwrap();
        assert!(write_report(tmp.path(), "test").is_err());
        assert!(!other.join(FILE).exists());
        std::fs::remove_file(&dir).unwrap();
        std::fs::create_dir(&dir).unwrap();
        symlink(other.join(FILE), dir.join(FILE)).unwrap();
        assert!(write_report(tmp.path(), "test").is_err());
        assert!(!other.join(FILE).exists());
    }
}
