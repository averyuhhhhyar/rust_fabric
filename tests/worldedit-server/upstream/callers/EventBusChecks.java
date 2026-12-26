package dev.rustfabric.worldedit.replay;

import com.sk89q.worldedit.util.eventbus.EventBus;
import com.sk89q.worldedit.util.eventbus.EventHandler;
import com.sk89q.worldedit.util.eventbus.EventHandler.Priority;
import com.sk89q.worldedit.util.eventbus.MethodEventHandler;
import com.sk89q.worldedit.util.eventbus.MethodHandleEventHandler;
import com.sk89q.worldedit.util.eventbus.Subscribe;
import java.io.Serializable;
import java.lang.invoke.MethodHandles;
import java.lang.reflect.Method;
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

    public static void main(String[] args) throws Exception {
        identity();
        customOrdering();
        tiedBuckets();
        tiedHierarchy();
        reentry();
        concurrentUnregister();
    }
}
