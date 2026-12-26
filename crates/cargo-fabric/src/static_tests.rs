//! Differential tests run with the managed JDK and the production class files.
use crate::{
    coverage::catalog,
    tools::{self, Tools},
};
use anyhow::{Result, ensure};
use fabric_codegen::{
    statics::rust_type,
    usage::{Mode, Selection},
};
use std::{collections::BTreeSet, fmt::Write, fs, process::Command};

fn inputs(kind: u8, index: usize, seed: u64) -> i64 {
    let bits = seed as i64;
    match kind {
        b'F' => [
            0.,
            -0.,
            1.,
            -1.,
            1.5,
            -1.5,
            f32::MIN_POSITIVE,
            f32::NEG_INFINITY,
            f32::INFINITY,
            f32::NAN,
            f32::MAX,
            f32::MIN,
            0.49999997,
        ]
        .get(index)
        .map_or(bits, |v| i64::from(v.to_bits())),
        b'D' => [
            0.,
            -0.,
            1.,
            -1.,
            1.5,
            -1.5,
            f64::MIN_POSITIVE,
            f64::NEG_INFINITY,
            f64::INFINITY,
            f64::NAN,
            f64::MAX,
            f64::MIN,
            0.49999999999999994,
        ]
        .get(index)
        .map_or(bits, |v| v.to_bits() as i64),
        _ => [
            0,
            1,
            -1,
            i64::from(i32::MIN),
            i64::from(i32::MAX),
            i64::MIN,
            i64::MAX,
            31,
            32,
            63,
            64,
            255,
            65535,
        ]
        .get(index)
        .copied()
        .unwrap_or(bits),
    }
}
fn from_bits(kind: u8, i: usize) -> String {
    match kind {
        b'F' => format!("f32::from_bits(a[{i}] as u32)"),
        b'D' => format!("f64::from_bits(a[{i}] as u64)"),
        b'Z' => format!("a[{i}]&1!=0"),
        c => format!("a[{i}] as {}", rust_type(c)),
    }
}

#[test]
#[ignore = "scans the production game and compares Rust with a managed Java 25 VM"]
fn checked_statics() -> Result<()> {
    let tools = Tools::new(false)?;
    let catalog = catalog(&tools)?;
    let methods = catalog
        .methods
        .iter()
        .filter(|m| m.rust.is_some())
        .collect::<Vec<_>>();
    let eligible = catalog.methods.iter().filter(|m| m.eligible).count();
    ensure!(
        eligible >= 300 && methods.len() * 5 >= eligible * 4,
        "static coverage dropped"
    );
    let tmp = tempfile::tempdir()?;
    let dir = tmp.path();
    fs::write(
        dir.join("native.rs"),
        catalog.generate(&Selection::new(Mode::Full, BTreeSet::new()))?,
    )?;
    fs::write(
        dir.join("StaticOracle.java"),
        include_str!("../../../tests/statics/StaticOracle.java"),
    )?;
    fs::write(
        dir.join("driver.rs"),
        include_str!("../../../tests/statics/driver.rs"),
    )?;
    let mut declarations = String::new();
    let mut cases = String::new();
    let mut arms = String::new();
    let mut seed = 0x5f1b_c0de_u64;
    for (index, m) in methods.iter().enumerate() {
        writeln!(declarations, "{} {} {}", m.owner, m.name, m.descriptor)?;
        let desc = m.descriptor.as_bytes();
        let params = &desc[1..desc.len() - 2];
        let args = params
            .iter()
            .enumerate()
            .map(|(i, &c)| from_bits(c, i))
            .collect::<Vec<_>>()
            .join(",");
        let encode = match desc[desc.len() - 1] {
            b'F' => "if v.is_nan(){0x7fc00000}else{v.to_bits() as i32 as i64}",
            b'D' => "if v.is_nan(){0x7ff8000000000000}else{v.to_bits() as i64}",
            _ => "v as i64",
        };
        writeln!(
            arms,
            "{index}=>{}({args}).map(|v| {encode}),",
            m.rust.as_ref().unwrap()
        )?;
        for row in 0..128 {
            write!(cases, "{index}")?;
            for (i, &c) in params.iter().enumerate() {
                seed ^= seed << 13;
                seed ^= seed >> 7;
                seed ^= seed << 17;
                // Respect preconditions on loops whose Java implementation
                // cannot terminate for infinity, a zero limit, or enormous angles.
                let bits = match m.name.as_str() {
                    "rotLerpRad" | "lerpRotation" => {
                        i64::from(((seed % 512) as f32 - 256.).to_bits())
                    }
                    "getNextScrollWheelSelection" if i == 1 => (seed % 50) as i64,
                    "getNextScrollWheelSelection" if i == 2 => (seed % 32 + 1) as i64,
                    _ => inputs(
                        c,
                        if row < 13 {
                            row
                        } else if row < 26 {
                            (row + i) % 13
                        } else {
                            row
                        },
                        seed,
                    ),
                };
                write!(cases, " {bits}")?;
            }
            cases.push('\n');
        }
    }
    fs::write(dir.join("methods.txt"), declarations)?;
    fs::write(
        dir.join("owners.txt"),
        catalog.owners().into_iter().collect::<Vec<_>>().join("\n"),
    )?;
    fs::write(dir.join("cases.txt"), &cases)?;
    fs::write(
        dir.join("cases.rs"),
        format!(
            "fn call(i:usize,a:&[i64])->Result<i64,StaticError>{{match i{{{arms}_=>unreachable!()}}}}"
        ),
    )?;
    let binary = dir.join(format!("driver{}", std::env::consts::EXE_SUFFIX));
    tools::run(
        Command::new("rustc")
            .current_dir(dir)
            .args(["--edition=2024", "-O", "-Dwarnings", "driver.rs", "-o"])
            .arg(&binary),
    )?;
    let rust = Command::new(&binary).output()?;
    ensure!(
        rust.status.success(),
        "native driver failed: {}",
        String::from_utf8_lossy(&rust.stderr)
    );
    let java = tools
        .java("java")?
        .current_dir(dir)
        .arg("StaticOracle.java")
        .args(tools.static_inputs()?)
        .output()?;
    ensure!(
        java.status.success(),
        "JVM driver failed: {}",
        String::from_utf8_lossy(&java.stderr)
    );
    let answers = String::from_utf8(rust.stdout)?;
    let expected = String::from_utf8(java.stdout)?;
    let count = cases.lines().count();
    ensure!(
        count == answers.lines().count() && count == expected.lines().count(),
        "truncated output"
    );
    let mut failures = BTreeSet::new();
    for ((case, a), b) in cases.lines().zip(answers.lines()).zip(expected.lines()) {
        if a != b {
            let index = case.split_whitespace().next().unwrap().parse::<usize>()?;
            if failures.insert(index) {
                eprintln!(
                    "{} for {case} returned {a}, JVM returned {b}",
                    methods[index].id()
                );
            }
        }
    }
    ensure!(failures.is_empty(), "{} methods differed", failures.len());
    println!(
        "{count} JVM comparisons passed across {} native methods, {eligible} eligible",
        methods.len()
    );
    Ok(())
}
