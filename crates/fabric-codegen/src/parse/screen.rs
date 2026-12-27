//! Check per-screen accessors, callback signatures and Fabric's aggregation
//! rules separately. The event is replaced whenever a screen is initialized.
use super::{Behavior, Callback, Inspection, Member, Selection, Source, class_body};
use anyhow::{Context, Result, bail, ensure};
use heck::ToUpperCamelCase;

const FACTORY: &str = "net/fabricmc/fabric/impl/client/screen/ScreenEventFactory";
const MIXIN: &str = "net/fabricmc/fabric/mixin/screen/ScreenMixin";
const SCREEN: &str = "Lnet/minecraft/client/gui/screens/Screen;";

fn body(source: &Source, name: &str) -> Result<String> {
    let owner = class_body(source.tree.root_node(), &source.text, &source.owner)?;
    let method = owner
        .named_children(&mut owner.walk())
        .find(|n| {
            n.kind() == "method_declaration"
                && n.child_by_field_name("name")
                    .is_some_and(|v| &source.text[v.byte_range()] == name)
        })
        .and_then(|n| n.child_by_field_name("body"))
        .with_context(|| format!("missing method {}.{name}", source.owner))?;
    Ok(source.text[method.byte_range()]
        .split_whitespace()
        .collect())
}

impl Inspection<'_> {
    pub(crate) fn factories(&mut self, owner: &str, names: &[String]) -> Result<Vec<Member>> {
        let family = owner
            .strip_prefix("net.fabricmc.fabric.api.client.screen.v1.")
            .filter(|s| {
                matches!(
                    *s,
                    "ScreenEvents" | "ScreenKeyboardEvents" | "ScreenMouseEvents"
                )
            })
            .context("unknown screen event owner")?;
        let fields = self.matching(owner, names, Selection::Write { is_static: true })?;
        let source = self.source(&owner.replace('.', "/"))?;
        for field in &fields {
            let inner = field.name.to_upper_camel_case();
            ensure!(
                field.descriptor == crate::SCREEN_FACTORY_DESCRIPTOR
                    && field.java_type == format!("Event<{inner}>")
                    && body(source, &field.name)?.contains(&format!(
                        "ScreenExtensions.getExtensions(screen).fabric_get{inner}Event();"
                    )),
                "unrecognized screen accessor {}",
                field.name
            );
        }
        let init = body(self.source(MIXIN)?, "beforeInit")?;
        let (setup, _) = init
            .split_once("ScreenEvents.BEFORE_INIT.invoker()")
            .context("missing screen initializer")?;
        let factory = self.source(FACTORY)?;
        for name in names {
            let inner = name.to_upper_camel_case();
            let create = format!("create{inner}Event");
            ensure!(
                setup.contains(&format!("this.{name}Event=ScreenEventFactory.{create}();")),
                "{name} is not recreated before BEFORE_INIT"
            );
            let invoker = body(factory, &create)?;
            ensure!(
                invoker.contains(&format!(
                    "EventFactory.createArrayBacked({family}.{inner}.class,"
                )) && invoker.contains(&format!("for({family}.{inner}callback:callbacks)")),
                "unexpected screen invoker {create}"
            );
            if name.starts_with("allow") {
                ensure!(
                    invoker.contains(&format!("if(!callback.{name}("))
                        && invoker.ends_with(")){returnfalse;}}returntrue;});}"),
                    "invalid screen veto {name}"
                );
            } else if name.starts_with("afterMouse") {
                ensure!(
                    invoker.contains("booleanconsume=false;")
                        && invoker.contains(&format!("consume|=callback.{name}("))
                        && invoker.ends_with(",consume|consumed);}returnconsume;});}"),
                    "invalid screen consumption {name}"
                );
            } else {
                let action = if name == "remove" { "onRemove" } else { name };
                ensure!(
                    invoker.contains(&format!("callback.{action}(")),
                    "missing screen callback {action}"
                );
            }
        }
        Ok(fields)
    }

    pub(crate) fn check_factory(&mut self, field: &Member) -> Result<Callback> {
        let inner = field.name.to_upper_camel_case();
        let (sig, args) =
            self.callback_signature(&format!("{}${inner}", field.owner), &field.owner)?;
        ensure!(
            args.first().is_some_and(|p| p.descriptor == SCREEN)
                && args.iter().all(|p| !p.nullable),
            "invalid screen callback arguments"
        );
        let behavior = match sig.rsplit_once(')').map(|(_, ret)| ret) {
            Some("Z") if inner.starts_with("Allow") => Behavior::StopOnFalse,
            Some("Z")
                if inner.starts_with("AfterMouse")
                    && args
                        .last()
                        .is_some_and(|p| p.descriptor == "Z" && p.name == "consumed") =>
            {
                Behavior::Consume
            }
            Some("V") if !inner.starts_with("Allow") && !inner.starts_with("AfterMouse") => {
                Behavior::Ordered
            }
            _ => bail!("unexpected screen callback {inner} {sig}"),
        };
        Ok(Callback { args, behavior })
    }
}
