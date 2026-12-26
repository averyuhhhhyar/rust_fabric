use naga::{
    back::spv,
    front::wgsl,
    valid::{Capabilities, ValidationFlags, Validator},
};
use spirv::{Decoration, Op};

// Naga 31 decorates the private RayIntersection result of its generated
// helper as if it lived in a buffer. VUID-StandaloneSpirv-None-10684 forbids
// explicit layouts on Function variables. Only remove these decorations on
// that helper's result type. Preserve all block and push-constant layouts.
fn query_shader(words: &[u32]) -> Vec<u32> {
    let mut remaining = &words[5..];
    let mut instructions = Vec::new();
    let mut result_type = None;
    let mut intersections = Vec::new();
    let mut initializes = false;
    let mut proceeds = false;
    while let Some(&header) = remaining.first() {
        let count = (header >> 16) as usize;
        assert!(count > 0);
        let (inst, tail) = remaining.split_at(count);
        remaining = tail;
        let op = Op::from_u32(header & 0xffff).expect("known SPIR-V opcode");
        match op {
            Op::Function => result_type = Some(inst[1]),
            Op::FunctionEnd => result_type = None,
            Op::RayQueryGetIntersectionTypeKHR => {
                intersections.push(result_type.expect("intersection helper"));
            }
            Op::RayQueryInitializeKHR => initializes = true,
            Op::RayQueryProceedKHR => proceeds = true,
            _ => {}
        }
        instructions.push((op, inst));
    }
    assert!(initializes && proceeds && !intersections.is_empty());
    let mut fixed = words[..5].to_vec();
    for (op, inst) in instructions {
        if op == Op::MemberDecorate
            && intersections.contains(&inst[1])
            && matches!(
                Decoration::from_u32(inst[3]),
                Some(
                    Decoration::Offset
                        | Decoration::MatrixStride
                        | Decoration::ColMajor
                        | Decoration::RowMajor
                )
            )
        {
            continue;
        }
        fixed.extend_from_slice(inst);
    }
    fixed
}

fn main() {
    println!("cargo::rerun-if-changed=src/scene.wgsl");
    let source = include_str!("src/scene.wgsl");
    let module = wgsl::parse_str(source).unwrap_or_else(|e| panic!("{}", e.emit_to_string(source)));
    let info = Validator::new(
        ValidationFlags::all(),
        Capabilities::RAY_QUERY | Capabilities::IMMEDIATES,
    )
    .validate(&module)
    .expect("Vulkan ray query shader");
    let mut options = spv::Options {
        lang_version: (1, 5),
        flags: spv::WriterFlags::empty(),
        fake_missing_bindings: false,
        ..Default::default()
    };
    for binding in [0, 1] {
        options.binding_map.insert(
            naga::ResourceBinding { group: 0, binding },
            spv::BindingInfo {
                descriptor_set: 0,
                binding,
                binding_array_size: None,
                external_texture: false,
            },
        );
    }
    let shader = spv::write_vec(&module, &info, &options, None).expect("SPIR-V generation");
    let out = std::path::PathBuf::from(std::env::var_os("OUT_DIR").expect("cargo build directory"));
    std::fs::write(
        out.join("scene.spv"),
        query_shader(&shader)
            .into_iter()
            .flat_map(u32::to_le_bytes)
            .collect::<Vec<_>>(),
    )
    .expect("write SPIR-V");
}
