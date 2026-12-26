package dev.rustfabric.worldedit;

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
    record Run(String text, String rgb, boolean bold, boolean italic, boolean underlined) {}
    record Message(String text, boolean overlay, List<Run> spans) {}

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

    long completion(String token) {
        for (var arrival : arrivals) {
            String message = arrival.packet().content().getString();
            if (message.contains(token) || message.contains("Failed to")
                || message.startsWith("Invalid value") || message.startsWith("Unknown or incomplete")) {
                return arrival.time();
            }
        }
        return 0L;
    }

    List<Message> messages() {
        List<Message> result = new ArrayList<>();
        for (var arrival : arrivals) {
            var packet = arrival.packet();
            List<Run> spans = new ArrayList<>();
            packet.content().visit((style, text) -> {
                var color = style.getColor();
                if (!text.isEmpty()) {
                    spans.add(new Run(text, color == null ? "" : Integer.toHexString(color.getValue()),
                        style.isBold(), style.isItalic(), style.isUnderlined()));
                }
                return Optional.empty();
            }, true, Style.EMPTY);
            result.add(new Message(packet.content().getString(), packet.overlay(), spans));
        }
        return result;
    }
}
