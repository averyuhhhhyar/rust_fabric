package net.fabricmc.fabric.api.event;

// Test double for counting Java registrations, absent from all mod JARs.
public final class Event<T> {
    private T handler;
    public void register(T listener) {
        if (handler != null) throw new AssertionError("Duplicate Java registration");
        handler = listener;
    }
    // Only for comparing two adapters loaded by independent class loaders.
    // A duplicate registration within either initializer still fails.
    public T detachForComparison() {
        T value = handler();
        handler = null;
        return value;
    }
    public boolean registered() { return handler != null; }
    public T handler() {
        if (handler == null) throw new AssertionError("Missing Java registration");
        return handler;
    }
}
