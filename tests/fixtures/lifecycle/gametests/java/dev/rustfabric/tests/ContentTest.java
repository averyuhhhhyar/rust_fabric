package dev.rustfabric.tests;

import java.util.concurrent.FutureTask;
import java.util.concurrent.TimeUnit;
import java.util.ArrayList;
import net.fabricmc.fabric.api.creativetab.v1.CreativeModeTabEvents;
import net.fabricmc.fabric.api.creativetab.v1.FabricCreativeModeTabOutput;
import net.fabricmc.fabric.api.gametest.v1.GameTest;
import net.fabricmc.fabric.api.transfer.v1.fluid.FluidStorage;
import net.fabricmc.fabric.api.transfer.v1.fluid.FluidVariant;
import net.fabricmc.fabric.api.transfer.v1.transaction.Transaction;
import net.fabricmc.fabric.api.transfer.v1.item.ItemStorage;
import net.fabricmc.fabric.api.transfer.v1.item.ItemVariant;
import net.fabricmc.fabric.api.transfer.v1.storage.SlottedStorage;
import net.fabricmc.fabric.api.transfer.v1.storage.Storage;
import net.fabricmc.fabric.api.lookup.v1.block.BlockApiLookup;
import net.minecraft.world.level.material.FlowingFluid;
import net.minecraft.world.level.material.Fluid;
import net.minecraft.world.level.block.LiquidBlock;
import net.minecraft.world.item.BucketItem;
import net.minecraft.world.level.material.Fluids;
import net.minecraft.core.BlockPos;
import net.minecraft.core.Direction;
import net.minecraft.world.item.BlockItem;
import net.minecraft.world.item.context.UseOnContext;
import net.minecraft.world.level.block.Block;
import net.minecraft.world.level.block.entity.BlockEntity;
import net.minecraft.world.level.block.Blocks;
import net.minecraft.world.level.block.sounds.BlockSoundSets;
import net.minecraft.world.phys.BlockHitResult;
import net.minecraft.world.phys.Vec3;
import net.minecraft.world.InteractionHand;
import net.minecraft.world.InteractionResult;
import net.minecraft.world.item.CreativeModeTab;
import net.minecraft.resources.ResourceKey;
import net.minecraft.core.registries.Registries;
import net.minecraft.core.registries.BuiltInRegistries;
import net.minecraft.gametest.framework.GameTestHelper;
import net.minecraft.nbt.NbtOps;
import net.minecraft.resources.Identifier;
import net.minecraft.world.item.Item;
import net.minecraft.world.item.ItemStack;
import net.minecraft.world.item.Rarity;
import net.minecraft.world.level.GameType;

public final class ContentTest {
    private static Item item(String path) {
        var id = Identifier.parse("rustfabric_lifecycle:" + path);
        return BuiltInRegistries.ITEM.getOptional(id).orElseThrow();
    }

    @SuppressWarnings("unchecked")
    private static BlockApiLookup<Storage<Identifier>, Direction> chargeLookup() {
        BlockApiLookup<?, Direction> api = BlockApiLookup.get(
            Identifier.parse("rustfabric_lifecycle:rustfabric_resource/charge"), Storage.class, Direction.class);
        return (BlockApiLookup<Storage<Identifier>, Direction>) api;
    }

    @GameTest
    public void modProtocol(GameTestHelper test) {
        var id = net.fabricmc.fabric.api.modprotocol.v1.ModProtocolIds.feature("rustfabric_lifecycle/notice");
        var protocol = net.fabricmc.fabric.api.modprotocol.v1.ModProtocolRegistry.get(id);
        if (protocol == null || !protocol.id().equals(id) || !protocol.name().equals("Lifecycle ✓🦀")
                || !protocol.version().equals("1.0.0") || !protocol.requireOnClient().isEmpty()
                || !protocol.requireOnServer().isEmpty()
                || !net.fabricmc.fabric.api.modprotocol.v1.ModProtocolRegistry.getAll().contains(protocol)) {
            throw new AssertionError("Rust feature protocol missing or unexpectedly required");
        }
        test.succeed();
    }

    @GameTest
    public void typedComponents(GameTestHelper test) {
        var registry = BuiltInRegistries.DATA_COMPONENT_TYPE;
        var count = registry.getOptional(Identifier.parse("rustfabric_lifecycle:counter")).orElseThrow();
        var locked = registry.getOptional(Identifier.parse("rustfabric_lifecycle:locked")).orElseThrow();
        var egg = item("glider_spawn_egg").getDefaultInstance();
        test.assertTrue(Integer.valueOf(0).equals(egg.get(count)) && Boolean.FALSE.equals(egg.get(locked)),
            "Later default callbacks preserve zero and false");
        test.assertTrue(item("plain").getDefaultInstance().get(count) == null,
            "Later callback clears the earlier default");
        test.assertTrue(item("gem").getDefaultInstance().get(count) == null,
            "Unrelated item remains default-free");
        var player = test.makeMockServerPlayer(GameType.SURVIVAL);
        var item = item("counter");
        var hand = InteractionHand.MAIN_HAND;
        var stack = item.getDefaultInstance();
        player.setItemInHand(hand, stack);
        var slot = (player.getInventory().getSelectedSlot() + 1) % 9;
        var sibling = stack.copy();
        player.getInventory().setItem(slot, sibling);
        test.assertTrue(item.use(test.getLevel(), player, hand) == InteractionResult.SUCCESS_SERVER
            && Integer.valueOf(Integer.MIN_VALUE).equals(stack.get(count)) && Boolean.FALSE.equals(stack.get(locked))
            && sibling.get(count) == null && sibling.get(locked) == null, "Components stay on the observed stack");
        var copy = stack.copy();
        test.assertTrue(ItemStack.isSameItemSameComponents(copy, stack)
            && !ItemStack.isSameItemSameComponents(sibling, stack), "Stack component equality");
        test.assertTrue(item.use(test.getLevel(), player, hand) == InteractionResult.SUCCESS_SERVER
            && ItemStack.isSameItemSameComponents(sibling, stack) && !ItemStack.isSameItemSameComponents(copy, stack)
            && Integer.valueOf(Integer.MIN_VALUE).equals(copy.get(count)) && Boolean.FALSE.equals(copy.get(locked)),
            "Clearing the original preserves the snapshot");
        test.succeed();
    }

    @GameTest
    public void declaredBlocks(GameTestHelper test) throws Exception {
        var id = Identifier.parse("rustfabric_lifecycle:beacon_brick");
        var block = BuiltInRegistries.BLOCK.getOptional(id).orElseThrow();
        var item = BuiltInRegistries.ITEM.getOptional(id).orElseThrow();
        test.assertTrue(item instanceof BlockItem placed && placed.getBlock() == block
            && block.asItem() == item && Item.BY_BLOCK.get(block) == item, "Both block-item directions");
        test.assertTrue(block.getDescriptionId().equals("block.rustfabric_lifecycle.beacon_brick")
            && item.getDescriptionId().equals(block.getDescriptionId()), "Shared block language key");

        var level = test.getLevel();
        LookupChecks.verify(test);
        var support = new BlockPos(1, 0, 1);
        test.setBlock(support, Blocks.STONE);
        var player = test.makeMockServerPlayer(GameType.SURVIVAL);
        var stack = new ItemStack(item, 2);
        player.setItemInHand(InteractionHand.MAIN_HAND, stack);
        var target = test.absolutePos(support);
        var hit = new BlockHitResult(Vec3.atCenterOf(target), Direction.UP, target, false);
        var result = item.useOn(new UseOnContext(player, InteractionHand.MAIN_HAND, hit));
        var state = test.getBlockState(support.above());
        test.assertTrue(result.consumesAction() && stack.getCount() == 1 && state.is(block),
            "Placement consumes one block item");
        test.assertTrue(Block.stateById(Block.getId(state)) == state, "Registered state ID round trip");
        test.assertTrue(state.getLightEmission() == 12 && state.getDestroySpeed(level, target.above()) == 3
            && block.getExplosionResistance() == 7 && state.getSounds().orElseThrow().equals(BlockSoundSets.GLASS),
            "Block properties survive placement");
        var use = hit.withPosition(target.above());
        player.setItemInHand(InteractionHand.MAIN_HAND, ItemStack.EMPTY);
        player.setHealth(7);
        var worker = new FutureTask<>(() -> state.useWithoutItem(level, player, use));
        Thread.startVirtualThread(worker);
        test.assertTrue(worker.get(2, TimeUnit.SECONDS) == InteractionResult.FAIL && player.getHealth() == 7,
            "Worker rejected before touching live player state");
        test.assertTrue(state.useWithoutItem(level, player, use) == InteractionResult.SUCCESS_SERVER
            && player.getHealth() == 8, "Owner thread enters Rust and changes health once");
        player.setHealth(player.getMaxHealth());
        test.assertTrue(state.useWithoutItem(level, player, use) == InteractionResult.FAIL,
            "Rust can reject the default action");
        var power = net.fabricmc.fabric.api.lookup.v1.block.BlockApiLookup.get(
            Identifier.parse("rustfabric_lifecycle:power"), Integer.class, Direction.class);
        var at = target.above();
        test.assertTrue(power.find(level, at, null) == Integer.MIN_VALUE
            && power.find(level, at, Direction.DOWN) == null
            && power.find(level, at, Direction.UP) == at.getY(), "Java sees the sided Rust block provider");
        var external = net.fabricmc.fabric.api.lookup.v1.block.BlockApiLookup.get(
            Identifier.parse("rustfabric_events_test:power"), Integer.class, Direction.class);
        var signal = new java.util.concurrent.atomic.AtomicInteger(Integer.MIN_VALUE);
        external.registerForBlocks((world, pos, current, instance, side) ->
            side == null ? signal.get() : null, block);
        test.assertTrue(state.useWithoutItem(level, player, use) == InteractionResult.CONSUME,
            "Rust sees the other mod's provider even after an earlier miss");
        signal.set(Integer.MAX_VALUE);
        test.assertTrue(state.useWithoutItem(level, player, use) == InteractionResult.SUCCESS_SERVER,
            "Rust fluid simulation and exact rollback followed by accepted partial insertion");
        // A partly full destination tests rollback across two independent
        // containers. The first slot in the source is intentionally nonfungible.
        level.setBlockAndUpdate(at.north(), Blocks.BARREL.defaultBlockState());
        level.setBlockAndUpdate(at.south(), Blocks.BARREL.defaultBlockState());
        level.setBlockAndUpdate(at.east(), state);
        var north = (net.minecraft.world.Container) level.getBlockEntity(at.north());
        var south = (net.minecraft.world.Container) level.getBlockEntity(at.south());
        var gem = item("gem");
        var named = gem.getDefaultInstance();
        named.set(net.minecraft.core.component.DataComponents.CUSTOM_NAME, net.minecraft.network.chat.Component.literal("keep"));
        north.setItem(0, named);
        south.setItem(0, new ItemStack(gem, 15));
        for (int i = 1; i < south.getContainerSize(); ++i) south.setItem(i, new ItemStack(Blocks.STONE, 64));
        signal.set(26);
        test.assertTrue(state.useWithoutItem(level, player, use) == InteractionResult.SUCCESS_SERVER,
            "Rust moves items and fluid through Fabric transactions");
        test.assertTrue(north.getItem(0).getHoverName().getString().equals("keep") && north.getItem(0).getCount() == 1
            && north.getItem(1).is(gem) && north.getItem(1).getCount() == 2
            && south.getItem(0).is(gem) && south.getItem(0).getCount() == 16,
            "A failed exact transfer, simulation and final one-item transfer preserve both inventories");
        signal.set(30);
        test.assertTrue(state.useWithoutItem(level, player, use) == InteractionResult.SUCCESS_SERVER,
            "Transfer whole charge units through a sided resource channel");
        var api = chargeLookup();
        var charge = Identifier.parse("rustfabric_lifecycle:charge");
        var source = api.find(level, at, Direction.NORTH);
        var destination = api.find(level, at.east(), null);
        test.assertTrue(source != null && destination != null && api.find(level, at, Direction.WEST) == null
            && source.iterator().next().getAmount() == 70 && destination.iterator().next().getAmount() == 7,
            "An independent Java mod sees sided resources and exact transfer amounts");
        try (var outer = Transaction.openOuter()) {
            test.assertTrue(source.insert(Identifier.parse("other:charge"), 1, outer) == 0,
                "Unrelated resources cannot be inserted");
            try (var inner = outer.openNested()) {
                test.assertTrue(source.insert(charge, Long.MAX_VALUE, inner) == 50, "Insert is capacity limited");
                inner.commit();
            }
            test.assertTrue(source.iterator().next().getAmount() == 120, "Nested insert visible in outer transaction");
        }
        test.assertTrue(source.iterator().next().getAmount() == 70, "Aborting outer rolls back nested insert");
        north.clearContent();
        south.clearContent();
        level.setBlockAndUpdate(at.north(), Blocks.AIR.defaultBlockState());
        level.setBlockAndUpdate(at.south(), Blocks.AIR.defaultBlockState());
        level.setBlockAndUpdate(at.east(), Blocks.AIR.defaultBlockState());
        var off = InteractionHand.OFF_HAND;
        player.setItemInHand(off, item("plain").getDefaultInstance());
        signal.set(27);
        test.assertTrue(state.useWithoutItem(level, player, use) == InteractionResult.SUCCESS_SERVER
            && player.getItemInHand(off).is(item) && player.getItemInHand(off).getCount() == 1,
            "Rust fills the smaller held container only after aborting the partial exact transfer");
        signal.set(28);
        try (var outer = Transaction.openOuter()) {
            test.assertTrue(state.useWithoutItem(level, player, use) == InteractionResult.SUCCESS_SERVER
                && player.getItemInHand(off).is(item), "An active outer transaction prevents reentrant transfer");
            outer.commit();
        }
        signal.set(29);
        test.assertTrue(state.useWithoutItem(level, player, use) == InteractionResult.SUCCESS_SERVER
            && player.getItemInHand(off).is(item("plain")) && player.getItemInHand(off).getCount() == 1
            && player.getItemInHand(InteractionHand.MAIN_HAND).isEmpty(), "Draining restores the off-hand item only");
        var tank = FluidStorage.SIDED.find(level, at, Direction.UP);
        test.assertTrue(tank != null && FluidStorage.SIDED.find(level, at, Direction.DOWN) == null,
            "Fabric consumer sees only exposed faces");
        var water = FluidVariant.of(Fluids.WATER);
        try (var outer = Transaction.openOuter()) {
            test.assertTrue(tank.insert(FluidVariant.of(Fluids.LAVA), 1, outer) == 0, "Tank cannot mix fluids");
            try (var nested = outer.openNested()) {
                test.assertTrue(tank.extract(water, 80999, nested) == 80999, "Fabric reads Rust-filled tank");
                nested.commit();
            }
        }
        var registries = level.registryAccess();
        var saved = level.getBlockEntity(at).saveWithFullMetadata(registries);
        var reloaded = BlockEntity.loadStatic(at, state, saved, registries);
        test.assertTrue(reloaded != null && reloaded.saveWithFullMetadata(registries)
            .getCompound("RustFabricTank").orElseThrow().getLong("amount").orElseThrow() == 80999,
            "Outer rollback restores contents and saved tank survives reload");
        var resource = reloaded.saveWithFullMetadata(registries).getCompound("RustFabricResource").orElseThrow();
        test.assertTrue(resource.getLong("amount").orElseThrow() == 70
            && charge.toString().equals(resource.getString("id").orElseThrow()), "Resource saved independently of fluid");
        var legacy = saved.copy();
        legacy.getCompound("RustFabricResource").orElseThrow().putString("id", "other:charge");
        var old = BlockEntity.loadStatic(at, state, legacy, registries);
        test.assertTrue(old != null && "other:charge".equals(old.saveWithFullMetadata(registries)
            .getCompound("RustFabricResource").orElseThrow().getString("id").orElseThrow()),
            "Loading a different channel cannot silently relabel units");
        test.setBlock(support.above(), Blocks.AIR);
        try (var tx = Transaction.openOuter()) {
            test.assertTrue(source.extract(charge, 1, tx) == 0 && source.insert(charge, 1, tx) == 0
                && api.find(level, at, null) == null, "A removed block cannot accept or yield resources");
            test.assertTrue(tank.extract(water, 1, tx) == 0, "Removed tanks cannot be drained");
        }
        test.assertTrue(power.find(level, at, null) == null, "No stale block after replacement");
        player.setHealth(7);
        test.assertTrue(state.useWithoutItem(level, player, use) == InteractionResult.FAIL
            && player.getHealth() == 7, "Stale action rejected after removal");

        // Use a new block entity for the bucket round trip. The previous handle is detached.
        test.setBlock(support.above(), block);
        var replacement = level.getBlockState(at);
        var custom = FluidStorage.SIDED.find(level, at, Direction.UP);
        var nectar = FluidVariant.of(BuiltInRegistries.FLUID.getOptional(
            Identifier.parse("rustfabric_lifecycle:nectar")).orElseThrow());
        var filled = item("nectar_bucket");
        player.setItemInHand(off, filled.getDefaultInstance());
        signal.set(31);
        test.assertTrue(custom != null && custom != tank
            && replacement.useWithoutItem(level, player, use) == InteractionResult.SUCCESS_SERVER
            && player.getItemInHand(off).is(net.minecraft.world.item.Items.BUCKET)
            && player.getItemInHand(off).getCount() == 1
            && custom.iterator().next().getResource().equals(nectar)
            && custom.iterator().next().getAmount() == 81000,
            "Native drain preserves the bucket on mismatch, rollback and simulation, then commits once");
        signal.set(32);
        test.assertTrue(replacement.useWithoutItem(level, player, use) == InteractionResult.SUCCESS_SERVER
            && player.getItemInHand(off).is(filled) && player.getItemInHand(off).getCount() == 1
            && player.getItemInHand(InteractionHand.MAIN_HAND).isEmpty()
            && custom.iterator().next().getAmount() == 0,
            "Native fill requires a full bucket and returns only the declared item");
        test.setBlock(support.above(), Blocks.AIR);

        var params = new CreativeModeTab.ItemDisplayParameters(level.enabledFeatures(), false, level.registryAccess());
        var display = new ArrayList<ItemStack>();
        var search = new ArrayList<ItemStack>();
        var output = new FabricCreativeModeTabOutput(params, display, search);
        var tab = ResourceKey.create(Registries.CREATIVE_MODE_TAB, Identifier.parse("minecraft:building_blocks"));
        CreativeModeTabEvents.modifyOutputEvent(tab).invoker().modifyOutput(output);
        test.assertTrue(display.stream().filter(s -> s.is(item)).count() == 1
            && search.stream().anyMatch(s -> s.is(item)), "Block item appears in its creative tab");
        test.succeed();
    }

    @GameTest
    public void directionalSwitch(GameTestHelper test) throws Exception {
        var level = test.getLevel();
        var player = test.makeMockServerPlayer(GameType.SURVIVAL);
        player.setYRot(0);
        var dial = (BlockItem) item("dial");
        player.setItemInHand(InteractionHand.MAIN_HAND, dial.getDefaultInstance());
        var support = new BlockPos(1, 0, 1);
        test.setBlock(support, Blocks.STONE);
        var pos = test.absolutePos(support);
        var hit = new BlockHitResult(Vec3.atCenterOf(pos), Direction.UP, pos, false);
        test.assertTrue(dial.useOn(new UseOnContext(player, InteractionHand.MAIN_HAND, hit)).consumesAction(),
            "Switch placement");
        var facing = net.minecraft.world.level.block.state.properties.BlockStateProperties.HORIZONTAL_FACING;
        var lit = net.minecraft.world.level.block.state.properties.BlockStateProperties.LIT;
        var at = pos.above();
        var off = level.getBlockState(at);
        test.assertTrue(off.is(dial.getBlock()) && off.getValue(facing) == Direction.NORTH
            && !off.getValue(lit) && off.getLightEmission() == 0, "Placement faces the player and starts unlit");
        var turned = off.rotate(net.minecraft.world.level.block.Rotation.CLOCKWISE_90);
        var mirrored = off.mirror(net.minecraft.world.level.block.Mirror.LEFT_RIGHT);
        test.assertTrue(turned.getValue(facing) == Direction.EAST && mirrored.getValue(facing) == Direction.SOUTH,
            "Rotation and mirror use the horizontal facing");
        var action = hit.withPosition(at);
        var worker = new FutureTask<>(() -> off.useWithoutItem(level, player, action));
        Thread.startVirtualThread(worker);
        test.assertTrue(worker.get(5, TimeUnit.SECONDS) == InteractionResult.FAIL && level.getBlockState(at) == off,
            "Switch must reject off-thread calls");
        test.assertTrue(off.useWithoutItem(level, player, action) == InteractionResult.SUCCESS_SERVER,
            "Server accepted the Rust decision");
        var on = level.getBlockState(at);
        test.assertTrue(on == off.setValue(lit, true) && on.getLightEmission() == 13
            && Block.stateById(Block.getId(on)) == on, "Light state preserved its facing and network ID");
        test.assertTrue(off.useWithoutItem(level, player, action) == InteractionResult.FAIL && level.getBlockState(at) == on,
            "A stale state cannot alter the new state");
        test.assertTrue(on.useWithoutItem(level, player, action) == InteractionResult.SUCCESS_SERVER
            && level.getBlockState(at) == off, "Second activation switches back off");
        level.setBlockAndUpdate(at, mirrored);
        test.assertTrue(mirrored.useWithoutItem(level, player, action) == InteractionResult.PASS
            && level.getBlockState(at) == mirrored, "Rust can decline a south-facing switch");
        test.succeed();
    }

    @GameTest
    public void flowingLiquid(GameTestHelper test) {
        var id = Identifier.parse("rustfabric_lifecycle:nectar");
        var fluid = (FlowingFluid) BuiltInRegistries.FLUID.getOptional(id).orElseThrow();
        var block = (LiquidBlock) BuiltInRegistries.BLOCK.getOptional(id).orElseThrow();
        var bucket = (BucketItem) item("nectar_bucket");
        var level = test.getLevel();
        test.assertTrue(fluid.getTickDelay(level) == 10 && fluid.getSource().createLegacyBlock().is(block)
            && fluid.getSource().createLegacyBlock().getLightEmission() == 4, "Configured liquid and light");
        for (boolean isSource : new boolean[]{false, true}) {
            for (int amount = 1; amount <= 8; amount++) {
                var state = fluid.getFlowing(amount).setValue(FlowingFluid.SOURCE, isSource);
                int networkId = Fluid.FLUID_STATE_REGISTRY.getId(state);
                test.assertTrue(networkId >= 0 && Fluid.FLUID_STATE_REGISTRY.byId(networkId) == state,
                    "Every fluid state has a synchronized ID");
            }
        }

        var center = test.absolutePos(new BlockPos(1, 1, 1));
        var edge = center.east();
        for (var floor : new BlockPos[]{center.below(), edge.below(), center.north(), center.south(), center.west()}) {
            level.setBlockAndUpdate(floor, Blocks.STONE.defaultBlockState());
        }
        test.assertTrue(bucket.emptyContents(null, level, center, null), "Bucket placed liquid");
        var source = level.getFluidState(center);
        test.assertTrue(source.isSourceOfType(fluid), "Bucket produced a source");
        source.tick(level, center, level.getBlockState(center));
        var stream = level.getFluidState(edge);
        test.assertTrue(stream == fluid.getFlowing(6) && stream.createLegacyBlock() == level.getBlockState(edge),
            "Decay applies to a real horizontal flow");
        test.assertTrue(block.pickupBlock(null, level, edge, level.getBlockState(edge)).isEmpty()
            && level.getFluidState(edge) == stream, "Flowing liquid cannot be collected");
        var full = block.pickupBlock(null, level, center, level.getBlockState(center));
        test.assertTrue(full.is(bucket) && full.getCount() == 1 && level.getFluidState(center).isEmpty(),
            "Only the source yields a filled bucket");
        level.setBlockAndUpdate(edge, Blocks.AIR.defaultBlockState());
        test.succeed();
    }

    @GameTest
    public void customDimension(GameTestHelper test) {
        // GameTestServer bakes FLAT_ALL_DIMENSIONS without datapack dimensions.
        // Check its active pack with the game codec. The integrated server
        // generates actual chunks in this level and exercises save and reopen.
        var level = test.getLevel();
        var resources = level.getServer().getResourceManager();
        var path = Identifier.parse("rustfabric_lifecycle:dimension/quarry.json");
        var absent = Identifier.parse("rustfabric_lifecycle:dimension/unreachable_level.json");
        test.assertTrue(resources.getResource(absent).isEmpty(), "Unexpected dimension");
        try (var input = resources.openAsReader(path)) {
            var ops = level.registryAccess().createSerializationContext(com.mojang.serialization.JsonOps.INSTANCE);
            var stem = net.minecraft.world.level.dimension.LevelStem.CODEC
                    .parse(ops, net.minecraft.util.GsonHelper.parse(input)).getOrThrow();
            if (!(stem.generator() instanceof net.minecraft.world.level.levelgen.FlatLevelSource flat)) {
                throw new AssertionError("Expected a flat quarry");
            }
            var layers = flat.settings().getLayersInfo();
            var dial = BuiltInRegistries.BLOCK.getOptional(Identifier.parse("rustfabric_lifecycle:dial")).orElseThrow();
            var expected = new Block[]{Blocks.BEDROCK, Blocks.STONE, Blocks.DEEPSLATE, Blocks.STONE, dial};
            test.assertTrue(flat.settings().getBiome().is(net.minecraft.world.level.biome.Biomes.THE_VOID)
                    && layers.size() == expected.length, "Incorrect quarry biome or layers");
            for (int i = 0; i < expected.length; i++) {
                var layer = layers.get(i);
                test.assertTrue(layer.getBlockState().is(expected[i]) && layer.getHeight() == (i == 2 ? 12 : 1),
                        "Incorrect quarry layer " + i);
            }
        } catch (java.io.IOException error) {
            throw new AssertionError("Cannot read quarry dimension", error);
        }
        test.succeed();
    }

    @GameTest
    public void slottedItems(GameTestHelper test) {
        var level = test.getLevel();
        var registries = level.registryAccess();
        var local = new BlockPos(1, 1, 1);
        var pos = test.absolutePos(local);
        var block = BuiltInRegistries.BLOCK.getOptional(Identifier.parse("rustfabric_lifecycle:beacon_brick")).orElseThrow();
        var gem = item("gem");
        var plain = ItemVariant.of(gem);
        var namedStack = gem.getDefaultInstance();
        namedStack.set(net.minecraft.core.component.DataComponents.CUSTOM_NAME, net.minecraft.network.chat.Component.literal("stored"));
        var named = ItemVariant.of(namedStack);
        for (boolean commit : new boolean[]{false, true}) {
            test.setBlock(local, block);
            var storage = ItemStorage.SIDED.find(level, pos, Direction.DOWN);
            test.assertTrue(storage instanceof SlottedStorage<?> && ItemStorage.SIDED.find(level, pos, null) == storage
                && ItemStorage.SIDED.find(level, pos, Direction.UP) == null, "Only declared inventory faces");
            var slots = (SlottedStorage<ItemVariant>) storage;
            var first = slots.getSlot(0);
            var second = slots.getSlot(1);
            try (var tx = Transaction.openOuter()) {
                test.assertTrue(slots.getSlotCount() == 2 && first.insert(named, 3, tx) == 3
                    && storage.insert(plain, Long.MAX_VALUE, tx) == 5, "Slots respect variants and limits");
                tx.commit();
            }
            try (var outer = Transaction.openOuter()) {
                try (var inner = outer.openNested()) {
                    test.assertTrue(storage.extract(plain, 4, inner) == 4, "Nested extraction");
                    inner.commit();
                }
            }
            test.assertTrue(first.getResource().equals(named) && first.getAmount() == 3
                && second.getAmount() == 5, "Outer abort preserves the named slot and restores the plain one");
            var state = level.getBlockState(pos);
            var saved = level.getBlockEntity(pos).saveWithFullMetadata(registries);
            var data = saved.getCompound("RustFabricItems").orElseThrow();
            var restored = BlockEntity.loadStatic(pos, state, saved, registries);
            test.assertTrue(restored != null && data.getList("Items").orElseThrow().size() == 2
                && data.equals(restored.saveWithFullMetadata(registries).getCompound("RustFabricItems").orElseThrow()),
                "Round-trip preserves both slots and their stack components");
            try (var tx = Transaction.openOuter()) {
                test.assertTrue(second.extract(plain, 2, tx) == 2, "Tentative extraction before removal");
                test.setBlock(local, Blocks.AIR);
                test.assertTrue(storage.insert(named, 1, tx) == 0 && first.extract(named, 1, tx) == 0,
                    "Detached handles cannot access removed stacks");
                if (commit) tx.commit();
            }
            var drops = level.getEntities(net.minecraft.world.entity.EntityTypes.ITEM, new net.minecraft.world.phys.AABB(pos),
                entity -> entity.isAlive() && entity.getItem().is(gem));
            int namedCount = 0;
            int plainCount = 0;
            for (var drop : drops) {
                if (named.matches(drop.getItem())) namedCount += drop.getItem().getCount();
                if (plain.matches(drop.getItem())) plainCount += drop.getItem().getCount();
                drop.discard();
            }
            test.assertTrue(namedCount == 3 && plainCount == (commit ? 3 : 5), "Break spills only final ownership");
        }
        test.succeed();
    }

    @GameTest(maxTicks = 60)
    public void blockEntity(GameTestHelper test) {
        var level = test.getLevel();
        var registries = level.registryAccess();
        var local = new BlockPos(1, 1, 1);
        var pos = test.absolutePos(local);
        var id = Identifier.parse("rustfabric_lifecycle:beacon_brick");
        var block = BuiltInRegistries.BLOCK.getOptional(id).orElseThrow();
        var type = BuiltInRegistries.BLOCK_ENTITY_TYPE.getOptional(id).orElseThrow();
        test.setBlock(local, block);
        var state = level.getBlockState(pos);
        var placed = level.getBlockEntity(pos);
        test.assertTrue(placed != null && placed.getType() == type && type.isValid(state)
            && !type.isValid(Blocks.STONE.defaultBlockState()), "One block per entity type");
        var first = GetterChecks.observe(level, pos, placed, -1);
        var initial = placed.saveWithFullMetadata(registries);
        test.assertTrue(initial.getInt("RustFabricData").orElseThrow() == -1, "Initial Rust block data");
        test.runAfterDelay(5, () -> {
            var saved = placed.saveWithFullMetadata(registries);
            int advanced = saved.getInt("RustFabricData").orElseThrow();
            GetterChecks.observe(level, pos, placed, advanced);
            test.assertTrue(advanced >= 0 && advanced <= 4, "Rust advances data on real server ticks");
            var loaded = BlockEntity.loadStatic(pos, state, saved, registries);
            test.assertTrue(loaded != null && loaded != placed && loaded.getType() == type
                && loaded.getBlockPos().equals(pos)
                && loaded.saveWithFullMetadata(registries).getInt("RustFabricData").orElseThrow() == advanced,
                "Reload with full metadata restores Rust block data");
            test.setBlock(local, Blocks.AIR);
            GetterChecks.removed(level, pos, first);
            test.assertTrue(placed.isRemoved() && level.getBlockEntity(pos) == null, "Removed block stops ticking");
            test.setBlock(local, block);
            var fresh = level.getBlockEntity(pos);
            test.assertTrue(fresh != null && fresh != placed
                && fresh.saveWithFullMetadata(registries).getInt("RustFabricData").orElseThrow() == -1,
                "Replacement receives independent initial data");
            test.succeed();
        });
    }

    private static void checkContainers(GameTestHelper test) {
        var player = test.makeMockServerPlayer(GameType.SURVIVAL);
        var plain = item("plain");
        var water = FluidVariant.of(Fluids.WATER);
        var hand = InteractionHand.MAIN_HAND;
        player.setItemInHand(hand, plain.getDefaultInstance());
        var context = net.fabricmc.fabric.api.transfer.v1.context.ContainerItemContext.ofPlayerHand(player, hand);
        FluidProviderChecks.verify(test, player, context, plain, item("gem"), item("tool"));
        var empty = context.find(FluidStorage.ITEM);
        test.assertTrue(empty != null, "Other mod can discover Rust item providers");
        var capacities = new ArrayList<Long>();
        for (var view : empty) capacities.add(view.getCapacity());
        test.assertTrue(capacities.equals(java.util.List.of(81000L, 27000L, 81000L)),
            "Skip absent listener, preserve duplicates and declaration order");
        try (var tx = Transaction.openOuter()) {
            test.assertTrue(empty.insert(water, 26999, tx) == 0 && empty.insert(water, 27000, tx) == 27000
                && context.getItemVariant().isOf(item("beacon_brick")), "Smaller rule and exact quantity");
        }
        test.assertTrue(context.getItemVariant().isOf(plain), "Aborted item fill leaves input unchanged");
        try (var tx = Transaction.openOuter()) {
            test.assertTrue(empty.insert(water, 162000, tx) == 81000, "First result wins without duplicating input");
            tx.commit();
        }
        test.assertTrue(context.getItemVariant().isOf(item("gem")), "Container conversion committed");
        var filled = context.find(FluidStorage.ITEM);
        try (var tx = Transaction.openOuter()) {
            test.assertTrue(empty.insert(water, 81000, tx) == 0 && filled.extract(water, 80999, tx) == 0
                && filled.extract(water, 162000, tx) == 81000, "Recheck the live container before exchanges");
            tx.commit();
        }
        test.assertTrue(player.getItemInHand(hand).is(plain) && player.getItemInHand(hand).getCount() == 1,
            "Draining returns the original empty item");
        var named = plain.getDefaultInstance();
        named.set(net.minecraft.core.component.DataComponents.CUSTOM_NAME, net.minecraft.network.chat.Component.literal("retain"));
        player.setItemInHand(hand, named);
        test.assertTrue(context.find(FluidStorage.ITEM) == null, "Unrecognized component data must be preserved");
    }

    @GameTest
    public void declaredItems(GameTestHelper test) {
        FoodChecks.verify(test);
        checkContainers(test);
        var plain = item("plain");
        test.assertTrue(plain.getDescriptionId().equals("item.rustfabric_lifecycle.plain"), "Item key");
        test.assertTrue(plain.getDefaultMaxStackSize() == 64, "Default stack size");
        test.assertTrue(plain.getDefaultInstance().getRarity() == Rarity.COMMON, "Default rarity");
        var gem = item("gem");
        test.assertTrue(gem.getDefaultMaxStackSize() == 16, "Configured stack size");
        test.assertTrue(gem.getDefaultInstance().getRarity() == Rarity.RARE, "Configured rarity");
        var tool = item("tool");
        test.assertTrue(tool.getDefaultMaxStackSize() == 1, "Damageable item stack size");
        var stack = tool.getDefaultInstance();
        test.assertTrue(stack.isDamageableItem() && stack.getMaxDamage() == 300, "Configured durability");
        var player = test.makeMockServerPlayer(GameType.SURVIVAL);
        var inventory = player.getInventory();
        inventory.clearContent();
        test.assertTrue(inventory.add(new ItemStack(gem, 23)), "Give registered items");
        test.assertTrue(inventory.getItem(0).is(gem) && inventory.getItem(0).getCount() == 16
            && inventory.getItem(1).is(gem) && inventory.getItem(1).getCount() == 7, "Split custom stacks");
        test.assertTrue(gem.use(test.getLevel(), player, InteractionHand.MAIN_HAND)
            == InteractionResult.SUCCESS_SERVER, "Live Rust use callback");
        test.assertTrue(gem.use(test.getLevel(), player, InteractionHand.OFF_HAND)
            == InteractionResult.FAIL, "Hand-specific denial");
        player.setItemInHand(InteractionHand.OFF_HAND, stack);
        var remainder = inventory.getItem(1);
        test.assertTrue(tool.use(test.getLevel(), player, InteractionHand.OFF_HAND)
            == InteractionResult.CONSUME, "Second callback");
        test.assertTrue(inventory.getItem(1) == remainder && remainder.getCount() == 6
            && inventory.getItem(2).is(gem) && inventory.getItem(2).getCount() == 1,
            "Rust split two items and restored one to the same stack");
        var params = new CreativeModeTab.ItemDisplayParameters(
            test.getLevel().enabledFeatures(), false, test.getLevel().registryAccess());
        var display = new ArrayList<ItemStack>();
        var search = new ArrayList<ItemStack>();
        var output = new FabricCreativeModeTabOutput(params, display, search);
        var ingredients = ResourceKey.create(Registries.CREATIVE_MODE_TAB, Identifier.parse("minecraft:ingredients"));
        CreativeModeTabEvents.modifyOutputEvent(ingredients).invoker().modifyOutput(output);
        test.assertTrue(display.stream().filter(s -> s.is(gem)).count() == 1
            && search.stream().anyMatch(s -> s.is(gem))
            && display.stream().noneMatch(s -> s.is(tool) || s.is(plain)), "Creative tab isolation");
        var ops = test.getLevel().registryAccess().createSerializationContext(NbtOps.INSTANCE);
        stack.setDamageValue(27);
        var saved = ItemStack.CODEC.encodeStart(ops, stack).getOrThrow();
        var loaded = ItemStack.CODEC.parse(ops, saved).getOrThrow();
        test.assertTrue(loaded.is(tool) && loaded.getDamageValue() == 27
            && loaded.getMaxDamage() == 300, "Save and restore the custom tool");
        test.succeed();
    }
}
