// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
package dev.rustfabric.worldedit;

import com.mojang.authlib.GameProfile;
import com.mojang.brigadier.exceptions.CommandSyntaxException;
import java.io.ByteArrayInputStream;
import java.io.ByteArrayOutputStream;
import java.io.DataInputStream;
import java.io.DataOutputStream;
import java.io.IOException;
import java.util.Base64;
import java.nio.charset.StandardCharsets;
import java.util.UUID;
import net.fabricmc.fabric.api.entity.FakePlayer;
import net.minecraft.core.BlockPos;
import net.minecraft.core.Direction;
import net.minecraft.core.component.DataComponentPatch;
import net.minecraft.nbt.CompoundTag;
import net.minecraft.nbt.NbtAccounter;
import net.minecraft.nbt.NbtIo;
import net.minecraft.nbt.NbtOps;
import net.minecraft.nbt.TagParser;
import net.minecraft.core.registries.BuiltInRegistries;
import net.minecraft.resources.Identifier;
import net.minecraft.server.level.ServerLevel;
import net.minecraft.world.InteractionHand;
import net.minecraft.world.item.ItemStack;
import net.minecraft.world.item.context.UseOnContext;
import net.minecraft.world.phys.BlockHitResult;
import net.minecraft.world.phys.Vec3;

/**
 * CoreMcWorld.useItem. This action deliberately uses the item's ordinary
 * gameplay side effects. It does not have an EditSession undo record.
 */
public final class ItemActions {
    private ItemActions() {}

    private static final UUID ACTOR = UUID.nameUUIDFromBytes("worldedit".getBytes(StandardCharsets.UTF_8));
    private static final GameProfile PROFILE = new GameProfile(ACTOR, "[WorldEdit]");
    private static final InteractionHand HAND = InteractionHand.MAIN_HAND;

    private static final int MAX_COMPONENT_BYTES = 65536;

    private static void requireActive(ServerLevel level) {
        var server = level.getServer();
        if (!server.isSameThread() || server.getLevel(level.dimension()) != level)
            throw new IllegalStateException("Item brush requires an active level on its owner thread");
    }

    // CoreMcAdapter serializes the item patch as an optional 'components'
    // field. A supplied field replaces the held one, rather than merging it.
    // Store a detached NBT snapshot on the binding, never the held stack.
    public static String components(ServerLevel level, String owner, int hand, String extra) throws IOException {
        requireActive(level);
        if (hand < 0 || hand > 2) throw new IllegalArgumentException("Invalid item hand");
        if (extra.length() > MAX_COMPONENT_BYTES) return "!Item data is too large";
        CompoundTag tag = null;
        if (!extra.isEmpty()) {
            try {
                tag = TagParser.parseCompoundFully(extra);
            } catch (CommandSyntaxException invalid) {
                return "!" + invalid.getRawMessage().getString();
            }
        }
        var ops = level.registryAccess().createSerializationContext(NbtOps.INSTANCE);
        var patch = DataComponentPatch.EMPTY;
        if (tag != null && tag.contains("components")) {
            var result = DataComponentPatch.CODEC.parse(ops, tag.get("components"));
            if (result.error().isPresent()) return "!" + result.error().orElseThrow().message();
            patch = result.getOrThrow();
        } else if (hand > 0) {
            var player = level.getServer().getPlayerList().getPlayer(UUID.fromString(owner));
            if (player == null || player.isRemoved()) return "!Player is unavailable";
            var side = hand == 1 ? HAND : InteractionHand.OFF_HAND;
            patch = player.getItemInHand(side).getComponentsPatch();
        }
        if (patch.isEmpty()) return "";
        var encoded = DataComponentPatch.CODEC.encodeStart(ops, patch).getOrThrow();
        if (!(encoded instanceof CompoundTag compound)) return "!Invalid item data";
        var bytes = new ByteArrayOutputStream();
        NbtIo.write(compound, new DataOutputStream(bytes));
        if (bytes.size() > MAX_COMPONENT_BYTES) return "!Item data is too large";
        return Base64.getEncoder().encodeToString(bytes.toByteArray());
    }

    private static DataComponentPatch decode(ServerLevel level, String payload) throws IOException {
        if (payload.isEmpty()) return DataComponentPatch.EMPTY;
        if (payload.length() > 4 * ((MAX_COMPONENT_BYTES + 2) / 3))
            throw new IllegalArgumentException("Item data is too large");
        var in = new DataInputStream(new ByteArrayInputStream(Base64.getDecoder().decode(payload)));
        var tag = NbtIo.read(in, NbtAccounter.create(4L * MAX_COMPONENT_BYTES));
        if (in.available() != 0) throw new IllegalArgumentException("Trailing item data");
        return DataComponentPatch.CODEC.parse(
                level.registryAccess().createSerializationContext(NbtOps.INSTANCE), tag).getOrThrow();
    }

    public static void apply(ServerLevel level, String key, String payload, int[] cells) throws IOException {
        requireActive(level);
        var server = level.getServer();
        if (cells.length < 7 || cells.length > 4 + 3 * 4096 || cells.length % 3 != 1
                || cells[3] < 0 || cells[3] > level.getHeight())
            throw new IllegalArgumentException("Invalid brush batch");
        int dx = cells[0], dy = cells[1], dz = cells[2];
        if (Math.abs((long) dx) > 1 || Math.abs((long) dy) > 1 || Math.abs((long) dz) > 1)
            throw new IllegalArgumentException("Invalid brush direction");
        if (server.getPlayerList().getPlayer(ACTOR) != null)
            throw new IllegalStateException("WorldEdit brush actor is already in use");
        var patch = decode(level, payload);
        var item = BuiltInRegistries.ITEM.getOptional(Identifier.parse(key)).orElseThrow();
        // Diagonal orientations keep yaw but target the upper face, as in CoreMcAdapter.
        var face = Direction.getNearest(dx, dy, dz, Direction.UP);
        double spin = 2 * Math.PI;
        float yaw = (float) Math.toDegrees((Math.atan2(-(double) dx, dz) + spin) % spin);
        float pitch = dx == 0 && dz == 0 ? (dy > 0 ? -90 : 90) : 0;

        // Fabric supplies a disconnected packet sink and owns the weak cache.
        // No live player or level is stored on the brush.
        var actor = FakePlayer.get(level, PROFILE);
        var previous = actor.getItemInHand(HAND);
        try {
            for (int i = 4; i < cells.length; i += 3) {
                if (actor.level() != level || actor.isRemoved())
                    throw new IllegalStateException("Brush actor left the target world");
                var pos = new BlockPos(cells[i], cells[i + 1], cells[i + 2]);
                if (!level.isInWorldBounds(pos)) continue;
                // Paint visits the highest non-air cell in this column, unless
                // the block above its ceiling is occupied. Earlier actions
                // in this same batch must be visible to this lookup.
                if (cells[3] > 0) {
                    if (!level.getBlockState(pos.above()).isAir()) continue;
                    int floor = pos.getY() - cells[3] + 1;
                    while (pos.getY() > floor && level.getBlockState(pos).isAir()) pos = pos.below();
                    if (level.getBlockState(pos).isAir()) continue;
                }
                var stack = new ItemStack(item, 1);
                if (!patch.isEmpty()) stack.applyComponents(patch);
                actor.setItemInHand(HAND, stack);
                actor.absSnapTo(pos.getX(), pos.getY(), pos.getZ(), yaw, pitch);
                var hit = new BlockHitResult(Vec3.atLowerCornerOf(pos), face, pos, false);
                if (!stack.useOn(new UseOnContext(actor, HAND, hit)).consumesAction()
                        && !level.getBlockState(pos).useItemOn(stack, level, actor, HAND, hit).consumesAction()) {
                    stack.getItem().use(level, actor, HAND);
                }
            }
        } finally {
            actor.setItemInHand(HAND, previous);
        }
    }
}
