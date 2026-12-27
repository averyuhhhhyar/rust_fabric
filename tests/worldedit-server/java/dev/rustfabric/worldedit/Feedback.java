package dev.rustfabric.worldedit;

import com.google.gson.JsonElement;
import java.util.ArrayList;
import java.util.List;
import java.util.concurrent.ConcurrentLinkedQueue;
import net.minecraft.commands.arguments.blocks.BlockStateParser;
import net.minecraft.core.RegistryAccess;
import net.minecraft.core.registries.BuiltInRegistries;
import net.minecraft.network.chat.Component;
import net.minecraft.network.protocol.Packet;
import net.minecraft.network.protocol.common.ClientboundCustomPayloadPacket;
import net.minecraft.network.protocol.game.ClientboundBlockEntityDataPacket;
import net.minecraft.network.protocol.game.ClientboundBlockUpdatePacket;
import net.minecraft.network.protocol.game.ClientboundSystemChatPacket;
import net.minecraft.server.MinecraftServer;
import net.minecraft.server.level.ServerLevel;
import net.minecraft.server.level.ServerPlayer;
import net.minecraft.server.network.ServerGamePacketListenerImpl;

/** Observe outgoing packets without blocking delivery or flattening rich text inside the timed region. */
public final class Feedback {
    static final boolean SELECTION_PACKETS = "1".equals(System.getenv("RUST_FABRIC_WE_SELECTION_PACKETS"));
    private static volatile Feedback active;
    private final Object sender;
    private final RegistryAccess registries;
    private final ConcurrentLinkedQueue<Arrival> arrivals = new ConcurrentLinkedQueue<>();
    private final UpdateCapture<Update> updates = SELECTION_PACKETS ? new UpdateCapture<>() : null;

    record Update(String recipient, String dimension, String position, String type, String tag, String wire) {
        Update(String recipient, String dimension, String position, String type, String tag) {
            this(recipient, dimension, position, type, tag, null);
        }
    }
    record Arrival(long time, Component content, boolean overlay) {}
    record Run(String text, JsonElement style) {}
    record Message(String text, boolean overlay, List<Run> spans) {}
    record Reply(long nanos, String outcome) {}

    Feedback(ServerPlayer sender) {
        this.sender = sender;
        registries = sender.registryAccess();
    }

    Feedback(ServerLevel level) {
        sender = level.getServer();
        registries = level.registryAccess();
    }

    public static void console(MinecraftServer server, Component message) {
        Feedback current = active;
        if (current != null && current.sender == server) {
            current.arrivals.add(new Arrival(System.nanoTime(), message, false));
        }
    }

    public static void observe(ServerPlayer player, ClientboundSystemChatPacket packet) {
        Feedback current = active;
        if (current != null && current.sender == player) {
            current.arrivals.add(new Arrival(System.nanoTime(), packet.content(), packet.overlay()));
        }
    }

    /** Keep all recipients so a private selection sent to a bystander fails comparison. */
    public static void observeUpdate(ServerGamePacketListenerImpl connection, Packet<?> packet) {
        if (!SELECTION_PACKETS || !(packet instanceof ClientboundBlockUpdatePacket
                || packet instanceof ClientboundBlockEntityDataPacket
                || packet instanceof ClientboundCustomPayloadPacket)) return;
        synchronized (Feedback.class) {
            Feedback current = active;
            if (current != null) current.updates.record(() -> snapshot(connection.player, packet));
        }
    }

    private static Update snapshot(ServerPlayer player, Packet<?> packet) {
        if (packet instanceof ClientboundCustomPayloadPacket custom) return CuiPackets.capture(player, custom);
        String name = player.getGameProfile().name();
        String dimension = player.level().dimension().identifier().toString();
        if (packet instanceof ClientboundBlockUpdatePacket block) {
            return new Update(name, dimension, block.getPos().toShortString(),
                BlockStateParser.serialize(block.getBlockState()), "");
        }
        var entity = (ClientboundBlockEntityDataPacket) packet;
        return new Update(name, dimension, entity.getPos().toShortString(),
            BuiltInRegistries.BLOCK_ENTITY_TYPE.getKey(entity.getType()).toString(), entity.getTag().toString());
    }

    List<Update> updates() {
        if (!SELECTION_PACKETS) return null;
        // Wait for any observer that saw this capture before end() detached it.
        synchronized (Feedback.class) {
            return updates.collect();
        }
    }

    void begin() {
        if (active != null) throw new IllegalStateException("Overlapping command captures");
        active = this;
    }

    void end() {
        if (active != this) throw new IllegalStateException("Not capturing this sender");
        active = null;
    }

    Reply completion(String token) {
        for (var arrival : arrivals) {
            String message = arrival.content().getString();
            if (message.isBlank() || message.startsWith("(Please wait")) continue;
            if (rejected(message)) return new Reply(arrival.time(), "rejected");
            boolean overwritten = token.equals(" saved.")
                && message.endsWith(" saved (overwriting previous file).");
            if (overwritten || message.contains(token)) return new Reply(arrival.time(), "completed");
        }
        return null;
    }

    private static boolean rejected(String message) {
        return message.startsWith("Argument parsing failed") || message.startsWith("Invalid value")
            || message.startsWith("Unknown or incomplete")
            || message.startsWith("Usage:") || message.startsWith("Missing argument")
            || message.startsWith("Too many arguments") || message.startsWith("Failed to")
            || (message.startsWith("Filename '") && message.contains("' invalid: "))
            || message.startsWith("Unknown schematic format") || message.startsWith("That schematic already exists")
            || message.startsWith("Could not create folder for schematics") || message.endsWith("does not exist!")
            || message.startsWith("Your clipboard is empty") || message.startsWith("Make a region selection")
            || message.startsWith("You don't have permission") || message.startsWith("You are not permitted");
    }

    List<Message> messages() {
        List<Message> result = new ArrayList<>();
        for (var arrival : arrivals) {
            result.add(Observations.message(registries, arrival.content(), arrival.overlay()));
        }
        return result;
    }
}
