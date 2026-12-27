package dev.rustfabric.tests;

import java.io.ByteArrayInputStream;
import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.io.UncheckedIOException;
import net.fabricmc.fabric.api.client.gametest.v1.context.ClientGameTestContext;
import net.fabricmc.fabric.api.client.gametest.v1.context.TestSingleplayerContext;
import net.minecraft.client.Minecraft;
import net.minecraft.core.registries.BuiltInRegistries;
import net.minecraft.nbt.CompoundTag;
import net.minecraft.nbt.NbtAccounter;
import net.minecraft.nbt.NbtIo;
import net.minecraft.nbt.NbtOps;
import net.minecraft.resources.Identifier;
import net.minecraft.server.MinecraftServer;
import net.minecraft.server.level.ServerPlayer;
import net.minecraft.world.InteractionHand;
import net.minecraft.world.InteractionResult;
import net.minecraft.world.entity.player.Player;
import net.minecraft.world.item.CreativeModeTabs;
import net.minecraft.world.item.Item;
import net.minecraft.world.item.ItemStack;

/** A single world, a real player, and the registered commands and items. */
final class ItemClientChecks {
    private static Item item(String path) {
        return BuiltInRegistries.ITEM.getOptional(Identifier.parse("rustfabric_lifecycle:" + path)).orElseThrow();
    }

    static void run(ClientGameTestContext context, TestSingleplayerContext world) {
        var server = world.getServer();
        server.runOnServer(game -> {
            var player = game.getPlayerList().getPlayers().getFirst();
            give(game, player, "gem", 5);
            useGem(player, InteractionResult.SUCCESS_SERVER);
        });
        context.waitFor(client -> client.player.getMainHandItem().is(item("gem")), 200);
        context.runOnClient(client -> {
            useGem(client.player, InteractionResult.SUCCESS);
            String name = client.player.getMainHandItem().getItemName().getString();
            if (!name.equals("Test Gem") && !name.equals("Gemme de test")) {
                throw new AssertionError("Untranslated gem: " + name);
            }
            checkCreative(client);
        });

        server.runOnServer(game -> {
            var player = game.getPlayerList().getPlayers().getFirst();
            give(game, player, "tool", 1);
            var held = player.getMainHandItem();
            held.setDamageValue(47);
            // Force full component serialization, retaining no shared tag or stack.
            var ops = player.level().registryAccess().createSerializationContext(NbtOps.INSTANCE);
            var encoded = ItemStack.CODEC.encodeStart(ops, held).getOrThrow();
            if (!(encoded instanceof CompoundTag tag)) throw new AssertionError("Expected compound item");
            ItemStack restored;
            try {
                var bytes = new ByteArrayOutputStream();
                NbtIo.writeCompressed(tag, bytes);
                var copy = NbtIo.readCompressed(new ByteArrayInputStream(bytes.toByteArray()),
                    NbtAccounter.create(1024 * 1024));
                restored = ItemStack.CODEC.parse(ops, copy).getOrThrow();
            } catch (IOException e) {
                throw new UncheckedIOException(e);
            }
            checkTool(restored);
            if (restored == held) throw new AssertionError("Stack instance reused");
            player.setItemInHand(InteractionHand.MAIN_HAND, restored);
            if (restored.getItem().use(player.level(), player, InteractionHand.MAIN_HAND)
                != InteractionResult.CONSUME) {
                throw new AssertionError("Restored tool lost its Rust behavior");
            }
        });
        context.waitFor(client -> client.player.getMainHandItem().is(item("tool"))
            && client.player.getMainHandItem().getDamageValue() == 47, 200);
        context.runOnClient(client -> checkTool(client.player.getMainHandItem()));
    }

    private static void give(MinecraftServer game, ServerPlayer player, String path, int count) {
        var source = game.createCommandSourceStack(player.level()).withEntity(player);
        game.getCommands().performPrefixedCommand(source, "give @s rustfabric_lifecycle:" + path + " " + count);
        var inventory = player.getInventory();
        var requested = item(path);
        for (int slot = 0; slot < 9; ++slot) {
            var given = inventory.getItem(slot);
            if (!given.is(requested) || given.getCount() != count) continue;
            var prior = player.getMainHandItem();
            if (prior != given) {
                inventory.setItem(slot, prior);
                player.setItemInHand(InteractionHand.MAIN_HAND, given);
            }
            return;
        }
        throw new AssertionError("Missing /give result for " + path);
    }

    private static void useGem(Player player, InteractionResult expected) {
        var held = player.getMainHandItem();
        if (!held.is(item("gem")) || held.getCount() != 5 || held.getMaxStackSize() != 16
                || held.getItem().use(player.level(), player, InteractionHand.MAIN_HAND) != expected) {
            throw new AssertionError("Wrong custom stack or sided use result");
        }
    }

    private static void checkTool(ItemStack stack) {
        if (!stack.is(item("tool")) || stack.getCount() != 1 || stack.getDamageValue() != 47
                || stack.getMaxDamage() != 300) {
            throw new AssertionError("Restored tool components lost");
        }
    }

    private static void checkCreative(Minecraft client) {
        CreativeModeTabs.tryRebuildTabContents(client.level.enabledFeatures(), false,
            client.level.registryAccess());
        CreativeChecks.live();
        var ingredients = BuiltInRegistries.CREATIVE_MODE_TAB.getOptional(Identifier.parse("minecraft:ingredients"))
            .orElseThrow().getDisplayItems();
        var models = client.getModelManager();
        var missing = models.getItemModel(Identifier.parse("rustfabric_lifecycle:unreachable"));
        if (models.getItemModel(Identifier.parse("rustfabric_lifecycle:gem")) == missing) {
            throw new AssertionError("Generated gem model was not baked");
        }
        var gem = item("gem");
        var tool = item("tool");
        if (ingredients.stream().filter(stack -> stack.is(gem)).count() != 1
                || ingredients.stream().anyMatch(stack -> stack.is(tool))) {
            throw new AssertionError("Unexpected creative ingredient membership");
        }
    }

    private record Pickup(java.util.UUID drop, int expected) {
    }

    record SavedInventory(java.util.UUID owner, int plain, int apples) {
        boolean synchronizedWith(Player player) {
            var inventory = player.getInventory();
            return player.getUUID().equals(owner)
                && inventory.countItem(item("tool")) == 1
                && inventory.countItem(item("gem")) == 5
                && inventory.countItem(item("plain")) == plain
                && inventory.countItem(net.minecraft.world.item.Items.APPLE) == apples
                && player.getMainHandItem().is(item("tool"))
                && player.getMainHandItem().getDamageValue() == 47;
        }

        void verify(ClientGameTestContext context, TestSingleplayerContext world) {
            world.getServer().runOnServer(game -> {
                var player = game.getPlayerList().getPlayers().getFirst();
                if (!synchronizedWith(player)) throw new AssertionError("Missing saved inventory on server");
                var held = player.getMainHandItem();
                checkTool(held);
                if (held.getItem().use(player.level(), player, InteractionHand.MAIN_HAND)
                    != InteractionResult.CONSUME) {
                    throw new AssertionError("Reloaded tool lost its Rust behavior");
                }
            });
            context.waitFor(client -> synchronizedWith(client.player), 200);
            context.runOnClient(ItemClientChecks::afterReload);
            world.getServer().runOnServer(game -> {
                var player = game.getPlayerList().getPlayers().getFirst();
                var tool = player.getMainHandItem();
                var source = player.getInventory().getItem(1);
                if (!source.is(item("gem")) || source.getCount() != 5 || !player.getOffhandItem().isEmpty()) {
                    throw new AssertionError("Missing saved source stack or occupied offhand");
                }
                // The tool action writes only on the logical server in the offhand.
                player.setItemInHand(InteractionHand.MAIN_HAND, ItemStack.EMPTY);
                player.setItemInHand(InteractionHand.OFF_HAND, tool);
                if (tool.getItem().use(player.level(), player, InteractionHand.OFF_HAND)
                        != InteractionResult.CONSUME || player.getInventory().getItem(1) != source
                        || source.getCount() != 4 || !player.getMainHandItem().is(item("gem"))
                        || player.getMainHandItem().getCount() != 1) {
                    throw new AssertionError("Missing Rust inventory mutation after reopening");
                }
                var moved = player.getMainHandItem();
                player.setItemInHand(InteractionHand.MAIN_HAND, tool);
                player.setItemInHand(InteractionHand.OFF_HAND, moved);
                if (!split(player)) throw new AssertionError("Item loss after reopening");
            });
            context.waitFor(client -> split(client.player), 200);
        }

        private boolean split(Player player) {
            return synchronizedWith(player) && player.getInventory().getItem(1).is(item("gem"))
                && player.getInventory().getItem(1).getCount() == 4
                && player.getOffhandItem().is(item("gem")) && player.getOffhandItem().getCount() == 1;
        }
    }

    static SavedInventory pickUp(ClientGameTestContext context, TestSingleplayerContext world) {
        var server = world.getServer();
        var pickup = server.computeOnServer(game -> {
            var player = game.getPlayerList().getPlayers().getFirst();
            var plain = item("plain");
            int before = player.getInventory().countItem(plain);
            var drop = new net.minecraft.world.entity.item.ItemEntity(player.level(),
                player.getX(), player.getY(), player.getZ(), new ItemStack(plain, 3), 0, 0, 0);
            drop.setNoPickUpDelay();
            if (!player.level().addFreshEntity(drop)) throw new AssertionError("Spawn item drop");
            return new Pickup(drop.getUUID(), before + 3);
        });
        // Let the normal collision tick add the drop to the inventory.
        context.waitFor(client -> client.player.getInventory().countItem(item("plain")) == pickup.expected(), 200);
        return server.computeOnServer(game -> {
            var player = game.getPlayerList().getPlayers().getFirst();
            var saved = new SavedInventory(player.getUUID(), pickup.expected(),
                player.getInventory().countItem(net.minecraft.world.item.Items.APPLE));
            if (player.level().getEntity(pickup.drop()) != null || !saved.synchronizedWith(player)) {
                throw new AssertionError("Expected one server pickup and synchronized inventory");
            }
            return saved;
        });
    }

    static void afterReload(Minecraft client) {
        if (!client.player.getMainHandItem().getItemName().getString().equals("Test Tool")) {
            throw new AssertionError("Authored translation lost after reload");
        }
        checkTool(client.player.getMainHandItem());
        checkCreative(client);
    }
}
