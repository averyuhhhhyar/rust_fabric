package dev.rustfabric.worldedit.replay;

import com.sk89q.worldedit.command.util.SuggestionHelper;
import com.sk89q.worldedit.event.Cancellable;
import com.sk89q.worldedit.event.Event;
import com.sk89q.worldedit.event.platform.CommandEvent;
import com.sk89q.worldedit.event.platform.CommandSuggestionEvent;
import com.sk89q.worldedit.extension.platform.Actor;
import com.sk89q.worldedit.internal.command.CommandUtil;
import com.sk89q.worldedit.internal.command.FullStringSuggestion;
import com.sk89q.worldedit.registry.Keyed;
import com.sk89q.worldedit.registry.NamespacedRegistry;
import com.sk89q.worldedit.registry.Registry;
import com.sk89q.worldedit.util.eventbus.EventBus;
import com.sk89q.worldedit.util.eventbus.EventHandler;
import com.sk89q.worldedit.util.eventbus.EventHandler.Priority;
import com.sk89q.worldedit.util.eventbus.MethodEventHandler;
import com.sk89q.worldedit.util.eventbus.MethodHandleEventHandler;
import com.sk89q.worldedit.util.eventbus.Subscribe;
import java.io.Serializable;
import java.lang.invoke.MethodHandles;
import java.lang.reflect.Method;
import java.lang.reflect.Proxy;
import java.util.ArrayList;
import java.util.HashSet;
import java.util.List;
import java.util.concurrent.CountDownLatch;
import java.util.concurrent.Executors;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.atomic.AtomicInteger;

public final class EventBusChecks {
    private EventBusChecks() {}

    private interface Message {}
    private record Notice(boolean nested) implements Message {}

    private record Subscriber(AtomicInteger count) {
        @Subscribe public void notice(Notice event) { count.incrementAndGet(); }
        @Subscribe public void notice(Message event) { count.incrementAndGet(); }
    }

    private static final class Bound extends MethodHandleEventHandler {
        Bound(Object target, Method method) throws IllegalAccessException {
            super(Priority.NORMAL, target, MethodHandles.lookup().unreflect(method), method.getName());
        }
    }

    private static void identity() throws ReflectiveOperationException {
        var count = new AtomicInteger();
        var target = new Subscriber(count);
        var first = Subscriber.class.getMethod("notice", Notice.class);
        var second = Subscriber.class.getMethod("notice", Message.class);
        assert !new MethodEventHandler(Priority.NORMAL, target, first)
            .equals(new MethodEventHandler(Priority.NORMAL, target, second));
        assert new Bound(target, first).equals(new Bound(new Subscriber(count), second));
        var bus = new EventBus();
        bus.register(target);
        bus.register(new Subscriber(count));
        bus.post(new Notice(false));
        assert count.get() == 2 : count;
        bus.unregister(new Subscriber(count));
        bus.post(new Notice(true));
        assert count.get() == 2 : count;
        System.out.println("RF_RESULT equal targets " + count);
    }

    private static void customOrdering() {
        var events = new ArrayList<String>();
        class Handler extends EventHandler {
            private final String name;
            private Priority priority;

            Handler(String name, Priority priority) {
                super(Priority.NORMAL);
                this.name = name;
                this.priority = priority;
            }

            @Override public Priority getPriority() {
                if (priority == null) throw new AssertionError("Unrelated event");
                return priority;
            }

            @Override public int compareTo(EventHandler other) {
                return other.getPriority().compareTo(getPriority());
            }

            @Override public void dispatch(Object event) { events.add(name); }
            @Override public int hashCode() { return System.identityHashCode(this); }
            @Override public boolean equals(Object other) { return this == other; }
        }
        var bus = new EventBus();
        var first = new Handler("first", Priority.EARLY);
        bus.subscribe(Notice.class, first);
        bus.subscribe(Message.class, new Handler("second", Priority.NORMAL));
        bus.subscribe(String.class, new Handler("unrelated", null));
        bus.post(new Notice(false));
        first.priority = Priority.LATE;
        bus.post(new Notice(true));
        assert events.equals(List.of("second", "first", "first", "second")) : events;
    }

    private static void tiedBuckets() {
        var events = new ArrayList<Integer>();
        class Handler extends EventHandler {
            private final int hash;

            Handler(int hash) {
                super(Priority.NORMAL);
                this.hash = hash;
            }

            @Override public void dispatch(Object event) { events.add(hash); }
            @Override public int hashCode() { return hash; }
            @Override public boolean equals(Object other) { return this == other; }
        }
        for (int order : List.of(0, 1)) {
            var bus = new EventBus();
            bus.subscribe(Notice.class, new Handler(order));
            bus.subscribe(Notice.class, new Handler(1 - order));
            bus.post(new Notice(false));
            assert events.equals(List.of(0, 1)) : events;
            events.clear();
        }
    }

    private static void tiedHierarchy() {
        var events = new ArrayList<Class<?>>();
        var bus = new EventBus();
        bus.register(new Object() {
            @Subscribe public void notice(Notice e) { events.add(Notice.class); }
            @Subscribe public void message(Message e) { events.add(Message.class); }
            @Subscribe public void recordEvent(Record e) { events.add(Record.class); }
            @Subscribe public void object(Object e) { events.add(Object.class); }
            @Subscribe public void strings(String[] e) { events.add(String[].class); }
            @Subscribe public void objects(Object[] e) { events.add(Object[].class); }
            @Subscribe public void copyable(Cloneable e) { events.add(Cloneable.class); }
            @Subscribe public void serializable(Serializable e) { events.add(Serializable.class); }
        });
        // Class identity hashes can differ between the two JVMs. Build the
        // expected hash iteration order separately in each process.
        var notice = new HashSet<Class<?>>();
        notice.addAll(List.of(Notice.class, Record.class, Message.class, Object.class));
        var array = new HashSet<Class<?>>();
        array.addAll(List.of(String[].class, Object.class, Cloneable.class, Serializable.class));
        for (int i = 0; i < 2; i++) {
            bus.post(new Notice(false));
            assert events.equals(List.copyOf(notice)) : events;
            events.clear();
            bus.post(new String[0]);
            assert events.equals(List.copyOf(array)) : events;
            events.clear();
        }
    }

    private static void reentry() {
        var bus = new EventBus();
        var events = new ArrayList<String>();
        var late = new Object() {
            @Subscribe(priority = Priority.LATE)
            public void append(Message event) { events.add("late"); }
        };
        bus.register(late);
        bus.register(new Object() {
            @Subscribe(priority = Priority.EARLY)
            public void nest(Notice event) {
                events.add(event.nested() ? "inner" : "outer");
                if (!event.nested()) {
                    bus.unregister(late);
                    bus.post(new Notice(true));
                }
            }
        });
        bus.register(new Object() {
            @Subscribe
            public void fail(Notice event) { throw new IllegalArgumentException("expected control"); }
        });
        bus.post(new Notice(false));
        assert events.equals(List.of("outer", "inner", "late")) : events;
        System.out.println("RF_RESULT nested " + events);
    }

    private static void concurrentUnregister() throws Exception {
        var bus = new EventBus();
        var entered = new CountDownLatch(1);
        var resume = new CountDownLatch(1);
        var count = new AtomicInteger();
        var removed = new Subscriber(count);
        bus.register(removed);
        bus.register(new Object() {
            @Subscribe(priority = Priority.VERY_EARLY)
            public void waitForRemoval(Notice event) throws InterruptedException {
                entered.countDown();
                resume.await(10, TimeUnit.SECONDS);
            }
        });
        try (var executors = Executors.newFixedThreadPool(2)) {
            var first = executors.submit(() -> bus.post(new Notice(false)));
            try {
                assert entered.await(5, TimeUnit.SECONDS) : "No listener entry";
                executors.submit(() -> bus.unregister(removed)).get(5, TimeUnit.SECONDS);
            } finally {
                resume.countDown();
            }
            first.get(5, TimeUnit.SECONDS);
        }
        assert count.get() == 2;
        bus.post(new Notice(false));
        assert count.get() == 2;
        System.out.println("RF_RESULT concurrent " + count);
    }

    private record Entry(String id) implements Keyed {}

    private static void register(Registry<Entry> registry, String... names) {
        for (String name : names) registry.register(name, new Entry(name));
    }

    private static void requiresValue(Runnable operation) {
        try {
            operation.run();
            throw new AssertionError("Expected a null rejection");
        } catch (NullPointerException expected) {
            // The previously installed suggestion list must survive a rejected replacement.
        }
    }

    private static List<String> commands(Actor actor) {
        var input = "//set  猫 🥾";
        var command = new CommandEvent(actor, input);
        assert command.getActor() == actor && command.getArguments() == input;
        requiresValue(() -> new CommandEvent(null, input));
        requiresValue(() -> new CommandEvent(actor, null));
        var bus = new EventBus();
        var trace = new ArrayList<String>();
        var observer = new Object() {
            @Subscribe(priority = Priority.LATE)
            public void observe(Cancellable event) {
                trace.add("late " + event.isCancelled());
                event.setCancelled(false);
            }
        };
        bus.register(observer);
        bus.register(new Object() {
            @Subscribe(priority = Priority.EARLY)
            public void before(CommandEvent event) {
                trace.add("early " + event.isCancelled());
                event.setCancelled(true);
                if (event == command) {
                    bus.unregister(observer);
                    bus.post(new CommandEvent(actor, "/nested"));
                }
            }

            @Subscribe public void unrelated(Event event) { trace.add("unexpected"); }
        });
        bus.post(command);
        assert !command.isCancelled() && trace.equals(List.of("early false", "early false", "late true"));
        return trace;
    }

    private static void suggestions() {
        var plain = new Registry<Entry>("Tests", "tests");
        register(plain, "stone", "stone_bricks", "st", "granite", "ıtem");
        var snapshot = SuggestionHelper.getRegistrySuggestions(plain, "ST");
        register(plain, "stairs");
        var captured = snapshot.toList();
        assert !captured.contains("st") && !captured.contains("stairs");
        System.out.println("RF_RESULT ordinary " + captured + " "
            + SuggestionHelper.getRegistrySuggestions(plain, "I").toList());

        var scoped = new NamespacedRegistry<Entry>("Blocks", "blocks", "base");
        register(scoped, "base:stone", "base:stairs", "base:st", "extra:stone", "extra:ıtem");
        var queries = List.of("st", ":", ":ST", "base:st", "extra:i", ":I", "extra:stone");
        System.out.println("RF_RESULT namespaces " + queries.stream()
            .map(query -> SuggestionHelper.getRegistrySuggestions(scoped, query).toList()).toList());

        var actor = (Actor) Proxy.newProxyInstance(Actor.class.getClassLoader(), new Class<?>[]{Actor.class},
            (self, method, params) -> { throw new AssertionError(method); });
        var input = "//set 🥾 st";
        var request = new CommandSuggestionEvent(actor, input);
        assert request.getActor() == actor && request.getArguments() == input;
        requiresValue(() -> new CommandSuggestionEvent(null, input));
        requiresValue(() -> new CommandSuggestionEvent(actor, null));
        assert request.getSuggestions().isEmpty();
        try {
            request.getSuggestions().add(new FullStringSuggestion("ignored", 0, 0));
            throw new AssertionError("Initial list is writable");
        } catch (UnsupportedOperationException expected) {
            System.out.println("RF_RESULT initial " + request.getArguments() + " " + request.getSuggestions());
        }

        var edits = new ArrayList<FullStringSuggestion>();
        var bus = new EventBus();
        bus.register(new Object() {
            @Subscribe(priority = Priority.EARLY)
            public void populate(CommandSuggestionEvent event) {
                int start = input.lastIndexOf(' ') + 1;
                SuggestionHelper.getRegistrySuggestions(plain, input.substring(start))
                    .forEach(name -> edits.add(new FullStringSuggestion(name, start, input.length())));
                event.setSuggestions(edits);
            }

            @Subscribe(priority = Priority.LATE)
            public void extend(Event event) {
                var result = ((CommandSuggestionEvent) event).getSuggestions();
                result.add(new FullStringSuggestion("//SET 🥾 SLAB", 0, input.length()));
                result.add(new FullStringSuggestion("other", 0, 5));
            }
        });
        bus.post(request);
        assert request.getSuggestions() == edits && edits.size() == 5;
        requiresValue(() -> request.setSuggestions(null));
        assert request.getSuggestions() == edits;
        System.out.println("RF_RESULT dispatched " + edits + " commands " + commands(actor));
        var fixed = CommandUtil.fixSuggestions(input, request.getSuggestions());
        assert fixed.size() == 4 && fixed.getLast().equals("SLAB");
        System.out.println("RF_RESULT last-word " + fixed);
    }

    public static void main(String[] args) throws Exception {
        identity();
        customOrdering();
        tiedBuckets();
        tiedHierarchy();
        reentry();
        concurrentUnregister();
        suggestions();
    }
}
