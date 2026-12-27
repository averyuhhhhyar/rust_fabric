//! Fabric builds a new Context on every reload. Register one plugin, then
//! attach just the selected modifiers once to each new context. No contexts,
//! model maps or resource identifiers are retained across reloads.
use super::{BTreeMap, Event, Layout, Plan, Write};

/// Called only inside NativeBridge.install. Rust accepts model subscriptions
/// exclusively on the client initializer thread before the plugin list freezes.
pub fn model_adapters(plan: &Plan, helpers: &mut Vec<String>) -> BTreeMap<i32, i32> {
    let mut ids = BTreeMap::new();
    let mut setup = String::new();
    let mut blocks = false;
    for e in plan.events.iter().filter(|e| e.model_factory.is_some()) {
        blocks |= e.name.starts_with("MODIFY_BLOCK_MODEL_");
        let bit = 1i32 << ids.len();
        ids.insert(e.id, bit);
        let handler = render(e, plan.layout);
        writeln!(
            setup,
            "                    if ((enabled & {bit}) != 0) {handler}"
        )
        .unwrap();
    }
    if !ids.is_empty() {
        helpers.push(format!(r#"        private static volatile int modelMask;
        private static void enableModel(int bit) {{
            if (modelMask == 0) {{
                net.fabricmc.fabric.api.client.model.loading.v1.ModelLoadingPlugin.register(plugin -> {{
                    int enabled = modelMask;
{setup}                }});
            }}
            modelMask |= bit;
        }}"#));
        if blocks {
            helpers.push(r#"        // Keep the particle material, but emit no material flags or parts.
        private static final class HiddenBlock implements net.minecraft.client.renderer.block.dispatch.BlockStateModel {
            private final net.minecraft.client.resources.model.sprite.Material.Baked particle;

            HiddenBlock(net.minecraft.client.renderer.block.dispatch.BlockStateModel source) {
                particle = source.particleMaterial();
            }

            @Override public void collectParts(net.minecraft.util.RandomSource random,
                    java.util.List<net.minecraft.client.renderer.block.dispatch.BlockStateModelPart> output) {}
            @Override public net.minecraft.client.resources.model.sprite.Material.Baked particleMaterial() { return particle; }
            @Override public int materialFlags() { return 0; }
        }"#.to_owned());
        }
    }
    ids
}

pub(super) fn render(event: &Event, layout: Layout) -> String {
    let name = event.model_factory.as_ref().unwrap();
    let key = if name.starts_with("modifyBlock") {
        "net.minecraft.core.registries.BuiltInRegistries.BLOCK.getKey(context.state().getBlock())"
    } else if name.starts_with("modifyItem") {
        "context.itemId()"
    } else {
        "context.id()"
    };
    let params = format!(
        "({} | Integer.MIN_VALUE), {key}.toString(){}{}",
        event.id,
        ", null".repeat(layout.objects - 1),
        ", 0L".repeat(layout.scalars)
    );
    let effect = match name.as_str() {
        "modifyModelOnLoad" => {
            r#"case 1, 2 -> new net.fabricmc.fabric.api.client.model.loading.v1.wrapper.WrapperUnbakedModel(model) {
                                @Override public Boolean ambientOcclusion() { return action == 1; }
                            };"#
        }
        "modifyBlockModelOnLoad" | "modifyBlockModelBeforeBake" => {
            r#"case 1 -> new net.fabricmc.fabric.api.client.model.loading.v1.wrapper.WrapperUnbakedRootBlockStateModel(model) {
                                @Override public Object visualEqualityGroup(net.minecraft.world.level.block.state.BlockState state) { return this; }
                                @Override public net.minecraft.client.renderer.block.dispatch.BlockStateModel bake(
                                        net.minecraft.world.level.block.state.BlockState state,
                                        net.minecraft.client.resources.model.ModelBaker baker) {
                                    return new HiddenBlock(super.bake(state, baker));
                                }
                            };"#
        }
        "modifyBlockModelAfterBake" => "case 1 -> new HiddenBlock(model);",
        "modifyItemModelOnLoad" => {
            r#"case 1 -> new net.minecraft.client.renderer.item.ClientItem(
                                new net.minecraft.client.renderer.item.EmptyModel.Unbaked(), model.properties(), model.registrySwapper());"#
        }
        "modifyItemModelBeforeBake" => {
            "case 1 -> new net.minecraft.client.renderer.item.EmptyModel.Unbaked();"
        }
        "modifyItemModelAfterBake" => {
            "case 1 -> net.minecraft.client.renderer.item.EmptyModel.INSTANCE;"
        }
        _ => unreachable!("checked model event"),
    };
    format!(
        r#"plugin.{name}().register((model, context) -> {{
                        int action = fire({params});
                        return switch (action) {{
                            case 0 -> model;
                            {effect}
                            default -> throw new LinkageError("Invalid Rust model action");
                        }};
                    }});"#
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::usage::{Mode, Selection};
    use std::collections::BTreeSet;
    #[test]
    fn only_one_plugin_and_only_selected_models() -> anyhow::Result<()> {
        let all = crate::events();
        let models = all
            .iter()
            .filter(|e| e.model_factory.is_some())
            .collect::<Vec<_>>();
        assert_eq!(models.len(), 7);
        let mut helpers = vec![];
        for model in &models {
            let one = Selection::new(Mode::Selected, BTreeSet::from([model.key()])).plan()?;
            assert_eq!((one.layout.objects, one.layout.scalars), (1, 0));
            assert_eq!(model_adapters(&one, &mut helpers).len(), 1);
            let java = helpers.join("\n");
            assert_eq!(java.matches("ModelLoadingPlugin.register(").count(), 1);
            assert_eq!(java.matches("fire(").count(), 1);
            assert!(java.contains(" | Integer.MIN_VALUE)"));
            assert_eq!(
                java.contains("class HiddenBlock"),
                model.name.starts_with("MODIFY_BLOCK_")
            );
            helpers.clear();
        }
        let whole =
            Selection::new(Mode::Selected, models.iter().map(|e| e.key()).collect()).plan()?;
        let bits = model_adapters(&whole, &mut helpers);
        assert_eq!(bits.values().copied().collect::<BTreeSet<_>>().len(), 7);
        assert_eq!(
            helpers
                .join("\n")
                .matches("ModelLoadingPlugin.register(")
                .count(),
            1
        );
        Ok(())
    }
}
