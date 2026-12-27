// Generated Rust signatures for the complete validated API.
const SIGNATURES_API: u64 = 14869819109919278700u64;
#[cfg(rf_facade)]
mod signatures {
    #[cfg(not(rf_live = "type.Advancement"))]
    opaque!(Advancement);
    #[cfg(not(rf_live = "type.AdvancementBuilder"))]
    opaque!(AdvancementBuilder);
    #[cfg(not(rf_live = "type.AdvancementHolder"))]
    opaque!(AdvancementHolder);
    #[cfg(not(rf_live = "type.AdvancementRegistry"))]
    opaque!(AdvancementRegistry);
    #[cfg(not(rf_live = "type.AvatarRenderState"))]
    opaque!(AvatarRenderState);
    #[cfg(not(rf_live = "type.Block"))]
    opaque!(Block);
    #[cfg(not(rf_live = "type.BlockEntity"))]
    opaque!(BlockEntity);
    #[cfg(not(rf_live = "type.BlockHitResult"))]
    opaque!(BlockHitResult);
    #[cfg(not(rf_live = "type.BlockModelBuilder"))]
    opaque!(BlockModelBuilder);
    #[cfg(not(rf_live = "type.BlockOutlineRenderState"))]
    opaque!(BlockOutlineRenderState);
    #[cfg(not(rf_live = "type.BlockPos"))]
    opaque!(BlockPos);
    #[cfg(not(rf_live = "type.BlockState"))]
    opaque!(BlockState);
    #[cfg(not(rf_live = "type.BlockTransformData"))]
    opaque!(BlockTransformData);
    #[cfg(not(rf_live = "type.BlockTransforms"))]
    opaque!(BlockTransforms);
    #[cfg(not(rf_live = "type.Camera"))]
    opaque!(Camera);
    #[cfg(not(rf_live = "type.ChannelList"))]
    opaque!(ChannelList);
    #[cfg(not(rf_live = "type.CharacterEvent"))]
    opaque!(CharacterEvent);
    #[cfg(not(rf_live = "type.ChatTypeBound"))]
    opaque!(ChatTypeBound);
    #[cfg(not(rf_live = "type.ChunkPos"))]
    opaque!(ChunkPos);
    #[cfg(not(rf_live = "type.ClientCommandDispatcher"))]
    opaque!(ClientCommandDispatcher);
    #[cfg(not(rf_live = "type.ClientConfigurationPacketListenerImpl"))]
    opaque!(ClientConfigurationPacketListenerImpl);
    #[cfg(not(rf_live = "type.ClientHandshakePacketListenerImpl"))]
    opaque!(ClientHandshakePacketListenerImpl);
    #[cfg(not(rf_live = "type.ClientLevel"))]
    opaque!(ClientLevel);
    #[cfg(not(rf_live = "type.ClientLevelData"))]
    opaque!(ClientLevelData);
    #[cfg(not(rf_live = "type.ClientPacketListener"))]
    opaque!(ClientPacketListener);
    #[cfg(not(rf_live = "type.ClientTooltipComponent"))]
    opaque!(ClientTooltipComponent);
    #[cfg(not(rf_live = "type.CloseableResourceManager"))]
    opaque!(CloseableResourceManager);
    #[cfg(not(rf_live = "type.CommandBuildContext"))]
    opaque!(CommandBuildContext);
    #[cfg(not(rf_live = "type.CommandSourceStack"))]
    opaque!(CommandSourceStack);
    #[cfg(not(rf_live = "type.Component"))]
    opaque!(Component);
    #[cfg(not(rf_live = "type.ContainerItemContext"))]
    opaque!(ContainerItemContext);
    #[cfg(not(rf_live = "type.ConversionParams"))]
    opaque!(ConversionParams);
    #[cfg(not(rf_live = "type.CreativeModeTab"))]
    opaque!(CreativeModeTab);
    #[cfg(not(rf_live = "type.CreativeTabOutput"))]
    opaque!(CreativeTabOutput);
    #[cfg(not(rf_live = "type.DamageSource"))]
    opaque!(DamageSource);
    #[cfg(not(rf_live = "type.DefaultAttributeContext"))]
    opaque!(DefaultAttributeContext);
    #[cfg(not(rf_live = "type.DeltaTracker"))]
    opaque!(DeltaTracker);
    #[cfg(not(rf_live = "type.DimensionHolder"))]
    opaque!(DimensionHolder);
    #[cfg(not(rf_live = "type.DynamicRegistryView"))]
    opaque!(DynamicRegistryView);
    #[cfg(not(rf_live = "type.EffectEventContext"))]
    opaque!(EffectEventContext);
    #[cfg(not(rf_live = "type.Enchantment"))]
    opaque!(Enchantment);
    #[cfg(not(rf_live = "type.EnchantmentBuilder"))]
    opaque!(EnchantmentBuilder);
    #[cfg(not(rf_live = "type.EnchantmentHolder"))]
    opaque!(EnchantmentHolder);
    #[cfg(not(rf_live = "type.Entity"))]
    opaque!(Entity);
    #[cfg(not(rf_live = "type.EntityHitResult"))]
    opaque!(EntityHitResult);
    #[cfg(not(rf_live = "type.EntityRendererContext"))]
    opaque!(EntityRendererContext);
    #[cfg(not(rf_live = "type.EntityType"))]
    opaque!(EntityType);
    #[cfg(not(rf_live = "type.EnvironmentAttributeMap"))]
    opaque!(EnvironmentAttributeMap);
    #[cfg(not(rf_live = "type.EnvironmentAttributes"))]
    opaque!(EnvironmentAttributes);
    #[cfg(not(rf_live = "type.EquipmentSlot"))]
    opaque!(EquipmentSlot);
    #[cfg(not(rf_live = "type.FeatureFlagSet"))]
    opaque!(FeatureFlagSet);
    #[cfg(not(rf_live = "type.FluidState"))]
    opaque!(FluidState);
    #[cfg(not(rf_live = "type.Font"))]
    opaque!(Font);
    #[cfg(not(rf_live = "type.FoodData"))]
    opaque!(FoodData);
    #[cfg(not(rf_live = "type.GameProfile"))]
    opaque!(GameProfile);
    #[cfg(not(rf_live = "type.Gui"))]
    opaque!(Gui);
    #[cfg(not(rf_live = "type.GuiGraphicsExtractor"))]
    opaque!(GuiGraphicsExtractor);
    #[cfg(not(rf_live = "type.HitResult"))]
    opaque!(HitResult);
    #[cfg(not(rf_live = "type.HolderProvider"))]
    opaque!(HolderProvider);
    #[cfg(not(rf_live = "type.Identifier"))]
    opaque!(Identifier);
    #[cfg(not(rf_live = "type.Instant"))]
    opaque!(Instant);
    #[cfg(not(rf_live = "type.IntegratedServer"))]
    opaque!(IntegratedServer);
    #[cfg(not(rf_live = "type.Inventory"))]
    opaque!(Inventory);
    #[cfg(not(rf_live = "type.Item"))]
    opaque!(Item);
    #[cfg(not(rf_live = "type.ItemComponentContext"))]
    opaque!(ItemComponentContext);
    #[cfg(not(rf_live = "type.ItemStack"))]
    opaque!(ItemStack);
    #[cfg(not(rf_live = "type.KeyEvent"))]
    opaque!(KeyEvent);
    #[cfg(not(rf_live = "type.Level"))]
    opaque!(Level);
    #[cfg(not(rf_live = "type.LevelAccessor"))]
    opaque!(LevelAccessor);
    #[cfg(not(rf_live = "type.LevelChunk"))]
    opaque!(LevelChunk);
    #[cfg(not(rf_live = "type.LevelData"))]
    opaque!(LevelData);
    #[cfg(not(rf_live = "type.LevelExtractionContext"))]
    opaque!(LevelExtractionContext);
    #[cfg(not(rf_live = "type.LevelRenderPassRenderContext"))]
    opaque!(LevelRenderPassRenderContext);
    #[cfg(not(rf_live = "type.LevelRenderState"))]
    opaque!(LevelRenderState);
    #[cfg(not(rf_live = "type.LevelSubmitContext"))]
    opaque!(LevelSubmitContext);
    #[cfg(not(rf_live = "type.LevelTerrainRenderContext"))]
    opaque!(LevelTerrainRenderContext);
    #[cfg(not(rf_live = "type.LevelTranslucentRenderContext"))]
    opaque!(LevelTranslucentRenderContext);
    #[cfg(not(rf_live = "type.LivingEntity"))]
    opaque!(LivingEntity);
    #[cfg(not(rf_live = "type.LivingEntityRenderer"))]
    opaque!(LivingEntityRenderer);
    #[cfg(not(rf_live = "type.LocalPlayer"))]
    opaque!(LocalPlayer);
    #[cfg(not(rf_live = "type.LoginPacketSender"))]
    opaque!(LoginPacketSender);
    #[cfg(not(rf_live = "type.LoginSynchronizer"))]
    opaque!(LoginSynchronizer);
    #[cfg(not(rf_live = "type.LookupProvider"))]
    opaque!(LookupProvider);
    #[cfg(not(rf_live = "type.LootContext"))]
    opaque!(LootContext);
    #[cfg(not(rf_live = "type.LootDrops"))]
    opaque!(LootDrops);
    #[cfg(not(rf_live = "type.LootTable"))]
    opaque!(LootTable);
    #[cfg(not(rf_live = "type.LootTableBuilder"))]
    opaque!(LootTableBuilder);
    #[cfg(not(rf_live = "type.LootTableHolder"))]
    opaque!(LootTableHolder);
    #[cfg(not(rf_live = "type.LootTableRegistry"))]
    opaque!(LootTableRegistry);
    #[cfg(not(rf_live = "type.Minecraft"))]
    opaque!(Minecraft);
    #[cfg(not(rf_live = "type.MinecraftServer"))]
    opaque!(MinecraftServer);
    #[cfg(not(rf_live = "type.Mob"))]
    opaque!(Mob);
    #[cfg(not(rf_live = "type.MobEffectInstance"))]
    opaque!(MobEffectInstance);
    #[cfg(not(rf_live = "type.MouseButtonEvent"))]
    opaque!(MouseButtonEvent);
    #[cfg(not(rf_live = "type.MutableComponent"))]
    opaque!(MutableComponent);
    #[cfg(not(rf_live = "type.PacketSender"))]
    opaque!(PacketSender);
    #[cfg(not(rf_live = "type.PermissionContext"))]
    opaque!(PermissionContext);
    #[cfg(not(rf_live = "type.PermissionNode"))]
    opaque!(PermissionNode);
    #[cfg(not(rf_live = "type.Player"))]
    opaque!(Player);
    #[cfg(not(rf_live = "type.PlayerChatMessage"))]
    opaque!(PlayerChatMessage);
    #[cfg(not(rf_live = "type.PlayerList"))]
    opaque!(PlayerList);
    #[cfg(not(rf_live = "type.RegistryAccess"))]
    opaque!(RegistryAccess);
    #[cfg(not(rf_live = "type.RenderLayerRegistration"))]
    opaque!(RenderLayerRegistration);
    #[cfg(not(rf_live = "type.ResourceKey"))]
    opaque!(ResourceKey);
    #[cfg(not(rf_live = "type.ResourceManager"))]
    opaque!(ResourceManager);
    #[cfg(not(rf_live = "type.ResourceSource"))]
    opaque!(ResourceSource);
    #[cfg(not(rf_live = "type.Screen"))]
    opaque!(Screen);
    #[cfg(not(rf_live = "type.ServerCommandDispatcher"))]
    opaque!(ServerCommandDispatcher);
    #[cfg(not(rf_live = "type.ServerConfigurationPacketListenerImpl"))]
    opaque!(ServerConfigurationPacketListenerImpl);
    #[cfg(not(rf_live = "type.ServerGamePacketListenerImpl"))]
    opaque!(ServerGamePacketListenerImpl);
    #[cfg(not(rf_live = "type.ServerLevel"))]
    opaque!(ServerLevel);
    #[cfg(not(rf_live = "type.ServerLoginPacketListenerImpl"))]
    opaque!(ServerLoginPacketListenerImpl);
    #[cfg(not(rf_live = "type.ServerPlayer"))]
    opaque!(ServerPlayer);
    #[cfg(not(rf_live = "type.Slot"))]
    opaque!(Slot);
    #[cfg(not(rf_live = "type.SlotAccess"))]
    opaque!(SlotAccess);
    #[cfg(not(rf_live = "type.SynchronizedRecipes"))]
    opaque!(SynchronizedRecipes);
    #[cfg(not(rf_live = "type.TooltipComponent"))]
    opaque!(TooltipComponent);
    #[cfg(not(rf_live = "type.TooltipContext"))]
    opaque!(TooltipContext);
    #[cfg(not(rf_live = "type.TooltipFlag"))]
    opaque!(TooltipFlag);
    #[cfg(not(rf_live = "type.TooltipLines"))]
    opaque!(TooltipLines);
    #[cfg(not(rf_live = "type.UseOnContext"))]
    opaque!(UseOnContext);
    #[cfg(not(rf_live = "type.Vec3"))]
    opaque!(Vec3);
}
///net.minecraft.advancements.Advancement
pub type Advancement<'frame, 'local> = View<'frame, 'local, raw::Advancement<'local>>;
#[cfg(rf_facade)]
impl<'frame, 'local> Advancement<'frame, 'local> {
    #[cfg(not(rf_live = "method.Advancement.is_root"))]
    #[inline]
    pub fn is_root(&self) -> Result<bool> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.Advancement.is_root]__")
    }
    #[cfg(not(rf_live = "method.Advancement.sends_telemetry_event"))]
    #[inline]
    pub fn sends_telemetry_event(&self) -> Result<bool> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.Advancement.sends_telemetry_event]__")
    }
    #[cfg(not(rf_live = "method.Advancement.to_builder"))]
    #[inline]
    pub fn to_builder(&self) -> Result<AdvancementBuilder<'frame, 'local>> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.Advancement.to_builder]__")
    }
}
///net.minecraft.advancements.Advancement$Builder
pub type AdvancementBuilder<'frame, 'local> = View<
    'frame,
    'local,
    raw::AdvancementBuilder<'local>,
>;
#[cfg(rf_facade)]
impl<'frame, 'local> AdvancementBuilder<'frame, 'local> {
    #[cfg(not(rf_live = "method.AdvancementBuilder.parent_with_advancement_holder"))]
    #[inline]
    pub fn parent_with_advancement_holder(
        &self,
        arg0: &AdvancementHolder<'frame, 'local>,
    ) -> Result<AdvancementBuilder<'frame, 'local>> {
        let _ = (arg0,);
        omitted(
            "__rustfabric_use_v2[method.AdvancementBuilder.parent_with_advancement_holder]__",
        )
    }
    #[cfg(not(rf_live = "method.AdvancementBuilder.parent_with_identifier"))]
    #[inline]
    pub fn parent_with_identifier(
        &self,
        arg0: &Identifier<'frame, 'local>,
    ) -> Result<AdvancementBuilder<'frame, 'local>> {
        let _ = (arg0,);
        omitted(
            "__rustfabric_use_v2[method.AdvancementBuilder.parent_with_identifier]__",
        )
    }
    #[cfg(not(rf_live = "method.AdvancementBuilder.sends_telemetry_event"))]
    #[inline]
    pub fn sends_telemetry_event(&self) -> Result<AdvancementBuilder<'frame, 'local>> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.AdvancementBuilder.sends_telemetry_event]__")
    }
    #[cfg(not(rf_live = "method.AdvancementBuilder.build"))]
    #[inline]
    pub fn build(
        &self,
        arg0: &Identifier<'frame, 'local>,
    ) -> Result<AdvancementHolder<'frame, 'local>> {
        let _ = (arg0,);
        omitted("__rustfabric_use_v2[method.AdvancementBuilder.build]__")
    }
    #[cfg(not(rf_live = "method.AdvancementBuilder.remove_criterion"))]
    #[inline]
    pub fn remove_criterion(
        &self,
        arg0: &str,
    ) -> Result<AdvancementBuilder<'frame, 'local>> {
        let _ = (arg0,);
        omitted("__rustfabric_use_v2[method.AdvancementBuilder.remove_criterion]__")
    }
    #[cfg(not(rf_live = "method.AdvancementBuilder.require_criterion"))]
    #[inline]
    pub fn require_criterion(
        &self,
        arg0: &str,
    ) -> Result<AdvancementBuilder<'frame, 'local>> {
        let _ = (arg0,);
        omitted("__rustfabric_use_v2[method.AdvancementBuilder.require_criterion]__")
    }
}
///net.minecraft.advancements.AdvancementHolder
pub type AdvancementHolder<'frame, 'local> = View<
    'frame,
    'local,
    raw::AdvancementHolder<'local>,
>;
#[cfg(rf_facade)]
impl<'frame, 'local> AdvancementHolder<'frame, 'local> {
    #[cfg(not(rf_live = "method.AdvancementHolder.id"))]
    #[inline]
    pub fn id(&self) -> Result<Identifier<'frame, 'local>> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.AdvancementHolder.id]__")
    }
    #[cfg(not(rf_live = "method.AdvancementHolder.value"))]
    #[inline]
    pub fn value(&self) -> Result<Advancement<'frame, 'local>> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.AdvancementHolder.value]__")
    }
}
///net.minecraft.core.Registry
pub type AdvancementRegistry<'frame, 'local> = View<
    'frame,
    'local,
    raw::AdvancementRegistry<'local>,
>;
#[cfg(rf_facade)]
impl<'frame, 'local> AdvancementRegistry<'frame, 'local> {}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AdvancementSource {
    Vanilla,
    Mod,
    DataPack,
    Replaced,
    Unknown(i32),
}
impl AdvancementSource {
    pub const fn from_ordinal(index: i32) -> Self {
        match index {
            0i32 => Self::Vanilla,
            1i32 => Self::Mod,
            2i32 => Self::DataPack,
            3i32 => Self::Replaced,
            other => Self::Unknown(other),
        }
    }
    pub const fn ordinal(self) -> i32 {
        match self {
            Self::Vanilla => 0i32,
            Self::Mod => 1i32,
            Self::DataPack => 2i32,
            Self::Replaced => 3i32,
            Self::Unknown(index) => index,
        }
    }
    pub const fn java_name(self) -> Option<&'static str> {
        match self {
            Self::Vanilla => Some("VANILLA"),
            Self::Mod => Some("MOD"),
            Self::DataPack => Some("DATA_PACK"),
            Self::Replaced => Some("REPLACED"),
            Self::Unknown(_) => None,
        }
    }
}
pub enum AnvilScreen {}
impl projected::Screen for AnvilScreen {}
impl EventScreen for AnvilScreen {
    const NAME: &'static str = stringify!(AnvilScreen);
}
#[cfg(all(rf_facade, not(rf_live = "type.AnvilScreen")))]
impl ScreenType for AnvilScreen {
    fn matches(_: &Screen<'_, '_>) -> Result<bool> {
        omitted("__rustfabric_use_v2[screen.AnvilScreen]__")
    }
}
///net.minecraft.client.renderer.entity.state.AvatarRenderState
pub type AvatarRenderState<'frame, 'local> = View<
    'frame,
    'local,
    raw::AvatarRenderState<'local>,
>;
#[cfg(rf_facade)]
impl<'frame, 'local> AvatarRenderState<'frame, 'local> {
    #[cfg(not(rf_live = "method.AvatarRenderState.cape_flap"))]
    #[inline]
    pub fn cape_flap(&self) -> Result<f32> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.AvatarRenderState.cape_flap]__")
    }
    #[cfg(not(rf_live = "method.AvatarRenderState.is_spectator"))]
    #[inline]
    pub fn is_spectator(&self) -> Result<bool> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.AvatarRenderState.is_spectator]__")
    }
    #[cfg(not(rf_live = "method.AvatarRenderState.show_cape"))]
    #[inline]
    pub fn show_cape(&self) -> Result<bool> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.AvatarRenderState.show_cape]__")
    }
}
///net.minecraft.world.level.block.Block
pub type Block<'frame, 'local> = View<'frame, 'local, raw::Block<'local>>;
#[cfg(rf_facade)]
impl<'frame, 'local> Block<'frame, 'local> {
    #[cfg(not(rf_live = "method.Block.name"))]
    #[inline]
    pub fn name(&self) -> Result<MutableComponent<'frame, 'local>> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.Block.name]__")
    }
    #[cfg(not(rf_live = "method.Block.default_block_state"))]
    #[inline]
    pub fn default_block_state(&self) -> Result<BlockState<'frame, 'local>> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.Block.default_block_state]__")
    }
    #[cfg(not(rf_live = "method.Block.as_item"))]
    #[inline]
    pub fn as_item(&self) -> Result<Item<'frame, 'local>> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.Block.as_item]__")
    }
    #[cfg(not(rf_live = "method.Block.description_id"))]
    #[inline]
    pub fn description_id(&self) -> Result<String> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.Block.description_id]__")
    }
}
///net.minecraft.world.level.block.entity.BlockEntity
pub type BlockEntity<'frame, 'local> = View<'frame, 'local, raw::BlockEntity<'local>>;
#[cfg(rf_facade)]
impl<'frame, 'local> BlockEntity<'frame, 'local> {
    #[cfg(not(rf_live = "method.BlockEntity.level"))]
    #[inline]
    pub fn level(&self) -> Result<Option<Level<'frame, 'local>>> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.BlockEntity.level]__")
    }
    #[cfg(not(rf_live = "method.BlockEntity.has_level"))]
    #[inline]
    pub fn has_level(&self) -> Result<bool> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.BlockEntity.has_level]__")
    }
    #[cfg(not(rf_live = "method.BlockEntity.block_pos"))]
    #[inline]
    pub fn block_pos(&self) -> Result<BlockPos<'frame, 'local>> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.BlockEntity.block_pos]__")
    }
    #[cfg(not(rf_live = "method.BlockEntity.block_state"))]
    #[inline]
    pub fn block_state(&self) -> Result<BlockState<'frame, 'local>> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.BlockEntity.block_state]__")
    }
    #[cfg(not(rf_live = "method.BlockEntity.is_removed"))]
    #[inline]
    pub fn is_removed(&self) -> Result<bool> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.BlockEntity.is_removed]__")
    }
}
///net.minecraft.world.phys.BlockHitResult
pub type BlockHitResult<'frame, 'local> = View<
    'frame,
    'local,
    raw::BlockHitResult<'local>,
>;
#[cfg(rf_facade)]
impl<'frame, 'local> BlockHitResult<'frame, 'local> {
    #[cfg(not(rf_live = "method.BlockHitResult.block_pos"))]
    #[inline]
    pub fn block_pos(&self) -> Result<BlockPos<'frame, 'local>> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.BlockHitResult.block_pos]__")
    }
    #[cfg(not(rf_live = "method.BlockHitResult.direction"))]
    #[inline]
    pub fn direction(&self) -> Result<Direction> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.BlockHitResult.direction]__")
    }
    #[cfg(not(rf_live = "method.BlockHitResult.type_"))]
    #[inline]
    pub fn type_(&self) -> Result<HitResultType> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.BlockHitResult.type_]__")
    }
    #[cfg(not(rf_live = "method.BlockHitResult.is_inside"))]
    #[inline]
    pub fn is_inside(&self) -> Result<bool> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.BlockHitResult.is_inside]__")
    }
    #[cfg(not(rf_live = "method.BlockHitResult.is_world_border_hit"))]
    #[inline]
    pub fn is_world_border_hit(&self) -> Result<bool> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.BlockHitResult.is_world_border_hit]__")
    }
    #[cfg(not(rf_live = "method.BlockHitResult.location"))]
    #[inline]
    pub fn location(&self) -> Result<Vec3<'frame, 'local>> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.BlockHitResult.location]__")
    }
}
///net.minecraft.client.renderer.block.BuiltInBlockModels$Builder
pub type BlockModelBuilder<'frame, 'local> = View<
    'frame,
    'local,
    raw::BlockModelBuilder<'local>,
>;
#[cfg(rf_facade)]
impl<'frame, 'local> BlockModelBuilder<'frame, 'local> {}
///net.minecraft.client.renderer.state.level.BlockOutlineRenderState
pub type BlockOutlineRenderState<'frame, 'local> = View<
    'frame,
    'local,
    raw::BlockOutlineRenderState<'local>,
>;
#[cfg(rf_facade)]
impl<'frame, 'local> BlockOutlineRenderState<'frame, 'local> {}
///net.minecraft.core.BlockPos
pub type BlockPos<'frame, 'local> = View<'frame, 'local, raw::BlockPos<'local>>;
#[cfg(rf_facade)]
impl<'frame, 'local> BlockPos<'frame, 'local> {
    #[cfg(not(rf_live = "method.BlockPos.as_long"))]
    #[inline]
    pub fn as_long(&self) -> Result<i64> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.BlockPos.as_long]__")
    }
    #[cfg(not(rf_live = "method.BlockPos.above"))]
    #[inline]
    pub fn above(&self) -> Result<BlockPos<'frame, 'local>> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.BlockPos.above]__")
    }
    #[cfg(not(rf_live = "method.BlockPos.above_with_int"))]
    #[inline]
    pub fn above_with_int(&self, arg0: i32) -> Result<BlockPos<'frame, 'local>> {
        let _ = (arg0,);
        omitted("__rustfabric_use_v2[method.BlockPos.above_with_int]__")
    }
    #[cfg(not(rf_live = "method.BlockPos.below"))]
    #[inline]
    pub fn below(&self) -> Result<BlockPos<'frame, 'local>> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.BlockPos.below]__")
    }
    #[cfg(not(rf_live = "method.BlockPos.below_with_int"))]
    #[inline]
    pub fn below_with_int(&self, arg0: i32) -> Result<BlockPos<'frame, 'local>> {
        let _ = (arg0,);
        omitted("__rustfabric_use_v2[method.BlockPos.below_with_int]__")
    }
    #[cfg(not(rf_live = "method.BlockPos.north"))]
    #[inline]
    pub fn north(&self) -> Result<BlockPos<'frame, 'local>> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.BlockPos.north]__")
    }
    #[cfg(not(rf_live = "method.BlockPos.north_with_int"))]
    #[inline]
    pub fn north_with_int(&self, arg0: i32) -> Result<BlockPos<'frame, 'local>> {
        let _ = (arg0,);
        omitted("__rustfabric_use_v2[method.BlockPos.north_with_int]__")
    }
    #[cfg(not(rf_live = "method.BlockPos.south"))]
    #[inline]
    pub fn south(&self) -> Result<BlockPos<'frame, 'local>> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.BlockPos.south]__")
    }
    #[cfg(not(rf_live = "method.BlockPos.south_with_int"))]
    #[inline]
    pub fn south_with_int(&self, arg0: i32) -> Result<BlockPos<'frame, 'local>> {
        let _ = (arg0,);
        omitted("__rustfabric_use_v2[method.BlockPos.south_with_int]__")
    }
    #[cfg(not(rf_live = "method.BlockPos.west"))]
    #[inline]
    pub fn west(&self) -> Result<BlockPos<'frame, 'local>> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.BlockPos.west]__")
    }
    #[cfg(not(rf_live = "method.BlockPos.west_with_int"))]
    #[inline]
    pub fn west_with_int(&self, arg0: i32) -> Result<BlockPos<'frame, 'local>> {
        let _ = (arg0,);
        omitted("__rustfabric_use_v2[method.BlockPos.west_with_int]__")
    }
    #[cfg(not(rf_live = "method.BlockPos.east"))]
    #[inline]
    pub fn east(&self) -> Result<BlockPos<'frame, 'local>> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.BlockPos.east]__")
    }
    #[cfg(not(rf_live = "method.BlockPos.east_with_int"))]
    #[inline]
    pub fn east_with_int(&self, arg0: i32) -> Result<BlockPos<'frame, 'local>> {
        let _ = (arg0,);
        omitted("__rustfabric_use_v2[method.BlockPos.east_with_int]__")
    }
    #[cfg(not(rf_live = "method.BlockPos.x"))]
    #[inline]
    pub fn x(&self) -> Result<i32> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.BlockPos.x]__")
    }
    #[cfg(not(rf_live = "method.BlockPos.y"))]
    #[inline]
    pub fn y(&self) -> Result<i32> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.BlockPos.y]__")
    }
    #[cfg(not(rf_live = "method.BlockPos.z"))]
    #[inline]
    pub fn z(&self) -> Result<i32> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.BlockPos.z]__")
    }
    #[cfg(not(rf_live = "method.BlockPos.to_short_string"))]
    #[inline]
    pub fn to_short_string(&self) -> Result<String> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.BlockPos.to_short_string]__")
    }
}
///net.minecraft.world.level.block.state.BlockState
pub type BlockState<'frame, 'local> = View<'frame, 'local, raw::BlockState<'local>>;
#[cfg(rf_facade)]
impl<'frame, 'local> BlockState<'frame, 'local> {
    #[cfg(not(rf_live = "method.BlockState.block"))]
    #[inline]
    pub fn block(&self) -> Result<Block<'frame, 'local>> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.BlockState.block]__")
    }
    #[cfg(not(rf_live = "method.BlockState.is_solid"))]
    #[inline]
    pub fn is_solid(&self) -> Result<bool> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.BlockState.is_solid]__")
    }
    #[cfg(not(rf_live = "method.BlockState.light_emission"))]
    #[inline]
    pub fn light_emission(&self) -> Result<i32> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.BlockState.light_emission]__")
    }
    #[cfg(not(rf_live = "method.BlockState.is_air"))]
    #[inline]
    pub fn is_air(&self) -> Result<bool> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.BlockState.is_air]__")
    }
    #[cfg(not(rf_live = "method.BlockState.is_signal_source"))]
    #[inline]
    pub fn is_signal_source(&self) -> Result<bool> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.BlockState.is_signal_source]__")
    }
    #[cfg(not(rf_live = "method.BlockState.has_block_entity"))]
    #[inline]
    pub fn has_block_entity(&self) -> Result<bool> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.BlockState.has_block_entity]__")
    }
}
///net.minecraft.core.component.BlockTransformer$BlockTransformData
pub type BlockTransformData<'frame, 'local> = View<
    'frame,
    'local,
    raw::BlockTransformData<'local>,
>;
#[cfg(rf_facade)]
impl<'frame, 'local> BlockTransformData<'frame, 'local> {}
///java.util.List
pub type BlockTransforms<'frame, 'local> = View<
    'frame,
    'local,
    raw::BlockTransforms<'local>,
>;
#[cfg(rf_facade)]
impl<'frame, 'local> BlockTransforms<'frame, 'local> {
    #[cfg(not(rf_live = "method.BlockTransforms.size"))]
    #[inline]
    pub fn size(&self) -> Result<i32> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.BlockTransforms.size]__")
    }
    #[cfg(not(rf_live = "method.BlockTransforms.is_empty"))]
    #[inline]
    pub fn is_empty(&self) -> Result<bool> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.BlockTransforms.is_empty]__")
    }
    #[cfg(not(rf_live = "method.BlockTransforms.get"))]
    #[inline]
    pub fn get(&self, arg0: i32) -> Result<BlockTransformData<'frame, 'local>> {
        let _ = (arg0,);
        omitted("__rustfabric_use_v2[method.BlockTransforms.get]__")
    }
    #[cfg(not(rf_live = "method.BlockTransforms.add"))]
    #[inline]
    pub fn add(&self, arg0: &BlockTransformData<'frame, 'local>) -> Result<bool> {
        let _ = (arg0,);
        omitted("__rustfabric_use_v2[method.BlockTransforms.add]__")
    }
    #[cfg(not(rf_live = "method.BlockTransforms.remove"))]
    #[inline]
    pub fn remove(&self, arg0: i32) -> Result<BlockTransformData<'frame, 'local>> {
        let _ = (arg0,);
        omitted("__rustfabric_use_v2[method.BlockTransforms.remove]__")
    }
    #[cfg(not(rf_live = "method.BlockTransforms.clear"))]
    #[inline]
    pub fn clear(&self) -> Result<()> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.BlockTransforms.clear]__")
    }
}
pub enum BookViewScreen {}
impl projected::Screen for BookViewScreen {}
impl EventScreen for BookViewScreen {
    const NAME: &'static str = stringify!(BookViewScreen);
}
#[cfg(all(rf_facade, not(rf_live = "type.BookViewScreen")))]
impl ScreenType for BookViewScreen {
    fn matches(_: &Screen<'_, '_>) -> Result<bool> {
        omitted("__rustfabric_use_v2[screen.BookViewScreen]__")
    }
}
///net.minecraft.client.Camera
pub type Camera<'frame, 'local> = View<'frame, 'local, raw::Camera<'local>>;
#[cfg(rf_facade)]
impl<'frame, 'local> Camera<'frame, 'local> {
    #[cfg(not(rf_live = "method.Camera.position"))]
    #[inline]
    pub fn position(&self) -> Result<Vec3<'frame, 'local>> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.Camera.position]__")
    }
    #[cfg(not(rf_live = "method.Camera.block_position"))]
    #[inline]
    pub fn block_position(&self) -> Result<BlockPos<'frame, 'local>> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.Camera.block_position]__")
    }
    #[cfg(not(rf_live = "method.Camera.x_rot"))]
    #[inline]
    pub fn x_rot(&self) -> Result<f32> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.Camera.x_rot]__")
    }
    #[cfg(not(rf_live = "method.Camera.y_rot"))]
    #[inline]
    pub fn y_rot(&self) -> Result<f32> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.Camera.y_rot]__")
    }
}
///java.util.List
pub type ChannelList<'frame, 'local> = View<'frame, 'local, raw::ChannelList<'local>>;
#[cfg(rf_facade)]
impl<'frame, 'local> ChannelList<'frame, 'local> {
    #[cfg(not(rf_live = "method.ChannelList.size"))]
    #[inline]
    pub fn size(&self) -> Result<i32> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.ChannelList.size]__")
    }
    #[cfg(not(rf_live = "method.ChannelList.is_empty"))]
    #[inline]
    pub fn is_empty(&self) -> Result<bool> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.ChannelList.is_empty]__")
    }
    #[cfg(not(rf_live = "method.ChannelList.get"))]
    #[inline]
    pub fn get(&self, arg0: i32) -> Result<Identifier<'frame, 'local>> {
        let _ = (arg0,);
        omitted("__rustfabric_use_v2[method.ChannelList.get]__")
    }
}
///net.minecraft.client.input.CharacterEvent
pub type CharacterEvent<'frame, 'local> = View<
    'frame,
    'local,
    raw::CharacterEvent<'local>,
>;
#[cfg(rf_facade)]
impl<'frame, 'local> CharacterEvent<'frame, 'local> {
    #[cfg(not(rf_live = "method.CharacterEvent.codepoint_as_string"))]
    #[inline]
    pub fn codepoint_as_string(&self) -> Result<String> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.CharacterEvent.codepoint_as_string]__")
    }
    #[cfg(not(rf_live = "method.CharacterEvent.is_allowed_chat_character"))]
    #[inline]
    pub fn is_allowed_chat_character(&self) -> Result<bool> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.CharacterEvent.is_allowed_chat_character]__")
    }
    #[cfg(not(rf_live = "method.CharacterEvent.codepoint"))]
    #[inline]
    pub fn codepoint(&self) -> Result<i32> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.CharacterEvent.codepoint]__")
    }
}
pub enum ChatScreen {}
impl projected::Screen for ChatScreen {}
impl EventScreen for ChatScreen {
    const NAME: &'static str = stringify!(ChatScreen);
}
#[cfg(all(rf_facade, not(rf_live = "type.ChatScreen")))]
impl ScreenType for ChatScreen {
    fn matches(_: &Screen<'_, '_>) -> Result<bool> {
        omitted("__rustfabric_use_v2[screen.ChatScreen]__")
    }
}
///net.minecraft.network.chat.ChatType$Bound
pub type ChatTypeBound<'frame, 'local> = View<
    'frame,
    'local,
    raw::ChatTypeBound<'local>,
>;
#[cfg(rf_facade)]
impl<'frame, 'local> ChatTypeBound<'frame, 'local> {}
///net.minecraft.world.level.ChunkPos
pub type ChunkPos<'frame, 'local> = View<'frame, 'local, raw::ChunkPos<'local>>;
#[cfg(rf_facade)]
impl<'frame, 'local> ChunkPos<'frame, 'local> {
    #[cfg(not(rf_live = "method.ChunkPos.pack"))]
    #[inline]
    pub fn pack(&self) -> Result<i64> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.ChunkPos.pack]__")
    }
    #[cfg(not(rf_live = "method.ChunkPos.middle_block_x"))]
    #[inline]
    pub fn middle_block_x(&self) -> Result<i32> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.ChunkPos.middle_block_x]__")
    }
    #[cfg(not(rf_live = "method.ChunkPos.middle_block_z"))]
    #[inline]
    pub fn middle_block_z(&self) -> Result<i32> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.ChunkPos.middle_block_z]__")
    }
    #[cfg(not(rf_live = "method.ChunkPos.min_block_x"))]
    #[inline]
    pub fn min_block_x(&self) -> Result<i32> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.ChunkPos.min_block_x]__")
    }
    #[cfg(not(rf_live = "method.ChunkPos.min_block_z"))]
    #[inline]
    pub fn min_block_z(&self) -> Result<i32> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.ChunkPos.min_block_z]__")
    }
    #[cfg(not(rf_live = "method.ChunkPos.max_block_x"))]
    #[inline]
    pub fn max_block_x(&self) -> Result<i32> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.ChunkPos.max_block_x]__")
    }
    #[cfg(not(rf_live = "method.ChunkPos.max_block_z"))]
    #[inline]
    pub fn max_block_z(&self) -> Result<i32> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.ChunkPos.max_block_z]__")
    }
    #[cfg(not(rf_live = "method.ChunkPos.region_x"))]
    #[inline]
    pub fn region_x(&self) -> Result<i32> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.ChunkPos.region_x]__")
    }
    #[cfg(not(rf_live = "method.ChunkPos.region_z"))]
    #[inline]
    pub fn region_z(&self) -> Result<i32> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.ChunkPos.region_z]__")
    }
    #[cfg(not(rf_live = "method.ChunkPos.world_position"))]
    #[inline]
    pub fn world_position(&self) -> Result<BlockPos<'frame, 'local>> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.ChunkPos.world_position]__")
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ClickAction {
    Primary,
    Secondary,
    Unknown(i32),
}
impl ClickAction {
    pub const fn from_ordinal(index: i32) -> Self {
        match index {
            0i32 => Self::Primary,
            1i32 => Self::Secondary,
            other => Self::Unknown(other),
        }
    }
    pub const fn ordinal(self) -> i32 {
        match self {
            Self::Primary => 0i32,
            Self::Secondary => 1i32,
            Self::Unknown(index) => index,
        }
    }
    pub const fn java_name(self) -> Option<&'static str> {
        match self {
            Self::Primary => Some("PRIMARY"),
            Self::Secondary => Some("SECONDARY"),
            Self::Unknown(_) => None,
        }
    }
}
///com.mojang.brigadier.CommandDispatcher
pub type ClientCommandDispatcher<'frame, 'local> = View<
    'frame,
    'local,
    raw::ClientCommandDispatcher<'local>,
>;
#[cfg(rf_facade)]
impl<'frame, 'local> ClientCommandDispatcher<'frame, 'local> {}
///net.minecraft.client.multiplayer.ClientConfigurationPacketListenerImpl
pub type ClientConfigurationPacketListenerImpl<'frame, 'local> = View<
    'frame,
    'local,
    raw::ClientConfigurationPacketListenerImpl<'local>,
>;
#[cfg(rf_facade)]
impl<'frame, 'local> ClientConfigurationPacketListenerImpl<'frame, 'local> {
    #[cfg(
        not(
            rf_live = "method.ClientConfigurationPacketListenerImpl.is_accepting_messages"
        )
    )]
    #[inline]
    pub fn is_accepting_messages(&self) -> Result<bool> {
        let _ = ();
        omitted(
            "__rustfabric_use_v2[method.ClientConfigurationPacketListenerImpl.is_accepting_messages]__",
        )
    }
}
///net.minecraft.client.multiplayer.ClientHandshakePacketListenerImpl
pub type ClientHandshakePacketListenerImpl<'frame, 'local> = View<
    'frame,
    'local,
    raw::ClientHandshakePacketListenerImpl<'local>,
>;
#[cfg(rf_facade)]
impl<'frame, 'local> ClientHandshakePacketListenerImpl<'frame, 'local> {
    #[cfg(
        not(rf_live = "method.ClientHandshakePacketListenerImpl.is_accepting_messages")
    )]
    #[inline]
    pub fn is_accepting_messages(&self) -> Result<bool> {
        let _ = ();
        omitted(
            "__rustfabric_use_v2[method.ClientHandshakePacketListenerImpl.is_accepting_messages]__",
        )
    }
}
///net.minecraft.client.multiplayer.ClientLevel
pub type ClientLevel<'frame, 'local> = View<'frame, 'local, raw::ClientLevel<'local>>;
#[cfg(rf_facade)]
impl<'frame, 'local> ClientLevel<'frame, 'local> {
    #[cfg(not(rf_live = "method.ClientLevel.entity_count"))]
    #[inline]
    pub fn entity_count(&self) -> Result<i32> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.ClientLevel.entity_count]__")
    }
    #[cfg(not(rf_live = "method.ClientLevel.level_data"))]
    #[inline]
    pub fn level_data(&self) -> Result<ClientLevelData<'frame, 'local>> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.ClientLevel.level_data]__")
    }
    #[cfg(not(rf_live = "method.ClientLevel.server_simulation_distance"))]
    #[inline]
    pub fn server_simulation_distance(&self) -> Result<i32> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.ClientLevel.server_simulation_distance]__")
    }
    #[cfg(not(rf_live = "method.ClientLevel.sea_level"))]
    #[inline]
    pub fn sea_level(&self) -> Result<i32> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.ClientLevel.sea_level]__")
    }
    #[cfg(not(rf_live = "method.ClientLevel.is_client_side"))]
    #[inline]
    pub fn is_client_side(&self) -> Result<bool> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.ClientLevel.is_client_side]__")
    }
    #[cfg(not(rf_live = "method.ClientLevel.block_state"))]
    #[inline]
    pub fn block_state(
        &self,
        arg0: &BlockPos<'frame, 'local>,
    ) -> Result<BlockState<'frame, 'local>> {
        let _ = (arg0,);
        omitted("__rustfabric_use_v2[method.ClientLevel.block_state]__")
    }
    #[cfg(not(rf_live = "method.ClientLevel.is_bright_outside"))]
    #[inline]
    pub fn is_bright_outside(&self) -> Result<bool> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.ClientLevel.is_bright_outside]__")
    }
    #[cfg(not(rf_live = "method.ClientLevel.is_dark_outside"))]
    #[inline]
    pub fn is_dark_outside(&self) -> Result<bool> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.ClientLevel.is_dark_outside]__")
    }
    #[cfg(not(rf_live = "method.ClientLevel.block_entity"))]
    #[inline]
    pub fn block_entity(
        &self,
        arg0: &BlockPos<'frame, 'local>,
    ) -> Result<Option<BlockEntity<'frame, 'local>>> {
        let _ = (arg0,);
        omitted("__rustfabric_use_v2[method.ClientLevel.block_entity]__")
    }
    #[cfg(not(rf_live = "method.ClientLevel.is_thundering"))]
    #[inline]
    pub fn is_thundering(&self) -> Result<bool> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.ClientLevel.is_thundering]__")
    }
    #[cfg(not(rf_live = "method.ClientLevel.is_raining"))]
    #[inline]
    pub fn is_raining(&self) -> Result<bool> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.ClientLevel.is_raining]__")
    }
    #[cfg(not(rf_live = "method.ClientLevel.sky_darken"))]
    #[inline]
    pub fn sky_darken(&self) -> Result<i32> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.ClientLevel.sky_darken]__")
    }
    #[cfg(not(rf_live = "method.ClientLevel.is_empty_block"))]
    #[inline]
    pub fn is_empty_block(&self, arg0: &BlockPos<'frame, 'local>) -> Result<bool> {
        let _ = (arg0,);
        omitted("__rustfabric_use_v2[method.ClientLevel.is_empty_block]__")
    }
}
///net.minecraft.client.multiplayer.ClientLevel$ClientLevelData
pub type ClientLevelData<'frame, 'local> = View<
    'frame,
    'local,
    raw::ClientLevelData<'local>,
>;
#[cfg(rf_facade)]
impl<'frame, 'local> ClientLevelData<'frame, 'local> {
    #[cfg(not(rf_live = "method.ClientLevelData.game_time"))]
    #[inline]
    pub fn game_time(&self) -> Result<i64> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.ClientLevelData.game_time]__")
    }
    #[cfg(not(rf_live = "method.ClientLevelData.is_hardcore"))]
    #[inline]
    pub fn is_hardcore(&self) -> Result<bool> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.ClientLevelData.is_hardcore]__")
    }
    #[cfg(not(rf_live = "method.ClientLevelData.is_difficulty_locked"))]
    #[inline]
    pub fn is_difficulty_locked(&self) -> Result<bool> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.ClientLevelData.is_difficulty_locked]__")
    }
}
///net.minecraft.client.multiplayer.ClientPacketListener
pub type ClientPacketListener<'frame, 'local> = View<
    'frame,
    'local,
    raw::ClientPacketListener<'local>,
>;
#[cfg(rf_facade)]
impl<'frame, 'local> ClientPacketListener<'frame, 'local> {
    #[cfg(not(rf_live = "method.ClientPacketListener.online_mode"))]
    #[inline]
    pub fn online_mode(&self) -> Result<bool> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.ClientPacketListener.online_mode]__")
    }
    #[cfg(not(rf_live = "method.ClientPacketListener.is_accepting_messages"))]
    #[inline]
    pub fn is_accepting_messages(&self) -> Result<bool> {
        let _ = ();
        omitted(
            "__rustfabric_use_v2[method.ClientPacketListener.is_accepting_messages]__",
        )
    }
    #[cfg(not(rf_live = "method.ClientPacketListener.level"))]
    #[inline]
    pub fn level(&self) -> Result<ClientLevel<'frame, 'local>> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.ClientPacketListener.level]__")
    }
    #[cfg(not(rf_live = "method.ClientPacketListener.has_client_loaded"))]
    #[inline]
    pub fn has_client_loaded(&self) -> Result<bool> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.ClientPacketListener.has_client_loaded]__")
    }
}
///net.minecraft.client.gui.screens.inventory.tooltip.ClientTooltipComponent
pub type ClientTooltipComponent<'frame, 'local> = View<
    'frame,
    'local,
    raw::ClientTooltipComponent<'local>,
>;
#[cfg(rf_facade)]
impl<'frame, 'local> ClientTooltipComponent<'frame, 'local> {
    #[cfg(not(rf_live = "method.ClientTooltipComponent.height"))]
    #[inline]
    pub fn height(&self, arg0: &Font<'frame, 'local>) -> Result<i32> {
        let _ = (arg0,);
        omitted("__rustfabric_use_v2[method.ClientTooltipComponent.height]__")
    }
    #[cfg(not(rf_live = "method.ClientTooltipComponent.width"))]
    #[inline]
    pub fn width(&self, arg0: &Font<'frame, 'local>) -> Result<i32> {
        let _ = (arg0,);
        omitted("__rustfabric_use_v2[method.ClientTooltipComponent.width]__")
    }
    #[cfg(not(rf_live = "method.ClientTooltipComponent.show_tooltip_with_item_in_hand"))]
    #[inline]
    pub fn show_tooltip_with_item_in_hand(&self) -> Result<bool> {
        let _ = ();
        omitted(
            "__rustfabric_use_v2[method.ClientTooltipComponent.show_tooltip_with_item_in_hand]__",
        )
    }
}
///net.minecraft.server.packs.resources.CloseableResourceManager
pub type CloseableResourceManager<'frame, 'local> = View<
    'frame,
    'local,
    raw::CloseableResourceManager<'local>,
>;
#[cfg(rf_facade)]
impl<'frame, 'local> CloseableResourceManager<'frame, 'local> {}
///net.minecraft.commands.CommandBuildContext
pub type CommandBuildContext<'frame, 'local> = View<
    'frame,
    'local,
    raw::CommandBuildContext<'local>,
>;
#[cfg(rf_facade)]
impl<'frame, 'local> CommandBuildContext<'frame, 'local> {
    #[cfg(not(rf_live = "method.CommandBuildContext.enabled_features"))]
    #[inline]
    pub fn enabled_features(&self) -> Result<FeatureFlagSet<'frame, 'local>> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.CommandBuildContext.enabled_features]__")
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CommandSelection {
    All,
    Dedicated,
    Integrated,
    Unknown(i32),
}
impl CommandSelection {
    pub const fn from_ordinal(index: i32) -> Self {
        match index {
            0i32 => Self::All,
            1i32 => Self::Dedicated,
            2i32 => Self::Integrated,
            other => Self::Unknown(other),
        }
    }
    pub const fn ordinal(self) -> i32 {
        match self {
            Self::All => 0i32,
            Self::Dedicated => 1i32,
            Self::Integrated => 2i32,
            Self::Unknown(index) => index,
        }
    }
    pub const fn java_name(self) -> Option<&'static str> {
        match self {
            Self::All => Some("ALL"),
            Self::Dedicated => Some("DEDICATED"),
            Self::Integrated => Some("INTEGRATED"),
            Self::Unknown(_) => None,
        }
    }
}
///net.minecraft.commands.CommandSourceStack
pub type CommandSourceStack<'frame, 'local> = View<
    'frame,
    'local,
    raw::CommandSourceStack<'local>,
>;
#[cfg(rf_facade)]
impl<'frame, 'local> CommandSourceStack<'frame, 'local> {
    #[cfg(not(rf_live = "method.CommandSourceStack.display_name"))]
    #[inline]
    pub fn display_name(&self) -> Result<Component<'frame, 'local>> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.CommandSourceStack.display_name]__")
    }
    #[cfg(not(rf_live = "method.CommandSourceStack.text_name"))]
    #[inline]
    pub fn text_name(&self) -> Result<String> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.CommandSourceStack.text_name]__")
    }
    #[cfg(not(rf_live = "method.CommandSourceStack.position"))]
    #[inline]
    pub fn position(&self) -> Result<Vec3<'frame, 'local>> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.CommandSourceStack.position]__")
    }
    #[cfg(not(rf_live = "method.CommandSourceStack.level"))]
    #[inline]
    pub fn level(&self) -> Result<ServerLevel<'frame, 'local>> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.CommandSourceStack.level]__")
    }
    #[cfg(not(rf_live = "method.CommandSourceStack.entity"))]
    #[inline]
    pub fn entity(&self) -> Result<Option<Entity<'frame, 'local>>> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.CommandSourceStack.entity]__")
    }
    #[cfg(not(rf_live = "method.CommandSourceStack.player"))]
    #[inline]
    pub fn player(&self) -> Result<Option<ServerPlayer<'frame, 'local>>> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.CommandSourceStack.player]__")
    }
    #[cfg(not(rf_live = "method.CommandSourceStack.is_player"))]
    #[inline]
    pub fn is_player(&self) -> Result<bool> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.CommandSourceStack.is_player]__")
    }
    #[cfg(not(rf_live = "method.CommandSourceStack.server"))]
    #[inline]
    pub fn server(&self) -> Result<MinecraftServer<'frame, 'local>> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.CommandSourceStack.server]__")
    }
}
///net.minecraft.network.chat.Component
pub type Component<'frame, 'local> = View<'frame, 'local, raw::Component<'local>>;
#[cfg(rf_facade)]
impl<'frame, 'local> Component<'frame, 'local> {
    #[cfg(not(rf_live = "method.Component.string"))]
    #[inline]
    pub fn string(&self) -> Result<String> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.Component.string]__")
    }
    #[cfg(not(rf_live = "method.Component.siblings"))]
    #[inline]
    pub fn siblings(&self) -> Result<Vec<Component<'frame, 'local>>> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.Component.siblings]__")
    }
}
///net.fabricmc.fabric.api.transfer.v1.context.ContainerItemContext
pub type ContainerItemContext<'frame, 'local> = View<
    'frame,
    'local,
    raw::ContainerItemContext<'local>,
>;
#[cfg(rf_facade)]
impl<'frame, 'local> ContainerItemContext<'frame, 'local> {}
pub enum ContainerScreen {}
impl projected::Screen for ContainerScreen {}
impl EventScreen for ContainerScreen {
    const NAME: &'static str = stringify!(ContainerScreen);
}
#[cfg(all(rf_facade, not(rf_live = "type.ContainerScreen")))]
impl ScreenType for ContainerScreen {
    fn matches(_: &Screen<'_, '_>) -> Result<bool> {
        omitted("__rustfabric_use_v2[screen.ContainerScreen]__")
    }
}
///net.minecraft.world.entity.ConversionParams
pub type ConversionParams<'frame, 'local> = View<
    'frame,
    'local,
    raw::ConversionParams<'local>,
>;
#[cfg(rf_facade)]
impl<'frame, 'local> ConversionParams<'frame, 'local> {}
pub enum CraftingScreen {}
impl projected::Screen for CraftingScreen {}
impl EventScreen for CraftingScreen {
    const NAME: &'static str = stringify!(CraftingScreen);
}
#[cfg(all(rf_facade, not(rf_live = "type.CraftingScreen")))]
impl ScreenType for CraftingScreen {
    fn matches(_: &Screen<'_, '_>) -> Result<bool> {
        omitted("__rustfabric_use_v2[screen.CraftingScreen]__")
    }
}
pub enum CreativeModeInventoryScreen {}
impl projected::Screen for CreativeModeInventoryScreen {}
impl EventScreen for CreativeModeInventoryScreen {
    const NAME: &'static str = stringify!(CreativeModeInventoryScreen);
}
#[cfg(all(rf_facade, not(rf_live = "type.CreativeModeInventoryScreen")))]
impl ScreenType for CreativeModeInventoryScreen {
    fn matches(_: &Screen<'_, '_>) -> Result<bool> {
        omitted("__rustfabric_use_v2[screen.CreativeModeInventoryScreen]__")
    }
}
///net.minecraft.world.item.CreativeModeTab
pub type CreativeModeTab<'frame, 'local> = View<
    'frame,
    'local,
    raw::CreativeModeTab<'local>,
>;
#[cfg(rf_facade)]
impl<'frame, 'local> CreativeModeTab<'frame, 'local> {
    #[cfg(not(rf_live = "method.CreativeModeTab.display_name"))]
    #[inline]
    pub fn display_name(&self) -> Result<Component<'frame, 'local>> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.CreativeModeTab.display_name]__")
    }
}
///net.fabricmc.fabric.api.creativetab.v1.FabricCreativeModeTabOutput
pub type CreativeTabOutput<'frame, 'local> = View<
    'frame,
    'local,
    raw::CreativeTabOutput<'local>,
>;
#[cfg(rf_facade)]
impl<'frame, 'local> CreativeTabOutput<'frame, 'local> {
    #[cfg(not(rf_live = "method.CreativeTabOutput.enabled_features"))]
    #[inline]
    pub fn enabled_features(&self) -> Result<FeatureFlagSet<'frame, 'local>> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.CreativeTabOutput.enabled_features]__")
    }
    #[cfg(not(rf_live = "method.CreativeTabOutput.should_show_op_restricted_items"))]
    #[inline]
    pub fn should_show_op_restricted_items(&self) -> Result<bool> {
        let _ = ();
        omitted(
            "__rustfabric_use_v2[method.CreativeTabOutput.should_show_op_restricted_items]__",
        )
    }
    #[cfg(not(rf_live = "method.CreativeTabOutput.display_stacks"))]
    #[inline]
    pub fn display_stacks(&self) -> Result<Vec<ItemStack<'frame, 'local>>> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.CreativeTabOutput.display_stacks]__")
    }
    #[cfg(not(rf_live = "method.CreativeTabOutput.search_tab_stacks"))]
    #[inline]
    pub fn search_tab_stacks(&self) -> Result<Vec<ItemStack<'frame, 'local>>> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.CreativeTabOutput.search_tab_stacks]__")
    }
    #[cfg(not(rf_live = "method.CreativeTabOutput.accept"))]
    #[inline]
    pub fn accept(
        &self,
        arg0: &ItemStack<'frame, 'local>,
        arg1: CreativeTabVisibility,
    ) -> Result<()> {
        let _ = (arg0, arg1);
        omitted("__rustfabric_use_v2[method.CreativeTabOutput.accept]__")
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CreativeTabVisibility {
    ParentAndSearchTabs,
    ParentTabOnly,
    SearchTabOnly,
    Unknown(i32),
}
impl CreativeTabVisibility {
    pub const fn from_ordinal(index: i32) -> Self {
        match index {
            0i32 => Self::ParentAndSearchTabs,
            1i32 => Self::ParentTabOnly,
            2i32 => Self::SearchTabOnly,
            other => Self::Unknown(other),
        }
    }
    pub const fn ordinal(self) -> i32 {
        match self {
            Self::ParentAndSearchTabs => 0i32,
            Self::ParentTabOnly => 1i32,
            Self::SearchTabOnly => 2i32,
            Self::Unknown(index) => index,
        }
    }
    pub const fn java_name(self) -> Option<&'static str> {
        match self {
            Self::ParentAndSearchTabs => Some("PARENT_AND_SEARCH_TABS"),
            Self::ParentTabOnly => Some("PARENT_TAB_ONLY"),
            Self::SearchTabOnly => Some("SEARCH_TAB_ONLY"),
            Self::Unknown(_) => None,
        }
    }
}
///net.minecraft.world.damagesource.DamageSource
pub type DamageSource<'frame, 'local> = View<'frame, 'local, raw::DamageSource<'local>>;
#[cfg(rf_facade)]
impl<'frame, 'local> DamageSource<'frame, 'local> {
    #[cfg(not(rf_live = "method.DamageSource.food_exhaustion"))]
    #[inline]
    pub fn food_exhaustion(&self) -> Result<f32> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.DamageSource.food_exhaustion]__")
    }
    #[cfg(not(rf_live = "method.DamageSource.is_direct"))]
    #[inline]
    pub fn is_direct(&self) -> Result<bool> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.DamageSource.is_direct]__")
    }
    #[cfg(not(rf_live = "method.DamageSource.direct_entity"))]
    #[inline]
    pub fn direct_entity(&self) -> Result<Option<Entity<'frame, 'local>>> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.DamageSource.direct_entity]__")
    }
    #[cfg(not(rf_live = "method.DamageSource.entity"))]
    #[inline]
    pub fn entity(&self) -> Result<Option<Entity<'frame, 'local>>> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.DamageSource.entity]__")
    }
    #[cfg(not(rf_live = "method.DamageSource.msg_id"))]
    #[inline]
    pub fn msg_id(&self) -> Result<String> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.DamageSource.msg_id]__")
    }
    #[cfg(not(rf_live = "method.DamageSource.scales_with_difficulty"))]
    #[inline]
    pub fn scales_with_difficulty(&self) -> Result<bool> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.DamageSource.scales_with_difficulty]__")
    }
    #[cfg(not(rf_live = "method.DamageSource.is_creative_player"))]
    #[inline]
    pub fn is_creative_player(&self) -> Result<bool> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.DamageSource.is_creative_player]__")
    }
    #[cfg(not(rf_live = "method.DamageSource.source_position"))]
    #[inline]
    pub fn source_position(&self) -> Result<Option<Vec3<'frame, 'local>>> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.DamageSource.source_position]__")
    }
}
pub enum DeathScreen {}
impl projected::Screen for DeathScreen {}
impl EventScreen for DeathScreen {
    const NAME: &'static str = stringify!(DeathScreen);
}
#[cfg(all(rf_facade, not(rf_live = "type.DeathScreen")))]
impl ScreenType for DeathScreen {
    fn matches(_: &Screen<'_, '_>) -> Result<bool> {
        omitted("__rustfabric_use_v2[screen.DeathScreen]__")
    }
}
///net.fabricmc.fabric.api.object.builder.v1.entity.FabricDefaultAttributeRegistry$ModifyContext
pub type DefaultAttributeContext<'frame, 'local> = View<
    'frame,
    'local,
    raw::DefaultAttributeContext<'local>,
>;
#[cfg(rf_facade)]
impl<'frame, 'local> DefaultAttributeContext<'frame, 'local> {}
///net.minecraft.client.DeltaTracker
pub type DeltaTracker<'frame, 'local> = View<'frame, 'local, raw::DeltaTracker<'local>>;
#[cfg(rf_facade)]
impl<'frame, 'local> DeltaTracker<'frame, 'local> {
    #[cfg(not(rf_live = "method.DeltaTracker.game_time_delta_ticks"))]
    #[inline]
    pub fn game_time_delta_ticks(&self) -> Result<f32> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.DeltaTracker.game_time_delta_ticks]__")
    }
    #[cfg(not(rf_live = "method.DeltaTracker.game_time_delta_partial_tick"))]
    #[inline]
    pub fn game_time_delta_partial_tick(&self, arg0: bool) -> Result<f32> {
        let _ = (arg0,);
        omitted(
            "__rustfabric_use_v2[method.DeltaTracker.game_time_delta_partial_tick]__",
        )
    }
    #[cfg(not(rf_live = "method.DeltaTracker.realtime_delta_ticks"))]
    #[inline]
    pub fn realtime_delta_ticks(&self) -> Result<f32> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.DeltaTracker.realtime_delta_ticks]__")
    }
}
///net.minecraft.core.Holder
pub type DimensionHolder<'frame, 'local> = View<
    'frame,
    'local,
    raw::DimensionHolder<'local>,
>;
#[cfg(rf_facade)]
impl<'frame, 'local> DimensionHolder<'frame, 'local> {}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Direction {
    Down,
    Up,
    North,
    South,
    West,
    East,
    Unknown(i32),
}
impl Direction {
    pub const fn from_ordinal(index: i32) -> Self {
        match index {
            0i32 => Self::Down,
            1i32 => Self::Up,
            2i32 => Self::North,
            3i32 => Self::South,
            4i32 => Self::West,
            5i32 => Self::East,
            other => Self::Unknown(other),
        }
    }
    pub const fn ordinal(self) -> i32 {
        match self {
            Self::Down => 0i32,
            Self::Up => 1i32,
            Self::North => 2i32,
            Self::South => 3i32,
            Self::West => 4i32,
            Self::East => 5i32,
            Self::Unknown(index) => index,
        }
    }
    pub const fn java_name(self) -> Option<&'static str> {
        match self {
            Self::Down => Some("DOWN"),
            Self::Up => Some("UP"),
            Self::North => Some("NORTH"),
            Self::South => Some("SOUTH"),
            Self::West => Some("WEST"),
            Self::East => Some("EAST"),
            Self::Unknown(_) => None,
        }
    }
}
///net.fabricmc.fabric.api.event.registry.DynamicRegistryView
pub type DynamicRegistryView<'frame, 'local> = View<
    'frame,
    'local,
    raw::DynamicRegistryView<'local>,
>;
#[cfg(rf_facade)]
impl<'frame, 'local> DynamicRegistryView<'frame, 'local> {
    #[cfg(not(rf_live = "method.DynamicRegistryView.as_registry_access"))]
    #[inline]
    pub fn as_registry_access(&self) -> Result<RegistryAccess<'frame, 'local>> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.DynamicRegistryView.as_registry_access]__")
    }
}
///net.fabricmc.fabric.api.entity.event.v1.effect.EffectEventContext
pub type EffectEventContext<'frame, 'local> = View<
    'frame,
    'local,
    raw::EffectEventContext<'local>,
>;
#[cfg(rf_facade)]
impl<'frame, 'local> EffectEventContext<'frame, 'local> {
    #[cfg(not(rf_live = "method.EffectEventContext.is_from_command"))]
    #[inline]
    pub fn is_from_command(&self) -> Result<bool> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.EffectEventContext.is_from_command]__")
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum EnchantingContext {
    Acceptable,
    Primary,
    Unknown(i32),
}
impl EnchantingContext {
    pub const fn from_ordinal(index: i32) -> Self {
        match index {
            0i32 => Self::Acceptable,
            1i32 => Self::Primary,
            other => Self::Unknown(other),
        }
    }
    pub const fn ordinal(self) -> i32 {
        match self {
            Self::Acceptable => 0i32,
            Self::Primary => 1i32,
            Self::Unknown(index) => index,
        }
    }
    pub const fn java_name(self) -> Option<&'static str> {
        match self {
            Self::Acceptable => Some("ACCEPTABLE"),
            Self::Primary => Some("PRIMARY"),
            Self::Unknown(_) => None,
        }
    }
}
///net.minecraft.world.item.enchantment.Enchantment
pub type Enchantment<'frame, 'local> = View<'frame, 'local, raw::Enchantment<'local>>;
#[cfg(rf_facade)]
impl<'frame, 'local> Enchantment<'frame, 'local> {
    #[cfg(not(rf_live = "method.Enchantment.is_primary_item"))]
    #[inline]
    pub fn is_primary_item(&self, arg0: &ItemStack<'frame, 'local>) -> Result<bool> {
        let _ = (arg0,);
        omitted("__rustfabric_use_v2[method.Enchantment.is_primary_item]__")
    }
    #[cfg(not(rf_live = "method.Enchantment.is_supported_item"))]
    #[inline]
    pub fn is_supported_item(&self, arg0: &ItemStack<'frame, 'local>) -> Result<bool> {
        let _ = (arg0,);
        omitted("__rustfabric_use_v2[method.Enchantment.is_supported_item]__")
    }
    #[cfg(not(rf_live = "method.Enchantment.weight"))]
    #[inline]
    pub fn weight(&self) -> Result<i32> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.Enchantment.weight]__")
    }
    #[cfg(not(rf_live = "method.Enchantment.anvil_cost"))]
    #[inline]
    pub fn anvil_cost(&self) -> Result<i32> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.Enchantment.anvil_cost]__")
    }
    #[cfg(not(rf_live = "method.Enchantment.min_level"))]
    #[inline]
    pub fn min_level(&self) -> Result<i32> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.Enchantment.min_level]__")
    }
    #[cfg(not(rf_live = "method.Enchantment.max_level"))]
    #[inline]
    pub fn max_level(&self) -> Result<i32> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.Enchantment.max_level]__")
    }
    #[cfg(not(rf_live = "method.Enchantment.min_cost"))]
    #[inline]
    pub fn min_cost(&self, arg0: i32) -> Result<i32> {
        let _ = (arg0,);
        omitted("__rustfabric_use_v2[method.Enchantment.min_cost]__")
    }
    #[cfg(not(rf_live = "method.Enchantment.max_cost"))]
    #[inline]
    pub fn max_cost(&self, arg0: i32) -> Result<i32> {
        let _ = (arg0,);
        omitted("__rustfabric_use_v2[method.Enchantment.max_cost]__")
    }
}
///net.minecraft.world.item.enchantment.Enchantment$Builder
pub type EnchantmentBuilder<'frame, 'local> = View<
    'frame,
    'local,
    raw::EnchantmentBuilder<'local>,
>;
#[cfg(rf_facade)]
impl<'frame, 'local> EnchantmentBuilder<'frame, 'local> {
    #[cfg(not(rf_live = "method.EnchantmentBuilder.build"))]
    #[inline]
    pub fn build(
        &self,
        arg0: &Identifier<'frame, 'local>,
    ) -> Result<Enchantment<'frame, 'local>> {
        let _ = (arg0,);
        omitted("__rustfabric_use_v2[method.EnchantmentBuilder.build]__")
    }
}
///net.minecraft.core.Holder
pub type EnchantmentHolder<'frame, 'local> = View<
    'frame,
    'local,
    raw::EnchantmentHolder<'local>,
>;
#[cfg(rf_facade)]
impl<'frame, 'local> EnchantmentHolder<'frame, 'local> {
    #[cfg(not(rf_live = "method.EnchantmentHolder.is_bound"))]
    #[inline]
    pub fn is_bound(&self) -> Result<bool> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.EnchantmentHolder.is_bound]__")
    }
    #[cfg(not(rf_live = "method.EnchantmentHolder.registered_name"))]
    #[inline]
    pub fn registered_name(&self) -> Result<String> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.EnchantmentHolder.registered_name]__")
    }
}
///net.minecraft.world.entity.Entity
pub type Entity<'frame, 'local> = View<'frame, 'local, raw::Entity<'local>>;
#[cfg(rf_facade)]
impl<'frame, 'local> Entity<'frame, 'local> {
    #[cfg(not(rf_live = "method.Entity.id"))]
    #[inline]
    pub fn id(&self) -> Result<i32> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.Entity.id]__")
    }
    #[cfg(not(rf_live = "method.Entity.pose"))]
    #[inline]
    pub fn pose(&self) -> Result<Pose> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.Entity.pose]__")
    }
    #[cfg(not(rf_live = "method.Entity.on_ground"))]
    #[inline]
    pub fn on_ground(&self) -> Result<bool> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.Entity.on_ground]__")
    }
    #[cfg(not(rf_live = "method.Entity.is_in_water"))]
    #[inline]
    pub fn is_in_water(&self) -> Result<bool> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.Entity.is_in_water]__")
    }
    #[cfg(not(rf_live = "method.Entity.x_rot_with_float"))]
    #[inline]
    pub fn x_rot_with_float(&self, arg0: f32) -> Result<f32> {
        let _ = (arg0,);
        omitted("__rustfabric_use_v2[method.Entity.x_rot_with_float]__")
    }
    #[cfg(not(rf_live = "method.Entity.y_rot_with_float"))]
    #[inline]
    pub fn y_rot_with_float(&self, arg0: f32) -> Result<f32> {
        let _ = (arg0,);
        omitted("__rustfabric_use_v2[method.Entity.y_rot_with_float]__")
    }
    #[cfg(not(rf_live = "method.Entity.is_alive"))]
    #[inline]
    pub fn is_alive(&self) -> Result<bool> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.Entity.is_alive]__")
    }
    #[cfg(not(rf_live = "method.Entity.is_on_fire"))]
    #[inline]
    pub fn is_on_fire(&self) -> Result<bool> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.Entity.is_on_fire]__")
    }
    #[cfg(not(rf_live = "method.Entity.is_passenger"))]
    #[inline]
    pub fn is_passenger(&self) -> Result<bool> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.Entity.is_passenger]__")
    }
    #[cfg(not(rf_live = "method.Entity.is_vehicle"))]
    #[inline]
    pub fn is_vehicle(&self) -> Result<bool> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.Entity.is_vehicle]__")
    }
    #[cfg(not(rf_live = "method.Entity.is_shift_key_down"))]
    #[inline]
    pub fn is_shift_key_down(&self) -> Result<bool> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.Entity.is_shift_key_down]__")
    }
    #[cfg(not(rf_live = "method.Entity.is_crouching"))]
    #[inline]
    pub fn is_crouching(&self) -> Result<bool> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.Entity.is_crouching]__")
    }
    #[cfg(not(rf_live = "method.Entity.is_sprinting"))]
    #[inline]
    pub fn is_sprinting(&self) -> Result<bool> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.Entity.is_sprinting]__")
    }
    #[cfg(not(rf_live = "method.Entity.is_invisible"))]
    #[inline]
    pub fn is_invisible(&self) -> Result<bool> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.Entity.is_invisible]__")
    }
    #[cfg(not(rf_live = "method.Entity.max_air_supply"))]
    #[inline]
    pub fn max_air_supply(&self) -> Result<i32> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.Entity.max_air_supply]__")
    }
    #[cfg(not(rf_live = "method.Entity.air_supply"))]
    #[inline]
    pub fn air_supply(&self) -> Result<i32> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.Entity.air_supply]__")
    }
    #[cfg(not(rf_live = "method.Entity.name"))]
    #[inline]
    pub fn name(&self) -> Result<Component<'frame, 'local>> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.Entity.name]__")
    }
    #[cfg(not(rf_live = "method.Entity.custom_name"))]
    #[inline]
    pub fn custom_name(&self) -> Result<Option<Component<'frame, 'local>>> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.Entity.custom_name]__")
    }
    #[cfg(not(rf_live = "method.Entity.has_custom_name"))]
    #[inline]
    pub fn has_custom_name(&self) -> Result<bool> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.Entity.has_custom_name]__")
    }
    #[cfg(not(rf_live = "method.Entity.eye_height_with_pose"))]
    #[inline]
    pub fn eye_height_with_pose(&self, arg0: Pose) -> Result<f32> {
        let _ = (arg0,);
        omitted("__rustfabric_use_v2[method.Entity.eye_height_with_pose]__")
    }
    #[cfg(not(rf_live = "method.Entity.eye_height"))]
    #[inline]
    pub fn eye_height(&self) -> Result<f32> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.Entity.eye_height]__")
    }
    #[cfg(not(rf_live = "method.Entity.vehicle"))]
    #[inline]
    pub fn vehicle(&self) -> Result<Option<Entity<'frame, 'local>>> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.Entity.vehicle]__")
    }
    #[cfg(not(rf_live = "method.Entity.bb_width"))]
    #[inline]
    pub fn bb_width(&self) -> Result<f32> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.Entity.bb_width]__")
    }
    #[cfg(not(rf_live = "method.Entity.bb_height"))]
    #[inline]
    pub fn bb_height(&self) -> Result<f32> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.Entity.bb_height]__")
    }
    #[cfg(not(rf_live = "method.Entity.position"))]
    #[inline]
    pub fn position(&self) -> Result<Vec3<'frame, 'local>> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.Entity.position]__")
    }
    #[cfg(not(rf_live = "method.Entity.block_position"))]
    #[inline]
    pub fn block_position(&self) -> Result<BlockPos<'frame, 'local>> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.Entity.block_position]__")
    }
    #[cfg(not(rf_live = "method.Entity.delta_movement"))]
    #[inline]
    pub fn delta_movement(&self) -> Result<Vec3<'frame, 'local>> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.Entity.delta_movement]__")
    }
    #[cfg(not(rf_live = "method.Entity.block_x"))]
    #[inline]
    pub fn block_x(&self) -> Result<i32> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.Entity.block_x]__")
    }
    #[cfg(not(rf_live = "method.Entity.x"))]
    #[inline]
    pub fn x(&self) -> Result<f64> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.Entity.x]__")
    }
    #[cfg(not(rf_live = "method.Entity.x_with_double"))]
    #[inline]
    pub fn x_with_double(&self, arg0: f64) -> Result<f64> {
        let _ = (arg0,);
        omitted("__rustfabric_use_v2[method.Entity.x_with_double]__")
    }
    #[cfg(not(rf_live = "method.Entity.block_y"))]
    #[inline]
    pub fn block_y(&self) -> Result<i32> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.Entity.block_y]__")
    }
    #[cfg(not(rf_live = "method.Entity.y"))]
    #[inline]
    pub fn y(&self) -> Result<f64> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.Entity.y]__")
    }
    #[cfg(not(rf_live = "method.Entity.y_with_double"))]
    #[inline]
    pub fn y_with_double(&self, arg0: f64) -> Result<f64> {
        let _ = (arg0,);
        omitted("__rustfabric_use_v2[method.Entity.y_with_double]__")
    }
    #[cfg(not(rf_live = "method.Entity.block_z"))]
    #[inline]
    pub fn block_z(&self) -> Result<i32> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.Entity.block_z]__")
    }
    #[cfg(not(rf_live = "method.Entity.z"))]
    #[inline]
    pub fn z(&self) -> Result<f64> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.Entity.z]__")
    }
    #[cfg(not(rf_live = "method.Entity.z_with_double"))]
    #[inline]
    pub fn z_with_double(&self, arg0: f64) -> Result<f64> {
        let _ = (arg0,);
        omitted("__rustfabric_use_v2[method.Entity.z_with_double]__")
    }
    #[cfg(not(rf_live = "method.Entity.y_rot"))]
    #[inline]
    pub fn y_rot(&self) -> Result<f32> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.Entity.y_rot]__")
    }
    #[cfg(not(rf_live = "method.Entity.x_rot"))]
    #[inline]
    pub fn x_rot(&self) -> Result<f32> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.Entity.x_rot]__")
    }
    #[cfg(not(rf_live = "method.Entity.is_removed"))]
    #[inline]
    pub fn is_removed(&self) -> Result<bool> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.Entity.is_removed]__")
    }
}
///net.minecraft.world.phys.EntityHitResult
pub type EntityHitResult<'frame, 'local> = View<
    'frame,
    'local,
    raw::EntityHitResult<'local>,
>;
#[cfg(rf_facade)]
impl<'frame, 'local> EntityHitResult<'frame, 'local> {
    #[cfg(not(rf_live = "method.EntityHitResult.entity"))]
    #[inline]
    pub fn entity(&self) -> Result<Entity<'frame, 'local>> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.EntityHitResult.entity]__")
    }
    #[cfg(not(rf_live = "method.EntityHitResult.type_"))]
    #[inline]
    pub fn type_(&self) -> Result<HitResultType> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.EntityHitResult.type_]__")
    }
    #[cfg(not(rf_live = "method.EntityHitResult.location"))]
    #[inline]
    pub fn location(&self) -> Result<Vec3<'frame, 'local>> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.EntityHitResult.location]__")
    }
}
///net.minecraft.client.renderer.entity.EntityRendererProvider$Context
pub type EntityRendererContext<'frame, 'local> = View<
    'frame,
    'local,
    raw::EntityRendererContext<'local>,
>;
#[cfg(rf_facade)]
impl<'frame, 'local> EntityRendererContext<'frame, 'local> {}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum EntitySpawnReason {
    Natural,
    ChunkGeneration,
    Spawner,
    Structure,
    Breeding,
    MobSummoned,
    Jockey,
    Event,
    Conversion,
    Reinforcement,
    Triggered,
    Bucket,
    SpawnItemUse,
    Command,
    Dispenser,
    Patrol,
    TrialSpawner,
    Load,
    DimensionTravel,
    Unknown(i32),
}
impl EntitySpawnReason {
    pub const fn from_ordinal(index: i32) -> Self {
        match index {
            0i32 => Self::Natural,
            1i32 => Self::ChunkGeneration,
            2i32 => Self::Spawner,
            3i32 => Self::Structure,
            4i32 => Self::Breeding,
            5i32 => Self::MobSummoned,
            6i32 => Self::Jockey,
            7i32 => Self::Event,
            8i32 => Self::Conversion,
            9i32 => Self::Reinforcement,
            10i32 => Self::Triggered,
            11i32 => Self::Bucket,
            12i32 => Self::SpawnItemUse,
            13i32 => Self::Command,
            14i32 => Self::Dispenser,
            15i32 => Self::Patrol,
            16i32 => Self::TrialSpawner,
            17i32 => Self::Load,
            18i32 => Self::DimensionTravel,
            other => Self::Unknown(other),
        }
    }
    pub const fn ordinal(self) -> i32 {
        match self {
            Self::Natural => 0i32,
            Self::ChunkGeneration => 1i32,
            Self::Spawner => 2i32,
            Self::Structure => 3i32,
            Self::Breeding => 4i32,
            Self::MobSummoned => 5i32,
            Self::Jockey => 6i32,
            Self::Event => 7i32,
            Self::Conversion => 8i32,
            Self::Reinforcement => 9i32,
            Self::Triggered => 10i32,
            Self::Bucket => 11i32,
            Self::SpawnItemUse => 12i32,
            Self::Command => 13i32,
            Self::Dispenser => 14i32,
            Self::Patrol => 15i32,
            Self::TrialSpawner => 16i32,
            Self::Load => 17i32,
            Self::DimensionTravel => 18i32,
            Self::Unknown(index) => index,
        }
    }
    pub const fn java_name(self) -> Option<&'static str> {
        match self {
            Self::Natural => Some("NATURAL"),
            Self::ChunkGeneration => Some("CHUNK_GENERATION"),
            Self::Spawner => Some("SPAWNER"),
            Self::Structure => Some("STRUCTURE"),
            Self::Breeding => Some("BREEDING"),
            Self::MobSummoned => Some("MOB_SUMMONED"),
            Self::Jockey => Some("JOCKEY"),
            Self::Event => Some("EVENT"),
            Self::Conversion => Some("CONVERSION"),
            Self::Reinforcement => Some("REINFORCEMENT"),
            Self::Triggered => Some("TRIGGERED"),
            Self::Bucket => Some("BUCKET"),
            Self::SpawnItemUse => Some("SPAWN_ITEM_USE"),
            Self::Command => Some("COMMAND"),
            Self::Dispenser => Some("DISPENSER"),
            Self::Patrol => Some("PATROL"),
            Self::TrialSpawner => Some("TRIAL_SPAWNER"),
            Self::Load => Some("LOAD"),
            Self::DimensionTravel => Some("DIMENSION_TRAVEL"),
            Self::Unknown(_) => None,
        }
    }
}
///net.minecraft.world.entity.EntityType
pub type EntityType<'frame, 'local> = View<'frame, 'local, raw::EntityType<'local>>;
#[cfg(rf_facade)]
impl<'frame, 'local> EntityType<'frame, 'local> {}
///net.minecraft.world.attribute.EnvironmentAttributeMap
pub type EnvironmentAttributeMap<'frame, 'local> = View<
    'frame,
    'local,
    raw::EnvironmentAttributeMap<'local>,
>;
#[cfg(rf_facade)]
impl<'frame, 'local> EnvironmentAttributeMap<'frame, 'local> {}
///net.minecraft.world.attribute.EnvironmentAttributeMap$Builder
pub type EnvironmentAttributes<'frame, 'local> = View<
    'frame,
    'local,
    raw::EnvironmentAttributes<'local>,
>;
#[cfg(rf_facade)]
impl<'frame, 'local> EnvironmentAttributes<'frame, 'local> {
    #[cfg(not(rf_live = "method.EnvironmentAttributes.put_all"))]
    #[inline]
    pub fn put_all(
        &self,
        arg0: &EnvironmentAttributeMap<'frame, 'local>,
    ) -> Result<EnvironmentAttributes<'frame, 'local>> {
        let _ = (arg0,);
        omitted("__rustfabric_use_v2[method.EnvironmentAttributes.put_all]__")
    }
}
///net.minecraft.world.entity.EquipmentSlot
pub type EquipmentSlot<'frame, 'local> = View<
    'frame,
    'local,
    raw::EquipmentSlot<'local>,
>;
#[cfg(rf_facade)]
impl<'frame, 'local> EquipmentSlot<'frame, 'local> {
    #[cfg(not(rf_live = "method.EquipmentSlot.index"))]
    #[inline]
    pub fn index(&self) -> Result<i32> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.EquipmentSlot.index]__")
    }
    #[cfg(not(rf_live = "method.EquipmentSlot.index_with_int"))]
    #[inline]
    pub fn index_with_int(&self, arg0: i32) -> Result<i32> {
        let _ = (arg0,);
        omitted("__rustfabric_use_v2[method.EquipmentSlot.index_with_int]__")
    }
    #[cfg(not(rf_live = "method.EquipmentSlot.id"))]
    #[inline]
    pub fn id(&self) -> Result<i32> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.EquipmentSlot.id]__")
    }
    #[cfg(not(rf_live = "method.EquipmentSlot.name"))]
    #[inline]
    pub fn name(&self) -> Result<String> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.EquipmentSlot.name]__")
    }
    #[cfg(not(rf_live = "method.EquipmentSlot.is_armor"))]
    #[inline]
    pub fn is_armor(&self) -> Result<bool> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.EquipmentSlot.is_armor]__")
    }
    #[cfg(not(rf_live = "method.EquipmentSlot.serialized_name"))]
    #[inline]
    pub fn serialized_name(&self) -> Result<String> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.EquipmentSlot.serialized_name]__")
    }
}
///net.minecraft.world.flag.FeatureFlagSet
pub type FeatureFlagSet<'frame, 'local> = View<
    'frame,
    'local,
    raw::FeatureFlagSet<'local>,
>;
#[cfg(rf_facade)]
impl<'frame, 'local> FeatureFlagSet<'frame, 'local> {
    #[cfg(not(rf_live = "method.FeatureFlagSet.is_empty"))]
    #[inline]
    pub fn is_empty(&self) -> Result<bool> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.FeatureFlagSet.is_empty]__")
    }
}
///net.minecraft.world.level.material.FluidState
pub type FluidState<'frame, 'local> = View<'frame, 'local, raw::FluidState<'local>>;
#[cfg(rf_facade)]
impl<'frame, 'local> FluidState<'frame, 'local> {
    #[cfg(not(rf_live = "method.FluidState.is_source"))]
    #[inline]
    pub fn is_source(&self) -> Result<bool> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.FluidState.is_source]__")
    }
    #[cfg(not(rf_live = "method.FluidState.is_falling"))]
    #[inline]
    pub fn is_falling(&self) -> Result<bool> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.FluidState.is_falling]__")
    }
    #[cfg(not(rf_live = "method.FluidState.is_empty"))]
    #[inline]
    pub fn is_empty(&self) -> Result<bool> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.FluidState.is_empty]__")
    }
    #[cfg(not(rf_live = "method.FluidState.own_height"))]
    #[inline]
    pub fn own_height(&self) -> Result<f32> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.FluidState.own_height]__")
    }
    #[cfg(not(rf_live = "method.FluidState.is_full"))]
    #[inline]
    pub fn is_full(&self) -> Result<bool> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.FluidState.is_full]__")
    }
    #[cfg(not(rf_live = "method.FluidState.amount"))]
    #[inline]
    pub fn amount(&self) -> Result<i32> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.FluidState.amount]__")
    }
}
///net.minecraft.client.gui.Font
pub type Font<'frame, 'local> = View<'frame, 'local, raw::Font<'local>>;
#[cfg(rf_facade)]
impl<'frame, 'local> Font<'frame, 'local> {
    #[cfg(not(rf_live = "method.Font.line_height"))]
    #[inline]
    pub fn line_height(&self) -> Result<i32> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.Font.line_height]__")
    }
}
///net.minecraft.world.food.FoodData
pub type FoodData<'frame, 'local> = View<'frame, 'local, raw::FoodData<'local>>;
#[cfg(rf_facade)]
impl<'frame, 'local> FoodData<'frame, 'local> {
    #[cfg(not(rf_live = "method.FoodData.food_level"))]
    #[inline]
    pub fn food_level(&self) -> Result<i32> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.FoodData.food_level]__")
    }
    #[cfg(not(rf_live = "method.FoodData.needs_food"))]
    #[inline]
    pub fn needs_food(&self) -> Result<bool> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.FoodData.needs_food]__")
    }
    #[cfg(not(rf_live = "method.FoodData.saturation_level"))]
    #[inline]
    pub fn saturation_level(&self) -> Result<f32> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.FoodData.saturation_level]__")
    }
    #[cfg(not(rf_live = "method.FoodData.set_food_level"))]
    #[inline]
    pub fn set_food_level(&self, arg0: i32) -> Result<()> {
        let _ = (arg0,);
        omitted("__rustfabric_use_v2[method.FoodData.set_food_level]__")
    }
    #[cfg(not(rf_live = "method.FoodData.set_saturation"))]
    #[inline]
    pub fn set_saturation(&self, arg0: f32) -> Result<()> {
        let _ = (arg0,);
        omitted("__rustfabric_use_v2[method.FoodData.set_saturation]__")
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FullChunkStatus {
    Inaccessible,
    Full,
    BlockTicking,
    EntityTicking,
    Unknown(i32),
}
impl FullChunkStatus {
    pub const fn from_ordinal(index: i32) -> Self {
        match index {
            0i32 => Self::Inaccessible,
            1i32 => Self::Full,
            2i32 => Self::BlockTicking,
            3i32 => Self::EntityTicking,
            other => Self::Unknown(other),
        }
    }
    pub const fn ordinal(self) -> i32 {
        match self {
            Self::Inaccessible => 0i32,
            Self::Full => 1i32,
            Self::BlockTicking => 2i32,
            Self::EntityTicking => 3i32,
            Self::Unknown(index) => index,
        }
    }
    pub const fn java_name(self) -> Option<&'static str> {
        match self {
            Self::Inaccessible => Some("INACCESSIBLE"),
            Self::Full => Some("FULL"),
            Self::BlockTicking => Some("BLOCK_TICKING"),
            Self::EntityTicking => Some("ENTITY_TICKING"),
            Self::Unknown(_) => None,
        }
    }
}
pub enum FurnaceScreen {}
impl projected::Screen for FurnaceScreen {}
impl EventScreen for FurnaceScreen {
    const NAME: &'static str = stringify!(FurnaceScreen);
}
#[cfg(all(rf_facade, not(rf_live = "type.FurnaceScreen")))]
impl ScreenType for FurnaceScreen {
    fn matches(_: &Screen<'_, '_>) -> Result<bool> {
        omitted("__rustfabric_use_v2[screen.FurnaceScreen]__")
    }
}
///com.mojang.authlib.GameProfile
pub type GameProfile<'frame, 'local> = View<'frame, 'local, raw::GameProfile<'local>>;
#[cfg(rf_facade)]
impl<'frame, 'local> GameProfile<'frame, 'local> {}
///net.minecraft.client.gui.Gui
pub type Gui<'frame, 'local> = View<'frame, 'local, raw::Gui<'local>>;
#[cfg(rf_facade)]
impl<'frame, 'local> Gui<'frame, 'local> {
    #[cfg(not(rf_live = "method.Gui.screen"))]
    #[inline]
    pub fn screen(&self) -> Result<Option<Screen<'frame, 'local>>> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.Gui.screen]__")
    }
}
///net.minecraft.client.gui.GuiGraphicsExtractor
pub type GuiGraphicsExtractor<'frame, 'local> = View<
    'frame,
    'local,
    raw::GuiGraphicsExtractor<'local>,
>;
#[cfg(rf_facade)]
impl<'frame, 'local> GuiGraphicsExtractor<'frame, 'local> {
    #[cfg(not(rf_live = "method.GuiGraphicsExtractor.gui_width"))]
    #[inline]
    pub fn gui_width(&self) -> Result<i32> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.GuiGraphicsExtractor.gui_width]__")
    }
    #[cfg(not(rf_live = "method.GuiGraphicsExtractor.gui_height"))]
    #[inline]
    pub fn gui_height(&self) -> Result<i32> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.GuiGraphicsExtractor.gui_height]__")
    }
}
///net.minecraft.world.phys.HitResult
pub type HitResult<'frame, 'local> = View<'frame, 'local, raw::HitResult<'local>>;
#[cfg(rf_facade)]
impl<'frame, 'local> HitResult<'frame, 'local> {
    #[cfg(not(rf_live = "method.HitResult.type_"))]
    #[inline]
    pub fn type_(&self) -> Result<HitResultType> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.HitResult.type_]__")
    }
    #[cfg(not(rf_live = "method.HitResult.location"))]
    #[inline]
    pub fn location(&self) -> Result<Vec3<'frame, 'local>> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.HitResult.location]__")
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum HitResultType {
    Miss,
    Block,
    Entity,
    Unknown(i32),
}
impl HitResultType {
    pub const fn from_ordinal(index: i32) -> Self {
        match index {
            0i32 => Self::Miss,
            1i32 => Self::Block,
            2i32 => Self::Entity,
            other => Self::Unknown(other),
        }
    }
    pub const fn ordinal(self) -> i32 {
        match self {
            Self::Miss => 0i32,
            Self::Block => 1i32,
            Self::Entity => 2i32,
            Self::Unknown(index) => index,
        }
    }
    pub const fn java_name(self) -> Option<&'static str> {
        match self {
            Self::Miss => Some("MISS"),
            Self::Block => Some("BLOCK"),
            Self::Entity => Some("ENTITY"),
            Self::Unknown(_) => None,
        }
    }
}
///net.minecraft.core.HolderGetter$Provider
pub type HolderProvider<'frame, 'local> = View<
    'frame,
    'local,
    raw::HolderProvider<'local>,
>;
#[cfg(rf_facade)]
impl<'frame, 'local> HolderProvider<'frame, 'local> {}
///net.minecraft.resources.Identifier
pub type Identifier<'frame, 'local> = View<'frame, 'local, raw::Identifier<'local>>;
#[cfg(rf_facade)]
impl<'frame, 'local> Identifier<'frame, 'local> {
    #[cfg(not(rf_live = "method.Identifier.path"))]
    #[inline]
    pub fn path(&self) -> Result<String> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.Identifier.path]__")
    }
    #[cfg(not(rf_live = "method.Identifier.namespace"))]
    #[inline]
    pub fn namespace(&self) -> Result<String> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.Identifier.namespace]__")
    }
    #[cfg(not(rf_live = "method.Identifier.to_string"))]
    #[inline]
    pub fn to_string(&self) -> Result<String> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.Identifier.to_string]__")
    }
}
///java.time.Instant
pub type Instant<'frame, 'local> = View<'frame, 'local, raw::Instant<'local>>;
#[cfg(rf_facade)]
impl<'frame, 'local> Instant<'frame, 'local> {}
///net.minecraft.client.server.IntegratedServer
pub type IntegratedServer<'frame, 'local> = View<
    'frame,
    'local,
    raw::IntegratedServer<'local>,
>;
#[cfg(rf_facade)]
impl<'frame, 'local> IntegratedServer<'frame, 'local> {
    #[cfg(not(rf_live = "method.IntegratedServer.server_version"))]
    #[inline]
    pub fn server_version(&self) -> Result<String> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.IntegratedServer.server_version]__")
    }
    #[cfg(not(rf_live = "method.IntegratedServer.player_count"))]
    #[inline]
    pub fn player_count(&self) -> Result<i32> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.IntegratedServer.player_count]__")
    }
    #[cfg(not(rf_live = "method.IntegratedServer.player_list"))]
    #[inline]
    pub fn player_list(&self) -> Result<PlayerList<'frame, 'local>> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.IntegratedServer.player_list]__")
    }
    #[cfg(not(rf_live = "method.IntegratedServer.tick_count"))]
    #[inline]
    pub fn tick_count(&self) -> Result<i32> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.IntegratedServer.tick_count]__")
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum InteractionHand {
    MainHand,
    OffHand,
    Unknown(i32),
}
impl InteractionHand {
    pub const fn from_ordinal(index: i32) -> Self {
        match index {
            0i32 => Self::MainHand,
            1i32 => Self::OffHand,
            other => Self::Unknown(other),
        }
    }
    pub const fn ordinal(self) -> i32 {
        match self {
            Self::MainHand => 0i32,
            Self::OffHand => 1i32,
            Self::Unknown(index) => index,
        }
    }
    pub const fn java_name(self) -> Option<&'static str> {
        match self {
            Self::MainHand => Some("MAIN_HAND"),
            Self::OffHand => Some("OFF_HAND"),
            Self::Unknown(_) => None,
        }
    }
}
///net.minecraft.world.entity.player.Inventory
pub type Inventory<'frame, 'local> = View<'frame, 'local, raw::Inventory<'local>>;
#[cfg(rf_facade)]
impl<'frame, 'local> Inventory<'frame, 'local> {
    #[cfg(not(rf_live = "method.Inventory.selected_slot"))]
    #[inline]
    pub fn selected_slot(&self) -> Result<i32> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.Inventory.selected_slot]__")
    }
    #[cfg(not(rf_live = "method.Inventory.set_selected_slot"))]
    #[inline]
    pub fn set_selected_slot(&self, arg0: i32) -> Result<()> {
        let _ = (arg0,);
        omitted("__rustfabric_use_v2[method.Inventory.set_selected_slot]__")
    }
    #[cfg(not(rf_live = "method.Inventory.selected_item"))]
    #[inline]
    pub fn selected_item(&self) -> Result<ItemStack<'frame, 'local>> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.Inventory.selected_item]__")
    }
    #[cfg(not(rf_live = "method.Inventory.free_slot"))]
    #[inline]
    pub fn free_slot(&self) -> Result<i32> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.Inventory.free_slot]__")
    }
    #[cfg(not(rf_live = "method.Inventory.add_with_item_stack"))]
    #[inline]
    pub fn add_with_item_stack(&self, arg0: &ItemStack<'frame, 'local>) -> Result<bool> {
        let _ = (arg0,);
        omitted("__rustfabric_use_v2[method.Inventory.add_with_item_stack]__")
    }
    #[cfg(not(rf_live = "method.Inventory.add_with_int_item_stack"))]
    #[inline]
    pub fn add_with_int_item_stack(
        &self,
        arg0: i32,
        arg1: &ItemStack<'frame, 'local>,
    ) -> Result<bool> {
        let _ = (arg0, arg1);
        omitted("__rustfabric_use_v2[method.Inventory.add_with_int_item_stack]__")
    }
    #[cfg(not(rf_live = "method.Inventory.remove_item_with_int_int"))]
    #[inline]
    pub fn remove_item_with_int_int(
        &self,
        arg0: i32,
        arg1: i32,
    ) -> Result<ItemStack<'frame, 'local>> {
        let _ = (arg0, arg1);
        omitted("__rustfabric_use_v2[method.Inventory.remove_item_with_int_int]__")
    }
    #[cfg(not(rf_live = "method.Inventory.remove_item_with_item_stack"))]
    #[inline]
    pub fn remove_item_with_item_stack(
        &self,
        arg0: &ItemStack<'frame, 'local>,
    ) -> Result<()> {
        let _ = (arg0,);
        omitted("__rustfabric_use_v2[method.Inventory.remove_item_with_item_stack]__")
    }
    #[cfg(not(rf_live = "method.Inventory.set_item"))]
    #[inline]
    pub fn set_item(&self, arg0: i32, arg1: &ItemStack<'frame, 'local>) -> Result<()> {
        let _ = (arg0, arg1);
        omitted("__rustfabric_use_v2[method.Inventory.set_item]__")
    }
    #[cfg(not(rf_live = "method.Inventory.size"))]
    #[inline]
    pub fn size(&self) -> Result<i32> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.Inventory.size]__")
    }
    #[cfg(not(rf_live = "method.Inventory.is_empty"))]
    #[inline]
    pub fn is_empty(&self) -> Result<bool> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.Inventory.is_empty]__")
    }
    #[cfg(not(rf_live = "method.Inventory.stack"))]
    #[inline]
    pub fn stack(&self, arg0: i32) -> Result<ItemStack<'frame, 'local>> {
        let _ = (arg0,);
        omitted("__rustfabric_use_v2[method.Inventory.stack]__")
    }
    #[cfg(not(rf_live = "method.Inventory.times_changed"))]
    #[inline]
    pub fn times_changed(&self) -> Result<i32> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.Inventory.times_changed]__")
    }
}
pub enum InventoryScreen {}
impl projected::Screen for InventoryScreen {}
impl EventScreen for InventoryScreen {
    const NAME: &'static str = stringify!(InventoryScreen);
}
#[cfg(all(rf_facade, not(rf_live = "type.InventoryScreen")))]
impl ScreenType for InventoryScreen {
    fn matches(_: &Screen<'_, '_>) -> Result<bool> {
        omitted("__rustfabric_use_v2[screen.InventoryScreen]__")
    }
}
///net.minecraft.world.item.Item
pub type Item<'frame, 'local> = View<'frame, 'local, raw::Item<'local>>;
#[cfg(rf_facade)]
impl<'frame, 'local> Item<'frame, 'local> {
    #[cfg(not(rf_live = "method.Item.default_max_stack_size"))]
    #[inline]
    pub fn default_max_stack_size(&self) -> Result<i32> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.Item.default_max_stack_size]__")
    }
    #[cfg(not(rf_live = "method.Item.description_id"))]
    #[inline]
    pub fn description_id(&self) -> Result<String> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.Item.description_id]__")
    }
    #[cfg(not(rf_live = "method.Item.default_instance"))]
    #[inline]
    pub fn default_instance(&self) -> Result<ItemStack<'frame, 'local>> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.Item.default_instance]__")
    }
}
///net.fabricmc.fabric.api.item.v1.DefaultItemComponentEvents$ModifyContext
pub type ItemComponentContext<'frame, 'local> = View<
    'frame,
    'local,
    raw::ItemComponentContext<'local>,
>;
#[cfg(rf_facade)]
impl<'frame, 'local> ItemComponentContext<'frame, 'local> {}
///net.minecraft.world.item.ItemStack
pub type ItemStack<'frame, 'local> = View<'frame, 'local, raw::ItemStack<'local>>;
#[cfg(rf_facade)]
impl<'frame, 'local> ItemStack<'frame, 'local> {
    #[cfg(not(rf_live = "method.ItemStack.is_empty"))]
    #[inline]
    pub fn is_empty(&self) -> Result<bool> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.ItemStack.is_empty]__")
    }
    #[cfg(not(rf_live = "method.ItemStack.split"))]
    #[inline]
    pub fn split(&self, arg0: i32) -> Result<ItemStack<'frame, 'local>> {
        let _ = (arg0,);
        omitted("__rustfabric_use_v2[method.ItemStack.split]__")
    }
    #[cfg(not(rf_live = "method.ItemStack.item"))]
    #[inline]
    pub fn item(&self) -> Result<Item<'frame, 'local>> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.ItemStack.item]__")
    }
    #[cfg(not(rf_live = "method.ItemStack.is_stackable"))]
    #[inline]
    pub fn is_stackable(&self) -> Result<bool> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.ItemStack.is_stackable]__")
    }
    #[cfg(not(rf_live = "method.ItemStack.is_damageable_item"))]
    #[inline]
    pub fn is_damageable_item(&self) -> Result<bool> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.ItemStack.is_damageable_item]__")
    }
    #[cfg(not(rf_live = "method.ItemStack.is_damaged"))]
    #[inline]
    pub fn is_damaged(&self) -> Result<bool> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.ItemStack.is_damaged]__")
    }
    #[cfg(not(rf_live = "method.ItemStack.damage_value"))]
    #[inline]
    pub fn damage_value(&self) -> Result<i32> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.ItemStack.damage_value]__")
    }
    #[cfg(not(rf_live = "method.ItemStack.set_damage_value"))]
    #[inline]
    pub fn set_damage_value(&self, arg0: i32) -> Result<()> {
        let _ = (arg0,);
        omitted("__rustfabric_use_v2[method.ItemStack.set_damage_value]__")
    }
    #[cfg(not(rf_live = "method.ItemStack.max_damage"))]
    #[inline]
    pub fn max_damage(&self) -> Result<i32> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.ItemStack.max_damage]__")
    }
    #[cfg(not(rf_live = "method.ItemStack.is_bar_visible"))]
    #[inline]
    pub fn is_bar_visible(&self) -> Result<bool> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.ItemStack.is_bar_visible]__")
    }
    #[cfg(not(rf_live = "method.ItemStack.bar_width"))]
    #[inline]
    pub fn bar_width(&self) -> Result<i32> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.ItemStack.bar_width]__")
    }
    #[cfg(not(rf_live = "method.ItemStack.bar_color"))]
    #[inline]
    pub fn bar_color(&self) -> Result<i32> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.ItemStack.bar_color]__")
    }
    #[cfg(not(rf_live = "method.ItemStack.name"))]
    #[inline]
    pub fn name(&self) -> Result<Component<'frame, 'local>> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.ItemStack.name]__")
    }
    #[cfg(not(rf_live = "method.ItemStack.custom_name"))]
    #[inline]
    pub fn custom_name(&self) -> Result<Option<Component<'frame, 'local>>> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.ItemStack.custom_name]__")
    }
    #[cfg(not(rf_live = "method.ItemStack.item_name"))]
    #[inline]
    pub fn item_name(&self) -> Result<Component<'frame, 'local>> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.ItemStack.item_name]__")
    }
    #[cfg(not(rf_live = "method.ItemStack.has_foil"))]
    #[inline]
    pub fn has_foil(&self) -> Result<bool> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.ItemStack.has_foil]__")
    }
    #[cfg(not(rf_live = "method.ItemStack.is_enchantable"))]
    #[inline]
    pub fn is_enchantable(&self) -> Result<bool> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.ItemStack.is_enchantable]__")
    }
    #[cfg(not(rf_live = "method.ItemStack.is_enchanted"))]
    #[inline]
    pub fn is_enchanted(&self) -> Result<bool> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.ItemStack.is_enchanted]__")
    }
    #[cfg(not(rf_live = "method.ItemStack.pop_time"))]
    #[inline]
    pub fn pop_time(&self) -> Result<i32> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.ItemStack.pop_time]__")
    }
    #[cfg(not(rf_live = "method.ItemStack.count"))]
    #[inline]
    pub fn count(&self) -> Result<i32> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.ItemStack.count]__")
    }
    #[cfg(not(rf_live = "method.ItemStack.set_count"))]
    #[inline]
    pub fn set_count(&self, arg0: i32) -> Result<()> {
        let _ = (arg0,);
        omitted("__rustfabric_use_v2[method.ItemStack.set_count]__")
    }
    #[cfg(not(rf_live = "method.ItemStack.grow"))]
    #[inline]
    pub fn grow(&self, arg0: i32) -> Result<()> {
        let _ = (arg0,);
        omitted("__rustfabric_use_v2[method.ItemStack.grow]__")
    }
    #[cfg(not(rf_live = "method.ItemStack.shrink"))]
    #[inline]
    pub fn shrink(&self, arg0: i32) -> Result<()> {
        let _ = (arg0,);
        omitted("__rustfabric_use_v2[method.ItemStack.shrink]__")
    }
}
///net.minecraft.client.input.KeyEvent
pub type KeyEvent<'frame, 'local> = View<'frame, 'local, raw::KeyEvent<'local>>;
#[cfg(rf_facade)]
impl<'frame, 'local> KeyEvent<'frame, 'local> {
    #[cfg(not(rf_live = "method.KeyEvent.shortcut_key"))]
    #[inline]
    pub fn shortcut_key(&self) -> Result<i32> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.KeyEvent.shortcut_key]__")
    }
    #[cfg(not(rf_live = "method.KeyEvent.key"))]
    #[inline]
    pub fn key(&self) -> Result<i32> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.KeyEvent.key]__")
    }
    #[cfg(not(rf_live = "method.KeyEvent.keycode"))]
    #[inline]
    pub fn keycode(&self) -> Result<i32> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.KeyEvent.keycode]__")
    }
    #[cfg(not(rf_live = "method.KeyEvent.modifiers"))]
    #[inline]
    pub fn modifiers(&self) -> Result<i32> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.KeyEvent.modifiers]__")
    }
    #[cfg(not(rf_live = "method.KeyEvent.repeat"))]
    #[inline]
    pub fn repeat(&self) -> Result<bool> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.KeyEvent.repeat]__")
    }
}
///net.minecraft.world.level.Level
pub type Level<'frame, 'local> = View<'frame, 'local, raw::Level<'local>>;
#[cfg(rf_facade)]
impl<'frame, 'local> Level<'frame, 'local> {
    #[cfg(not(rf_live = "method.Level.is_client_side"))]
    #[inline]
    pub fn is_client_side(&self) -> Result<bool> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.Level.is_client_side]__")
    }
    #[cfg(not(rf_live = "method.Level.block_state"))]
    #[inline]
    pub fn block_state(
        &self,
        arg0: &BlockPos<'frame, 'local>,
    ) -> Result<BlockState<'frame, 'local>> {
        let _ = (arg0,);
        omitted("__rustfabric_use_v2[method.Level.block_state]__")
    }
    #[cfg(not(rf_live = "method.Level.is_bright_outside"))]
    #[inline]
    pub fn is_bright_outside(&self) -> Result<bool> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.Level.is_bright_outside]__")
    }
    #[cfg(not(rf_live = "method.Level.is_dark_outside"))]
    #[inline]
    pub fn is_dark_outside(&self) -> Result<bool> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.Level.is_dark_outside]__")
    }
    #[cfg(not(rf_live = "method.Level.block_entity"))]
    #[inline]
    pub fn block_entity(
        &self,
        arg0: &BlockPos<'frame, 'local>,
    ) -> Result<Option<BlockEntity<'frame, 'local>>> {
        let _ = (arg0,);
        omitted("__rustfabric_use_v2[method.Level.block_entity]__")
    }
    #[cfg(not(rf_live = "method.Level.level_data"))]
    #[inline]
    pub fn level_data(&self) -> Result<LevelData<'frame, 'local>> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.Level.level_data]__")
    }
    #[cfg(not(rf_live = "method.Level.is_thundering"))]
    #[inline]
    pub fn is_thundering(&self) -> Result<bool> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.Level.is_thundering]__")
    }
    #[cfg(not(rf_live = "method.Level.is_raining"))]
    #[inline]
    pub fn is_raining(&self) -> Result<bool> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.Level.is_raining]__")
    }
    #[cfg(not(rf_live = "method.Level.sky_darken"))]
    #[inline]
    pub fn sky_darken(&self) -> Result<i32> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.Level.sky_darken]__")
    }
    #[cfg(not(rf_live = "method.Level.sea_level"))]
    #[inline]
    pub fn sea_level(&self) -> Result<i32> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.Level.sea_level]__")
    }
    #[cfg(not(rf_live = "method.Level.is_empty_block"))]
    #[inline]
    pub fn is_empty_block(&self, arg0: &BlockPos<'frame, 'local>) -> Result<bool> {
        let _ = (arg0,);
        omitted("__rustfabric_use_v2[method.Level.is_empty_block]__")
    }
}
///net.minecraft.world.level.LevelAccessor
pub type LevelAccessor<'frame, 'local> = View<
    'frame,
    'local,
    raw::LevelAccessor<'local>,
>;
#[cfg(rf_facade)]
impl<'frame, 'local> LevelAccessor<'frame, 'local> {}
///net.minecraft.world.level.chunk.LevelChunk
pub type LevelChunk<'frame, 'local> = View<'frame, 'local, raw::LevelChunk<'local>>;
#[cfg(rf_facade)]
impl<'frame, 'local> LevelChunk<'frame, 'local> {
    #[cfg(not(rf_live = "method.LevelChunk.is_empty"))]
    #[inline]
    pub fn is_empty(&self) -> Result<bool> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.LevelChunk.is_empty]__")
    }
    #[cfg(not(rf_live = "method.LevelChunk.level"))]
    #[inline]
    pub fn level(&self) -> Result<Level<'frame, 'local>> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.LevelChunk.level]__")
    }
    #[cfg(not(rf_live = "method.LevelChunk.full_status"))]
    #[inline]
    pub fn full_status(&self) -> Result<FullChunkStatus> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.LevelChunk.full_status]__")
    }
    #[cfg(not(rf_live = "method.LevelChunk.pos"))]
    #[inline]
    pub fn pos(&self) -> Result<ChunkPos<'frame, 'local>> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.LevelChunk.pos]__")
    }
    #[cfg(not(rf_live = "method.LevelChunk.is_unsaved"))]
    #[inline]
    pub fn is_unsaved(&self) -> Result<bool> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.LevelChunk.is_unsaved]__")
    }
    #[cfg(not(rf_live = "method.LevelChunk.inhabited_time"))]
    #[inline]
    pub fn inhabited_time(&self) -> Result<i64> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.LevelChunk.inhabited_time]__")
    }
    #[cfg(not(rf_live = "method.LevelChunk.is_light_correct"))]
    #[inline]
    pub fn is_light_correct(&self) -> Result<bool> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.LevelChunk.is_light_correct]__")
    }
    #[cfg(not(rf_live = "method.LevelChunk.min_y"))]
    #[inline]
    pub fn min_y(&self) -> Result<i32> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.LevelChunk.min_y]__")
    }
}
///net.minecraft.world.level.storage.LevelData
pub type LevelData<'frame, 'local> = View<'frame, 'local, raw::LevelData<'local>>;
#[cfg(rf_facade)]
impl<'frame, 'local> LevelData<'frame, 'local> {
    #[cfg(not(rf_live = "method.LevelData.game_time"))]
    #[inline]
    pub fn game_time(&self) -> Result<i64> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.LevelData.game_time]__")
    }
    #[cfg(not(rf_live = "method.LevelData.is_hardcore"))]
    #[inline]
    pub fn is_hardcore(&self) -> Result<bool> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.LevelData.is_hardcore]__")
    }
    #[cfg(not(rf_live = "method.LevelData.is_difficulty_locked"))]
    #[inline]
    pub fn is_difficulty_locked(&self) -> Result<bool> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.LevelData.is_difficulty_locked]__")
    }
}
///net.fabricmc.fabric.api.client.rendering.v1.level.LevelExtractionContext
pub type LevelExtractionContext<'frame, 'local> = View<
    'frame,
    'local,
    raw::LevelExtractionContext<'local>,
>;
#[cfg(rf_facade)]
impl<'frame, 'local> LevelExtractionContext<'frame, 'local> {
    #[cfg(not(rf_live = "method.LevelExtractionContext.level"))]
    #[inline]
    pub fn level(&self) -> Result<ClientLevel<'frame, 'local>> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.LevelExtractionContext.level]__")
    }
    #[cfg(not(rf_live = "method.LevelExtractionContext.camera"))]
    #[inline]
    pub fn camera(&self) -> Result<Camera<'frame, 'local>> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.LevelExtractionContext.camera]__")
    }
    #[cfg(not(rf_live = "method.LevelExtractionContext.delta_tracker"))]
    #[inline]
    pub fn delta_tracker(&self) -> Result<DeltaTracker<'frame, 'local>> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.LevelExtractionContext.delta_tracker]__")
    }
    #[cfg(not(rf_live = "method.LevelExtractionContext.level_state"))]
    #[inline]
    pub fn level_state(&self) -> Result<LevelRenderState<'frame, 'local>> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.LevelExtractionContext.level_state]__")
    }
}
///net.fabricmc.fabric.api.client.rendering.v1.level.LevelRenderPassRenderContext
pub type LevelRenderPassRenderContext<'frame, 'local> = View<
    'frame,
    'local,
    raw::LevelRenderPassRenderContext<'local>,
>;
#[cfg(rf_facade)]
impl<'frame, 'local> LevelRenderPassRenderContext<'frame, 'local> {
    #[cfg(not(rf_live = "method.LevelRenderPassRenderContext.level_state"))]
    #[inline]
    pub fn level_state(&self) -> Result<LevelRenderState<'frame, 'local>> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.LevelRenderPassRenderContext.level_state]__")
    }
}
///net.minecraft.client.renderer.state.level.LevelRenderState
pub type LevelRenderState<'frame, 'local> = View<
    'frame,
    'local,
    raw::LevelRenderState<'local>,
>;
#[cfg(rf_facade)]
impl<'frame, 'local> LevelRenderState<'frame, 'local> {
    #[cfg(not(rf_live = "method.LevelRenderState.game_time"))]
    #[inline]
    pub fn game_time(&self) -> Result<i64> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.LevelRenderState.game_time]__")
    }
    #[cfg(not(rf_live = "method.LevelRenderState.cloud_color"))]
    #[inline]
    pub fn cloud_color(&self) -> Result<i32> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.LevelRenderState.cloud_color]__")
    }
}
///net.fabricmc.fabric.api.client.rendering.v1.level.LevelSubmitContext
pub type LevelSubmitContext<'frame, 'local> = View<
    'frame,
    'local,
    raw::LevelSubmitContext<'local>,
>;
#[cfg(rf_facade)]
impl<'frame, 'local> LevelSubmitContext<'frame, 'local> {
    #[cfg(not(rf_live = "method.LevelSubmitContext.level_state"))]
    #[inline]
    pub fn level_state(&self) -> Result<LevelRenderState<'frame, 'local>> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.LevelSubmitContext.level_state]__")
    }
}
///net.fabricmc.fabric.api.client.rendering.v1.level.LevelTerrainRenderContext
pub type LevelTerrainRenderContext<'frame, 'local> = View<
    'frame,
    'local,
    raw::LevelTerrainRenderContext<'local>,
>;
#[cfg(rf_facade)]
impl<'frame, 'local> LevelTerrainRenderContext<'frame, 'local> {
    #[cfg(not(rf_live = "method.LevelTerrainRenderContext.level_state"))]
    #[inline]
    pub fn level_state(&self) -> Result<LevelRenderState<'frame, 'local>> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.LevelTerrainRenderContext.level_state]__")
    }
}
///net.fabricmc.fabric.api.client.rendering.v1.level.LevelTranslucentRenderContext
pub type LevelTranslucentRenderContext<'frame, 'local> = View<
    'frame,
    'local,
    raw::LevelTranslucentRenderContext<'local>,
>;
#[cfg(rf_facade)]
impl<'frame, 'local> LevelTranslucentRenderContext<'frame, 'local> {
    #[cfg(not(rf_live = "method.LevelTranslucentRenderContext.level_state"))]
    #[inline]
    pub fn level_state(&self) -> Result<LevelRenderState<'frame, 'local>> {
        let _ = ();
        omitted(
            "__rustfabric_use_v2[method.LevelTranslucentRenderContext.level_state]__",
        )
    }
}
///net.minecraft.world.entity.LivingEntity
pub type LivingEntity<'frame, 'local> = View<'frame, 'local, raw::LivingEntity<'local>>;
#[cfg(rf_facade)]
impl<'frame, 'local> LivingEntity<'frame, 'local> {
    #[cfg(not(rf_live = "method.LivingEntity.health"))]
    #[inline]
    pub fn health(&self) -> Result<f32> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.LivingEntity.health]__")
    }
    #[cfg(not(rf_live = "method.LivingEntity.set_health"))]
    #[inline]
    pub fn set_health(&self, arg0: f32) -> Result<()> {
        let _ = (arg0,);
        omitted("__rustfabric_use_v2[method.LivingEntity.set_health]__")
    }
    #[cfg(not(rf_live = "method.LivingEntity.is_dead_or_dying"))]
    #[inline]
    pub fn is_dead_or_dying(&self) -> Result<bool> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.LivingEntity.is_dead_or_dying]__")
    }
    #[cfg(not(rf_live = "method.LivingEntity.is_alive"))]
    #[inline]
    pub fn is_alive(&self) -> Result<bool> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.LivingEntity.is_alive]__")
    }
    #[cfg(not(rf_live = "method.LivingEntity.armor_value"))]
    #[inline]
    pub fn armor_value(&self) -> Result<i32> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.LivingEntity.armor_value]__")
    }
    #[cfg(not(rf_live = "method.LivingEntity.max_health"))]
    #[inline]
    pub fn max_health(&self) -> Result<f32> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.LivingEntity.max_health]__")
    }
    #[cfg(not(rf_live = "method.LivingEntity.main_hand_item"))]
    #[inline]
    pub fn main_hand_item(&self) -> Result<ItemStack<'frame, 'local>> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.LivingEntity.main_hand_item]__")
    }
    #[cfg(not(rf_live = "method.LivingEntity.offhand_item"))]
    #[inline]
    pub fn offhand_item(&self) -> Result<ItemStack<'frame, 'local>> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.LivingEntity.offhand_item]__")
    }
    #[cfg(not(rf_live = "method.LivingEntity.item_in_hand"))]
    #[inline]
    pub fn item_in_hand(
        &self,
        arg0: InteractionHand,
    ) -> Result<ItemStack<'frame, 'local>> {
        let _ = (arg0,);
        omitted("__rustfabric_use_v2[method.LivingEntity.item_in_hand]__")
    }
    #[cfg(not(rf_live = "method.LivingEntity.item_by_slot"))]
    #[inline]
    pub fn item_by_slot(
        &self,
        arg0: &EquipmentSlot<'frame, 'local>,
    ) -> Result<ItemStack<'frame, 'local>> {
        let _ = (arg0,);
        omitted("__rustfabric_use_v2[method.LivingEntity.item_by_slot]__")
    }
    #[cfg(not(rf_live = "method.LivingEntity.absorption_amount"))]
    #[inline]
    pub fn absorption_amount(&self) -> Result<f32> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.LivingEntity.absorption_amount]__")
    }
    #[cfg(not(rf_live = "method.LivingEntity.is_using_item"))]
    #[inline]
    pub fn is_using_item(&self) -> Result<bool> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.LivingEntity.is_using_item]__")
    }
    #[cfg(not(rf_live = "method.LivingEntity.use_item"))]
    #[inline]
    pub fn use_item(&self) -> Result<ItemStack<'frame, 'local>> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.LivingEntity.use_item]__")
    }
    #[cfg(not(rf_live = "method.LivingEntity.is_sleeping"))]
    #[inline]
    pub fn is_sleeping(&self) -> Result<bool> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.LivingEntity.is_sleeping]__")
    }
    #[cfg(not(rf_live = "method.LivingEntity.id"))]
    #[inline]
    pub fn id(&self) -> Result<i32> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.LivingEntity.id]__")
    }
    #[cfg(not(rf_live = "method.LivingEntity.on_ground"))]
    #[inline]
    pub fn on_ground(&self) -> Result<bool> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.LivingEntity.on_ground]__")
    }
    #[cfg(not(rf_live = "method.LivingEntity.is_in_water"))]
    #[inline]
    pub fn is_in_water(&self) -> Result<bool> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.LivingEntity.is_in_water]__")
    }
    #[cfg(not(rf_live = "method.LivingEntity.x_rot_with_float"))]
    #[inline]
    pub fn x_rot_with_float(&self, arg0: f32) -> Result<f32> {
        let _ = (arg0,);
        omitted("__rustfabric_use_v2[method.LivingEntity.x_rot_with_float]__")
    }
    #[cfg(not(rf_live = "method.LivingEntity.y_rot_with_float"))]
    #[inline]
    pub fn y_rot_with_float(&self, arg0: f32) -> Result<f32> {
        let _ = (arg0,);
        omitted("__rustfabric_use_v2[method.LivingEntity.y_rot_with_float]__")
    }
    #[cfg(not(rf_live = "method.LivingEntity.is_on_fire"))]
    #[inline]
    pub fn is_on_fire(&self) -> Result<bool> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.LivingEntity.is_on_fire]__")
    }
    #[cfg(not(rf_live = "method.LivingEntity.is_passenger"))]
    #[inline]
    pub fn is_passenger(&self) -> Result<bool> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.LivingEntity.is_passenger]__")
    }
    #[cfg(not(rf_live = "method.LivingEntity.is_vehicle"))]
    #[inline]
    pub fn is_vehicle(&self) -> Result<bool> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.LivingEntity.is_vehicle]__")
    }
    #[cfg(not(rf_live = "method.LivingEntity.is_shift_key_down"))]
    #[inline]
    pub fn is_shift_key_down(&self) -> Result<bool> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.LivingEntity.is_shift_key_down]__")
    }
    #[cfg(not(rf_live = "method.LivingEntity.is_crouching"))]
    #[inline]
    pub fn is_crouching(&self) -> Result<bool> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.LivingEntity.is_crouching]__")
    }
    #[cfg(not(rf_live = "method.LivingEntity.is_sprinting"))]
    #[inline]
    pub fn is_sprinting(&self) -> Result<bool> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.LivingEntity.is_sprinting]__")
    }
    #[cfg(not(rf_live = "method.LivingEntity.is_invisible"))]
    #[inline]
    pub fn is_invisible(&self) -> Result<bool> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.LivingEntity.is_invisible]__")
    }
    #[cfg(not(rf_live = "method.LivingEntity.max_air_supply"))]
    #[inline]
    pub fn max_air_supply(&self) -> Result<i32> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.LivingEntity.max_air_supply]__")
    }
    #[cfg(not(rf_live = "method.LivingEntity.air_supply"))]
    #[inline]
    pub fn air_supply(&self) -> Result<i32> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.LivingEntity.air_supply]__")
    }
    #[cfg(not(rf_live = "method.LivingEntity.name"))]
    #[inline]
    pub fn name(&self) -> Result<Component<'frame, 'local>> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.LivingEntity.name]__")
    }
    #[cfg(not(rf_live = "method.LivingEntity.custom_name"))]
    #[inline]
    pub fn custom_name(&self) -> Result<Option<Component<'frame, 'local>>> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.LivingEntity.custom_name]__")
    }
    #[cfg(not(rf_live = "method.LivingEntity.has_custom_name"))]
    #[inline]
    pub fn has_custom_name(&self) -> Result<bool> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.LivingEntity.has_custom_name]__")
    }
    #[cfg(not(rf_live = "method.LivingEntity.eye_height_with_pose"))]
    #[inline]
    pub fn eye_height_with_pose(&self, arg0: Pose) -> Result<f32> {
        let _ = (arg0,);
        omitted("__rustfabric_use_v2[method.LivingEntity.eye_height_with_pose]__")
    }
    #[cfg(not(rf_live = "method.LivingEntity.eye_height"))]
    #[inline]
    pub fn eye_height(&self) -> Result<f32> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.LivingEntity.eye_height]__")
    }
    #[cfg(not(rf_live = "method.LivingEntity.vehicle"))]
    #[inline]
    pub fn vehicle(&self) -> Result<Option<Entity<'frame, 'local>>> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.LivingEntity.vehicle]__")
    }
    #[cfg(not(rf_live = "method.LivingEntity.bb_width"))]
    #[inline]
    pub fn bb_width(&self) -> Result<f32> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.LivingEntity.bb_width]__")
    }
    #[cfg(not(rf_live = "method.LivingEntity.bb_height"))]
    #[inline]
    pub fn bb_height(&self) -> Result<f32> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.LivingEntity.bb_height]__")
    }
    #[cfg(not(rf_live = "method.LivingEntity.position"))]
    #[inline]
    pub fn position(&self) -> Result<Vec3<'frame, 'local>> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.LivingEntity.position]__")
    }
    #[cfg(not(rf_live = "method.LivingEntity.block_position"))]
    #[inline]
    pub fn block_position(&self) -> Result<BlockPos<'frame, 'local>> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.LivingEntity.block_position]__")
    }
    #[cfg(not(rf_live = "method.LivingEntity.delta_movement"))]
    #[inline]
    pub fn delta_movement(&self) -> Result<Vec3<'frame, 'local>> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.LivingEntity.delta_movement]__")
    }
    #[cfg(not(rf_live = "method.LivingEntity.block_x"))]
    #[inline]
    pub fn block_x(&self) -> Result<i32> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.LivingEntity.block_x]__")
    }
    #[cfg(not(rf_live = "method.LivingEntity.x"))]
    #[inline]
    pub fn x(&self) -> Result<f64> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.LivingEntity.x]__")
    }
    #[cfg(not(rf_live = "method.LivingEntity.x_with_double"))]
    #[inline]
    pub fn x_with_double(&self, arg0: f64) -> Result<f64> {
        let _ = (arg0,);
        omitted("__rustfabric_use_v2[method.LivingEntity.x_with_double]__")
    }
    #[cfg(not(rf_live = "method.LivingEntity.block_y"))]
    #[inline]
    pub fn block_y(&self) -> Result<i32> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.LivingEntity.block_y]__")
    }
    #[cfg(not(rf_live = "method.LivingEntity.y"))]
    #[inline]
    pub fn y(&self) -> Result<f64> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.LivingEntity.y]__")
    }
    #[cfg(not(rf_live = "method.LivingEntity.y_with_double"))]
    #[inline]
    pub fn y_with_double(&self, arg0: f64) -> Result<f64> {
        let _ = (arg0,);
        omitted("__rustfabric_use_v2[method.LivingEntity.y_with_double]__")
    }
    #[cfg(not(rf_live = "method.LivingEntity.block_z"))]
    #[inline]
    pub fn block_z(&self) -> Result<i32> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.LivingEntity.block_z]__")
    }
    #[cfg(not(rf_live = "method.LivingEntity.z"))]
    #[inline]
    pub fn z(&self) -> Result<f64> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.LivingEntity.z]__")
    }
    #[cfg(not(rf_live = "method.LivingEntity.z_with_double"))]
    #[inline]
    pub fn z_with_double(&self, arg0: f64) -> Result<f64> {
        let _ = (arg0,);
        omitted("__rustfabric_use_v2[method.LivingEntity.z_with_double]__")
    }
    #[cfg(not(rf_live = "method.LivingEntity.y_rot"))]
    #[inline]
    pub fn y_rot(&self) -> Result<f32> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.LivingEntity.y_rot]__")
    }
    #[cfg(not(rf_live = "method.LivingEntity.x_rot"))]
    #[inline]
    pub fn x_rot(&self) -> Result<f32> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.LivingEntity.x_rot]__")
    }
    #[cfg(not(rf_live = "method.LivingEntity.is_removed"))]
    #[inline]
    pub fn is_removed(&self) -> Result<bool> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.LivingEntity.is_removed]__")
    }
}
///net.minecraft.client.renderer.entity.LivingEntityRenderer
pub type LivingEntityRenderer<'frame, 'local> = View<
    'frame,
    'local,
    raw::LivingEntityRenderer<'local>,
>;
#[cfg(rf_facade)]
impl<'frame, 'local> LivingEntityRenderer<'frame, 'local> {}
///net.minecraft.client.player.LocalPlayer
pub type LocalPlayer<'frame, 'local> = View<'frame, 'local, raw::LocalPlayer<'local>>;
#[cfg(rf_facade)]
impl<'frame, 'local> LocalPlayer<'frame, 'local> {
    #[cfg(not(rf_live = "method.LocalPlayer.is_using_item"))]
    #[inline]
    pub fn is_using_item(&self) -> Result<bool> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.LocalPlayer.is_using_item]__")
    }
    #[cfg(not(rf_live = "method.LocalPlayer.is_shift_key_down"))]
    #[inline]
    pub fn is_shift_key_down(&self) -> Result<bool> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.LocalPlayer.is_shift_key_down]__")
    }
    #[cfg(not(rf_live = "method.LocalPlayer.is_crouching"))]
    #[inline]
    pub fn is_crouching(&self) -> Result<bool> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.LocalPlayer.is_crouching]__")
    }
    #[cfg(not(rf_live = "method.LocalPlayer.experience_level"))]
    #[inline]
    pub fn experience_level(&self) -> Result<i32> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.LocalPlayer.experience_level]__")
    }
    #[cfg(not(rf_live = "method.LocalPlayer.total_experience"))]
    #[inline]
    pub fn total_experience(&self) -> Result<i32> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.LocalPlayer.total_experience]__")
    }
    #[cfg(not(rf_live = "method.LocalPlayer.experience_progress"))]
    #[inline]
    pub fn experience_progress(&self) -> Result<f32> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.LocalPlayer.experience_progress]__")
    }
    #[cfg(not(rf_live = "method.LocalPlayer.score"))]
    #[inline]
    pub fn score(&self) -> Result<i32> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.LocalPlayer.score]__")
    }
    #[cfg(not(rf_live = "method.LocalPlayer.inventory"))]
    #[inline]
    pub fn inventory(&self) -> Result<Inventory<'frame, 'local>> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.LocalPlayer.inventory]__")
    }
    #[cfg(not(rf_live = "method.LocalPlayer.food_data"))]
    #[inline]
    pub fn food_data(&self) -> Result<FoodData<'frame, 'local>> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.LocalPlayer.food_data]__")
    }
    #[cfg(not(rf_live = "method.LocalPlayer.name"))]
    #[inline]
    pub fn name(&self) -> Result<Component<'frame, 'local>> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.LocalPlayer.name]__")
    }
    #[cfg(not(rf_live = "method.LocalPlayer.is_spectator"))]
    #[inline]
    pub fn is_spectator(&self) -> Result<bool> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.LocalPlayer.is_spectator]__")
    }
    #[cfg(not(rf_live = "method.LocalPlayer.is_creative"))]
    #[inline]
    pub fn is_creative(&self) -> Result<bool> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.LocalPlayer.is_creative]__")
    }
    #[cfg(not(rf_live = "method.LocalPlayer.absorption_amount"))]
    #[inline]
    pub fn absorption_amount(&self) -> Result<f32> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.LocalPlayer.absorption_amount]__")
    }
    #[cfg(not(rf_live = "method.LocalPlayer.attack_strength_scale"))]
    #[inline]
    pub fn attack_strength_scale(&self, arg0: f32) -> Result<f32> {
        let _ = (arg0,);
        omitted("__rustfabric_use_v2[method.LocalPlayer.attack_strength_scale]__")
    }
    #[cfg(not(rf_live = "method.LocalPlayer.health"))]
    #[inline]
    pub fn health(&self) -> Result<f32> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.LocalPlayer.health]__")
    }
    #[cfg(not(rf_live = "method.LocalPlayer.set_health"))]
    #[inline]
    pub fn set_health(&self, arg0: f32) -> Result<()> {
        let _ = (arg0,);
        omitted("__rustfabric_use_v2[method.LocalPlayer.set_health]__")
    }
    #[cfg(not(rf_live = "method.LocalPlayer.is_dead_or_dying"))]
    #[inline]
    pub fn is_dead_or_dying(&self) -> Result<bool> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.LocalPlayer.is_dead_or_dying]__")
    }
    #[cfg(not(rf_live = "method.LocalPlayer.is_alive"))]
    #[inline]
    pub fn is_alive(&self) -> Result<bool> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.LocalPlayer.is_alive]__")
    }
    #[cfg(not(rf_live = "method.LocalPlayer.armor_value"))]
    #[inline]
    pub fn armor_value(&self) -> Result<i32> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.LocalPlayer.armor_value]__")
    }
    #[cfg(not(rf_live = "method.LocalPlayer.max_health"))]
    #[inline]
    pub fn max_health(&self) -> Result<f32> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.LocalPlayer.max_health]__")
    }
    #[cfg(not(rf_live = "method.LocalPlayer.main_hand_item"))]
    #[inline]
    pub fn main_hand_item(&self) -> Result<ItemStack<'frame, 'local>> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.LocalPlayer.main_hand_item]__")
    }
    #[cfg(not(rf_live = "method.LocalPlayer.offhand_item"))]
    #[inline]
    pub fn offhand_item(&self) -> Result<ItemStack<'frame, 'local>> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.LocalPlayer.offhand_item]__")
    }
    #[cfg(not(rf_live = "method.LocalPlayer.item_in_hand"))]
    #[inline]
    pub fn item_in_hand(
        &self,
        arg0: InteractionHand,
    ) -> Result<ItemStack<'frame, 'local>> {
        let _ = (arg0,);
        omitted("__rustfabric_use_v2[method.LocalPlayer.item_in_hand]__")
    }
    #[cfg(not(rf_live = "method.LocalPlayer.item_by_slot"))]
    #[inline]
    pub fn item_by_slot(
        &self,
        arg0: &EquipmentSlot<'frame, 'local>,
    ) -> Result<ItemStack<'frame, 'local>> {
        let _ = (arg0,);
        omitted("__rustfabric_use_v2[method.LocalPlayer.item_by_slot]__")
    }
    #[cfg(not(rf_live = "method.LocalPlayer.use_item"))]
    #[inline]
    pub fn use_item(&self) -> Result<ItemStack<'frame, 'local>> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.LocalPlayer.use_item]__")
    }
    #[cfg(not(rf_live = "method.LocalPlayer.is_sleeping"))]
    #[inline]
    pub fn is_sleeping(&self) -> Result<bool> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.LocalPlayer.is_sleeping]__")
    }
    #[cfg(not(rf_live = "method.LocalPlayer.id"))]
    #[inline]
    pub fn id(&self) -> Result<i32> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.LocalPlayer.id]__")
    }
    #[cfg(not(rf_live = "method.LocalPlayer.on_ground"))]
    #[inline]
    pub fn on_ground(&self) -> Result<bool> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.LocalPlayer.on_ground]__")
    }
    #[cfg(not(rf_live = "method.LocalPlayer.is_in_water"))]
    #[inline]
    pub fn is_in_water(&self) -> Result<bool> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.LocalPlayer.is_in_water]__")
    }
    #[cfg(not(rf_live = "method.LocalPlayer.x_rot_with_float"))]
    #[inline]
    pub fn x_rot_with_float(&self, arg0: f32) -> Result<f32> {
        let _ = (arg0,);
        omitted("__rustfabric_use_v2[method.LocalPlayer.x_rot_with_float]__")
    }
    #[cfg(not(rf_live = "method.LocalPlayer.y_rot_with_float"))]
    #[inline]
    pub fn y_rot_with_float(&self, arg0: f32) -> Result<f32> {
        let _ = (arg0,);
        omitted("__rustfabric_use_v2[method.LocalPlayer.y_rot_with_float]__")
    }
    #[cfg(not(rf_live = "method.LocalPlayer.is_on_fire"))]
    #[inline]
    pub fn is_on_fire(&self) -> Result<bool> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.LocalPlayer.is_on_fire]__")
    }
    #[cfg(not(rf_live = "method.LocalPlayer.is_passenger"))]
    #[inline]
    pub fn is_passenger(&self) -> Result<bool> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.LocalPlayer.is_passenger]__")
    }
    #[cfg(not(rf_live = "method.LocalPlayer.is_vehicle"))]
    #[inline]
    pub fn is_vehicle(&self) -> Result<bool> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.LocalPlayer.is_vehicle]__")
    }
    #[cfg(not(rf_live = "method.LocalPlayer.is_sprinting"))]
    #[inline]
    pub fn is_sprinting(&self) -> Result<bool> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.LocalPlayer.is_sprinting]__")
    }
    #[cfg(not(rf_live = "method.LocalPlayer.is_invisible"))]
    #[inline]
    pub fn is_invisible(&self) -> Result<bool> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.LocalPlayer.is_invisible]__")
    }
    #[cfg(not(rf_live = "method.LocalPlayer.max_air_supply"))]
    #[inline]
    pub fn max_air_supply(&self) -> Result<i32> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.LocalPlayer.max_air_supply]__")
    }
    #[cfg(not(rf_live = "method.LocalPlayer.air_supply"))]
    #[inline]
    pub fn air_supply(&self) -> Result<i32> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.LocalPlayer.air_supply]__")
    }
    #[cfg(not(rf_live = "method.LocalPlayer.custom_name"))]
    #[inline]
    pub fn custom_name(&self) -> Result<Option<Component<'frame, 'local>>> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.LocalPlayer.custom_name]__")
    }
    #[cfg(not(rf_live = "method.LocalPlayer.has_custom_name"))]
    #[inline]
    pub fn has_custom_name(&self) -> Result<bool> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.LocalPlayer.has_custom_name]__")
    }
    #[cfg(not(rf_live = "method.LocalPlayer.eye_height_with_pose"))]
    #[inline]
    pub fn eye_height_with_pose(&self, arg0: Pose) -> Result<f32> {
        let _ = (arg0,);
        omitted("__rustfabric_use_v2[method.LocalPlayer.eye_height_with_pose]__")
    }
    #[cfg(not(rf_live = "method.LocalPlayer.eye_height"))]
    #[inline]
    pub fn eye_height(&self) -> Result<f32> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.LocalPlayer.eye_height]__")
    }
    #[cfg(not(rf_live = "method.LocalPlayer.vehicle"))]
    #[inline]
    pub fn vehicle(&self) -> Result<Option<Entity<'frame, 'local>>> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.LocalPlayer.vehicle]__")
    }
    #[cfg(not(rf_live = "method.LocalPlayer.bb_width"))]
    #[inline]
    pub fn bb_width(&self) -> Result<f32> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.LocalPlayer.bb_width]__")
    }
    #[cfg(not(rf_live = "method.LocalPlayer.bb_height"))]
    #[inline]
    pub fn bb_height(&self) -> Result<f32> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.LocalPlayer.bb_height]__")
    }
    #[cfg(not(rf_live = "method.LocalPlayer.position"))]
    #[inline]
    pub fn position(&self) -> Result<Vec3<'frame, 'local>> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.LocalPlayer.position]__")
    }
    #[cfg(not(rf_live = "method.LocalPlayer.block_position"))]
    #[inline]
    pub fn block_position(&self) -> Result<BlockPos<'frame, 'local>> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.LocalPlayer.block_position]__")
    }
    #[cfg(not(rf_live = "method.LocalPlayer.delta_movement"))]
    #[inline]
    pub fn delta_movement(&self) -> Result<Vec3<'frame, 'local>> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.LocalPlayer.delta_movement]__")
    }
    #[cfg(not(rf_live = "method.LocalPlayer.block_x"))]
    #[inline]
    pub fn block_x(&self) -> Result<i32> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.LocalPlayer.block_x]__")
    }
    #[cfg(not(rf_live = "method.LocalPlayer.x"))]
    #[inline]
    pub fn x(&self) -> Result<f64> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.LocalPlayer.x]__")
    }
    #[cfg(not(rf_live = "method.LocalPlayer.x_with_double"))]
    #[inline]
    pub fn x_with_double(&self, arg0: f64) -> Result<f64> {
        let _ = (arg0,);
        omitted("__rustfabric_use_v2[method.LocalPlayer.x_with_double]__")
    }
    #[cfg(not(rf_live = "method.LocalPlayer.block_y"))]
    #[inline]
    pub fn block_y(&self) -> Result<i32> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.LocalPlayer.block_y]__")
    }
    #[cfg(not(rf_live = "method.LocalPlayer.y"))]
    #[inline]
    pub fn y(&self) -> Result<f64> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.LocalPlayer.y]__")
    }
    #[cfg(not(rf_live = "method.LocalPlayer.y_with_double"))]
    #[inline]
    pub fn y_with_double(&self, arg0: f64) -> Result<f64> {
        let _ = (arg0,);
        omitted("__rustfabric_use_v2[method.LocalPlayer.y_with_double]__")
    }
    #[cfg(not(rf_live = "method.LocalPlayer.block_z"))]
    #[inline]
    pub fn block_z(&self) -> Result<i32> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.LocalPlayer.block_z]__")
    }
    #[cfg(not(rf_live = "method.LocalPlayer.z"))]
    #[inline]
    pub fn z(&self) -> Result<f64> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.LocalPlayer.z]__")
    }
    #[cfg(not(rf_live = "method.LocalPlayer.z_with_double"))]
    #[inline]
    pub fn z_with_double(&self, arg0: f64) -> Result<f64> {
        let _ = (arg0,);
        omitted("__rustfabric_use_v2[method.LocalPlayer.z_with_double]__")
    }
    #[cfg(not(rf_live = "method.LocalPlayer.y_rot"))]
    #[inline]
    pub fn y_rot(&self) -> Result<f32> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.LocalPlayer.y_rot]__")
    }
    #[cfg(not(rf_live = "method.LocalPlayer.x_rot"))]
    #[inline]
    pub fn x_rot(&self) -> Result<f32> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.LocalPlayer.x_rot]__")
    }
    #[cfg(not(rf_live = "method.LocalPlayer.is_removed"))]
    #[inline]
    pub fn is_removed(&self) -> Result<bool> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.LocalPlayer.is_removed]__")
    }
}
///net.fabricmc.fabric.api.networking.v1.LoginPacketSender
pub type LoginPacketSender<'frame, 'local> = View<
    'frame,
    'local,
    raw::LoginPacketSender<'local>,
>;
#[cfg(rf_facade)]
impl<'frame, 'local> LoginPacketSender<'frame, 'local> {}
///net.fabricmc.fabric.api.networking.v1.ServerLoginNetworking$LoginSynchronizer
pub type LoginSynchronizer<'frame, 'local> = View<
    'frame,
    'local,
    raw::LoginSynchronizer<'local>,
>;
#[cfg(rf_facade)]
impl<'frame, 'local> LoginSynchronizer<'frame, 'local> {}
///net.minecraft.core.HolderLookup$Provider
pub type LookupProvider<'frame, 'local> = View<
    'frame,
    'local,
    raw::LookupProvider<'local>,
>;
#[cfg(rf_facade)]
impl<'frame, 'local> LookupProvider<'frame, 'local> {}
///net.minecraft.world.level.storage.loot.LootContext
pub type LootContext<'frame, 'local> = View<'frame, 'local, raw::LootContext<'local>>;
#[cfg(rf_facade)]
impl<'frame, 'local> LootContext<'frame, 'local> {
    #[cfg(not(rf_live = "method.LootContext.luck"))]
    #[inline]
    pub fn luck(&self) -> Result<f32> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.LootContext.luck]__")
    }
}
///java.util.List
pub type LootDrops<'frame, 'local> = View<'frame, 'local, raw::LootDrops<'local>>;
#[cfg(rf_facade)]
impl<'frame, 'local> LootDrops<'frame, 'local> {
    #[cfg(not(rf_live = "method.LootDrops.size"))]
    #[inline]
    pub fn size(&self) -> Result<i32> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.LootDrops.size]__")
    }
    #[cfg(not(rf_live = "method.LootDrops.is_empty"))]
    #[inline]
    pub fn is_empty(&self) -> Result<bool> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.LootDrops.is_empty]__")
    }
    #[cfg(not(rf_live = "method.LootDrops.get"))]
    #[inline]
    pub fn get(&self, arg0: i32) -> Result<ItemStack<'frame, 'local>> {
        let _ = (arg0,);
        omitted("__rustfabric_use_v2[method.LootDrops.get]__")
    }
    #[cfg(not(rf_live = "method.LootDrops.add"))]
    #[inline]
    pub fn add(&self, arg0: &ItemStack<'frame, 'local>) -> Result<bool> {
        let _ = (arg0,);
        omitted("__rustfabric_use_v2[method.LootDrops.add]__")
    }
    #[cfg(not(rf_live = "method.LootDrops.remove"))]
    #[inline]
    pub fn remove(&self, arg0: i32) -> Result<ItemStack<'frame, 'local>> {
        let _ = (arg0,);
        omitted("__rustfabric_use_v2[method.LootDrops.remove]__")
    }
    #[cfg(not(rf_live = "method.LootDrops.clear"))]
    #[inline]
    pub fn clear(&self) -> Result<()> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.LootDrops.clear]__")
    }
}
///net.minecraft.world.level.storage.loot.LootTable
pub type LootTable<'frame, 'local> = View<'frame, 'local, raw::LootTable<'local>>;
#[cfg(rf_facade)]
impl<'frame, 'local> LootTable<'frame, 'local> {
    #[cfg(not(rf_live = "method.LootTable.to_builder"))]
    #[inline]
    pub fn to_builder(&self) -> Result<LootTableBuilder<'frame, 'local>> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.LootTable.to_builder]__")
    }
}
///net.minecraft.world.level.storage.loot.LootTable$Builder
pub type LootTableBuilder<'frame, 'local> = View<
    'frame,
    'local,
    raw::LootTableBuilder<'local>,
>;
#[cfg(rf_facade)]
impl<'frame, 'local> LootTableBuilder<'frame, 'local> {
    #[cfg(not(rf_live = "method.LootTableBuilder.set_random_sequence"))]
    #[inline]
    pub fn set_random_sequence(
        &self,
        arg0: &Identifier<'frame, 'local>,
    ) -> Result<LootTableBuilder<'frame, 'local>> {
        let _ = (arg0,);
        omitted("__rustfabric_use_v2[method.LootTableBuilder.set_random_sequence]__")
    }
    #[cfg(not(rf_live = "method.LootTableBuilder.build"))]
    #[inline]
    pub fn build(&self) -> Result<LootTable<'frame, 'local>> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.LootTableBuilder.build]__")
    }
}
///net.minecraft.core.Holder
pub type LootTableHolder<'frame, 'local> = View<
    'frame,
    'local,
    raw::LootTableHolder<'local>,
>;
#[cfg(rf_facade)]
impl<'frame, 'local> LootTableHolder<'frame, 'local> {
    #[cfg(not(rf_live = "method.LootTableHolder.registered_name"))]
    #[inline]
    pub fn registered_name(&self) -> Result<String> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.LootTableHolder.registered_name]__")
    }
}
///net.minecraft.core.Registry
pub type LootTableRegistry<'frame, 'local> = View<
    'frame,
    'local,
    raw::LootTableRegistry<'local>,
>;
#[cfg(rf_facade)]
impl<'frame, 'local> LootTableRegistry<'frame, 'local> {}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LootTableSource {
    Vanilla,
    Mod,
    DataPack,
    Replaced,
    Unknown(i32),
}
impl LootTableSource {
    pub const fn from_ordinal(index: i32) -> Self {
        match index {
            0i32 => Self::Vanilla,
            1i32 => Self::Mod,
            2i32 => Self::DataPack,
            3i32 => Self::Replaced,
            other => Self::Unknown(other),
        }
    }
    pub const fn ordinal(self) -> i32 {
        match self {
            Self::Vanilla => 0i32,
            Self::Mod => 1i32,
            Self::DataPack => 2i32,
            Self::Replaced => 3i32,
            Self::Unknown(index) => index,
        }
    }
    pub const fn java_name(self) -> Option<&'static str> {
        match self {
            Self::Vanilla => Some("VANILLA"),
            Self::Mod => Some("MOD"),
            Self::DataPack => Some("DATA_PACK"),
            Self::Replaced => Some("REPLACED"),
            Self::Unknown(_) => None,
        }
    }
}
///net.minecraft.client.Minecraft
pub type Minecraft<'frame, 'local> = View<'frame, 'local, raw::Minecraft<'local>>;
#[cfg(rf_facade)]
impl<'frame, 'local> Minecraft<'frame, 'local> {
    #[cfg(not(rf_live = "method.Minecraft.gui"))]
    #[inline]
    pub fn gui(&self) -> Result<Gui<'frame, 'local>> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.Minecraft.gui]__")
    }
    #[cfg(not(rf_live = "method.Minecraft.level"))]
    #[inline]
    pub fn level(&self) -> Result<Option<ClientLevel<'frame, 'local>>> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.Minecraft.level]__")
    }
    #[cfg(not(rf_live = "method.Minecraft.player"))]
    #[inline]
    pub fn player(&self) -> Result<Option<LocalPlayer<'frame, 'local>>> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.Minecraft.player]__")
    }
    #[cfg(not(rf_live = "method.Minecraft.fps"))]
    #[inline]
    pub fn fps(&self) -> Result<i32> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.Minecraft.fps]__")
    }
    #[cfg(not(rf_live = "method.Minecraft.frame_time_ns"))]
    #[inline]
    pub fn frame_time_ns(&self) -> Result<i64> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.Minecraft.frame_time_ns]__")
    }
    #[cfg(not(rf_live = "method.Minecraft.connection"))]
    #[inline]
    pub fn connection(&self) -> Result<Option<ClientPacketListener<'frame, 'local>>> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.Minecraft.connection]__")
    }
    #[cfg(not(rf_live = "method.Minecraft.has_singleplayer_server"))]
    #[inline]
    pub fn has_singleplayer_server(&self) -> Result<bool> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.Minecraft.has_singleplayer_server]__")
    }
    #[cfg(not(rf_live = "method.Minecraft.singleplayer_server"))]
    #[inline]
    pub fn singleplayer_server(
        &self,
    ) -> Result<Option<IntegratedServer<'frame, 'local>>> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.Minecraft.singleplayer_server]__")
    }
    #[cfg(not(rf_live = "method.Minecraft.is_paused"))]
    #[inline]
    pub fn is_paused(&self) -> Result<bool> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.Minecraft.is_paused]__")
    }
}
///net.minecraft.server.MinecraftServer
pub type MinecraftServer<'frame, 'local> = View<
    'frame,
    'local,
    raw::MinecraftServer<'local>,
>;
#[cfg(rf_facade)]
impl<'frame, 'local> MinecraftServer<'frame, 'local> {
    #[cfg(not(rf_live = "method.MinecraftServer.is_hardcore"))]
    #[inline]
    pub fn is_hardcore(&self) -> Result<bool> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.MinecraftServer.is_hardcore]__")
    }
    #[cfg(not(rf_live = "method.MinecraftServer.is_running"))]
    #[inline]
    pub fn is_running(&self) -> Result<bool> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.MinecraftServer.is_running]__")
    }
    #[cfg(not(rf_live = "method.MinecraftServer.overworld"))]
    #[inline]
    pub fn overworld(&self) -> Result<ServerLevel<'frame, 'local>> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.MinecraftServer.overworld]__")
    }
    #[cfg(not(rf_live = "method.MinecraftServer.server_version"))]
    #[inline]
    pub fn server_version(&self) -> Result<String> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.MinecraftServer.server_version]__")
    }
    #[cfg(not(rf_live = "method.MinecraftServer.player_count"))]
    #[inline]
    pub fn player_count(&self) -> Result<i32> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.MinecraftServer.player_count]__")
    }
    #[cfg(not(rf_live = "method.MinecraftServer.player_names"))]
    #[inline]
    pub fn player_names(&self) -> Result<Vec<String>> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.MinecraftServer.player_names]__")
    }
    #[cfg(not(rf_live = "method.MinecraftServer.port"))]
    #[inline]
    pub fn port(&self) -> Result<i32> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.MinecraftServer.port]__")
    }
    #[cfg(not(rf_live = "method.MinecraftServer.is_singleplayer"))]
    #[inline]
    pub fn is_singleplayer(&self) -> Result<bool> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.MinecraftServer.is_singleplayer]__")
    }
    #[cfg(not(rf_live = "method.MinecraftServer.is_dedicated_server"))]
    #[inline]
    pub fn is_dedicated_server(&self) -> Result<bool> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.MinecraftServer.is_dedicated_server]__")
    }
    #[cfg(not(rf_live = "method.MinecraftServer.motd"))]
    #[inline]
    pub fn motd(&self) -> Result<Option<String>> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.MinecraftServer.motd]__")
    }
    #[cfg(not(rf_live = "method.MinecraftServer.set_motd"))]
    #[inline]
    pub fn set_motd(&self, arg0: &str) -> Result<()> {
        let _ = (arg0,);
        omitted("__rustfabric_use_v2[method.MinecraftServer.set_motd]__")
    }
    #[cfg(not(rf_live = "method.MinecraftServer.player_list"))]
    #[inline]
    pub fn player_list(&self) -> Result<PlayerList<'frame, 'local>> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.MinecraftServer.player_list]__")
    }
    #[cfg(not(rf_live = "method.MinecraftServer.is_published"))]
    #[inline]
    pub fn is_published(&self) -> Result<bool> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.MinecraftServer.is_published]__")
    }
    #[cfg(not(rf_live = "method.MinecraftServer.tick_count"))]
    #[inline]
    pub fn tick_count(&self) -> Result<i32> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.MinecraftServer.tick_count]__")
    }
    #[cfg(not(rf_live = "method.MinecraftServer.hides_online_players"))]
    #[inline]
    pub fn hides_online_players(&self) -> Result<bool> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.MinecraftServer.hides_online_players]__")
    }
    #[cfg(not(rf_live = "method.MinecraftServer.player_idle_timeout"))]
    #[inline]
    pub fn player_idle_timeout(&self) -> Result<i32> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.MinecraftServer.player_idle_timeout]__")
    }
    #[cfg(not(rf_live = "method.MinecraftServer.set_player_idle_timeout"))]
    #[inline]
    pub fn set_player_idle_timeout(&self, arg0: i32) -> Result<()> {
        let _ = (arg0,);
        omitted("__rustfabric_use_v2[method.MinecraftServer.set_player_idle_timeout]__")
    }
    #[cfg(not(rf_live = "method.MinecraftServer.average_tick_time_nanos"))]
    #[inline]
    pub fn average_tick_time_nanos(&self) -> Result<i64> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.MinecraftServer.average_tick_time_nanos]__")
    }
    #[cfg(not(rf_live = "method.MinecraftServer.tick_times_nanos"))]
    #[inline]
    pub fn tick_times_nanos(&self) -> Result<Vec<i64>> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.MinecraftServer.tick_times_nanos]__")
    }
}
///net.minecraft.world.entity.Mob
pub type Mob<'frame, 'local> = View<'frame, 'local, raw::Mob<'local>>;
#[cfg(rf_facade)]
impl<'frame, 'local> Mob<'frame, 'local> {
    #[cfg(not(rf_live = "method.Mob.is_no_ai"))]
    #[inline]
    pub fn is_no_ai(&self) -> Result<bool> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.Mob.is_no_ai]__")
    }
    #[cfg(not(rf_live = "method.Mob.is_aggressive"))]
    #[inline]
    pub fn is_aggressive(&self) -> Result<bool> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.Mob.is_aggressive]__")
    }
}
///net.minecraft.world.effect.MobEffectInstance
pub type MobEffectInstance<'frame, 'local> = View<
    'frame,
    'local,
    raw::MobEffectInstance<'local>,
>;
#[cfg(rf_facade)]
impl<'frame, 'local> MobEffectInstance<'frame, 'local> {
    #[cfg(not(rf_live = "method.MobEffectInstance.is_infinite_duration"))]
    #[inline]
    pub fn is_infinite_duration(&self) -> Result<bool> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.MobEffectInstance.is_infinite_duration]__")
    }
    #[cfg(not(rf_live = "method.MobEffectInstance.duration"))]
    #[inline]
    pub fn duration(&self) -> Result<i32> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.MobEffectInstance.duration]__")
    }
    #[cfg(not(rf_live = "method.MobEffectInstance.amplifier"))]
    #[inline]
    pub fn amplifier(&self) -> Result<i32> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.MobEffectInstance.amplifier]__")
    }
    #[cfg(not(rf_live = "method.MobEffectInstance.is_ambient"))]
    #[inline]
    pub fn is_ambient(&self) -> Result<bool> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.MobEffectInstance.is_ambient]__")
    }
    #[cfg(not(rf_live = "method.MobEffectInstance.is_visible"))]
    #[inline]
    pub fn is_visible(&self) -> Result<bool> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.MobEffectInstance.is_visible]__")
    }
    #[cfg(not(rf_live = "method.MobEffectInstance.show_icon"))]
    #[inline]
    pub fn show_icon(&self) -> Result<bool> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.MobEffectInstance.show_icon]__")
    }
}
///net.minecraft.client.input.MouseButtonEvent
pub type MouseButtonEvent<'frame, 'local> = View<
    'frame,
    'local,
    raw::MouseButtonEvent<'local>,
>;
#[cfg(rf_facade)]
impl<'frame, 'local> MouseButtonEvent<'frame, 'local> {
    #[cfg(not(rf_live = "method.MouseButtonEvent.button"))]
    #[inline]
    pub fn button(&self) -> Result<i32> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.MouseButtonEvent.button]__")
    }
    #[cfg(not(rf_live = "method.MouseButtonEvent.modifiers"))]
    #[inline]
    pub fn modifiers(&self) -> Result<i32> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.MouseButtonEvent.modifiers]__")
    }
    #[cfg(not(rf_live = "method.MouseButtonEvent.is_left_mouse"))]
    #[inline]
    pub fn is_left_mouse(&self) -> Result<bool> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.MouseButtonEvent.is_left_mouse]__")
    }
    #[cfg(not(rf_live = "method.MouseButtonEvent.is_middle_mouse"))]
    #[inline]
    pub fn is_middle_mouse(&self) -> Result<bool> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.MouseButtonEvent.is_middle_mouse]__")
    }
    #[cfg(not(rf_live = "method.MouseButtonEvent.is_right_mouse"))]
    #[inline]
    pub fn is_right_mouse(&self) -> Result<bool> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.MouseButtonEvent.is_right_mouse]__")
    }
    #[cfg(not(rf_live = "method.MouseButtonEvent.x"))]
    #[inline]
    pub fn x(&self) -> Result<f64> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.MouseButtonEvent.x]__")
    }
    #[cfg(not(rf_live = "method.MouseButtonEvent.y"))]
    #[inline]
    pub fn y(&self) -> Result<f64> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.MouseButtonEvent.y]__")
    }
}
///net.minecraft.network.chat.MutableComponent
pub type MutableComponent<'frame, 'local> = View<
    'frame,
    'local,
    raw::MutableComponent<'local>,
>;
#[cfg(rf_facade)]
impl<'frame, 'local> MutableComponent<'frame, 'local> {
    #[cfg(not(rf_live = "method.MutableComponent.siblings"))]
    #[inline]
    pub fn siblings(&self) -> Result<Vec<Component<'frame, 'local>>> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.MutableComponent.siblings]__")
    }
    #[cfg(not(rf_live = "method.MutableComponent.string"))]
    #[inline]
    pub fn string(&self) -> Result<String> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.MutableComponent.string]__")
    }
}
pub enum OptionsScreen {}
impl projected::Screen for OptionsScreen {}
impl EventScreen for OptionsScreen {
    const NAME: &'static str = stringify!(OptionsScreen);
}
#[cfg(all(rf_facade, not(rf_live = "type.OptionsScreen")))]
impl ScreenType for OptionsScreen {
    fn matches(_: &Screen<'_, '_>) -> Result<bool> {
        omitted("__rustfabric_use_v2[screen.OptionsScreen]__")
    }
}
///net.fabricmc.fabric.api.networking.v1.PacketSender
pub type PacketSender<'frame, 'local> = View<'frame, 'local, raw::PacketSender<'local>>;
#[cfg(rf_facade)]
impl<'frame, 'local> PacketSender<'frame, 'local> {
    #[cfg(not(rf_live = "method.PacketSender.disconnect"))]
    #[inline]
    pub fn disconnect(&self, arg0: &Component<'frame, 'local>) -> Result<()> {
        let _ = (arg0,);
        omitted("__rustfabric_use_v2[method.PacketSender.disconnect]__")
    }
}
pub enum PauseScreen {}
impl projected::Screen for PauseScreen {}
impl EventScreen for PauseScreen {
    const NAME: &'static str = stringify!(PauseScreen);
}
#[cfg(all(rf_facade, not(rf_live = "type.PauseScreen")))]
impl ScreenType for PauseScreen {
    fn matches(_: &Screen<'_, '_>) -> Result<bool> {
        omitted("__rustfabric_use_v2[screen.PauseScreen]__")
    }
}
///net.fabricmc.fabric.api.permission.v1.PermissionContext
pub type PermissionContext<'frame, 'local> = View<
    'frame,
    'local,
    raw::PermissionContext<'local>,
>;
#[cfg(rf_facade)]
impl<'frame, 'local> PermissionContext<'frame, 'local> {}
///net.fabricmc.fabric.api.permission.v1.PermissionNode
pub type PermissionNode<'frame, 'local> = View<
    'frame,
    'local,
    raw::PermissionNode<'local>,
>;
#[cfg(rf_facade)]
impl<'frame, 'local> PermissionNode<'frame, 'local> {}
///net.minecraft.world.entity.player.Player
pub type Player<'frame, 'local> = View<'frame, 'local, raw::Player<'local>>;
#[cfg(rf_facade)]
impl<'frame, 'local> Player<'frame, 'local> {
    #[cfg(not(rf_live = "method.Player.experience_level"))]
    #[inline]
    pub fn experience_level(&self) -> Result<i32> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.Player.experience_level]__")
    }
    #[cfg(not(rf_live = "method.Player.total_experience"))]
    #[inline]
    pub fn total_experience(&self) -> Result<i32> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.Player.total_experience]__")
    }
    #[cfg(not(rf_live = "method.Player.experience_progress"))]
    #[inline]
    pub fn experience_progress(&self) -> Result<f32> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.Player.experience_progress]__")
    }
    #[cfg(not(rf_live = "method.Player.score"))]
    #[inline]
    pub fn score(&self) -> Result<i32> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.Player.score]__")
    }
    #[cfg(not(rf_live = "method.Player.inventory"))]
    #[inline]
    pub fn inventory(&self) -> Result<Inventory<'frame, 'local>> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.Player.inventory]__")
    }
    #[cfg(not(rf_live = "method.Player.food_data"))]
    #[inline]
    pub fn food_data(&self) -> Result<FoodData<'frame, 'local>> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.Player.food_data]__")
    }
    #[cfg(not(rf_live = "method.Player.name"))]
    #[inline]
    pub fn name(&self) -> Result<Component<'frame, 'local>> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.Player.name]__")
    }
    #[cfg(not(rf_live = "method.Player.add_item"))]
    #[inline]
    pub fn add_item(&self, arg0: &ItemStack<'frame, 'local>) -> Result<bool> {
        let _ = (arg0,);
        omitted("__rustfabric_use_v2[method.Player.add_item]__")
    }
    #[cfg(not(rf_live = "method.Player.is_spectator"))]
    #[inline]
    pub fn is_spectator(&self) -> Result<bool> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.Player.is_spectator]__")
    }
    #[cfg(not(rf_live = "method.Player.is_creative"))]
    #[inline]
    pub fn is_creative(&self) -> Result<bool> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.Player.is_creative]__")
    }
    #[cfg(not(rf_live = "method.Player.absorption_amount"))]
    #[inline]
    pub fn absorption_amount(&self) -> Result<f32> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.Player.absorption_amount]__")
    }
    #[cfg(not(rf_live = "method.Player.attack_strength_scale"))]
    #[inline]
    pub fn attack_strength_scale(&self, arg0: f32) -> Result<f32> {
        let _ = (arg0,);
        omitted("__rustfabric_use_v2[method.Player.attack_strength_scale]__")
    }
    #[cfg(not(rf_live = "method.Player.health"))]
    #[inline]
    pub fn health(&self) -> Result<f32> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.Player.health]__")
    }
    #[cfg(not(rf_live = "method.Player.set_health"))]
    #[inline]
    pub fn set_health(&self, arg0: f32) -> Result<()> {
        let _ = (arg0,);
        omitted("__rustfabric_use_v2[method.Player.set_health]__")
    }
    #[cfg(not(rf_live = "method.Player.is_dead_or_dying"))]
    #[inline]
    pub fn is_dead_or_dying(&self) -> Result<bool> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.Player.is_dead_or_dying]__")
    }
    #[cfg(not(rf_live = "method.Player.is_alive"))]
    #[inline]
    pub fn is_alive(&self) -> Result<bool> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.Player.is_alive]__")
    }
    #[cfg(not(rf_live = "method.Player.armor_value"))]
    #[inline]
    pub fn armor_value(&self) -> Result<i32> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.Player.armor_value]__")
    }
    #[cfg(not(rf_live = "method.Player.max_health"))]
    #[inline]
    pub fn max_health(&self) -> Result<f32> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.Player.max_health]__")
    }
    #[cfg(not(rf_live = "method.Player.main_hand_item"))]
    #[inline]
    pub fn main_hand_item(&self) -> Result<ItemStack<'frame, 'local>> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.Player.main_hand_item]__")
    }
    #[cfg(not(rf_live = "method.Player.offhand_item"))]
    #[inline]
    pub fn offhand_item(&self) -> Result<ItemStack<'frame, 'local>> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.Player.offhand_item]__")
    }
    #[cfg(not(rf_live = "method.Player.item_in_hand"))]
    #[inline]
    pub fn item_in_hand(
        &self,
        arg0: InteractionHand,
    ) -> Result<ItemStack<'frame, 'local>> {
        let _ = (arg0,);
        omitted("__rustfabric_use_v2[method.Player.item_in_hand]__")
    }
    #[cfg(not(rf_live = "method.Player.item_by_slot"))]
    #[inline]
    pub fn item_by_slot(
        &self,
        arg0: &EquipmentSlot<'frame, 'local>,
    ) -> Result<ItemStack<'frame, 'local>> {
        let _ = (arg0,);
        omitted("__rustfabric_use_v2[method.Player.item_by_slot]__")
    }
    #[cfg(not(rf_live = "method.Player.is_using_item"))]
    #[inline]
    pub fn is_using_item(&self) -> Result<bool> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.Player.is_using_item]__")
    }
    #[cfg(not(rf_live = "method.Player.use_item"))]
    #[inline]
    pub fn use_item(&self) -> Result<ItemStack<'frame, 'local>> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.Player.use_item]__")
    }
    #[cfg(not(rf_live = "method.Player.is_sleeping"))]
    #[inline]
    pub fn is_sleeping(&self) -> Result<bool> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.Player.is_sleeping]__")
    }
    #[cfg(not(rf_live = "method.Player.id"))]
    #[inline]
    pub fn id(&self) -> Result<i32> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.Player.id]__")
    }
    #[cfg(not(rf_live = "method.Player.on_ground"))]
    #[inline]
    pub fn on_ground(&self) -> Result<bool> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.Player.on_ground]__")
    }
    #[cfg(not(rf_live = "method.Player.is_in_water"))]
    #[inline]
    pub fn is_in_water(&self) -> Result<bool> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.Player.is_in_water]__")
    }
    #[cfg(not(rf_live = "method.Player.x_rot_with_float"))]
    #[inline]
    pub fn x_rot_with_float(&self, arg0: f32) -> Result<f32> {
        let _ = (arg0,);
        omitted("__rustfabric_use_v2[method.Player.x_rot_with_float]__")
    }
    #[cfg(not(rf_live = "method.Player.y_rot_with_float"))]
    #[inline]
    pub fn y_rot_with_float(&self, arg0: f32) -> Result<f32> {
        let _ = (arg0,);
        omitted("__rustfabric_use_v2[method.Player.y_rot_with_float]__")
    }
    #[cfg(not(rf_live = "method.Player.is_on_fire"))]
    #[inline]
    pub fn is_on_fire(&self) -> Result<bool> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.Player.is_on_fire]__")
    }
    #[cfg(not(rf_live = "method.Player.is_passenger"))]
    #[inline]
    pub fn is_passenger(&self) -> Result<bool> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.Player.is_passenger]__")
    }
    #[cfg(not(rf_live = "method.Player.is_vehicle"))]
    #[inline]
    pub fn is_vehicle(&self) -> Result<bool> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.Player.is_vehicle]__")
    }
    #[cfg(not(rf_live = "method.Player.is_shift_key_down"))]
    #[inline]
    pub fn is_shift_key_down(&self) -> Result<bool> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.Player.is_shift_key_down]__")
    }
    #[cfg(not(rf_live = "method.Player.is_crouching"))]
    #[inline]
    pub fn is_crouching(&self) -> Result<bool> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.Player.is_crouching]__")
    }
    #[cfg(not(rf_live = "method.Player.is_sprinting"))]
    #[inline]
    pub fn is_sprinting(&self) -> Result<bool> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.Player.is_sprinting]__")
    }
    #[cfg(not(rf_live = "method.Player.is_invisible"))]
    #[inline]
    pub fn is_invisible(&self) -> Result<bool> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.Player.is_invisible]__")
    }
    #[cfg(not(rf_live = "method.Player.max_air_supply"))]
    #[inline]
    pub fn max_air_supply(&self) -> Result<i32> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.Player.max_air_supply]__")
    }
    #[cfg(not(rf_live = "method.Player.air_supply"))]
    #[inline]
    pub fn air_supply(&self) -> Result<i32> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.Player.air_supply]__")
    }
    #[cfg(not(rf_live = "method.Player.custom_name"))]
    #[inline]
    pub fn custom_name(&self) -> Result<Option<Component<'frame, 'local>>> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.Player.custom_name]__")
    }
    #[cfg(not(rf_live = "method.Player.has_custom_name"))]
    #[inline]
    pub fn has_custom_name(&self) -> Result<bool> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.Player.has_custom_name]__")
    }
    #[cfg(not(rf_live = "method.Player.eye_height_with_pose"))]
    #[inline]
    pub fn eye_height_with_pose(&self, arg0: Pose) -> Result<f32> {
        let _ = (arg0,);
        omitted("__rustfabric_use_v2[method.Player.eye_height_with_pose]__")
    }
    #[cfg(not(rf_live = "method.Player.eye_height"))]
    #[inline]
    pub fn eye_height(&self) -> Result<f32> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.Player.eye_height]__")
    }
    #[cfg(not(rf_live = "method.Player.vehicle"))]
    #[inline]
    pub fn vehicle(&self) -> Result<Option<Entity<'frame, 'local>>> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.Player.vehicle]__")
    }
    #[cfg(not(rf_live = "method.Player.bb_width"))]
    #[inline]
    pub fn bb_width(&self) -> Result<f32> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.Player.bb_width]__")
    }
    #[cfg(not(rf_live = "method.Player.bb_height"))]
    #[inline]
    pub fn bb_height(&self) -> Result<f32> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.Player.bb_height]__")
    }
    #[cfg(not(rf_live = "method.Player.position"))]
    #[inline]
    pub fn position(&self) -> Result<Vec3<'frame, 'local>> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.Player.position]__")
    }
    #[cfg(not(rf_live = "method.Player.block_position"))]
    #[inline]
    pub fn block_position(&self) -> Result<BlockPos<'frame, 'local>> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.Player.block_position]__")
    }
    #[cfg(not(rf_live = "method.Player.delta_movement"))]
    #[inline]
    pub fn delta_movement(&self) -> Result<Vec3<'frame, 'local>> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.Player.delta_movement]__")
    }
    #[cfg(not(rf_live = "method.Player.block_x"))]
    #[inline]
    pub fn block_x(&self) -> Result<i32> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.Player.block_x]__")
    }
    #[cfg(not(rf_live = "method.Player.x"))]
    #[inline]
    pub fn x(&self) -> Result<f64> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.Player.x]__")
    }
    #[cfg(not(rf_live = "method.Player.x_with_double"))]
    #[inline]
    pub fn x_with_double(&self, arg0: f64) -> Result<f64> {
        let _ = (arg0,);
        omitted("__rustfabric_use_v2[method.Player.x_with_double]__")
    }
    #[cfg(not(rf_live = "method.Player.block_y"))]
    #[inline]
    pub fn block_y(&self) -> Result<i32> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.Player.block_y]__")
    }
    #[cfg(not(rf_live = "method.Player.y"))]
    #[inline]
    pub fn y(&self) -> Result<f64> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.Player.y]__")
    }
    #[cfg(not(rf_live = "method.Player.y_with_double"))]
    #[inline]
    pub fn y_with_double(&self, arg0: f64) -> Result<f64> {
        let _ = (arg0,);
        omitted("__rustfabric_use_v2[method.Player.y_with_double]__")
    }
    #[cfg(not(rf_live = "method.Player.block_z"))]
    #[inline]
    pub fn block_z(&self) -> Result<i32> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.Player.block_z]__")
    }
    #[cfg(not(rf_live = "method.Player.z"))]
    #[inline]
    pub fn z(&self) -> Result<f64> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.Player.z]__")
    }
    #[cfg(not(rf_live = "method.Player.z_with_double"))]
    #[inline]
    pub fn z_with_double(&self, arg0: f64) -> Result<f64> {
        let _ = (arg0,);
        omitted("__rustfabric_use_v2[method.Player.z_with_double]__")
    }
    #[cfg(not(rf_live = "method.Player.y_rot"))]
    #[inline]
    pub fn y_rot(&self) -> Result<f32> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.Player.y_rot]__")
    }
    #[cfg(not(rf_live = "method.Player.x_rot"))]
    #[inline]
    pub fn x_rot(&self) -> Result<f32> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.Player.x_rot]__")
    }
    #[cfg(not(rf_live = "method.Player.is_removed"))]
    #[inline]
    pub fn is_removed(&self) -> Result<bool> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.Player.is_removed]__")
    }
}
///net.minecraft.network.chat.PlayerChatMessage
pub type PlayerChatMessage<'frame, 'local> = View<
    'frame,
    'local,
    raw::PlayerChatMessage<'local>,
>;
#[cfg(rf_facade)]
impl<'frame, 'local> PlayerChatMessage<'frame, 'local> {
    #[cfg(not(rf_live = "method.PlayerChatMessage.signed_content"))]
    #[inline]
    pub fn signed_content(&self) -> Result<String> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.PlayerChatMessage.signed_content]__")
    }
    #[cfg(not(rf_live = "method.PlayerChatMessage.decorated_content"))]
    #[inline]
    pub fn decorated_content(&self) -> Result<Component<'frame, 'local>> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.PlayerChatMessage.decorated_content]__")
    }
    #[cfg(not(rf_live = "method.PlayerChatMessage.salt"))]
    #[inline]
    pub fn salt(&self) -> Result<i64> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.PlayerChatMessage.salt]__")
    }
    #[cfg(not(rf_live = "method.PlayerChatMessage.is_system"))]
    #[inline]
    pub fn is_system(&self) -> Result<bool> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.PlayerChatMessage.is_system]__")
    }
    #[cfg(not(rf_live = "method.PlayerChatMessage.has_signature"))]
    #[inline]
    pub fn has_signature(&self) -> Result<bool> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.PlayerChatMessage.has_signature]__")
    }
    #[cfg(not(rf_live = "method.PlayerChatMessage.is_fully_filtered"))]
    #[inline]
    pub fn is_fully_filtered(&self) -> Result<bool> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.PlayerChatMessage.is_fully_filtered]__")
    }
}
///net.minecraft.server.players.PlayerList
pub type PlayerList<'frame, 'local> = View<'frame, 'local, raw::PlayerList<'local>>;
#[cfg(rf_facade)]
impl<'frame, 'local> PlayerList<'frame, 'local> {
    #[cfg(not(rf_live = "method.PlayerList.player_by_name"))]
    #[inline]
    pub fn player_by_name(
        &self,
        arg0: &str,
    ) -> Result<Option<ServerPlayer<'frame, 'local>>> {
        let _ = (arg0,);
        omitted("__rustfabric_use_v2[method.PlayerList.player_by_name]__")
    }
    #[cfg(not(rf_live = "method.PlayerList.max_players"))]
    #[inline]
    pub fn max_players(&self) -> Result<i32> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.PlayerList.max_players]__")
    }
    #[cfg(not(rf_live = "method.PlayerList.view_distance"))]
    #[inline]
    pub fn view_distance(&self) -> Result<i32> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.PlayerList.view_distance]__")
    }
    #[cfg(not(rf_live = "method.PlayerList.simulation_distance"))]
    #[inline]
    pub fn simulation_distance(&self) -> Result<i32> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.PlayerList.simulation_distance]__")
    }
    #[cfg(not(rf_live = "method.PlayerList.players"))]
    #[inline]
    pub fn players(&self) -> Result<Vec<ServerPlayer<'frame, 'local>>> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.PlayerList.players]__")
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Pose {
    Standing,
    FallFlying,
    Sleeping,
    Swimming,
    SpinAttack,
    Crouching,
    LongJumping,
    Dying,
    Croaking,
    UsingTongue,
    Sitting,
    Roaring,
    Sniffing,
    Emerging,
    Digging,
    Sliding,
    Shooting,
    Inhaling,
    Unknown(i32),
}
impl Pose {
    pub const fn from_ordinal(index: i32) -> Self {
        match index {
            0i32 => Self::Standing,
            1i32 => Self::FallFlying,
            2i32 => Self::Sleeping,
            3i32 => Self::Swimming,
            4i32 => Self::SpinAttack,
            5i32 => Self::Crouching,
            6i32 => Self::LongJumping,
            7i32 => Self::Dying,
            8i32 => Self::Croaking,
            9i32 => Self::UsingTongue,
            10i32 => Self::Sitting,
            11i32 => Self::Roaring,
            12i32 => Self::Sniffing,
            13i32 => Self::Emerging,
            14i32 => Self::Digging,
            15i32 => Self::Sliding,
            16i32 => Self::Shooting,
            17i32 => Self::Inhaling,
            other => Self::Unknown(other),
        }
    }
    pub const fn ordinal(self) -> i32 {
        match self {
            Self::Standing => 0i32,
            Self::FallFlying => 1i32,
            Self::Sleeping => 2i32,
            Self::Swimming => 3i32,
            Self::SpinAttack => 4i32,
            Self::Crouching => 5i32,
            Self::LongJumping => 6i32,
            Self::Dying => 7i32,
            Self::Croaking => 8i32,
            Self::UsingTongue => 9i32,
            Self::Sitting => 10i32,
            Self::Roaring => 11i32,
            Self::Sniffing => 12i32,
            Self::Emerging => 13i32,
            Self::Digging => 14i32,
            Self::Sliding => 15i32,
            Self::Shooting => 16i32,
            Self::Inhaling => 17i32,
            Self::Unknown(index) => index,
        }
    }
    pub const fn java_name(self) -> Option<&'static str> {
        match self {
            Self::Standing => Some("STANDING"),
            Self::FallFlying => Some("FALL_FLYING"),
            Self::Sleeping => Some("SLEEPING"),
            Self::Swimming => Some("SWIMMING"),
            Self::SpinAttack => Some("SPIN_ATTACK"),
            Self::Crouching => Some("CROUCHING"),
            Self::LongJumping => Some("LONG_JUMPING"),
            Self::Dying => Some("DYING"),
            Self::Croaking => Some("CROAKING"),
            Self::UsingTongue => Some("USING_TONGUE"),
            Self::Sitting => Some("SITTING"),
            Self::Roaring => Some("ROARING"),
            Self::Sniffing => Some("SNIFFING"),
            Self::Emerging => Some("EMERGING"),
            Self::Digging => Some("DIGGING"),
            Self::Sliding => Some("SLIDING"),
            Self::Shooting => Some("SHOOTING"),
            Self::Inhaling => Some("INHALING"),
            Self::Unknown(_) => None,
        }
    }
}
///net.minecraft.core.RegistryAccess
pub type RegistryAccess<'frame, 'local> = View<
    'frame,
    'local,
    raw::RegistryAccess<'local>,
>;
#[cfg(rf_facade)]
impl<'frame, 'local> RegistryAccess<'frame, 'local> {}
///net.fabricmc.fabric.api.client.rendering.v1.LivingEntityRenderLayerRegistrationCallback$RegistrationHelper
pub type RenderLayerRegistration<'frame, 'local> = View<
    'frame,
    'local,
    raw::RenderLayerRegistration<'local>,
>;
#[cfg(rf_facade)]
impl<'frame, 'local> RenderLayerRegistration<'frame, 'local> {}
///net.minecraft.resources.ResourceKey
pub type ResourceKey<'frame, 'local> = View<'frame, 'local, raw::ResourceKey<'local>>;
#[cfg(rf_facade)]
impl<'frame, 'local> ResourceKey<'frame, 'local> {
    #[cfg(not(rf_live = "method.ResourceKey.identifier"))]
    #[inline]
    pub fn identifier(&self) -> Result<Identifier<'frame, 'local>> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.ResourceKey.identifier]__")
    }
    #[cfg(not(rf_live = "method.ResourceKey.registry"))]
    #[inline]
    pub fn registry(&self) -> Result<Identifier<'frame, 'local>> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.ResourceKey.registry]__")
    }
}
///net.minecraft.server.packs.resources.ResourceManager
pub type ResourceManager<'frame, 'local> = View<
    'frame,
    'local,
    raw::ResourceManager<'local>,
>;
#[cfg(rf_facade)]
impl<'frame, 'local> ResourceManager<'frame, 'local> {}
///net.fabricmc.fabric.api.item.v1.ResourceSource
pub type ResourceSource<'frame, 'local> = View<
    'frame,
    'local,
    raw::ResourceSource<'local>,
>;
#[cfg(rf_facade)]
impl<'frame, 'local> ResourceSource<'frame, 'local> {
    #[cfg(not(rf_live = "method.ResourceSource.is_built_in"))]
    #[inline]
    pub fn is_built_in(&self) -> Result<bool> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.ResourceSource.is_built_in]__")
    }
}
///net.minecraft.client.gui.screens.Screen
pub type Screen<'frame, 'local> = View<'frame, 'local, raw::Screen<'local>>;
#[cfg(rf_facade)]
impl<'frame, 'local> Screen<'frame, 'local> {
    #[cfg(not(rf_live = "method.Screen.width"))]
    #[inline]
    pub fn width(&self) -> Result<i32> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.Screen.width]__")
    }
    #[cfg(not(rf_live = "method.Screen.height"))]
    #[inline]
    pub fn height(&self) -> Result<i32> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.Screen.height]__")
    }
    #[cfg(not(rf_live = "method.Screen.title"))]
    #[inline]
    pub fn title(&self) -> Result<Component<'frame, 'local>> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.Screen.title]__")
    }
}
///com.mojang.brigadier.CommandDispatcher
pub type ServerCommandDispatcher<'frame, 'local> = View<
    'frame,
    'local,
    raw::ServerCommandDispatcher<'local>,
>;
#[cfg(rf_facade)]
impl<'frame, 'local> ServerCommandDispatcher<'frame, 'local> {}
///net.minecraft.server.network.ServerConfigurationPacketListenerImpl
pub type ServerConfigurationPacketListenerImpl<'frame, 'local> = View<
    'frame,
    'local,
    raw::ServerConfigurationPacketListenerImpl<'local>,
>;
#[cfg(rf_facade)]
impl<'frame, 'local> ServerConfigurationPacketListenerImpl<'frame, 'local> {
    #[cfg(
        not(
            rf_live = "method.ServerConfigurationPacketListenerImpl.is_accepting_messages"
        )
    )]
    #[inline]
    pub fn is_accepting_messages(&self) -> Result<bool> {
        let _ = ();
        omitted(
            "__rustfabric_use_v2[method.ServerConfigurationPacketListenerImpl.is_accepting_messages]__",
        )
    }
}
///net.minecraft.server.network.ServerGamePacketListenerImpl
pub type ServerGamePacketListenerImpl<'frame, 'local> = View<
    'frame,
    'local,
    raw::ServerGamePacketListenerImpl<'local>,
>;
#[cfg(rf_facade)]
impl<'frame, 'local> ServerGamePacketListenerImpl<'frame, 'local> {
    #[cfg(not(rf_live = "method.ServerGamePacketListenerImpl.is_accepting_messages"))]
    #[inline]
    pub fn is_accepting_messages(&self) -> Result<bool> {
        let _ = ();
        omitted(
            "__rustfabric_use_v2[method.ServerGamePacketListenerImpl.is_accepting_messages]__",
        )
    }
    #[cfg(not(rf_live = "method.ServerGamePacketListenerImpl.player"))]
    #[inline]
    pub fn player(&self) -> Result<ServerPlayer<'frame, 'local>> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.ServerGamePacketListenerImpl.player]__")
    }
    #[cfg(not(rf_live = "method.ServerGamePacketListenerImpl.has_client_loaded"))]
    #[inline]
    pub fn has_client_loaded(&self) -> Result<bool> {
        let _ = ();
        omitted(
            "__rustfabric_use_v2[method.ServerGamePacketListenerImpl.has_client_loaded]__",
        )
    }
}
///net.minecraft.server.level.ServerLevel
pub type ServerLevel<'frame, 'local> = View<'frame, 'local, raw::ServerLevel<'local>>;
#[cfg(rf_facade)]
impl<'frame, 'local> ServerLevel<'frame, 'local> {
    #[cfg(not(rf_live = "method.ServerLevel.is_handling_tick"))]
    #[inline]
    pub fn is_handling_tick(&self) -> Result<bool> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.ServerLevel.is_handling_tick]__")
    }
    #[cfg(not(rf_live = "method.ServerLevel.random_player"))]
    #[inline]
    pub fn random_player(&self) -> Result<Option<ServerPlayer<'frame, 'local>>> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.ServerLevel.random_player]__")
    }
    #[cfg(not(rf_live = "method.ServerLevel.logical_height"))]
    #[inline]
    pub fn logical_height(&self) -> Result<i32> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.ServerLevel.logical_height]__")
    }
    #[cfg(not(rf_live = "method.ServerLevel.server"))]
    #[inline]
    pub fn server(&self) -> Result<MinecraftServer<'frame, 'local>> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.ServerLevel.server]__")
    }
    #[cfg(not(rf_live = "method.ServerLevel.players"))]
    #[inline]
    pub fn players(&self) -> Result<Vec<ServerPlayer<'frame, 'local>>> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.ServerLevel.players]__")
    }
    #[cfg(not(rf_live = "method.ServerLevel.is_flat"))]
    #[inline]
    pub fn is_flat(&self) -> Result<bool> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.ServerLevel.is_flat]__")
    }
    #[cfg(not(rf_live = "method.ServerLevel.seed"))]
    #[inline]
    pub fn seed(&self) -> Result<i64> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.ServerLevel.seed]__")
    }
    #[cfg(not(rf_live = "method.ServerLevel.sea_level"))]
    #[inline]
    pub fn sea_level(&self) -> Result<i32> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.ServerLevel.sea_level]__")
    }
    #[cfg(not(rf_live = "method.ServerLevel.is_client_side"))]
    #[inline]
    pub fn is_client_side(&self) -> Result<bool> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.ServerLevel.is_client_side]__")
    }
    #[cfg(not(rf_live = "method.ServerLevel.block_state"))]
    #[inline]
    pub fn block_state(
        &self,
        arg0: &BlockPos<'frame, 'local>,
    ) -> Result<BlockState<'frame, 'local>> {
        let _ = (arg0,);
        omitted("__rustfabric_use_v2[method.ServerLevel.block_state]__")
    }
    #[cfg(not(rf_live = "method.ServerLevel.is_bright_outside"))]
    #[inline]
    pub fn is_bright_outside(&self) -> Result<bool> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.ServerLevel.is_bright_outside]__")
    }
    #[cfg(not(rf_live = "method.ServerLevel.is_dark_outside"))]
    #[inline]
    pub fn is_dark_outside(&self) -> Result<bool> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.ServerLevel.is_dark_outside]__")
    }
    #[cfg(not(rf_live = "method.ServerLevel.block_entity"))]
    #[inline]
    pub fn block_entity(
        &self,
        arg0: &BlockPos<'frame, 'local>,
    ) -> Result<Option<BlockEntity<'frame, 'local>>> {
        let _ = (arg0,);
        omitted("__rustfabric_use_v2[method.ServerLevel.block_entity]__")
    }
    #[cfg(not(rf_live = "method.ServerLevel.level_data"))]
    #[inline]
    pub fn level_data(&self) -> Result<LevelData<'frame, 'local>> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.ServerLevel.level_data]__")
    }
    #[cfg(not(rf_live = "method.ServerLevel.is_thundering"))]
    #[inline]
    pub fn is_thundering(&self) -> Result<bool> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.ServerLevel.is_thundering]__")
    }
    #[cfg(not(rf_live = "method.ServerLevel.is_raining"))]
    #[inline]
    pub fn is_raining(&self) -> Result<bool> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.ServerLevel.is_raining]__")
    }
    #[cfg(not(rf_live = "method.ServerLevel.sky_darken"))]
    #[inline]
    pub fn sky_darken(&self) -> Result<i32> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.ServerLevel.sky_darken]__")
    }
    #[cfg(not(rf_live = "method.ServerLevel.is_empty_block"))]
    #[inline]
    pub fn is_empty_block(&self, arg0: &BlockPos<'frame, 'local>) -> Result<bool> {
        let _ = (arg0,);
        omitted("__rustfabric_use_v2[method.ServerLevel.is_empty_block]__")
    }
}
///net.minecraft.server.network.ServerLoginPacketListenerImpl
pub type ServerLoginPacketListenerImpl<'frame, 'local> = View<
    'frame,
    'local,
    raw::ServerLoginPacketListenerImpl<'local>,
>;
#[cfg(rf_facade)]
impl<'frame, 'local> ServerLoginPacketListenerImpl<'frame, 'local> {
    #[cfg(not(rf_live = "method.ServerLoginPacketListenerImpl.is_accepting_messages"))]
    #[inline]
    pub fn is_accepting_messages(&self) -> Result<bool> {
        let _ = ();
        omitted(
            "__rustfabric_use_v2[method.ServerLoginPacketListenerImpl.is_accepting_messages]__",
        )
    }
}
///net.minecraft.server.level.ServerPlayer
pub type ServerPlayer<'frame, 'local> = View<'frame, 'local, raw::ServerPlayer<'local>>;
#[cfg(rf_facade)]
impl<'frame, 'local> ServerPlayer<'frame, 'local> {
    #[cfg(not(rf_live = "method.ServerPlayer.ip_address"))]
    #[inline]
    pub fn ip_address(&self) -> Result<String> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.ServerPlayer.ip_address]__")
    }
    #[cfg(not(rf_live = "method.ServerPlayer.experience_level"))]
    #[inline]
    pub fn experience_level(&self) -> Result<i32> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.ServerPlayer.experience_level]__")
    }
    #[cfg(not(rf_live = "method.ServerPlayer.total_experience"))]
    #[inline]
    pub fn total_experience(&self) -> Result<i32> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.ServerPlayer.total_experience]__")
    }
    #[cfg(not(rf_live = "method.ServerPlayer.experience_progress"))]
    #[inline]
    pub fn experience_progress(&self) -> Result<f32> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.ServerPlayer.experience_progress]__")
    }
    #[cfg(not(rf_live = "method.ServerPlayer.score"))]
    #[inline]
    pub fn score(&self) -> Result<i32> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.ServerPlayer.score]__")
    }
    #[cfg(not(rf_live = "method.ServerPlayer.inventory"))]
    #[inline]
    pub fn inventory(&self) -> Result<Inventory<'frame, 'local>> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.ServerPlayer.inventory]__")
    }
    #[cfg(not(rf_live = "method.ServerPlayer.food_data"))]
    #[inline]
    pub fn food_data(&self) -> Result<FoodData<'frame, 'local>> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.ServerPlayer.food_data]__")
    }
    #[cfg(not(rf_live = "method.ServerPlayer.name"))]
    #[inline]
    pub fn name(&self) -> Result<Component<'frame, 'local>> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.ServerPlayer.name]__")
    }
    #[cfg(not(rf_live = "method.ServerPlayer.is_spectator"))]
    #[inline]
    pub fn is_spectator(&self) -> Result<bool> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.ServerPlayer.is_spectator]__")
    }
    #[cfg(not(rf_live = "method.ServerPlayer.is_creative"))]
    #[inline]
    pub fn is_creative(&self) -> Result<bool> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.ServerPlayer.is_creative]__")
    }
    #[cfg(not(rf_live = "method.ServerPlayer.absorption_amount"))]
    #[inline]
    pub fn absorption_amount(&self) -> Result<f32> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.ServerPlayer.absorption_amount]__")
    }
    #[cfg(not(rf_live = "method.ServerPlayer.attack_strength_scale"))]
    #[inline]
    pub fn attack_strength_scale(&self, arg0: f32) -> Result<f32> {
        let _ = (arg0,);
        omitted("__rustfabric_use_v2[method.ServerPlayer.attack_strength_scale]__")
    }
    #[cfg(not(rf_live = "method.ServerPlayer.block_interaction_range"))]
    #[inline]
    pub fn block_interaction_range(&self) -> Result<f64> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.ServerPlayer.block_interaction_range]__")
    }
    #[cfg(not(rf_live = "method.ServerPlayer.entity_interaction_range"))]
    #[inline]
    pub fn entity_interaction_range(&self) -> Result<f64> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.ServerPlayer.entity_interaction_range]__")
    }
    #[cfg(not(rf_live = "method.ServerPlayer.health"))]
    #[inline]
    pub fn health(&self) -> Result<f32> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.ServerPlayer.health]__")
    }
    #[cfg(not(rf_live = "method.ServerPlayer.set_health"))]
    #[inline]
    pub fn set_health(&self, arg0: f32) -> Result<()> {
        let _ = (arg0,);
        omitted("__rustfabric_use_v2[method.ServerPlayer.set_health]__")
    }
    #[cfg(not(rf_live = "method.ServerPlayer.is_dead_or_dying"))]
    #[inline]
    pub fn is_dead_or_dying(&self) -> Result<bool> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.ServerPlayer.is_dead_or_dying]__")
    }
    #[cfg(not(rf_live = "method.ServerPlayer.is_alive"))]
    #[inline]
    pub fn is_alive(&self) -> Result<bool> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.ServerPlayer.is_alive]__")
    }
    #[cfg(not(rf_live = "method.ServerPlayer.armor_value"))]
    #[inline]
    pub fn armor_value(&self) -> Result<i32> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.ServerPlayer.armor_value]__")
    }
    #[cfg(not(rf_live = "method.ServerPlayer.max_health"))]
    #[inline]
    pub fn max_health(&self) -> Result<f32> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.ServerPlayer.max_health]__")
    }
    #[cfg(not(rf_live = "method.ServerPlayer.main_hand_item"))]
    #[inline]
    pub fn main_hand_item(&self) -> Result<ItemStack<'frame, 'local>> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.ServerPlayer.main_hand_item]__")
    }
    #[cfg(not(rf_live = "method.ServerPlayer.offhand_item"))]
    #[inline]
    pub fn offhand_item(&self) -> Result<ItemStack<'frame, 'local>> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.ServerPlayer.offhand_item]__")
    }
    #[cfg(not(rf_live = "method.ServerPlayer.item_in_hand"))]
    #[inline]
    pub fn item_in_hand(
        &self,
        arg0: InteractionHand,
    ) -> Result<ItemStack<'frame, 'local>> {
        let _ = (arg0,);
        omitted("__rustfabric_use_v2[method.ServerPlayer.item_in_hand]__")
    }
    #[cfg(not(rf_live = "method.ServerPlayer.item_by_slot"))]
    #[inline]
    pub fn item_by_slot(
        &self,
        arg0: &EquipmentSlot<'frame, 'local>,
    ) -> Result<ItemStack<'frame, 'local>> {
        let _ = (arg0,);
        omitted("__rustfabric_use_v2[method.ServerPlayer.item_by_slot]__")
    }
    #[cfg(not(rf_live = "method.ServerPlayer.is_using_item"))]
    #[inline]
    pub fn is_using_item(&self) -> Result<bool> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.ServerPlayer.is_using_item]__")
    }
    #[cfg(not(rf_live = "method.ServerPlayer.use_item"))]
    #[inline]
    pub fn use_item(&self) -> Result<ItemStack<'frame, 'local>> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.ServerPlayer.use_item]__")
    }
    #[cfg(not(rf_live = "method.ServerPlayer.is_sleeping"))]
    #[inline]
    pub fn is_sleeping(&self) -> Result<bool> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.ServerPlayer.is_sleeping]__")
    }
    #[cfg(not(rf_live = "method.ServerPlayer.id"))]
    #[inline]
    pub fn id(&self) -> Result<i32> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.ServerPlayer.id]__")
    }
    #[cfg(not(rf_live = "method.ServerPlayer.on_ground"))]
    #[inline]
    pub fn on_ground(&self) -> Result<bool> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.ServerPlayer.on_ground]__")
    }
    #[cfg(not(rf_live = "method.ServerPlayer.is_in_water"))]
    #[inline]
    pub fn is_in_water(&self) -> Result<bool> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.ServerPlayer.is_in_water]__")
    }
    #[cfg(not(rf_live = "method.ServerPlayer.x_rot_with_float"))]
    #[inline]
    pub fn x_rot_with_float(&self, arg0: f32) -> Result<f32> {
        let _ = (arg0,);
        omitted("__rustfabric_use_v2[method.ServerPlayer.x_rot_with_float]__")
    }
    #[cfg(not(rf_live = "method.ServerPlayer.y_rot_with_float"))]
    #[inline]
    pub fn y_rot_with_float(&self, arg0: f32) -> Result<f32> {
        let _ = (arg0,);
        omitted("__rustfabric_use_v2[method.ServerPlayer.y_rot_with_float]__")
    }
    #[cfg(not(rf_live = "method.ServerPlayer.is_on_fire"))]
    #[inline]
    pub fn is_on_fire(&self) -> Result<bool> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.ServerPlayer.is_on_fire]__")
    }
    #[cfg(not(rf_live = "method.ServerPlayer.is_passenger"))]
    #[inline]
    pub fn is_passenger(&self) -> Result<bool> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.ServerPlayer.is_passenger]__")
    }
    #[cfg(not(rf_live = "method.ServerPlayer.is_vehicle"))]
    #[inline]
    pub fn is_vehicle(&self) -> Result<bool> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.ServerPlayer.is_vehicle]__")
    }
    #[cfg(not(rf_live = "method.ServerPlayer.is_shift_key_down"))]
    #[inline]
    pub fn is_shift_key_down(&self) -> Result<bool> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.ServerPlayer.is_shift_key_down]__")
    }
    #[cfg(not(rf_live = "method.ServerPlayer.is_crouching"))]
    #[inline]
    pub fn is_crouching(&self) -> Result<bool> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.ServerPlayer.is_crouching]__")
    }
    #[cfg(not(rf_live = "method.ServerPlayer.is_sprinting"))]
    #[inline]
    pub fn is_sprinting(&self) -> Result<bool> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.ServerPlayer.is_sprinting]__")
    }
    #[cfg(not(rf_live = "method.ServerPlayer.is_invisible"))]
    #[inline]
    pub fn is_invisible(&self) -> Result<bool> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.ServerPlayer.is_invisible]__")
    }
    #[cfg(not(rf_live = "method.ServerPlayer.max_air_supply"))]
    #[inline]
    pub fn max_air_supply(&self) -> Result<i32> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.ServerPlayer.max_air_supply]__")
    }
    #[cfg(not(rf_live = "method.ServerPlayer.air_supply"))]
    #[inline]
    pub fn air_supply(&self) -> Result<i32> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.ServerPlayer.air_supply]__")
    }
    #[cfg(not(rf_live = "method.ServerPlayer.custom_name"))]
    #[inline]
    pub fn custom_name(&self) -> Result<Option<Component<'frame, 'local>>> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.ServerPlayer.custom_name]__")
    }
    #[cfg(not(rf_live = "method.ServerPlayer.has_custom_name"))]
    #[inline]
    pub fn has_custom_name(&self) -> Result<bool> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.ServerPlayer.has_custom_name]__")
    }
    #[cfg(not(rf_live = "method.ServerPlayer.eye_height_with_pose"))]
    #[inline]
    pub fn eye_height_with_pose(&self, arg0: Pose) -> Result<f32> {
        let _ = (arg0,);
        omitted("__rustfabric_use_v2[method.ServerPlayer.eye_height_with_pose]__")
    }
    #[cfg(not(rf_live = "method.ServerPlayer.eye_height"))]
    #[inline]
    pub fn eye_height(&self) -> Result<f32> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.ServerPlayer.eye_height]__")
    }
    #[cfg(not(rf_live = "method.ServerPlayer.vehicle"))]
    #[inline]
    pub fn vehicle(&self) -> Result<Option<Entity<'frame, 'local>>> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.ServerPlayer.vehicle]__")
    }
    #[cfg(not(rf_live = "method.ServerPlayer.bb_width"))]
    #[inline]
    pub fn bb_width(&self) -> Result<f32> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.ServerPlayer.bb_width]__")
    }
    #[cfg(not(rf_live = "method.ServerPlayer.bb_height"))]
    #[inline]
    pub fn bb_height(&self) -> Result<f32> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.ServerPlayer.bb_height]__")
    }
    #[cfg(not(rf_live = "method.ServerPlayer.position"))]
    #[inline]
    pub fn position(&self) -> Result<Vec3<'frame, 'local>> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.ServerPlayer.position]__")
    }
    #[cfg(not(rf_live = "method.ServerPlayer.block_position"))]
    #[inline]
    pub fn block_position(&self) -> Result<BlockPos<'frame, 'local>> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.ServerPlayer.block_position]__")
    }
    #[cfg(not(rf_live = "method.ServerPlayer.delta_movement"))]
    #[inline]
    pub fn delta_movement(&self) -> Result<Vec3<'frame, 'local>> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.ServerPlayer.delta_movement]__")
    }
    #[cfg(not(rf_live = "method.ServerPlayer.block_x"))]
    #[inline]
    pub fn block_x(&self) -> Result<i32> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.ServerPlayer.block_x]__")
    }
    #[cfg(not(rf_live = "method.ServerPlayer.x"))]
    #[inline]
    pub fn x(&self) -> Result<f64> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.ServerPlayer.x]__")
    }
    #[cfg(not(rf_live = "method.ServerPlayer.x_with_double"))]
    #[inline]
    pub fn x_with_double(&self, arg0: f64) -> Result<f64> {
        let _ = (arg0,);
        omitted("__rustfabric_use_v2[method.ServerPlayer.x_with_double]__")
    }
    #[cfg(not(rf_live = "method.ServerPlayer.block_y"))]
    #[inline]
    pub fn block_y(&self) -> Result<i32> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.ServerPlayer.block_y]__")
    }
    #[cfg(not(rf_live = "method.ServerPlayer.y"))]
    #[inline]
    pub fn y(&self) -> Result<f64> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.ServerPlayer.y]__")
    }
    #[cfg(not(rf_live = "method.ServerPlayer.y_with_double"))]
    #[inline]
    pub fn y_with_double(&self, arg0: f64) -> Result<f64> {
        let _ = (arg0,);
        omitted("__rustfabric_use_v2[method.ServerPlayer.y_with_double]__")
    }
    #[cfg(not(rf_live = "method.ServerPlayer.block_z"))]
    #[inline]
    pub fn block_z(&self) -> Result<i32> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.ServerPlayer.block_z]__")
    }
    #[cfg(not(rf_live = "method.ServerPlayer.z"))]
    #[inline]
    pub fn z(&self) -> Result<f64> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.ServerPlayer.z]__")
    }
    #[cfg(not(rf_live = "method.ServerPlayer.z_with_double"))]
    #[inline]
    pub fn z_with_double(&self, arg0: f64) -> Result<f64> {
        let _ = (arg0,);
        omitted("__rustfabric_use_v2[method.ServerPlayer.z_with_double]__")
    }
    #[cfg(not(rf_live = "method.ServerPlayer.y_rot"))]
    #[inline]
    pub fn y_rot(&self) -> Result<f32> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.ServerPlayer.y_rot]__")
    }
    #[cfg(not(rf_live = "method.ServerPlayer.x_rot"))]
    #[inline]
    pub fn x_rot(&self) -> Result<f32> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.ServerPlayer.x_rot]__")
    }
    #[cfg(not(rf_live = "method.ServerPlayer.is_removed"))]
    #[inline]
    pub fn is_removed(&self) -> Result<bool> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.ServerPlayer.is_removed]__")
    }
}
///net.minecraft.world.inventory.Slot
pub type Slot<'frame, 'local> = View<'frame, 'local, raw::Slot<'local>>;
#[cfg(rf_facade)]
impl<'frame, 'local> Slot<'frame, 'local> {
    #[cfg(not(rf_live = "method.Slot.may_place"))]
    #[inline]
    pub fn may_place(&self, arg0: &ItemStack<'frame, 'local>) -> Result<bool> {
        let _ = (arg0,);
        omitted("__rustfabric_use_v2[method.Slot.may_place]__")
    }
    #[cfg(not(rf_live = "method.Slot.item"))]
    #[inline]
    pub fn item(&self) -> Result<ItemStack<'frame, 'local>> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.Slot.item]__")
    }
    #[cfg(not(rf_live = "method.Slot.has_item"))]
    #[inline]
    pub fn has_item(&self) -> Result<bool> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.Slot.has_item]__")
    }
    #[cfg(not(rf_live = "method.Slot.set_by_player_with_item_stack"))]
    #[inline]
    pub fn set_by_player_with_item_stack(
        &self,
        arg0: &ItemStack<'frame, 'local>,
    ) -> Result<()> {
        let _ = (arg0,);
        omitted("__rustfabric_use_v2[method.Slot.set_by_player_with_item_stack]__")
    }
    #[cfg(not(rf_live = "method.Slot.set_by_player_with_item_stack_item_stack"))]
    #[inline]
    pub fn set_by_player_with_item_stack_item_stack(
        &self,
        arg0: &ItemStack<'frame, 'local>,
        arg1: &ItemStack<'frame, 'local>,
    ) -> Result<()> {
        let _ = (arg0, arg1);
        omitted(
            "__rustfabric_use_v2[method.Slot.set_by_player_with_item_stack_item_stack]__",
        )
    }
    #[cfg(not(rf_live = "method.Slot.set"))]
    #[inline]
    pub fn set(&self, arg0: &ItemStack<'frame, 'local>) -> Result<()> {
        let _ = (arg0,);
        omitted("__rustfabric_use_v2[method.Slot.set]__")
    }
    #[cfg(not(rf_live = "method.Slot.max_stack_size"))]
    #[inline]
    pub fn max_stack_size(&self) -> Result<i32> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.Slot.max_stack_size]__")
    }
    #[cfg(not(rf_live = "method.Slot.max_stack_size_with_item_stack"))]
    #[inline]
    pub fn max_stack_size_with_item_stack(
        &self,
        arg0: &ItemStack<'frame, 'local>,
    ) -> Result<i32> {
        let _ = (arg0,);
        omitted("__rustfabric_use_v2[method.Slot.max_stack_size_with_item_stack]__")
    }
    #[cfg(not(rf_live = "method.Slot.remove"))]
    #[inline]
    pub fn remove(&self, arg0: i32) -> Result<ItemStack<'frame, 'local>> {
        let _ = (arg0,);
        omitted("__rustfabric_use_v2[method.Slot.remove]__")
    }
    #[cfg(not(rf_live = "method.Slot.may_pickup"))]
    #[inline]
    pub fn may_pickup(&self, arg0: &Player<'frame, 'local>) -> Result<bool> {
        let _ = (arg0,);
        omitted("__rustfabric_use_v2[method.Slot.may_pickup]__")
    }
    #[cfg(not(rf_live = "method.Slot.is_active"))]
    #[inline]
    pub fn is_active(&self) -> Result<bool> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.Slot.is_active]__")
    }
    #[cfg(not(rf_live = "method.Slot.allow_modification"))]
    #[inline]
    pub fn allow_modification(&self, arg0: &Player<'frame, 'local>) -> Result<bool> {
        let _ = (arg0,);
        omitted("__rustfabric_use_v2[method.Slot.allow_modification]__")
    }
    #[cfg(not(rf_live = "method.Slot.container_slot"))]
    #[inline]
    pub fn container_slot(&self) -> Result<i32> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.Slot.container_slot]__")
    }
}
///net.minecraft.world.entity.SlotAccess
pub type SlotAccess<'frame, 'local> = View<'frame, 'local, raw::SlotAccess<'local>>;
#[cfg(rf_facade)]
impl<'frame, 'local> SlotAccess<'frame, 'local> {
    #[cfg(not(rf_live = "method.SlotAccess.stack"))]
    #[inline]
    pub fn stack(&self) -> Result<ItemStack<'frame, 'local>> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.SlotAccess.stack]__")
    }
    #[cfg(not(rf_live = "method.SlotAccess.set"))]
    #[inline]
    pub fn set(&self, arg0: &ItemStack<'frame, 'local>) -> Result<bool> {
        let _ = (arg0,);
        omitted("__rustfabric_use_v2[method.SlotAccess.set]__")
    }
}
///net.fabricmc.fabric.api.recipe.v1.sync.SynchronizedRecipes
pub type SynchronizedRecipes<'frame, 'local> = View<
    'frame,
    'local,
    raw::SynchronizedRecipes<'local>,
>;
#[cfg(rf_facade)]
impl<'frame, 'local> SynchronizedRecipes<'frame, 'local> {}
pub enum TitleScreen {}
impl projected::Screen for TitleScreen {}
impl EventScreen for TitleScreen {
    const NAME: &'static str = stringify!(TitleScreen);
}
#[cfg(all(rf_facade, not(rf_live = "type.TitleScreen")))]
impl ScreenType for TitleScreen {
    fn matches(_: &Screen<'_, '_>) -> Result<bool> {
        omitted("__rustfabric_use_v2[screen.TitleScreen]__")
    }
}
///net.minecraft.world.inventory.tooltip.TooltipComponent
pub type TooltipComponent<'frame, 'local> = View<
    'frame,
    'local,
    raw::TooltipComponent<'local>,
>;
#[cfg(rf_facade)]
impl<'frame, 'local> TooltipComponent<'frame, 'local> {}
///net.minecraft.world.item.Item$TooltipContext
pub type TooltipContext<'frame, 'local> = View<
    'frame,
    'local,
    raw::TooltipContext<'local>,
>;
#[cfg(rf_facade)]
impl<'frame, 'local> TooltipContext<'frame, 'local> {}
///net.minecraft.world.item.TooltipFlag
pub type TooltipFlag<'frame, 'local> = View<'frame, 'local, raw::TooltipFlag<'local>>;
#[cfg(rf_facade)]
impl<'frame, 'local> TooltipFlag<'frame, 'local> {
    #[cfg(not(rf_live = "method.TooltipFlag.is_advanced"))]
    #[inline]
    pub fn is_advanced(&self) -> Result<bool> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.TooltipFlag.is_advanced]__")
    }
    #[cfg(not(rf_live = "method.TooltipFlag.is_creative"))]
    #[inline]
    pub fn is_creative(&self) -> Result<bool> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.TooltipFlag.is_creative]__")
    }
}
///java.util.List
pub type TooltipLines<'frame, 'local> = View<'frame, 'local, raw::TooltipLines<'local>>;
#[cfg(rf_facade)]
impl<'frame, 'local> TooltipLines<'frame, 'local> {
    #[cfg(not(rf_live = "method.TooltipLines.size"))]
    #[inline]
    pub fn size(&self) -> Result<i32> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.TooltipLines.size]__")
    }
    #[cfg(not(rf_live = "method.TooltipLines.is_empty"))]
    #[inline]
    pub fn is_empty(&self) -> Result<bool> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.TooltipLines.is_empty]__")
    }
    #[cfg(not(rf_live = "method.TooltipLines.get"))]
    #[inline]
    pub fn get(&self, arg0: i32) -> Result<Component<'frame, 'local>> {
        let _ = (arg0,);
        omitted("__rustfabric_use_v2[method.TooltipLines.get]__")
    }
    #[cfg(not(rf_live = "method.TooltipLines.add"))]
    #[inline]
    pub fn add(&self, arg0: &Component<'frame, 'local>) -> Result<bool> {
        let _ = (arg0,);
        omitted("__rustfabric_use_v2[method.TooltipLines.add]__")
    }
    #[cfg(not(rf_live = "method.TooltipLines.remove"))]
    #[inline]
    pub fn remove(&self, arg0: i32) -> Result<Component<'frame, 'local>> {
        let _ = (arg0,);
        omitted("__rustfabric_use_v2[method.TooltipLines.remove]__")
    }
    #[cfg(not(rf_live = "method.TooltipLines.clear"))]
    #[inline]
    pub fn clear(&self) -> Result<()> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.TooltipLines.clear]__")
    }
}
///net.minecraft.world.item.context.UseOnContext
pub type UseOnContext<'frame, 'local> = View<'frame, 'local, raw::UseOnContext<'local>>;
#[cfg(rf_facade)]
impl<'frame, 'local> UseOnContext<'frame, 'local> {
    #[cfg(not(rf_live = "method.UseOnContext.clicked_pos"))]
    #[inline]
    pub fn clicked_pos(&self) -> Result<BlockPos<'frame, 'local>> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.UseOnContext.clicked_pos]__")
    }
    #[cfg(not(rf_live = "method.UseOnContext.clicked_block_state"))]
    #[inline]
    pub fn clicked_block_state(&self) -> Result<BlockState<'frame, 'local>> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.UseOnContext.clicked_block_state]__")
    }
    #[cfg(not(rf_live = "method.UseOnContext.clicked_face"))]
    #[inline]
    pub fn clicked_face(&self) -> Result<Direction> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.UseOnContext.clicked_face]__")
    }
    #[cfg(not(rf_live = "method.UseOnContext.click_location"))]
    #[inline]
    pub fn click_location(&self) -> Result<Vec3<'frame, 'local>> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.UseOnContext.click_location]__")
    }
    #[cfg(not(rf_live = "method.UseOnContext.is_inside"))]
    #[inline]
    pub fn is_inside(&self) -> Result<bool> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.UseOnContext.is_inside]__")
    }
    #[cfg(not(rf_live = "method.UseOnContext.item_in_hand"))]
    #[inline]
    pub fn item_in_hand(&self) -> Result<ItemStack<'frame, 'local>> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.UseOnContext.item_in_hand]__")
    }
    #[cfg(not(rf_live = "method.UseOnContext.player"))]
    #[inline]
    pub fn player(&self) -> Result<Option<Player<'frame, 'local>>> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.UseOnContext.player]__")
    }
    #[cfg(not(rf_live = "method.UseOnContext.hand"))]
    #[inline]
    pub fn hand(&self) -> Result<InteractionHand> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.UseOnContext.hand]__")
    }
    #[cfg(not(rf_live = "method.UseOnContext.level"))]
    #[inline]
    pub fn level(&self) -> Result<Level<'frame, 'local>> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.UseOnContext.level]__")
    }
    #[cfg(not(rf_live = "method.UseOnContext.horizontal_direction"))]
    #[inline]
    pub fn horizontal_direction(&self) -> Result<Direction> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.UseOnContext.horizontal_direction]__")
    }
    #[cfg(not(rf_live = "method.UseOnContext.is_secondary_use_active"))]
    #[inline]
    pub fn is_secondary_use_active(&self) -> Result<bool> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.UseOnContext.is_secondary_use_active]__")
    }
    #[cfg(not(rf_live = "method.UseOnContext.rotation"))]
    #[inline]
    pub fn rotation(&self) -> Result<f32> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.UseOnContext.rotation]__")
    }
}
///net.minecraft.world.phys.Vec3
pub type Vec3<'frame, 'local> = View<'frame, 'local, raw::Vec3<'local>>;
#[cfg(rf_facade)]
impl<'frame, 'local> Vec3<'frame, 'local> {
    #[cfg(not(rf_live = "method.Vec3.length"))]
    #[inline]
    pub fn length(&self) -> Result<f64> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.Vec3.length]__")
    }
    #[cfg(not(rf_live = "method.Vec3.length_sqr"))]
    #[inline]
    pub fn length_sqr(&self) -> Result<f64> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.Vec3.length_sqr]__")
    }
    #[cfg(not(rf_live = "method.Vec3.horizontal_distance"))]
    #[inline]
    pub fn horizontal_distance(&self) -> Result<f64> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.Vec3.horizontal_distance]__")
    }
    #[cfg(not(rf_live = "method.Vec3.horizontal_distance_sqr"))]
    #[inline]
    pub fn horizontal_distance_sqr(&self) -> Result<f64> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.Vec3.horizontal_distance_sqr]__")
    }
    #[cfg(not(rf_live = "method.Vec3.x"))]
    #[inline]
    pub fn x(&self) -> Result<f64> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.Vec3.x]__")
    }
    #[cfg(not(rf_live = "method.Vec3.y"))]
    #[inline]
    pub fn y(&self) -> Result<f64> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.Vec3.y]__")
    }
    #[cfg(not(rf_live = "method.Vec3.z"))]
    #[inline]
    pub fn z(&self) -> Result<f64> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.Vec3.z]__")
    }
    #[cfg(not(rf_live = "method.Vec3.is_finite"))]
    #[inline]
    pub fn is_finite(&self) -> Result<bool> {
        let _ = ();
        omitted("__rustfabric_use_v2[method.Vec3.is_finite]__")
    }
}
#[doc(hidden)]
pub enum Stored<'frame, 'local> {
    Empty,
    Consumed,
    Text(std::sync::Arc<str>),
    ObjectResult(Auto<'local, jni::objects::JObjectArray<'local>>),
    PositionResult(Auto<'local, jni::objects::JDoubleArray<'local>>),
    Advancement(Advancement<'frame, 'local>),
    AdvancementBuilder(AdvancementBuilder<'frame, 'local>),
    AdvancementHolder(AdvancementHolder<'frame, 'local>),
    AdvancementRegistry(AdvancementRegistry<'frame, 'local>),
    AvatarRenderState(AvatarRenderState<'frame, 'local>),
    Block(Block<'frame, 'local>),
    BlockEntity(BlockEntity<'frame, 'local>),
    BlockHitResult(BlockHitResult<'frame, 'local>),
    BlockModelBuilder(BlockModelBuilder<'frame, 'local>),
    BlockOutlineRenderState(BlockOutlineRenderState<'frame, 'local>),
    BlockPos(BlockPos<'frame, 'local>),
    BlockState(BlockState<'frame, 'local>),
    BlockTransformData(BlockTransformData<'frame, 'local>),
    BlockTransforms(BlockTransforms<'frame, 'local>),
    Camera(Camera<'frame, 'local>),
    ChannelList(ChannelList<'frame, 'local>),
    CharacterEvent(CharacterEvent<'frame, 'local>),
    ChatTypeBound(ChatTypeBound<'frame, 'local>),
    ChunkPos(ChunkPos<'frame, 'local>),
    ClientCommandDispatcher(ClientCommandDispatcher<'frame, 'local>),
    ClientConfigurationPacketListenerImpl(
        ClientConfigurationPacketListenerImpl<'frame, 'local>,
    ),
    ClientHandshakePacketListenerImpl(ClientHandshakePacketListenerImpl<'frame, 'local>),
    ClientLevel(ClientLevel<'frame, 'local>),
    ClientLevelData(ClientLevelData<'frame, 'local>),
    ClientPacketListener(ClientPacketListener<'frame, 'local>),
    ClientTooltipComponent(ClientTooltipComponent<'frame, 'local>),
    CloseableResourceManager(CloseableResourceManager<'frame, 'local>),
    CommandBuildContext(CommandBuildContext<'frame, 'local>),
    CommandSourceStack(CommandSourceStack<'frame, 'local>),
    Component(Component<'frame, 'local>),
    ContainerItemContext(ContainerItemContext<'frame, 'local>),
    ConversionParams(ConversionParams<'frame, 'local>),
    CreativeModeTab(CreativeModeTab<'frame, 'local>),
    CreativeTabOutput(CreativeTabOutput<'frame, 'local>),
    DamageSource(DamageSource<'frame, 'local>),
    DefaultAttributeContext(DefaultAttributeContext<'frame, 'local>),
    DeltaTracker(DeltaTracker<'frame, 'local>),
    DimensionHolder(DimensionHolder<'frame, 'local>),
    DynamicRegistryView(DynamicRegistryView<'frame, 'local>),
    EffectEventContext(EffectEventContext<'frame, 'local>),
    Enchantment(Enchantment<'frame, 'local>),
    EnchantmentBuilder(EnchantmentBuilder<'frame, 'local>),
    EnchantmentHolder(EnchantmentHolder<'frame, 'local>),
    Entity(Entity<'frame, 'local>),
    EntityHitResult(EntityHitResult<'frame, 'local>),
    EntityRendererContext(EntityRendererContext<'frame, 'local>),
    EntityType(EntityType<'frame, 'local>),
    EnvironmentAttributeMap(EnvironmentAttributeMap<'frame, 'local>),
    EnvironmentAttributes(EnvironmentAttributes<'frame, 'local>),
    EquipmentSlot(EquipmentSlot<'frame, 'local>),
    FeatureFlagSet(FeatureFlagSet<'frame, 'local>),
    FluidState(FluidState<'frame, 'local>),
    Font(Font<'frame, 'local>),
    FoodData(FoodData<'frame, 'local>),
    GameProfile(GameProfile<'frame, 'local>),
    Gui(Gui<'frame, 'local>),
    GuiGraphicsExtractor(GuiGraphicsExtractor<'frame, 'local>),
    HitResult(HitResult<'frame, 'local>),
    HolderProvider(HolderProvider<'frame, 'local>),
    Identifier(Identifier<'frame, 'local>),
    Instant(Instant<'frame, 'local>),
    IntegratedServer(IntegratedServer<'frame, 'local>),
    Inventory(Inventory<'frame, 'local>),
    Item(Item<'frame, 'local>),
    ItemComponentContext(ItemComponentContext<'frame, 'local>),
    ItemStack(ItemStack<'frame, 'local>),
    KeyEvent(KeyEvent<'frame, 'local>),
    Level(Level<'frame, 'local>),
    LevelAccessor(LevelAccessor<'frame, 'local>),
    LevelChunk(LevelChunk<'frame, 'local>),
    LevelData(LevelData<'frame, 'local>),
    LevelExtractionContext(LevelExtractionContext<'frame, 'local>),
    LevelRenderPassRenderContext(LevelRenderPassRenderContext<'frame, 'local>),
    LevelRenderState(LevelRenderState<'frame, 'local>),
    LevelSubmitContext(LevelSubmitContext<'frame, 'local>),
    LevelTerrainRenderContext(LevelTerrainRenderContext<'frame, 'local>),
    LevelTranslucentRenderContext(LevelTranslucentRenderContext<'frame, 'local>),
    LivingEntity(LivingEntity<'frame, 'local>),
    LivingEntityRenderer(LivingEntityRenderer<'frame, 'local>),
    LocalPlayer(LocalPlayer<'frame, 'local>),
    LoginPacketSender(LoginPacketSender<'frame, 'local>),
    LoginSynchronizer(LoginSynchronizer<'frame, 'local>),
    LookupProvider(LookupProvider<'frame, 'local>),
    LootContext(LootContext<'frame, 'local>),
    LootDrops(LootDrops<'frame, 'local>),
    LootTable(LootTable<'frame, 'local>),
    LootTableBuilder(LootTableBuilder<'frame, 'local>),
    LootTableHolder(LootTableHolder<'frame, 'local>),
    LootTableRegistry(LootTableRegistry<'frame, 'local>),
    Minecraft(Minecraft<'frame, 'local>),
    MinecraftServer(MinecraftServer<'frame, 'local>),
    Mob(Mob<'frame, 'local>),
    MobEffectInstance(MobEffectInstance<'frame, 'local>),
    MouseButtonEvent(MouseButtonEvent<'frame, 'local>),
    MutableComponent(MutableComponent<'frame, 'local>),
    PacketSender(PacketSender<'frame, 'local>),
    PermissionContext(PermissionContext<'frame, 'local>),
    PermissionNode(PermissionNode<'frame, 'local>),
    Player(Player<'frame, 'local>),
    PlayerChatMessage(PlayerChatMessage<'frame, 'local>),
    PlayerList(PlayerList<'frame, 'local>),
    RegistryAccess(RegistryAccess<'frame, 'local>),
    RenderLayerRegistration(RenderLayerRegistration<'frame, 'local>),
    ResourceKey(ResourceKey<'frame, 'local>),
    ResourceManager(ResourceManager<'frame, 'local>),
    ResourceSource(ResourceSource<'frame, 'local>),
    Screen(Screen<'frame, 'local>),
    ServerCommandDispatcher(ServerCommandDispatcher<'frame, 'local>),
    ServerConfigurationPacketListenerImpl(
        ServerConfigurationPacketListenerImpl<'frame, 'local>,
    ),
    ServerGamePacketListenerImpl(ServerGamePacketListenerImpl<'frame, 'local>),
    ServerLevel(ServerLevel<'frame, 'local>),
    ServerLoginPacketListenerImpl(ServerLoginPacketListenerImpl<'frame, 'local>),
    ServerPlayer(ServerPlayer<'frame, 'local>),
    Slot(Slot<'frame, 'local>),
    SlotAccess(SlotAccess<'frame, 'local>),
    SynchronizedRecipes(SynchronizedRecipes<'frame, 'local>),
    TooltipComponent(TooltipComponent<'frame, 'local>),
    TooltipContext(TooltipContext<'frame, 'local>),
    TooltipFlag(TooltipFlag<'frame, 'local>),
    TooltipLines(TooltipLines<'frame, 'local>),
    UseOnContext(UseOnContext<'frame, 'local>),
    Vec3(Vec3<'frame, 'local>),
}
