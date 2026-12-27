//! Translate a closed primitive JVM control-flow graph into typed Rust locals.
//! Branch targets share stack slots, so the emitted code needs no interpreter,
//! allocations, dynamic values, or Java references at run time.
use super::{Method, PositionFields, reference};
use anyhow::{Context, Result, bail, ensure};
use cafebabe::{
    attributes::CodeData,
    bytecode::Opcode,
    constant_pool::{LiteralConstant, Loadable},
};
use data_encoding::HEXLOWER;
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};

pub fn symbol(id: &str) -> String {
    format!("s{}", HEXLOWER.encode(&Sha256::digest(id.as_bytes())[..10]))
}

pub fn pure_java(id: &str) -> bool {
    id.starts_with("java.lang.Math.") && !id.contains(".random(") || intrinsic(id).is_some()
}

/// Exact intrinsics only. In particular, platform libm transcendental
/// functions can differ from HotSpot, even on the same processor.
pub fn intrinsic(id: &str) -> Option<&'static str> {
    Some(match id {
        "java.lang.Math.abs(I)I" | "java.lang.Math.abs(J)J" =>"@a.wrapping_abs()",
        "java.lang.Math.abs(F)F" | "java.lang.Math.abs(D)D"=>"@a.abs()",
        "java.lang.Math.min(II)I" | "java.lang.Math.min(JJ)J"=>"@a.min(@b)",
        "java.lang.Math.max(II)I" | "java.lang.Math.max(JJ)J"=>"@a.max(@b)",
        "java.lang.Math.max(DD)D" | "java.lang.Math.max(FF)F" =>
            "if @a.is_nan() || (!@b.is_nan() && @a.total_cmp(&@b).is_ge()) { @a } else { @b }",
        "java.lang.Math.min(DD)D" | "java.lang.Math.min(FF)F" =>
            "if @a.is_nan() || (!@b.is_nan() && @a.total_cmp(&@b).is_le()) { @a } else { @b }",
        "java.lang.Math.floor(D)D"=>"@a.floor()",
        "java.lang.Math.ceil(D)D"=>"@a.ceil()",
        "java.lang.Math.sqrt(D)D"=>"@a.sqrt()",
        "java.lang.Math.signum(D)D" | "java.lang.Math.signum(F)F"=>"if @a == 0.0 { @a } else { @a.signum() }",
        "java.lang.Math.round(F)I"=>"(f64::from(@a) + 0.5).floor() as i32",
        // Truncate first so the nearest double below 0.5 stays below the tie.
        // The cast saturates and maps NaN to zero. Only |x| < 2^52 can
        // have a fractional part, so the signed adjustment cannot overflow.
        "java.lang.Math.round(D)J" =>
            "{ let fraction = @a.fract(); @a as i64 + i64::from(fraction >= 0.5) - i64::from(fraction < -0.5) }",
        "java.lang.Math.clamp(FFF)F" | "java.lang.Math.clamp(DDD)D" =>
          "if @b.is_nan() || @c.is_nan() || @b.total_cmp(&@c).is_gt() { return Err(StaticError::InvalidBounds); }
           else if @a.is_nan() { @a } else if @a.total_cmp(&@b).is_lt() { @b }
           else if @a.total_cmp(&@c).is_gt() { @c } else { @a }",
        "java.lang.Math.clamp(JII)I" =>
          "if @b>@c { return Err(StaticError::InvalidBounds); } else { @a.clamp(i64::from(@b),i64::from(@c)) as i32 }",
        "java.lang.Math.floorDiv(II)I" | "java.lang.Math.floorDiv(JJ)J" =>
          "{if @b==0 {return Err(StaticError::DivisionByZero);} let q=@a.wrapping_div(@b);
            if (@a ^ @b)<0 && @a.wrapping_rem(@b)!=0 {q.wrapping_sub(1)} else {q}}",
        "java.lang.Math.floorMod(II)I" | "java.lang.Math.floorMod(JJ)J" =>
          "{if @b==0 {return Err(StaticError::DivisionByZero);} let r=@a.wrapping_rem(@b);
            if (@a ^ @b)<0 && r!=0 {r.wrapping_add(@b)} else {r}}",
        // Java 25's two whitespace sets differ on non-breaking spaces and
        // control characters. Keep the pinned semantics independent of Rust's
        // Unicode version. Out-of-range values and surrogates match neither.
        "java.lang.Character.isWhitespace(I)Z" =>
            "i32::from(matches!(@a, 0x09..=0x0d | 0x1c..=0x20 | 0x1680 | 0x2000..=0x2006 |
                                    0x2008..=0x200a | 0x2028..=0x2029 | 0x205f | 0x3000))",
        "java.lang.Character.isSpaceChar(I)Z" =>
            "i32::from(matches!(@a, 0x20 | 0xa0 | 0x1680 | 0x2000..=0x200a |
                                    0x2028..=0x2029 | 0x202f | 0x205f | 0x3000))",
        "java.lang.Float.intBitsToFloat(I)F"=>"f32::from_bits(@a as u32)",
        "java.lang.Float.floatToIntBits(F)I"=>"if @a.is_nan() {0x7fc00000} else {@a.to_bits() as i32}",
        "java.lang.Double.doubleToRawLongBits(D)J"=>"@a.to_bits() as i64",
        "java.lang.Double.longBitsToDouble(J)D"=>"f64::from_bits(@a as u64)",
        "java.lang.Double.isInfinite(D)Z"=>"i32::from(@a.is_infinite())",
        _=>return None,
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Int,
    Long,
    Float,
    Double,
}
use Kind::*;
impl Kind {
    fn from(c: u8) -> Result<Self> {
        Ok(match c {
            b'I' | b'B' | b'Z' | b'S' | b'C' => Int,
            b'J' => Long,
            b'F' => Float,
            b'D' => Double,
            _ => bail!("unsupported JVM value"),
        })
    }
    fn ty(self) -> &'static str {
        match self {
            Int => "i32",
            Long => "i64",
            Float => "f32",
            Double => "f64",
        }
    }
    fn wide(self) -> bool {
        matches!(self, Long | Double)
    }
}

#[derive(Default)]
struct Block {
    types: Vec<Kind>,
    statements: String,
}
#[derive(Default)]
struct Function {
    bindings: BTreeMap<String, &'static str>,
    incoming: BTreeMap<usize, Vec<Kind>>,
    queue: BTreeSet<usize>,
}

impl Function {
    fn branch(&mut self, pc: usize, delta: i32, stack: &[Kind]) -> Result<usize> {
        let next = pc
            .checked_add_signed(delta as isize)
            .context("invalid branch target")?;
        if let Some(previous) = self.incoming.get(&next) {
            ensure!(stack == previous, "inconsistent stack at merge");
        } else {
            self.incoming.insert(next, stack.to_owned());
            self.queue.insert(next);
        }
        Ok(next)
    }
    fn bind(&mut self, kind: Kind, loc: impl std::fmt::Display) -> String {
        let name = format!("{}_{}", kind.ty(), loc);
        self.bindings.insert(name.clone(), kind.ty());
        name
    }
    fn push(&mut self, b: &mut Block, kind: Kind, expression: impl std::fmt::Display) {
        let dst = self.bind(kind, format_args!("s{}", b.types.len()));
        b.types.push(kind);
        b.statements.push_str(&format!("{dst}={expression};\n"));
    }
}

impl Block {
    fn pop(&mut self, kind: Kind) -> Result<String> {
        ensure!(self.types.pop() == Some(kind), "invalid JVM stack");
        Ok(format!("{}_s{}", kind.ty(), self.types.len()))
    }
    fn branch(&mut self, f: &mut Function, pc: usize, delta: i32, condition: &str) -> Result<()> {
        let to = f.branch(pc, delta, &self.types)?;
        self.statements
            .push_str(&format!("if {condition} {{block={to};continue;}}\n"));
        Ok(())
    }
}

fn arithmetic(op: &Opcode<'_>) -> Option<(Kind, Kind, &'static str)> {
    use Opcode::*;
    Some(match op {
        Iadd => (Int, Int, "@a.wrapping_add(@b)"),
        Ladd => (Long, Long, "@a.wrapping_add(@b)"),
        Isub => (Int, Int, "@a.wrapping_sub(@b)"),
        Lsub => (Long, Long, "@a.wrapping_sub(@b)"),
        Imul => (Int, Int, "@a.wrapping_mul(@b)"),
        Lmul => (Long, Long, "@a.wrapping_mul(@b)"),
        Idiv => (
            Int,
            Int,
            "if @b==0{return Err(StaticError::DivisionByZero)}else{@a.wrapping_div(@b)}",
        ),
        Ldiv => (
            Long,
            Long,
            "if @b==0{return Err(StaticError::DivisionByZero)}else{@a.wrapping_div(@b)}",
        ),
        Irem => (
            Int,
            Int,
            "if @b==0{return Err(StaticError::DivisionByZero)}else{@a.wrapping_rem(@b)}",
        ),
        Lrem => (
            Long,
            Long,
            "if @b==0{return Err(StaticError::DivisionByZero)}else{@a.wrapping_rem(@b)}",
        ),
        Ishl => (Int, Int, "@a.wrapping_shl(@b as u32)"),
        Lshl => (Long, Int, "@a.wrapping_shl(@b as u32)"),
        Ishr => (Int, Int, "@a.wrapping_shr(@b as u32)"),
        Lshr => (Long, Int, "@a.wrapping_shr(@b as u32)"),
        Iushr => (Int, Int, "(@a as u32).wrapping_shr(@b as u32) as i32"),
        Lushr => (Long, Int, "(@a as u64).wrapping_shr(@b as u32) as i64"),
        Ixor => (Int, Int, "@a^@b"),
        Lxor => (Long, Long, "@a^@b"),
        Ior => (Int, Int, "@a|@b"),
        Lor => (Long, Long, "@a|@b"),
        Iand => (Int, Int, "@a&@b"),
        Land => (Long, Long, "@a&@b"),
        Fadd => (Float, Float, "@a+@b"),
        Dadd => (Double, Double, "@a+@b"),
        Fsub => (Float, Float, "@a-@b"),
        Dsub => (Double, Double, "@a-@b"),
        Fmul => (Float, Float, "@a*@b"),
        Dmul => (Double, Double, "@a*@b"),
        Fdiv => (Float, Float, "@a/@b"),
        Ddiv => (Double, Double, "@a/@b"),
        Frem => (Float, Float, "@a%@b"),
        Drem => (Double, Double, "@a%@b"),
        _ => return None,
    })
}
fn conversion(op: &Opcode<'_>) -> Option<(Kind, Kind, &'static str)> {
    use Opcode::*;
    Some(match op {
        I2b => (Int, Int, "@a as i8 as i32"),
        I2s => (Int, Int, "@a as i16 as i32"),
        I2c => (Int, Int, "@a as u16 as i32"),
        I2l => (Int, Long, "@a as i64"),
        I2d => (Int, Double, "@a as f64"),
        I2f => (Int, Float, "@a as f32"),
        L2i => (Long, Int, "@a as i32"),
        L2d => (Long, Double, "@a as f64"),
        L2f => (Long, Float, "@a as f32"),
        D2f => (Double, Float, "@a as f32"),
        D2i => (Double, Int, "@a as i32"),
        D2l => (Double, Long, "@a as i64"),
        F2d => (Float, Double, "@a as f64"),
        F2i => (Float, Int, "@a as i32"),
        F2l => (Float, Long, "@a as i64"),
        Ineg => (Int, Int, "@a.wrapping_neg()"),
        Lneg => (Long, Long, "@a.wrapping_neg()"),
        Dneg => (Double, Double, "-@a"),
        Fneg => (Float, Float, "-@a"),
        _ => return None,
    })
}
fn comparison(op: &Opcode<'_>) -> Option<(i32, bool, &'static str)> {
    use Opcode::*;
    Some(match op {
        Ifeq(j) => (*j, false, "=="),
        Ifne(j) => (*j, false, "!="),
        Ifle(j) => (*j, false, "<="),
        Ifge(j) => (*j, false, ">="),
        Ifgt(j) => (*j, false, ">"),
        Iflt(j) => (*j, false, "<"),
        IfIcmpeq(j) => (*j, true, "=="),
        IfIcmpne(j) => (*j, true, "!="),
        IfIcmple(j) => (*j, true, "<="),
        IfIcmpge(j) => (*j, true, ">="),
        IfIcmpgt(j) => (*j, true, ">"),
        IfIcmplt(j) => (*j, true, "<"),
        _ => return None,
    })
}

fn literal(v: &Loadable<'_>) -> Result<(Kind, String)> {
    use LiteralConstant::*;
    let Loadable::LiteralConstant(value) = v else {
        bail!("non-numeric constant")
    };
    Ok(match value {
        Integer(v) => (Int, v.to_string()),
        Long(v) => (Kind::Long, v.to_string()),
        Float(v) => (Kind::Float, format!("f32::from_bits({})", v.to_bits())),
        Double(v) => (Kind::Double, format!("f64::from_bits({})", v.to_bits())),
        _ => bail!("string constant"),
    })
}

fn call(f: &mut Function, b: &mut Block, m: &cafebabe::constant_pool::MemberRef<'_>) -> Result<()> {
    let id = reference(m);
    let desc = m.name_and_type.descriptor.as_bytes();
    let mut args = desc[1..desc.len() - 2]
        .iter()
        .rev()
        .map(|&c| b.pop(Kind::from(c)?))
        .collect::<Result<Vec<_>>>()?;
    args.reverse();
    let expression = if let Some(expr) = intrinsic(&id) {
        let mut expression = expr.to_owned();
        for (key, arg) in ["@a", "@b", "@c"].into_iter().zip(&args) {
            expression = expression.replace(key, arg);
        }
        expression
    } else {
        format!("{}({})?", symbol(&id), args.join(","))
    };
    f.push(b, Kind::from(desc[desc.len() - 1])?, expression);
    Ok(())
}

pub(super) fn translate(
    entry: &Method,
    code: &CodeData<'_>,
    fields: &PositionFields<'_>,
    replacement: Option<usize>,
) -> Result<String> {
    use Opcode::*;
    let mut f = Function::default();
    let desc = entry.descriptor.as_bytes();
    let ret = Kind::from(desc[desc.len() - 1])?;
    let mut slot = 0;
    let mut params = Vec::new();
    for &arg in &desc[1..desc.len() - 2] {
        let kind = Kind::from(arg)?;
        let name = f.bind(kind, slot);
        params.push(format!("mut {name}:{}", kind.ty()));
        f.bindings.remove(&name);
        slot += if kind.wide() { 2 } else { 1 };
    }
    let code = code.bytecode.as_ref().context("bytecode required")?;
    let mut blocks = String::new();
    f.branch(0, 0, &[])?;
    while let Some(start) = f.queue.pop_first() {
        let mut b = Block {
            types: f.incoming[&start].clone(),
            statements: String::new(),
        };
        let first = code
            .get_opcode_index(start)
            .context("bad instruction offset")?;
        let mut ended = false;
        for (pc, op) in &code.opcodes[first..] {
            if let Some((a, b_kind, expr)) = arithmetic(op) {
                let right = b.pop(b_kind)?;
                let left = b.pop(a)?;
                f.push(&mut b, a, expr.replace("@a", &left).replace("@b", &right));
                continue;
            }
            if let Some((from, to, expr)) = conversion(op) {
                let arg = b.pop(from)?;
                f.push(&mut b, to, expr.replace("@a", &arg));
                continue;
            }
            if let Some((delta, pair, cmp)) = comparison(op) {
                let right = if pair { b.pop(Int)? } else { "0".into() };
                let left = b.pop(Int)?;
                b.branch(&mut f, *pc, delta, &format!("{left}{cmp}{right}"))?;
                continue;
            }
            match op {
                Nop => (),
                IconstM1 => f.push(&mut b, Int, -1),
                Iconst0 => f.push(&mut b, Int, 0),
                Iconst1 => f.push(&mut b, Int, 1),
                Iconst2 => f.push(&mut b, Int, 2),
                Iconst3 => f.push(&mut b, Int, 3),
                Iconst4 => f.push(&mut b, Int, 4),
                Iconst5 => f.push(&mut b, Int, 5),
                Lconst0 => f.push(&mut b, Long, 0),
                Lconst1 => f.push(&mut b, Long, 1),
                Dconst0 => f.push(&mut b, Double, "0.0"),
                Dconst1 => f.push(&mut b, Double, "1.0"),
                Fconst0 => f.push(&mut b, Float, "0.0"),
                Fconst1 => f.push(&mut b, Float, "1.0"),
                Fconst2 => f.push(&mut b, Float, "2.0"),
                Bipush(v) => f.push(&mut b, Int, v),
                Sipush(v) => f.push(&mut b, Int, v),
                Getstatic(_) if replacement == Some(*pc) => {
                    // The pinned de Bruijn lookup returns the set bit index.
                    // Zero selects slot zero, so reduce 32 trailing zeros to 0.
                    ensure!(b.types.is_empty(), "unexpected operands at log2 lookup");
                    let input = f.bind(Int, 0);
                    b.statements.push_str(&format!(
                        "return Ok(({input}.trailing_zeros() & 31) as i32);"
                    ));
                    ended = true;
                    break;
                }
                Getstatic(field) => {
                    let value = fields.read(field).context("unverified static field")?;
                    let kind = Kind::from(field.name_and_type.descriptor.as_bytes()[0])?;
                    f.push(&mut b, kind, value);
                }
                Ldc(v) | LdcW(v) | Ldc2W(v) => {
                    let (k, l) = literal(v)?;
                    f.push(&mut b, k, l);
                }
                Iload(n) | Lload(n) | Dload(n) | Fload(n) | Istore(n) | Lstore(n) | Dstore(n)
                | Fstore(n) => {
                    let kind = match op {
                        Iload(_) | Istore(_) => Int,
                        Lload(_) | Lstore(_) => Long,
                        Dload(_) | Dstore(_) => Double,
                        _ => Float,
                    };
                    let var = f.bind(kind, n);
                    if matches!(op, Istore(_) | Lstore(_) | Dstore(_) | Fstore(_)) {
                        let value = b.pop(kind)?;
                        b.statements.push_str(&format!("{var}={value};\n"));
                    } else {
                        f.push(&mut b, kind, var);
                    }
                }
                Iinc(n, v) => {
                    let var = f.bind(Int, n);
                    b.statements
                        .push_str(&format!("{var}={var}.wrapping_add({v});\n"));
                }
                Dup | Dup2 => {
                    let top = *b.types.last().context("stack underflow")?;
                    let count = if matches!(op, Dup2) && !top.wide() {
                        2
                    } else {
                        1
                    };
                    let pos = b
                        .types
                        .len()
                        .checked_sub(count)
                        .context("stack underflow")?;
                    for i in pos..pos + count {
                        let ty = b.types[i];
                        f.push(&mut b, ty, format!("{}_s{i}", ty.ty()));
                    }
                }
                Lcmp | Dcmpl | Dcmpg | Fcmpl | Fcmpg => {
                    let kind = match op {
                        Lcmp => Long,
                        Dcmpg | Dcmpl => Double,
                        _ => Float,
                    };
                    let right = b.pop(kind)?;
                    let left = b.pop(kind)?;
                    let unordered = if matches!(op, Dcmpg | Fcmpg) { 1 } else { -1 };
                    f.push(&mut b,Int,format!("if {left}<{right} {{-1}} else if {left}>{right} {{1}} else if {left}=={right} {{0}} else {{{unordered}}}"));
                }
                New(_) if replacement == Some(*pc) => {
                    ensure!(b.types.is_empty(), "unexpected operands at argument guard");
                    b.statements
                        .push_str("return Err(StaticError::InvalidBounds);");
                    ended = true;
                    break;
                }
                Invokestatic(m) => call(&mut f, &mut b, m)?,
                Goto(delta) => {
                    let next = f.branch(*pc, *delta, &b.types)?;
                    b.statements.push_str(&format!("block={next};continue;"));
                    ended = true;
                    break;
                }
                Tableswitch(_) | Lookupswitch(_) => {
                    let key = b.pop(Int)?;
                    let (default, cases) = match op {
                        Tableswitch(t) => (
                            t.default,
                            t.jumps
                                .iter()
                                .enumerate()
                                .map(|(i, &delta)| (t.low + i as i32, delta))
                                .collect(),
                        ),
                        Lookupswitch(t) => (t.default, t.match_offsets.clone()),
                        _ => unreachable!(),
                    };
                    b.statements.push_str(&format!("block=match {key}{{"));
                    for (value, delta) in cases {
                        let next = f.branch(*pc, delta, &b.types)?;
                        b.statements.push_str(&format!("{value}=>{next},"));
                    }
                    let next = f.branch(*pc, default, &b.types)?;
                    b.statements.push_str(&format!("_=>{next}}};continue;"));
                    ended = true;
                    break;
                }
                Ireturn | Lreturn | Freturn | Dreturn => {
                    let value = b.pop(ret)?;
                    b.statements.push_str(&format!("return Ok({value});"));
                    ended = true;
                    break;
                }
                _ => bail!("unsupported instruction {op:?}"),
            }
        }
        ensure!(ended, "unterminated bytecode");
        blocks.push_str(&format!("{start}=>{{{}}},\n", b.statements));
    }
    let mut locals = String::new();
    for (name, ty) in f.bindings {
        if !params
            .iter()
            .any(|s| s.starts_with(&format!("mut {name}:")))
        {
            locals.push_str(&format!("let mut {name}:{ty}=Default::default();\n"));
        }
    }
    Ok(format!(
        "#[inline]\nfn {}({})->Result<{},StaticError>{{\n{locals}let mut block=0usize;loop{{match block{{{blocks}_=>unreachable!()}}}}}}\n",
        symbol(&entry.id()),
        params.join(","),
        ret.ty()
    ))
}
