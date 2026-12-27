//! The startup handshake leaves the FFM adapters unloaded. Verify their
//! generated symbol arguments at the lookup sites. This checks ABI consistency
//! for the generated templates and makes no claim about arbitrary bytecode.
use anyhow::{Context, Result, ensure};
use cafebabe::{
    ClassFile, MethodAccessFlags as Method,
    attributes::AttributeData,
    bytecode::Opcode::{self, *},
    constant_pool::{LiteralConstant, Loadable},
};

const PANAMA: &str = "()Ljava/lang/invoke/MethodHandle;";
const VULKAN: &str =
    "(Ljava/lang/String;Ljava/lang/foreign/FunctionDescriptor;)Ljava/lang/invoke/MethodHandle;";

fn code<'a, 'data>(
    class: &'a ClassFile<'data>,
    method: &str,
    descriptor: &str,
) -> Result<&'a [(usize, Opcode<'data>)]> {
    let m = class
        .methods
        .iter()
        .find(|m| {
            m.name == method
                && m.access_flags.contains(Method::STATIC)
                && m.descriptor.to_string() == descriptor
        })
        .with_context(|| format!("missing static {method}{descriptor}"))?;
    m.attributes
        .iter()
        .find_map(|a| match &a.data {
            AttributeData::Code(c) => c.bytecode.as_ref().map(|code| code.opcodes.as_slice()),
            _ => None,
        })
        .with_context(|| format!("missing bytecode for {method}"))
}

fn lookup<'a, 'data>(class: &'a ClassFile<'data>, descriptor: &str) -> Result<&'a Opcode<'data>> {
    let mut args = code(class, "link", descriptor)?
        .windows(2)
        .filter_map(|pair| match pair {
            [(_, arg), (_, Invokeinterface(call, 2))]
                if call.class_name == "java/lang/foreign/SymbolLookup"
                    && call.name_and_type.name == "findOrThrow"
                    && call.name_and_type.descriptor
                        == "(Ljava/lang/String;)Ljava/lang/foreign/MemorySegment;" =>
            {
                Some(arg)
            }
            _ => None,
        });
    let arg = args.next().context("missing Panama symbol lookup")?;
    ensure!(args.next().is_none(), "ambiguous Panama symbol lookup");
    Ok(arg)
}

fn literal(op: &Opcode<'_>, expected: &str) -> bool {
    matches!(op, Ldc(value) | LdcW(value)
        if matches!(value, Loadable::LiteralConstant(LiteralConstant::String(symbol)) if symbol == expected))
}

pub(super) fn wrapper(class: &ClassFile<'_>, owner: &str, id: &str) -> Result<()> {
    let symbol = format!("rustfabric_panama_{id}");
    ensure!(
        literal(lookup(class, PANAMA)?, &symbol),
        "missing native lookup {owner}.{symbol}"
    );
    Ok(())
}

pub(in crate::bridge) fn renderer(bytes: &[u8], owner: &str, symbol: &str) -> Result<()> {
    let class = cafebabe::parse_class(bytes)?;
    ensure!(
        *class.this_class == *owner && matches!(lookup(&class, VULKAN)?, Aload(0)),
        "invalid Vulkan link method in {owner}"
    );
    // Each generated initializer passes the name first, constructs a
    // FunctionDescriptor, calls link and stores the returned handle.
    let init = code(&class, "<clinit>", "()V")?;
    let device = format!("{symbol}_device");
    for (field, expected) in [("DEVICE", device.as_str()), ("RENDER", symbol)] {
        let valid = init
            .split_inclusive(|(_, op)| matches!(op, Putstatic(_)))
            .any(|ops| {
                let [(_, name), .., (_, Invokestatic(call)), (_, Putstatic(dest))] = ops else {
                    return false;
                };
                literal(name, expected)
                    && call.class_name == owner
                    && call.name_and_type.name == "link"
                    && call.name_and_type.descriptor == VULKAN
                    && dest.class_name == owner
                    && dest.name_and_type.name == field
                    && dest.name_and_type.descriptor == "Ljava/lang/invoke/MethodHandle;"
            });
        ensure!(
            valid,
            "missing Vulkan lookup {owner}.{field} for {expected}"
        );
    }
    Ok(())
}
