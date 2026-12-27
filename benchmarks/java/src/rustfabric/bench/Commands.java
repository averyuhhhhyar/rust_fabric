package rustfabric.bench;

import com.mojang.brigadier.Command;
import com.mojang.brigadier.CommandDispatcher;
import com.mojang.brigadier.StringReader;
import com.mojang.brigadier.arguments.IntegerArgumentType;
import com.mojang.brigadier.arguments.StringArgumentType;
import com.mojang.brigadier.builder.LiteralArgumentBuilder;
import com.mojang.brigadier.builder.RequiredArgumentBuilder;
import com.mojang.brigadier.exceptions.CommandSyntaxException;
import com.mojang.brigadier.suggestion.Suggestions;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.HashSet;
import java.util.List;
import java.util.concurrent.FutureTask;
import java.util.function.Predicate;

/** Measure the outer command adapter independently of world mutation. */
@SuppressWarnings("restricted")
public final class Commands {
    private static native void install(String lines);
    // JNI publishes completions through the receiver's publish(String) method.
    // The verifier also passes a receiver that re-enters dispatch and throws.
    private static native int dispatch(Object source, int route, String name, String args);
    private static native int typed(int x, int y, int z);
    private static native int append(int previous, int value);

    private static final int EXECUTE = 1, SUGGEST = 2, REDIRECT = 3;
    private static final int FLAGS = 4;
    private static final String[] INPUTS = {
        "/pos -s cuboid 31,159,30 35,163,34", "/pos -s poly 31,159,30 35,163,34 32,160,31 32,160,36",
        "/replace oak_log[axis=x] birch_log[axis=x]", "/re dirt,quartz_block blue_concrete",
        "/set minecraft:oak_log[axis=x]", "/set q", "/copy -em stone", "/paste -o",
        "/cyl quartz_block 2,4 -2", "/sphere -h glass 4", "/schem load \"🪓 wool.schem\" ",
        "/distr -dm !air", "/calc 2+3*4", "worldedit", "we help", "as /replace dirt stone",
    };
    private static final String[] SUGGESTIONS = {
        "/set minecraft:oak_log[", "/schem load \"🪓 woo", "/schem load \"🪓 wool.schem\" pa",
    };
    private static final String[] POINTS = {
        "/pos1 1 2 3", "/pos1 -1024 72 -500", "/pos1 29999999 -64 80", "/pos1 12 34 56",
    };

    private String output;
    private void publish(String text) { output = text; }

    enum Engine { JAVA, NAME, SLOT }

    // The game-thread and permission checks are intentionally repeated on execution.
    record Actor(Thread owner, boolean allowed) {}
    private static final Actor PLAYER = new Actor(Thread.currentThread(), true);
    private static final Predicate<Actor> PERMISSION = Actor::allowed;

    private static int route(Engine engine, int slot, boolean flags) {
        return (engine == Engine.SLOT ? (slot + 1) << 3 : 0) | (flags ? FLAGS : 0);
    }

    private static void register(CommandDispatcher<Actor> dispatcher, Engine engine,
            String name, int slot, boolean flags) {
        int base = route(engine, slot, flags);
        Command<Actor> run = command -> {
            var actor = command.getSource();
            if (actor.owner() != Thread.currentThread() || !PERMISSION.test(actor)) return 0;
            var input = command.getInput();
            int start = command.getRange().getStart();
            int end = start + name.length();
            String args = end < input.length() ? input.substring(end + 1) : "";
            int action = start == 0 || (start == 1 && input.charAt(0) == '/') ? EXECUTE : REDIRECT;
            if (engine == Engine.JAVA) return name.length() * 31 + args.length() + action;
            return dispatch(new Commands(), base | action, name, args);
        };
        var argument = RequiredArgumentBuilder.<Actor, String>argument("args", StringArgumentType.greedyString())
            .executes(run).suggests((command, builder) -> {
                var actor = command.getSource();
                if (actor.owner() != Thread.currentThread() || !PERMISSION.test(actor)) return Suggestions.empty();
                var context = new Commands();
                int encoded = dispatch(context, base | SUGGEST, name, builder.getRemaining());
                int start = Math.addExact(builder.getStart(), encoded - 1);
                if (encoded < 1 || start > builder.getInput().length()) throw new AssertionError("offset");
                var selected = builder.createOffset(start);
                context.output.lines().forEach(selected::suggest);
                return selected.buildFuture();
            });
        dispatcher.register(LiteralArgumentBuilder.<Actor>literal(name)
            .requires(PERMISSION).executes(run).then(argument));
    }

    private static CommandDispatcher<Actor> tree(List<String> catalog, Engine engine, boolean flags) {
        var dispatcher = new CommandDispatcher<Actor>();
        for (int i = 0; i < catalog.size(); ++i) register(dispatcher, engine, catalog.get(i), i, flags);
        dispatcher.register(LiteralArgumentBuilder.<Actor>literal("as").redirect(dispatcher.getRoot()));
        return dispatcher;
    }

    private static RequiredArgumentBuilder<Actor, Integer> integer(String name) {
        return RequiredArgumentBuilder.argument(name, IntegerArgumentType.integer());
    }

    // A separate tree because typed integer arguments change Brigadier errors.
    private static CommandDispatcher<Actor> typedTree(List<String> catalog, boolean batch) {
        var dispatcher = new CommandDispatcher<Actor>();
        for (int i = 0; i < catalog.size(); ++i) {
            String name = catalog.get(i);
            if (name.equals("/pos1")) continue;
            register(dispatcher, Engine.NAME, name, i, false);
        }
        Command<Actor> run = command -> {
            var actor = command.getSource();
            if (actor.owner() != Thread.currentThread() || !PERMISSION.test(actor)) return 0;
            int x = IntegerArgumentType.getInteger(command, "x");
            int y = IntegerArgumentType.getInteger(command, "y");
            int z = IntegerArgumentType.getInteger(command, "z");
            return batch ? typed(x, y, z) : append(append(append(0, x), y), z);
        };
        dispatcher.register(LiteralArgumentBuilder.<Actor>literal("/pos1").requires(PERMISSION)
            .then(integer("x").then(integer("y").then(integer("z").executes(run)))));
        register(dispatcher, Engine.NAME, "/added", catalog.size(), false);
        dispatcher.register(LiteralArgumentBuilder.<Actor>literal("as").redirect(dispatcher.getRoot()));
        return dispatcher;
    }

    private static Suggestions suggestions(CommandDispatcher<Actor> tree, String input) {
        return tree.getCompletionSuggestions(tree.parse(input, PLAYER)).join();
    }

    private static void check(List<String> catalog, CommandDispatcher<Actor> java, CommandDispatcher<Actor> names,
            CommandDispatcher<Actor> slots, CommandDispatcher<Actor> flags,
            CommandDispatcher<Actor> indexedFlags) throws CommandSyntaxException {
        // Add a lexicographically early literal while executing a registered handler.
        if (names.execute("!", PLAYER) != 1) throw new AssertionError("reentrant append");
        register(java, Engine.JAVA, "/added", catalog.size(), false);
        register(names, Engine.NAME, "/added", catalog.size(), false);
        register(slots, Engine.SLOT, "/added", catalog.size(), false);
        register(flags, Engine.NAME, "/added", catalog.size(), true);
        register(indexedFlags, Engine.SLOT, "/added", catalog.size(), true);
        if (slots.execute("/added", PLAYER) != 6 * 31 + EXECUTE) throw new AssertionError("late slot");
        for (String input : INPUTS) {
            int expected = java.execute(input, PLAYER);
            if (names.execute(input, PLAYER) != expected || slots.execute(input, PLAYER) != expected)
                throw new AssertionError(input);
            if (flags.execute(input, PLAYER) != indexedFlags.execute(input, PLAYER))
                throw new AssertionError("flag parser " + input);
        }
        int alias = slots.execute("/re dirt stone", PLAYER);
        if (alias == slots.execute("/replace dirt stone", PLAYER)
                || alias + REDIRECT - EXECUTE != slots.execute("as /re dirt stone", PLAYER))
            throw new AssertionError("alias or redirect");
        var prefixed = new StringReader("//re dirt stone");
        prefixed.skip();
        if (slots.execute(prefixed, PLAYER) != alias) throw new AssertionError("leading slash");
        if (indexedFlags.execute("/copy -m", PLAYER) != -1
                || flags.execute("/schem load \"🪓", PLAYER) != -1) throw new AssertionError("invalid arguments");
        for (var tree : List.of(names, slots)) {
            try {
                tree.execute("as /set stone", new Actor(PLAYER.owner(), false));
                throw new AssertionError("denied route ran");
            } catch (CommandSyntaxException expected) {
                if (expected.getCursor() != 3) throw expected;
            }
            if (tree.execute("/set stone", new Actor(null, true)) != 0) throw new AssertionError("thread");
        }
        for (String input : SUGGESTIONS) {
            var a = suggestions(names, input);
            var b = suggestions(slots, input);
            int start = input.endsWith(" pa") ? input.lastIndexOf(' ') + 1
                : input.startsWith("/set") ? 5 : input.indexOf('"');
            if (a.isEmpty() || !a.equals(b) || a.getRange().getStart() != start)
                throw new AssertionError(input + " " + a + " expected " + start);
        }
    }

    private static Meter.Variant execution(String label, CommandDispatcher<Actor> tree, String[] inputs) {
        return new Meter.Variant(label, n -> {
            long sum = 0;
            for (int i = 0; i < n; ++i)
                sum = Long.rotateLeft(sum, 7) ^ tree.execute(inputs[i % inputs.length], PLAYER);
            return sum;
        });
    }

    private static Meter.Variant complete(String label, CommandDispatcher<Actor> tree) {
        return new Meter.Variant(label, n -> {
            long sum = 0;
            for (int i = 0; i < n; ++i) {
                var result = suggestions(tree, SUGGESTIONS[i % SUGGESTIONS.length]);
                sum = Long.rotateLeft(sum, 7) ^ result.getRange().getStart() ^ result.getList().size();
            }
            return sum;
        });
    }

    private static Meter.Variant boundary(String label, Engine engine, List<String> catalog) {
        var names = new ArrayList<String>();
        var tails = new ArrayList<String>();
        int[] routes = new int[INPUTS.length];
        for (int i = 0; i < INPUTS.length; ++i) {
            String raw = INPUTS[i];
            boolean redirect = raw.startsWith("as ");
            if (redirect) raw = raw.substring(3);
            int end = raw.indexOf(' ');
            String name = end < 0 ? raw : raw.substring(0, end);
            names.add(name);
            tails.add(end < 0 ? "" : raw.substring(end + 1));
            routes[i] = route(engine, catalog.indexOf(name), false) | (redirect ? REDIRECT : EXECUTE);
        }
        return new Meter.Variant(label, n -> {
            long sum = 0;
            for (int i = 0; i < n; ++i) {
                int index = i % names.size();
                sum = Long.rotateLeft(sum, 7) ^ dispatch(new Commands(), routes[index],
                    names.get(index), tails.get(index));
            }
            return sum;
        });
    }

    private static List<String> synthetic() {
        var catalog = new ArrayList<>(List.of("/", "!", "/calc", "/copy", "/cyl", "/distr", "/paste",
            "/pos", "/pos1", "/replace", "/re", "/set", "/schem", "/sphere", "we", "worldedit"));
        while (catalog.size() < 193) catalog.add("/control-" + catalog.size());
        return catalog;
    }

    private static final class FailedCompletion {
        private final RuntimeException failure = new IllegalStateException("completion aborted");

        private void publish(String text) {
            if (!text.contains("oak_log") || !recovered())
                throw new AssertionError("Nested dispatch failed");
            throw failure;
        }
    }

    private static boolean recovered() {
        return dispatch(new Commands(), EXECUTE, "/set", "") == "/set".length() * 31 + EXECUTE;
    }

    private static void rejected(Runnable invalid) {
        try {
            invalid.run();
            throw new AssertionError("Invalid native call succeeded");
        } catch (RuntimeException expected) {
            // A failed call must leave the thread ready for the next one.
            if (!recovered()) throw new AssertionError("recovery");
        }
    }

    private static void failures(int roots) {
        rejected(() -> install("/second"));
        rejected(() -> dispatch(new Commands(), 0, "/set", ""));
        rejected(() -> dispatch(new Commands(), EXECUTE, "", "missing"));
        rejected(() -> dispatch(new Commands(), route(Engine.SLOT, roots + 1, false) | EXECUTE, "", ""));
        var probe = new FailedCompletion();
        try {
            dispatch(probe, SUGGEST, "/set", "oak");
            throw new AssertionError("Lost completion failure");
        } catch (RuntimeException thrown) {
            if (thrown != probe.failure) throw new AssertionError("Replaced completion failure", thrown);
        }
        if (dispatch(new Commands(), EXECUTE, "!", "") != 0
                || dispatch(new Commands(), EXECUTE, "/added", "") != "/added".length() * 31 + EXECUTE)
            throw new AssertionError("Duplicate registration displaced the first handler");
    }

    private static void verify(List<String> catalog, CommandDispatcher<Actor> names,
            CommandDispatcher<Actor> slots) throws Exception {
        failures(catalog.size());
        // This thread is attached by the JVM. It exercises only the JNI fixture,
        // without bringing a dispatcher or game object off its owning thread.
        var again = new FutureTask<Void>(() -> {
            failures(catalog.size());
            return null;
        });
        Thread.ofPlatform().name("command-verifier").start(again);
        again.get();

        int checked = 0;
        for (String name : catalog) {
            String tail = name.equals("/pos1") ? "1 -2 3" : "a 🪓 b";
            for (boolean redirect : new boolean[] {false, true}) {
                String input = (redirect ? "as " : "") + name + " " + tail;
                int expected = switch (name) {
                    case "!" -> 0; // Already inserted by the initial reentrant registration.
                    case "/pos1" -> (1 * 31 - 2) * 31 + 3;
                    default -> name.length() * 31 + tail.length() + (redirect ? REDIRECT : EXECUTE);
                };
                for (var tree : List.of(names, slots)) {
                    if (tree.execute(input, PLAYER) != expected) throw new AssertionError(input);
                    try {
                        tree.execute(input, new Actor(PLAYER.owner(), false));
                        throw new AssertionError("Denied route ran " + input);
                    } catch (CommandSyntaxException denied) {
                        if (denied.getCursor() != (redirect ? 3 : 0)) throw denied;
                    }
                }
            }
            checked++;
        }
        System.out.println("RF_CHECK Commands " + checked);
    }

    public static void main(String[] args) throws Throwable {
        System.load(Path.of(System.getProperty("bench.library")).toAbsolutePath().toString());
        String verify = System.getProperty("bench.verifyCatalog");
        List<String> catalog = verify != null ? Files.readAllLines(Path.of(verify))
            : args.length == 0 ? synthetic() : Files.readAllLines(Path.of(args[0]));
        if (catalog.isEmpty() || new HashSet<>(catalog).size() != catalog.size()
                || catalog.contains("/added") || catalog.contains("as")) throw new AssertionError("catalog");
        install(String.join("\n", catalog));
        var java = tree(catalog, Engine.JAVA, false);
        var names = tree(catalog, Engine.NAME, false);
        var slots = tree(catalog, Engine.SLOT, false);
        var flags = tree(catalog, Engine.NAME, true);
        var indexedFlags = tree(catalog, Engine.SLOT, true);
        var parts = typedTree(catalog, false);
        var typed = typedTree(catalog, true);
        check(catalog, java, names, slots, flags, indexedFlags);
        for (String point : POINTS) {
            int answer = names.execute(point, PLAYER);
            if (slots.execute(point, PLAYER) != answer || parts.execute(point, PLAYER) != answer
                    || typed.execute(point, PLAYER) != answer) throw new AssertionError(point);
        }
        if (verify != null) {
            verify(catalog, names, slots);
            return;
        }
        Meter.compare("commands/boundary", 128,
            boundary("jni-name", Engine.NAME, catalog), boundary("jni-slot", Engine.SLOT, catalog));
        Meter.compare("commands/brigadier", 128, execution("java", java, INPUTS),
            execution("jni-name", names, INPUTS), execution("jni-slot", slots, INPUTS));
        Meter.compare("commands/flags", 128, execution("jni-name", flags, INPUTS),
            execution("jni-slot", indexedFlags, INPUTS));
        Meter.compare("commands/suggest", 48, complete("jni-name", names), complete("jni-slot", slots));
        Meter.compare("commands/points", 128, execution("raw", names, POINTS),
            execution("three", parts, POINTS), execution("typed", typed, POINTS));
    }
}
