//! Cargo invokes this selector only for the bindings crate. No downloads or
//! source scanning. Editors and direct Cargo builds always see the full API.
use std::{env, fs, path::PathBuf};
fn main() {
    println!("cargo::rerun-if-env-changed=RUST_FABRIC_BINDINGS");
    println!("cargo::rerun-if-env-changed=RUST_FABRIC_STATICS");
    // include! resolves fallback inputs beside src/lib.rs and tracks changes.
    // A cached build script must never point back into a different checkout.
    println!("cargo::rerun-if-changed=build.rs");
    let statics = env::var_os("RUST_FABRIC_STATICS")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("statics.rs"));
    println!("cargo::rustc-env=RF_STATICS={}", statics.display());
    let selected = env::var_os("RUST_FABRIC_BINDINGS").map(PathBuf::from);
    let options = if let Some(root) = &selected {
        let path = root.join("options");
        println!("cargo::rerun-if-changed={}", path.display());
        fs::read_to_string(path).expect("binding options")
    } else {
        "screens items blocks inventory stack".to_owned()
    };
    for key in [
        "content_mobs",
        "content_attribute_base",
        "content_attribute_add",
        "content_attribute_remove",
        "content_mob_attributes",
        "content_mob_goals",
        "content_mob_predicate",
        "content_mob_spawn",
        "content_mob_render",
        "content_mob_animation",
        "content_mob_layers",
        "content_spawn_egg",
        "content_fluid_fill",
        "content_fluid_drain",
        "content_inventory_read",
        "content_inventory_insert",
        "content_inventory_extract",
        "content_inventory_move",
        "content_fluid_move",
        "content_resource_read",
        "content_item_store",
        "content_resource_tank",
        "content_resource_insert",
        "content_resource_extract",
        "content_resource_move",
        "content_fluid_read",
        "content_fluid_tank",
        "content_fluid_insert",
        "content_fluid_extract",
        "content_custom_fluids",
        "content_item_fluids",
        "content_providers",
        "content_block_lookup",
        "content_entity_lookup",
        "content_block_provider",
        "content_entity_provider",
        "content_block_fallback",
        "content_entity_fallback",
        "content_attachment_observe",
        "content_biome_features",
        "content_has_placement",
        "content_valid_structure",
        "content_biome_spawns",
        "content_climate",
        "content_vegetation",
        "content_biome_ores",
        "content_attachments",
        "content_components",
        "content_component_read",
        "content_component_default",
        "content_component_write",
        "content_attachment_read",
        "content_attachment_write",
        "content_registry_sync",
        "content_sync_add",
        "content_sync_remap",
        "content_sync_add_item",
        "content_sync_add_block",
        "content_sync_add_fluid",
        "content_sync_add_entity_type",
        "content_sync_remap_item",
        "content_sync_remap_block",
        "content_sync_remap_fluid",
        "content_sync_remap_entity_type",
        "content_tag_item",
        "content_tag_block",
        "content_tag_fluid",
        "content_tag_entity_type",
        "content_tag_biome",
        "content_tag_enchantment",
        "content_tag_potion",
        "content_tag_structure",
        "protocol_install",
        "protocol_register",
        "protocol_order",
        "protocol_version",
        "protocol_remote",
        "protocol_get",
        "protocol_all",
        "content_server_data",
        "content_rules",
        "content_rule_read",
        "content_rule_write",
        "content_rule_change",
        "content_menus",
        "content_menu_open",
        "content_menu_payload",
        "content_menu_slot",
        "content_blocks",
        "content_render_data",
        "content_render_read",
        "content_biome_read",
        "content_block_entity",
        "content_block_switch",
        "content_block_tick",
        "content_block_use",
        "content_block_item",
        "content_builtin_packs",
        "content_datagen",
        "content_data",
        "content_items",
        "content_food",
        "content_item_use",
        "content_creative",
        "content_registry_tables",
        "content_weathering",
        "content_hero_gift",
        "content_game_event",
        "content_fire_read",
        "content_path_read",
        "content_static_path",
        "content_copper_collection",
        "content_game_event_emit",
        "content_fire_block",
        "content_flame_block",
        "content_flame_tag",
        "content_sound",
        "client_sound",
        "content_fire_tag",
        "content_fire_odds",
        "content_dynamic_path",
        "content_land_path",
        "content_oxidation",
        "content_waxing",
        "content_farmer_compost",
        "content_creative_tabs",
        "content_tab_create",
        "content_tab_edit",
        "client_keys",
        "client_key_click",
        "client_options",
        "client_startup",
        "client_sections",
        "client_light",
        "client_leaf_coverage",
        "client_neighborhood",
        "commands",
        "client_play",
        "server_play",
        "server_chat",
        "server_player_name",
        "server_levels",
        "server_with_level",
        "server_level_java",
        "server_source_java",
        "server_command_java",
        "server_player_context",
        "server_permissions",
        "server_online_player",
        "server_held_item",
        "server_held_filters",
        "server_held_name",
        "server_flight",
        "server_game_time",
        "server_item_name",
        "server_give_item",
        "server_config_dir",
        "server_biomes",
        "server_snapshot_biomes",
        "server_apply_biomes",
        "server_blocks",
        "server_block_updates",
        "server_block_properties",
        "server_entities",
        "server_destroy_blocks",
        "server_snapshot_points_with_entities",
        "server_snapshot",
        "server_apply",
        "server_snapshot_into",
        "server_apply_into",
        "server_snapshot_points_into",
        "vulkan",
        "frame",
        "ray_query",
        "world",
        "prepare",
        "probe",
        "facade",
        "screens",
        "items",
        "blocks",
        "inventory",
        "stack",
        "subset",
    ] {
        println!("cargo::rustc-check-cfg=cfg(rf_{key})");
        if options.split_whitespace().any(|opt| opt == key) {
            println!("cargo::rustc-cfg=rf_{key}");
        }
    }
    println!("cargo::rustc-check-cfg=cfg(rf_live,values(any()))");
    let facade = options.split_whitespace().any(|opt| opt == "facade");
    for field in [
        "item",
        "count",
        "damage",
        "max_damage",
        "is_stackable",
        "name",
    ] {
        println!("cargo::rustc-check-cfg=cfg(rf_field_{field})");
        if !facade
            || options
                .split_whitespace()
                .any(|k| k.strip_prefix("field.") == Some(field))
        {
            println!("cargo::rustc-cfg=rf_field_{field}");
        }
    }
    for key in options
        .split_whitespace()
        .filter(|k| k.starts_with("method.") || k.starts_with("type."))
    {
        println!("cargo::rustc-cfg=rf_live={key:?}");
    }
    if let Some(root) = selected {
        println!(
            "cargo::rustc-env=RF_BINDINGS={}",
            root.join("bindings.rs").display()
        );
        println!(
            "cargo::rustc-env=RF_SELECTION={}",
            root.join("selection.json").display()
        );
    } else {
        println!("cargo::rustc-env=RF_BINDINGS=generated.rs");
    }
}
