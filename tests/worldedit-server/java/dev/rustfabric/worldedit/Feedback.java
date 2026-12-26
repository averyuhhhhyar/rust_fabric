package dev.rustfabric.worldedit;

import com.google.gson.JsonElement;
import com.mojang.serialization.JsonOps;
import java.util.ArrayList;
import java.util.List;
import java.util.Optional;
import java.util.concurrent.ConcurrentLinkedQueue;
import net.minecraft.network.chat.Style;
import net.minecraft.network.protocol.game.ClientboundSystemChatPacket;
import net.minecraft.server.level.ServerPlayer;

/** Observe outgoing packets without blocking delivery or flattening rich text inside the timed region. */
public final class Feedback {
    private static volatile Feedback active;
    private final ServerPlayer sender;
    private final ConcurrentLinkedQueue<Arrival> arrivals = new ConcurrentLinkedQueue<>();

    record Arrival(long time, ClientboundSystemChatPacket packet) {}
    record Run(String text, JsonElement style) {}
    record Message(String text, boolean overlay, List<Run> spans) {}
    record Reply(long nanos, String outcome) {}

    Feedback(ServerPlayer sender) {
        this.sender = sender;
    }

    public static void observe(ServerPlayer player, ClientboundSystemChatPacket packet) {
        Feedback current = active;
        if (current != null && current.sender == player) {
            current.arrivals.add(new Arrival(System.nanoTime(), packet));
        }
    }

    void begin() {
        if (active != null) throw new IllegalStateException("Overlapping command captures");
        active = this;
    }

    void end() {
        if (active != this) throw new IllegalStateException("Not capturing this player");
        active = null;
    }

    Reply completion(String token) {
        for (var arrival : arrivals) {
            String message = arrival.packet().content().getString();
            if (message.isBlank() || message.startsWith("(Please wait")) continue;
            if (rejected(message)) return new Reply(arrival.time(), "rejected");
            boolean overwritten = token.equals(" saved.")
                && message.endsWith(" saved (overwriting previous file).");
            if (overwritten || message.contains(token)) return new Reply(arrival.time(), "completed");
        }
        return null;
    }

    private static boolean rejected(String message) {
        return message.startsWith("Invalid value") || message.startsWith("Unknown or incomplete")
            || message.startsWith("Usage:") || message.startsWith("Missing argument")
            || message.startsWith("Too many arguments") || message.startsWith("Failed to")
            || message.startsWith("Unknown schematic format") || message.startsWith("That schematic already exists")
            || message.startsWith("Could not create folder for schematics") || message.endsWith("does not exist!")
            || message.startsWith("Your clipboard is empty") || message.startsWith("Make a region selection")
            || message.startsWith("You don't have permission") || message.startsWith("You are not permitted");
    }

    List<Message> messages() {
        List<Message> result = new ArrayList<>();
        for (var arrival : arrivals) {
            var packet = arrival.packet();
            List<Run> spans = new ArrayList<>();
            packet.content().visit((style, text) -> {
                if (!text.isEmpty()) {
                    // Use the game's registry-aware codec to include click, hover,
                    // insertion, fonts and shadow color, including nested components.
                    var ops = sender.registryAccess().createSerializationContext(JsonOps.INSTANCE);
                    spans.add(new Run(text, Style.Serializer.CODEC.encodeStart(ops, style).getOrThrow()));
                }
                return Optional.empty();
            }, true, Style.EMPTY);
            result.add(new Message(packet.content().getString(), packet.overlay(), spans));
        }
        return result;
    }
}
