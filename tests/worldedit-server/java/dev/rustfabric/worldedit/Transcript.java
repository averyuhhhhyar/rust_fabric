package dev.rustfabric.worldedit;

import com.mojang.brigadier.StringReader;
import java.io.IOException;
import java.io.UncheckedIOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.TreeMap;
import java.util.concurrent.TimeUnit;
import net.minecraft.commands.ServerPlayerSuggestionContext;
import net.minecraft.core.registries.BuiltInRegistries;
import net.minecraft.server.level.ServerLevel;
import net.minecraft.server.level.ServerPlayer;

/** Each group gets a clean volume and new player sessions. Preserve the text of every command. */
final class Transcript implements AutoCloseable {
    private final ServerLevel level;
    private final Region region;
    private final Report report;
    private final List<String> script;
    private final Map<String, RecordingPlayer> players = new HashMap<>();
    private String group;
    private int line;
    private int groups;
    private int steps;
    private String actor;
    private String input;
    private RecordingPlayer current;
    private Feedback feedback;
    private String completion;
    private long deadline;

    private record Match(int from, int to, String text) {}
    private record Row(String record, String group, int step, String actor, String input,
                       List<Feedback.Message> messages, List<Match> suggestions, Region.State volume,
                       List<Double> position, Map<Integer, String> items) {}

    Transcript(ServerLevel level, String host) {
        this.level = level;
        this.region = new Region(level, 12, 140, 12, 41, 41, 41);
        try {
            script = Files.readAllLines(Path.of("commands.txt"));
        } catch (IOException e) {
            throw new UncheckedIOException(e);
        }
        report = new Report(level, host);
    }

    boolean tick() {
        if (feedback != null) {
            if (feedback.completion(completion) == 0 && System.nanoTime() < deadline) return false;
            finish();
        }
        // Bound synchronous work per tick. Async schematic IO is allowed
        // to complete on its normal worker without blocking the server.
        int budget = 8;
        while (line < script.size() && budget > 0) {
            String action = script.get(line++);
            if (action.isBlank() || action.startsWith("#")) continue;
            if (action.startsWith("[") && action.endsWith("]")) {
                closePlayers();
                group = action.substring(1, action.length() - 1);
                groups++;
                region.reset();
                continue;
            }
            if (group == null) throw new IllegalArgumentException("Expected [case] before command " + line);
            int slash = action.indexOf('/');
            if (slash < 0) throw new IllegalArgumentException("No command at line " + line);
            String prefix = action.substring(0, slash).trim();
            boolean suggest = prefix.equals("complete") || prefix.startsWith("complete ");
            actor = suggest ? prefix.substring(8).trim() : prefix;
            if (actor.isEmpty()) actor = "operator";
            if (!List.of("operator", "other", "guest").contains(actor)) {
                throw new IllegalArgumentException("Unknown actor " + actor);
            }
            current = players.computeIfAbsent(actor,
                name -> new RecordingPlayer(level, name + groups, !name.equals("guest")));
            input = action.substring(slash);
            if (suggest) {
                record("suggest", List.of(), suggest(current.player, input));
            } else {
                feedback = new Feedback(current.player);
                feedback.begin();
                try {
                    level.getServer().getCommands().performPrefixedCommand(
                        current.player.createCommandSourceStack(), input);
                } catch (RuntimeException | Error failure) {
                    feedback.end();
                    throw failure;
                }
                if (input.startsWith("//schem save ") || input.startsWith("//schem load ")
                        || input.startsWith("//distr")) {
                    completion = input.startsWith("//distr") ? "" :
                        input.contains(" save ") ? " saved" : " loaded.";
                    deadline = System.nanoTime() + TimeUnit.SECONDS.toNanos(4);
                    return false;
                }
                finish();
            }
            budget--;
        }
        if (line < script.size()) return false;
        report.append(Map.of("record", "complete", "groups", groups, "steps", steps));
        return true;
    }

    private void finish() {
        feedback.end();
        record("command", feedback.messages(), List.of());
        feedback = null;
    }

    private void record(String kind, List<Feedback.Message> messages, List<Match> suggestions) {
        ServerPlayer player = current.player;
        Map<Integer, String> items = new TreeMap<>();
        var inventory = player.getInventory();
        for (int i = 0; i < inventory.getContainerSize(); i++) {
            var stack = inventory.getItem(i);
            if (!stack.isEmpty()) {
                items.put(i, BuiltInRegistries.ITEM.getKey(stack.getItem()) + " x" + stack.getCount());
            }
        }
        report.append(new Row(kind, group, ++steps, actor, input, messages, suggestions, region.capture(),
            List.of(player.getX(), player.getY(), player.getZ()), items));
        current.drain();
    }

    private static List<Match> suggest(ServerPlayer player, String input) {
        var reader = new StringReader(input);
        reader.skip();
        var box = player.level().getServer().getCommands().suggestionBox();
        var result = box.parse(reader, new ServerPlayerSuggestionContext(player));
        return result.computeSuggestions().orTimeout(2, TimeUnit.SECONDS).join().getList().stream()
            .map(s -> new Match(s.getRange().getStart(), s.getRange().getEnd(), s.getText())).toList();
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
