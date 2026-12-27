//! Verify each plugin factory, its modification SAM and the chained result.
//! The Java loader owns the models. Rust receives an identifier, never an
//! unbaked model, renderer or live registry object from a resource worker.
use super::{Behavior, Callback, Inspection, Member, Parameter, Selection};
use anyhow::{Result, ensure};
use heck::ToUpperCamelCase;

const API: &str = "net/fabricmc/fabric/api/client/model/loading/v1";
const IMPL: &str = "net/fabricmc/fabric/impl/client/model/loading/ModelLoadingPluginContextImpl";

impl Inspection<'_> {
    pub(crate) fn model_factories(&mut self, owner: &str, names: &[String]) -> Result<Vec<Member>> {
        let plugin = format!("{API}/ModelLoadingPlugin");
        ensure!(
            owner.replace('.', "/") == format!("{plugin}$Context"),
            "unexpected model plugin"
        );
        let register = self.matching(
            &plugin,
            &["register".into()],
            Selection::Write { is_static: true },
        )?;
        ensure!(
            register.len() == 1 && register[0].descriptor == format!("(L{plugin};)V"),
            "model registration changed"
        );
        let fields = self.members(owner, names, false)?;
        let implementation = self
            .source(IMPL)?
            .text
            .split_whitespace()
            .collect::<String>();
        for f in &fields {
            let inner = f
                .java_type
                .strip_prefix("Event<ModelModifier.")
                .and_then(|s| s.strip_suffix('>'));
            ensure!(
                f.descriptor == crate::MODEL_FACTORY_DESCRIPTOR && inner.is_some(),
                "wrong model event type {}",
                f.name
            );
            let inner = inner.ok_or_else(|| anyhow::anyhow!("unexpected modifier type"))?;
            ensure!(
                matches!(
                    inner,
                    "OnLoad"
                        | "OnLoadBlock"
                        | "BeforeBakeBlock"
                        | "AfterBakeBlock"
                        | "OnLoadItem"
                        | "BeforeBakeItem"
                        | "AfterBakeItem"
                ),
                "unknown modifier {inner}"
            );
            let (kind, stage) = if let Some(phase) = inner.strip_suffix("Block") {
                ("Block", phase)
            } else if let Some(phase) = inner.strip_suffix("Item") {
                ("Item", phase)
            } else {
                ("", inner)
            };
            let method = format!("modifyModel{stage}");
            let name = format!("modify{kind}Model{stage}");
            let field = format!(
                "{}{}Modifiers",
                stage[0..1].to_ascii_lowercase(),
                &inner[1..]
            );
            ensure!(name==f.name && !stage.is_empty()
                && implementation.contains(&format!("{name}(){{return{field};}}"))
                && implementation.contains(&format!("{field}=EventFactory.createWithPhases(ModelModifier.{inner}.class,"))
                && implementation.contains(&format!("for(ModelModifier.{inner}modifier:modifiers){{try{{model=modifier.{method}(model,context);")),
                "unrecognized model modifier {}",f.name);
        }
        Ok(fields)
    }

    pub(crate) fn check_model(&mut self, field: &Member) -> Result<Callback> {
        let owner = format!("{API}/ModelModifier");
        let name = field.name.to_upper_camel_case();
        let inner = &field.java_type["Event<ModelModifier.".len()..field.java_type.len() - 1];
        let path = format!("{owner}${inner}");
        let (descriptor, args) = self.callback_signature(&path, &owner)?;
        let (model, accessor, accessor_type) = match name.as_str() {
            "ModifyModelOnLoad" => ("resources/model/UnbakedModel", "id", "resources/Identifier"),
            "ModifyBlockModelOnLoad" | "ModifyBlockModelBeforeBake" => (
                "renderer/block/dispatch/BlockStateModel$UnbakedRoot",
                "state",
                "world/level/block/state/BlockState",
            ),
            "ModifyBlockModelAfterBake" => (
                "renderer/block/dispatch/BlockStateModel",
                "state",
                "world/level/block/state/BlockState",
            ),
            "ModifyItemModelOnLoad" => {
                ("renderer/item/ClientItem", "itemId", "resources/Identifier")
            }
            "ModifyItemModelBeforeBake" => (
                "renderer/item/ItemModel$Unbaked",
                "itemId",
                "resources/Identifier",
            ),
            "ModifyItemModelAfterBake" => {
                ("renderer/item/ItemModel", "itemId", "resources/Identifier")
            }
            _ => anyhow::bail!("unknown model modifier {name}"),
        };
        let model = format!("Lnet/minecraft/client/{model};");
        ensure!(
            descriptor == format!("({model}L{path}$Context;){model}")
                && args.iter().all(|a| !a.nullable),
            "model signature changed on {path}"
        );
        let access = self.members(&format!("{path}$Context"), &[accessor.into()], false)?;
        ensure!(
            access.len() == 1
                && access[0].descriptor == format!("()Lnet/minecraft/{accessor_type};")
                && !access[0].nullable,
            "model key accessor changed"
        );
        Ok(Callback {
            args: vec![Parameter {
                descriptor: "Ljava/lang/String;".into(),
                name: "id".into(),
                nullable: false,
                view: None,
            }],
            behavior: if inner == "OnLoad" {
                Behavior::ModelOcclusion
            } else {
                Behavior::ModelGeometry
            },
        })
    }
}
