package dev.rustfabric.worldedit;

import com.mojang.brigadier.StringReader;
import com.mojang.brigadier.suggestion.Suggestions;
import com.google.gson.JsonElement;
import java.io.IOException;
import java.io.UncheckedIOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.TimeUnit;
import net.minecraft.commands.ServerPlayerSuggestionContext;
import net.minecraft.server.level.ServerLevel;
import net.minecraft.server.level.ServerPlayer;
import net.minecraft.world.level.gamerules.GameRules;

/** Each group gets a clean volume and new player sessions. Preserve the text of every command. */
final class Transcript implements AutoCloseable {
    private final ServerLevel level;
    private final Region region;
    private final Report report;
    private final List<String> script;
    private final Map<String, RecordingPlayer> players = new HashMap<>();
    private ServerPlayer posed;
    private float yaw;
    private float pitch;
    private String group;
    private int line;
    private int groups;
    private int steps;
    private String actor;
    private String input;
    private RecordingPlayer current;
    private Feedback feedback;
    private CompletableFuture<Suggestions> pending;
    private String completion;
    private int timeouts;
    private long deadline;

    private record Range(int from, int to) {}
    private record Match(int from, int to, String text, String applied, String tooltip) {}
    private record Row(String record, String group, int step, String actor, String input, String outcome,
                       List<Feedback.Message> messages, List<Match> suggestions, Range replacement, Region.State volume,
                       List<Double> position, Map<Integer, JsonElement> items, List<Feedback.Update> updates) {}

    Transcript(ServerLevel level, String host) {
        this.level = level;
        // Natural grass decay is independent of the tested edit operations.
        level.getGameRules().set(GameRules.RANDOM_TICK_SPEED, 0, level.getServer());
        this.region = new Region(level, 12, 140, 12, 41, 41, 41);
        try {
            script = Files.readAllLines(Path.of("commands.txt"));
        } catch (IOException e) {
            throw new UncheckedIOException(e);
        }
        report = new Report(level, host);
    }

    boolean tick() {
        if (pending != null) {
            if (!pollSuggestions()) return false;
        }
        if (feedback != null) {
            var reply = feedback.completion(completion);
            if (reply == null && System.nanoTime() < deadline) return false;
            finish(reply == null ? "timeout" : reply.outcome());
        }
        // Bound synchronous work per tick. Async schematic IO is allowed
        // to complete on its normal worker without blocking the server.
        int budget = 8;
        while (line < script.size() && budget > 0) {
            String action = script.get(line++);
            if (action.isBlank() || action.startsWith("#")) continue;
            if (action.startsWith("[") && action.endsWith("]")) {
                posed = null;
                closePlayers();
                group = action.substring(1, action.length() - 1);
                groups++;
                region.resetGroup();
                continue;
            }
            if (group == null) throw new IllegalArgumentException("Expected [case] before command " + line);
            boolean click = action.indexOf('/') < 0;
            int start = click ? action.indexOf("click ") : action.indexOf('/');
            if (start < 0) throw new IllegalArgumentException("No command or click at line " + line);
            String prefix = action.substring(0, start).trim();
            boolean suggest = prefix.equals("complete") || prefix.startsWith("complete ");
            actor = suggest ? prefix.substring(8).trim() : prefix;
            if (actor.isEmpty()) actor = "operator";
            boolean console = actor.equals("console");
            if (console && (suggest || click)) {
                throw new IllegalArgumentException("The console can only execute commands");
            }
            if (!console && !List.of("operator", "other", "guest").contains(actor)) {
                throw new IllegalArgumentException("Unknown actor " + actor);
            }
            current = console ? null : players.computeIfAbsent(actor,
                name -> new RecordingPlayer(level, name + groups, !name.equals("guest")));
            input = action.substring(start);
            if (current != null && current.player == posed) checkLook();
            if (click) {
                if (suggest) throw new IllegalArgumentException("A click cannot request completions");
                var interaction = BlockClick.parse(input);
                var capture = new Feedback(current.player);
                capture.begin();
                try {
                    interaction.send(current.player, Math.multiplyExact(line, 2));
                } finally {
                    capture.end();
                }
                record("click", "synchronous", capture.messages(), List.of(), capture.updates());
                return false;
            } else if (suggest) {
                pending = suggest(current.player, input);
                deadline = System.nanoTime() + TimeUnit.SECONDS.toNanos(4);
                if (!pollSuggestions()) return false;
            } else {
                feedback = console ? new Feedback(level) : new Feedback(current.player);
                feedback.begin();
                try {
                    var server = level.getServer();
                    var source = console ? server.createCommandSourceStack(level)
                        : current.player.createCommandSourceStack();
                    if (input.startsWith("/fixture-look ")) {
                        if (!actor.equals("operator")) throw new AssertionError("Expected dedicated operator");
                        look(current.player);
                    } else if (input.startsWith("/fixture-cui ") || input.equals("/fixture-reconnect")) {
                        if (console || !Feedback.SELECTION_PACKETS) throw new AssertionError("Expected packet fixture");
                        if (input.equals("/fixture-reconnect")) reconnect();
                        else CuiPackets.receive(level, current.player, input.substring("/fixture-cui ".length()));
                    } else {
                        server.getCommands().performPrefixedCommand(source, input);
                    }
                } catch (RuntimeException | Error failure) {
                    feedback.end();
                    throw failure;
                }
                completion = expectedReply(input);
                if (completion != null) {
                    deadline = System.nanoTime() + TimeUnit.SECONDS.toNanos(4);
                    return false;
                }
                finish("synchronous");
            }
            budget--;
        }
        if (line < script.size()) return false;
        report.append(Map.of("record", "complete", "groups", groups, "steps", steps, "timeouts", timeouts));
        return true;
    }

    // Teleport commands can normalize the supplied float before it reaches WorldEdit.
    private void look(ServerPlayer player) {
        String[] parts = input.split(" ", -1);
        if (parts.length != 3) throw new IllegalArgumentException(input);
        yaw = Float.parseFloat(parts[1]);
        pitch = Float.parseFloat(parts[2]);
        if (!(Math.abs(yaw) <= 360 && Math.abs(pitch) <= 90)) throw new IllegalArgumentException(input);
        posed = player;
        player.setYRot(yaw);
        player.setXRot(pitch);
        checkLook();
    }

    private void checkLook() {
        if (Float.floatToRawIntBits(posed.getYRot()) != Float.floatToRawIntBits(yaw)
                || Float.floatToRawIntBits(posed.getXRot()) != Float.floatToRawIntBits(pitch)) {
            throw new AssertionError("Player rotation changed before " + input);
        }
    }

    private void reconnect() {
        var before = players.remove(actor).player;
        current.disconnectForReplacement();
        current = new RecordingPlayer(level, actor + groups, !actor.equals("guest"));
        players.put(actor, current);
        if (before == current.player || !before.getUUID().equals(current.player.getUUID())) {
            throw new AssertionError("Expected a new connection with the same player ID");
        }
    }

    static String expectedReply(String input) {
        String[] parts = input.split(" +", 3);
        return switch (parts[0]) {
            case "/schem", "//schem", "/schematic", "//schematic" -> parts.length < 2 ? null : switch (parts[1]) {
                case "save" -> " saved.";
                case "load" -> " loaded.";
                case "list", "ls", "all" -> "";
                default -> null;
            };
            case "//distr", "/biomelist", "/biomels", "/listchunks", "/searchitem", "//searchitem",
                "//l", "//search", "//registry", "//calculate", "//calc", "//eval", "//evaluate", "//solve" -> "";
            default -> null;
        };
    }

    private void finish(String outcome) {
        feedback.end();
        record("command", outcome, feedback.messages(), List.of(), feedback.updates());
        feedback = null;
    }

    private void record(String kind, String outcome, List<Feedback.Message> messages, List<Match> suggestions,
                        List<Feedback.Update> updates) {
        record(kind, outcome, messages, suggestions, updates, null);
    }

    private void record(String kind, String outcome, List<Feedback.Message> messages, List<Match> suggestions,
                        List<Feedback.Update> updates, Range replacement) {
        if (outcome.equals("timeout")) timeouts++;
        if (current == null) {
            report.append(new Row(kind, group, ++steps, actor, input, outcome, messages, suggestions,
                replacement, region.capture(), List.of(), Map.of(), updates));
            return;
        }
        ServerPlayer player = current.player;
        var items = Observations.items(player);
        report.append(new Row(kind, group, ++steps, actor, input, outcome, messages, suggestions, replacement, region.capture(),
            List.of(player.getX(), player.getY(), player.getZ()), items, updates));
        current.drain();
    }

    private static CompletableFuture<Suggestions> suggest(ServerPlayer player, String input) {
        var reader = new StringReader(input);
        reader.skip();
        var box = player.level().getServer().getCommands().suggestionBox();
        var result = box.parse(reader, new ServerPlayerSuggestionContext(player));
        return result.computeSuggestions();
    }

    private boolean pollSuggestions() {
        // A mod may resolve a completion on a later server tick.
        if (!pending.isDone() && System.nanoTime() < deadline) return false;
        if (!pending.isDone()) {
            pending.cancel(false);
            record("suggest", "timeout", List.of(), List.of(), null);
        } else {
            var result = pending.join();
            var range = result.getRange();
            var suggestions = result.getList().stream().map(s -> new Match(
                s.getRange().getStart(), s.getRange().getEnd(), s.getText(), s.apply(input),
                s.getTooltip() == null ? null : s.getTooltip().getString())).toList();
            record("suggest", "completed", List.of(), suggestions, null, new Range(range.getStart(), range.getEnd()));
        }
        pending = null;
        return true;
    }

    private void closePlayers() {
        for (var player : players.values()) player.close();
        players.clear();
    }

    @Override
    public void close() {
        closePlayers();
        report.close();
    }
}
