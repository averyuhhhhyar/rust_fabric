// Generated from the validated Fabric callback signatures.
pub mod client {
    use super::*;
    event_api!(
        ClientHotbarScrollEventsAllow, [bool], client, [],
        ClientLifecycleEvents::CLIENT_STOPPING, args, ['frame, 'local], arg0 : [&
        fabric_bindings::Inventory < 'frame, 'local >] => object_arg!(args, 0usize,
        Inventory), arg1 : [i32] => args.scalars[0usize] as i32, arg2 : [i32] => args
        .scalars[1usize] as i32, arg3 : [f64] => f64::from_bits(args.scalars[2usize] as
        u64), arg4 : [f64] => f64::from_bits(args.scalars[3usize] as u64)
    );
    event_api!(
        ClientHotbarScrollEventsBefore, notification, client, [],
        ClientLifecycleEvents::CLIENT_STOPPING, args, ['frame, 'local], arg0 : [&
        fabric_bindings::Inventory < 'frame, 'local >] => object_arg!(args, 0usize,
        Inventory), arg1 : [i32] => args.scalars[0usize] as i32, arg2 : [i32] => args
        .scalars[1usize] as i32, arg3 : [f64] => f64::from_bits(args.scalars[2usize] as
        u64), arg4 : [f64] => f64::from_bits(args.scalars[3usize] as u64)
    );
    event_api!(
        ClientPlayerBlockBreakEventsAfter, notification, client, [],
        ClientLifecycleEvents::CLIENT_STOPPING, args, ['frame, 'local], arg0 : [&
        fabric_bindings::ClientLevel < 'frame, 'local >] => object_arg!(args, 0usize,
        ClientLevel), arg1 : [& fabric_bindings::LocalPlayer < 'frame, 'local >] =>
        object_arg!(args, 1usize, LocalPlayer), arg2 : [& fabric_bindings::BlockPos <
        'frame, 'local >] => object_arg!(args, 2usize, BlockPos), arg3 : [&
        fabric_bindings::BlockState < 'frame, 'local >] => object_arg!(args, 3usize,
        BlockState)
    );
    event_api!(
        ClientBlockEntityEventsBlockEntityLoad, notification, client, [],
        ClientLifecycleEvents::CLIENT_STOPPING, args, ['frame, 'local], arg0 : [&
        fabric_bindings::BlockEntity < 'frame, 'local >] => object_arg!(args, 0usize,
        BlockEntity), arg1 : [& fabric_bindings::ClientLevel < 'frame, 'local >] =>
        object_arg!(args, 1usize, ClientLevel)
    );
    event_api!(
        ClientChunkEventsChunkLoad, notification, client, [],
        ClientLifecycleEvents::CLIENT_STOPPING, args, ['frame, 'local], arg0 : [&
        fabric_bindings::ClientLevel < 'frame, 'local >] => object_arg!(args, 0usize,
        ClientLevel), arg1 : [& fabric_bindings::LevelChunk < 'frame, 'local >] =>
        object_arg!(args, 1usize, LevelChunk)
    );
    event_api!(
        ClientEntityEventsEntityLoad, notification, client, [],
        ClientLifecycleEvents::CLIENT_STOPPING, args, ['frame, 'local], arg0 : [&
        fabric_bindings::Entity < 'frame, 'local >] => object_arg!(args, 0usize, Entity),
        arg1 : [& fabric_bindings::ClientLevel < 'frame, 'local >] => object_arg!(args,
        1usize, ClientLevel)
    );
    event_api!(
        ClientLevelEventsAfterClientLevelChange, notification, client, [],
        ClientLifecycleEvents::CLIENT_STOPPING, args, ['frame, 'local], arg0 : [&
        fabric_bindings::Minecraft < 'frame, 'local >] => object_arg!(args, 0usize,
        Minecraft), arg1 : [& fabric_bindings::ClientLevel < 'frame, 'local >] =>
        object_arg!(args, 1usize, ClientLevel)
    );
    event_api!(
        ClientEvent, notification, client, [], ClientLifecycleEvents::CLIENT_STOPPING,
        args, ['frame, 'local], arg0 : [& fabric_bindings::Minecraft < 'frame, 'local >]
        => object_arg!(args, 0usize, Minecraft)
    );
    impl tick::Source<37i32> for ClientEvent {
        const EVENT: &'static Self = &ClientEvent(
            Key::new(
                37i32,
                "__rustfabric_use_v2[event.ClientTickEvents.START_CLIENT_TICK]__",
            ),
        );
    }
    impl tick::Source<38i32> for ClientEvent {
        const EVENT: &'static Self = &ClientEvent(
            Key::new(
                38i32,
                "__rustfabric_use_v2[event.ClientTickEvents.END_CLIENT_TICK]__",
            ),
        );
    }
    event_api!(
        ClientTickEventsStartLevelTick, notification, client, [],
        ClientLifecycleEvents::CLIENT_STOPPING, args, ['frame, 'local], arg0 : [&
        fabric_bindings::ClientLevel < 'frame, 'local >] => object_arg!(args, 0usize,
        ClientLevel)
    );
    impl tick::Source<39i32> for ClientTickEventsStartLevelTick {
        const EVENT: &'static Self = &ClientTickEventsStartLevelTick(
            Key::new(
                39i32,
                "__rustfabric_use_v2[event.ClientTickEvents.START_LEVEL_TICK]__",
            ),
        );
    }
    impl tick::Source<40i32> for ClientTickEventsStartLevelTick {
        const EVENT: &'static Self = &ClientTickEventsStartLevelTick(
            Key::new(
                40i32,
                "__rustfabric_use_v2[event.ClientTickEvents.END_LEVEL_TICK]__",
            ),
        );
    }
    event_api!(
        ClientReceiveMessageEventsAllowGame, [bool], client, [],
        ClientLifecycleEvents::CLIENT_STOPPING, args, ['frame, 'local], arg0 : [&
        fabric_bindings::Component < 'frame, 'local >] => object_arg!(args, 0usize,
        Component), arg1 : [bool] => args.scalars[0usize] != 0
    );
    event_api!(
        ClientReceiveMessageEventsGame, notification, client, [],
        ClientLifecycleEvents::CLIENT_STOPPING, args, ['frame, 'local], arg0 : [&
        fabric_bindings::Component < 'frame, 'local >] => object_arg!(args, 0usize,
        Component), arg1 : [bool] => args.scalars[0usize] != 0
    );
    event_api!(
        ClientReceiveMessageEventsAllowTitle, [bool], client, [],
        ClientLifecycleEvents::CLIENT_STOPPING, args, ['frame, 'local], arg0 : [&
        fabric_bindings::Component < 'frame, 'local >] => object_arg!(args, 0usize,
        Component)
    );
    event_api!(
        ClientReceiveMessageEventsTitle, notification, client, [],
        ClientLifecycleEvents::CLIENT_STOPPING, args, ['frame, 'local], arg0 : [&
        fabric_bindings::Component < 'frame, 'local >] => object_arg!(args, 0usize,
        Component)
    );
    event_api!(
        ClientReceiveMessageEventsClearTitles, notification, client, [],
        ClientLifecycleEvents::CLIENT_STOPPING, args, ['frame, 'local], arg0 : [bool] =>
        args.scalars[0usize] != 0
    );
    event_api!(
        ClientSendMessageEventsAllowChat, [bool], client, [],
        ClientLifecycleEvents::CLIENT_STOPPING, args, ['frame, 'local], arg0 : [& str] =>
        text_arg!(args, 0usize)
    );
    event_api!(
        ClientSendMessageEventsChat, notification, client, [],
        ClientLifecycleEvents::CLIENT_STOPPING, args, ['frame, 'local], arg0 : [& str] =>
        text_arg!(args, 0usize)
    );
    event_api!(
        ClientConfigurationConnectionEventsInit, notification, shared, [Send, Sync],
        ClientLifecycleEvents::CLIENT_STOPPING, args, ['frame, 'local], arg0 : [&
        fabric_bindings::ClientConfigurationPacketListenerImpl < 'frame, 'local >] =>
        object_arg!(args, 0usize, ClientConfigurationPacketListenerImpl), arg1 : [&
        fabric_bindings::Minecraft < 'frame, 'local >] => object_arg!(args, 1usize,
        Minecraft)
    );
    event_api!(
        ClientConfigurationConnectionEventsComplete, notification, client, [],
        ClientLifecycleEvents::CLIENT_STOPPING, args, ['frame, 'local], arg0 : [&
        fabric_bindings::ClientConfigurationPacketListenerImpl < 'frame, 'local >] =>
        object_arg!(args, 0usize, ClientConfigurationPacketListenerImpl), arg1 : [&
        fabric_bindings::Minecraft < 'frame, 'local >] => object_arg!(args, 1usize,
        Minecraft)
    );
    event_api!(
        ClientPlayConnectionEventsInit, notification, client, [],
        ClientLifecycleEvents::CLIENT_STOPPING, args, ['frame, 'local], arg0 : [&
        fabric_bindings::ClientPacketListener < 'frame, 'local >] => object_arg!(args,
        0usize, ClientPacketListener), arg1 : [& fabric_bindings::Minecraft < 'frame,
        'local >] => object_arg!(args, 1usize, Minecraft)
    );
    event_api!(
        ClientPlayConnectionEventsJoin, notification, client, [],
        ClientLifecycleEvents::CLIENT_STOPPING, args, ['frame, 'local], arg0 : [&
        fabric_bindings::ClientPacketListener < 'frame, 'local >] => object_arg!(args,
        0usize, ClientPacketListener), arg1 : [& fabric_bindings::PacketSender < 'frame,
        'local >] => object_arg!(args, 1usize, PacketSender), arg2 : [&
        fabric_bindings::Minecraft < 'frame, 'local >] => object_arg!(args, 2usize,
        Minecraft)
    );
    event_api!(
        ClientPlayConnectionEventsDisconnect, notification, shared, [Send, Sync],
        ClientLifecycleEvents::CLIENT_STOPPING, args, ['frame, 'local], arg0 : [&
        fabric_bindings::ClientPacketListener < 'frame, 'local >] => object_arg!(args,
        0usize, ClientPacketListener), arg1 : [& fabric_bindings::Minecraft < 'frame,
        'local >] => object_arg!(args, 1usize, Minecraft)
    );
    event_api!(
        ScreenEventsBeforeInit, notification, client, [],
        ClientLifecycleEvents::CLIENT_STOPPING, args, ['frame, 'local], arg0 : [&
        fabric_bindings::Minecraft < 'frame, 'local >] => object_arg!(args, 0usize,
        Minecraft), arg1 : [& fabric_bindings::Screen < 'frame, 'local >] =>
        object_arg!(args, 1usize, Screen), arg2 : [i32] => args.scalars[0usize] as i32,
        arg3 : [i32] => args.scalars[1usize] as i32
    );
    event_api!(
        ClientPreAttackCallbackEvent, [bool], client, [],
        ClientLifecycleEvents::CLIENT_STOPPING, args, ['frame, 'local], arg0 : [&
        fabric_bindings::Minecraft < 'frame, 'local >] => object_arg!(args, 0usize,
        Minecraft), arg1 : [& fabric_bindings::LocalPlayer < 'frame, 'local >] =>
        object_arg!(args, 1usize, LocalPlayer), arg2 : [i32] => args.scalars[0usize] as
        i32
    );
    event_api!(
        ClientLoginConnectionEventsInit, notification, shared, [Send, Sync],
        ClientLifecycleEvents::CLIENT_STOPPING, args, ['frame, 'local], arg0 : [&
        fabric_bindings::ClientHandshakePacketListenerImpl < 'frame, 'local >] =>
        object_arg!(args, 0usize, ClientHandshakePacketListenerImpl), arg1 : [&
        fabric_bindings::Minecraft < 'frame, 'local >] => object_arg!(args, 1usize,
        Minecraft)
    );
    event_api!(
        ServerboundConfigurationChannelEventsRegister, notification, shared, [Send,
        Sync], ClientLifecycleEvents::CLIENT_STOPPING, args, ['frame, 'local], arg0 : [&
        fabric_bindings::ClientConfigurationPacketListenerImpl < 'frame, 'local >] =>
        object_arg!(args, 0usize, ClientConfigurationPacketListenerImpl), arg1 : [&
        fabric_bindings::PacketSender < 'frame, 'local >] => object_arg!(args, 1usize,
        PacketSender), arg2 : [& fabric_bindings::Minecraft < 'frame, 'local >] =>
        object_arg!(args, 2usize, Minecraft), arg3 : [& fabric_bindings::ChannelList <
        'frame, 'local >] => object_arg!(args, 3usize, ChannelList)
    );
    event_api!(
        ServerboundPlayChannelEventsRegister, notification, shared, [Send, Sync],
        ClientLifecycleEvents::CLIENT_STOPPING, args, ['frame, 'local], arg0 : [&
        fabric_bindings::ClientPacketListener < 'frame, 'local >] => object_arg!(args,
        0usize, ClientPacketListener), arg1 : [& fabric_bindings::PacketSender < 'frame,
        'local >] => object_arg!(args, 1usize, PacketSender), arg2 : [&
        fabric_bindings::Minecraft < 'frame, 'local >] => object_arg!(args, 2usize,
        Minecraft), arg3 : [& fabric_bindings::ChannelList < 'frame, 'local >] =>
        object_arg!(args, 3usize, ChannelList)
    );
    event_api!(
        ClientReceiveMessageEventsAllowChat, [bool], client, [],
        ClientLifecycleEvents::CLIENT_STOPPING, args, ['frame, 'local], arg0 : [&
        fabric_bindings::Component < 'frame, 'local >] => object_arg!(args, 0usize,
        Component), arg1 : [Option < & fabric_bindings::PlayerChatMessage < 'frame,
        'local >>] => optional_arg!(args, 1usize, PlayerChatMessage), arg2 : [Option < &
        fabric_bindings::GameProfile < 'frame, 'local >>] => optional_arg!(args, 2usize,
        GameProfile), arg3 : [& fabric_bindings::ChatTypeBound < 'frame, 'local >] =>
        object_arg!(args, 3usize, ChatTypeBound), arg4 : [& fabric_bindings::Instant <
        'frame, 'local >] => object_arg!(args, 4usize, Instant)
    );
    event_api!(
        ClientReceiveMessageEventsChat, notification, client, [],
        ClientLifecycleEvents::CLIENT_STOPPING, args, ['frame, 'local], arg0 : [&
        fabric_bindings::Component < 'frame, 'local >] => object_arg!(args, 0usize,
        Component), arg1 : [Option < & fabric_bindings::PlayerChatMessage < 'frame,
        'local >>] => optional_arg!(args, 1usize, PlayerChatMessage), arg2 : [Option < &
        fabric_bindings::GameProfile < 'frame, 'local >>] => optional_arg!(args, 2usize,
        GameProfile), arg3 : [& fabric_bindings::ChatTypeBound < 'frame, 'local >] =>
        object_arg!(args, 3usize, ChatTypeBound), arg4 : [& fabric_bindings::Instant <
        'frame, 'local >] => object_arg!(args, 4usize, Instant)
    );
    event_api!(
        ItemTooltipCallbackEvent, [()], client, [],
        ClientLifecycleEvents::CLIENT_STOPPING, args, ['frame, 'local], arg0 : [&
        fabric_bindings::ItemStack < 'frame, 'local >] => object_arg!(args, 0usize,
        ItemStack), arg1 : [& fabric_bindings::TooltipContext < 'frame, 'local >] =>
        object_arg!(args, 1usize, TooltipContext), arg2 : [& fabric_bindings::TooltipFlag
        < 'frame, 'local >] => object_arg!(args, 2usize, TooltipFlag), arg3 : [&
        fabric_bindings::TooltipLines < 'frame, 'local >] => object_arg!(args, 3usize,
        TooltipLines)
    );
    event_api!(
        ClientCommandRegistrationCallbackEvent, [()], client, [],
        ClientLifecycleEvents::CLIENT_STOPPING, args, ['frame, 'local], arg0 : [&
        fabric_bindings::ClientCommandDispatcher < 'frame, 'local >] => object_arg!(args,
        0usize, ClientCommandDispatcher), arg1 : [& fabric_bindings::CommandBuildContext
        < 'frame, 'local >] => object_arg!(args, 1usize, CommandBuildContext)
    );
    pub use super::text::MessageModifier;
    event_api!(
        ClientReceiveMessageEventsModifyGame, chain[Option < fabric_bindings::Component <
        'frame, 'local >>], args, ['frame, 'local], arg0 : [& fabric_bindings::Component
        < 'frame, 'local >] => object_arg!(args, 0usize, Component), arg1 : [bool] =>
        args.scalars[0usize] != 0
    );
    event_api!(
        ClientReceiveMessageEventsModifyTitle, chain[Option < fabric_bindings::Component
        < 'frame, 'local >>], args, ['frame, 'local], arg0 : [&
        fabric_bindings::Component < 'frame, 'local >] => object_arg!(args, 0usize,
        Component)
    );
    event_api!(
        LevelExtractionEventsAfterBlockOutlineExtraction, [()], client, [],
        ClientLifecycleEvents::CLIENT_STOPPING, args, ['frame, 'local], arg0 : [&
        fabric_bindings::LevelExtractionContext < 'frame, 'local >] => object_arg!(args,
        0usize, LevelExtractionContext), arg1 : [Option < & fabric_bindings::HitResult <
        'frame, 'local >>] => optional_arg!(args, 1usize, HitResult)
    );
    event_api!(
        LevelExtractionEventsEndExtraction, [()], client, [],
        ClientLifecycleEvents::CLIENT_STOPPING, args, ['frame, 'local], arg0 : [&
        fabric_bindings::LevelExtractionContext < 'frame, 'local >] => object_arg!(args,
        0usize, LevelExtractionContext)
    );
    event_api!(
        LevelRenderEventsBeforeBlockOutline, [bool], client, [],
        ClientLifecycleEvents::CLIENT_STOPPING, args, ['frame, 'local], arg0 : [&
        fabric_bindings::LevelSubmitContext < 'frame, 'local >] => object_arg!(args,
        0usize, LevelSubmitContext), arg1 : [& fabric_bindings::BlockOutlineRenderState <
        'frame, 'local >] => object_arg!(args, 1usize, BlockOutlineRenderState)
    );
    event_api!(
        LevelRenderEventsBeforeGizmos, [()], client, [],
        ClientLifecycleEvents::CLIENT_STOPPING, args, ['frame, 'local], arg0 : [&
        fabric_bindings::LevelSubmitContext < 'frame, 'local >] => object_arg!(args,
        0usize, LevelSubmitContext)
    );
    event_api!(
        LevelRenderEventsBeforeRenderPass, [()], client, [],
        ClientLifecycleEvents::CLIENT_STOPPING, args, ['frame, 'local], arg0 : [&
        fabric_bindings::LevelTerrainRenderContext < 'frame, 'local >] =>
        object_arg!(args, 0usize, LevelTerrainRenderContext)
    );
    event_api!(
        LevelRenderEventsStartMain, [()], client, [],
        ClientLifecycleEvents::CLIENT_STOPPING, args, ['frame, 'local], arg0 : [&
        fabric_bindings::LevelRenderPassRenderContext < 'frame, 'local >] =>
        object_arg!(args, 0usize, LevelRenderPassRenderContext)
    );
    event_api!(
        LevelRenderEventsAfterTranslucentFeatures, [()], client, [],
        ClientLifecycleEvents::CLIENT_STOPPING, args, ['frame, 'local], arg0 : [&
        fabric_bindings::LevelTranslucentRenderContext < 'frame, 'local >] =>
        object_arg!(args, 0usize, LevelTranslucentRenderContext)
    );
    event_api!(
        LivingEntityFeatureRenderEventsAllowCapeRender, [bool], client, [],
        ClientLifecycleEvents::CLIENT_STOPPING, args, ['frame, 'local], arg0 : [&
        fabric_bindings::AvatarRenderState < 'frame, 'local >] => object_arg!(args,
        0usize, AvatarRenderState)
    );
    event_api!(
        BuiltInBlockModelsCallbackEvent, [()], shared, [Send, Sync],
        ClientLifecycleEvents::CLIENT_STOPPING, args, ['frame, 'local], arg0 : [&
        fabric_bindings::BlockModelBuilder < 'frame, 'local >] => object_arg!(args,
        0usize, BlockModelBuilder)
    );
    event_api!(
        ClientTooltipComponentCallbackEvent, [Option < crate ::client::Tooltip < 'frame,
        'local >>], client, [], ClientLifecycleEvents::CLIENT_STOPPING, args, ['frame,
        'local], arg0 : [& fabric_bindings::TooltipComponent < 'frame, 'local >] =>
        object_arg!(args, 0usize, TooltipComponent)
    );
    event_api!(
        ExtractItemDecorationsCallbackEvent, [()], client, [],
        ClientLifecycleEvents::CLIENT_STOPPING, args, ['frame, 'local], arg0 : [&
        fabric_bindings::GuiGraphicsExtractor < 'frame, 'local >] => object_arg!(args,
        0usize, GuiGraphicsExtractor), arg1 : [& fabric_bindings::Font < 'frame, 'local
        >] => object_arg!(args, 1usize, Font), arg2 : [& fabric_bindings::ItemStack <
        'frame, 'local >] => object_arg!(args, 2usize, ItemStack), arg3 : [i32] => args
        .scalars[0usize] as i32, arg4 : [i32] => args.scalars[1usize] as i32
    );
    event_api!(
        InvalidateRenderStateCallbackEvent, [()], client, [],
        ClientLifecycleEvents::CLIENT_STOPPING, args, ['frame, 'local],
    );
    event_api!(
        LivingEntityRenderLayerRegistrationCallbackEvent, [()], client, [],
        ClientLifecycleEvents::CLIENT_STOPPING, args, ['frame, 'local], arg0 : [&
        fabric_bindings::EntityType < 'frame, 'local >] => object_arg!(args, 0usize,
        EntityType), arg1 : [& fabric_bindings::LivingEntityRenderer < 'frame, 'local >]
        => object_arg!(args, 1usize, LivingEntityRenderer), arg2 : [&
        fabric_bindings::RenderLayerRegistration < 'frame, 'local >] => object_arg!(args,
        2usize, RenderLayerRegistration), arg3 : [&
        fabric_bindings::EntityRendererContext < 'frame, 'local >] => object_arg!(args,
        3usize, EntityRendererContext)
    );
    event_api!(
        ParticleRenderEventsAllowTerrainParticleTint, [bool], client, [],
        ClientLifecycleEvents::CLIENT_STOPPING, args, ['frame, 'local], arg0 : [&
        fabric_bindings::BlockState < 'frame, 'local >] => object_arg!(args, 0usize,
        BlockState), arg1 : [& fabric_bindings::ClientLevel < 'frame, 'local >] =>
        object_arg!(args, 1usize, ClientLevel), arg2 : [& fabric_bindings::BlockPos <
        'frame, 'local >] => object_arg!(args, 2usize, BlockPos)
    );
    event_api!(
        ClientRecipeSynchronizedEventEvent, [()], client, [],
        ClientLifecycleEvents::CLIENT_STOPPING, args, ['frame, 'local], arg0 : [&
        fabric_bindings::Minecraft < 'frame, 'local >] => object_arg!(args, 0usize,
        Minecraft), arg1 : [& fabric_bindings::SynchronizedRecipes < 'frame, 'local >] =>
        object_arg!(args, 1usize, SynchronizedRecipes)
    );
    event_api!(
        ScreenEventsRemove, [()], client, [], ClientLifecycleEvents::CLIENT_STOPPING,
        args, ['frame, 'local], arg0 : [& fabric_bindings::Screen < 'frame, 'local >] =>
        object_arg!(args, 0usize, Screen)
    );
    event_api!(
        ScreenEventsBeforeExtract, [()], client, [],
        ClientLifecycleEvents::CLIENT_STOPPING, args, ['frame, 'local], arg0 : [&
        fabric_bindings::Screen < 'frame, 'local >] => object_arg!(args, 0usize, Screen),
        arg1 : [& fabric_bindings::GuiGraphicsExtractor < 'frame, 'local >] =>
        object_arg!(args, 1usize, GuiGraphicsExtractor)
    );
    event_api!(
        ScreenKeyboardEventsAllowKeyPress, [bool], client, [],
        ClientLifecycleEvents::CLIENT_STOPPING, args, ['frame, 'local], arg0 : [&
        fabric_bindings::Screen < 'frame, 'local >] => object_arg!(args, 0usize, Screen),
        arg1 : [& fabric_bindings::KeyEvent < 'frame, 'local >] => object_arg!(args,
        1usize, KeyEvent)
    );
    event_api!(
        ScreenKeyboardEventsBeforeKeyPress, [()], client, [],
        ClientLifecycleEvents::CLIENT_STOPPING, args, ['frame, 'local], arg0 : [&
        fabric_bindings::Screen < 'frame, 'local >] => object_arg!(args, 0usize, Screen),
        arg1 : [& fabric_bindings::KeyEvent < 'frame, 'local >] => object_arg!(args,
        1usize, KeyEvent)
    );
    event_api!(
        ScreenKeyboardEventsAllowCharType, [bool], client, [],
        ClientLifecycleEvents::CLIENT_STOPPING, args, ['frame, 'local], arg0 : [&
        fabric_bindings::Screen < 'frame, 'local >] => object_arg!(args, 0usize, Screen),
        arg1 : [& fabric_bindings::CharacterEvent < 'frame, 'local >] =>
        object_arg!(args, 1usize, CharacterEvent)
    );
    event_api!(
        ScreenKeyboardEventsBeforeCharType, [()], client, [],
        ClientLifecycleEvents::CLIENT_STOPPING, args, ['frame, 'local], arg0 : [&
        fabric_bindings::Screen < 'frame, 'local >] => object_arg!(args, 0usize, Screen),
        arg1 : [& fabric_bindings::CharacterEvent < 'frame, 'local >] =>
        object_arg!(args, 1usize, CharacterEvent)
    );
    event_api!(
        ScreenMouseEventsAllowMouseClick, [bool], client, [],
        ClientLifecycleEvents::CLIENT_STOPPING, args, ['frame, 'local], arg0 : [&
        fabric_bindings::Screen < 'frame, 'local >] => object_arg!(args, 0usize, Screen),
        arg1 : [& fabric_bindings::MouseButtonEvent < 'frame, 'local >] =>
        object_arg!(args, 1usize, MouseButtonEvent)
    );
    event_api!(
        ScreenMouseEventsBeforeMouseClick, [()], client, [],
        ClientLifecycleEvents::CLIENT_STOPPING, args, ['frame, 'local], arg0 : [&
        fabric_bindings::Screen < 'frame, 'local >] => object_arg!(args, 0usize, Screen),
        arg1 : [& fabric_bindings::MouseButtonEvent < 'frame, 'local >] =>
        object_arg!(args, 1usize, MouseButtonEvent)
    );
    event_api!(
        ScreenMouseEventsAfterMouseClick, [bool], client, [],
        ClientLifecycleEvents::CLIENT_STOPPING, args, ['frame, 'local], arg0 : [&
        fabric_bindings::Screen < 'frame, 'local >] => object_arg!(args, 0usize, Screen),
        arg1 : [& fabric_bindings::MouseButtonEvent < 'frame, 'local >] =>
        object_arg!(args, 1usize, MouseButtonEvent), arg2 : [bool] => matches!(args
        .slots[5], fabric_bindings::Stored::Consumed)
    );
    event_api!(
        ScreenMouseEventsAllowMouseDrag, [bool], client, [],
        ClientLifecycleEvents::CLIENT_STOPPING, args, ['frame, 'local], arg0 : [&
        fabric_bindings::Screen < 'frame, 'local >] => object_arg!(args, 0usize, Screen),
        arg1 : [& fabric_bindings::MouseButtonEvent < 'frame, 'local >] =>
        object_arg!(args, 1usize, MouseButtonEvent), arg2 : [f64] => f64::from_bits(args
        .scalars[0usize] as u64), arg3 : [f64] => f64::from_bits(args.scalars[1usize] as
        u64)
    );
    event_api!(
        ScreenMouseEventsBeforeMouseDrag, [()], client, [],
        ClientLifecycleEvents::CLIENT_STOPPING, args, ['frame, 'local], arg0 : [&
        fabric_bindings::Screen < 'frame, 'local >] => object_arg!(args, 0usize, Screen),
        arg1 : [& fabric_bindings::MouseButtonEvent < 'frame, 'local >] =>
        object_arg!(args, 1usize, MouseButtonEvent), arg2 : [f64] => f64::from_bits(args
        .scalars[0usize] as u64), arg3 : [f64] => f64::from_bits(args.scalars[1usize] as
        u64)
    );
    event_api!(
        ScreenMouseEventsAfterMouseDrag, [bool], client, [],
        ClientLifecycleEvents::CLIENT_STOPPING, args, ['frame, 'local], arg0 : [&
        fabric_bindings::Screen < 'frame, 'local >] => object_arg!(args, 0usize, Screen),
        arg1 : [& fabric_bindings::MouseButtonEvent < 'frame, 'local >] =>
        object_arg!(args, 1usize, MouseButtonEvent), arg2 : [f64] => f64::from_bits(args
        .scalars[0usize] as u64), arg3 : [f64] => f64::from_bits(args.scalars[1usize] as
        u64), arg4 : [bool] => matches!(args.slots[5], fabric_bindings::Stored::Consumed)
    );
    event_api!(
        ScreenMouseEventsAllowMouseScroll, [bool], client, [],
        ClientLifecycleEvents::CLIENT_STOPPING, args, ['frame, 'local], arg0 : [&
        fabric_bindings::Screen < 'frame, 'local >] => object_arg!(args, 0usize, Screen),
        arg1 : [f64] => f64::from_bits(args.scalars[0usize] as u64), arg2 : [f64] =>
        f64::from_bits(args.scalars[1usize] as u64), arg3 : [f64] => f64::from_bits(args
        .scalars[2usize] as u64), arg4 : [f64] => f64::from_bits(args.scalars[3usize] as
        u64)
    );
    event_api!(
        ScreenMouseEventsBeforeMouseScroll, [()], client, [],
        ClientLifecycleEvents::CLIENT_STOPPING, args, ['frame, 'local], arg0 : [&
        fabric_bindings::Screen < 'frame, 'local >] => object_arg!(args, 0usize, Screen),
        arg1 : [f64] => f64::from_bits(args.scalars[0usize] as u64), arg2 : [f64] =>
        f64::from_bits(args.scalars[1usize] as u64), arg3 : [f64] => f64::from_bits(args
        .scalars[2usize] as u64), arg4 : [f64] => f64::from_bits(args.scalars[3usize] as
        u64)
    );
    event_api!(
        ScreenMouseEventsAfterMouseScroll, [bool], client, [],
        ClientLifecycleEvents::CLIENT_STOPPING, args, ['frame, 'local], arg0 : [&
        fabric_bindings::Screen < 'frame, 'local >] => object_arg!(args, 0usize, Screen),
        arg1 : [f64] => f64::from_bits(args.scalars[0usize] as u64), arg2 : [f64] =>
        f64::from_bits(args.scalars[1usize] as u64), arg3 : [f64] => f64::from_bits(args
        .scalars[2usize] as u64), arg4 : [f64] => f64::from_bits(args.scalars[3usize] as
        u64), arg5 : [bool] => matches!(args.slots[5], fabric_bindings::Stored::Consumed)
    );
    pub use super::models::OcclusionModifier;
    pub use super::models::GeometryModifier;
    pub struct BuiltInBlockModelsCallback;
    impl BuiltInBlockModelsCallback {
        ///net.fabricmc.fabric.api.client.rendering.v1.BuiltInBlockModelsCallback.EVENT from fabric-rendering-v1. Callback arguments are `builder`. Policy is `Ordered`. Runs synchronously on the resource preparation worker. Use Send Rust state only. Access to Java objects is disabled.
        pub const EVENT: BuiltInBlockModelsCallbackEvent = BuiltInBlockModelsCallbackEvent(
            Key::new(
                178i32,
                "__rustfabric_use_v2[event.BuiltInBlockModelsCallback.EVENT]__",
            ),
        );
    }
    pub struct ClientBlockEntityEvents;
    impl ClientBlockEntityEvents {
        ///net.fabricmc.fabric.api.client.event.lifecycle.v1.ClientBlockEntityEvents.BLOCK_ENTITY_LOAD from fabric-lifecycle-events-v1. Callback arguments are `blockEntity`, `level`. Policy is `Notify`.
        pub const BLOCK_ENTITY_LOAD: ClientBlockEntityEventsBlockEntityLoad = ClientBlockEntityEventsBlockEntityLoad(
            Key::new(
                28i32,
                "__rustfabric_use_v2[event.ClientBlockEntityEvents.BLOCK_ENTITY_LOAD]__",
            ),
        );
        ///net.fabricmc.fabric.api.client.event.lifecycle.v1.ClientBlockEntityEvents.BLOCK_ENTITY_UNLOAD from fabric-lifecycle-events-v1. Callback arguments are `blockEntity`, `level`. Policy is `Notify`.
        pub const BLOCK_ENTITY_UNLOAD: ClientBlockEntityEventsBlockEntityLoad = ClientBlockEntityEventsBlockEntityLoad(
            Key::new(
                29i32,
                "__rustfabric_use_v2[event.ClientBlockEntityEvents.BLOCK_ENTITY_UNLOAD]__",
            ),
        );
    }
    pub struct ClientChunkEvents;
    impl ClientChunkEvents {
        ///net.fabricmc.fabric.api.client.event.lifecycle.v1.ClientChunkEvents.CHUNK_LOAD from fabric-lifecycle-events-v1. Callback arguments are `level`, `chunk`. Policy is `Notify`.
        pub const CHUNK_LOAD: ClientChunkEventsChunkLoad = ClientChunkEventsChunkLoad(
            Key::new(30i32, "__rustfabric_use_v2[event.ClientChunkEvents.CHUNK_LOAD]__"),
        );
        ///net.fabricmc.fabric.api.client.event.lifecycle.v1.ClientChunkEvents.CHUNK_UNLOAD from fabric-lifecycle-events-v1. Callback arguments are `level`, `chunk`. Policy is `Notify`.
        pub const CHUNK_UNLOAD: ClientChunkEventsChunkLoad = ClientChunkEventsChunkLoad(
            Key::new(
                31i32,
                "__rustfabric_use_v2[event.ClientChunkEvents.CHUNK_UNLOAD]__",
            ),
        );
    }
    pub struct ClientCommandRegistrationCallback;
    impl ClientCommandRegistrationCallback {
        ///net.fabricmc.fabric.api.client.command.v2.ClientCommandRegistrationCallback.EVENT from fabric-command-api-v2. Callback arguments are `dispatcher`, `buildContext`. Policy is `Ordered`.
        pub const EVENT: ClientCommandRegistrationCallbackEvent = ClientCommandRegistrationCallbackEvent(
            Key::new(
                155i32,
                "__rustfabric_use_v2[event.ClientCommandRegistrationCallback.EVENT]__",
            ),
        );
    }
    pub struct ClientConfigurationConnectionEvents;
    impl ClientConfigurationConnectionEvents {
        ///net.fabricmc.fabric.api.client.networking.v1.ClientConfigurationConnectionEvents.INIT from fabric-networking-api-v1. Callback arguments are `listener`, `client`. Policy is `Notify`. Fabric can call this on Netty. Local listeners require `Send + Sync`. Live Java access returns an error off the game thread.
        pub const INIT: ClientConfigurationConnectionEventsInit = ClientConfigurationConnectionEventsInit(
            Key::new(
                88i32,
                "__rustfabric_use_v2[event.ClientConfigurationConnectionEvents.INIT]__",
            ),
        );
        ///net.fabricmc.fabric.api.client.networking.v1.ClientConfigurationConnectionEvents.START from fabric-networking-api-v1. Callback arguments are `listener`, `client`. Policy is `Notify`. Fabric can call this on Netty. Local listeners require `Send + Sync`. Live Java access returns an error off the game thread.
        pub const START: ClientConfigurationConnectionEventsInit = ClientConfigurationConnectionEventsInit(
            Key::new(
                89i32,
                "__rustfabric_use_v2[event.ClientConfigurationConnectionEvents.START]__",
            ),
        );
        ///net.fabricmc.fabric.api.client.networking.v1.ClientConfigurationConnectionEvents.COMPLETE from fabric-networking-api-v1. Callback arguments are `listener`, `client`. Policy is `Notify`.
        pub const COMPLETE: ClientConfigurationConnectionEventsComplete = ClientConfigurationConnectionEventsComplete(
            Key::new(
                90i32,
                "__rustfabric_use_v2[event.ClientConfigurationConnectionEvents.COMPLETE]__",
            ),
        );
        ///net.fabricmc.fabric.api.client.networking.v1.ClientConfigurationConnectionEvents.DISCONNECT from fabric-networking-api-v1. Callback arguments are `listener`, `client`. Policy is `Notify`. Fabric can call this on Netty. Local listeners require `Send + Sync`. Live Java access returns an error off the game thread.
        pub const DISCONNECT: ClientConfigurationConnectionEventsInit = ClientConfigurationConnectionEventsInit(
            Key::new(
                91i32,
                "__rustfabric_use_v2[event.ClientConfigurationConnectionEvents.DISCONNECT]__",
            ),
        );
        ///net.fabricmc.fabric.api.client.networking.v1.ClientConfigurationConnectionEvents.READY from fabric-networking-api-v1. Callback arguments are `listener`, `client`. Policy is `Notify`. Deprecated by Fabric. Prefer `ClientConfigurationConnectionEvents::COMPLETE` in new code. Fabric can call this on Netty. Local listeners require `Send + Sync`. Live Java access returns an error off the game thread.
        pub const READY: ClientConfigurationConnectionEventsInit = ClientConfigurationConnectionEventsInit(
            Key::new(
                121i32,
                "__rustfabric_use_v2[event.ClientConfigurationConnectionEvents.READY]__",
            ),
        );
    }
    pub struct ClientEntityEvents;
    impl ClientEntityEvents {
        ///net.fabricmc.fabric.api.client.event.lifecycle.v1.ClientEntityEvents.ENTITY_LOAD from fabric-lifecycle-events-v1. Callback arguments are `entity`, `level`. Policy is `Notify`.
        pub const ENTITY_LOAD: ClientEntityEventsEntityLoad = ClientEntityEventsEntityLoad(
            Key::new(
                32i32,
                "__rustfabric_use_v2[event.ClientEntityEvents.ENTITY_LOAD]__",
            ),
        );
        ///net.fabricmc.fabric.api.client.event.lifecycle.v1.ClientEntityEvents.ENTITY_UNLOAD from fabric-lifecycle-events-v1. Callback arguments are `entity`, `level`. Policy is `Notify`.
        pub const ENTITY_UNLOAD: ClientEntityEventsEntityLoad = ClientEntityEventsEntityLoad(
            Key::new(
                33i32,
                "__rustfabric_use_v2[event.ClientEntityEvents.ENTITY_UNLOAD]__",
            ),
        );
    }
    pub struct ClientHotbarScrollEvents;
    impl ClientHotbarScrollEvents {
        ///net.fabricmc.fabric.api.event.client.player.ClientHotbarScrollEvents.ALLOW from fabric-events-interaction-v0. Callback arguments are `inventory`, `currentSlot`, `newSlot`, `xOffset`, `yOffset`. Policy is `StopOnFalse`.
        pub const ALLOW: ClientHotbarScrollEventsAllow = ClientHotbarScrollEventsAllow(
            Key::new(
                21i32,
                "__rustfabric_use_v2[event.ClientHotbarScrollEvents.ALLOW]__",
            ),
        );
        ///net.fabricmc.fabric.api.event.client.player.ClientHotbarScrollEvents.BEFORE from fabric-events-interaction-v0. Callback arguments are `inventory`, `currentSlot`, `newSlot`, `xOffset`, `yOffset`. Policy is `Notify`.
        pub const BEFORE: ClientHotbarScrollEventsBefore = ClientHotbarScrollEventsBefore(
            Key::new(
                22i32,
                "__rustfabric_use_v2[event.ClientHotbarScrollEvents.BEFORE]__",
            ),
        );
        ///net.fabricmc.fabric.api.event.client.player.ClientHotbarScrollEvents.AFTER from fabric-events-interaction-v0. Callback arguments are `inventory`, `currentSlot`, `newSlot`, `xOffset`, `yOffset`. Policy is `Notify`.
        pub const AFTER: ClientHotbarScrollEventsBefore = ClientHotbarScrollEventsBefore(
            Key::new(
                23i32,
                "__rustfabric_use_v2[event.ClientHotbarScrollEvents.AFTER]__",
            ),
        );
    }
    pub struct ClientLevelEvents;
    impl ClientLevelEvents {
        ///net.fabricmc.fabric.api.client.event.lifecycle.v1.ClientLevelEvents.AFTER_CLIENT_LEVEL_CHANGE from fabric-lifecycle-events-v1. Callback arguments are `client`, `level`. Policy is `Notify`.
        pub const AFTER_CLIENT_LEVEL_CHANGE: ClientLevelEventsAfterClientLevelChange = ClientLevelEventsAfterClientLevelChange(
            Key::new(
                34i32,
                "__rustfabric_use_v2[event.ClientLevelEvents.AFTER_CLIENT_LEVEL_CHANGE]__",
            ),
        );
    }
    pub struct ClientLifecycleEvents;
    impl ClientLifecycleEvents {
        ///net.fabricmc.fabric.api.client.event.lifecycle.v1.ClientLifecycleEvents.CLIENT_STARTED from fabric-lifecycle-events-v1. Callback arguments are `client`. Policy is `Notify`.
        pub const CLIENT_STARTED: ClientEvent = ClientEvent(
            Key::new(
                35i32,
                "__rustfabric_use_v2[event.ClientLifecycleEvents.CLIENT_STARTED]__",
            ),
        );
        ///net.fabricmc.fabric.api.client.event.lifecycle.v1.ClientLifecycleEvents.CLIENT_STOPPING from fabric-lifecycle-events-v1. Callback arguments are `client`. Policy is `Notify`.
        pub const CLIENT_STOPPING: ClientEvent = ClientEvent(
            Key::new(
                36i32,
                "__rustfabric_use_v2[event.ClientLifecycleEvents.CLIENT_STOPPING]__",
            ),
        );
    }
    pub struct ClientLoginConnectionEvents;
    impl ClientLoginConnectionEvents {
        ///net.fabricmc.fabric.api.client.networking.v1.ClientLoginConnectionEvents.INIT from fabric-networking-api-v1. Callback arguments are `listener`, `client`. Policy is `Notify`. Fabric can call this on Netty. Local listeners require `Send + Sync`. Live Java access returns an error off the game thread.
        pub const INIT: ClientLoginConnectionEventsInit = ClientLoginConnectionEventsInit(
            Key::new(
                122i32,
                "__rustfabric_use_v2[event.ClientLoginConnectionEvents.INIT]__",
            ),
        );
        ///net.fabricmc.fabric.api.client.networking.v1.ClientLoginConnectionEvents.QUERY_START from fabric-networking-api-v1. Callback arguments are `listener`, `client`. Policy is `Notify`. Fabric can call this on Netty. Local listeners require `Send + Sync`. Live Java access returns an error off the game thread.
        pub const QUERY_START: ClientLoginConnectionEventsInit = ClientLoginConnectionEventsInit(
            Key::new(
                123i32,
                "__rustfabric_use_v2[event.ClientLoginConnectionEvents.QUERY_START]__",
            ),
        );
        ///net.fabricmc.fabric.api.client.networking.v1.ClientLoginConnectionEvents.DISCONNECT from fabric-networking-api-v1. Callback arguments are `listener`, `client`. Policy is `Notify`. Fabric can call this on Netty. Local listeners require `Send + Sync`. Live Java access returns an error off the game thread.
        pub const DISCONNECT: ClientLoginConnectionEventsInit = ClientLoginConnectionEventsInit(
            Key::new(
                124i32,
                "__rustfabric_use_v2[event.ClientLoginConnectionEvents.DISCONNECT]__",
            ),
        );
    }
    pub struct ClientPlayConnectionEvents;
    impl ClientPlayConnectionEvents {
        ///net.fabricmc.fabric.api.client.networking.v1.ClientPlayConnectionEvents.INIT from fabric-networking-api-v1. Callback arguments are `listener`, `client`. Policy is `Notify`.
        pub const INIT: ClientPlayConnectionEventsInit = ClientPlayConnectionEventsInit(
            Key::new(
                92i32,
                "__rustfabric_use_v2[event.ClientPlayConnectionEvents.INIT]__",
            ),
        );
        ///net.fabricmc.fabric.api.client.networking.v1.ClientPlayConnectionEvents.JOIN from fabric-networking-api-v1. Callback arguments are `listener`, `sender`, `client`. Policy is `Notify`.
        pub const JOIN: ClientPlayConnectionEventsJoin = ClientPlayConnectionEventsJoin(
            Key::new(
                93i32,
                "__rustfabric_use_v2[event.ClientPlayConnectionEvents.JOIN]__",
            ),
        );
        ///net.fabricmc.fabric.api.client.networking.v1.ClientPlayConnectionEvents.DISCONNECT from fabric-networking-api-v1. Callback arguments are `listener`, `client`. Policy is `Notify`. Fabric can call this on Netty. Local listeners require `Send + Sync`. Live Java access returns an error off the game thread.
        pub const DISCONNECT: ClientPlayConnectionEventsDisconnect = ClientPlayConnectionEventsDisconnect(
            Key::new(
                94i32,
                "__rustfabric_use_v2[event.ClientPlayConnectionEvents.DISCONNECT]__",
            ),
        );
    }
    pub struct ClientPlayerBlockBreakEvents;
    impl ClientPlayerBlockBreakEvents {
        ///net.fabricmc.fabric.api.event.client.player.ClientPlayerBlockBreakEvents.AFTER from fabric-events-interaction-v0. Callback arguments are `level`, `player`, `pos`, `state`. Policy is `Notify`.
        pub const AFTER: ClientPlayerBlockBreakEventsAfter = ClientPlayerBlockBreakEventsAfter(
            Key::new(
                24i32,
                "__rustfabric_use_v2[event.ClientPlayerBlockBreakEvents.AFTER]__",
            ),
        );
    }
    pub struct ClientPreAttackCallback;
    impl ClientPreAttackCallback {
        ///net.fabricmc.fabric.api.event.client.player.ClientPreAttackCallback.EVENT from fabric-events-interaction-v0. Callback arguments are `client`, `player`, `clickCount`. Policy is `StopOnTrue`.
        pub const EVENT: ClientPreAttackCallbackEvent = ClientPreAttackCallbackEvent(
            Key::new(
                114i32,
                "__rustfabric_use_v2[event.ClientPreAttackCallback.EVENT]__",
            ),
        );
    }
    pub struct ClientReceiveMessageEvents;
    impl ClientReceiveMessageEvents {
        ///net.fabricmc.fabric.api.client.message.v1.ClientReceiveMessageEvents.ALLOW_GAME from fabric-message-api-v1. Callback arguments are `message`, `overlay`. Policy is `AllTrue`.
        pub const ALLOW_GAME: ClientReceiveMessageEventsAllowGame = ClientReceiveMessageEventsAllowGame(
            Key::new(
                66i32,
                "__rustfabric_use_v2[event.ClientReceiveMessageEvents.ALLOW_GAME]__",
            ),
        );
        ///net.fabricmc.fabric.api.client.message.v1.ClientReceiveMessageEvents.GAME from fabric-message-api-v1. Callback arguments are `message`, `overlay`. Policy is `Notify`.
        pub const GAME: ClientReceiveMessageEventsGame = ClientReceiveMessageEventsGame(
            Key::new(
                67i32,
                "__rustfabric_use_v2[event.ClientReceiveMessageEvents.GAME]__",
            ),
        );
        ///net.fabricmc.fabric.api.client.message.v1.ClientReceiveMessageEvents.GAME_CANCELED from fabric-message-api-v1. Callback arguments are `message`, `overlay`. Policy is `Notify`.
        pub const GAME_CANCELED: ClientReceiveMessageEventsGame = ClientReceiveMessageEventsGame(
            Key::new(
                68i32,
                "__rustfabric_use_v2[event.ClientReceiveMessageEvents.GAME_CANCELED]__",
            ),
        );
        ///net.fabricmc.fabric.api.client.message.v1.ClientReceiveMessageEvents.ALLOW_TITLE from fabric-message-api-v1. Callback arguments are `title`. Policy is `AllTrue`.
        pub const ALLOW_TITLE: ClientReceiveMessageEventsAllowTitle = ClientReceiveMessageEventsAllowTitle(
            Key::new(
                69i32,
                "__rustfabric_use_v2[event.ClientReceiveMessageEvents.ALLOW_TITLE]__",
            ),
        );
        ///net.fabricmc.fabric.api.client.message.v1.ClientReceiveMessageEvents.TITLE from fabric-message-api-v1. Callback arguments are `title`. Policy is `Notify`.
        pub const TITLE: ClientReceiveMessageEventsTitle = ClientReceiveMessageEventsTitle(
            Key::new(
                70i32,
                "__rustfabric_use_v2[event.ClientReceiveMessageEvents.TITLE]__",
            ),
        );
        ///net.fabricmc.fabric.api.client.message.v1.ClientReceiveMessageEvents.TITLE_CANCELED from fabric-message-api-v1. Callback arguments are `title`. Policy is `Notify`.
        pub const TITLE_CANCELED: ClientReceiveMessageEventsTitle = ClientReceiveMessageEventsTitle(
            Key::new(
                71i32,
                "__rustfabric_use_v2[event.ClientReceiveMessageEvents.TITLE_CANCELED]__",
            ),
        );
        ///net.fabricmc.fabric.api.client.message.v1.ClientReceiveMessageEvents.ALLOW_SUBTITLE from fabric-message-api-v1. Callback arguments are `subtitle`. Policy is `AllTrue`.
        pub const ALLOW_SUBTITLE: ClientReceiveMessageEventsAllowTitle = ClientReceiveMessageEventsAllowTitle(
            Key::new(
                72i32,
                "__rustfabric_use_v2[event.ClientReceiveMessageEvents.ALLOW_SUBTITLE]__",
            ),
        );
        ///net.fabricmc.fabric.api.client.message.v1.ClientReceiveMessageEvents.SUBTITLE from fabric-message-api-v1. Callback arguments are `subtitle`. Policy is `Notify`.
        pub const SUBTITLE: ClientReceiveMessageEventsTitle = ClientReceiveMessageEventsTitle(
            Key::new(
                73i32,
                "__rustfabric_use_v2[event.ClientReceiveMessageEvents.SUBTITLE]__",
            ),
        );
        ///net.fabricmc.fabric.api.client.message.v1.ClientReceiveMessageEvents.SUBTITLE_CANCELED from fabric-message-api-v1. Callback arguments are `subtitle`. Policy is `Notify`.
        pub const SUBTITLE_CANCELED: ClientReceiveMessageEventsTitle = ClientReceiveMessageEventsTitle(
            Key::new(
                74i32,
                "__rustfabric_use_v2[event.ClientReceiveMessageEvents.SUBTITLE_CANCELED]__",
            ),
        );
        ///net.fabricmc.fabric.api.client.message.v1.ClientReceiveMessageEvents.CLEAR_TITLES from fabric-message-api-v1. Callback arguments are `resetTimes`. Policy is `Notify`.
        pub const CLEAR_TITLES: ClientReceiveMessageEventsClearTitles = ClientReceiveMessageEventsClearTitles(
            Key::new(
                75i32,
                "__rustfabric_use_v2[event.ClientReceiveMessageEvents.CLEAR_TITLES]__",
            ),
        );
        ///net.fabricmc.fabric.api.client.message.v1.ClientReceiveMessageEvents.ALLOW_CHAT from fabric-message-api-v1. Callback arguments are `message`, `playerChatMessage`, `sender`, `boundChatType`, `timeStamp`. Policy is `AllTrue`.
        pub const ALLOW_CHAT: ClientReceiveMessageEventsAllowChat = ClientReceiveMessageEventsAllowChat(
            Key::new(
                136i32,
                "__rustfabric_use_v2[event.ClientReceiveMessageEvents.ALLOW_CHAT]__",
            ),
        );
        ///net.fabricmc.fabric.api.client.message.v1.ClientReceiveMessageEvents.CHAT from fabric-message-api-v1. Callback arguments are `message`, `playerChatMessage`, `sender`, `boundChatType`, `timeStamp`. Policy is `Notify`.
        pub const CHAT: ClientReceiveMessageEventsChat = ClientReceiveMessageEventsChat(
            Key::new(
                137i32,
                "__rustfabric_use_v2[event.ClientReceiveMessageEvents.CHAT]__",
            ),
        );
        ///net.fabricmc.fabric.api.client.message.v1.ClientReceiveMessageEvents.CHAT_CANCELED from fabric-message-api-v1. Callback arguments are `message`, `playerChatMessage`, `sender`, `boundChatType`, `timeStamp`. Policy is `Notify`.
        pub const CHAT_CANCELED: ClientReceiveMessageEventsChat = ClientReceiveMessageEventsChat(
            Key::new(
                138i32,
                "__rustfabric_use_v2[event.ClientReceiveMessageEvents.CHAT_CANCELED]__",
            ),
        );
        ///net.fabricmc.fabric.api.client.message.v1.ClientReceiveMessageEvents.MODIFY_GAME from fabric-message-api-v1. Callback arguments are `message`, `overlay`. Policy is `ChainComponent`.
        pub const MODIFY_GAME: ClientReceiveMessageEventsModifyGame = ClientReceiveMessageEventsModifyGame(
            Key::new(
                158i32,
                "__rustfabric_use_v2[event.ClientReceiveMessageEvents.MODIFY_GAME]__",
            ),
        );
        ///net.fabricmc.fabric.api.client.message.v1.ClientReceiveMessageEvents.MODIFY_TITLE from fabric-message-api-v1. Callback arguments are `title`. Policy is `ChainComponent`.
        pub const MODIFY_TITLE: ClientReceiveMessageEventsModifyTitle = ClientReceiveMessageEventsModifyTitle(
            Key::new(
                159i32,
                "__rustfabric_use_v2[event.ClientReceiveMessageEvents.MODIFY_TITLE]__",
            ),
        );
        ///net.fabricmc.fabric.api.client.message.v1.ClientReceiveMessageEvents.MODIFY_SUBTITLE from fabric-message-api-v1. Callback arguments are `subtitle`. Policy is `ChainComponent`.
        pub const MODIFY_SUBTITLE: ClientReceiveMessageEventsModifyTitle = ClientReceiveMessageEventsModifyTitle(
            Key::new(
                160i32,
                "__rustfabric_use_v2[event.ClientReceiveMessageEvents.MODIFY_SUBTITLE]__",
            ),
        );
    }
    pub struct ClientRecipeSynchronizedEvent;
    impl ClientRecipeSynchronizedEvent {
        ///net.fabricmc.fabric.api.client.recipe.v1.sync.ClientRecipeSynchronizedEvent.EVENT from fabric-recipe-api-v1. Callback arguments are `client`, `recipes`. Policy is `Ordered`.
        pub const EVENT: ClientRecipeSynchronizedEventEvent = ClientRecipeSynchronizedEventEvent(
            Key::new(
                188i32,
                "__rustfabric_use_v2[event.ClientRecipeSynchronizedEvent.EVENT]__",
            ),
        );
    }
    pub struct ClientSendMessageEvents;
    impl ClientSendMessageEvents {
        ///net.fabricmc.fabric.api.client.message.v1.ClientSendMessageEvents.ALLOW_CHAT from fabric-message-api-v1. Callback arguments are `message`. Policy is `StopOnFalse`.
        pub const ALLOW_CHAT: ClientSendMessageEventsAllowChat = ClientSendMessageEventsAllowChat(
            Key::new(
                76i32,
                "__rustfabric_use_v2[event.ClientSendMessageEvents.ALLOW_CHAT]__",
            ),
        );
        ///net.fabricmc.fabric.api.client.message.v1.ClientSendMessageEvents.ALLOW_COMMAND from fabric-message-api-v1. Callback arguments are `command`. Policy is `StopOnFalse`.
        pub const ALLOW_COMMAND: ClientSendMessageEventsAllowChat = ClientSendMessageEventsAllowChat(
            Key::new(
                77i32,
                "__rustfabric_use_v2[event.ClientSendMessageEvents.ALLOW_COMMAND]__",
            ),
        );
        ///net.fabricmc.fabric.api.client.message.v1.ClientSendMessageEvents.CHAT from fabric-message-api-v1. Callback arguments are `message`. Policy is `Notify`.
        pub const CHAT: ClientSendMessageEventsChat = ClientSendMessageEventsChat(
            Key::new(78i32, "__rustfabric_use_v2[event.ClientSendMessageEvents.CHAT]__"),
        );
        ///net.fabricmc.fabric.api.client.message.v1.ClientSendMessageEvents.COMMAND from fabric-message-api-v1. Callback arguments are `command`. Policy is `Notify`.
        pub const COMMAND: ClientSendMessageEventsChat = ClientSendMessageEventsChat(
            Key::new(
                79i32,
                "__rustfabric_use_v2[event.ClientSendMessageEvents.COMMAND]__",
            ),
        );
        ///net.fabricmc.fabric.api.client.message.v1.ClientSendMessageEvents.CHAT_CANCELED from fabric-message-api-v1. Callback arguments are `message`. Policy is `Notify`.
        pub const CHAT_CANCELED: ClientSendMessageEventsChat = ClientSendMessageEventsChat(
            Key::new(
                80i32,
                "__rustfabric_use_v2[event.ClientSendMessageEvents.CHAT_CANCELED]__",
            ),
        );
        ///net.fabricmc.fabric.api.client.message.v1.ClientSendMessageEvents.COMMAND_CANCELED from fabric-message-api-v1. Callback arguments are `command`. Policy is `Notify`.
        pub const COMMAND_CANCELED: ClientSendMessageEventsChat = ClientSendMessageEventsChat(
            Key::new(
                81i32,
                "__rustfabric_use_v2[event.ClientSendMessageEvents.COMMAND_CANCELED]__",
            ),
        );
        ///net.fabricmc.fabric.api.client.message.v1.ClientSendMessageEvents.MODIFY_CHAT from fabric-message-api-v1. Callback arguments are `message`. Policy is `ChainText`.
        pub const MODIFY_CHAT: MessageModifier = MessageModifier(
            Key::new(
                156i32,
                "__rustfabric_use_v2[event.ClientSendMessageEvents.MODIFY_CHAT]__",
            ),
        );
        ///net.fabricmc.fabric.api.client.message.v1.ClientSendMessageEvents.MODIFY_COMMAND from fabric-message-api-v1. Callback arguments are `command`. Policy is `ChainText`.
        pub const MODIFY_COMMAND: MessageModifier = MessageModifier(
            Key::new(
                157i32,
                "__rustfabric_use_v2[event.ClientSendMessageEvents.MODIFY_COMMAND]__",
            ),
        );
    }
    pub struct ClientTickEvents;
    impl ClientTickEvents {
        ///net.fabricmc.fabric.api.client.event.lifecycle.v1.ClientTickEvents.START_CLIENT_TICK from fabric-lifecycle-events-v1. Callback arguments are `client`. Policy is `Notify`.
        pub const START_CLIENT_TICK: tick::Tick<37i32, ClientEvent> = tick::Tick::new();
        ///net.fabricmc.fabric.api.client.event.lifecycle.v1.ClientTickEvents.END_CLIENT_TICK from fabric-lifecycle-events-v1. Callback arguments are `client`. Policy is `Notify`.
        pub const END_CLIENT_TICK: tick::Tick<38i32, ClientEvent> = tick::Tick::new();
        ///net.fabricmc.fabric.api.client.event.lifecycle.v1.ClientTickEvents.START_LEVEL_TICK from fabric-lifecycle-events-v1. Callback arguments are `level`. Policy is `Notify`.
        pub const START_LEVEL_TICK: tick::Tick<39i32, ClientTickEventsStartLevelTick> = tick::Tick::new();
        ///net.fabricmc.fabric.api.client.event.lifecycle.v1.ClientTickEvents.END_LEVEL_TICK from fabric-lifecycle-events-v1. Callback arguments are `level`. Policy is `Notify`.
        pub const END_LEVEL_TICK: tick::Tick<40i32, ClientTickEventsStartLevelTick> = tick::Tick::new();
    }
    pub struct ClientTooltipComponentCallback;
    impl ClientTooltipComponentCallback {
        ///net.fabricmc.fabric.api.client.rendering.v1.ClientTooltipComponentCallback.EVENT from fabric-rendering-v1. Callback arguments are `component`. Policy is `FirstTooltip`. Synchronous, on the Minecraft client thread only.
        pub const EVENT: ClientTooltipComponentCallbackEvent = ClientTooltipComponentCallbackEvent(
            Key::new(
                179i32,
                "__rustfabric_use_v2[event.ClientTooltipComponentCallback.EVENT]__",
            ),
        );
    }
    pub struct ExtractItemDecorationsCallback;
    impl ExtractItemDecorationsCallback {
        ///net.fabricmc.fabric.api.client.rendering.v1.ExtractItemDecorationsCallback.EVENT from fabric-rendering-v1. Callback arguments are `graphics`, `font`, `stack`, `x`, `y`. Policy is `Ordered`. Synchronous, on the Minecraft client thread only.
        pub const EVENT: ExtractItemDecorationsCallbackEvent = ExtractItemDecorationsCallbackEvent(
            Key::new(
                180i32,
                "__rustfabric_use_v2[event.ExtractItemDecorationsCallback.EVENT]__",
            ),
        );
    }
    pub struct InvalidateRenderStateCallback;
    impl InvalidateRenderStateCallback {
        ///net.fabricmc.fabric.api.client.rendering.v1.InvalidateRenderStateCallback.EVENT from fabric-rendering-v1. Callback arguments are . Policy is `Ordered`. Synchronous, on the Minecraft client thread only.
        pub const EVENT: InvalidateRenderStateCallbackEvent = InvalidateRenderStateCallbackEvent(
            Key::new(
                181i32,
                "__rustfabric_use_v2[event.InvalidateRenderStateCallback.EVENT]__",
            ),
        );
    }
    pub struct ItemTooltipCallback;
    impl ItemTooltipCallback {
        ///net.fabricmc.fabric.api.client.item.v1.ItemTooltipCallback.EVENT from fabric-item-api-v1. Callback arguments are `stack`, `tooltipContext`, `tooltipFlag`, `lines`. Policy is `Ordered`.
        pub const EVENT: ItemTooltipCallbackEvent = ItemTooltipCallbackEvent(
            Key::new(149i32, "__rustfabric_use_v2[event.ItemTooltipCallback.EVENT]__"),
        );
    }
    pub struct LevelExtractionEvents;
    impl LevelExtractionEvents {
        ///net.fabricmc.fabric.api.client.rendering.v1.level.LevelExtractionEvents.AFTER_BLOCK_OUTLINE_EXTRACTION from fabric-rendering-v1. Callback arguments are `context`, `result`. Policy is `Ordered`. Synchronous, on the Minecraft client thread only.
        pub const AFTER_BLOCK_OUTLINE_EXTRACTION: LevelExtractionEventsAfterBlockOutlineExtraction = LevelExtractionEventsAfterBlockOutlineExtraction(
            Key::new(
                163i32,
                "__rustfabric_use_v2[event.LevelExtractionEvents.AFTER_BLOCK_OUTLINE_EXTRACTION]__",
            ),
        );
        ///net.fabricmc.fabric.api.client.rendering.v1.level.LevelExtractionEvents.END_EXTRACTION from fabric-rendering-v1. Callback arguments are `context`. Policy is `Ordered`. Synchronous, on the Minecraft client thread only.
        pub const END_EXTRACTION: LevelExtractionEventsEndExtraction = LevelExtractionEventsEndExtraction(
            Key::new(
                164i32,
                "__rustfabric_use_v2[event.LevelExtractionEvents.END_EXTRACTION]__",
            ),
        );
    }
    pub struct LevelRenderEvents;
    impl LevelRenderEvents {
        ///Alias of [`LevelExtractionEvents::AFTER_BLOCK_OUTLINE_EXTRACTION`]. Both fields share one ordered listener list.
        pub const AFTER_BLOCK_OUTLINE_EXTRACTION: LevelExtractionEventsAfterBlockOutlineExtraction = LevelExtractionEvents::AFTER_BLOCK_OUTLINE_EXTRACTION;
        ///Alias of [`LevelExtractionEvents::END_EXTRACTION`]. Both fields share one ordered listener list.
        pub const END_EXTRACTION: LevelExtractionEventsEndExtraction = LevelExtractionEvents::END_EXTRACTION;
        ///net.fabricmc.fabric.api.client.rendering.v1.level.LevelRenderEvents.BEFORE_BLOCK_OUTLINE from fabric-rendering-v1. Callback arguments are `context`, `outlineRenderState`. Policy is `AllTrue`. Synchronous, on the Minecraft client thread only.
        pub const BEFORE_BLOCK_OUTLINE: LevelRenderEventsBeforeBlockOutline = LevelRenderEventsBeforeBlockOutline(
            Key::new(
                165i32,
                "__rustfabric_use_v2[event.LevelRenderEvents.BEFORE_BLOCK_OUTLINE]__",
            ),
        );
        ///net.fabricmc.fabric.api.client.rendering.v1.level.LevelRenderEvents.BEFORE_GIZMOS from fabric-rendering-v1. Callback arguments are `context`. Policy is `Ordered`. Synchronous, on the Minecraft client thread only.
        pub const BEFORE_GIZMOS: LevelRenderEventsBeforeGizmos = LevelRenderEventsBeforeGizmos(
            Key::new(
                166i32,
                "__rustfabric_use_v2[event.LevelRenderEvents.BEFORE_GIZMOS]__",
            ),
        );
        ///net.fabricmc.fabric.api.client.rendering.v1.level.LevelRenderEvents.COLLECT_SUBMITS from fabric-rendering-v1. Callback arguments are `context`. Policy is `Ordered`. Synchronous, on the Minecraft client thread only.
        pub const COLLECT_SUBMITS: LevelRenderEventsBeforeGizmos = LevelRenderEventsBeforeGizmos(
            Key::new(
                167i32,
                "__rustfabric_use_v2[event.LevelRenderEvents.COLLECT_SUBMITS]__",
            ),
        );
        ///net.fabricmc.fabric.api.client.rendering.v1.level.LevelRenderEvents.BEFORE_RENDER_PASS from fabric-rendering-v1. Callback arguments are `context`. Policy is `Ordered`. Synchronous, on the Minecraft client thread only.
        pub const BEFORE_RENDER_PASS: LevelRenderEventsBeforeRenderPass = LevelRenderEventsBeforeRenderPass(
            Key::new(
                168i32,
                "__rustfabric_use_v2[event.LevelRenderEvents.BEFORE_RENDER_PASS]__",
            ),
        );
        ///net.fabricmc.fabric.api.client.rendering.v1.level.LevelRenderEvents.START_MAIN from fabric-rendering-v1. Callback arguments are `context`. Policy is `Ordered`. Synchronous, on the Minecraft client thread only.
        pub const START_MAIN: LevelRenderEventsStartMain = LevelRenderEventsStartMain(
            Key::new(169i32, "__rustfabric_use_v2[event.LevelRenderEvents.START_MAIN]__"),
        );
        ///net.fabricmc.fabric.api.client.rendering.v1.level.LevelRenderEvents.AFTER_OPAQUE_TERRAIN from fabric-rendering-v1. Callback arguments are `context`. Policy is `Ordered`. Synchronous, on the Minecraft client thread only.
        pub const AFTER_OPAQUE_TERRAIN: LevelRenderEventsStartMain = LevelRenderEventsStartMain(
            Key::new(
                170i32,
                "__rustfabric_use_v2[event.LevelRenderEvents.AFTER_OPAQUE_TERRAIN]__",
            ),
        );
        ///net.fabricmc.fabric.api.client.rendering.v1.level.LevelRenderEvents.AFTER_SOLID_FEATURES from fabric-rendering-v1. Callback arguments are `context`. Policy is `Ordered`. Synchronous, on the Minecraft client thread only.
        pub const AFTER_SOLID_FEATURES: LevelRenderEventsStartMain = LevelRenderEventsStartMain(
            Key::new(
                171i32,
                "__rustfabric_use_v2[event.LevelRenderEvents.AFTER_SOLID_FEATURES]__",
            ),
        );
        ///net.fabricmc.fabric.api.client.rendering.v1.level.LevelRenderEvents.AFTER_TRANSLUCENT_FEATURES from fabric-rendering-v1. Callback arguments are `context`. Policy is `Ordered`. Synchronous, on the Minecraft client thread only.
        pub const AFTER_TRANSLUCENT_FEATURES: LevelRenderEventsAfterTranslucentFeatures = LevelRenderEventsAfterTranslucentFeatures(
            Key::new(
                172i32,
                "__rustfabric_use_v2[event.LevelRenderEvents.AFTER_TRANSLUCENT_FEATURES]__",
            ),
        );
        ///net.fabricmc.fabric.api.client.rendering.v1.level.LevelRenderEvents.BEFORE_TRANSLUCENT_TERRAIN from fabric-rendering-v1. Callback arguments are `context`. Policy is `Ordered`. Synchronous, on the Minecraft client thread only.
        pub const BEFORE_TRANSLUCENT_TERRAIN: LevelRenderEventsAfterTranslucentFeatures = LevelRenderEventsAfterTranslucentFeatures(
            Key::new(
                173i32,
                "__rustfabric_use_v2[event.LevelRenderEvents.BEFORE_TRANSLUCENT_TERRAIN]__",
            ),
        );
        ///net.fabricmc.fabric.api.client.rendering.v1.level.LevelRenderEvents.AFTER_TRANSLUCENT_TERRAIN from fabric-rendering-v1. Callback arguments are `context`. Policy is `Ordered`. Synchronous, on the Minecraft client thread only.
        pub const AFTER_TRANSLUCENT_TERRAIN: LevelRenderEventsAfterTranslucentFeatures = LevelRenderEventsAfterTranslucentFeatures(
            Key::new(
                174i32,
                "__rustfabric_use_v2[event.LevelRenderEvents.AFTER_TRANSLUCENT_TERRAIN]__",
            ),
        );
        ///net.fabricmc.fabric.api.client.rendering.v1.level.LevelRenderEvents.END_MAIN from fabric-rendering-v1. Callback arguments are `context`. Policy is `Ordered`. Synchronous, on the Minecraft client thread only.
        pub const END_MAIN: LevelRenderEventsStartMain = LevelRenderEventsStartMain(
            Key::new(175i32, "__rustfabric_use_v2[event.LevelRenderEvents.END_MAIN]__"),
        );
        ///net.fabricmc.fabric.api.client.rendering.v1.level.LevelRenderEvents.AFTER_RENDER_PASS from fabric-rendering-v1. Callback arguments are `context`. Policy is `Ordered`. Synchronous, on the Minecraft client thread only.
        pub const AFTER_RENDER_PASS: LevelRenderEventsBeforeRenderPass = LevelRenderEventsBeforeRenderPass(
            Key::new(
                176i32,
                "__rustfabric_use_v2[event.LevelRenderEvents.AFTER_RENDER_PASS]__",
            ),
        );
    }
    pub struct LivingEntityFeatureRenderEvents;
    impl LivingEntityFeatureRenderEvents {
        ///net.fabricmc.fabric.api.client.rendering.v1.LivingEntityFeatureRenderEvents.ALLOW_CAPE_RENDER from fabric-rendering-v1. Callback arguments are `state`. Policy is `StopOnFalse`. Synchronous, on the Minecraft client thread only.
        pub const ALLOW_CAPE_RENDER: LivingEntityFeatureRenderEventsAllowCapeRender = LivingEntityFeatureRenderEventsAllowCapeRender(
            Key::new(
                177i32,
                "__rustfabric_use_v2[event.LivingEntityFeatureRenderEvents.ALLOW_CAPE_RENDER]__",
            ),
        );
    }
    pub struct LivingEntityRenderLayerRegistrationCallback;
    impl LivingEntityRenderLayerRegistrationCallback {
        ///net.fabricmc.fabric.api.client.rendering.v1.LivingEntityRenderLayerRegistrationCallback.EVENT from fabric-rendering-v1. Callback arguments are `entityType`, `entityRenderer`, `registrationHelper`, `context`. Policy is `Ordered`. Synchronous, on the Minecraft client thread only.
        pub const EVENT: LivingEntityRenderLayerRegistrationCallbackEvent = LivingEntityRenderLayerRegistrationCallbackEvent(
            Key::new(
                182i32,
                "__rustfabric_use_v2[event.LivingEntityRenderLayerRegistrationCallback.EVENT]__",
            ),
        );
    }
    pub struct ModelLoadingPlugin;
    impl ModelLoadingPlugin {
        ///net.fabricmc.fabric.api.client.model.loading.v1.ModelLoadingPlugin$Context.modifyModelOnLoad from fabric-model-loading-api-v1. Callback arguments are `id` and the previous Rust decision. Policy is `ModelOcclusion`. Register during client initialization. Runs on the resource loading thread, in the default phase. Receives no live Java objects.
        pub const MODIFY_MODEL_ON_LOAD: OcclusionModifier = OcclusionModifier(
            Key::new(
                226i32,
                "__rustfabric_use_v2[event.ModelLoadingPlugin.MODIFY_MODEL_ON_LOAD]__",
            ),
        );
        ///net.fabricmc.fabric.api.client.model.loading.v1.ModelLoadingPlugin$Context.modifyBlockModelOnLoad from fabric-model-loading-api-v1. Callback arguments are `id` and the previous Rust decision. Policy is `ModelGeometry`. Register during client initialization. Runs on the resource loading thread, in the default phase. Receives no live Java objects.
        pub const MODIFY_BLOCK_MODEL_ON_LOAD: GeometryModifier = GeometryModifier(
            Key::new(
                227i32,
                "__rustfabric_use_v2[event.ModelLoadingPlugin.MODIFY_BLOCK_MODEL_ON_LOAD]__",
            ),
        );
        ///net.fabricmc.fabric.api.client.model.loading.v1.ModelLoadingPlugin$Context.modifyBlockModelBeforeBake from fabric-model-loading-api-v1. Callback arguments are `id` and the previous Rust decision. Policy is `ModelGeometry`. Register during client initialization. Runs on the resource loading thread, in the default phase. Receives no live Java objects.
        pub const MODIFY_BLOCK_MODEL_BEFORE_BAKE: GeometryModifier = GeometryModifier(
            Key::new(
                228i32,
                "__rustfabric_use_v2[event.ModelLoadingPlugin.MODIFY_BLOCK_MODEL_BEFORE_BAKE]__",
            ),
        );
        ///net.fabricmc.fabric.api.client.model.loading.v1.ModelLoadingPlugin$Context.modifyBlockModelAfterBake from fabric-model-loading-api-v1. Callback arguments are `id` and the previous Rust decision. Policy is `ModelGeometry`. Register during client initialization. Runs on the resource loading thread, in the default phase. Receives no live Java objects.
        pub const MODIFY_BLOCK_MODEL_AFTER_BAKE: GeometryModifier = GeometryModifier(
            Key::new(
                229i32,
                "__rustfabric_use_v2[event.ModelLoadingPlugin.MODIFY_BLOCK_MODEL_AFTER_BAKE]__",
            ),
        );
        ///net.fabricmc.fabric.api.client.model.loading.v1.ModelLoadingPlugin$Context.modifyItemModelOnLoad from fabric-model-loading-api-v1. Callback arguments are `id` and the previous Rust decision. Policy is `ModelGeometry`. Register during client initialization. Runs on the resource loading thread, in the default phase. Receives no live Java objects.
        pub const MODIFY_ITEM_MODEL_ON_LOAD: GeometryModifier = GeometryModifier(
            Key::new(
                230i32,
                "__rustfabric_use_v2[event.ModelLoadingPlugin.MODIFY_ITEM_MODEL_ON_LOAD]__",
            ),
        );
        ///net.fabricmc.fabric.api.client.model.loading.v1.ModelLoadingPlugin$Context.modifyItemModelBeforeBake from fabric-model-loading-api-v1. Callback arguments are `id` and the previous Rust decision. Policy is `ModelGeometry`. Register during client initialization. Runs on the resource loading thread, in the default phase. Receives no live Java objects.
        pub const MODIFY_ITEM_MODEL_BEFORE_BAKE: GeometryModifier = GeometryModifier(
            Key::new(
                231i32,
                "__rustfabric_use_v2[event.ModelLoadingPlugin.MODIFY_ITEM_MODEL_BEFORE_BAKE]__",
            ),
        );
        ///net.fabricmc.fabric.api.client.model.loading.v1.ModelLoadingPlugin$Context.modifyItemModelAfterBake from fabric-model-loading-api-v1. Callback arguments are `id` and the previous Rust decision. Policy is `ModelGeometry`. Register during client initialization. Runs on the resource loading thread, in the default phase. Receives no live Java objects.
        pub const MODIFY_ITEM_MODEL_AFTER_BAKE: GeometryModifier = GeometryModifier(
            Key::new(
                232i32,
                "__rustfabric_use_v2[event.ModelLoadingPlugin.MODIFY_ITEM_MODEL_AFTER_BAKE]__",
            ),
        );
    }
    pub struct ParticleRenderEvents;
    impl ParticleRenderEvents {
        ///net.fabricmc.fabric.api.client.particle.v1.ParticleRenderEvents.ALLOW_TERRAIN_PARTICLE_TINT from fabric-particles-v1. Callback arguments are `state`, `level`, `pos`. Policy is `StopOnFalse`.
        pub const ALLOW_TERRAIN_PARTICLE_TINT: ParticleRenderEventsAllowTerrainParticleTint = ParticleRenderEventsAllowTerrainParticleTint(
            Key::new(
                187i32,
                "__rustfabric_use_v2[event.ParticleRenderEvents.ALLOW_TERRAIN_PARTICLE_TINT]__",
            ),
        );
    }
    pub struct ScreenEvents;
    impl ScreenEvents {
        ///net.fabricmc.fabric.api.client.screen.v1.ScreenEvents.BEFORE_INIT from fabric-screen-api-v1. Callback arguments are `client`, `screen`, `scaledWidth`, `scaledHeight`. Policy is `Notify`.
        pub const BEFORE_INIT: ScreenEventsBeforeInit = ScreenEventsBeforeInit(
            Key::new(103i32, "__rustfabric_use_v2[event.ScreenEvents.BEFORE_INIT]__"),
        );
        ///net.fabricmc.fabric.api.client.screen.v1.ScreenEvents.AFTER_INIT from fabric-screen-api-v1. Callback arguments are `client`, `screen`, `scaledWidth`, `scaledHeight`. Policy is `Notify`.
        pub const AFTER_INIT: ScreenEventsBeforeInit = ScreenEventsBeforeInit(
            Key::new(104i32, "__rustfabric_use_v2[event.ScreenEvents.AFTER_INIT]__"),
        );
        ///net.fabricmc.fabric.api.client.screen.v1.ScreenEvents.remove from fabric-screen-api-v1. Callback arguments are `screen`. Policy is `Ordered`. Runs on the client thread. Each screen subscribes at its next initialization or resize.
        pub const REMOVE: ScreenEventsRemove = ScreenEventsRemove(
            Key::new(198i32, "__rustfabric_use_v2[event.ScreenEvents.REMOVE]__"),
        );
        ///net.fabricmc.fabric.api.client.screen.v1.ScreenEvents.beforeExtract from fabric-screen-api-v1. Callback arguments are `screen`, `graphics`. Policy is `Ordered`. Runs on the client thread. Each screen subscribes at its next initialization or resize.
        pub const BEFORE_EXTRACT: ScreenEventsBeforeExtract = ScreenEventsBeforeExtract(
            Key::new(199i32, "__rustfabric_use_v2[event.ScreenEvents.BEFORE_EXTRACT]__"),
        );
        ///net.fabricmc.fabric.api.client.screen.v1.ScreenEvents.afterBackground from fabric-screen-api-v1. Callback arguments are `screen`, `graphics`. Policy is `Ordered`. Runs on the client thread. Each screen subscribes at its next initialization or resize.
        pub const AFTER_BACKGROUND: ScreenEventsBeforeExtract = ScreenEventsBeforeExtract(
            Key::new(
                200i32,
                "__rustfabric_use_v2[event.ScreenEvents.AFTER_BACKGROUND]__",
            ),
        );
        ///net.fabricmc.fabric.api.client.screen.v1.ScreenEvents.afterForeground from fabric-screen-api-v1. Callback arguments are `screen`, `graphics`. Policy is `Ordered`. Runs on the client thread. Each screen subscribes at its next initialization or resize.
        pub const AFTER_FOREGROUND: ScreenEventsBeforeExtract = ScreenEventsBeforeExtract(
            Key::new(
                201i32,
                "__rustfabric_use_v2[event.ScreenEvents.AFTER_FOREGROUND]__",
            ),
        );
        ///net.fabricmc.fabric.api.client.screen.v1.ScreenEvents.afterExtract from fabric-screen-api-v1. Callback arguments are `screen`, `graphics`. Policy is `Ordered`. Runs on the client thread. Each screen subscribes at its next initialization or resize.
        pub const AFTER_EXTRACT: ScreenEventsBeforeExtract = ScreenEventsBeforeExtract(
            Key::new(202i32, "__rustfabric_use_v2[event.ScreenEvents.AFTER_EXTRACT]__"),
        );
        ///net.fabricmc.fabric.api.client.screen.v1.ScreenEvents.beforeTick from fabric-screen-api-v1. Callback arguments are `screen`. Policy is `Ordered`. Runs on the client thread. Each screen subscribes at its next initialization or resize.
        pub const BEFORE_TICK: ScreenEventsRemove = ScreenEventsRemove(
            Key::new(203i32, "__rustfabric_use_v2[event.ScreenEvents.BEFORE_TICK]__"),
        );
        ///net.fabricmc.fabric.api.client.screen.v1.ScreenEvents.afterTick from fabric-screen-api-v1. Callback arguments are `screen`. Policy is `Ordered`. Runs on the client thread. Each screen subscribes at its next initialization or resize.
        pub const AFTER_TICK: ScreenEventsRemove = ScreenEventsRemove(
            Key::new(204i32, "__rustfabric_use_v2[event.ScreenEvents.AFTER_TICK]__"),
        );
    }
    pub struct ScreenKeyboardEvents;
    impl ScreenKeyboardEvents {
        ///net.fabricmc.fabric.api.client.screen.v1.ScreenKeyboardEvents.allowKeyPress from fabric-screen-api-v1. Callback arguments are `screen`, `event`. Policy is `StopOnFalse`. Runs on the client thread. Each screen subscribes at its next initialization or resize.
        pub const ALLOW_KEY_PRESS: ScreenKeyboardEventsAllowKeyPress = ScreenKeyboardEventsAllowKeyPress(
            Key::new(
                205i32,
                "__rustfabric_use_v2[event.ScreenKeyboardEvents.ALLOW_KEY_PRESS]__",
            ),
        );
        ///net.fabricmc.fabric.api.client.screen.v1.ScreenKeyboardEvents.beforeKeyPress from fabric-screen-api-v1. Callback arguments are `screen`, `event`. Policy is `Ordered`. Runs on the client thread. Each screen subscribes at its next initialization or resize.
        pub const BEFORE_KEY_PRESS: ScreenKeyboardEventsBeforeKeyPress = ScreenKeyboardEventsBeforeKeyPress(
            Key::new(
                206i32,
                "__rustfabric_use_v2[event.ScreenKeyboardEvents.BEFORE_KEY_PRESS]__",
            ),
        );
        ///net.fabricmc.fabric.api.client.screen.v1.ScreenKeyboardEvents.afterKeyPress from fabric-screen-api-v1. Callback arguments are `screen`, `event`. Policy is `Ordered`. Runs on the client thread. Each screen subscribes at its next initialization or resize.
        pub const AFTER_KEY_PRESS: ScreenKeyboardEventsBeforeKeyPress = ScreenKeyboardEventsBeforeKeyPress(
            Key::new(
                207i32,
                "__rustfabric_use_v2[event.ScreenKeyboardEvents.AFTER_KEY_PRESS]__",
            ),
        );
        ///net.fabricmc.fabric.api.client.screen.v1.ScreenKeyboardEvents.allowKeyRelease from fabric-screen-api-v1. Callback arguments are `screen`, `event`. Policy is `StopOnFalse`. Runs on the client thread. Each screen subscribes at its next initialization or resize.
        pub const ALLOW_KEY_RELEASE: ScreenKeyboardEventsAllowKeyPress = ScreenKeyboardEventsAllowKeyPress(
            Key::new(
                208i32,
                "__rustfabric_use_v2[event.ScreenKeyboardEvents.ALLOW_KEY_RELEASE]__",
            ),
        );
        ///net.fabricmc.fabric.api.client.screen.v1.ScreenKeyboardEvents.beforeKeyRelease from fabric-screen-api-v1. Callback arguments are `screen`, `event`. Policy is `Ordered`. Runs on the client thread. Each screen subscribes at its next initialization or resize.
        pub const BEFORE_KEY_RELEASE: ScreenKeyboardEventsBeforeKeyPress = ScreenKeyboardEventsBeforeKeyPress(
            Key::new(
                209i32,
                "__rustfabric_use_v2[event.ScreenKeyboardEvents.BEFORE_KEY_RELEASE]__",
            ),
        );
        ///net.fabricmc.fabric.api.client.screen.v1.ScreenKeyboardEvents.afterKeyRelease from fabric-screen-api-v1. Callback arguments are `screen`, `event`. Policy is `Ordered`. Runs on the client thread. Each screen subscribes at its next initialization or resize.
        pub const AFTER_KEY_RELEASE: ScreenKeyboardEventsBeforeKeyPress = ScreenKeyboardEventsBeforeKeyPress(
            Key::new(
                210i32,
                "__rustfabric_use_v2[event.ScreenKeyboardEvents.AFTER_KEY_RELEASE]__",
            ),
        );
        ///net.fabricmc.fabric.api.client.screen.v1.ScreenKeyboardEvents.allowCharType from fabric-screen-api-v1. Callback arguments are `screen`, `event`. Policy is `StopOnFalse`. Runs on the client thread. Each screen subscribes at its next initialization or resize.
        pub const ALLOW_CHAR_TYPE: ScreenKeyboardEventsAllowCharType = ScreenKeyboardEventsAllowCharType(
            Key::new(
                211i32,
                "__rustfabric_use_v2[event.ScreenKeyboardEvents.ALLOW_CHAR_TYPE]__",
            ),
        );
        ///net.fabricmc.fabric.api.client.screen.v1.ScreenKeyboardEvents.beforeCharType from fabric-screen-api-v1. Callback arguments are `screen`, `event`. Policy is `Ordered`. Runs on the client thread. Each screen subscribes at its next initialization or resize.
        pub const BEFORE_CHAR_TYPE: ScreenKeyboardEventsBeforeCharType = ScreenKeyboardEventsBeforeCharType(
            Key::new(
                212i32,
                "__rustfabric_use_v2[event.ScreenKeyboardEvents.BEFORE_CHAR_TYPE]__",
            ),
        );
        ///net.fabricmc.fabric.api.client.screen.v1.ScreenKeyboardEvents.afterCharType from fabric-screen-api-v1. Callback arguments are `screen`, `event`. Policy is `Ordered`. Runs on the client thread. Each screen subscribes at its next initialization or resize.
        pub const AFTER_CHAR_TYPE: ScreenKeyboardEventsBeforeCharType = ScreenKeyboardEventsBeforeCharType(
            Key::new(
                213i32,
                "__rustfabric_use_v2[event.ScreenKeyboardEvents.AFTER_CHAR_TYPE]__",
            ),
        );
    }
    pub struct ScreenMouseEvents;
    impl ScreenMouseEvents {
        ///net.fabricmc.fabric.api.client.screen.v1.ScreenMouseEvents.allowMouseClick from fabric-screen-api-v1. Callback arguments are `screen`, `event`. Policy is `StopOnFalse`. Runs on the client thread. Each screen subscribes at its next initialization or resize.
        pub const ALLOW_MOUSE_CLICK: ScreenMouseEventsAllowMouseClick = ScreenMouseEventsAllowMouseClick(
            Key::new(
                214i32,
                "__rustfabric_use_v2[event.ScreenMouseEvents.ALLOW_MOUSE_CLICK]__",
            ),
        );
        ///net.fabricmc.fabric.api.client.screen.v1.ScreenMouseEvents.beforeMouseClick from fabric-screen-api-v1. Callback arguments are `screen`, `event`. Policy is `Ordered`. Runs on the client thread. Each screen subscribes at its next initialization or resize.
        pub const BEFORE_MOUSE_CLICK: ScreenMouseEventsBeforeMouseClick = ScreenMouseEventsBeforeMouseClick(
            Key::new(
                215i32,
                "__rustfabric_use_v2[event.ScreenMouseEvents.BEFORE_MOUSE_CLICK]__",
            ),
        );
        ///net.fabricmc.fabric.api.client.screen.v1.ScreenMouseEvents.afterMouseClick from fabric-screen-api-v1. Callback arguments are `screen`, `event`, `consumed`. Policy is `Consume`. Runs on the client thread. Each screen subscribes at its next initialization or resize. Every listener sees prior consumption. Return true to consume this input without skipping later listeners.
        pub const AFTER_MOUSE_CLICK: ScreenMouseEventsAfterMouseClick = ScreenMouseEventsAfterMouseClick(
            Key::new(
                216i32,
                "__rustfabric_use_v2[event.ScreenMouseEvents.AFTER_MOUSE_CLICK]__",
            ),
        );
        ///net.fabricmc.fabric.api.client.screen.v1.ScreenMouseEvents.allowMouseRelease from fabric-screen-api-v1. Callback arguments are `screen`, `event`. Policy is `StopOnFalse`. Runs on the client thread. Each screen subscribes at its next initialization or resize.
        pub const ALLOW_MOUSE_RELEASE: ScreenMouseEventsAllowMouseClick = ScreenMouseEventsAllowMouseClick(
            Key::new(
                217i32,
                "__rustfabric_use_v2[event.ScreenMouseEvents.ALLOW_MOUSE_RELEASE]__",
            ),
        );
        ///net.fabricmc.fabric.api.client.screen.v1.ScreenMouseEvents.beforeMouseRelease from fabric-screen-api-v1. Callback arguments are `screen`, `event`. Policy is `Ordered`. Runs on the client thread. Each screen subscribes at its next initialization or resize.
        pub const BEFORE_MOUSE_RELEASE: ScreenMouseEventsBeforeMouseClick = ScreenMouseEventsBeforeMouseClick(
            Key::new(
                218i32,
                "__rustfabric_use_v2[event.ScreenMouseEvents.BEFORE_MOUSE_RELEASE]__",
            ),
        );
        ///net.fabricmc.fabric.api.client.screen.v1.ScreenMouseEvents.afterMouseRelease from fabric-screen-api-v1. Callback arguments are `screen`, `event`, `consumed`. Policy is `Consume`. Runs on the client thread. Each screen subscribes at its next initialization or resize. Every listener sees prior consumption. Return true to consume this input without skipping later listeners.
        pub const AFTER_MOUSE_RELEASE: ScreenMouseEventsAfterMouseClick = ScreenMouseEventsAfterMouseClick(
            Key::new(
                219i32,
                "__rustfabric_use_v2[event.ScreenMouseEvents.AFTER_MOUSE_RELEASE]__",
            ),
        );
        ///net.fabricmc.fabric.api.client.screen.v1.ScreenMouseEvents.allowMouseDrag from fabric-screen-api-v1. Callback arguments are `screen`, `event`, `horizontalAmount`, `verticalAmount`. Policy is `StopOnFalse`. Runs on the client thread. Each screen subscribes at its next initialization or resize.
        pub const ALLOW_MOUSE_DRAG: ScreenMouseEventsAllowMouseDrag = ScreenMouseEventsAllowMouseDrag(
            Key::new(
                220i32,
                "__rustfabric_use_v2[event.ScreenMouseEvents.ALLOW_MOUSE_DRAG]__",
            ),
        );
        ///net.fabricmc.fabric.api.client.screen.v1.ScreenMouseEvents.beforeMouseDrag from fabric-screen-api-v1. Callback arguments are `screen`, `event`, `horizontalAmount`, `verticalAmount`. Policy is `Ordered`. Runs on the client thread. Each screen subscribes at its next initialization or resize.
        pub const BEFORE_MOUSE_DRAG: ScreenMouseEventsBeforeMouseDrag = ScreenMouseEventsBeforeMouseDrag(
            Key::new(
                221i32,
                "__rustfabric_use_v2[event.ScreenMouseEvents.BEFORE_MOUSE_DRAG]__",
            ),
        );
        ///net.fabricmc.fabric.api.client.screen.v1.ScreenMouseEvents.afterMouseDrag from fabric-screen-api-v1. Callback arguments are `screen`, `event`, `horizontalAmount`, `verticalAmount`, `consumed`. Policy is `Consume`. Runs on the client thread. Each screen subscribes at its next initialization or resize. Every listener sees prior consumption. Return true to consume this input without skipping later listeners.
        pub const AFTER_MOUSE_DRAG: ScreenMouseEventsAfterMouseDrag = ScreenMouseEventsAfterMouseDrag(
            Key::new(
                222i32,
                "__rustfabric_use_v2[event.ScreenMouseEvents.AFTER_MOUSE_DRAG]__",
            ),
        );
        ///net.fabricmc.fabric.api.client.screen.v1.ScreenMouseEvents.allowMouseScroll from fabric-screen-api-v1. Callback arguments are `screen`, `mouseX`, `mouseY`, `horizontalAmount`, `verticalAmount`. Policy is `StopOnFalse`. Runs on the client thread. Each screen subscribes at its next initialization or resize.
        pub const ALLOW_MOUSE_SCROLL: ScreenMouseEventsAllowMouseScroll = ScreenMouseEventsAllowMouseScroll(
            Key::new(
                223i32,
                "__rustfabric_use_v2[event.ScreenMouseEvents.ALLOW_MOUSE_SCROLL]__",
            ),
        );
        ///net.fabricmc.fabric.api.client.screen.v1.ScreenMouseEvents.beforeMouseScroll from fabric-screen-api-v1. Callback arguments are `screen`, `mouseX`, `mouseY`, `horizontalAmount`, `verticalAmount`. Policy is `Ordered`. Runs on the client thread. Each screen subscribes at its next initialization or resize.
        pub const BEFORE_MOUSE_SCROLL: ScreenMouseEventsBeforeMouseScroll = ScreenMouseEventsBeforeMouseScroll(
            Key::new(
                224i32,
                "__rustfabric_use_v2[event.ScreenMouseEvents.BEFORE_MOUSE_SCROLL]__",
            ),
        );
        ///net.fabricmc.fabric.api.client.screen.v1.ScreenMouseEvents.afterMouseScroll from fabric-screen-api-v1. Callback arguments are `screen`, `mouseX`, `mouseY`, `horizontalAmount`, `verticalAmount`, `consumed`. Policy is `Consume`. Runs on the client thread. Each screen subscribes at its next initialization or resize. Every listener sees prior consumption. Return true to consume this input without skipping later listeners.
        pub const AFTER_MOUSE_SCROLL: ScreenMouseEventsAfterMouseScroll = ScreenMouseEventsAfterMouseScroll(
            Key::new(
                225i32,
                "__rustfabric_use_v2[event.ScreenMouseEvents.AFTER_MOUSE_SCROLL]__",
            ),
        );
    }
    pub struct ServerboundConfigurationChannelEvents;
    impl ServerboundConfigurationChannelEvents {
        ///net.fabricmc.fabric.api.client.networking.v1.ServerboundConfigurationChannelEvents.REGISTER from fabric-networking-api-v1. Callback arguments are `listener`, `sender`, `client`, `channels`. Policy is `Notify`. Fabric can call this on Netty. Local listeners require `Send + Sync`. Live Java access returns an error off the game thread.
        pub const REGISTER: ServerboundConfigurationChannelEventsRegister = ServerboundConfigurationChannelEventsRegister(
            Key::new(
                128i32,
                "__rustfabric_use_v2[event.ServerboundConfigurationChannelEvents.REGISTER]__",
            ),
        );
        ///net.fabricmc.fabric.api.client.networking.v1.ServerboundConfigurationChannelEvents.UNREGISTER from fabric-networking-api-v1. Callback arguments are `listener`, `sender`, `client`, `channels`. Policy is `Notify`. Fabric can call this on Netty. Local listeners require `Send + Sync`. Live Java access returns an error off the game thread.
        pub const UNREGISTER: ServerboundConfigurationChannelEventsRegister = ServerboundConfigurationChannelEventsRegister(
            Key::new(
                129i32,
                "__rustfabric_use_v2[event.ServerboundConfigurationChannelEvents.UNREGISTER]__",
            ),
        );
    }
    pub struct ServerboundPlayChannelEvents;
    impl ServerboundPlayChannelEvents {
        ///net.fabricmc.fabric.api.client.networking.v1.ServerboundPlayChannelEvents.REGISTER from fabric-networking-api-v1. Callback arguments are `listener`, `sender`, `client`, `channels`. Policy is `Notify`. Fabric can call this on Netty. Local listeners require `Send + Sync`. Live Java access returns an error off the game thread.
        pub const REGISTER: ServerboundPlayChannelEventsRegister = ServerboundPlayChannelEventsRegister(
            Key::new(
                130i32,
                "__rustfabric_use_v2[event.ServerboundPlayChannelEvents.REGISTER]__",
            ),
        );
        ///net.fabricmc.fabric.api.client.networking.v1.ServerboundPlayChannelEvents.UNREGISTER from fabric-networking-api-v1. Callback arguments are `listener`, `sender`, `client`, `channels`. Policy is `Notify`. Fabric can call this on Netty. Local listeners require `Send + Sync`. Live Java access returns an error off the game thread.
        pub const UNREGISTER: ServerboundPlayChannelEventsRegister = ServerboundPlayChannelEventsRegister(
            Key::new(
                131i32,
                "__rustfabric_use_v2[event.ServerboundPlayChannelEvents.UNREGISTER]__",
            ),
        );
    }
}
pub mod server {
    use super::*;
    event_api!(
        EntitySleepEventsStartSleeping, notification, shared, [Send, Sync],
        ServerLifecycleEvents::SERVER_STOPPED, args, ['frame, 'local], arg0 : [&
        fabric_bindings::LivingEntity < 'frame, 'local >] => object_arg!(args, 0usize,
        LivingEntity), arg1 : [& fabric_bindings::BlockPos < 'frame, 'local >] =>
        object_arg!(args, 1usize, BlockPos)
    );
    event_api!(
        EntitySleepEventsAllowResettingTime, [bool], shared, [Send, Sync],
        ServerLifecycleEvents::SERVER_STOPPED, args, ['frame, 'local], arg0 : [&
        fabric_bindings::Player < 'frame, 'local >] => object_arg!(args, 0usize, Player)
    );
    event_api!(
        EntitySleepEventsAllowSettingSpawn, [bool], shared, [Send, Sync],
        ServerLifecycleEvents::SERVER_STOPPED, args, ['frame, 'local], arg0 : [&
        fabric_bindings::Player < 'frame, 'local >] => object_arg!(args, 0usize, Player),
        arg1 : [& fabric_bindings::BlockPos < 'frame, 'local >] => object_arg!(args,
        1usize, BlockPos)
    );
    event_api!(
        ServerEntityCombatEventsAfterKilledOtherEntity, notification, shared, [Send,
        Sync], ServerLifecycleEvents::SERVER_STOPPED, args, ['frame, 'local], arg0 : [&
        fabric_bindings::ServerLevel < 'frame, 'local >] => object_arg!(args, 0usize,
        ServerLevel), arg1 : [& fabric_bindings::Entity < 'frame, 'local >] =>
        object_arg!(args, 1usize, Entity), arg2 : [& fabric_bindings::LivingEntity <
        'frame, 'local >] => object_arg!(args, 2usize, LivingEntity), arg3 : [&
        fabric_bindings::DamageSource < 'frame, 'local >] => object_arg!(args, 3usize,
        DamageSource)
    );
    event_api!(
        ServerEntityLevelChangeEventsAfterEntityChangeLevel, notification, shared, [Send,
        Sync], ServerLifecycleEvents::SERVER_STOPPED, args, ['frame, 'local], arg0 : [&
        fabric_bindings::Entity < 'frame, 'local >] => object_arg!(args, 0usize, Entity),
        arg1 : [& fabric_bindings::Entity < 'frame, 'local >] => object_arg!(args,
        1usize, Entity), arg2 : [& fabric_bindings::ServerLevel < 'frame, 'local >] =>
        object_arg!(args, 2usize, ServerLevel), arg3 : [& fabric_bindings::ServerLevel <
        'frame, 'local >] => object_arg!(args, 3usize, ServerLevel)
    );
    event_api!(
        ServerEntityLevelChangeEventsAfterPlayerChangeLevel, notification, shared, [Send,
        Sync], ServerLifecycleEvents::SERVER_STOPPED, args, ['frame, 'local], arg0 : [&
        fabric_bindings::ServerPlayer < 'frame, 'local >] => object_arg!(args, 0usize,
        ServerPlayer), arg1 : [& fabric_bindings::ServerLevel < 'frame, 'local >] =>
        object_arg!(args, 1usize, ServerLevel), arg2 : [& fabric_bindings::ServerLevel <
        'frame, 'local >] => object_arg!(args, 2usize, ServerLevel)
    );
    event_api!(
        ServerLivingEntityEventsAllowDamage, [bool], shared, [Send, Sync],
        ServerLifecycleEvents::SERVER_STOPPED, args, ['frame, 'local], arg0 : [&
        fabric_bindings::LivingEntity < 'frame, 'local >] => object_arg!(args, 0usize,
        LivingEntity), arg1 : [& fabric_bindings::DamageSource < 'frame, 'local >] =>
        object_arg!(args, 1usize, DamageSource), arg2 : [f32] => f32::from_bits(args
        .scalars[0usize] as u32)
    );
    event_api!(
        ServerLivingEntityEventsAfterDamage, notification, shared, [Send, Sync],
        ServerLifecycleEvents::SERVER_STOPPED, args, ['frame, 'local], arg0 : [&
        fabric_bindings::LivingEntity < 'frame, 'local >] => object_arg!(args, 0usize,
        LivingEntity), arg1 : [& fabric_bindings::DamageSource < 'frame, 'local >] =>
        object_arg!(args, 1usize, DamageSource), arg2 : [f32] => f32::from_bits(args
        .scalars[0usize] as u32), arg3 : [f32] => f32::from_bits(args.scalars[1usize] as
        u32), arg4 : [bool] => args.scalars[2usize] != 0
    );
    event_api!(
        ServerLivingEntityEventsAfterDeath, notification, shared, [Send, Sync],
        ServerLifecycleEvents::SERVER_STOPPED, args, ['frame, 'local], arg0 : [&
        fabric_bindings::LivingEntity < 'frame, 'local >] => object_arg!(args, 0usize,
        LivingEntity), arg1 : [& fabric_bindings::DamageSource < 'frame, 'local >] =>
        object_arg!(args, 1usize, DamageSource)
    );
    event_api!(
        ServerPlayerEventsCopyFrom, notification, shared, [Send, Sync],
        ServerLifecycleEvents::SERVER_STOPPED, args, ['frame, 'local], arg0 : [&
        fabric_bindings::ServerPlayer < 'frame, 'local >] => object_arg!(args, 0usize,
        ServerPlayer), arg1 : [& fabric_bindings::ServerPlayer < 'frame, 'local >] =>
        object_arg!(args, 1usize, ServerPlayer), arg2 : [bool] => args.scalars[0usize] !=
        0
    );
    event_api!(
        ServerPlayerEventsJoin, notification, shared, [Send, Sync],
        ServerLifecycleEvents::SERVER_STOPPED, args, ['frame, 'local], arg0 : [&
        fabric_bindings::ServerPlayer < 'frame, 'local >] => object_arg!(args, 0usize,
        ServerPlayer)
    );
    event_api!(
        ServerMobEffectEventsAllowAdd, [bool], shared, [Send, Sync],
        ServerLifecycleEvents::SERVER_STOPPED, args, ['frame, 'local], arg0 : [&
        fabric_bindings::MobEffectInstance < 'frame, 'local >] => object_arg!(args,
        0usize, MobEffectInstance), arg1 : [& fabric_bindings::LivingEntity < 'frame,
        'local >] => object_arg!(args, 1usize, LivingEntity), arg2 : [&
        fabric_bindings::EffectEventContext < 'frame, 'local >] => object_arg!(args,
        2usize, EffectEventContext)
    );
    event_api!(
        ServerMobEffectEventsBeforeAdd, notification, shared, [Send, Sync],
        ServerLifecycleEvents::SERVER_STOPPED, args, ['frame, 'local], arg0 : [&
        fabric_bindings::MobEffectInstance < 'frame, 'local >] => object_arg!(args,
        0usize, MobEffectInstance), arg1 : [& fabric_bindings::LivingEntity < 'frame,
        'local >] => object_arg!(args, 1usize, LivingEntity), arg2 : [&
        fabric_bindings::EffectEventContext < 'frame, 'local >] => object_arg!(args,
        2usize, EffectEventContext)
    );
    event_api!(
        PlayerBlockBreakEventsBefore, [bool], shared, [Send, Sync],
        ServerLifecycleEvents::SERVER_STOPPED, args, ['frame, 'local], arg0 : [&
        fabric_bindings::Level < 'frame, 'local >] => object_arg!(args, 0usize, Level),
        arg1 : [& fabric_bindings::Player < 'frame, 'local >] => object_arg!(args,
        1usize, Player), arg2 : [& fabric_bindings::BlockPos < 'frame, 'local >] =>
        object_arg!(args, 2usize, BlockPos), arg3 : [& fabric_bindings::BlockState <
        'frame, 'local >] => object_arg!(args, 3usize, BlockState), arg4 : [Option < &
        fabric_bindings::BlockEntity < 'frame, 'local >>] => optional_arg!(args, 4usize,
        BlockEntity)
    );
    event_api!(
        PlayerBlockBreakEventsAfter, notification, shared, [Send, Sync],
        ServerLifecycleEvents::SERVER_STOPPED, args, ['frame, 'local], arg0 : [&
        fabric_bindings::Level < 'frame, 'local >] => object_arg!(args, 0usize, Level),
        arg1 : [& fabric_bindings::Player < 'frame, 'local >] => object_arg!(args,
        1usize, Player), arg2 : [& fabric_bindings::BlockPos < 'frame, 'local >] =>
        object_arg!(args, 2usize, BlockPos), arg3 : [& fabric_bindings::BlockState <
        'frame, 'local >] => object_arg!(args, 3usize, BlockState), arg4 : [Option < &
        fabric_bindings::BlockEntity < 'frame, 'local >>] => optional_arg!(args, 4usize,
        BlockEntity)
    );
    event_api!(
        CommonLifecycleEventsTagsLoaded, notification, shared, [Send, Sync],
        ServerLifecycleEvents::SERVER_STOPPED, args, ['frame, 'local], arg0 : [&
        fabric_bindings::RegistryAccess < 'frame, 'local >] => object_arg!(args, 0usize,
        RegistryAccess), arg1 : [bool] => args.scalars[0usize] != 0
    );
    event_api!(
        ServerBlockEntityEventsBlockEntityLoad, notification, shared, [Send, Sync],
        ServerLifecycleEvents::SERVER_STOPPED, args, ['frame, 'local], arg0 : [&
        fabric_bindings::BlockEntity < 'frame, 'local >] => object_arg!(args, 0usize,
        BlockEntity), arg1 : [& fabric_bindings::ServerLevel < 'frame, 'local >] =>
        object_arg!(args, 1usize, ServerLevel)
    );
    event_api!(
        ServerChunkEventsChunkLoad, notification, shared, [Send, Sync],
        ServerLifecycleEvents::SERVER_STOPPED, args, ['frame, 'local], arg0 : [&
        fabric_bindings::ServerLevel < 'frame, 'local >] => object_arg!(args, 0usize,
        ServerLevel), arg1 : [& fabric_bindings::LevelChunk < 'frame, 'local >] =>
        object_arg!(args, 1usize, LevelChunk), arg2 : [bool] => args.scalars[0usize] != 0
    );
    event_api!(
        ServerChunkEventsChunkUnload, notification, shared, [Send, Sync],
        ServerLifecycleEvents::SERVER_STOPPED, args, ['frame, 'local], arg0 : [&
        fabric_bindings::ServerLevel < 'frame, 'local >] => object_arg!(args, 0usize,
        ServerLevel), arg1 : [& fabric_bindings::LevelChunk < 'frame, 'local >] =>
        object_arg!(args, 1usize, LevelChunk)
    );
    event_api!(
        ServerChunkEventsFullChunkStatusChange, notification, shared, [Send, Sync],
        ServerLifecycleEvents::SERVER_STOPPED, args, ['frame, 'local], arg0 : [&
        fabric_bindings::ServerLevel < 'frame, 'local >] => object_arg!(args, 0usize,
        ServerLevel), arg1 : [& fabric_bindings::LevelChunk < 'frame, 'local >] =>
        object_arg!(args, 1usize, LevelChunk), arg2 : [fabric_bindings::FullChunkStatus]
        => fabric_bindings::FullChunkStatus::from_ordinal(args.scalars[0usize] as i32),
        arg3 : [fabric_bindings::FullChunkStatus] =>
        fabric_bindings::FullChunkStatus::from_ordinal(args.scalars[1usize] as i32)
    );
    event_api!(
        ServerEntityEventsEntityLoad, notification, shared, [Send, Sync],
        ServerLifecycleEvents::SERVER_STOPPED, args, ['frame, 'local], arg0 : [&
        fabric_bindings::Entity < 'frame, 'local >] => object_arg!(args, 0usize, Entity),
        arg1 : [& fabric_bindings::ServerLevel < 'frame, 'local >] => object_arg!(args,
        1usize, ServerLevel)
    );
    event_api!(
        ServerEntityEventsAllowLoad, [bool], shared, [Send, Sync],
        ServerLifecycleEvents::SERVER_STOPPED, args, ['frame, 'local], arg0 : [&
        fabric_bindings::Entity < 'frame, 'local >] => object_arg!(args, 0usize, Entity),
        arg1 : [& fabric_bindings::ServerLevel < 'frame, 'local >] => object_arg!(args,
        1usize, ServerLevel), arg2 : [Option < fabric_bindings::EntitySpawnReason >] =>
        (args.scalars[0usize] >= 0).then(||
        fabric_bindings::EntitySpawnReason::from_ordinal(args.scalars[0usize] as i32)),
        arg3 : [bool] => args.scalars[1usize] != 0
    );
    event_api!(
        ServerEntityEventsEquipmentChange, notification, shared, [Send, Sync],
        ServerLifecycleEvents::SERVER_STOPPED, args, ['frame, 'local], arg0 : [&
        fabric_bindings::LivingEntity < 'frame, 'local >] => object_arg!(args, 0usize,
        LivingEntity), arg1 : [& fabric_bindings::EquipmentSlot < 'frame, 'local >] =>
        object_arg!(args, 1usize, EquipmentSlot), arg2 : [& fabric_bindings::ItemStack <
        'frame, 'local >] => object_arg!(args, 2usize, ItemStack), arg3 : [&
        fabric_bindings::ItemStack < 'frame, 'local >] => object_arg!(args, 3usize,
        ItemStack)
    );
    event_api!(
        ServerLevelEventsLoad, notification, shared, [Send, Sync],
        ServerLifecycleEvents::SERVER_STOPPED, args, ['frame, 'local], arg0 : [&
        fabric_bindings::MinecraftServer < 'frame, 'local >] => object_arg!(args, 0usize,
        MinecraftServer), arg1 : [& fabric_bindings::ServerLevel < 'frame, 'local >] =>
        object_arg!(args, 1usize, ServerLevel)
    );
    event_api!(
        ServerEvent, notification, shared, [Send, Sync],
        ServerLifecycleEvents::SERVER_STOPPED, args, ['frame, 'local], arg0 : [&
        fabric_bindings::MinecraftServer < 'frame, 'local >] => object_arg!(args, 0usize,
        MinecraftServer)
    );
    event_api!(
        ServerLifecycleEventsSyncDataPackContents, notification, shared, [Send, Sync],
        ServerLifecycleEvents::SERVER_STOPPED, args, ['frame, 'local], arg0 : [&
        fabric_bindings::ServerPlayer < 'frame, 'local >] => object_arg!(args, 0usize,
        ServerPlayer), arg1 : [bool] => args.scalars[0usize] != 0
    );
    event_api!(
        ServerLifecycleEventsStartDataPackReload, notification, shared, [Send, Sync],
        ServerLifecycleEvents::SERVER_STOPPED, args, ['frame, 'local], arg0 : [&
        fabric_bindings::MinecraftServer < 'frame, 'local >] => object_arg!(args, 0usize,
        MinecraftServer), arg1 : [& fabric_bindings::CloseableResourceManager < 'frame,
        'local >] => object_arg!(args, 1usize, CloseableResourceManager)
    );
    event_api!(
        ServerLifecycleEventsEndDataPackReload, notification, shared, [Send, Sync],
        ServerLifecycleEvents::SERVER_STOPPED, args, ['frame, 'local], arg0 : [&
        fabric_bindings::MinecraftServer < 'frame, 'local >] => object_arg!(args, 0usize,
        MinecraftServer), arg1 : [& fabric_bindings::CloseableResourceManager < 'frame,
        'local >] => object_arg!(args, 1usize, CloseableResourceManager), arg2 : [bool]
        => args.scalars[0usize] != 0
    );
    event_api!(
        ServerLifecycleEventsBeforeSave, notification, shared, [Send, Sync],
        ServerLifecycleEvents::SERVER_STOPPED, args, ['frame, 'local], arg0 : [&
        fabric_bindings::MinecraftServer < 'frame, 'local >] => object_arg!(args, 0usize,
        MinecraftServer), arg1 : [bool] => args.scalars[0usize] != 0, arg2 : [bool] =>
        args.scalars[1usize] != 0
    );
    impl tick::Source<62i32> for ServerEvent {
        const EVENT: &'static Self = &ServerEvent(
            Key::new(
                62i32,
                "__rustfabric_use_v2[event.ServerTickEvents.START_SERVER_TICK]__",
            ),
        );
    }
    impl tick::Source<63i32> for ServerEvent {
        const EVENT: &'static Self = &ServerEvent(
            Key::new(
                63i32,
                "__rustfabric_use_v2[event.ServerTickEvents.END_SERVER_TICK]__",
            ),
        );
    }
    event_api!(
        ServerTickEventsStartLevelTick, notification, shared, [Send, Sync],
        ServerLifecycleEvents::SERVER_STOPPED, args, ['frame, 'local], arg0 : [&
        fabric_bindings::ServerLevel < 'frame, 'local >] => object_arg!(args, 0usize,
        ServerLevel)
    );
    impl tick::Source<64i32> for ServerTickEventsStartLevelTick {
        const EVENT: &'static Self = &ServerTickEventsStartLevelTick(
            Key::new(
                64i32,
                "__rustfabric_use_v2[event.ServerTickEvents.START_LEVEL_TICK]__",
            ),
        );
    }
    impl tick::Source<65i32> for ServerTickEventsStartLevelTick {
        const EVENT: &'static Self = &ServerTickEventsStartLevelTick(
            Key::new(
                65i32,
                "__rustfabric_use_v2[event.ServerTickEvents.END_LEVEL_TICK]__",
            ),
        );
    }
    event_api!(
        ServerMessageEventsAllowChatMessage, [bool], shared, [Send, Sync],
        ServerLifecycleEvents::SERVER_STOPPED, args, ['frame, 'local], arg0 : [&
        fabric_bindings::PlayerChatMessage < 'frame, 'local >] => object_arg!(args,
        0usize, PlayerChatMessage), arg1 : [& fabric_bindings::ServerPlayer < 'frame,
        'local >] => object_arg!(args, 1usize, ServerPlayer), arg2 : [&
        fabric_bindings::ChatTypeBound < 'frame, 'local >] => object_arg!(args, 2usize,
        ChatTypeBound)
    );
    event_api!(
        ServerMessageEventsAllowGameMessage, [bool], shared, [Send, Sync],
        ServerLifecycleEvents::SERVER_STOPPED, args, ['frame, 'local], arg0 : [&
        fabric_bindings::MinecraftServer < 'frame, 'local >] => object_arg!(args, 0usize,
        MinecraftServer), arg1 : [& fabric_bindings::Component < 'frame, 'local >] =>
        object_arg!(args, 1usize, Component), arg2 : [bool] => args.scalars[0usize] != 0
    );
    event_api!(
        ServerMessageEventsAllowCommandMessage, [bool], shared, [Send, Sync],
        ServerLifecycleEvents::SERVER_STOPPED, args, ['frame, 'local], arg0 : [&
        fabric_bindings::PlayerChatMessage < 'frame, 'local >] => object_arg!(args,
        0usize, PlayerChatMessage), arg1 : [& fabric_bindings::CommandSourceStack <
        'frame, 'local >] => object_arg!(args, 1usize, CommandSourceStack), arg2 : [&
        fabric_bindings::ChatTypeBound < 'frame, 'local >] => object_arg!(args, 2usize,
        ChatTypeBound)
    );
    event_api!(
        ServerMessageEventsChatMessage, notification, shared, [Send, Sync],
        ServerLifecycleEvents::SERVER_STOPPED, args, ['frame, 'local], arg0 : [&
        fabric_bindings::PlayerChatMessage < 'frame, 'local >] => object_arg!(args,
        0usize, PlayerChatMessage), arg1 : [& fabric_bindings::ServerPlayer < 'frame,
        'local >] => object_arg!(args, 1usize, ServerPlayer), arg2 : [&
        fabric_bindings::ChatTypeBound < 'frame, 'local >] => object_arg!(args, 2usize,
        ChatTypeBound)
    );
    event_api!(
        ServerMessageEventsGameMessage, notification, shared, [Send, Sync],
        ServerLifecycleEvents::SERVER_STOPPED, args, ['frame, 'local], arg0 : [&
        fabric_bindings::MinecraftServer < 'frame, 'local >] => object_arg!(args, 0usize,
        MinecraftServer), arg1 : [& fabric_bindings::Component < 'frame, 'local >] =>
        object_arg!(args, 1usize, Component), arg2 : [bool] => args.scalars[0usize] != 0
    );
    event_api!(
        ServerMessageEventsCommandMessage, notification, shared, [Send, Sync],
        ServerLifecycleEvents::SERVER_STOPPED, args, ['frame, 'local], arg0 : [&
        fabric_bindings::PlayerChatMessage < 'frame, 'local >] => object_arg!(args,
        0usize, PlayerChatMessage), arg1 : [& fabric_bindings::CommandSourceStack <
        'frame, 'local >] => object_arg!(args, 1usize, CommandSourceStack), arg2 : [&
        fabric_bindings::ChatTypeBound < 'frame, 'local >] => object_arg!(args, 2usize,
        ChatTypeBound)
    );
    event_api!(
        EntityTrackingEventsStartTracking, notification, shared, [Send, Sync],
        ServerLifecycleEvents::SERVER_STOPPED, args, ['frame, 'local], arg0 : [&
        fabric_bindings::Entity < 'frame, 'local >] => object_arg!(args, 0usize, Entity),
        arg1 : [& fabric_bindings::ServerPlayer < 'frame, 'local >] => object_arg!(args,
        1usize, ServerPlayer)
    );
    event_api!(
        ServerConfigurationConnectionEventsBeforeConfigure, notification, shared, [Send,
        Sync], ServerLifecycleEvents::SERVER_STOPPED, args, ['frame, 'local], arg0 : [&
        fabric_bindings::ServerConfigurationPacketListenerImpl < 'frame, 'local >] =>
        object_arg!(args, 0usize, ServerConfigurationPacketListenerImpl), arg1 : [&
        fabric_bindings::MinecraftServer < 'frame, 'local >] => object_arg!(args, 1usize,
        MinecraftServer)
    );
    event_api!(
        ServerPlayConnectionEventsInit, notification, shared, [Send, Sync],
        ServerLifecycleEvents::SERVER_STOPPED, args, ['frame, 'local], arg0 : [&
        fabric_bindings::ServerGamePacketListenerImpl < 'frame, 'local >] =>
        object_arg!(args, 0usize, ServerGamePacketListenerImpl), arg1 : [&
        fabric_bindings::MinecraftServer < 'frame, 'local >] => object_arg!(args, 1usize,
        MinecraftServer)
    );
    event_api!(
        ServerPlayConnectionEventsJoin, notification, shared, [Send, Sync],
        ServerLifecycleEvents::SERVER_STOPPED, args, ['frame, 'local], arg0 : [&
        fabric_bindings::ServerGamePacketListenerImpl < 'frame, 'local >] =>
        object_arg!(args, 0usize, ServerGamePacketListenerImpl), arg1 : [&
        fabric_bindings::PacketSender < 'frame, 'local >] => object_arg!(args, 1usize,
        PacketSender), arg2 : [& fabric_bindings::MinecraftServer < 'frame, 'local >] =>
        object_arg!(args, 2usize, MinecraftServer)
    );
    event_api!(
        AttackBlockCallbackEvent, [InteractionResult], shared, [Send, Sync],
        ServerLifecycleEvents::SERVER_STOPPED, args, ['frame, 'local], arg0 : [&
        fabric_bindings::Player < 'frame, 'local >] => object_arg!(args, 0usize, Player),
        arg1 : [& fabric_bindings::Level < 'frame, 'local >] => object_arg!(args, 1usize,
        Level), arg2 : [fabric_bindings::InteractionHand] =>
        fabric_bindings::InteractionHand::from_ordinal(args.scalars[0usize] as i32), arg3
        : [& fabric_bindings::BlockPos < 'frame, 'local >] => object_arg!(args, 2usize,
        BlockPos), arg4 : [fabric_bindings::Direction] =>
        fabric_bindings::Direction::from_ordinal(args.scalars[1usize] as i32)
    );
    impl<
        const SIDE: u8,
        const HAND: u8,
        const HELD: bool,
        const SLOT: u16,
    > action::Source<105i32, SIDE, HAND, HELD, SLOT> for AttackBlockCallbackEvent {
        const EVENT: &'static Self = &AttackBlockCallbackEvent(
            action::key::<
                105i32,
                SIDE,
                HAND,
                HELD,
                SLOT,
            >("__rustfabric_use_v2[event.AttackBlockCallback.EVENT]__"),
        );
    }
    event_api!(
        AttackEntityCallbackEvent, [InteractionResult], shared, [Send, Sync],
        ServerLifecycleEvents::SERVER_STOPPED, args, ['frame, 'local], arg0 : [&
        fabric_bindings::Player < 'frame, 'local >] => object_arg!(args, 0usize, Player),
        arg1 : [& fabric_bindings::Level < 'frame, 'local >] => object_arg!(args, 1usize,
        Level), arg2 : [fabric_bindings::InteractionHand] =>
        fabric_bindings::InteractionHand::from_ordinal(args.scalars[0usize] as i32), arg3
        : [& fabric_bindings::Entity < 'frame, 'local >] => object_arg!(args, 2usize,
        Entity), arg4 : [Option < & fabric_bindings::EntityHitResult < 'frame, 'local >>]
        => optional_arg!(args, 3usize, EntityHitResult)
    );
    impl<
        const SIDE: u8,
        const HAND: u8,
        const HELD: bool,
        const SLOT: u16,
    > action::Source<106i32, SIDE, HAND, HELD, SLOT> for AttackEntityCallbackEvent {
        const EVENT: &'static Self = &AttackEntityCallbackEvent(
            action::key::<
                106i32,
                SIDE,
                HAND,
                HELD,
                SLOT,
            >("__rustfabric_use_v2[event.AttackEntityCallback.EVENT]__"),
        );
    }
    event_api!(
        UseBlockCallbackEvent, [InteractionResult], shared, [Send, Sync],
        ServerLifecycleEvents::SERVER_STOPPED, args, ['frame, 'local], arg0 : [&
        fabric_bindings::Player < 'frame, 'local >] => object_arg!(args, 0usize, Player),
        arg1 : [& fabric_bindings::Level < 'frame, 'local >] => object_arg!(args, 1usize,
        Level), arg2 : [fabric_bindings::InteractionHand] =>
        fabric_bindings::InteractionHand::from_ordinal(args.scalars[0usize] as i32), arg3
        : [& fabric_bindings::BlockHitResult < 'frame, 'local >] => object_arg!(args,
        2usize, BlockHitResult)
    );
    impl<
        const SIDE: u8,
        const HAND: u8,
        const HELD: bool,
        const SLOT: u16,
    > action::Source<107i32, SIDE, HAND, HELD, SLOT> for UseBlockCallbackEvent {
        const EVENT: &'static Self = &UseBlockCallbackEvent(
            action::key::<
                107i32,
                SIDE,
                HAND,
                HELD,
                SLOT,
            >("__rustfabric_use_v2[event.UseBlockCallback.EVENT]__"),
        );
    }
    event_api!(
        UseEntityCallbackEvent, [InteractionResult], shared, [Send, Sync],
        ServerLifecycleEvents::SERVER_STOPPED, args, ['frame, 'local], arg0 : [&
        fabric_bindings::Player < 'frame, 'local >] => object_arg!(args, 0usize, Player),
        arg1 : [& fabric_bindings::Level < 'frame, 'local >] => object_arg!(args, 1usize,
        Level), arg2 : [fabric_bindings::InteractionHand] =>
        fabric_bindings::InteractionHand::from_ordinal(args.scalars[0usize] as i32), arg3
        : [& fabric_bindings::Entity < 'frame, 'local >] => object_arg!(args, 2usize,
        Entity), arg4 : [& fabric_bindings::EntityHitResult < 'frame, 'local >] =>
        object_arg!(args, 3usize, EntityHitResult)
    );
    impl<
        const SIDE: u8,
        const HAND: u8,
        const HELD: bool,
        const SLOT: u16,
    > action::Source<108i32, SIDE, HAND, HELD, SLOT> for UseEntityCallbackEvent {
        const EVENT: &'static Self = &UseEntityCallbackEvent(
            action::key::<
                108i32,
                SIDE,
                HAND,
                HELD,
                SLOT,
            >("__rustfabric_use_v2[event.UseEntityCallback.EVENT]__"),
        );
    }
    event_api!(
        UseItemCallbackEvent, [InteractionResult], shared, [Send, Sync],
        ServerLifecycleEvents::SERVER_STOPPED, args, ['frame, 'local], arg0 : [&
        fabric_bindings::Player < 'frame, 'local >] => object_arg!(args, 0usize, Player),
        arg1 : [& fabric_bindings::Level < 'frame, 'local >] => object_arg!(args, 1usize,
        Level), arg2 : [fabric_bindings::InteractionHand] =>
        fabric_bindings::InteractionHand::from_ordinal(args.scalars[0usize] as i32)
    );
    impl<
        const SIDE: u8,
        const HAND: u8,
        const HELD: bool,
        const SLOT: u16,
    > action::Source<109i32, SIDE, HAND, HELD, SLOT> for UseItemCallbackEvent {
        const EVENT: &'static Self = &UseItemCallbackEvent(
            action::key::<
                109i32,
                SIDE,
                HAND,
                HELD,
                SLOT,
            >("__rustfabric_use_v2[event.UseItemCallback.EVENT]__"),
        );
    }
    event_api!(
        ItemEventsUseOn, [Option < InteractionResult >], shared, [Send, Sync],
        ServerLifecycleEvents::SERVER_STOPPED, args, ['frame, 'local], arg0 : [&
        fabric_bindings::UseOnContext < 'frame, 'local >] => object_arg!(args, 0usize,
        UseOnContext)
    );
    event_api!(
        ItemEventsUse, [Option < InteractionResult >], shared, [Send, Sync],
        ServerLifecycleEvents::SERVER_STOPPED, args, ['frame, 'local], arg0 : [&
        fabric_bindings::Level < 'frame, 'local >] => object_arg!(args, 0usize, Level),
        arg1 : [& fabric_bindings::Player < 'frame, 'local >] => object_arg!(args,
        1usize, Player), arg2 : [fabric_bindings::InteractionHand] =>
        fabric_bindings::InteractionHand::from_ordinal(args.scalars[0usize] as i32)
    );
    event_api!(
        BlockEventsUseItemOn, [Option < InteractionResult >], shared, [Send, Sync],
        ServerLifecycleEvents::SERVER_STOPPED, args, ['frame, 'local], arg0 : [&
        fabric_bindings::ItemStack < 'frame, 'local >] => object_arg!(args, 0usize,
        ItemStack), arg1 : [& fabric_bindings::BlockState < 'frame, 'local >] =>
        object_arg!(args, 1usize, BlockState), arg2 : [& fabric_bindings::Level < 'frame,
        'local >] => object_arg!(args, 2usize, Level), arg3 : [&
        fabric_bindings::BlockPos < 'frame, 'local >] => object_arg!(args, 3usize,
        BlockPos), arg4 : [& fabric_bindings::Player < 'frame, 'local >] =>
        object_arg!(args, 4usize, Player), arg5 : [fabric_bindings::InteractionHand] =>
        fabric_bindings::InteractionHand::from_ordinal(args.scalars[0usize] as i32), arg6
        : [& fabric_bindings::BlockHitResult < 'frame, 'local >] => object_arg!(args,
        5usize, BlockHitResult)
    );
    event_api!(
        BlockEventsUseWithoutItem, [Option < InteractionResult >], shared, [Send, Sync],
        ServerLifecycleEvents::SERVER_STOPPED, args, ['frame, 'local], arg0 : [&
        fabric_bindings::BlockState < 'frame, 'local >] => object_arg!(args, 0usize,
        BlockState), arg1 : [& fabric_bindings::Level < 'frame, 'local >] =>
        object_arg!(args, 1usize, Level), arg2 : [& fabric_bindings::BlockPos < 'frame,
        'local >] => object_arg!(args, 2usize, BlockPos), arg3 : [&
        fabric_bindings::Player < 'frame, 'local >] => object_arg!(args, 3usize, Player),
        arg4 : [& fabric_bindings::BlockHitResult < 'frame, 'local >] =>
        object_arg!(args, 4usize, BlockHitResult)
    );
    event_api!(
        EntityElytraEventsAllow, [bool], shared, [Send, Sync],
        ServerLifecycleEvents::SERVER_STOPPED, args, ['frame, 'local], arg0 : [&
        fabric_bindings::LivingEntity < 'frame, 'local >] => object_arg!(args, 0usize,
        LivingEntity)
    );
    event_api!(
        EntityElytraEventsCustom, [bool], shared, [Send, Sync],
        ServerLifecycleEvents::SERVER_STOPPED, args, ['frame, 'local], arg0 : [&
        fabric_bindings::LivingEntity < 'frame, 'local >] => object_arg!(args, 0usize,
        LivingEntity), arg1 : [bool] => args.scalars[0usize] != 0
    );
    event_api!(
        EntitySleepEventsSetBedOccupationState, [bool], shared, [Send, Sync],
        ServerLifecycleEvents::SERVER_STOPPED, args, ['frame, 'local], arg0 : [&
        fabric_bindings::LivingEntity < 'frame, 'local >] => object_arg!(args, 0usize,
        LivingEntity), arg1 : [& fabric_bindings::BlockPos < 'frame, 'local >] =>
        object_arg!(args, 1usize, BlockPos), arg2 : [& fabric_bindings::BlockState <
        'frame, 'local >] => object_arg!(args, 2usize, BlockState), arg3 : [bool] => args
        .scalars[0usize] != 0
    );
    event_api!(
        ServerLivingEntityEventsMobConversion, notification, shared, [Send, Sync],
        ServerLifecycleEvents::SERVER_STOPPED, args, ['frame, 'local], arg0 : [&
        fabric_bindings::Mob < 'frame, 'local >] => object_arg!(args, 0usize, Mob), arg1
        : [& fabric_bindings::Mob < 'frame, 'local >] => object_arg!(args, 1usize, Mob),
        arg2 : [& fabric_bindings::ConversionParams < 'frame, 'local >] =>
        object_arg!(args, 2usize, ConversionParams)
    );
    event_api!(
        ServerPlayerEventsAllowDeath, [bool], shared, [Send, Sync],
        ServerLifecycleEvents::SERVER_STOPPED, args, ['frame, 'local], arg0 : [&
        fabric_bindings::ServerPlayer < 'frame, 'local >] => object_arg!(args, 0usize,
        ServerPlayer), arg1 : [& fabric_bindings::DamageSource < 'frame, 'local >] =>
        object_arg!(args, 1usize, DamageSource), arg2 : [f32] => f32::from_bits(args
        .scalars[0usize] as u32)
    );
    event_api!(
        ServerLoginConnectionEventsInit, notification, shared, [Send, Sync],
        ServerLifecycleEvents::SERVER_STOPPED, args, ['frame, 'local], arg0 : [&
        fabric_bindings::ServerLoginPacketListenerImpl < 'frame, 'local >] =>
        object_arg!(args, 0usize, ServerLoginPacketListenerImpl), arg1 : [&
        fabric_bindings::MinecraftServer < 'frame, 'local >] => object_arg!(args, 1usize,
        MinecraftServer)
    );
    event_api!(
        ServerLoginConnectionEventsQueryStart, notification, shared, [Send, Sync],
        ServerLifecycleEvents::SERVER_STOPPED, args, ['frame, 'local], arg0 : [&
        fabric_bindings::ServerLoginPacketListenerImpl < 'frame, 'local >] =>
        object_arg!(args, 0usize, ServerLoginPacketListenerImpl), arg1 : [&
        fabric_bindings::MinecraftServer < 'frame, 'local >] => object_arg!(args, 1usize,
        MinecraftServer), arg2 : [& fabric_bindings::LoginPacketSender < 'frame, 'local
        >] => object_arg!(args, 2usize, LoginPacketSender), arg3 : [&
        fabric_bindings::LoginSynchronizer < 'frame, 'local >] => object_arg!(args,
        3usize, LoginSynchronizer)
    );
    event_api!(
        ClientboundConfigurationChannelEventsRegister, notification, shared, [Send,
        Sync], ServerLifecycleEvents::SERVER_STOPPED, args, ['frame, 'local], arg0 : [&
        fabric_bindings::ServerConfigurationPacketListenerImpl < 'frame, 'local >] =>
        object_arg!(args, 0usize, ServerConfigurationPacketListenerImpl), arg1 : [&
        fabric_bindings::PacketSender < 'frame, 'local >] => object_arg!(args, 1usize,
        PacketSender), arg2 : [& fabric_bindings::MinecraftServer < 'frame, 'local >] =>
        object_arg!(args, 2usize, MinecraftServer), arg3 : [&
        fabric_bindings::ChannelList < 'frame, 'local >] => object_arg!(args, 3usize,
        ChannelList)
    );
    event_api!(
        ClientboundPlayChannelEventsRegister, notification, shared, [Send, Sync],
        ServerLifecycleEvents::SERVER_STOPPED, args, ['frame, 'local], arg0 : [&
        fabric_bindings::ServerGamePacketListenerImpl < 'frame, 'local >] =>
        object_arg!(args, 0usize, ServerGamePacketListenerImpl), arg1 : [&
        fabric_bindings::PacketSender < 'frame, 'local >] => object_arg!(args, 1usize,
        PacketSender), arg2 : [& fabric_bindings::MinecraftServer < 'frame, 'local >] =>
        object_arg!(args, 2usize, MinecraftServer), arg3 : [&
        fabric_bindings::ChannelList < 'frame, 'local >] => object_arg!(args, 3usize,
        ChannelList)
    );
    event_api!(
        EntitySleepEventsAllowBed, [EventResult], shared, [Send, Sync],
        ServerLifecycleEvents::SERVER_STOPPED, args, ['frame, 'local], arg0 : [&
        fabric_bindings::LivingEntity < 'frame, 'local >] => object_arg!(args, 0usize,
        LivingEntity), arg1 : [& fabric_bindings::BlockPos < 'frame, 'local >] =>
        object_arg!(args, 1usize, BlockPos), arg2 : [& fabric_bindings::BlockState <
        'frame, 'local >] => object_arg!(args, 2usize, BlockState), arg3 : [bool] => args
        .scalars[0usize] != 0
    );
    event_api!(
        EntitySleepEventsAllowNearbyMonsters, [EventResult], shared, [Send, Sync],
        ServerLifecycleEvents::SERVER_STOPPED, args, ['frame, 'local], arg0 : [&
        fabric_bindings::Player < 'frame, 'local >] => object_arg!(args, 0usize, Player),
        arg1 : [& fabric_bindings::BlockPos < 'frame, 'local >] => object_arg!(args,
        1usize, BlockPos), arg2 : [bool] => args.scalars[0usize] != 0
    );
    event_api!(
        EntitySleepEventsAllowSleeping, [Option < BedSleepingProblem >], shared, [Send,
        Sync], ServerLifecycleEvents::SERVER_STOPPED, args, ['frame, 'local], arg0 : [&
        fabric_bindings::Player < 'frame, 'local >] => object_arg!(args, 0usize, Player),
        arg1 : [& fabric_bindings::BlockPos < 'frame, 'local >] => object_arg!(args,
        1usize, BlockPos)
    );
    event_api!(
        EntitySleepEventsModifySleepingDirection, [Option < fabric_bindings::Direction
        >], shared, [Send, Sync], ServerLifecycleEvents::SERVER_STOPPED, args, ['frame,
        'local], arg0 : [& fabric_bindings::LivingEntity < 'frame, 'local >] =>
        object_arg!(args, 0usize, LivingEntity), arg1 : [& fabric_bindings::BlockPos <
        'frame, 'local >] => object_arg!(args, 1usize, BlockPos), arg2 : [Option <
        fabric_bindings::Direction >] => (args.scalars[0usize] >= 0).then(||
        fabric_bindings::Direction::from_ordinal(args.scalars[0usize] as i32))
    );
    event_api!(
        PlayerPickItemEventsBlock, [Option < fabric_bindings::ItemStack < 'frame, 'local
        >>], shared, [Send, Sync], ServerLifecycleEvents::SERVER_STOPPED, args, ['frame,
        'local], arg0 : [& fabric_bindings::ServerPlayer < 'frame, 'local >] =>
        object_arg!(args, 0usize, ServerPlayer), arg1 : [& fabric_bindings::BlockPos <
        'frame, 'local >] => object_arg!(args, 1usize, BlockPos), arg2 : [&
        fabric_bindings::BlockState < 'frame, 'local >] => object_arg!(args, 2usize,
        BlockState), arg3 : [bool] => args.scalars[0usize] != 0
    );
    event_api!(
        PlayerPickItemEventsEntity, [Option < fabric_bindings::ItemStack < 'frame, 'local
        >>], shared, [Send, Sync], ServerLifecycleEvents::SERVER_STOPPED, args, ['frame,
        'local], arg0 : [& fabric_bindings::ServerPlayer < 'frame, 'local >] =>
        object_arg!(args, 0usize, ServerPlayer), arg1 : [& fabric_bindings::Entity <
        'frame, 'local >] => object_arg!(args, 1usize, Entity), arg2 : [bool] => args
        .scalars[0usize] != 0
    );
    event_api!(
        ItemClickBehaviorCallbackEvent, [EventResult], shared, [Send, Sync],
        ServerLifecycleEvents::SERVER_STOPPED, args, ['frame, 'local], arg0 : [&
        fabric_bindings::ItemStack < 'frame, 'local >] => object_arg!(args, 0usize,
        ItemStack), arg1 : [& fabric_bindings::Slot < 'frame, 'local >] =>
        object_arg!(args, 1usize, Slot), arg2 : [& fabric_bindings::ItemStack < 'frame,
        'local >] => object_arg!(args, 2usize, ItemStack), arg3 : [&
        fabric_bindings::SlotAccess < 'frame, 'local >] => object_arg!(args, 3usize,
        SlotAccess), arg4 : [fabric_bindings::ClickAction] =>
        fabric_bindings::ClickAction::from_ordinal(args.scalars[0usize] as i32), arg5 :
        [& fabric_bindings::Player < 'frame, 'local >] => object_arg!(args, 4usize,
        Player)
    );
    event_api!(
        EnchantmentEventsAllowEnchanting, [TriState], shared, [Send, Sync],
        ServerLifecycleEvents::SERVER_STOPPED, args, ['frame, 'local], arg0 : [&
        fabric_bindings::EnchantmentHolder < 'frame, 'local >] => object_arg!(args,
        0usize, EnchantmentHolder), arg1 : [& fabric_bindings::ItemStack < 'frame, 'local
        >] => object_arg!(args, 1usize, ItemStack), arg2 :
        [fabric_bindings::EnchantingContext] =>
        fabric_bindings::EnchantingContext::from_ordinal(args.scalars[0usize] as i32)
    );
    event_api!(
        EnchantmentEventsModify, [()], shared, [Send, Sync],
        ServerLifecycleEvents::SERVER_STOPPED, args, ['frame, 'local], arg0 : [&
        fabric_bindings::ResourceKey < 'frame, 'local >] => object_arg!(args, 0usize,
        ResourceKey), arg1 : [& fabric_bindings::EnchantmentBuilder < 'frame, 'local >]
        => object_arg!(args, 1usize, EnchantmentBuilder), arg2 : [&
        fabric_bindings::ResourceSource < 'frame, 'local >] => object_arg!(args, 2usize,
        ResourceSource)
    );
    event_api!(
        EnchantmentEventsModifyWithLookup, [()], shared, [Send, Sync],
        ServerLifecycleEvents::SERVER_STOPPED, args, ['frame, 'local], arg0 : [&
        fabric_bindings::ResourceKey < 'frame, 'local >] => object_arg!(args, 0usize,
        ResourceKey), arg1 : [& fabric_bindings::EnchantmentBuilder < 'frame, 'local >]
        => object_arg!(args, 1usize, EnchantmentBuilder), arg2 : [&
        fabric_bindings::ResourceSource < 'frame, 'local >] => object_arg!(args, 2usize,
        ResourceSource), arg3 : [& fabric_bindings::HolderProvider < 'frame, 'local >] =>
        object_arg!(args, 3usize, HolderProvider)
    );
    event_api!(
        DefaultItemComponentEventsModify, [()], shared, [Send, Sync],
        ServerLifecycleEvents::SERVER_STOPPED, args, ['frame, 'local], arg0 : [&
        fabric_bindings::ItemComponentContext < 'frame, 'local >] => object_arg!(args,
        0usize, ItemComponentContext)
    );
    event_api!(
        BlockTransformerEventsModify, [()], shared, [Send, Sync],
        ServerLifecycleEvents::SERVER_STOPPED, args, ['frame, 'local], arg0 : [&
        fabric_bindings::ResourceKey < 'frame, 'local >] => object_arg!(args, 0usize,
        ResourceKey), arg1 : [& fabric_bindings::BlockTransforms < 'frame, 'local >] =>
        object_arg!(args, 1usize, BlockTransforms), arg2 : [&
        fabric_bindings::ResourceSource < 'frame, 'local >] => object_arg!(args, 2usize,
        ResourceSource), arg3 : [& fabric_bindings::HolderProvider < 'frame, 'local >] =>
        object_arg!(args, 3usize, HolderProvider)
    );
    event_api!(
        CreativeModeTabEventsModifyOutputAll, [()], shared, [Send, Sync],
        ServerLifecycleEvents::SERVER_STOPPED, args, ['frame, 'local], arg0 : [&
        fabric_bindings::CreativeModeTab < 'frame, 'local >] => object_arg!(args, 0usize,
        CreativeModeTab), arg1 : [& fabric_bindings::CreativeTabOutput < 'frame, 'local
        >] => object_arg!(args, 1usize, CreativeTabOutput)
    );
    event_api!(
        FabricDefaultAttributeRegistryModify, [()], shared, [Send, Sync],
        ServerLifecycleEvents::SERVER_STOPPED, args, ['frame, 'local], arg0 : [&
        fabric_bindings::DefaultAttributeContext < 'frame, 'local >] => object_arg!(args,
        0usize, DefaultAttributeContext)
    );
    event_api!(
        CommandRegistrationCallbackEvent, [()], shared, [Send, Sync],
        ServerLifecycleEvents::SERVER_STOPPED, args, ['frame, 'local], arg0 : [&
        fabric_bindings::ServerCommandDispatcher < 'frame, 'local >] => object_arg!(args,
        0usize, ServerCommandDispatcher), arg1 : [& fabric_bindings::CommandBuildContext
        < 'frame, 'local >] => object_arg!(args, 1usize, CommandBuildContext), arg2 :
        [fabric_bindings::CommandSelection] =>
        fabric_bindings::CommandSelection::from_ordinal(args.scalars[0usize] as i32)
    );
    event_api!(
        EntitySleepEventsModifyWakeUpPosition, chain[Option < [f64; 3] >], args, ['frame,
        'local], arg0 : [& fabric_bindings::LivingEntity < 'frame, 'local >] =>
        object_arg!(args, 0usize, LivingEntity), arg1 : [& fabric_bindings::BlockPos <
        'frame, 'local >] => object_arg!(args, 1usize, BlockPos), arg2 : [&
        fabric_bindings::BlockState < 'frame, 'local >] => object_arg!(args, 2usize,
        BlockState), arg3 : [Option < [f64; 3] >] => chain::position(args.scalars) ?
    );
    event_api!(
        ServerMessageDecoratorEventEvent, chain[Option < fabric_bindings::Component <
        'frame, 'local >>], args, ['frame, 'local], arg0 : [Option < &
        fabric_bindings::ServerPlayer < 'frame, 'local >>] => optional_arg!(args, 0usize,
        ServerPlayer), arg1 : [& fabric_bindings::Component < 'frame, 'local >] =>
        object_arg!(args, 1usize, Component)
    );
    event_api!(
        AdvancementEventsAllLoaded, [()], shared, [Send, Sync],
        ServerLifecycleEvents::SERVER_STOPPED, args, ['frame, 'local], arg0 : [&
        fabric_bindings::ResourceManager < 'frame, 'local >] => object_arg!(args, 0usize,
        ResourceManager), arg1 : [& fabric_bindings::AdvancementRegistry < 'frame, 'local
        >] => object_arg!(args, 1usize, AdvancementRegistry), arg2 : [&
        fabric_bindings::LookupProvider < 'frame, 'local >] => object_arg!(args, 2usize,
        LookupProvider)
    );
    event_api!(
        AdvancementEventsModify, [()], shared, [Send, Sync],
        ServerLifecycleEvents::SERVER_STOPPED, args, ['frame, 'local], arg0 : [&
        fabric_bindings::Identifier < 'frame, 'local >] => object_arg!(args, 0usize,
        Identifier), arg1 : [& fabric_bindings::AdvancementBuilder < 'frame, 'local >] =>
        object_arg!(args, 1usize, AdvancementBuilder), arg2 :
        [fabric_bindings::AdvancementSource] =>
        fabric_bindings::AdvancementSource::from_ordinal(args.scalars[0usize] as i32),
        arg3 : [& fabric_bindings::LookupProvider < 'frame, 'local >] =>
        object_arg!(args, 2usize, LookupProvider)
    );
    event_api!(
        AdvancementEventsReplace, [Option < fabric_bindings::Advancement < 'frame, 'local
        >>], shared, [Send, Sync], ServerLifecycleEvents::SERVER_STOPPED, args, ['frame,
        'local], arg0 : [& fabric_bindings::Identifier < 'frame, 'local >] =>
        object_arg!(args, 0usize, Identifier), arg1 : [& fabric_bindings::Advancement <
        'frame, 'local >] => object_arg!(args, 1usize, Advancement), arg2 :
        [fabric_bindings::AdvancementSource] =>
        fabric_bindings::AdvancementSource::from_ordinal(args.scalars[0usize] as i32),
        arg3 : [& fabric_bindings::LookupProvider < 'frame, 'local >] =>
        object_arg!(args, 2usize, LookupProvider)
    );
    event_api!(
        FluidFlowEventsAllow, [bool], shared, [Send, Sync],
        ServerLifecycleEvents::SERVER_STOPPED, args, ['frame, 'local], arg0 : [&
        fabric_bindings::FluidState < 'frame, 'local >] => object_arg!(args, 0usize,
        FluidState), arg1 : [& fabric_bindings::LevelAccessor < 'frame, 'local >] =>
        object_arg!(args, 1usize, LevelAccessor), arg2 : [& fabric_bindings::BlockPos <
        'frame, 'local >] => object_arg!(args, 2usize, BlockPos)
    );
    event_api!(
        DimensionEventsModifyAttributes, [()], shared, [Send, Sync],
        ServerLifecycleEvents::SERVER_STOPPED, args, ['frame, 'local], arg0 : [&
        fabric_bindings::DimensionHolder < 'frame, 'local >] => object_arg!(args, 0usize,
        DimensionHolder), arg1 : [& fabric_bindings::EnvironmentAttributes < 'frame,
        'local >] => object_arg!(args, 1usize, EnvironmentAttributes), arg2 : [&
        fabric_bindings::LookupProvider < 'frame, 'local >] => object_arg!(args, 2usize,
        LookupProvider)
    );
    event_api!(
        DynamicRegistrySetupCallbackEvent, [()], shared, [Send, Sync],
        ServerLifecycleEvents::SERVER_STOPPED, args, ['frame, 'local], arg0 : [&
        fabric_bindings::DynamicRegistryView < 'frame, 'local >] => object_arg!(args,
        0usize, DynamicRegistryView)
    );
    event_api!(
        LootTableEventsAllLoaded, [()], shared, [Send, Sync],
        ServerLifecycleEvents::SERVER_STOPPED, args, ['frame, 'local], arg0 : [&
        fabric_bindings::ResourceManager < 'frame, 'local >] => object_arg!(args, 0usize,
        ResourceManager), arg1 : [& fabric_bindings::LootTableRegistry < 'frame, 'local
        >] => object_arg!(args, 1usize, LootTableRegistry)
    );
    event_api!(
        LootTableEventsModify, [()], shared, [Send, Sync],
        ServerLifecycleEvents::SERVER_STOPPED, args, ['frame, 'local], arg0 : [&
        fabric_bindings::ResourceKey < 'frame, 'local >] => object_arg!(args, 0usize,
        ResourceKey), arg1 : [& fabric_bindings::LootTableBuilder < 'frame, 'local >] =>
        object_arg!(args, 1usize, LootTableBuilder), arg2 :
        [fabric_bindings::LootTableSource] =>
        fabric_bindings::LootTableSource::from_ordinal(args.scalars[0usize] as i32), arg3
        : [& fabric_bindings::LookupProvider < 'frame, 'local >] => object_arg!(args,
        2usize, LookupProvider)
    );
    event_api!(
        LootTableEventsModifyDrops, [()], shared, [Send, Sync],
        ServerLifecycleEvents::SERVER_STOPPED, args, ['frame, 'local], arg0 : [&
        fabric_bindings::LootTableHolder < 'frame, 'local >] => object_arg!(args, 0usize,
        LootTableHolder), arg1 : [& fabric_bindings::LootContext < 'frame, 'local >] =>
        object_arg!(args, 1usize, LootContext), arg2 : [& fabric_bindings::LootDrops <
        'frame, 'local >] => object_arg!(args, 2usize, LootDrops)
    );
    event_api!(
        LootTableEventsReplace, [Option < fabric_bindings::LootTable < 'frame, 'local
        >>], shared, [Send, Sync], ServerLifecycleEvents::SERVER_STOPPED, args, ['frame,
        'local], arg0 : [& fabric_bindings::ResourceKey < 'frame, 'local >] =>
        object_arg!(args, 0usize, ResourceKey), arg1 : [& fabric_bindings::LootTable <
        'frame, 'local >] => object_arg!(args, 1usize, LootTable), arg2 :
        [fabric_bindings::LootTableSource] =>
        fabric_bindings::LootTableSource::from_ordinal(args.scalars[0usize] as i32), arg3
        : [& fabric_bindings::LookupProvider < 'frame, 'local >] => object_arg!(args,
        2usize, LookupProvider)
    );
    pub use super::permissions::PermissionChecks;
    pub use super::permissions::OfflinePlayers;
    pub use super::offers::FluidProviders;
    pub use super::offers::ItemFluidProviders;
    pub struct AdvancementEvents;
    impl AdvancementEvents {
        ///net.fabricmc.fabric.api.advancement.v1.AdvancementEvents.ALL_LOADED from fabric-advancement-api-v1. Callback arguments are `resourceManager`, `advancementRegistry`, `registries`. Policy is `Ordered`.
        pub const ALL_LOADED: AdvancementEventsAllLoaded = AdvancementEventsAllLoaded(
            Key::new(183i32, "__rustfabric_use_v2[event.AdvancementEvents.ALL_LOADED]__"),
        );
        ///net.fabricmc.fabric.api.advancement.v1.AdvancementEvents.MODIFY from fabric-advancement-api-v1. Callback arguments are `id`, `builder`, `source`, `registries`. Policy is `Ordered`.
        pub const MODIFY: AdvancementEventsModify = AdvancementEventsModify(
            Key::new(184i32, "__rustfabric_use_v2[event.AdvancementEvents.MODIFY]__"),
        );
        ///net.fabricmc.fabric.api.advancement.v1.AdvancementEvents.REPLACE from fabric-advancement-api-v1. Callback arguments are `id`, `original`, `source`, `registries`. Policy is `FirstAdvancement`.
        pub const REPLACE: AdvancementEventsReplace = AdvancementEventsReplace(
            Key::new(185i32, "__rustfabric_use_v2[event.AdvancementEvents.REPLACE]__"),
        );
    }
    pub struct AttackBlockCallback;
    impl AttackBlockCallback {
        ///net.fabricmc.fabric.api.event.player.AttackBlockCallback.EVENT from fabric-events-interaction-v0. Callback arguments are `player`, `level`, `hand`, `pos`, `direction`. Policy is `FirstNonPass`.
        pub const EVENT: action::Action<105i32, AttackBlockCallbackEvent> = action::Action::new();
    }
    pub struct AttackEntityCallback;
    impl AttackEntityCallback {
        ///net.fabricmc.fabric.api.event.player.AttackEntityCallback.EVENT from fabric-events-interaction-v0. Callback arguments are `player`, `level`, `hand`, `entity`, `hitResult`. Policy is `FirstNonPass`.
        pub const EVENT: action::Action<106i32, AttackEntityCallbackEvent> = action::Action::new();
    }
    pub struct BlockEvents;
    impl BlockEvents {
        ///net.fabricmc.fabric.api.event.player.BlockEvents.USE_ITEM_ON from fabric-events-interaction-v0. Callback arguments are `itemStack`, `blockState`, `level`, `blockPos`, `player`, `interactionHand`, `blockHitResult`. Policy is `FirstNonNull`.
        pub const USE_ITEM_ON: BlockEventsUseItemOn = BlockEventsUseItemOn(
            Key::new(112i32, "__rustfabric_use_v2[event.BlockEvents.USE_ITEM_ON]__"),
        );
        ///net.fabricmc.fabric.api.event.player.BlockEvents.USE_WITHOUT_ITEM from fabric-events-interaction-v0. Callback arguments are `blockState`, `level`, `blockPos`, `player`, `blockHitResult`. Policy is `FirstNonNull`.
        pub const USE_WITHOUT_ITEM: BlockEventsUseWithoutItem = BlockEventsUseWithoutItem(
            Key::new(113i32, "__rustfabric_use_v2[event.BlockEvents.USE_WITHOUT_ITEM]__"),
        );
    }
    pub struct BlockTransformerEvents;
    impl BlockTransformerEvents {
        ///net.fabricmc.fabric.api.item.v1.BlockTransformerEvents.MODIFY from fabric-item-api-v1. Callback arguments are `key`, `transforms`, `source`, `registryInfoLookup`. Policy is `Ordered`.
        pub const MODIFY: BlockTransformerEventsModify = BlockTransformerEventsModify(
            Key::new(
                151i32,
                "__rustfabric_use_v2[event.BlockTransformerEvents.MODIFY]__",
            ),
        );
    }
    pub struct ClientboundConfigurationChannelEvents;
    impl ClientboundConfigurationChannelEvents {
        ///net.fabricmc.fabric.api.networking.v1.ClientboundConfigurationChannelEvents.REGISTER from fabric-networking-api-v1. Callback arguments are `listener`, `sender`, `server`, `channels`. Policy is `Notify`. Fabric can call this on Netty. Local listeners require `Send + Sync`. Live Java access returns an error off the game thread.
        pub const REGISTER: ClientboundConfigurationChannelEventsRegister = ClientboundConfigurationChannelEventsRegister(
            Key::new(
                132i32,
                "__rustfabric_use_v2[event.ClientboundConfigurationChannelEvents.REGISTER]__",
            ),
        );
        ///net.fabricmc.fabric.api.networking.v1.ClientboundConfigurationChannelEvents.UNREGISTER from fabric-networking-api-v1. Callback arguments are `listener`, `sender`, `server`, `channels`. Policy is `Notify`. Fabric can call this on Netty. Local listeners require `Send + Sync`. Live Java access returns an error off the game thread.
        pub const UNREGISTER: ClientboundConfigurationChannelEventsRegister = ClientboundConfigurationChannelEventsRegister(
            Key::new(
                133i32,
                "__rustfabric_use_v2[event.ClientboundConfigurationChannelEvents.UNREGISTER]__",
            ),
        );
    }
    pub struct ClientboundPlayChannelEvents;
    impl ClientboundPlayChannelEvents {
        ///net.fabricmc.fabric.api.networking.v1.ClientboundPlayChannelEvents.REGISTER from fabric-networking-api-v1. Callback arguments are `listener`, `sender`, `server`, `channels`. Policy is `Notify`. Fabric can call this on Netty. Local listeners require `Send + Sync`. Live Java access returns an error off the game thread.
        pub const REGISTER: ClientboundPlayChannelEventsRegister = ClientboundPlayChannelEventsRegister(
            Key::new(
                134i32,
                "__rustfabric_use_v2[event.ClientboundPlayChannelEvents.REGISTER]__",
            ),
        );
        ///net.fabricmc.fabric.api.networking.v1.ClientboundPlayChannelEvents.UNREGISTER from fabric-networking-api-v1. Callback arguments are `listener`, `sender`, `server`, `channels`. Policy is `Notify`. Fabric can call this on Netty. Local listeners require `Send + Sync`. Live Java access returns an error off the game thread.
        pub const UNREGISTER: ClientboundPlayChannelEventsRegister = ClientboundPlayChannelEventsRegister(
            Key::new(
                135i32,
                "__rustfabric_use_v2[event.ClientboundPlayChannelEvents.UNREGISTER]__",
            ),
        );
    }
    pub struct CommandRegistrationCallback;
    impl CommandRegistrationCallback {
        ///net.fabricmc.fabric.api.command.v2.CommandRegistrationCallback.EVENT from fabric-command-api-v2. Callback arguments are `dispatcher`, `buildContext`, `selection`. Policy is `Ordered`.
        pub const EVENT: CommandRegistrationCallbackEvent = CommandRegistrationCallbackEvent(
            Key::new(
                154i32,
                "__rustfabric_use_v2[event.CommandRegistrationCallback.EVENT]__",
            ),
        );
    }
    pub struct CommonLifecycleEvents;
    impl CommonLifecycleEvents {
        ///net.fabricmc.fabric.api.event.lifecycle.v1.CommonLifecycleEvents.TAGS_LOADED from fabric-lifecycle-events-v1. Callback arguments are `registries`, `client`. Policy is `Notify`.
        pub const TAGS_LOADED: CommonLifecycleEventsTagsLoaded = CommonLifecycleEventsTagsLoaded(
            Key::new(
                41i32,
                "__rustfabric_use_v2[event.CommonLifecycleEvents.TAGS_LOADED]__",
            ),
        );
    }
    pub struct CreativeModeTabEvents;
    impl CreativeModeTabEvents {
        ///net.fabricmc.fabric.api.creativetab.v1.CreativeModeTabEvents.MODIFY_OUTPUT_ALL from fabric-creative-tab-api-v1. Callback arguments are `tab`, `output`. Policy is `Ordered`.
        pub const MODIFY_OUTPUT_ALL: CreativeModeTabEventsModifyOutputAll = CreativeModeTabEventsModifyOutputAll(
            Key::new(
                152i32,
                "__rustfabric_use_v2[event.CreativeModeTabEvents.MODIFY_OUTPUT_ALL]__",
            ),
        );
    }
    pub struct DefaultItemComponentEvents;
    impl DefaultItemComponentEvents {
        ///net.fabricmc.fabric.api.item.v1.DefaultItemComponentEvents.MODIFY from fabric-item-api-v1. Callback arguments are `context`. Policy is `Ordered`.
        pub const MODIFY: DefaultItemComponentEventsModify = DefaultItemComponentEventsModify(
            Key::new(
                150i32,
                "__rustfabric_use_v2[event.DefaultItemComponentEvents.MODIFY]__",
            ),
        );
    }
    pub struct DimensionEvents;
    impl DimensionEvents {
        ///net.fabricmc.fabric.api.dimension.v1.DimensionEvents.MODIFY_ATTRIBUTES from fabric-dimensions-v1. Callback arguments are `dimension`, `attributes`, `registries`. Policy is `Ordered`.
        pub const MODIFY_ATTRIBUTES: DimensionEventsModifyAttributes = DimensionEventsModifyAttributes(
            Key::new(
                189i32,
                "__rustfabric_use_v2[event.DimensionEvents.MODIFY_ATTRIBUTES]__",
            ),
        );
    }
    pub struct DynamicRegistrySetupCallback;
    impl DynamicRegistrySetupCallback {
        ///net.fabricmc.fabric.api.event.registry.DynamicRegistrySetupCallback.EVENT from fabric-registry-sync-v0. Callback arguments are `registryView`. Policy is `Ordered`.
        pub const EVENT: DynamicRegistrySetupCallbackEvent = DynamicRegistrySetupCallbackEvent(
            Key::new(
                190i32,
                "__rustfabric_use_v2[event.DynamicRegistrySetupCallback.EVENT]__",
            ),
        );
    }
    pub struct EnchantmentEvents;
    impl EnchantmentEvents {
        ///net.fabricmc.fabric.api.item.v1.EnchantmentEvents.ALLOW_ENCHANTING from fabric-item-api-v1. Callback arguments are `enchantment`, `target`, `enchantingContext`. Policy is `FirstTriState`.
        pub const ALLOW_ENCHANTING: EnchantmentEventsAllowEnchanting = EnchantmentEventsAllowEnchanting(
            Key::new(
                146i32,
                "__rustfabric_use_v2[event.EnchantmentEvents.ALLOW_ENCHANTING]__",
            ),
        );
        ///net.fabricmc.fabric.api.item.v1.EnchantmentEvents.MODIFY from fabric-item-api-v1. Callback arguments are `key`, `builder`, `source`. Policy is `Ordered`. Deprecated by Fabric. Prefer `EnchantmentEvents::MODIFY_WITH_LOOKUP` in new code.
        pub const MODIFY: EnchantmentEventsModify = EnchantmentEventsModify(
            Key::new(147i32, "__rustfabric_use_v2[event.EnchantmentEvents.MODIFY]__"),
        );
        ///net.fabricmc.fabric.api.item.v1.EnchantmentEvents.MODIFY_WITH_LOOKUP from fabric-item-api-v1. Callback arguments are `key`, `builder`, `source`, `registryInfoLookup`. Policy is `Ordered`.
        pub const MODIFY_WITH_LOOKUP: EnchantmentEventsModifyWithLookup = EnchantmentEventsModifyWithLookup(
            Key::new(
                148i32,
                "__rustfabric_use_v2[event.EnchantmentEvents.MODIFY_WITH_LOOKUP]__",
            ),
        );
    }
    pub struct EntityElytraEvents;
    impl EntityElytraEvents {
        ///net.fabricmc.fabric.api.entity.event.v1.EntityElytraEvents.ALLOW from fabric-entity-events-v1. Callback arguments are `entity`. Policy is `StopOnFalse`.
        pub const ALLOW: EntityElytraEventsAllow = EntityElytraEventsAllow(
            Key::new(115i32, "__rustfabric_use_v2[event.EntityElytraEvents.ALLOW]__"),
        );
        ///net.fabricmc.fabric.api.entity.event.v1.EntityElytraEvents.CUSTOM from fabric-entity-events-v1. Callback arguments are `entity`, `tickElytra`. Policy is `StopOnTrue`.
        pub const CUSTOM: EntityElytraEventsCustom = EntityElytraEventsCustom(
            Key::new(116i32, "__rustfabric_use_v2[event.EntityElytraEvents.CUSTOM]__"),
        );
    }
    pub struct EntitySleepEvents;
    impl EntitySleepEvents {
        ///net.fabricmc.fabric.api.entity.event.v1.EntitySleepEvents.START_SLEEPING from fabric-entity-events-v1. Callback arguments are `entity`, `sleepingPos`. Policy is `Notify`.
        pub const START_SLEEPING: EntitySleepEventsStartSleeping = EntitySleepEventsStartSleeping(
            Key::new(
                0i32,
                "__rustfabric_use_v2[event.EntitySleepEvents.START_SLEEPING]__",
            ),
        );
        ///net.fabricmc.fabric.api.entity.event.v1.EntitySleepEvents.STOP_SLEEPING from fabric-entity-events-v1. Callback arguments are `entity`, `sleepingPos`. Policy is `Notify`.
        pub const STOP_SLEEPING: EntitySleepEventsStartSleeping = EntitySleepEventsStartSleeping(
            Key::new(
                1i32,
                "__rustfabric_use_v2[event.EntitySleepEvents.STOP_SLEEPING]__",
            ),
        );
        ///net.fabricmc.fabric.api.entity.event.v1.EntitySleepEvents.ALLOW_RESETTING_TIME from fabric-entity-events-v1. Callback arguments are `player`. Policy is `StopOnFalse`.
        pub const ALLOW_RESETTING_TIME: EntitySleepEventsAllowResettingTime = EntitySleepEventsAllowResettingTime(
            Key::new(
                2i32,
                "__rustfabric_use_v2[event.EntitySleepEvents.ALLOW_RESETTING_TIME]__",
            ),
        );
        ///net.fabricmc.fabric.api.entity.event.v1.EntitySleepEvents.ALLOW_SETTING_SPAWN from fabric-entity-events-v1. Callback arguments are `player`, `sleepingPos`. Policy is `StopOnFalse`.
        pub const ALLOW_SETTING_SPAWN: EntitySleepEventsAllowSettingSpawn = EntitySleepEventsAllowSettingSpawn(
            Key::new(
                3i32,
                "__rustfabric_use_v2[event.EntitySleepEvents.ALLOW_SETTING_SPAWN]__",
            ),
        );
        ///net.fabricmc.fabric.api.entity.event.v1.EntitySleepEvents.SET_BED_OCCUPATION_STATE from fabric-entity-events-v1. Callback arguments are `entity`, `sleepingPos`, `bedState`, `occupied`. Policy is `StopOnTrue`.
        pub const SET_BED_OCCUPATION_STATE: EntitySleepEventsSetBedOccupationState = EntitySleepEventsSetBedOccupationState(
            Key::new(
                117i32,
                "__rustfabric_use_v2[event.EntitySleepEvents.SET_BED_OCCUPATION_STATE]__",
            ),
        );
        ///net.fabricmc.fabric.api.entity.event.v1.EntitySleepEvents.ALLOW_BED from fabric-entity-events-v1. Callback arguments are `entity`, `sleepingPos`, `state`, `vanillaResult`. Policy is `FirstEventResult`.
        pub const ALLOW_BED: EntitySleepEventsAllowBed = EntitySleepEventsAllowBed(
            Key::new(139i32, "__rustfabric_use_v2[event.EntitySleepEvents.ALLOW_BED]__"),
        );
        ///net.fabricmc.fabric.api.entity.event.v1.EntitySleepEvents.ALLOW_NEARBY_MONSTERS from fabric-entity-events-v1. Callback arguments are `player`, `sleepingPos`, `vanillaResult`. Policy is `FirstEventResult`.
        pub const ALLOW_NEARBY_MONSTERS: EntitySleepEventsAllowNearbyMonsters = EntitySleepEventsAllowNearbyMonsters(
            Key::new(
                140i32,
                "__rustfabric_use_v2[event.EntitySleepEvents.ALLOW_NEARBY_MONSTERS]__",
            ),
        );
        ///net.fabricmc.fabric.api.entity.event.v1.EntitySleepEvents.ALLOW_SLEEPING from fabric-entity-events-v1. Callback arguments are `player`, `sleepingPos`. Policy is `FirstSleepingProblem`.
        pub const ALLOW_SLEEPING: EntitySleepEventsAllowSleeping = EntitySleepEventsAllowSleeping(
            Key::new(
                141i32,
                "__rustfabric_use_v2[event.EntitySleepEvents.ALLOW_SLEEPING]__",
            ),
        );
        ///net.fabricmc.fabric.api.entity.event.v1.EntitySleepEvents.MODIFY_SLEEPING_DIRECTION from fabric-entity-events-v1. Callback arguments are `entity`, `sleepingPos`, `sleepingDirection`. Policy is `ChainDirection`.
        pub const MODIFY_SLEEPING_DIRECTION: EntitySleepEventsModifySleepingDirection = EntitySleepEventsModifySleepingDirection(
            Key::new(
                142i32,
                "__rustfabric_use_v2[event.EntitySleepEvents.MODIFY_SLEEPING_DIRECTION]__",
            ),
        );
        ///net.fabricmc.fabric.api.entity.event.v1.EntitySleepEvents.MODIFY_WAKE_UP_POSITION from fabric-entity-events-v1. Callback arguments are `entity`, `sleepingPos`, `bedState`, `wakeUpPos`. Policy is `ChainPosition`.
        pub const MODIFY_WAKE_UP_POSITION: EntitySleepEventsModifyWakeUpPosition = EntitySleepEventsModifyWakeUpPosition(
            Key::new(
                161i32,
                "__rustfabric_use_v2[event.EntitySleepEvents.MODIFY_WAKE_UP_POSITION]__",
            ),
        );
    }
    pub struct EntityTrackingEvents;
    impl EntityTrackingEvents {
        ///net.fabricmc.fabric.api.networking.v1.EntityTrackingEvents.START_TRACKING from fabric-networking-api-v1. Callback arguments are `trackedEntity`, `player`. Policy is `Notify`.
        pub const START_TRACKING: EntityTrackingEventsStartTracking = EntityTrackingEventsStartTracking(
            Key::new(
                95i32,
                "__rustfabric_use_v2[event.EntityTrackingEvents.START_TRACKING]__",
            ),
        );
        ///net.fabricmc.fabric.api.networking.v1.EntityTrackingEvents.STOP_TRACKING from fabric-networking-api-v1. Callback arguments are `trackedEntity`, `player`. Policy is `Notify`.
        pub const STOP_TRACKING: EntityTrackingEventsStartTracking = EntityTrackingEventsStartTracking(
            Key::new(
                96i32,
                "__rustfabric_use_v2[event.EntityTrackingEvents.STOP_TRACKING]__",
            ),
        );
    }
    pub struct FabricDefaultAttributeRegistry;
    impl FabricDefaultAttributeRegistry {
        ///net.fabricmc.fabric.api.object.builder.v1.entity.FabricDefaultAttributeRegistry.MODIFY from fabric-object-builder-api-v1. Callback arguments are `context`. Policy is `Ordered`.
        pub const MODIFY: FabricDefaultAttributeRegistryModify = FabricDefaultAttributeRegistryModify(
            Key::new(
                153i32,
                "__rustfabric_use_v2[event.FabricDefaultAttributeRegistry.MODIFY]__",
            ),
        );
    }
    pub struct FluidFlowEvents;
    impl FluidFlowEvents {
        ///net.fabricmc.fabric.api.block.v1.FluidFlowEvents.ALLOW from fabric-block-api-v1. Callback arguments are `fluid`, `level`, `fluidPosition`. Policy is `StopOnFalse`.
        pub const ALLOW: FluidFlowEventsAllow = FluidFlowEventsAllow(
            Key::new(186i32, "__rustfabric_use_v2[event.FluidFlowEvents.ALLOW]__"),
        );
    }
    pub struct FluidStorage;
    impl FluidStorage {
        ///net.fabricmc.fabric.api.transfer.v1.fluid.FluidStorage.GENERAL_COMBINED_PROVIDER from fabric-transfer-api-v1. Callback arguments are `item`. Policy is `CombinedFluids`.
        pub const GENERAL_COMBINED_PROVIDER: FluidProviders = FluidProviders(
            Key::new(
                197i32,
                "__rustfabric_use_v2[event.FluidStorage.GENERAL_COMBINED_PROVIDER]__",
            ),
        );
        ///net.fabricmc.fabric.api.transfer.v1.fluid.FluidStorage.COMBINED_ITEM_API_PROVIDER from fabric-transfer-api-v1. Callback arguments are `item`. Policy is `ItemFluids`. Register with an ItemKey and listener during common initialization. Fabric combines per-item answers in registration order before ordinary fallback.
        pub const COMBINED_ITEM_API_PROVIDER: ItemFluidProviders = ItemFluidProviders(
            Key::new(
                233i32,
                "__rustfabric_use_v2[event.FluidStorage.COMBINED_ITEM_API_PROVIDER]__",
            ),
        );
    }
    pub struct ItemClickBehaviorCallback;
    impl ItemClickBehaviorCallback {
        ///net.fabricmc.fabric.api.item.v1.ItemClickBehaviorCallback.EVENT from fabric-item-api-v1. Callback arguments are `hoveredItem`, `hoveredSlot`, `itemHeldByCursor`, `slotHeldByCursor`, `clickAction`, `player`. Policy is `FirstEventResult`.
        pub const EVENT: ItemClickBehaviorCallbackEvent = ItemClickBehaviorCallbackEvent(
            Key::new(
                145i32,
                "__rustfabric_use_v2[event.ItemClickBehaviorCallback.EVENT]__",
            ),
        );
    }
    pub struct ItemEvents;
    impl ItemEvents {
        ///net.fabricmc.fabric.api.event.player.ItemEvents.USE_ON from fabric-events-interaction-v0. Callback arguments are `useOnContext`. Policy is `FirstNonNull`.
        pub const USE_ON: ItemEventsUseOn = ItemEventsUseOn(
            Key::new(110i32, "__rustfabric_use_v2[event.ItemEvents.USE_ON]__"),
        );
        ///net.fabricmc.fabric.api.event.player.ItemEvents.USE from fabric-events-interaction-v0. Callback arguments are `level`, `player`, `interactionHand`. Policy is `FirstNonNull`.
        pub const USE: ItemEventsUse = ItemEventsUse(
            Key::new(111i32, "__rustfabric_use_v2[event.ItemEvents.USE]__"),
        );
    }
    pub struct LootTableEvents;
    impl LootTableEvents {
        ///net.fabricmc.fabric.api.loot.v3.LootTableEvents.ALL_LOADED from fabric-loot-api-v3. Callback arguments are `resourceManager`, `lootRegistry`. Policy is `Ordered`.
        pub const ALL_LOADED: LootTableEventsAllLoaded = LootTableEventsAllLoaded(
            Key::new(191i32, "__rustfabric_use_v2[event.LootTableEvents.ALL_LOADED]__"),
        );
        ///net.fabricmc.fabric.api.loot.v3.LootTableEvents.MODIFY from fabric-loot-api-v3. Callback arguments are `key`, `tableBuilder`, `source`, `holder`. Policy is `Ordered`.
        pub const MODIFY: LootTableEventsModify = LootTableEventsModify(
            Key::new(192i32, "__rustfabric_use_v2[event.LootTableEvents.MODIFY]__"),
        );
        ///net.fabricmc.fabric.api.loot.v3.LootTableEvents.MODIFY_DROPS from fabric-loot-api-v3. Callback arguments are `holder`, `context`, `drops`. Policy is `Ordered`.
        pub const MODIFY_DROPS: LootTableEventsModifyDrops = LootTableEventsModifyDrops(
            Key::new(193i32, "__rustfabric_use_v2[event.LootTableEvents.MODIFY_DROPS]__"),
        );
        ///net.fabricmc.fabric.api.loot.v3.LootTableEvents.REPLACE from fabric-loot-api-v3. Callback arguments are `key`, `original`, `source`, `holder`. Policy is `FirstLootTable`.
        pub const REPLACE: LootTableEventsReplace = LootTableEventsReplace(
            Key::new(194i32, "__rustfabric_use_v2[event.LootTableEvents.REPLACE]__"),
        );
    }
    pub struct PermissionEvents;
    impl PermissionEvents {
        ///net.fabricmc.fabric.api.permission.v1.PermissionEvents.ON_REQUEST from fabric-permission-api-v1. Callback arguments are `subject` and `permission`. Policy is `PermissionRequest`.
        pub const ON_REQUEST: PermissionChecks = PermissionChecks(
            Key::new(195i32, "__rustfabric_use_v2[event.PermissionEvents.ON_REQUEST]__"),
        );
        ///net.fabricmc.fabric.api.permission.v1.PermissionEvents.PREPARE_OFFLINE_PLAYER from fabric-permission-api-v1. Callback arguments are `subject`. Policy is `PrepareOffline`.
        pub const PREPARE_OFFLINE_PLAYER: OfflinePlayers = OfflinePlayers(
            Key::new(
                196i32,
                "__rustfabric_use_v2[event.PermissionEvents.PREPARE_OFFLINE_PLAYER]__",
            ),
        );
    }
    pub struct PlayerBlockBreakEvents;
    impl PlayerBlockBreakEvents {
        ///net.fabricmc.fabric.api.event.player.PlayerBlockBreakEvents.BEFORE from fabric-events-interaction-v0. Callback arguments are `level`, `player`, `pos`, `state`, `blockEntity`. Policy is `StopOnFalse`.
        pub const BEFORE: PlayerBlockBreakEventsBefore = PlayerBlockBreakEventsBefore(
            Key::new(25i32, "__rustfabric_use_v2[event.PlayerBlockBreakEvents.BEFORE]__"),
        );
        ///net.fabricmc.fabric.api.event.player.PlayerBlockBreakEvents.AFTER from fabric-events-interaction-v0. Callback arguments are `level`, `player`, `pos`, `state`, `blockEntity`. Policy is `Notify`.
        pub const AFTER: PlayerBlockBreakEventsAfter = PlayerBlockBreakEventsAfter(
            Key::new(26i32, "__rustfabric_use_v2[event.PlayerBlockBreakEvents.AFTER]__"),
        );
        ///net.fabricmc.fabric.api.event.player.PlayerBlockBreakEvents.CANCELED from fabric-events-interaction-v0. Callback arguments are `level`, `player`, `pos`, `state`, `blockEntity`. Policy is `Notify`.
        pub const CANCELED: PlayerBlockBreakEventsAfter = PlayerBlockBreakEventsAfter(
            Key::new(
                27i32,
                "__rustfabric_use_v2[event.PlayerBlockBreakEvents.CANCELED]__",
            ),
        );
    }
    pub struct PlayerPickItemEvents;
    impl PlayerPickItemEvents {
        ///net.fabricmc.fabric.api.event.player.PlayerPickItemEvents.BLOCK from fabric-events-interaction-v0. Callback arguments are `player`, `pos`, `state`, `requestIncludeData`. Policy is `FirstItemStack`.
        pub const BLOCK: PlayerPickItemEventsBlock = PlayerPickItemEventsBlock(
            Key::new(143i32, "__rustfabric_use_v2[event.PlayerPickItemEvents.BLOCK]__"),
        );
        ///net.fabricmc.fabric.api.event.player.PlayerPickItemEvents.ENTITY from fabric-events-interaction-v0. Callback arguments are `player`, `entity`, `requestIncludeData`. Policy is `FirstItemStack`.
        pub const ENTITY: PlayerPickItemEventsEntity = PlayerPickItemEventsEntity(
            Key::new(144i32, "__rustfabric_use_v2[event.PlayerPickItemEvents.ENTITY]__"),
        );
    }
    pub struct ServerBlockEntityEvents;
    impl ServerBlockEntityEvents {
        ///net.fabricmc.fabric.api.event.lifecycle.v1.ServerBlockEntityEvents.BLOCK_ENTITY_LOAD from fabric-lifecycle-events-v1. Callback arguments are `blockEntity`, `level`. Policy is `Notify`.
        pub const BLOCK_ENTITY_LOAD: ServerBlockEntityEventsBlockEntityLoad = ServerBlockEntityEventsBlockEntityLoad(
            Key::new(
                42i32,
                "__rustfabric_use_v2[event.ServerBlockEntityEvents.BLOCK_ENTITY_LOAD]__",
            ),
        );
        ///net.fabricmc.fabric.api.event.lifecycle.v1.ServerBlockEntityEvents.BLOCK_ENTITY_UNLOAD from fabric-lifecycle-events-v1. Callback arguments are `blockEntity`, `level`. Policy is `Notify`.
        pub const BLOCK_ENTITY_UNLOAD: ServerBlockEntityEventsBlockEntityLoad = ServerBlockEntityEventsBlockEntityLoad(
            Key::new(
                43i32,
                "__rustfabric_use_v2[event.ServerBlockEntityEvents.BLOCK_ENTITY_UNLOAD]__",
            ),
        );
    }
    pub struct ServerChunkEvents;
    impl ServerChunkEvents {
        ///net.fabricmc.fabric.api.event.lifecycle.v1.ServerChunkEvents.CHUNK_LOAD from fabric-lifecycle-events-v1. Callback arguments are `level`, `chunk`, `generated`. Policy is `Notify`.
        pub const CHUNK_LOAD: ServerChunkEventsChunkLoad = ServerChunkEventsChunkLoad(
            Key::new(44i32, "__rustfabric_use_v2[event.ServerChunkEvents.CHUNK_LOAD]__"),
        );
        ///net.fabricmc.fabric.api.event.lifecycle.v1.ServerChunkEvents.CHUNK_UNLOAD from fabric-lifecycle-events-v1. Callback arguments are `level`, `chunk`. Policy is `Notify`.
        pub const CHUNK_UNLOAD: ServerChunkEventsChunkUnload = ServerChunkEventsChunkUnload(
            Key::new(
                45i32,
                "__rustfabric_use_v2[event.ServerChunkEvents.CHUNK_UNLOAD]__",
            ),
        );
        ///net.fabricmc.fabric.api.event.lifecycle.v1.ServerChunkEvents.FULL_CHUNK_STATUS_CHANGE from fabric-lifecycle-events-v1. Callback arguments are `level`, `chunk`, `oldChunkStatus`, `newChunkStatus`. Policy is `Notify`.
        pub const FULL_CHUNK_STATUS_CHANGE: ServerChunkEventsFullChunkStatusChange = ServerChunkEventsFullChunkStatusChange(
            Key::new(
                46i32,
                "__rustfabric_use_v2[event.ServerChunkEvents.FULL_CHUNK_STATUS_CHANGE]__",
            ),
        );
        ///net.fabricmc.fabric.api.event.lifecycle.v1.ServerChunkEvents.CHUNK_GENERATE from fabric-lifecycle-events-v1. Callback arguments are `level`, `chunk`. Policy is `Notify`. Deprecated by Fabric. Prefer `ServerChunkEvents::CHUNK_LOAD` in new code.
        pub const CHUNK_GENERATE: ServerChunkEventsChunkUnload = ServerChunkEventsChunkUnload(
            Key::new(
                120i32,
                "__rustfabric_use_v2[event.ServerChunkEvents.CHUNK_GENERATE]__",
            ),
        );
    }
    pub struct ServerConfigurationConnectionEvents;
    impl ServerConfigurationConnectionEvents {
        ///net.fabricmc.fabric.api.networking.v1.ServerConfigurationConnectionEvents.BEFORE_CONFIGURE from fabric-networking-api-v1. Callback arguments are `listener`, `server`. Policy is `Notify`. Fabric can call this on Netty. Local listeners require `Send + Sync`. Live Java access returns an error off the game thread.
        pub const BEFORE_CONFIGURE: ServerConfigurationConnectionEventsBeforeConfigure = ServerConfigurationConnectionEventsBeforeConfigure(
            Key::new(
                97i32,
                "__rustfabric_use_v2[event.ServerConfigurationConnectionEvents.BEFORE_CONFIGURE]__",
            ),
        );
        ///net.fabricmc.fabric.api.networking.v1.ServerConfigurationConnectionEvents.CONFIGURE from fabric-networking-api-v1. Callback arguments are `listener`, `server`. Policy is `Notify`. Fabric can call this on Netty. Local listeners require `Send + Sync`. Live Java access returns an error off the game thread.
        pub const CONFIGURE: ServerConfigurationConnectionEventsBeforeConfigure = ServerConfigurationConnectionEventsBeforeConfigure(
            Key::new(
                98i32,
                "__rustfabric_use_v2[event.ServerConfigurationConnectionEvents.CONFIGURE]__",
            ),
        );
        ///net.fabricmc.fabric.api.networking.v1.ServerConfigurationConnectionEvents.DISCONNECT from fabric-networking-api-v1. Callback arguments are `listener`, `server`. Policy is `Notify`. Fabric can call this on Netty. Local listeners require `Send + Sync`. Live Java access returns an error off the game thread.
        pub const DISCONNECT: ServerConfigurationConnectionEventsBeforeConfigure = ServerConfigurationConnectionEventsBeforeConfigure(
            Key::new(
                99i32,
                "__rustfabric_use_v2[event.ServerConfigurationConnectionEvents.DISCONNECT]__",
            ),
        );
    }
    pub struct ServerEntityCombatEvents;
    impl ServerEntityCombatEvents {
        ///net.fabricmc.fabric.api.entity.event.v1.ServerEntityCombatEvents.AFTER_KILLED_OTHER_ENTITY from fabric-entity-events-v1. Callback arguments are `level`, `entity`, `killedEntity`, `damageSource`. Policy is `Notify`.
        pub const AFTER_KILLED_OTHER_ENTITY: ServerEntityCombatEventsAfterKilledOtherEntity = ServerEntityCombatEventsAfterKilledOtherEntity(
            Key::new(
                4i32,
                "__rustfabric_use_v2[event.ServerEntityCombatEvents.AFTER_KILLED_OTHER_ENTITY]__",
            ),
        );
    }
    pub struct ServerEntityEvents;
    impl ServerEntityEvents {
        ///net.fabricmc.fabric.api.event.lifecycle.v1.ServerEntityEvents.ENTITY_LOAD from fabric-lifecycle-events-v1. Callback arguments are `entity`, `level`. Policy is `Notify`.
        pub const ENTITY_LOAD: ServerEntityEventsEntityLoad = ServerEntityEventsEntityLoad(
            Key::new(
                47i32,
                "__rustfabric_use_v2[event.ServerEntityEvents.ENTITY_LOAD]__",
            ),
        );
        ///net.fabricmc.fabric.api.event.lifecycle.v1.ServerEntityEvents.ALLOW_LOAD from fabric-lifecycle-events-v1. Callback arguments are `entity`, `level`, `spawnReason`, `isLoadedFromDisk`. Policy is `StopOnFalse`.
        pub const ALLOW_LOAD: ServerEntityEventsAllowLoad = ServerEntityEventsAllowLoad(
            Key::new(48i32, "__rustfabric_use_v2[event.ServerEntityEvents.ALLOW_LOAD]__"),
        );
        ///net.fabricmc.fabric.api.event.lifecycle.v1.ServerEntityEvents.ENTITY_UNLOAD from fabric-lifecycle-events-v1. Callback arguments are `entity`, `level`. Policy is `Notify`.
        pub const ENTITY_UNLOAD: ServerEntityEventsEntityLoad = ServerEntityEventsEntityLoad(
            Key::new(
                49i32,
                "__rustfabric_use_v2[event.ServerEntityEvents.ENTITY_UNLOAD]__",
            ),
        );
        ///net.fabricmc.fabric.api.event.lifecycle.v1.ServerEntityEvents.EQUIPMENT_CHANGE from fabric-lifecycle-events-v1. Callback arguments are `livingEntity`, `equipmentSlot`, `previousStack`, `currentStack`. Policy is `Notify`.
        pub const EQUIPMENT_CHANGE: ServerEntityEventsEquipmentChange = ServerEntityEventsEquipmentChange(
            Key::new(
                50i32,
                "__rustfabric_use_v2[event.ServerEntityEvents.EQUIPMENT_CHANGE]__",
            ),
        );
    }
    pub struct ServerEntityLevelChangeEvents;
    impl ServerEntityLevelChangeEvents {
        ///net.fabricmc.fabric.api.entity.event.v1.ServerEntityLevelChangeEvents.AFTER_ENTITY_CHANGE_LEVEL from fabric-entity-events-v1. Callback arguments are `originalEntity`, `newEntity`, `origin`, `destination`. Policy is `Notify`.
        pub const AFTER_ENTITY_CHANGE_LEVEL: ServerEntityLevelChangeEventsAfterEntityChangeLevel = ServerEntityLevelChangeEventsAfterEntityChangeLevel(
            Key::new(
                5i32,
                "__rustfabric_use_v2[event.ServerEntityLevelChangeEvents.AFTER_ENTITY_CHANGE_LEVEL]__",
            ),
        );
        ///net.fabricmc.fabric.api.entity.event.v1.ServerEntityLevelChangeEvents.AFTER_PLAYER_CHANGE_LEVEL from fabric-entity-events-v1. Callback arguments are `player`, `origin`, `destination`. Policy is `Notify`.
        pub const AFTER_PLAYER_CHANGE_LEVEL: ServerEntityLevelChangeEventsAfterPlayerChangeLevel = ServerEntityLevelChangeEventsAfterPlayerChangeLevel(
            Key::new(
                6i32,
                "__rustfabric_use_v2[event.ServerEntityLevelChangeEvents.AFTER_PLAYER_CHANGE_LEVEL]__",
            ),
        );
    }
    pub struct ServerLevelEvents;
    impl ServerLevelEvents {
        ///net.fabricmc.fabric.api.event.lifecycle.v1.ServerLevelEvents.LOAD from fabric-lifecycle-events-v1. Callback arguments are `server`, `level`. Policy is `Notify`.
        pub const LOAD: ServerLevelEventsLoad = ServerLevelEventsLoad(
            Key::new(51i32, "__rustfabric_use_v2[event.ServerLevelEvents.LOAD]__"),
        );
        ///net.fabricmc.fabric.api.event.lifecycle.v1.ServerLevelEvents.UNLOAD from fabric-lifecycle-events-v1. Callback arguments are `server`, `level`. Policy is `Notify`.
        pub const UNLOAD: ServerLevelEventsLoad = ServerLevelEventsLoad(
            Key::new(52i32, "__rustfabric_use_v2[event.ServerLevelEvents.UNLOAD]__"),
        );
    }
    pub struct ServerLifecycleEvents;
    impl ServerLifecycleEvents {
        ///net.fabricmc.fabric.api.event.lifecycle.v1.ServerLifecycleEvents.SERVER_STARTING from fabric-lifecycle-events-v1. Callback arguments are `server`. Policy is `Notify`.
        pub const SERVER_STARTING: ServerEvent = ServerEvent(
            Key::new(
                53i32,
                "__rustfabric_use_v2[event.ServerLifecycleEvents.SERVER_STARTING]__",
            ),
        );
        ///net.fabricmc.fabric.api.event.lifecycle.v1.ServerLifecycleEvents.SERVER_STARTED from fabric-lifecycle-events-v1. Callback arguments are `server`. Policy is `Notify`.
        pub const SERVER_STARTED: ServerEvent = ServerEvent(
            Key::new(
                54i32,
                "__rustfabric_use_v2[event.ServerLifecycleEvents.SERVER_STARTED]__",
            ),
        );
        ///net.fabricmc.fabric.api.event.lifecycle.v1.ServerLifecycleEvents.SERVER_STOPPING from fabric-lifecycle-events-v1. Callback arguments are `server`. Policy is `Notify`.
        pub const SERVER_STOPPING: ServerEvent = ServerEvent(
            Key::new(
                55i32,
                "__rustfabric_use_v2[event.ServerLifecycleEvents.SERVER_STOPPING]__",
            ),
        );
        ///net.fabricmc.fabric.api.event.lifecycle.v1.ServerLifecycleEvents.SERVER_STOPPED from fabric-lifecycle-events-v1. Callback arguments are `server`. Policy is `Notify`.
        pub const SERVER_STOPPED: ServerEvent = ServerEvent(
            Key::new(
                56i32,
                "__rustfabric_use_v2[event.ServerLifecycleEvents.SERVER_STOPPED]__",
            ),
        );
        ///net.fabricmc.fabric.api.event.lifecycle.v1.ServerLifecycleEvents.SYNC_DATA_PACK_CONTENTS from fabric-lifecycle-events-v1. Callback arguments are `player`, `joined`. Policy is `Notify`.
        pub const SYNC_DATA_PACK_CONTENTS: ServerLifecycleEventsSyncDataPackContents = ServerLifecycleEventsSyncDataPackContents(
            Key::new(
                57i32,
                "__rustfabric_use_v2[event.ServerLifecycleEvents.SYNC_DATA_PACK_CONTENTS]__",
            ),
        );
        ///net.fabricmc.fabric.api.event.lifecycle.v1.ServerLifecycleEvents.START_DATA_PACK_RELOAD from fabric-lifecycle-events-v1. Callback arguments are `server`, `resourceManager`. Policy is `Notify`.
        pub const START_DATA_PACK_RELOAD: ServerLifecycleEventsStartDataPackReload = ServerLifecycleEventsStartDataPackReload(
            Key::new(
                58i32,
                "__rustfabric_use_v2[event.ServerLifecycleEvents.START_DATA_PACK_RELOAD]__",
            ),
        );
        ///net.fabricmc.fabric.api.event.lifecycle.v1.ServerLifecycleEvents.END_DATA_PACK_RELOAD from fabric-lifecycle-events-v1. Callback arguments are `server`, `resourceManager`, `success`. Policy is `Notify`.
        pub const END_DATA_PACK_RELOAD: ServerLifecycleEventsEndDataPackReload = ServerLifecycleEventsEndDataPackReload(
            Key::new(
                59i32,
                "__rustfabric_use_v2[event.ServerLifecycleEvents.END_DATA_PACK_RELOAD]__",
            ),
        );
        ///net.fabricmc.fabric.api.event.lifecycle.v1.ServerLifecycleEvents.BEFORE_SAVE from fabric-lifecycle-events-v1. Callback arguments are `server`, `flush`, `force`. Policy is `Notify`.
        pub const BEFORE_SAVE: ServerLifecycleEventsBeforeSave = ServerLifecycleEventsBeforeSave(
            Key::new(
                60i32,
                "__rustfabric_use_v2[event.ServerLifecycleEvents.BEFORE_SAVE]__",
            ),
        );
        ///net.fabricmc.fabric.api.event.lifecycle.v1.ServerLifecycleEvents.AFTER_SAVE from fabric-lifecycle-events-v1. Callback arguments are `server`, `flush`, `force`. Policy is `Notify`.
        pub const AFTER_SAVE: ServerLifecycleEventsBeforeSave = ServerLifecycleEventsBeforeSave(
            Key::new(
                61i32,
                "__rustfabric_use_v2[event.ServerLifecycleEvents.AFTER_SAVE]__",
            ),
        );
    }
    pub struct ServerLivingEntityEvents;
    impl ServerLivingEntityEvents {
        ///net.fabricmc.fabric.api.entity.event.v1.ServerLivingEntityEvents.ALLOW_DAMAGE from fabric-entity-events-v1. Callback arguments are `entity`, `source`, `amount`. Policy is `StopOnFalse`.
        pub const ALLOW_DAMAGE: ServerLivingEntityEventsAllowDamage = ServerLivingEntityEventsAllowDamage(
            Key::new(
                7i32,
                "__rustfabric_use_v2[event.ServerLivingEntityEvents.ALLOW_DAMAGE]__",
            ),
        );
        ///net.fabricmc.fabric.api.entity.event.v1.ServerLivingEntityEvents.AFTER_DAMAGE from fabric-entity-events-v1. Callback arguments are `entity`, `source`, `baseDamageTaken`, `damageTaken`, `blocked`. Policy is `Notify`.
        pub const AFTER_DAMAGE: ServerLivingEntityEventsAfterDamage = ServerLivingEntityEventsAfterDamage(
            Key::new(
                8i32,
                "__rustfabric_use_v2[event.ServerLivingEntityEvents.AFTER_DAMAGE]__",
            ),
        );
        ///net.fabricmc.fabric.api.entity.event.v1.ServerLivingEntityEvents.ALLOW_DEATH from fabric-entity-events-v1. Callback arguments are `entity`, `damageSource`, `damageAmount`. Policy is `StopOnFalse`.
        pub const ALLOW_DEATH: ServerLivingEntityEventsAllowDamage = ServerLivingEntityEventsAllowDamage(
            Key::new(
                9i32,
                "__rustfabric_use_v2[event.ServerLivingEntityEvents.ALLOW_DEATH]__",
            ),
        );
        ///net.fabricmc.fabric.api.entity.event.v1.ServerLivingEntityEvents.AFTER_DEATH from fabric-entity-events-v1. Callback arguments are `entity`, `damageSource`. Policy is `Notify`.
        pub const AFTER_DEATH: ServerLivingEntityEventsAfterDeath = ServerLivingEntityEventsAfterDeath(
            Key::new(
                10i32,
                "__rustfabric_use_v2[event.ServerLivingEntityEvents.AFTER_DEATH]__",
            ),
        );
        ///net.fabricmc.fabric.api.entity.event.v1.ServerLivingEntityEvents.MOB_CONVERSION from fabric-entity-events-v1. Callback arguments are `previous`, `converted`, `conversionContext`. Policy is `Notify`.
        pub const MOB_CONVERSION: ServerLivingEntityEventsMobConversion = ServerLivingEntityEventsMobConversion(
            Key::new(
                118i32,
                "__rustfabric_use_v2[event.ServerLivingEntityEvents.MOB_CONVERSION]__",
            ),
        );
    }
    pub struct ServerLoginConnectionEvents;
    impl ServerLoginConnectionEvents {
        ///net.fabricmc.fabric.api.networking.v1.ServerLoginConnectionEvents.INIT from fabric-networking-api-v1. Callback arguments are `listener`, `server`. Policy is `Notify`. Fabric can call this on Netty. Local listeners require `Send + Sync`. Live Java access returns an error off the game thread.
        pub const INIT: ServerLoginConnectionEventsInit = ServerLoginConnectionEventsInit(
            Key::new(
                125i32,
                "__rustfabric_use_v2[event.ServerLoginConnectionEvents.INIT]__",
            ),
        );
        ///net.fabricmc.fabric.api.networking.v1.ServerLoginConnectionEvents.QUERY_START from fabric-networking-api-v1. Callback arguments are `listener`, `server`, `sender`, `synchronizer`. Policy is `Notify`. Fabric can call this on Netty. Local listeners require `Send + Sync`. Live Java access returns an error off the game thread.
        pub const QUERY_START: ServerLoginConnectionEventsQueryStart = ServerLoginConnectionEventsQueryStart(
            Key::new(
                126i32,
                "__rustfabric_use_v2[event.ServerLoginConnectionEvents.QUERY_START]__",
            ),
        );
        ///net.fabricmc.fabric.api.networking.v1.ServerLoginConnectionEvents.DISCONNECT from fabric-networking-api-v1. Callback arguments are `listener`, `server`. Policy is `Notify`. Fabric can call this on Netty. Local listeners require `Send + Sync`. Live Java access returns an error off the game thread.
        pub const DISCONNECT: ServerLoginConnectionEventsInit = ServerLoginConnectionEventsInit(
            Key::new(
                127i32,
                "__rustfabric_use_v2[event.ServerLoginConnectionEvents.DISCONNECT]__",
            ),
        );
    }
    pub struct ServerMessageDecoratorEvent;
    impl ServerMessageDecoratorEvent {
        ///net.fabricmc.fabric.api.message.v1.ServerMessageDecoratorEvent.EVENT from fabric-message-api-v1. Callback arguments are `player`, `plain`. Policy is `ChainComponent`.
        pub const EVENT: ServerMessageDecoratorEventEvent = ServerMessageDecoratorEventEvent(
            Key::new(
                162i32,
                "__rustfabric_use_v2[event.ServerMessageDecoratorEvent.EVENT]__",
            ),
        );
    }
    pub struct ServerMessageEvents;
    impl ServerMessageEvents {
        ///net.fabricmc.fabric.api.message.v1.ServerMessageEvents.ALLOW_CHAT_MESSAGE from fabric-message-api-v1. Callback arguments are `message`, `sender`, `boundChatType`. Policy is `StopOnFalse`.
        pub const ALLOW_CHAT_MESSAGE: ServerMessageEventsAllowChatMessage = ServerMessageEventsAllowChatMessage(
            Key::new(
                82i32,
                "__rustfabric_use_v2[event.ServerMessageEvents.ALLOW_CHAT_MESSAGE]__",
            ),
        );
        ///net.fabricmc.fabric.api.message.v1.ServerMessageEvents.ALLOW_GAME_MESSAGE from fabric-message-api-v1. Callback arguments are `server`, `message`, `overlay`. Policy is `StopOnFalse`.
        pub const ALLOW_GAME_MESSAGE: ServerMessageEventsAllowGameMessage = ServerMessageEventsAllowGameMessage(
            Key::new(
                83i32,
                "__rustfabric_use_v2[event.ServerMessageEvents.ALLOW_GAME_MESSAGE]__",
            ),
        );
        ///net.fabricmc.fabric.api.message.v1.ServerMessageEvents.ALLOW_COMMAND_MESSAGE from fabric-message-api-v1. Callback arguments are `message`, `source`, `boundChatType`. Policy is `StopOnFalse`.
        pub const ALLOW_COMMAND_MESSAGE: ServerMessageEventsAllowCommandMessage = ServerMessageEventsAllowCommandMessage(
            Key::new(
                84i32,
                "__rustfabric_use_v2[event.ServerMessageEvents.ALLOW_COMMAND_MESSAGE]__",
            ),
        );
        ///net.fabricmc.fabric.api.message.v1.ServerMessageEvents.CHAT_MESSAGE from fabric-message-api-v1. Callback arguments are `message`, `sender`, `boundChatType`. Policy is `Notify`.
        pub const CHAT_MESSAGE: ServerMessageEventsChatMessage = ServerMessageEventsChatMessage(
            Key::new(
                85i32,
                "__rustfabric_use_v2[event.ServerMessageEvents.CHAT_MESSAGE]__",
            ),
        );
        ///net.fabricmc.fabric.api.message.v1.ServerMessageEvents.GAME_MESSAGE from fabric-message-api-v1. Callback arguments are `server`, `message`, `overlay`. Policy is `Notify`.
        pub const GAME_MESSAGE: ServerMessageEventsGameMessage = ServerMessageEventsGameMessage(
            Key::new(
                86i32,
                "__rustfabric_use_v2[event.ServerMessageEvents.GAME_MESSAGE]__",
            ),
        );
        ///net.fabricmc.fabric.api.message.v1.ServerMessageEvents.COMMAND_MESSAGE from fabric-message-api-v1. Callback arguments are `message`, `source`, `boundChatType`. Policy is `Notify`.
        pub const COMMAND_MESSAGE: ServerMessageEventsCommandMessage = ServerMessageEventsCommandMessage(
            Key::new(
                87i32,
                "__rustfabric_use_v2[event.ServerMessageEvents.COMMAND_MESSAGE]__",
            ),
        );
    }
    pub struct ServerMobEffectEvents;
    impl ServerMobEffectEvents {
        ///net.fabricmc.fabric.api.entity.event.v1.effect.ServerMobEffectEvents.ALLOW_ADD from fabric-entity-events-v1. Callback arguments are `effectInstance`, `entity`, `ctx`. Policy is `StopOnFalse`.
        pub const ALLOW_ADD: ServerMobEffectEventsAllowAdd = ServerMobEffectEventsAllowAdd(
            Key::new(
                15i32,
                "__rustfabric_use_v2[event.ServerMobEffectEvents.ALLOW_ADD]__",
            ),
        );
        ///net.fabricmc.fabric.api.entity.event.v1.effect.ServerMobEffectEvents.BEFORE_ADD from fabric-entity-events-v1. Callback arguments are `effectInstance`, `entity`, `ctx`. Policy is `Notify`.
        pub const BEFORE_ADD: ServerMobEffectEventsBeforeAdd = ServerMobEffectEventsBeforeAdd(
            Key::new(
                16i32,
                "__rustfabric_use_v2[event.ServerMobEffectEvents.BEFORE_ADD]__",
            ),
        );
        ///net.fabricmc.fabric.api.entity.event.v1.effect.ServerMobEffectEvents.AFTER_ADD from fabric-entity-events-v1. Callback arguments are `effectInstance`, `entity`, `ctx`. Policy is `Notify`.
        pub const AFTER_ADD: ServerMobEffectEventsBeforeAdd = ServerMobEffectEventsBeforeAdd(
            Key::new(
                17i32,
                "__rustfabric_use_v2[event.ServerMobEffectEvents.AFTER_ADD]__",
            ),
        );
        ///net.fabricmc.fabric.api.entity.event.v1.effect.ServerMobEffectEvents.ALLOW_EARLY_REMOVE from fabric-entity-events-v1. Callback arguments are `effectInstance`, `entity`, `ctx`. Policy is `StopOnFalse`.
        pub const ALLOW_EARLY_REMOVE: ServerMobEffectEventsAllowAdd = ServerMobEffectEventsAllowAdd(
            Key::new(
                18i32,
                "__rustfabric_use_v2[event.ServerMobEffectEvents.ALLOW_EARLY_REMOVE]__",
            ),
        );
        ///net.fabricmc.fabric.api.entity.event.v1.effect.ServerMobEffectEvents.BEFORE_REMOVE from fabric-entity-events-v1. Callback arguments are `effectInstance`, `entity`, `ctx`. Policy is `Notify`.
        pub const BEFORE_REMOVE: ServerMobEffectEventsBeforeAdd = ServerMobEffectEventsBeforeAdd(
            Key::new(
                19i32,
                "__rustfabric_use_v2[event.ServerMobEffectEvents.BEFORE_REMOVE]__",
            ),
        );
        ///net.fabricmc.fabric.api.entity.event.v1.effect.ServerMobEffectEvents.AFTER_REMOVE from fabric-entity-events-v1. Callback arguments are `effectInstance`, `entity`, `ctx`. Policy is `Notify`.
        pub const AFTER_REMOVE: ServerMobEffectEventsBeforeAdd = ServerMobEffectEventsBeforeAdd(
            Key::new(
                20i32,
                "__rustfabric_use_v2[event.ServerMobEffectEvents.AFTER_REMOVE]__",
            ),
        );
    }
    pub struct ServerPlayConnectionEvents;
    impl ServerPlayConnectionEvents {
        ///net.fabricmc.fabric.api.networking.v1.ServerPlayConnectionEvents.INIT from fabric-networking-api-v1. Callback arguments are `listener`, `server`. Policy is `Notify`.
        pub const INIT: ServerPlayConnectionEventsInit = ServerPlayConnectionEventsInit(
            Key::new(
                100i32,
                "__rustfabric_use_v2[event.ServerPlayConnectionEvents.INIT]__",
            ),
        );
        ///net.fabricmc.fabric.api.networking.v1.ServerPlayConnectionEvents.JOIN from fabric-networking-api-v1. Callback arguments are `listener`, `sender`, `server`. Policy is `Notify`.
        pub const JOIN: ServerPlayConnectionEventsJoin = ServerPlayConnectionEventsJoin(
            Key::new(
                101i32,
                "__rustfabric_use_v2[event.ServerPlayConnectionEvents.JOIN]__",
            ),
        );
        ///net.fabricmc.fabric.api.networking.v1.ServerPlayConnectionEvents.DISCONNECT from fabric-networking-api-v1. Callback arguments are `listener`, `server`. Policy is `Notify`. Fabric can call this on Netty. Local listeners require `Send + Sync`. Live Java access returns an error off the game thread.
        pub const DISCONNECT: ServerPlayConnectionEventsInit = ServerPlayConnectionEventsInit(
            Key::new(
                102i32,
                "__rustfabric_use_v2[event.ServerPlayConnectionEvents.DISCONNECT]__",
            ),
        );
    }
    pub struct ServerPlayerEvents;
    impl ServerPlayerEvents {
        ///net.fabricmc.fabric.api.entity.event.v1.ServerPlayerEvents.COPY_FROM from fabric-entity-events-v1. Callback arguments are `oldPlayer`, `newPlayer`, `alive`. Policy is `Notify`.
        pub const COPY_FROM: ServerPlayerEventsCopyFrom = ServerPlayerEventsCopyFrom(
            Key::new(11i32, "__rustfabric_use_v2[event.ServerPlayerEvents.COPY_FROM]__"),
        );
        ///net.fabricmc.fabric.api.entity.event.v1.ServerPlayerEvents.AFTER_RESPAWN from fabric-entity-events-v1. Callback arguments are `oldPlayer`, `newPlayer`, `alive`. Policy is `Notify`.
        pub const AFTER_RESPAWN: ServerPlayerEventsCopyFrom = ServerPlayerEventsCopyFrom(
            Key::new(
                12i32,
                "__rustfabric_use_v2[event.ServerPlayerEvents.AFTER_RESPAWN]__",
            ),
        );
        ///net.fabricmc.fabric.api.entity.event.v1.ServerPlayerEvents.JOIN from fabric-entity-events-v1. Callback arguments are `player`. Policy is `Notify`.
        pub const JOIN: ServerPlayerEventsJoin = ServerPlayerEventsJoin(
            Key::new(13i32, "__rustfabric_use_v2[event.ServerPlayerEvents.JOIN]__"),
        );
        ///net.fabricmc.fabric.api.entity.event.v1.ServerPlayerEvents.LEAVE from fabric-entity-events-v1. Callback arguments are `player`. Policy is `Notify`.
        pub const LEAVE: ServerPlayerEventsJoin = ServerPlayerEventsJoin(
            Key::new(14i32, "__rustfabric_use_v2[event.ServerPlayerEvents.LEAVE]__"),
        );
        ///net.fabricmc.fabric.api.entity.event.v1.ServerPlayerEvents.ALLOW_DEATH from fabric-entity-events-v1. Callback arguments are `player`, `damageSource`, `damageAmount`. Policy is `StopOnFalse`. Deprecated by Fabric. Prefer `ServerLivingEntityEvents::ALLOW_DEATH` in new code.
        pub const ALLOW_DEATH: ServerPlayerEventsAllowDeath = ServerPlayerEventsAllowDeath(
            Key::new(
                119i32,
                "__rustfabric_use_v2[event.ServerPlayerEvents.ALLOW_DEATH]__",
            ),
        );
    }
    pub struct ServerTickEvents;
    impl ServerTickEvents {
        ///net.fabricmc.fabric.api.event.lifecycle.v1.ServerTickEvents.START_SERVER_TICK from fabric-lifecycle-events-v1. Callback arguments are `server`. Policy is `Notify`.
        pub const START_SERVER_TICK: tick::Tick<62i32, ServerEvent> = tick::Tick::new();
        ///net.fabricmc.fabric.api.event.lifecycle.v1.ServerTickEvents.END_SERVER_TICK from fabric-lifecycle-events-v1. Callback arguments are `server`. Policy is `Notify`.
        pub const END_SERVER_TICK: tick::Tick<63i32, ServerEvent> = tick::Tick::new();
        ///net.fabricmc.fabric.api.event.lifecycle.v1.ServerTickEvents.START_LEVEL_TICK from fabric-lifecycle-events-v1. Callback arguments are `level`. Policy is `Notify`.
        pub const START_LEVEL_TICK: tick::Tick<64i32, ServerTickEventsStartLevelTick> = tick::Tick::new();
        ///net.fabricmc.fabric.api.event.lifecycle.v1.ServerTickEvents.END_LEVEL_TICK from fabric-lifecycle-events-v1. Callback arguments are `level`. Policy is `Notify`.
        pub const END_LEVEL_TICK: tick::Tick<65i32, ServerTickEventsStartLevelTick> = tick::Tick::new();
    }
    pub struct UseBlockCallback;
    impl UseBlockCallback {
        ///net.fabricmc.fabric.api.event.player.UseBlockCallback.EVENT from fabric-events-interaction-v0. Callback arguments are `player`, `level`, `hand`, `hitResult`. Policy is `FirstNonPass`.
        pub const EVENT: action::Action<107i32, UseBlockCallbackEvent> = action::Action::new();
    }
    pub struct UseEntityCallback;
    impl UseEntityCallback {
        ///net.fabricmc.fabric.api.event.player.UseEntityCallback.EVENT from fabric-events-interaction-v0. Callback arguments are `player`, `level`, `hand`, `entity`, `hitResult`. Policy is `FirstNonPass`.
        pub const EVENT: action::Action<108i32, UseEntityCallbackEvent> = action::Action::new();
    }
    pub struct UseItemCallback;
    impl UseItemCallback {
        ///net.fabricmc.fabric.api.event.player.UseItemCallback.EVENT from fabric-events-interaction-v0. Callback arguments are `player`, `level`, `hand`. Policy is `FirstNonPass`.
        pub const EVENT: action::Action<109i32, UseItemCallbackEvent> = action::Action::new();
    }
}
