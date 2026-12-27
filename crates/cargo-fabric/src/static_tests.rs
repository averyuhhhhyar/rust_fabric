//! Differential tests run with the managed JDK and the production class files.
use crate::{
    coverage::catalog,
    tools::{self, Tools},
};
use anyhow::{Result, ensure};
use fabric_codegen::{
    statics::rust_type,
    usage::{Mode, Selection, marker},
};
use std::{collections::BTreeSet, env, fmt::Write, fs, path::Path, process::Command};

const NEIGHBOR_SET: &str =
    "net.minecraft.world.level.lighting.LayerLightSectionStorage$SectionState.neighborCount(BI)B";
const COUNT_PATH: &str = "layer_light_section_storage_section_state::neighbor_count";

/// Change a source marker, field or callee name to invalidate one class
/// revision at a time. Both direct and transitive callers must lose eligibility.
fn check_class_pins(dir: &Path, game: &Path) -> Result<()> {
    use std::io::{Read, Write};
    use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

    let mut source = ZipArchive::new(fs::File::open(game)?)?;
    let sample = dir.join("positions.jar");
    let empty = dir.join("empty.jar");
    ZipWriter::new(fs::File::create(&empty)?).finish()?;
    // Neither identical bytes in another module nor a changed class in
    // Minecraft may suppress a Java exception at a new call site.
    let entry = "net/minecraft/world/level/lighting/LayerLightSectionStorage$SectionState.class";
    let mut bytes = Vec::new();
    source.by_name(entry)?.read_to_end(&mut bytes)?;
    for minecraft in [false, true] {
        if minecraft {
            let marker = b"LayerLightSectionStorage.java";
            let at = bytes
                .windows(marker.len())
                .position(|s| s == marker)
                .ok_or_else(|| anyhow::anyhow!("missing section source marker"))?;
            bytes[at] = b'X';
        }
        let mut jar = ZipWriter::new(fs::File::create(&sample)?);
        jar.start_file(entry, SimpleFileOptions::default())?;
        jar.write_all(&bytes)?;
        jar.finish()?;
        let (game, loader) = if minecraft {
            (&sample, &empty)
        } else {
            (&empty, &sample)
        };
        let catalog = fabric_codegen::statics::scan(game, &empty, loader)?;
        ensure!(
            catalog
                .methods
                .iter()
                .any(|m| m.id() == NEIGHBOR_SET && !m.eligible && m.rust.is_none()),
            "unverified neighbor count guard"
        );
    }
    for changed in [
        "Ease.java",
        "BlockPos.java",
        "Mth.java",
        "MULTIPLY_DE_BRUIJN_BIT_POSITION",
        "smallestEncompassingPowerOfTwo",
    ] {
        let mut jar = ZipWriter::new(fs::File::create(&sample)?);
        for class in ["core/BlockPos", "core/SectionPos", "util/Mth", "util/Ease"] {
            let name = format!("net/minecraft/{class}.class");
            let mut bytes = Vec::new();
            source.by_name(&name)?.read_to_end(&mut bytes)?;
            if let Some(i) = bytes
                .windows(changed.len())
                .position(|v| v == changed.as_bytes())
            {
                bytes[i] = b'X';
            }
            jar.start_file(name, SimpleFileOptions::default())?;
            jar.write_all(&bytes)?;
        }
        jar.finish()?;
        let catalog = fabric_codegen::statics::scan(&sample, &empty, &empty)?;
        if changed == "Ease.java" {
            for name in ["inOutQuad", "inOutCirc"] {
                ensure!(
                    catalog.methods.iter().any(|m| {
                        m.owner == "net.minecraft.util.Ease"
                            && m.name == name
                            && m.eligible
                            && m.rust.is_none()
                    }),
                    "unexpected native power after changing {changed}"
                );
            }
            continue;
        }
        let pinned_math = changed == "BlockPos.java";
        for id in [
            "net.minecraft.util.Mth.smallestSquareSide(I)I",
            "net.minecraft.util.Mth.ceillog2(I)I",
            "net.minecraft.util.Mth.log2(I)I",
        ] {
            ensure!(
                catalog.methods.iter().any(|m| {
                    m.id() == id && m.eligible == pinned_math && m.rust.is_some() == pinned_math
                }),
                "unexpected eligibility for {id} after changing {changed}"
            );
        }
        for id in [
            "net.minecraft.core.BlockPos.asLong(III)J",
            "net.minecraft.core.BlockPos.offset(JIII)J",
            "net.minecraft.core.SectionPos.blockToSection(J)J",
        ] {
            ensure!(
                catalog
                    .methods
                    .iter()
                    .any(|m| m.id() == id && !m.eligible && m.rust.is_none()),
                "{id} should remain on the JVM after changing {changed}"
            );
        }
    }
    Ok(())
}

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
    ensure!(
        methods
            .iter()
            .any(|m| m.rust.as_deref() == Some("note_block::get_pitch_from_note")),
        "pinned note pitch was not translated"
    );
    let setter = format!("{COUNT_PATH}_bi");
    ensure!(
        methods
            .iter()
            .any(|m| m.rust.as_deref() == Some(COUNT_PATH) && m.descriptor == "(B)I")
            && methods
                .iter()
                .any(|m| m.id() == NEIGHBOR_SET && m.rust.as_ref() == Some(&setter)),
        "missing or renamed section neighbor overload"
    );
    let selected = catalog.generate(&Selection::new(
        Mode::Selected,
        BTreeSet::from([format!("static.{setter}")]),
    ))?;
    ensure!(
        selected.contains(&marker(&format!("static.{COUNT_PATH}")))
            && !selected.contains(&marker(&format!("static.{setter}"))),
        "neighbor setter must link independently of the getter"
    );
    for name in ["ease::in_out_circ", "ease::in_out_quad"] {
        ensure!(
            methods.iter().any(|m| m.rust.as_deref() == Some(name)
                && m.dependencies.contains("java.lang.Math.pow(DD)D")),
            "missing translated {name} or its original call"
        );
    }
    // Unlike Mth.ceillog2, this computes ceil(log(n) / log(2)). At
    // 1 << 29 the managed JVM can round the quotient above 29.
    ensure!(
        catalog.methods.iter().any(|m| {
            m.name == "ceillog2"
                && m.owner == "net.minecraft.util.datafix.fixes.ChunkHeightAndBiomeFix"
                && m.descriptor == "(I)I"
                && m.eligible
                && m.rust.is_none()
                && m.dependencies.contains("java.lang.Math.log(D)D")
        }),
        "keep the data fix's floating-point ceillog2 on the JVM"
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
        // The codec multiplies by 4096 before Math.round. Cross ties, the
        // point where every double is integral, and both saturation bounds.
        if m.id() == "net.minecraft.network.protocol.game.VecDeltaCodec.encodingPrecisionLoss(D)D" {
            for x in [
                0.5_f64,
                1.5,
                2.5,
                (1_u64 << 52) as f64,
                (1_u64 << 63) as f64,
            ] {
                for edge in [x.next_down(), x, x.next_up()] {
                    for d in [edge / 4096., -edge / 4096.] {
                        writeln!(cases, "{index} {}", d.to_bits() as i64)?;
                    }
                }
            }
        }
        if m.id() == NEIGHBOR_SET {
            // Include every signed state and both exits to InvalidBounds.
            for state in i8::MIN..=i8::MAX {
                for count in (-1..=27).chain([i32::MIN, i32::MAX]) {
                    writeln!(cases, "{index} {state} {count}")?;
                }
            }
        }
        if m.rust.as_deref() == Some("fluid_constants::from_bucket_fraction") {
            // Multiplication wraps before the remainder test. A zero divisor
            // throws even for zero droplets. MIN / -1 wraps on the JVM.
            for numerator in [0, 1, -1, 7, 1_i64 << 60, i64::MIN, i64::MAX] {
                for denominator in [0, 1, -1, 3, -7, 81_000, 81_001, i64::MIN] {
                    writeln!(cases, "{index} {numerator} {denominator}")?;
                }
            }
        }
        if matches!(m.rust.as_deref(), Some("mth::ceillog2" | "mth::log2")) {
            // Include both sides of every power of two, the sign bit and
            // the values for which rounding up overflows the signed range.
            for shift in 0..32 {
                let bit = 1_i32 << shift;
                for n in [bit, bit.wrapping_neg()] {
                    for input in [n.wrapping_sub(1), n, n.wrapping_add(1)] {
                        writeln!(cases, "{index} {input}")?;
                    }
                }
            }
        }
        if matches!(
            m.rust.as_deref(),
            Some("ease::in_out_circ" | "ease::in_out_quad")
        ) {
            // Do not clamp to the animation range. Exercise both sides of
            // the branch, sqrt domain boundaries, cancellation and NaNs.
            for i in -256..=512 {
                let v = i as f32 / 256.0;
                for edge in [v.next_down(), v, v.next_up()] {
                    writeln!(cases, "{index} {}", edge.to_bits())?;
                }
            }
            for bits in [0x7fc0_1234_u32, 0xffc0_1234, 0x7f80_0001, 0xff80_0001] {
                writeln!(cases, "{index} {bits}")?;
            }
        }
        if m.id() == "net.minecraft.world.level.block.NoteBlock.getPitchFromNote(I)F" {
            // Every finite nonzero result, the half-subnormal tie, overflow,
            // and both sides of the JVM's wrapping int subtraction.
            for n in (-1801..=1537)
                .map(|offset| offset + 12)
                .chain(i32::MIN..=i32::MIN + 13)
                .chain([i32::MAX])
            {
                writeln!(cases, "{index} {n}")?;
            }
        }
        if m.id() == "net.minecraft.util.Mth.smallestSquareSide(I)I" {
            for side in [0, 1, 2, 3, 4096, 46_340] {
                for count in [side * side - 1, side * side, side * side + 1] {
                    writeln!(cases, "{index} {count}")?;
                }
            }
        }
        if m.id() == "net.minecraft.util.StringUtil.isWhitespace(I)Z" {
            writeln!(cases, "{index} 1114112")?; // Just beyond the Unicode range.
        }
        // Test truncation and sign extension on either side of the position
        // field boundaries, and carry across each packed component in offset.
        if m.owner == "net.minecraft.core.BlockPos" || m.owner == "net.minecraft.core.SectionPos" {
            for n in [1_i64 << 11, 1 << 12, 1 << 25, 1 << 37, 1 << 38] {
                for edge in [n - 1, n, n + 1, -n - 1, -n, -n + 1] {
                    match (m.name.as_str(), m.descriptor.as_str()) {
                        ("asLong", "(III)J") => writeln!(cases, "{index} {edge} {edge} {edge}")?,
                        ("offset", "(JIII)J") => writeln!(cases, "{index} {edge} -1 1 -1")?,
                        ("getX" | "getY" | "getZ", "(J)I") | ("blockToSection", "(J)J") => {
                            writeln!(cases, "{index} {edge}")?;
                        }
                        _ => (),
                    }
                }
            }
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
    let inputs = tools.static_inputs()?;
    check_class_pins(dir, &inputs[0])?;
    let lock = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/statics/dependencies.json");
    let mut classpath = tools.locked_classpath(&lock, "positions")?;
    classpath.push(inputs[0].clone());
    let java = tools
        .java("java")?
        .current_dir(dir)
        .arg("--class-path")
        .arg(env::join_paths(classpath)?)
        .arg("StaticOracle.java")
        .args(inputs)
        .output()?;
    ensure!(
        java.status.success(),
        "JVM driver failed: {}",
        String::from_utf8_lossy(&java.stderr)
    );
    let answers = String::from_utf8(rust.stdout)?;
    let expected = String::from_utf8(java.stdout)?;
    let mut answers = answers.lines();
    let mut expected = expected.lines();
    let whitespace = answers.next();
    ensure!(
        whitespace.is_some() && whitespace == expected.next(),
        "StringUtil whitespace set differs from the pinned JVM"
    );
    let count = cases.lines().count();
    ensure!(
        count == answers.clone().count() && count == expected.clone().count(),
        "truncated output"
    );
    let mut failures = BTreeSet::new();
    for ((case, a), b) in cases.lines().zip(answers).zip(expected) {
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
        "{count} JVM comparisons plus all Unicode code points passed across {} native methods, {eligible} eligible",
        methods.len()
    );
    Ok(())
}
