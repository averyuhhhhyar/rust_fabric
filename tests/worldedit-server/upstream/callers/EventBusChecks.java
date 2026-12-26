package dev.rustfabric.worldedit.replay;

import com.sk89q.worldedit.util.eventbus.EventBus;
import com.sk89q.worldedit.util.eventbus.EventHandler.Priority;
import com.sk89q.worldedit.util.eventbus.MethodEventHandler;
import com.sk89q.worldedit.util.eventbus.MethodHandleEventHandler;
import com.sk89q.worldedit.util.eventbus.Subscribe;
import java.lang.invoke.MethodHandles;
import java.lang.reflect.Method;
import java.util.ArrayList;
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
        reentry();
        concurrentUnregister();
    }
}
