//! Write Fabric mods in Rust. Select the Minecraft version in Cargo.toml
//! and implement at least one initializer on the type marked with `#[fabric::init]`.
//!
//! ```rust
//! use fabric::prelude::*;
//! #[fabric::init(id = "two-sides", group = "org.example")]
//! pub struct Mod;
//! impl ModInitializer for Mod {
//!     fn on_initialize() {}
//! }
//! impl ClientModInitializer for Mod {
//!     fn on_initialize_client() {}
//! }
//! ```
//!
//! The compiler rejects roots that implement no initializer.
//!
//! ```compile_fail
//! #[fabric::init]
//! pub struct Empty;
//! ```
//!
//! The compiler infers entrypoints from traits.
//!
//! ```compile_fail
//! #[fabric::init(entrypoints(client))]
//! pub struct Example;
//! impl fabric::ClientModInitializer for Example {
//!     fn on_initialize_client() {}
//! }
//! ```
//!
//! Java views cannot escape their callback.
//!
//! ```compile_fail
//! use fabric::client::event::ClientTickEvents;
//! ClientTickEvents::END_CLIENT_TICK.register(|client| {
//!     let player = client.player()?;
//!     ClientTickEvents::END_CLIENT_TICK.register(move |_| {
//!         println!("{}", player.is_some());
//!         Ok(())
//!     });
//!     Ok(())
//! });
//! ```
#![forbid(unsafe_code)]

#[cfg(feature = "async")]
mod asynchronous;
pub mod content;
mod events;
#[cfg(feature = "parallel")]
pub mod parallel;
pub mod server;
#[cfg(any(feature = "parallel", feature = "async"))]
pub mod tasks;
#[cfg(feature = "adapters")]
pub use fabric_adapters as adapters;
pub use fabric_bindings::java;
pub use fabric_bindings::statics;
/// Declare a Java-visible Fabric event backed by a Rust listener.
///
/// ```no_run
/// #[fabric::custom_event(
///     class = "dev.example.AllowJump",
///     name = "allow",
///     behavior = "stop_on_false",
///     phases = "example:before,fabric:default,example:after"
/// )]
/// fn allow_jump(height: i32) -> bool {
///     height < 5
/// }
/// ```
pub use fabric_macros::custom_event;
pub use fabric_macros::{init, java_export, java_method, mixin};
pub use fabric_runtime::jni::errors::{Error as FabricError, Result};
pub use fabric_runtime::{
    ClientModInitializer, DedicatedServerModInitializer, ModInitializer, PreLaunchEntrypoint,
};

pub mod prelude {
    pub use crate::{
        ClientModInitializer, DedicatedServerModInitializer, FabricError, ModInitializer,
        PreLaunchEntrypoint,
    };
}
/// Keep the complete validated API when usage is determined outside Rust,
/// for example by an embedded language or reflective registration.
pub fn retain_all() {
    if !fabric_bindings::FULL {
        let _: Result<()> = fabric_bindings::omitted("__rustfabric_use_v2[all]__");
    }
}

pub mod minecraft {
    pub use crate::events::{BedSleepingProblem, InteractionResult};
    pub use fabric_bindings::{
        Block, BlockEntity, BlockId, BlockPos, BlockState, ChatTypeBound, ChunkPos,
        CloseableResourceManager, CommandSourceStack, Component, ConversionParams, DamageSource,
        Entity, EntitySpawnReason, EquipmentSlot, FoodData, FullChunkStatus, Inventory,
        InventorySnapshot, Item, ItemId, ItemStack, Level, LevelChunk, LevelData, LivingEntity,
        MinecraftServer, Mob, MobEffectInstance, MutableComponent, Player, PlayerChatMessage,
        PlayerList, Pose, Registry, RegistryAccess, ServerConfigurationPacketListenerImpl,
        ServerGamePacketListenerImpl, ServerLevel, ServerLoginPacketListenerImpl, ServerPlayer,
        StackSnapshot, Vec3, cached_blocks, cached_items,
    };
    pub use fabric_bindings::{
        BlockHitResult, Direction, EntityHitResult, HitResultType, InteractionHand, UseOnContext,
    };
    pub use fabric_bindings::{
        ClickAction, CreativeModeTab, Enchantment, EnchantmentBuilder, EnchantmentHolder,
        HolderProvider, ResourceKey, Slot, SlotAccess, TooltipContext, TooltipFlag,
    };
    pub use fabric_bindings::{
        CommandBuildContext, CommandSelection, FeatureFlagSet, ServerCommandDispatcher,
    };
    pub use fabric_bindings::{EntityType, HitResult, TooltipComponent};
    pub use fabric_bindings::{FluidState, LevelAccessor};
    pub mod client {
        pub use fabric_bindings::ClientCommandDispatcher;
        pub use fabric_bindings::{
            AvatarRenderState, BlockModelBuilder, BlockOutlineRenderState, Camera,
            ClientTooltipComponent, DeltaTracker, EntityRendererContext, Font,
            GuiGraphicsExtractor, LevelExtractionContext, LevelRenderPassRenderContext,
            LevelRenderState, LevelSubmitContext, LevelTerrainRenderContext,
            LevelTranslucentRenderContext, LivingEntityRenderer, RenderLayerRegistration,
        };
        pub use fabric_bindings::{
            ClientConfigurationPacketListenerImpl, ClientHandshakePacketListenerImpl, ClientLevel,
            ClientLevelData, ClientPacketListener, IntegratedServer, LocalPlayer, Minecraft,
        };
        pub mod input {
            pub use fabric_bindings::{CharacterEvent, KeyEvent, MouseButtonEvent};
        }
        pub mod gui {
            pub use fabric_bindings::{
                AnvilScreen, BookViewScreen, ChatScreen, ContainerScreen, CraftingScreen,
                CreativeModeInventoryScreen, DeathScreen, FurnaceScreen, Gui, InventoryScreen,
                OptionsScreen, PauseScreen, Screen, ScreenType, TitleScreen,
            };
        }
    }
}
pub mod client {
    /// First client tooltip returned by a callback wins. Text uses Minecraft's
    /// visual ordering. Custom components stay within their original frame.
    pub enum Tooltip<'frame, 'local> {
        Text(String),
        Custom(fabric_bindings::ClientTooltipComponent<'frame, 'local>),
    }
    pub mod keys;
    /// PLAY packets delivered on the game client thread.
    ///
    /// Use the same static [PlayChannel] on both sides. Call
    /// [PlayChannel::register] from the common initializer for two-way use,
    /// or [PlayChannel::register_codecs] to receive only on the client.
    /// Limits are serverbound then clientbound. Register the client receiver
    /// in the physical client initializer, before opening any connections.
    ///
    /// ```no_run
    /// use fabric::client::play::{PlayChannel, RegistrationError};
    /// static STATUS: PlayChannel = PlayChannel::new("example:status", 1, 16);
    /// fn common_init() -> Result<(), RegistrationError> {
    ///     STATUS.register_codecs()
    /// }
    /// fn client_init() -> Result<bool, RegistrationError> {
    ///     STATUS.register_client(|_reply, bytes| {
    ///         if bytes == b"ready" {
    ///             println!("The server is ready");
    ///         }
    ///         Ok(())
    ///     })
    /// }
    /// ```
    ///
    /// To initiate a request, ask [PlayChannel::client_connection] for
    /// the current [ClientPeer] using a client event’s Minecraft view.
    /// [PlayChannel::send_to_server] returns false if the connection
    /// changed or the server no longer advertises that channel.
    pub mod play {
        pub use crate::server::play::client::{ClientPeer, ClientReceiver, ClientReply};
        pub use crate::server::play::{PlayChannel, RegistrationError};
    }
    /// Decisions for Fabric resource reloads. Model objects stay in Java.
    pub mod model {
        pub use crate::events::models::{Geometry, Occlusion, OutsideClientInit};
    }
    pub mod sections;
    pub mod ui;

    /// Access the borrowed Vulkan renderer during an in-world frame.
    #[cfg(feature = "vulkan")]
    pub mod vulkan {
        pub use fabric_vulkan::{Frame, World, ash, with_frame};

        /// Run after world post-processing, before the HUD. The callback runs
        /// on the render thread and is never invoked on other graphics backends.
        pub fn register(callback: impl Fn(&Frame) + Send + Sync + 'static) {
            if !fabric_bindings::VULKAN_FRAME {
                let _: crate::Result<()> =
                    fabric_bindings::omitted("__rustfabric_use_v2[vulkan.frame]__");
            }
            fabric_vulkan::register(callback);
        }

        /// Ask RenderPearl to enable KHR acceleration structures, ray queries
        /// and device addresses at device creation. The callback runs even
        /// when Vulkan lacks these features. Check [Frame::ray_query] first.
        pub fn register_ray_query(callback: impl Fn(&Frame) + Send + Sync + 'static) {
            request_ray_query();
            register(callback);
        }

        /// Request optional ray queries for a world pass or precompiled pipeline.
        pub fn request_ray_query() {
            if !fabric_bindings::RAY_QUERY {
                let _: crate::Result<()> =
                    fabric_bindings::omitted("__rustfabric_use_v2[vulkan.ray_query]__");
            }
        }

        /// Run immediately after terrain and entities, before the hand,
        /// post-processing and HUD. The original depth image is still available.
        pub fn register_world(callback: impl Fn(&Frame, &World) + Send + Sync + 'static) {
            if !fabric_bindings::WORLD {
                let _: crate::Result<()> =
                    fabric_bindings::omitted("__rustfabric_use_v2[vulkan.world]__");
            }
            fabric_vulkan::register_world(callback);
        }

        /// Prepare device resources at the beginning of rendering, including
        /// title screens. Called until all such callbacks return true. Store
        /// state in [Frame::with_resource] and avoid blocking the render thread.
        pub fn register_prepare(callback: impl Fn(&Frame) -> bool + Send + Sync + 'static) {
            if !fabric_bindings::PREPARE {
                let _: crate::Result<()> =
                    fabric_bindings::omitted("__rustfabric_use_v2[vulkan.prepare]__");
            }
            fabric_vulkan::register_prepare(callback);
        }
    }
    /// Client events. Fabric may deliver configuration INIT, START and
    /// connection DISCONNECT on Netty. Their local callbacks require `Send + Sync`
    /// and must avoid game-thread work. Other local client callbacks can
    /// capture thread-local state.
    ///
    /// ```
    /// use fabric::client::event::ClientPlayConnectionEvents;
    /// use std::{cell::Cell, rc::Rc, sync::atomic::{AtomicBool, Ordering}};
    /// let ready = Rc::new(Cell::new(false));
    /// ClientPlayConnectionEvents::INIT.register_local(move |_, _| {
    ///     ready.set(true);
    ///     Ok(())
    /// });
    /// static DISCONNECTED: AtomicBool = AtomicBool::new(false);
    /// ClientPlayConnectionEvents::DISCONNECT.register_local(|_, _| {
    ///     DISCONNECTED.store(true, Ordering::Release);
    ///     Ok(())
    /// });
    /// ```
    ///
    /// ```compile_fail
    /// use fabric::client::event::ClientPlayConnectionEvents;
    /// let closed = std::rc::Rc::new(std::cell::Cell::new(false));
    /// ClientPlayConnectionEvents::DISCONNECT.register_local(move |_, _| {
    ///     closed.set(true);
    ///     Ok(())
    /// });
    /// ```
    pub mod event {
        pub use crate::events::client::*;
    }
}
pub mod event {
    #[cfg(any(feature = "parallel", feature = "async"))]
    pub use crate::events::ReadyTick;
    pub use crate::events::server::*;
    pub use crate::events::{
        Action, Captured, EventResult, Guarded, HeldItems, Snapshot, SnapshotTick, Tick, TriState,
        filter,
    };
    pub use crate::events::{
        FluidContainer, PermissionKey, PermissionKind, PermissionSubject, PermissionValue,
        SubjectKind,
    };
}
/// Fabric data-loading callbacks. Views are borrowed from the invocation.
/// A replacement of `None` leaves the decision to later listeners.
pub mod data {
    pub use fabric_bindings::{
        Advancement, AdvancementBuilder, AdvancementHolder, AdvancementRegistry, AdvancementSource,
        DimensionHolder, DynamicRegistryView, EnvironmentAttributeMap, EnvironmentAttributes,
        Identifier, LookupProvider, LootContext, LootDrops, LootTable, LootTableBuilder,
        LootTableHolder, LootTableRegistry, LootTableSource, ResourceManager, SynchronizedRecipes,
    };
}
pub mod networking {
    pub use crate::content::protocol::{ModProtocol, ProtocolId, ProtocolPeer, RemoteProtocol};
    pub use fabric_bindings::{
        ChannelList, GameProfile, Instant, LoginPacketSender, LoginSynchronizer, PacketSender,
    };
}
pub mod item {
    pub use fabric_bindings::{
        BlockTransformData, BlockTransforms, CreativeTabOutput, CreativeTabVisibility,
        EnchantingContext, ItemComponentContext, ResourceSource, TooltipLines,
    };
}
pub mod entity {
    pub use fabric_bindings::DefaultAttributeContext;
    pub use fabric_bindings::EffectEventContext;
}

#[cfg(not(feature = "vulkan"))]
#[doc(hidden)]
#[macro_export]
macro_rules! export_vulkan {
    ($name:literal) => {};
}

#[doc(hidden)]
pub mod __private {
    pub use crate::client::keys as client_keys;
    pub use crate::client::{sections as client_sections, ui as client_ui};
    fabric_bindings::if_content_block_switch! { pub use crate::content::switch_block; }
    fabric_bindings::if_content_block_tick! { pub use crate::content::tick_block; }
    fabric_bindings::if_content_block_use! { pub use crate::content::use_block; }
    fabric_bindings::if_content_item_use! { pub use crate::content::use_item; }
    pub use crate::content::attachment::changed as attachment_changed;
    pub use crate::content::fluid::custom_fluids as content_custom_fluids;
    pub use crate::content::fluid::item_fluids as content_item_fluids;
    pub use crate::content::lookup as content_lookup;
    pub use crate::content::mob::{
        check_spawn as mob_predicate, create as create_mob, definitions as content_mobs,
        dispatch as mob_goal,
    };
    pub use crate::content::protocol::take as content_protocols;
    pub use crate::content::{
        attachments as content_attachments, biome_features as content_biome_features,
        blocks as content_blocks, components as content_components, initialize,
        items as content_items, menus as content_menus, rule_descriptors as content_rules,
        rules::changed as rule_changed,
    };
    pub use crate::events::dispatch;
    pub use crate::events::eligibility::{counts, groups};
    #[cfg(not(feature = "vulkan"))]
    pub use crate::export_vulkan;
    pub use crate::server::commands::dispatch as dispatch_command;
    pub use crate::server::play::dispatch as dispatch_play;
    pub use fabric_bindings::if_client_keys;
    pub use fabric_bindings::if_content_attachment_observe;
    // In a partially selected build data literals may already be live before
    // the pack loader is selected. Emit the pack record only with its helper.
    pub use fabric_bindings::CONTENT_BUILTIN_PACKS;
    pub use fabric_bindings::if_content_creative_tabs;
    pub use fabric_bindings::if_content_custom_fluids;
    pub use fabric_bindings::if_content_dynamic_path;
    pub use fabric_bindings::if_content_item_fluids;
    pub use fabric_bindings::if_content_providers;
    pub use fabric_bindings::if_content_registry_tables;
    pub use fabric_bindings::if_protocol_install;
    pub use fabric_bindings::{
        SELECTION, export_dispatch, omitted, package_data, retains_reflection,
    };
    pub use fabric_bindings::{
        if_client_options, if_client_sections, if_client_startup, if_content_attachments,
        if_content_biome_features, if_content_block_switch, if_content_block_tick,
        if_content_block_use, if_content_blocks, if_content_components, if_content_item_use,
        if_content_items, if_content_menus, if_content_mob_goals, if_content_mob_predicate,
        if_content_mobs, if_content_rule_change, if_content_rules, if_vulkan,
    };
    pub use fabric_bindings::{
        if_content_registry_sync, if_content_sync_add, if_content_sync_remap,
    };
    pub use fabric_runtime::jni;
    pub use fabric_runtime::{
        Entries, EnvUnowned, JClass, JObject, Missing, Probe, Segment, contain_unwind, flags,
        subscriptions, with_segments,
    };
    #[cfg(feature = "vulkan")]
    pub use fabric_vulkan::export_vulkan;
}
