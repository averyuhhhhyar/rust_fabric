package dev.rustfabric.worldedit;

import com.google.gson.JsonElement;
import java.io.IOException;
import java.io.UncheckedIOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.List;
import java.util.Map;
import java.util.Optional;
import net.fabricmc.fabric.api.client.gametest.v1.context.ClientGameTestContext;
import net.fabricmc.fabric.api.client.gametest.v1.context.TestServerConnection;
import net.fabricmc.fabric.api.client.gametest.v1.context.TestServerContext;
import net.minecraft.client.Minecraft;
import net.minecraft.core.BlockPos;
import net.minecraft.server.permissions.LevelBasedPermissionSet;
import net.minecraft.world.InteractionHand;
import net.minecraft.world.level.gamerules.GameRules;

/** Single local player. Use packet barriers before comparing received chat, inventory and blocks. */
final class ConnectedTranscript {
    private final ClientGameTestContext context;
    private final TestServerContext server;
    private final TestServerConnection connection;
    // Access these fields only in the corresponding runOn* or computeOn* callback.
    private Region serverRegion;
    private Feedback feedback;
    private Region clientRegion;

    private record ServerState(Region.State volume, Map<Integer, JsonElement> items,
                               List<Double> position, List<Feedback.Message> messages) {}
    private record Row(String record, String group, int step, String actor, String input, String outcome,
                       List<Feedback.Message> messages, List<Feedback.Message> serverMessages,
                       List<?> suggestions, Region.State volume, List<Double> position, Map<Integer, JsonElement> items) {}

    ConnectedTranscript(ClientGameTestContext context, TestServerContext server, TestServerConnection connection) {
        this.context = context;
        this.server = server;
        this.connection = connection;
    }

    void run(String host) {
        prepare();
        try (var report = server.computeOnServer(s -> new Report(connection.getServerLevel(), host))) {
            int step = 0;
            var actions = Files.readAllLines(Path.of("commands.txt"));
            if (actions.isEmpty() || !actions.getFirst().equals("[connected]")) {
                throw new IllegalArgumentException("The connected fixture requires a single [connected] section");
            }
            for (String action : actions.subList(1, actions.size())) {
                if (action.isBlank() || action.startsWith("#")) continue;
                if (!(action.startsWith("/") || action.startsWith("click "))) {
                    throw new IllegalArgumentException("Expected a client command or click, got " + action);
                }
                report.append(step(++step, action));
            }
            report.append(Map.of("record", "complete", "groups", 1, "steps", step, "timeouts", 0));
        } catch (IOException e) {
            throw new UncheckedIOException(e);
        }
    }

    private void prepare() {
        context.waitForScreen(null);
        connection.waitForChunksDownload();
        server.runOnServer(s -> {
            s.getGameRules().set(GameRules.RANDOM_TICK_SPEED, 0, s);
            var player = connection.getServerPlayer();
            s.getPlayerList().op(player.nameAndId(), Optional.of(LevelBasedPermissionSet.OWNER), Optional.empty());
            serverRegion = new Region(connection.getServerLevel(), 12, 140, 12, 41, 41, 41);
            serverRegion.reset();
        });
        server.runCommand("fill 26 159 26 38 159 38 minecraft:stone");
        server.runCommand("teleport @a 32.5 160 32.5 0 0");
        connection.waitForClientboundPackets();
        context.waitFor(c -> c.player != null && c.player.blockPosition().equals(new BlockPos(32, 160, 32)));
        connection.waitForChunksDownload();
        connection.waitForServerboundPackets();
        context.waitTicks(3);
        context.runOnClient(c -> clientRegion = new Region(connection.getClientLevel(), 12, 140, 12, 41, 41, 41));
        server.runOnServer(s -> serverRegion.capture());
    }

    private Row step(int step, String action) {
        server.runOnServer(s -> {
            feedback = new Feedback(connection.getServerPlayer());
            feedback.begin();
        });
        context.runOnClient(c -> ClientTests.begin());
        List<Feedback.Message> received;
        String outcome = "synchronous";
        try {
            context.runOnClient(c -> send(c, action));
            connection.waitForServerboundPackets();
            String token = Transcript.expectedReply(action);
            if (token != null) {
                server.waitFor(s -> feedback.completion(token) != null);
                outcome = server.computeOnServer(s -> feedback.completion(token).outcome());
            }
            // Container changes and block updates are normally sent at tick end.
            context.waitTicks(2);
            connection.waitForClientboundPackets();
        } finally {
            server.runOnServer(s -> feedback.end());
            received = context.computeOnClient(c -> ClientTests.end());
        }
        var result = server.computeOnServer(s -> {
            var player = connection.getServerPlayer();
            return new ServerState(serverRegion.capture(), Observations.items(player),
                List.of(player.getX(), player.getY(), player.getZ()), feedback.messages());
        });
        context.waitFor(c -> result.items().equals(Observations.items(c.player))
            && result.volume().hash().equals(clientRegion.capture().hash()), 100);
        return new Row(action.startsWith("click ") ? "click" : "command", "connected", step,
            "operator", action, outcome, received, result.messages(), List.of(), result.volume(),
            result.position(), result.items());
    }

    private static void send(Minecraft client, String action) {
        if (action.startsWith("/")) {
            client.player.connection.sendCommand(action.substring(1));
            return;
        }
        var click = BlockClick.parse(action);
        if (click.attack()) {
            client.gameMode.startDestroyBlock(click.pos(), click.face());
            client.gameMode.stopDestroyBlock();
        } else {
            client.gameMode.useItemOn(client.player, InteractionHand.MAIN_HAND, click.hit());
        }
    }
}
