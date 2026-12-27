//! Fabric owns listener ordering, snapshotting and invoker generation. The
//! interface initializer publishes exactly one Rust adapter per event, even
//! when consumers race to load the interface from different threads.
use crate::{
    hooks::{Hook, Signature},
    native::assets,
};
use anyhow::{Context, Result, bail, ensure};
use cafebabe::{
    ClassAccessFlags as Class, ClassFile, FieldAccessFlags as Field, MethodAccessFlags as Method,
};
use std::collections::BTreeSet;

const DEFAULT: &str = "fabric:default";

fn phase(id: &str) -> Result<String> {
    assets::identifier(id).with_context(|| format!("invalid event phase {id}"))?;
    Ok(if id == DEFAULT {
        "Event.DEFAULT_PHASE".to_owned()
    } else {
        format!(r#"Identifier.parse("{id}")"#)
    })
}

/// Java expressions for the identity value of each reduction, including
/// the unique parameter that flows through a chain of transformations.
fn identity(behavior: &str, sig: &Signature) -> Result<String> {
    let result = &sig.result;
    let empty = match behavior {
        "invoke_all" if result == "void" => "{}",
        "all_true" | "stop_on_false" if result == "boolean" => "true",
        "any_true" | "stop_on_true" if result == "boolean" => "false",
        "first_non_null" if result.contains('.') => "null",
        "chain" => {
            let mut indices = sig
                .params
                .iter()
                .enumerate()
                .filter(|(_, ty)| *ty == result);
            let (i, _) = indices
                .next()
                .context("a chain requires one argument of the return type")?;
            ensure!(indices.next().is_none(), "ambiguous event chain argument");
            return Ok(format!("a{i}"));
        }
        _ => bail!("unsupported custom event behavior {behavior} for return type {result}"),
    };
    Ok(empty.into())
}

fn factory(hook: &Hook, sig: &Signature, ty: &str) -> Result<(String, String)> {
    let policy = hook.get("behavior", "invoke_all");
    let empty = identity(policy, sig)?;
    let mut options = format!(
        "{ty}.class, EventFactory.Behavior.{}",
        policy.to_ascii_uppercase()
    );
    if let Some(exceptions) = hook.options.get("exceptions") {
        ensure!(
            matches!(
                exceptions.as_str(),
                "propagate" | "add_suppressed" | "suppress" | "suppress_and_log"
            ),
            "invalid custom event exception policy {exceptions}"
        );
        options.push_str(&format!(
            ", EventFactory.ExceptionHandling.{}",
            exceptions.to_ascii_uppercase()
        ));
    }
    let invoker = format!("EventFactory.invoker({options})");
    if let Some(phases) = hook.options.get("phases") {
        ensure!(
            !hook.options.contains_key("factory"),
            "phases select their own event factory"
        );
        let target = hook.get("phase", DEFAULT);
        let mut seen = BTreeSet::new();
        let mut identifiers = Vec::new();
        for id in phases.split(',').map(str::trim) {
            ensure!(seen.insert(id), "duplicate event phase {id}");
            identifiers.push(phase(id)?);
        }
        ensure!(
            seen.contains(DEFAULT),
            "custom event phases must include {DEFAULT}"
        );
        ensure!(
            seen.contains(target),
            "Rust listener phase {target} is missing from phases"
        );
        let phases = identifiers.join(", ");
        return Ok((
            format!("createWithPhases({ty}.class, {invoker}, {phases})"),
            format!("{}, ", phase(target)?),
        ));
    }
    ensure!(
        !hook.options.contains_key("phase"),
        "phase requires an ordered phases list"
    );
    let init = match hook.get("factory", "generated") {
        "generated"
            if !hook.options.contains_key("behavior")
                && !hook.options.contains_key("exceptions") =>
        {
            format!("create({ty}.class)")
        }
        "generated" => format!("create({options})"),
        "array" => format!("createArrayBacked({ty}.class, {invoker})"),
        "direct" => {
            // Fabric returns the sole listener verbatim. Do not silently
            // bypass a requested exception handler in this fast path.
            ensure!(
                hook.get("exceptions", "propagate") == "propagate",
                "a direct listener must propagate exceptions"
            );
            format!(
                "createArrayBacked({ty}.class, ({}) -> {empty}, {invoker})",
                sig.args()
            )
        }
        other => bail!("unknown custom event factory {other}"),
    };
    Ok((init, String::new()))
}

pub(super) fn render(hook: &Hook, sig: &Signature, wrapper: &str) -> Result<String> {
    let (_, ty) = hook
        .get("class", "")
        .rsplit_once('.')
        .context("missing custom event package")?;
    ensure!(
        !matches!(ty, "Event" | "EventFactory" | "Identifier"),
        "event type collides with a Fabric or Minecraft import"
    );
    let (factory, phase) = factory(hook, sig, ty)?;
    let method = hook.get("name", "");
    let ret = &sig.result;
    let args = sig.args();
    let params = sig.parameters();
    let give = if ret == "void" { "" } else { "return " };
    Ok(format!(
        r#"
import net.fabricmc.fabric.api.event.Event;
import net.fabricmc.fabric.api.event.EventFactory;
import net.minecraft.resources.Identifier;

@FunctionalInterface
public interface {ty} {{
    Event<{ty}> EVENT = createEvent();

    {ret} {method}({params});

    private static Event<{ty}> createEvent() {{
        Event<{ty}> event = EventFactory.{factory};
        event.register({phase}{wrapper}::call);
        return event;
    }}

    static {ret} fire({params}) {{
        {give}EVENT.invoker().{method}({args});
    }}
}}"#
    ))
}

pub(super) fn verify(hook: &Hook, class: &ClassFile<'_>) -> Result<()> {
    let method = hook.get("name", "");
    let matches = |name: &str, flags| {
        class.methods.iter().any(|m| {
            *m.name == *name
                && m.access_flags.contains(Method::PUBLIC | flags)
                && !m.access_flags.contains(Method::NATIVE)
                && m.descriptor.to_string() == hook.signature
        })
    };
    ensure!(
        class
            .access_flags
            .contains(Class::PUBLIC | Class::INTERFACE)
            && class.fields.iter().any(|f| *f.name == *"EVENT"
                && f.access_flags
                    .contains(Field::PUBLIC | Field::STATIC | Field::FINAL)
                && f.descriptor.to_string() == "Lnet/fabricmc/fabric/api/event/Event;")
            && matches(method, Method::ABSTRACT)
            && matches("fire", Method::STATIC),
        "incomplete custom event interface {}",
        hook.get("class", "")
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    fn generated(descriptor: &str, options: &[(&str, &str)]) -> Result<String> {
        let mut map = BTreeMap::from([
            ("class".into(), "dev.tests.Notice".into()),
            ("name".into(), "accept".into()),
        ]);
        map.extend(options.iter().map(|(k, v)| (k.to_string(), v.to_string())));
        let hook = Hook {
            action: "event".into(),
            package: "fixture".into(),
            function: "accept".into(),
            options: map,
            signature: descriptor.into(),
        };
        render(&hook, &Signature::parse(descriptor)?, "dev.tests.Adapter")
    }

    #[test]
    fn factories_use_fabric_reductions_and_one_native_listener() -> Result<()> {
        let behavior = ("behavior", "stop_on_false");
        let exception = ("exceptions", "add_suppressed");
        let order = ("phases", "demo:first, fabric:default, demo:last");
        let cases = [
            (Vec::new(), "create(Notice.class)"),
            (
                vec![("behavior", "invoke_all")],
                "create(Notice.class, EventFactory.Behavior.INVOKE_ALL)",
            ),
            (
                vec![exception],
                "EventFactory.ExceptionHandling.ADD_SUPPRESSED",
            ),
            (
                vec![("factory", "array")],
                "createArrayBacked(Notice.class, EventFactory.invoker(",
            ),
            (
                vec![("factory", "direct")],
                "createArrayBacked(Notice.class, () -> {}, ",
            ),
            (
                vec![order],
                "createWithPhases(Notice.class, EventFactory.invoker(",
            ),
        ];
        for (options, init) in cases {
            let java = generated("()V", &options)?;
            assert!(java.contains(init), "{java}");
            assert_eq!(java.matches("dev.tests.Adapter::call").count(), 1);
            assert!(java.contains("EVENT.invoker().accept();"));
            assert!(!java.contains("Object[]"));
        }
        let phases = generated("(I)Z", &[behavior, order, ("phase", "demo:last")])?;
        assert!(
            phases.contains(
                "event.register(Identifier.parse(\"demo:last\"), dev.tests.Adapter::call);"
            )
        );
        assert!(phases.contains("return EVENT.invoker().accept(a0);"));
        assert!(
            generated("(IJ)J", &[("behavior", "chain"), ("factory", "direct")])?
                .contains("(a0, a1) -> a1")
        );
        Ok(())
    }

    #[test]
    fn custom_events_reject_ambiguous_or_incompatible_abis() {
        for phases in [
            "demo:a",
            "fabric:default,fabric:default",
            "fabric:default,d:../e",
            "fabric:default,d:\"); throw new Error(); //",
        ] {
            assert!(generated("()V", &[("phases", phases)]).is_err());
        }
        for policy in [
            "first_non_null",
            "stop_on_true",
            "invoke_all",
            "chain",
            "other",
        ] {
            assert!(generated("(JJ)J", &[("behavior", policy)]).is_err());
        }
        for options in [
            vec![("phase", "demo:before")],
            vec![("phase", "demo:before"), ("phases", "fabric:default")],
            vec![("factory", "array"), ("phases", "fabric:default")],
            vec![("factory", "direct"), ("exceptions", "suppress")],
            vec![("exceptions", "abort")],
            vec![("factory", "map")],
        ] {
            assert!(generated("()V", &options).is_err());
        }
    }
}
