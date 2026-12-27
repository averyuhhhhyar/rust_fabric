//! Inventory every static declaration before choosing an implementation.
//! Bytecode is the type-checked input. A virtual call, reference, heap access,
//! unverified class variable, monitor or unresolved dependency keeps the call on the JVM.
mod emit;
mod lower;
use anyhow::{Context, Result, ensure};
use cafebabe::{
    ClassAccessFlags, FieldAccessFlags as Field, FieldInfo, MethodAccessFlags as Flags, MethodInfo,
    attributes::AttributeData,
    bytecode::{ByteCode, Opcode},
    constant_pool::MemberRef,
};
use data_encoding::HEXLOWER;
pub use emit::rust_type;
use heck::ToSnakeCase;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs::File,
    io::{Cursor, Read, Seek},
    ops::Range,
    path::Path,
};
use zip::ZipArchive;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Method {
    pub module: String,
    pub owner: String,
    pub name: String,
    pub descriptor: String,
    pub accessible: bool,
    pub class_initializer: bool,
    pub dependencies: BTreeSet<String>,
    pub eligible: bool,
    pub rust: Option<String>,
    pub reason: Option<String>,
}

impl Method {
    pub fn id(&self) -> String {
        format!("{}.{}{}", self.owner, self.name, self.descriptor)
    }
}

#[derive(Default, Serialize, Deserialize)]
pub struct Catalog {
    pub methods: Vec<Method>,
    // Bodies are local build inputs only, never part of the checked-in catalog.
    bodies: BTreeMap<String, String>,
    dependencies: BTreeMap<String, BTreeSet<String>>,
}

#[derive(Default)]
struct Scan {
    declarations: BTreeMap<String, Method>,
    eligible: BTreeMap<String, BTreeSet<String>>,
    compiled: BTreeMap<String, String>,
    errors: BTreeMap<String, String>,
}

fn reference(call: &MemberRef<'_>) -> String {
    format!(
        "{}.{}{}",
        call.class_name.replace('/', "."),
        call.name_and_type.name,
        call.name_and_type.descriptor
    )
}

fn primitive(descriptor: &str) -> bool {
    descriptor.bytes().all(|c| b"()ZBCSIJFD".contains(&c))
}

// The original 26.4.1 BlockPos initializer computes its packing layout using
// Mth.log2. Pin both class files: a final field alone need not be deterministic.
const BLOCK_POS: &str = "net/minecraft/core/BlockPos";
const BLOCK_POS_SHA: &str = "20bdf9264dcd2d2eca70a582fb1104ff389b0b6af02a096772350b71f6423624";
const MTH_SHA: &str = "a18a9abace210677ac605bc540980e772547da7ce29b7fd60f1b7b3413355a56";

// Fabric Transfer API 8.0.41. Recheck the exception contract on upgrades.
const BUCKET_FRACTION: &str =
    "net.fabricmc.fabric.api.transfer.v1.fluid.FluidConstants.fromBucketFraction(JJ)J";
const FLUID_SHA: &str = "7ba8a816745adaf14ef41c762963ab1e8a793d174fb0cc30ee6362e34451f340";

const SECTION_STATE_SHA: &str = "fc8888d13765d3f8f206529559376ae7f3dab72a5a0c2fede229c5096509e189";
const NEIGHBOR_GET: &str =
    "net.minecraft.world.level.lighting.LayerLightSectionStorage$SectionState.neighborCount(B)I";
const NEIGHBOR_SET: &str =
    "net.minecraft.world.level.lighting.LayerLightSectionStorage$SectionState.neighborCount(BI)B";

const EASE_SHA: &str = "d6d83305f205ca79376399f2aa4ea94dff360cf6bdbd990525a243e6a9892df1";
const POW: &str = "java.lang.Math.pow(DD)D";

const NOTE_PITCH: &str = "net.minecraft.world.level.block.NoteBlock.getPitchFromNote(I)F";
const NOTE_SHA: &str = "9554a0d150293c7adf32952a8b397cd751e551ef2abf908923994bd83625081e";

#[derive(Default)]
struct PositionFields<'a>(&'a [FieldInfo<'a>]);

impl PositionFields<'_> {
    fn read(&self, field: &MemberRef<'_>) -> Option<i64> {
        if self.0.is_empty() || field.class_name != BLOCK_POS {
            return None;
        }
        let name = &field.name_and_type.name;
        let descriptor = &field.name_and_type.descriptor;
        self.0.iter().find(|f| {
            f.name == *name
                && f.access_flags.contains(Field::STATIC | Field::FINAL)
                && f.descriptor.to_string() == *descriptor
        })?;
        // A signed horizontal coordinate spans the 30,000,000 block border.
        const HORIZONTAL: i64 = 26;
        const VERTICAL: i64 = 64 - 2 * HORIZONTAL;
        Some(match (name.as_ref(), descriptor.as_ref()) {
            ("PACKED_HORIZONTAL_LENGTH", "I") => HORIZONTAL,
            ("PACKED_Y_LENGTH" | "Z_OFFSET", "I") => VERTICAL,
            ("X_OFFSET", "I") => VERTICAL + HORIZONTAL,
            ("PACKED_X_MASK" | "PACKED_Z_MASK", "J") => (1 << HORIZONTAL) - 1,
            ("PACKED_Y_MASK", "J") => (1 << VERTICAL) - 1,
            _ => return None,
        })
    }
}

// Only pinned methods may lower a literal IllegalArgumentException. Keep
// arithmetic (including Java long overflow and division by zero) on the normal
// path. The success branch must skip the entire terminal failure block.
fn argument_guard(ops: &[(usize, Opcode<'_>)]) -> Option<Range<usize>> {
    use Opcode::*;
    use cafebabe::constant_pool::{LiteralConstant, Loadable};
    let (branch, delta, failure) = match ops {
        [(_, Iload(0)), (branch, Ifge(delta)), failure @ ..]
        | [
            (_, Lload(0)),
            (_, Ldc2W(Loadable::LiteralConstant(LiteralConstant::Long(81_000)))),
            (_, Lmul),
            (_, Lstore(4)),
            (_, Lload(4)),
            (_, Lload(2)),
            (_, Lrem),
            (_, Lconst0),
            (_, Lcmp),
            (branch, Ifeq(delta)),
            failure @ ..,
        ] => (branch, delta, failure),
        // A negative count jumps to the same exception as a count above 26.
        // Both the signed guard and the byte packing stay in ordinary lowering.
        [
            (0, Iload(1)),
            (1, Iflt(9)),
            (4, Iload(1)),
            (5, Bipush(26)),
            (branch @ 7, IfIcmple(delta @ 13)),
            (10, _),
            (13, _),
            (14, _),
            (16, _),
            (19, _),
            (20, Iload(0)),
            (21, Bipush(-32)),
            (23, Iand),
            (24, Iload(1)),
            (25, Bipush(31)),
            (27, Iand),
            (28, Ior),
            (29, I2b),
            (30, Ireturn),
        ] => (branch, delta, &ops[5..]),
        _ => return None,
    };
    let [
        (start, New(class)),
        (_, Dup),
        (_, Ldc(text) | LdcW(text)),
        (_, Invokespecial(init)),
        (_, Athrow),
        (next, _),
        ..,
    ] = failure
    else {
        return None;
    };
    (branch.checked_add_signed(*delta as isize) == Some(*next)
        && class == "java/lang/IllegalArgumentException"
        && matches!(text, Loadable::LiteralConstant(LiteralConstant::String(_)))
        && reference(init) == "java.lang.IllegalArgumentException.<init>(Ljava/lang/String;)V")
        .then_some(*start..*next)
}

// In the pinned Mth class the only table reader normalizes the input to
// zero or a single set bit first. Keep those calls as ordinary dependencies.
// Never treat other final arrays as constants.
fn log2_lookup(ops: &[(usize, Opcode<'_>)]) -> Option<Range<usize>> {
    use Opcode::*;
    use cafebabe::constant_pool::{LiteralConstant, Loadable};
    let [
        (0, Iload(0)),
        (1, Invokestatic(test)),
        (4, Ifeq(7)),
        (7, Iload(0)),
        (8, Goto(7)),
        (11, Iload(0)),
        (12, Invokestatic(round)),
        (15, Istore(0)),
        (start, Getstatic(table)),
        (_, Iload(0)),
        (_, I2l),
        (_, Ldc2W(Loadable::LiteralConstant(LiteralConstant::Long(125_613_361)))),
        (_, Lmul),
        (_, Bipush(27)),
        (_, Lshr),
        (_, L2i),
        (_, Bipush(31)),
        (_, Iand),
        (_, Iaload),
        (end, Ireturn),
    ] = ops
    else {
        return None;
    };
    (reference(test) == "net.minecraft.util.Mth.isPowerOfTwo(I)Z"
        && reference(round) == "net.minecraft.util.Mth.smallestEncompassingPowerOfTwo(I)I"
        && table.class_name == "net/minecraft/util/Mth"
        && table.name_and_type.name == "MULTIPLY_DE_BRUIJN_BIT_POSITION"
        && table.name_and_type.descriptor == "[I")
        .then_some(*start..*end)
}

// Only the pinned integer semitone expression admits this reduction. In
// particular, never assume an arbitrary Math.pow rounds like the host libm.
fn note_pitch(ops: &[(usize, Opcode<'_>)]) -> Option<String> {
    use Opcode::*;
    use cafebabe::constant_pool::{LiteralConstant::Double, Loadable::LiteralConstant};
    let [
        (0, Ldc2W(LiteralConstant(Double(2.0)))),
        (3, Iload(0)),
        (4, Bipush(12)),
        (6, Isub),
        (7, I2d),
        (8, Ldc2W(LiteralConstant(Double(12.0)))),
        (11, Ddiv),
        (12, Invokestatic(power)),
        (15, D2f),
        (16, Freturn),
    ] = ops
    else {
        return None;
    };
    if reference(power) != POW {
        return None;
    }

    // The final cast rounds 2^-150 to zero (even tie) and 2^128 to infinity.
    // Between them, scale an exact normal double by the nearest double to
    // 2^(1/12) at most eleven times. The oracle covers every such offset.
    Some(format!(
        "#[inline]
         fn {}(note: i32) -> Result<f32, StaticError> {{
             let n = note.wrapping_sub(12);
             if n <= -1800 {{ return Ok(0.0); }}
             if n >= 1536 {{ return Ok(f32::INFINITY); }}
             let exponent = (n.div_euclid(12) + 1023) as u64;
             let mut pitch = f64::from_bits(exponent << 52);
             for _ in 0..n.rem_euclid(12) {{ pitch *= 1.059_463_094_359_295_3; }}
             Ok(pitch as f32)
         }}",
        lower::symbol(NOTE_PITCH)
    ))
}

// The pinned JDK 25 HotSpot pow stub and FdLibm both use x*x for y == 2.
// These exact sites in the pinned Ease class cannot be entered between
// the exponent and call. Keep bytecode offsets and stack widths intact.
fn ease_squares<'a>(id: &str, code: &ByteCode<'a>) -> Option<ByteCode<'a>> {
    use Opcode::*;
    use cafebabe::constant_pool::{LiteralConstant::Double, Loadable::LiteralConstant};
    let sites: &[usize] = match id {
        "net.minecraft.util.Ease.inOutCirc(F)F" => &[18, 46],
        "net.minecraft.util.Ease.inOutQuad(F)F" => &[28],
        _ => return None,
    };
    let mut pending = sites.iter();
    let mut opcodes = code.opcodes.clone();
    for (index, (pc, op)) in code.opcodes.iter().enumerate() {
        if !matches!(op, Invokestatic(call) if reference(call) == POW) {
            continue;
        }
        let exponent = index.checked_sub(1)?;
        if pending.next() != Some(pc)
            || !matches!(opcodes[exponent].1, Ldc2W(LiteralConstant(Double(2.0))))
        {
            return None;
        }
        opcodes[exponent].1 = Dup2;
        opcodes[index].1 = Dmul;
    }
    pending.next().is_none().then_some(ByteCode { opcodes })
}

// Classification is separate from emission. This prevents an unsupported
// arithmetic opcode from silently disappearing from the coverage denominator.
fn reject(
    method: &MethodInfo<'_>,
    code: &cafebabe::attributes::CodeData<'_>,
    fields: &PositionFields<'_>,
    replacement: Option<&Range<usize>>,
) -> Option<&'static str> {
    use Opcode::*;
    if method
        .access_flags
        .intersects(Flags::SYNCHRONIZED | Flags::NATIVE)
    {
        return Some("synchronization or native implementation");
    }
    if !primitive(&method.descriptor.to_string()) {
        return Some("reference, array or void signature");
    }
    if !code.exception_table.is_empty() {
        return Some("exception handler");
    }
    let Some(bytecode) = &code.bytecode else {
        return Some("no bytecode");
    };
    for (pc, op) in &bytecode.opcodes {
        if replacement.is_some_and(|range| range.contains(pc)) {
            continue;
        }
        let reason = match op {
            Getstatic(field) if fields.read(field).is_some() => continue,
            Getstatic(_) | Putstatic(_) => "class variable access",
            Monitorenter | Monitorexit => "monitor",
            Athrow => "explicit Java exception",
            Invokeinterface(..) | Invokevirtual(_) | Invokespecial(_) | Invokedynamic(_) => {
                "dynamic or instance call"
            }
            Invokestatic(call) if !primitive(&call.name_and_type.descriptor) => {
                "callee uses references or returns void"
            }
            Getfield(_) | Putfield(_) | New(_) | Checkcast(_) | AconstNull | Aload(_)
            | Astore(_) | Anewarray(_) | Arraylength | Newarray(_) | Multianewarray(..)
            | Instanceof(_) => "heap or object access",
            _ => continue,
        };
        return Some(reason);
    }
    None
}

impl Scan {
    fn class(&mut self, module: &str, bytes: &[u8], pinned_math: bool) -> Result<()> {
        let info = cafebabe::parse_class(bytes)?;
        let fields = if pinned_math
            && &*info.this_class == BLOCK_POS
            && HEXLOWER.encode(&Sha256::digest(bytes)) == BLOCK_POS_SHA
        {
            PositionFields(&info.fields)
        } else {
            PositionFields::default()
        };
        let pinned_ease = module == "minecraft"
            && &*info.this_class == "net/minecraft/util/Ease"
            && HEXLOWER.encode(&Sha256::digest(bytes)) == EASE_SHA;
        let owner = info.this_class.replace('/', ".");
        let accessible = info.access_flags.contains(ClassAccessFlags::PUBLIC);
        let class_initializer = info.methods.iter().any(|m| m.name == "<clinit>");
        for m in &info.methods {
            if !m.access_flags.contains(Flags::STATIC) || m.name == "<clinit>" {
                continue;
            }
            let public = m.access_flags.contains(Flags::PUBLIC);
            let descriptor = m.descriptor.to_string();
            if !public && !primitive(&descriptor) {
                continue;
            }
            let mut entry = Method {
                module: module.into(),
                owner: owner.clone(),
                name: m.name.to_string(),
                descriptor,
                accessible,
                class_initializer,
                dependencies: BTreeSet::new(),
                eligible: false,
                rust: None,
                reason: None,
            };
            let id = entry.id();
            if let Some(code) = m.attributes.iter().find_map(|a| match &a.data {
                AttributeData::Code(code) => Some(code),
                _ => None,
            }) {
                if let Some(bc) = &code.bytecode {
                    for (_, op) in &bc.opcodes {
                        if let Opcode::Invokestatic(call) = op {
                            entry.dependencies.insert(reference(call));
                        }
                    }
                }
                let replacement = code.bytecode.as_ref().and_then(|bc| match id.as_str() {
                    "net.minecraft.util.Mth.ceillog2(I)I" if pinned_math => {
                        log2_lookup(&bc.opcodes)
                    }
                    "net.minecraft.util.Mth.smallestSquareSide(I)I" if pinned_math => {
                        argument_guard(&bc.opcodes)
                    }
                    NEIGHBOR_SET
                        if module == "minecraft"
                            && HEXLOWER.encode(&Sha256::digest(bytes)) == SECTION_STATE_SHA =>
                    {
                        argument_guard(&bc.opcodes)
                    }
                    BUCKET_FRACTION if HEXLOWER.encode(&Sha256::digest(bytes)) == FLUID_SHA => {
                        argument_guard(&bc.opcodes)
                    }
                    _ => None,
                });
                if let Some(reason) = reject(m, code, &fields, replacement.as_ref()) {
                    entry.reason = Some(reason.into());
                } else if id == NOTE_PITCH
                    && module == "minecraft"
                    && HEXLOWER.encode(&Sha256::digest(bytes)) == NOTE_SHA
                    && let Some(body) = code
                        .bytecode
                        .as_ref()
                        .and_then(|bc| note_pitch(&bc.opcodes))
                {
                    // Preserve the original call in the coverage report. The
                    // generated implementation has no remaining dependencies.
                    self.eligible.insert(id.clone(), BTreeSet::new());
                    self.compiled.insert(id.clone(), body);
                } else {
                    let bytecode = code.bytecode.as_ref().context("bytecode required")?;
                    let squares = if pinned_ease {
                        ease_squares(&id, bytecode)
                    } else {
                        None
                    };
                    let mut calls = entry.dependencies.clone();
                    if squares.is_some() {
                        // Retain the original dependencies for coverage reporting.
                        calls.remove(POW);
                    }
                    self.eligible.insert(id.clone(), calls);
                    match lower::translate(
                        &entry,
                        squares.as_ref().unwrap_or(bytecode),
                        &fields,
                        replacement.map(|r| r.start),
                    ) {
                        Ok(body) => {
                            self.compiled.insert(id.clone(), body);
                        }
                        Err(e) => {
                            self.errors.insert(id.clone(), e.to_string());
                        }
                    }
                }
            } else {
                entry.reason = Some("no Java body".into());
            }
            if public {
                if !accessible {
                    entry.reason = Some("owner is not public".into());
                }
                ensure!(
                    self.declarations.insert(id.clone(), entry).is_none(),
                    "duplicate static method {id}"
                );
            }
        }
        Ok(())
    }

    fn archive(&mut self, module: &str, reader: impl Read + Seek, nested: bool) -> Result<()> {
        let mut jar = ZipArchive::new(reader)?;
        let mut bytes = Vec::new();
        let pinned_math = if module == "minecraft"
            && let Ok(mut file) = jar.by_name("net/minecraft/util/Mth.class")
        {
            file.read_to_end(&mut bytes)?;
            HEXLOWER.encode(&Sha256::digest(&bytes)) == MTH_SHA
        } else {
            false
        };
        for i in 0..jar.len() {
            let mut file = jar.by_index(i)?;
            let name = file.name()?.into_owned();
            if nested && name.starts_with("META-INF/jars/") && name.ends_with(".jar") {
                bytes.clear();
                file.read_to_end(&mut bytes)?;
                self.archive(
                    name.trim_start_matches("META-INF/jars/")
                        .trim_end_matches(".jar"),
                    Cursor::new(&bytes),
                    false,
                )?;
            } else if name.ends_with(".class")
                && !name.starts_with("META-INF/")
                && !name.ends_with("module-info.class")
            {
                bytes.clear();
                file.read_to_end(&mut bytes)?;
                self.class(module, &bytes, pinned_math)
                    .with_context(|| format!("{module}: {name}"))?;
            }
        }
        Ok(())
    }

    fn finish(mut self) -> Catalog {
        let mut pure = BTreeSet::new();
        let mut native = BTreeSet::new();
        // Least fixed point excludes recursive cycles and unresolved calls.
        loop {
            let previous = (pure.len(), native.len());
            for (id, calls) in &self.eligible {
                if calls
                    .iter()
                    .all(|call| pure.contains(call) || lower::pure_java(call))
                {
                    pure.insert(id.clone());
                    if self.compiled.contains_key(id)
                        && calls
                            .iter()
                            .all(|call| native.contains(call) || lower::intrinsic(call).is_some())
                    {
                        native.insert(id.clone());
                    }
                }
            }
            if previous == (pure.len(), native.len()) {
                break;
            }
        }
        let mut names = BTreeMap::<(String, String), BTreeSet<String>>::new();
        for (id, m) in &self.declarations {
            if m.accessible && native.contains(id) {
                names
                    .entry((m.owner.clone(), m.name.clone()))
                    .or_default()
                    .insert(m.descriptor.clone());
            }
        }
        let mut rust_names = BTreeSet::new();
        for (id, m) in &mut self.declarations {
            if m.reason.is_some() {
                continue;
            }
            m.eligible = pure.contains(id);
            if !native.contains(id) {
                m.reason = Some(self.errors.remove(id).unwrap_or_else(|| {
                    let call = m
                        .dependencies
                        .iter()
                        .find(|s| !native.contains(*s) && lower::intrinsic(s).is_none());
                    format!(
                        "unproven or unsupported dependency {}",
                        call.map(String::as_str).unwrap_or("cycle")
                    )
                }));
                continue;
            }
            let module = m
                .owner
                .rsplit('.')
                .next()
                .unwrap_or_default()
                .to_snake_case();
            let mut method = m.name.to_snake_case();
            let overloads = &names[&(m.owner.clone(), m.name.clone())];
            // Keep the published getter and its discovery marker stable when
            // the (BI)B overload becomes available as neighbor_count_bi.
            if overloads.len() > 1 && id != NEIGHBOR_GET {
                method.push('_');
                let args = &m.descriptor[1..m.descriptor.len() - 2];
                if !args.is_empty() && args.bytes().all(|c| c == args.as_bytes()[0]) {
                    if overloads
                        .iter()
                        .filter(|desc| {
                            desc[1..desc.len() - 2]
                                .bytes()
                                .all(|c| c == args.as_bytes()[0])
                        })
                        .count()
                        > 1
                    {
                        method.push_str(&format!("{}x", args.len()));
                    }
                    method.push_str(rust_type(args.as_bytes()[0]));
                } else {
                    method.push_str(&args.to_ascii_lowercase());
                }
            }
            let mut path = format!("{module}::{method}");
            if !rust_names.insert(path.clone()) {
                path = format!("{}_{}::{method}", module, lower::symbol(id));
                rust_names.insert(path.clone());
            }
            m.rust = Some(path);
        }
        self.compiled.retain(|id, _| native.contains(id));
        Catalog {
            methods: self.declarations.into_values().collect(),
            bodies: self.compiled,
            dependencies: self.eligible,
        }
    }
}

pub fn scan(game: &Path, api: &Path, loader: &Path) -> Result<Catalog> {
    let mut scan = Scan::default();
    for (module, jar, nested) in [
        ("minecraft", game, false),
        ("fabric-api", api, true),
        ("fabric-loader", loader, false),
    ] {
        scan.archive(module, File::open(jar)?, nested)?;
    }
    Ok(scan.finish())
}

impl Catalog {
    /// Include declarations widened by Loom while keeping runtime visibility
    /// and native eligibility tied to the original untransformed game.
    pub fn include_merged(&mut self, game: &Path) -> Result<()> {
        let mut scan = Scan::default();
        scan.archive("minecraft", File::open(game)?, false)?;
        let existing = self.methods.iter().map(Method::id).collect::<BTreeSet<_>>();
        for (id, mut m) in scan.declarations {
            if !existing.contains(&id) {
                m.accessible = false;
                m.reason = Some("public only in merged development classes".into());
                self.methods.push(m);
            }
        }
        self.methods.sort_by_cached_key(Method::id);
        Ok(())
    }
}

impl Catalog {
    pub fn owners(&self) -> BTreeSet<&str> {
        self.bodies
            .keys()
            .filter_map(|id| id.rsplit_once('.').map(|(owner, _)| owner))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cafebabe::{
        constant_pool::NameAndType,
        descriptors::{FieldDescriptor, FieldType},
    };

    #[test]
    fn argument_guard_requires_a_literal_message_and_an_exact_exit() {
        use Opcode::*;
        use cafebabe::constant_pool::{LiteralConstant, Loadable};
        let class = "java/lang/IllegalArgumentException";
        let init = MemberRef {
            class_name: class.into(),
            name_and_type: NameAndType {
                name: "<init>".into(),
                descriptor: "(Ljava/lang/String;)V".into(),
            },
        };
        let code = [
            (0, Iload(0)),
            (1, Ifge(13)),
            (4, New(class.into())),
            (7, Dup),
            (
                8,
                Ldc(Loadable::LiteralConstant(LiteralConstant::String(
                    "size".into(),
                ))),
            ),
            (10, Invokespecial(init)),
            (13, Athrow),
            (14, Iload(0)),
        ];
        assert_eq!(argument_guard(&code), Some(4..14));
        for (i, op) in [
            (1, Ifge(12)),
            (2, New("other/Error".into())),
            (4, Iload(0)),
            (5, Nop),
            (6, Nop),
        ] {
            let mut other = code.clone();
            other[i].1 = op;
            assert_eq!(argument_guard(&other), None);
        }

        let mut count = vec![
            (0, Iload(1)),
            (1, Iflt(9)),
            (4, Iload(1)),
            (5, Bipush(26)),
            (7, IfIcmple(13)),
        ];
        count.extend(code[2..].iter().map(|(pc, op)| (pc + 6, op.clone())));
        count.extend([
            (21, Bipush(-32)),
            (23, Iand),
            (24, Iload(1)),
            (25, Bipush(31)),
            (27, Iand),
            (28, Ior),
            (29, I2b),
            (30, Ireturn),
        ]);
        assert_eq!(argument_guard(&count), Some(10..20));
        for (i, op) in [
            (1, Iflt(10)),
            (3, Bipush(27)),
            (4, IfIcmple(12)),
            (5, New("other/Error".into())),
            (9, Nop),
            (17, Nop),
        ] {
            let mut other = count.clone();
            other[i].1 = op;
            assert_eq!(argument_guard(&other), None);
        }
    }

    #[test]
    fn pitch_requires_exact_integer_offsets_and_power() {
        use Opcode::*;
        use cafebabe::constant_pool::{LiteralConstant::Double, Loadable::LiteralConstant};
        let call = |name: &'static str| {
            Invokestatic(MemberRef {
                class_name: "java/lang/Math".into(),
                name_and_type: NameAndType {
                    name: name.into(),
                    descriptor: "(DD)D".into(),
                },
            })
        };
        let code = [
            (0, Ldc2W(LiteralConstant(Double(2.0)))),
            (3, Iload(0)),
            (4, Bipush(12)),
            (6, Isub),
            (7, I2d),
            (8, Ldc2W(LiteralConstant(Double(12.0)))),
            (11, Ddiv),
            (12, call("pow")),
            (15, D2f),
            (16, Freturn),
        ];
        assert!(note_pitch(&code).is_some());
        for (i, op) in [(2, Bipush(11)), (3, Iadd), (6, Dmul), (7, call("max"))] {
            let mut other = code.clone();
            other[i].1 = op;
            assert!(note_pitch(&other).is_none());
        }
    }

    #[test]
    fn ease_requires_all_literal_squares_at_the_pinned_offsets() {
        use Opcode::*;
        use cafebabe::constant_pool::{LiteralConstant::Double, Loadable::LiteralConstant};
        let id = "net.minecraft.util.Ease.inOutCirc(F)F";
        let square = Ldc2W(LiteralConstant(Double(2.0)));
        let call = Invokestatic(MemberRef {
            class_name: "java/lang/Math".into(),
            name_and_type: NameAndType {
                name: "pow".into(),
                descriptor: "(DD)D".into(),
            },
        });
        let ops = vec![
            (15, square.clone()),
            (18, call.clone()),
            (43, square),
            (46, call.clone()),
        ];
        let prepare = |opcodes| ease_squares(id, &ByteCode { opcodes });
        let code = prepare(ops.clone()).unwrap();
        assert!(matches!(
            code.opcodes.as_slice(),
            [(15, Dup2), (18, Dmul), (43, Dup2), (46, Dmul)]
        ));
        for (i, replacement) in [
            (0, (15, Ldc2W(LiteralConstant(Double(3.0))))),
            (1, (18, Nop)),
            (2, (43, Dload(0))),
            (3, (47, call.clone())),
        ] {
            let mut other = ops.clone();
            other[i] = replacement;
            assert!(prepare(other).is_none());
        }
        let mut extra = ops;
        extra.push((50, call));
        assert!(prepare(extra).is_none());
    }

    #[test]
    fn double_rounding_matches_only_the_exact_jvm_descriptor() {
        assert!(lower::intrinsic("java.lang.Math.round(D)J").is_some());
        for id in [
            "java.lang.Math.round(D)I",
            "java.lang.Math.round(F)J",
            "other.Math.round(D)J",
            "java.lang.Math.pow(DD)D",
            "java.lang.Math.sin(D)D",
        ] {
            assert!(lower::intrinsic(id).is_none(), "{id}");
        }
    }

    #[test]
    fn position_constants_require_exact_static_final_declarations() {
        let width = |flags, owner: &'static str, descriptor: &'static str| {
            let fields = [FieldInfo {
                access_flags: flags,
                name: "PACKED_HORIZONTAL_LENGTH".into(),
                descriptor: FieldDescriptor {
                    dimensions: 0,
                    field_type: FieldType::Integer,
                },
                attributes: Vec::new(),
            }];
            PositionFields(&fields).read(&MemberRef {
                class_name: owner.into(),
                name_and_type: NameAndType {
                    name: fields[0].name.clone(),
                    descriptor: descriptor.into(),
                },
            })
        };
        let both = Field::STATIC | Field::FINAL;
        assert_eq!(width(both, BLOCK_POS, "I"), Some(26));
        assert_eq!(width(Field::STATIC, BLOCK_POS, "I"), None);
        assert_eq!(width(Field::FINAL, BLOCK_POS, "I"), None);
        assert_eq!(width(both, BLOCK_POS, "J"), None);
        assert_eq!(width(both, "mod/BlockPos", "I"), None);
    }
}
