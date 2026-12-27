//! Fabric methods exposed through a typed operation instead of a numbered
//! event. Every entry names one erased JVM signature. Keep the user-facing
//! search result and both coverage reports on this single list.
use super::ApiEntry;

/// A public factory used by an adapter with receiver or argument constraints.
pub struct EventAdapter {
    pub module: &'static str,
    pub owner: &'static str,
    pub method: &'static str,
    parameters: &'static str,
    pub is_static: bool,
    pub key: &'static str,
    pub rust: &'static str,
}

impl EventAdapter {
    /// The complete method name and descriptor, as stored by the JVM catalog.
    pub fn signature(&self) -> String {
        format!(
            "{}{}Lnet/fabricmc/fabric/api/event/Event;",
            self.method, self.parameters
        )
    }

    pub(super) fn entry(&self) -> ApiEntry {
        ApiEntry {
            key: self.key.to_owned(),
            rust: self.rust.to_owned(),
            java: format!("{}.{}", self.owner, self.signature()),
            module: self.module.to_owned(),
            behavior: None,
        }
    }
}

const fn custom(
    method: &'static str,
    parameters: &'static str,
    key: &'static str,
    rust: &'static str,
) -> EventAdapter {
    EventAdapter {
        module: "fabric-api-base",
        owner: "net.fabricmc.fabric.api.event.EventFactory",
        method,
        parameters,
        is_static: true,
        key,
        rust,
    }
}

/// Search hints describe what the helper actually exposes. They do not
/// imply access to a raw Java event or to other overloads of the same name.
pub const EVENT_ADAPTERS: &[EventAdapter] = &[
    custom(
        "create",
        "(Ljava/lang/Class;)",
        "adapter.custom_event.notify",
        r#"#[fabric::custom_event(class = "example.Change")] on a void listener"#,
    ),
    custom(
        "create",
        "(Ljava/lang/Class;Lnet/fabricmc/fabric/api/event/EventFactory$Behavior;)",
        "adapter.custom_event.behavior",
        r#"#[fabric::custom_event(class = "example.Allow", behavior = "stop_on_false")]"#,
    ),
    custom(
        "create",
        concat!(
            "(Ljava/lang/Class;Lnet/fabricmc/fabric/api/event/EventFactory$Behavior;",
            "Lnet/fabricmc/fabric/api/event/EventFactory$ExceptionHandling;)"
        ),
        "adapter.custom_event.exceptions",
        r#"#[fabric::custom_event(class = "example.Change", exceptions = "add_suppressed")]"#,
    ),
    custom(
        "createArrayBacked",
        "(Ljava/lang/Class;Ljava/util/function/Function;)",
        "adapter.custom_event.array",
        r#"#[fabric::custom_event(class = "example.Change", factory = "array")]"#,
    ),
    custom(
        "createArrayBacked",
        "(Ljava/lang/Class;Ljava/lang/Object;Ljava/util/function/Function;)",
        "adapter.custom_event.direct",
        r#"#[fabric::custom_event(class = "example.Change", factory = "direct")]"#,
    ),
    custom(
        "createWithPhases",
        "(Ljava/lang/Class;Ljava/util/function/Function;[Lnet/minecraft/resources/Identifier;)",
        "adapter.custom_event.phases",
        r#"#[fabric::custom_event(class = "example.Change", phases = "example:early,fabric:default")]"#,
    ),
    EventAdapter {
        module: "fabric-creative-tab-api-v1",
        owner: "net.fabricmc.fabric.api.creativetab.v1.CreativeModeTabEvents",
        method: "modifyOutputEvent",
        parameters: "(Lnet/minecraft/resources/ResourceKey;)",
        is_static: true,
        key: "adapter.tab_output",
        rust: "fabric::content::CreativeTab::modify(TabPlacement, TabVisibility, &[ItemKey])",
    },
    EventAdapter {
        module: "fabric-data-attachment-api-v1",
        owner: "net.fabricmc.fabric.api.attachment.v1.AttachmentTarget",
        method: "onAttachedSet",
        parameters: "(Lnet/fabricmc/fabric/api/attachment/v1/AttachmentType;)",
        is_static: false,
        key: "adapter.attachment_change",
        rust: "fabric::content::EntityAttachment::<T>::register_observed followed by AttachmentObserver::watch(&target)",
    },
    EventAdapter {
        module: "fabric-game-rule-api-v1",
        owner: "net.fabricmc.fabric.api.gamerule.v1.GameRuleEvents",
        method: "changeCallback",
        parameters: "(Lnet/minecraft/world/level/gamerules/GameRule;)",
        is_static: true,
        key: "content.rule_change",
        rust: "fabric::content::GameRuleBuilder::on_change(fn(T))",
    },
    EventAdapter {
        module: "fabric-registry-sync-v0",
        owner: "net.fabricmc.fabric.api.event.registry.RegistryEntryAddedCallback",
        method: "event",
        parameters: "(Lnet/minecraft/core/Registry;)",
        is_static: true,
        key: "adapter.registry_entry",
        rust: "fabric::content::registry_sync::RegistryEntryAddedCallback::event(Registries::ITEM).register",
    },
    EventAdapter {
        module: "fabric-registry-sync-v0",
        owner: "net.fabricmc.fabric.api.event.registry.RegistryIdRemapCallback",
        method: "event",
        parameters: "(Lnet/minecraft/core/Registry;)",
        is_static: true,
        key: "adapter.registry_remap",
        rust: "fabric::content::registry_sync::RegistryIdRemapCallback::event(Registries::ITEM).register",
    },
];

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    #[test]
    fn each_adapter_identifies_one_overload_and_one_rust_operation() -> anyhow::Result<()> {
        let api = crate::lookup("")?;
        let mut methods = BTreeSet::new();
        let mut keys = BTreeSet::new();
        for adapter in EVENT_ADAPTERS {
            assert!(methods.insert((adapter.owner, adapter.signature())));
            assert!(keys.insert(adapter.key));
            let mut matches = api.iter().filter(|a| a.key == adapter.key);
            let first = matches.next().unwrap();
            assert_eq!(
                first.java,
                format!("{}.{}", adapter.owner, adapter.signature())
            );
            assert_eq!(first.rust, adapter.rust);
            assert_eq!(first.module, adapter.module);
            assert!(matches.next().is_none());
        }
        assert_eq!(keys.len(), 11);
        assert_eq!(crate::lookup("EventFactory.createArrayBacked")?.len(), 2);
        Ok(())
    }
}
