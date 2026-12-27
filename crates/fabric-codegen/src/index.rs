//! Search the checked-in catalog without starting a JVM or resolving a Cargo project.
use crate::{
    Behavior, Member, Projection, catalog, parse, projection, tags,
    usage::{class_for, method_name, screen},
};
use anyhow::{Context, Result};
use heck::{ToSnakeCase, ToUpperCamelCase};
use serde::Serialize;

mod factories;
mod tables;
pub use factories::{EVENT_ADAPTERS, EventAdapter};

#[derive(Serialize)]
pub struct ApiEntry {
    pub key: String,
    pub rust: String,
    pub java: String,
    pub module: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub behavior: Option<Behavior>,
}

fn parameter(api: &Projection, name: &str) -> Result<String> {
    if matches!(name, "String" | "java.lang.String") {
        return Ok("&str".into());
    }
    if let Some(class) = class_for(api, name) {
        return Ok(if api.classes[class].by_value {
            class.clone()
        } else {
            format!("&{class}")
        });
    }
    Ok(parse::named_primitive(name)
        .context("unknown Java parameter type")?
        .2
        .to_owned())
}

fn result(api: &Projection, member: &Member) -> Result<String> {
    let desc = member
        .descriptor
        .rsplit(')')
        .next()
        .context("missing result type")?;
    let element = crate::lists::result_descriptor(member)?;
    let value = match element.as_deref().unwrap_or(desc) {
        "V" => "()".into(),
        "Ljava/lang/String;" => "String".into(),
        "[Ljava/lang/String;" => "Vec<String>".into(),
        "Ljava/util/List;" => {
            let item = member
                .java_type
                .strip_prefix("List<")
                .and_then(|s| s.strip_suffix('>'))
                .context("untyped list")?;
            format!("Vec<{}>", class_for(api, item).context("unknown element")?)
        }
        d if d.starts_with('[') => format!(
            "Vec<{}>",
            parse::primitive(&d[1..]).context("unknown array")?.2
        ),
        d if d.starts_with('L') => {
            let name = d
                .trim_start_matches('L')
                .trim_end_matches(';')
                .replace('/', ".");
            class_for(api, &name)
                .context("unknown result object")?
                .clone()
        }
        d => parse::primitive(d)
            .context("unknown result primitive")?
            .2
            .to_owned(),
    };
    Ok(if member.nullable {
        format!("Option<{value}>")
    } else {
        value
    })
}

/// A direct generated binding, keyed by the JVM declaration that owns it.
/// Overloads and inherited methods cannot be identified by Rust name alone.
pub struct ProjectedMember {
    pub owner: String,
    pub name: String,
    pub descriptor: String,
    pub key: String,
}

fn method_key(view: &str, method: &str) -> String {
    format!("method.{view}.{method}")
}

/// Each convention field comes from the same checked initializer that
/// generates its Rust constant. Keep aliases as distinct declarations.
fn tag_members(
    families: &tags::Families,
) -> impl Iterator<Item = (&str, &tags::Value, ProjectedMember)> {
    families.iter().flat_map(|(kind, fields)| {
        fields.iter().map(move |(name, value)| {
            let declaration = ProjectedMember {
                owner: format!("{}.Conventional{kind}Tags", tags::PACKAGE),
                name: name.clone(),
                descriptor: value.descriptor().to_owned(),
                key: format!("tag.Conventional{kind}Tags.{name}"),
            };
            (kind.as_str(), value, declaration)
        })
    })
}

/// Report selected instance members and generated tag constants without
/// parsing display names. Events and translated statics have separate catalogs.
pub fn projected_members() -> Vec<ProjectedMember> {
    let api = projection();
    let mut projected = Vec::new();
    let catalog = catalog();
    for (name, members) in catalog.generated {
        let class = &api.classes[&name];
        for member in &members {
            projected.push(ProjectedMember {
                owner: member.owner.replace('/', "."),
                name: member.name.clone(),
                descriptor: member.descriptor.clone(),
                key: method_key(&name, &method_name(class, member, &members)),
            });
        }
    }
    projected.extend(tag_members(&catalog.conventions).map(|(_, _, member)| member));
    projected
}

/// Return Rust signatures, Fabric behavior and the corresponding Java declarations.
pub fn lookup(query: &str) -> Result<Vec<ApiEntry>> {
    let api = projection();
    let catalog = catalog();
    let query = query.to_lowercase();
    let mut entries = Vec::new();
    let mut add = |entry: ApiEntry| {
        if [&entry.key, &entry.rust, &entry.java, &entry.module]
            .iter()
            .any(|s| s.to_lowercase().contains(&query))
        {
            entries.push(entry);
        }
    };
    for event in catalog.events {
        let root = if event.client {
            "fabric::client::event"
        } else {
            "fabric::event"
        };
        let params = event
            .args
            .iter()
            .map(|a| {
                let ty = if event.behavior == Behavior::ChainPosition && a.ty == "Vec3" {
                    "[f64; 3]".to_owned()
                } else if a.scalar() {
                    a.ty.clone()
                } else if a.ty == "String" {
                    "&str".into()
                } else {
                    format!("&{}", a.ty)
                };
                let ty = if a.nullable {
                    format!("Option<{ty}>")
                } else {
                    ty
                };
                format!("{}: {ty}", a.name.to_snake_case())
            })
            .collect::<Vec<_>>()
            .join(", ");
        let params = match event.behavior {
            Behavior::PermissionRequest => {
                "subject: PermissionSubject, permission: PermissionKey".into()
            }
            Behavior::PrepareOffline => "subject: PermissionSubject".into(),
            Behavior::CombinedFluids => "item: FluidContainer".into(),
            Behavior::ItemFluids => "ItemKey, listener(item: FluidContainer)".into(),
            Behavior::ModelGeometry => "id: &str, previous: Geometry".into(),
            Behavior::ModelOcclusion => "id: &str, previous: Occlusion".into(),
            _ => params,
        };
        let value = match event.behavior {
            Behavior::PermissionRequest => "Option<PermissionValue>",
            Behavior::PrepareOffline => "Option<String>",
            Behavior::CombinedFluids | Behavior::ItemFluids => "Option<ItemFluid>",
            Behavior::ModelGeometry => "Geometry",
            Behavior::ModelOcclusion => "Occlusion",
            Behavior::Notify | Behavior::Ordered => "()",
            Behavior::FirstTriState => "TriState",
            Behavior::FirstNonPass => "InteractionResult",
            Behavior::FirstNonNull => "Option<InteractionResult>",
            Behavior::FirstEventResult => "EventResult",
            Behavior::FirstItemStack => "Option<ItemStack>",
            Behavior::FirstAdvancement => "Option<Advancement>",
            Behavior::FirstLootTable => "Option<LootTable>",
            Behavior::FirstTooltip => "Option<Tooltip>",
            Behavior::FirstSleepingProblem => "Option<BedSleepingProblem>",
            Behavior::ChainComponent => "Option<Component>",
            Behavior::ChainPosition => "Option<[f64; 3]>",
            Behavior::ChainText => "Option<String>",
            Behavior::ChainDirection => "Option<Direction>",
            _ => "bool",
        };
        for owner in event.owners() {
            let family = if event.model_factory.is_some() {
                event.family()
            } else {
                owner.rsplit('.').next().unwrap()
            };
            add(ApiEntry {
                key: event.key(),
                rust: format!(
                    "{root}::{family}::{}  ({params}) -> Result<{value}>",
                    event.name
                ),
                java: if event.behavior == Behavior::ItemFluids {
                    format!("{owner}.combinedItemApiProvider(Item)")
                } else if let Some(method) = &event.model_factory {
                    format!("{owner}.{method}()")
                } else {
                    event.screen_factory.as_ref().map_or_else(
                        || format!("{owner}.{}", event.name),
                        |name| format!("{owner}.{name}(Screen)"),
                    )
                },
                module: event.module.clone(),
                behavior: Some(event.behavior),
            });
        }
    }
    for adapter in EVENT_ADAPTERS {
        add(adapter.entry());
    }
    for (kind, value, member) in tag_members(&catalog.conventions) {
        let ty = tags::rust_type(kind);
        let detail = match value {
            tags::Value::Key(id) => format!("{ty}  [{id}]"),
            tags::Value::BlockItem(block, item) => format!("{ty}  [block={block}, item={item}]"),
            tags::Value::Colors(_) => format!("[{ty}; 16]"),
        };
        add(ApiEntry {
            key: member.key,
            rust: format!(
                "fabric::content::tags::Conventional{kind}Tags::{}: {detail}",
                member.name
            ),
            java: format!("{}.{} {}", member.owner, member.name, member.descriptor),
            module: tags::MODULE.into(),
            behavior: None,
        });
    }
    for (name, members) in &catalog.generated {
        let class = &api.classes[name];
        let module = class.module.as_deref().unwrap_or("minecraft");
        let root = match name.as_str() {
            _ if module == "fabric-rendering-v1" => "fabric::minecraft::client",
            "CharacterEvent" | "KeyEvent" | "MouseButtonEvent" => {
                "fabric::minecraft::client::input"
            }
            // These three contracts are projected to copied callback data.
            // The raw views are internal and have no public Rust type path.
            "PermissionContext" | "PermissionNode" | "ContainerItemContext" => continue,
            "Advancement"
            | "AdvancementBuilder"
            | "AdvancementHolder"
            | "AdvancementRegistry"
            | "AdvancementSource"
            | "DimensionHolder"
            | "DynamicRegistryView"
            | "EnvironmentAttributeMap"
            | "EnvironmentAttributes"
            | "Identifier"
            | "LookupProvider"
            | "LootContext"
            | "LootDrops"
            | "LootTable"
            | "LootTableBuilder"
            | "LootTableHolder"
            | "LootTableRegistry"
            | "LootTableSource"
            | "ResourceManager"
            | "SynchronizedRecipes" => "fabric::data",
            "GameProfile" | "Instant" | "ChannelList" | "LoginPacketSender"
            | "LoginSynchronizer" | "PacketSender" => "fabric::networking",
            "BlockTransformData"
            | "BlockTransforms"
            | "CreativeTabOutput"
            | "CreativeTabVisibility"
            | "EnchantingContext"
            | "ItemComponentContext"
            | "ResourceSource"
            | "TooltipLines" => "fabric::item",
            "DefaultAttributeContext" | "EffectEventContext" => "fabric::entity",
            "ClientCommandDispatcher" => "fabric::minecraft::client",
            "Gui" | "Screen" => "fabric::minecraft::client::gui",
            name if screen(name) => "fabric::minecraft::client::gui",
            _ if class.java.starts_with("net.minecraft.client.") => "fabric::minecraft::client",
            _ => "fabric::minecraft",
        };
        let variants = catalog
            .values
            .get(name)
            .map(|names| {
                format!(
                    "  {{ {} }}",
                    names
                        .iter()
                        .map(|n| n.to_upper_camel_case())
                        .collect::<Vec<_>>()
                        .join(", ")
                )
            })
            .unwrap_or_default();
        add(ApiEntry {
            key: format!("type.{name}"),
            rust: format!("{root}::{name}{variants}"),
            java: class.java.clone(),
            module: module.into(),
            behavior: None,
        });
        if screen(name) {
            add(ApiEntry {
                key: format!("screen.{name}"),
                rust: format!("Screen::is::<{name}>() -> Result<bool>"),
                java: format!("instanceof {}", class.java),
                module: module.into(),
                behavior: None,
            });
        }
        for member in members {
            let method = method_name(class, member, members);
            let args = member
                .parameters
                .iter()
                .map(|name| parameter(&api, name))
                .collect::<Result<Vec<_>>>()?
                .join(", ");
            let result = result(&api, member)?;
            let module = class
                .extensions
                .iter()
                .find(|e| e.member == member.name)
                .and_then(|e| e.module.as_deref())
                .unwrap_or(module);
            let mode = if member.write { "  [write]" } else { "" };
            add(ApiEntry {
                key: method_key(name, &method),
                rust: format!("{name}::{method}({args}) -> Result<{result}>{mode}"),
                java: format!(
                    "{}.{} {}",
                    member.owner.replace('/', "."),
                    member.name,
                    member.descriptor
                ),
                module: module.into(),
                behavior: None,
            });
        }
    }
    for (key, rust, java) in [
        (
            "content.item_fluids",
            "fluid::ItemFluid::register(ItemKey, ItemKey, FluidKey, u64) -> Result<ItemFluid, RegistrationError>",
            "fluid.FluidStorage.GENERAL_COMBINED_PROVIDER",
        ),
        (
            "content.fluids.fill.v1",
            "fluid::FluidPort::fill_hand(&Player, InteractionHand, FluidKey, u64, Transfer) -> Result<Option<u64>> [write]",
            "storage.StorageUtil.move",
        ),
        (
            "content.fluids.drain.v1",
            "fluid::FluidPort::drain_hand(&Player, InteractionHand, FluidKey, u64, Transfer) -> Result<Option<u64>> [write]",
            "storage.StorageUtil.move",
        ),
        (
            "content.item_store",
            "BlockEntity::item_store(ItemStore) -> BlockEntity",
            "item.ItemStorage.SIDED",
        ),
        (
            "content.resource_tank",
            "BlockEntity::resource_tank(ResourceTank) -> BlockEntity",
            "storage.base.SingleSlotStorage",
        ),
        (
            "content.resource_read",
            "resource::ResourcePort::snapshot(&impl LookupLevel) -> Result<Option<Vec<ResourceView>>>",
            "storage.Storage.iterator",
        ),
        (
            "content.resources.insert.v1",
            "resource::ResourcePort::insert(&impl LookupLevel, u64, Transfer) -> Result<Option<u64>> [write]",
            "storage.Storage.insert",
        ),
        (
            "content.resources.extract.v1",
            "resource::ResourcePort::extract(&impl LookupLevel, u64, Transfer) -> Result<Option<u64>> [write]",
            "storage.Storage.extract",
        ),
        (
            "content.resources.move.v1",
            "resource::ResourcePort::move_to(&impl LookupLevel, ResourcePort, u64, Transfer) -> Result<Option<u64>> [write]",
            "storage.StorageUtil.move",
        ),
        (
            "content.inventory_read",
            "inventory::InventoryPort::snapshot(&impl LookupLevel) -> Result<Option<Vec<ItemView>>>",
            "item.ItemStorage.SIDED",
        ),
        (
            "content.inventory.insert.v1",
            "inventory::InventoryPort::insert(&impl LookupLevel, ItemKey, u64, Transfer) -> Result<Option<u64>> [write]",
            "storage.Storage.insert",
        ),
        (
            "content.inventory.extract.v1",
            "inventory::InventoryPort::extract(&impl LookupLevel, ItemKey, u64, Transfer) -> Result<Option<u64>> [write]",
            "storage.Storage.extract",
        ),
        (
            "content.inventory.move.v1",
            "inventory::InventoryPort::move_to(&impl LookupLevel, InventoryPort, ItemKey, u64, Transfer) -> Result<Option<u64>> [write]",
            "storage.StorageUtil.move",
        ),
        (
            "content.fluids.move.v1",
            "fluid::FluidPort::move_to(&impl LookupLevel, FluidPort, FluidKey, u64, Transfer) -> Result<Option<u64>> [write]",
            "storage.StorageUtil.move",
        ),
        (
            "content.fluid_tank",
            "BlockEntity::fluid_tank(FluidTank) -> BlockEntity",
            "fluid.base.SingleFluidStorage",
        ),
        (
            "content.fluid_read",
            "fluid::FluidPort::snapshot(&impl LookupLevel) -> Result<Option<Vec<FluidView>>>",
            "fluid.FluidStorage.SIDED",
        ),
        (
            "content.fluids.insert.v1",
            "fluid::FluidPort::insert(&impl LookupLevel, FluidKey, u64, Transfer) -> Result<Option<u64>> [write]",
            "storage.Storage.insert",
        ),
        (
            "content.fluids.extract.v1",
            "fluid::FluidPort::extract(&impl LookupLevel, FluidKey, u64, Transfer) -> Result<Option<u64>> [write]",
            "storage.Storage.extract",
        ),
    ] {
        add(ApiEntry {
            key: key.into(),
            rust: format!("fabric::content::{rust}"),
            java: format!("net.fabricmc.fabric.api.transfer.v1.{java}"),
            module: "fabric-transfer-api-v1".into(),
            behavior: None,
        });
    }
    for (key, rust, java) in [
        (
            "content.render_data",
            "BlockEntity::publish_render_data(self) -> Self",
            "RenderDataBlockEntity.getRenderData",
        ),
        (
            "content.render_read",
            "lookup::render_data(&impl LookupLevel, BlockPos) -> Result<Option<i32>>",
            "FabricBlockGetter.getBlockEntityRenderData",
        ),
        (
            "content.biome_read",
            "lookup::biome_id(&impl LookupLevel, BlockPos) -> Result<Option<String>>",
            "FabricBlockGetter.hasBiomes",
        ),
        (
            "content.biome_read",
            "lookup::biome_id(&impl LookupLevel, BlockPos) -> Result<Option<String>>",
            "FabricBlockGetter.getBiomeFabric",
        ),
    ] {
        add(ApiEntry {
            key: key.into(),
            rust: format!("fabric::content::{rust}"),
            java: format!("net.fabricmc.fabric.api.blockgetter.v2.{java}"),
            module: "fabric-block-getter-api-v2".into(),
            behavior: None,
        });
    }
    for (key, rust, java) in [
        (
            "content.block_provider",
            "BlockLookup::register_for(BlockKey, fn(BlockQuery) -> Option<i32>)",
            "block.BlockApiLookup.registerForBlocks",
        ),
        (
            "content.entity_provider",
            "EntityLookup::register_for(MobKey, fn(EntityQuery) -> Option<i32>)",
            "entity.EntityApiLookup.registerForTypes",
        ),
        (
            "content.block_lookup",
            "BlockLookup::find(&impl LookupLevel, BlockPos, Option<Direction>) -> Result<Option<i32>>",
            "block.BlockApiLookup.find",
        ),
        (
            "content.entity_lookup",
            "EntityLookup::find(&impl AttachmentTarget, Option<Direction>) -> Result<Option<i32>>",
            "entity.EntityApiLookup.find",
        ),
    ] {
        add(ApiEntry {
            key: key.into(),
            rust: format!("fabric::content::lookup::{rust}"),
            java: format!("net.fabricmc.fabric.api.lookup.v1.{java}"),
            module: "fabric-api-lookup-api-v1".into(),
            behavior: None,
        });
    }
    for (key, rust, java) in [
        (
            "content.components",
            "register(&str) -> Result<ItemComponent<T>, RegistrationError>",
            "core.component.DataComponentType.builder",
        ),
        (
            "content.component_read",
            "get(&ItemStack) -> Result<Option<T>>",
            "world.item.ItemStack.get",
        ),
        (
            "content.components.set.v1",
            "set(&impl ComponentOwner, i32, &ItemStack, T) / remove(&impl ComponentOwner, i32, &ItemStack) -> Result<Option<T>> [write]",
            "world.item.ItemStack.set",
        ),
    ] {
        add(ApiEntry {
            key: key.into(),
            rust: format!("fabric::content::ItemComponent::<T>::{rust}"),
            java: format!("net.minecraft.{java}"),
            module: "minecraft".into(),
            behavior: None,
        });
    }
    for (key, rust, java) in [
        (
            "content.attachments",
            "EntityAttachment::<T>::register(&str, AttachmentOptions) -> Result<EntityAttachment<T>, RegistrationError>",
            "AttachmentRegistry.create",
        ),
        (
            "content.attachment_read",
            "EntityAttachment::<T>::get(&impl AttachmentTarget) -> Result<Option<T>>",
            "AttachmentTarget.getAttached",
        ),
        (
            "content.attachments.set.v1",
            "EntityAttachment::<T>::set(&impl AttachmentTarget, T) / remove(&impl AttachmentTarget) -> Result<Option<T>> [write]",
            "AttachmentTarget.setAttached",
        ),
    ] {
        add(ApiEntry {
            key: key.into(),
            rust: format!("fabric::content::{rust}"),
            java: format!("net.fabricmc.fabric.api.attachment.v1.{java}"),
            module: "fabric-data-attachment-api-v1".into(),
            behavior: None,
        });
    }
    for (key, rust, java) in [
        (
            "content.rules",
            "GameRule::boolean / GameRule::integer + GameRuleBuilder::register",
            "net.fabricmc.fabric.api.gamerule.v1.GameRuleBuilder.buildAndRegister",
        ),
        (
            "content.rule_read",
            "GameRule::<T>::get(&impl RuleTarget) -> Result<T>",
            "net.minecraft.world.level.gamerules.GameRules.get",
        ),
        (
            "content.rules.set.v1",
            "GameRule::<T>::set(&impl RuleTarget, T) -> Result<RuleUpdate> [write]",
            "net.minecraft.world.level.gamerules.GameRules.set",
        ),
    ] {
        add(ApiEntry {
            key: key.into(),
            rust: format!("fabric::content::{rust}"),
            java: java.into(),
            module: "fabric-game-rule-api-v1".into(),
            behavior: None,
        });
    }
    for (key, rust, java) in [
        (
            "content.menus",
            "MenuKey::register(SimpleMenu) -> Result<MenuKey, RegistrationError>",
            "net.fabricmc.fabric.api.menu.v1.ExtendedMenuType",
        ),
        (
            "content.menus.open.v1",
            "MenuKey::open(&impl MenuViewer, MenuPayload) -> Result<bool> [write]",
            "net.minecraft.server.level.ServerPlayer.openMenu (Lnet/minecraft/world/MenuProvider;)Ljava/util/OptionalInt;",
        ),
        (
            "content.menu_payload",
            "MenuKey::payload(&impl MenuViewer) -> Result<Option<MenuPayload>>",
            "net.fabricmc.fabric.api.menu.v1.ExtendedMenuProvider.getScreenOpeningData",
        ),
        (
            "content.menu_slot",
            "MenuKey::slot(&impl MenuViewer, MenuSlot) -> Result<Option<StackSnapshot>>",
            "net.minecraft.world.inventory.ChestMenu.getContainer",
        ),
    ] {
        add(ApiEntry {
            key: key.into(),
            rust: format!("fabric::content::{rust}"),
            java: java.into(),
            module: "fabric-menu-api-v1".into(),
            behavior: None,
        });
    }
    add(ApiEntry {
        key: "content.blocks.switch.v1".into(),
        rust:
            "fabric::content::Block::switchable(fn(SwitchState) -> Option<bool>) -> Block [write]"
                .into(),
        java: "net.minecraft.world.level.LevelWriter.setBlockAndUpdate".into(),
        module: "minecraft".into(),
        behavior: None,
    });
    add(ApiEntry {
        key: "content.custom_fluids".into(),
        rust: "fabric::content::fluid::FluidKey::register(FluidType) -> Result<FluidKey, RegistrationError>".into(),
        java: "net.fabricmc.fabric.api.client.render.fluid.v1.FluidRenderingRegistry.register".into(),
        module: "fabric-rendering-fluids-v1".into(),
        behavior: None,
    });
    add(ApiEntry {
        key: "client.keys.consume_click.v1".into(),
        rust: "fabric::client::keys::Mapping::consume_click(&Minecraft) -> Result<bool> [write]"
            .into(),
        java: "net.minecraft.client.KeyMapping.consumeClick ()Z".into(),
        module: "fabric-key-mapping-api-v1".into(),
        behavior: None,
    });
    add(ApiEntry {
        key: "client.keys".into(),
        rust: "fabric::client::keys::Binding::register(&str) -> Result<Mapping, RegistrationError>"
            .into(),
        java: "net.fabricmc.fabric.api.client.keymapping.v1.KeyMappingHelper.registerKeyMapping"
            .into(),
        module: "fabric-key-mapping-api-v1".into(),
        behavior: None,
    });
    for (key, rust) in [
        (
            "content.mobs",
            "fabric::content::mob::MobKey::register(MobType) -> Result<MobKey, RegistrationError>",
        ),
        (
            "content.spawn_egg",
            "fabric::content::Item::spawn_egg(MobKey<'static>) -> Item",
        ),
        (
            "content.mob_predicate",
            "fabric::content::mob::GroundSpawn::predicate(fn(SpawnSite) -> bool) -> GroundSpawn",
        ),
        (
            "content.mob_goals",
            "fabric::content::mob::MobType::goals(&'static [Goal]) -> MobType",
        ),
        (
            "content.mob_attributes",
            "fabric::content::mob::MobType::attributes(&'static [Attribute]) -> MobType",
        ),
        (
            "content.mob_spawn",
            "fabric::content::mob::MobType::natural_spawn(GroundSpawn) -> MobType",
        ),
        (
            "content.mob_render",
            "fabric::content::mob::MobType::renderer(Renderer) -> MobType",
        ),
        (
            "content.blocks",
            "fabric::content::BlockKey::register(Block) -> Result<BlockKey, RegistrationError>",
        ),
        (
            "content.block_entity",
            "fabric::content::Block::block_entity(BlockEntity) -> Block",
        ),
        (
            "content.block_tick",
            "fabric::content::BlockEntity::server_tick(fn(BlockTick) -> i32) -> BlockEntity",
        ),
        (
            "content.block_use",
            "fabric::content::Block::on_use(BlockUse) -> Block",
        ),
        (
            "protocol.register",
            "fabric::networking::ModProtocol::register(self) -> Result<(), RegistrationError>",
        ),
        (
            "protocol.order",
            "fabric::networking::ModProtocol::display_before(first, second) -> Result<(), RegistrationError>",
        ),
        (
            "protocol.version",
            "fabric::networking::ProtocolPeer::remote_version(&self, &ProtocolId) -> Result<Option<String>>",
        ),
        (
            "protocol.remote",
            "fabric::networking::ProtocolPeer::remote_protocols(&self) -> Result<Vec<RemoteProtocol>>",
        ),
        (
            "protocol.get",
            "fabric::networking::ModProtocol::get(&mut Java, &ProtocolId) -> Result<Option<ModProtocol>>",
        ),
        (
            "protocol.all",
            "fabric::networking::ModProtocol::all(&mut Java) -> Result<Vec<ModProtocol>>",
        ),
        (
            "content.block_item",
            "fabric::content::BlockKey::register_item(impl FnOnce() -> Item) -> Result<ItemKey, RegistrationError>",
        ),
        (
            "content.has_placement",
            "fabric::content::BiomeSelector::has_placement(PlacedFeatureKey) -> BiomeSelector",
        ),
        (
            "content.valid_structure",
            "fabric::content::BiomeSelector::valid_for_structure(EntryKey<tags::registry::Structure>) -> BiomeSelector",
        ),
        (
            "content.datagen",
            "fabric::content::DataGenerator::server_pack()",
        ),
        (
            "content.biome_spawns",
            "fabric::content::BiomeSpawns::register(id, impl Into<BiomeSelector>) -> Result<(), RegistrationError>",
        ),
        (
            "content.climate",
            "fabric::content::BiomePatch::register(id, impl Into<BiomeSelector>) -> Result<(), RegistrationError>",
        ),
        (
            "content.data",
            "fabric::content::surface_scatter!(id, block=..., on=..., attempts=...) -> Result<PlacedFeatureKey, RegistrationError>",
        ),
        (
            "content.vegetation",
            "fabric::content::PlacedFeatureKey::vegetation(impl Into<BiomeSelector>) -> Result<(), RegistrationError>",
        ),
        (
            "content.data",
            "fabric::content::ore!(id, block=..., replaces=..., size=..., attempts=..., height=... ..= ...) -> Result<PlacedFeatureKey, RegistrationError>",
        ),
        (
            "content.biome_ores",
            "fabric::content::PlacedFeatureKey::underground_ore(impl Into<BiomeSelector>) -> Result<(), RegistrationError>",
        ),
        (
            "content.data",
            "fabric::content::flat_dimension!(id, biome=..., layers=[(height, block), ...], features=...) -> Result<DimensionKey, RegistrationError>",
        ),
        (
            "server.with_level",
            "fabric::content::DimensionKey::with_level(&mut Context, callback) -> Result<Option<R>>",
        ),
        (
            "content.data",
            "fabric::content::recipe!(id, result=..., pattern=..., key=... | ingredients=... | smelting=... | stonecutting=...)",
        ),
        (
            "content.data",
            "fabric::content::advancement!(id, criteria={...}, requirements=[[...]], recipes=[...])",
        ),
        (
            "content.data",
            "fabric::content::item_tag!(id, values=[...])",
        ),
        (
            "content.data",
            "fabric::content::block_tag!(id, values=[...])",
        ),
        (
            "content.items",
            "fabric::content::ItemKey::register(impl FnOnce() -> Item) -> Result<ItemKey, RegistrationError>",
        ),
        (
            "content.item_use",
            "fabric::content::Item::on_use(Use) -> Item",
        ),
        (
            "content.creative",
            "fabric::content::Item::creative_tab(CreativeTab) -> Item",
        ),
        (
            "type.InteractionResult",
            "fabric::minecraft::InteractionResult  { Pass, Success, SuccessServer, Consume, Fail, TryWithEmptyHand }",
        ),
        (
            "helper.Minecraft.screen",
            "Minecraft::screen() -> Result<Option<Screen>>",
        ),
        (
            "helper.Inventory.iter",
            "Inventory::iter() -> Result<impl Iterator<Item = Result<ItemStack>>>",
        ),
        (
            "helper.cached_items",
            "fabric::minecraft::cached_items() -> Option<&'static Registry<ItemId>>",
        ),
        (
            "helper.cached_blocks",
            "fabric::minecraft::cached_blocks() -> Option<&'static Registry<BlockId>>",
        ),
        (
            "table.items",
            "Minecraft / MinecraftServer::items() -> Result<&'static Registry<ItemId>>",
        ),
        (
            "table.blocks",
            "Minecraft / MinecraftServer::blocks() -> Result<&'static Registry<BlockId>>",
        ),
        (
            "snapshot.Inventory",
            "Inventory::snapshot() -> Result<InventorySnapshot>",
        ),
        (
            "snapshot.ItemStack",
            "ItemStack::snapshot() -> Result<StackSnapshot>",
        ),
        ("field.is_empty", "StackSnapshot::is_empty() -> bool"),
        ("field.item", "StackSnapshot::item() -> Option<ItemId>"),
        ("field.count", "StackSnapshot::count() -> i32"),
        ("field.name", "StackSnapshot::name() -> &str"),
        ("field.damage", "StackSnapshot::damage() -> i32"),
        ("field.max_damage", "StackSnapshot::max_damage() -> i32"),
        (
            "field.is_stackable",
            "StackSnapshot::is_stackable() -> bool",
        ),
    ] {
        add(ApiEntry {
            key: key.into(),
            rust: rust.into(),
            java: String::new(),
            module: "fabric".into(),
            behavior: None,
        });
    }
    tables::append(&mut add);
    Ok(entries)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn callback_list_views_have_importable_paths_and_typed_results() -> Result<()> {
        let entries = lookup("")?;
        for (module, name, elem) in [
            ("networking", "ChannelList", "Identifier"),
            ("item", "BlockTransforms", "BlockTransformData"),
            ("data", "LootDrops", "ItemStack"),
            ("item", "TooltipLines", "Component"),
        ] {
            assert!(entries.iter().any(|e| e.key == format!("type.{name}")
                && e.rust == format!("fabric::{module}::{name}")));
            let method = entries
                .iter()
                .find(|e| e.key == format!("method.{name}.get"))
                .unwrap();
            assert_eq!(method.java, "java.util.List.get (I)Ljava/lang/Object;");
            assert_eq!(method.rust, format!("{name}::get(i32) -> Result<{elem}>"));
        }
        Ok(())
    }

    #[test]
    fn a_mutator_with_a_result_is_still_a_write() -> Result<()> {
        for method in ["ItemStack::split(", "Player::add_item(", "Slot::remove("] {
            let entry = lookup(method)?
                .into_iter()
                .find(|m| m.rust.contains(method))
                .unwrap();
            assert!(entry.rust.contains("[write]"), "{}", entry.rust);
        }
        Ok(())
    }

    #[test]
    fn fabric_extensions_are_indexed_by_their_declaring_interface() -> Result<()> {
        let results = lookup("")?;
        for (view, module, owner) in [
            ("LootTable", "fabric-loot-api-v3", "FabricLootTableBuilder"),
            (
                "Advancement",
                "fabric-advancement-api-v1",
                "FabricAdvancementBuilder",
            ),
        ] {
            let entry = results
                .iter()
                .find(|e| e.key == format!("method.{view}.to_builder"))
                .unwrap();
            assert_eq!(entry.module, module);
            assert!(
                entry
                    .java
                    .contains(&format!("{owner}.copyOf (Lnet/minecraft/"))
            );
            assert_eq!(
                entry.rust,
                format!("{view}::to_builder() -> Result<{view}Builder>  [write]")
            );
        }
        Ok(())
    }

    #[test]
    fn every_projected_key_is_searchable_by_jvm_declaration() -> Result<()> {
        let entries = lookup("")?;
        let selected = projected_members();
        assert!(!selected.is_empty());
        for member in selected {
            let label = format!("{}.{} {}", member.owner, member.name, member.descriptor);
            assert!(
                entries
                    .iter()
                    .any(|entry| entry.key == member.key && entry.java == label),
                "missing {label} as {}",
                member.key
            );
        }
        Ok(())
    }

    #[test]
    fn convention_fields_keep_pair_aliases_and_color_types() -> Result<()> {
        let tags = lookup("fabric-convention-tags-v2")?;
        assert_eq!(tags.len(), 662);
        let keys: std::collections::BTreeSet<_> = tags.iter().map(|entry| &entry.key).collect();
        assert_eq!(keys.len(), tags.len());
        let pair = lookup("ConventionalBlockItemTags::SKULLS")?;
        assert_eq!(pair.len(), 1);
        assert!(
            pair[0]
                .rust
                .contains("[block=c:skulls, item=minecraft:skulls]")
        );
        assert!(
            pair[0]
                .java
                .ends_with("SKULLS Lnet/minecraft/tags/BlockItemTagId;")
        );
        let colors = lookup("ConventionalBlockTags::COLOR_DYED")?;
        assert_eq!(colors.len(), 1);
        assert!(colors[0].rust.ends_with("[TagKey<registry::Block>; 16]"));
        assert!(
            colors[0]
                .java
                .ends_with("Lnet/minecraft/world/level/block/ColorCollection;")
        );
        assert!(
            lookup("c:ores")?
                .iter()
                .any(|tag| tag.key == "tag.ConventionalItemTags.ORES")
        );
        Ok(())
    }

    #[test]
    fn screen_input_paths_match_public_reexports() -> Result<()> {
        for name in ["CharacterEvent", "KeyEvent", "MouseButtonEvent"] {
            let path = format!("fabric::minecraft::client::input::{name}");
            assert!(lookup(&path)?.iter().any(|e| e.rust == path));
        }
        Ok(())
    }

    #[test]
    fn lookup_uses_rust_types_and_java_names() -> Result<()> {
        assert_eq!(
            lookup("BlockKey::register_item")?[0].key,
            "content.block_item"
        );
        assert_eq!(
            lookup("BlockKey::register(Block)")?[0].key,
            "content.blocks"
        );
        for name in [
            "recipe!",
            "flat_dimension!",
            "item_tag!",
            "block_tag!",
            "advancement!",
        ] {
            assert_eq!(lookup(name)?[0].key, "content.data");
        }
        assert_eq!(
            lookup("DimensionKey::with_level")?[0].key,
            "server.with_level"
        );
        assert_eq!(
            lookup("BiomeSelector::has_placement")?[0].key,
            "content.has_placement"
        );
        assert_eq!(
            lookup("BiomeSelector::valid_for_structure")?[0].key,
            "content.valid_structure"
        );
        assert_eq!(
            lookup("BiomeSpawns::register")?[0].key,
            "content.biome_spawns"
        );
        assert_eq!(
            lookup("DataGenerator::server_pack")?[0].key,
            "content.datagen"
        );
        assert_eq!(lookup("BiomePatch::register")?[0].key, "content.climate");
        assert_eq!(lookup("surface_scatter!")?[0].key, "content.data");
        assert_eq!(
            lookup("PlacedFeatureKey::vegetation")?[0].key,
            "content.vegetation"
        );
        assert_eq!(lookup("content::ore!")?[0].key, "content.data");
        assert_eq!(
            lookup("PlacedFeatureKey::underground_ore")?[0].key,
            "content.biome_ores"
        );
        assert_eq!(lookup("ItemKey::register")?[0].key, "content.items");
        assert_eq!(lookup("Item::on_use")?[0].key, "content.item_use");
        assert_eq!(lookup("Item::creative_tab")?[0].key, "content.creative");
        let entries = lookup("getItemInHand")?;
        assert!(
            entries
                .iter()
                .any(|e| e.rust == "Player::item_in_hand(InteractionHand) -> Result<ItemStack>")
        );
        let entries = lookup("PlayerBlockBreakEvents::BEFORE")?;
        assert_eq!(entries.len(), 1);
        assert!(entries[0].rust.contains("Option<&BlockEntity>"));
        assert_eq!(entries[0].behavior, Some(Behavior::StopOnFalse));
        let screen = lookup("Screen::is::<InventoryScreen>")?;
        assert_eq!(screen.len(), 1);
        assert_eq!(screen[0].key, "screen.InventoryScreen");
        assert_eq!(lookup("Minecraft::screen()")?.len(), 1);
        for key in crate::usage::STACK_FIELDS {
            assert!(
                lookup("StackSnapshot::")?
                    .iter()
                    .any(|entry| entry.key == key)
            );
        }
        Ok(())
    }
}
