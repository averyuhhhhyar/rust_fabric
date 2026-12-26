package dev.rustfabric.worldedit;

import java.util.Locale;
import net.minecraft.core.BlockPos;
import net.minecraft.core.Direction;
import net.minecraft.network.protocol.game.ServerboundPlayerActionPacket;
import net.minecraft.network.protocol.game.ServerboundUseItemOnPacket;
import net.minecraft.server.level.ServerPlayer;
import net.minecraft.world.InteractionHand;
import net.minecraft.world.phys.BlockHitResult;
import net.minecraft.world.phys.Vec3;

/** A block interaction in the input script. Never invoke the mod's event adapter directly. */
record BlockClick(boolean attack, BlockPos pos, Direction face) {
    static BlockClick parse(String input) {
        String[] parts = input.split(" +");
        if ((parts.length != 5 && parts.length != 6) || !parts[0].equals("click")) {
            throw new IllegalArgumentException("Expected click left|right X Y Z [face]");
        }
        boolean attack = switch (parts[1]) {
            case "left" -> true;
            case "right" -> false;
            default -> throw new IllegalArgumentException("Expected left or right for " + input);
        };
        var pos = new BlockPos(Integer.parseInt(parts[2]), Integer.parseInt(parts[3]), Integer.parseInt(parts[4]));
        var face = parts.length == 5 ? Direction.UP : Direction.valueOf(parts[5].toUpperCase(Locale.ROOT));
        return new BlockClick(attack, pos, face);
    }

    BlockHitResult hit() {
        var location = Vec3.atCenterOf(pos).relative(face, 0.5);
        return new BlockHitResult(location, face, pos, false);
    }

    void send(ServerPlayer player, int sequence) {
        if (!player.isWithinBlockInteractionRange(pos, 0) || player.level().getBlockState(pos).isAir()) {
            throw new IllegalArgumentException("Click target must be in reach and nonempty: " + pos);
        }
        var listener = player.connection;
        if (attack) {
            listener.handlePlayerAction(new ServerboundPlayerActionPacket(
                ServerboundPlayerActionPacket.Action.START_DESTROY_BLOCK, pos, face, sequence));
            // Release immediately like a tap. An unbound tool must not keep mining on later ticks.
            listener.handlePlayerAction(new ServerboundPlayerActionPacket(
                ServerboundPlayerActionPacket.Action.ABORT_DESTROY_BLOCK, pos, face, sequence + 1));
        } else {
            listener.handleUseItemOn(new ServerboundUseItemOnPacket(InteractionHand.MAIN_HAND, hit(), sequence));
        }
    }
}
