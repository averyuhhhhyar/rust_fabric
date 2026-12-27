//! JDK 25 downcalls. An explicit segment overload lets hot callers reuse a
//! confined arena without imposing its borrowing rules on ordinary arrays.
use crate::hooks::{Hook, Signature};

fn layout(name: &str) -> String {
    format!("JAVA_{}", name.to_ascii_uppercase())
}

fn descriptor(sig: &Signature) -> String {
    let mut layouts = vec!["JAVA_INT".into()]; // C status return
    if sig.result != "void" {
        layouts.push("ADDRESS".into());
    }
    for name in &sig.params {
        if name.ends_with("[]") {
            layouts.extend(["ADDRESS".into(), "JAVA_INT".into()]);
        } else {
            layouts.push(layout(name));
        }
    }
    layouts.join(", ")
}

fn method(id: &str, ns: &str, hook: &Hook, sig: &Signature, direct: bool) -> String {
    let mut params = Vec::new();
    let mut values = Vec::new();
    let mut preflight = String::new();
    let mut setup = String::new();
    let mut copy_back = String::new();
    let mut needs_arena = sig.result != "void";
    let mut finish = String::new();
    if needs_arena {
        let ty = layout(&sig.result);
        setup.push_str(&format!("var out = arena.allocate({ty});"));
        values.push("out".to_owned());
        finish = format!("return out.get({ty}, 0);");
    }
    for (i, name) in sig.params.iter().enumerate() {
        let Some(element) = name.strip_suffix("[]") else {
            params.push(format!("{name} a{i}"));
            values.push(format!("a{i}"));
            continue;
        };
        let ty = layout(element);
        let write = hook.writes(i);
        if direct {
            params.push(format!("MemorySegment a{i}"));
            values.push(format!("a{i}"));
            values.push(format!("{ns}.SegmentChecks.length(a{i}, {ty}, {write})"));
            continue;
        }
        needs_arena = true;
        params.push(format!("{name} a{i}"));
        // Check in argument order before staging any native copies. A
        // rejected late alias or null must not allocate the earlier arrays.
        preflight.push_str(&format!("int n{i} = a{i}.length;\n        "));
        for (j, prior) in sig.params[..i].iter().enumerate() {
            if name == prior && (write || hook.writes(j)) {
                preflight.push_str(&format!(
                    "if (a{j} == a{i} && n{i} != 0) throw new IllegalArgumentException(\"Aliased writable arrays\");\n        "
                ));
            }
        }
        // A conditional expression passed directly to invokeExact is
        // inferred as Object, even when both arms are MemorySegments.
        setup.push_str(&format!(
            "\n            MemorySegment segment{i} = n{i} == 0 ? MemorySegment.NULL : arena.allocateFrom({ty}, a{i});"
        ));
        values.push(format!("segment{i}"));
        values.push(format!("n{i}"));
        if write {
            copy_back.push_str(&format!(
                "\n            if (n{i} != 0) MemorySegment.copy(segment{i}, {ty}, 0, a{i}, 0, n{i});"
            ));
        }
    }
    let scope = if needs_arena {
        " (var arena = Arena.ofConfined())"
    } else {
        ""
    };
    let args = values.join(", ");
    let params = params.join(", ");
    let ret = &sig.result;
    let aliases = if direct {
        "\n            if (status == -3) throw new IllegalArgumentException(\"Overlapping native slices with a writer\");"
    } else {
        ""
    };
    format!(
        r#"
    public static {ret} call({params}) {{
        {preflight}try{scope} {{
            {setup}
            int status = (int) HANDLE.invokeExact({args});{aliases}
            if (status != 0) throw new IllegalStateException("Rust downcall {id} failed (" + status + ")");{copy_back}
            {finish}
        }} catch (RuntimeException | Error e) {{
            throw e;
        }} catch (Throwable e) {{
            throw new IllegalStateException("Invalid Panama adapter {id}", e);
        }}
    }}"#
    )
}

pub(super) fn wrapper(id: &str, ns: &str, hook: &Hook, sig: &Signature) -> String {
    let descriptor = descriptor(sig);
    let mut methods = method(id, ns, hook, sig, false);
    if hook.segment_name().is_some() {
        methods.push_str(&method(id, ns, hook, sig, true));
    }
    format!(
        r#"
import java.lang.foreign.*;
import java.lang.invoke.MethodHandle;
import static java.lang.foreign.ValueLayout.*;

public final class H{id} {{
    private H{id}() {{}}
    private static final MethodHandle HANDLE = link();
    @SuppressWarnings("restricted")
    private static MethodHandle link() {{
        {ns}.NativeBridge.ensureLoaded();
        return Linker.nativeLinker().downcallHandle(
            SymbolLookup.loaderLookup().findOrThrow("rustfabric_panama_{id}"),
            FunctionDescriptor.of({descriptor}));
    }}{methods}
}}"#
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn array_validation_precedes_arena_allocation() -> anyhow::Result<()> {
        let hook: Hook = serde_json::from_value(serde_json::json!({
            "action": "export", "package": "test", "function": "encode",
            "signature": "([C[CI)I",
            "options": {"class": "dev.example.TextWindows", "abi": "panama", "writes": "1"}
        }))?;
        let sig = Signature::parse(&hook.signature)?;
        let source = method("encode", "dev.example", &hook, &sig, false);
        let (checks, body) = source
            .split_once("try (var arena = Arena.ofConfined())")
            .unwrap();
        assert!(checks.contains("a0.length"));
        assert!(checks.contains("a1.length"));
        assert!(checks.contains("a0 == a1"));
        assert!(!checks.contains("allocate"));
        assert_eq!(body.matches("arena.allocateFrom(JAVA_CHAR").count(), 2);
        assert_eq!(body.matches("MemorySegment.copy(").count(), 1);
        Ok(())
    }
}
