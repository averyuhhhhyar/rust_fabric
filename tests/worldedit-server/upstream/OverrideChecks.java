package dev.rustfabric.worldedit.replay;

import com.sk89q.worldedit.internal.util.DeprecationUtil;
import com.sk89q.worldedit.internal.util.NonAbstractForCompatibility;

/** Compile once against the release, then exercise the same default methods on both JARs. */
public final class OverrideChecks {
    private OverrideChecks() {}

    public interface Lookup {
        default String find(int index, String[] values) {
            return get(index, values);
        }

        @NonAbstractForCompatibility(delegateName = "find", delegateParams = {int.class, String[].class})
        default String get(int index, String[] values) {
            DeprecationUtil.checkDelegatingOverride(getClass());
            return find(index, values);
        }

        default String get() {
            return "unannotated overload";
        }
    }

    public static class Parent implements Lookup {
        @Override
        public String find(int index, String[] values) {
            return values[index];
        }
    }

    public static final class Child extends Parent {}

    public static final class Incomplete implements Lookup {
        public String find(String value) {
            return value;
        }
    }

    @NonAbstractForCompatibility(delegateName = "missing", delegateParams = {})
    private static void broken() {
        DeprecationUtil.checkDelegatingOverride(Parent.class);
    }

    private static void unmarked() {
        DeprecationUtil.checkDelegatingOverride(Parent.class);
    }

    private static void expect(Runnable action, Class<? extends Throwable> type, String message) {
        try {
            action.run();
        } catch (IllegalStateException | AssertionError error) {
            if (error.getClass() != type || !message.equals(error.getMessage())) throw error;
            if (type == AssertionError.class && !(error.getCause() instanceof NoSuchMethodException)) throw error;
            System.out.println("RF_RESULT " + error);
            return;
        }
        throw new AssertionError("Missing " + type.getName());
    }

    public static void main(String[] args) {
        String[] values = {"zero", "one"};
        var child = new Child();
        if (!"one".equals(child.get(1, values))) throw new AssertionError("Inherited override");
        System.out.println("RF_RESULT " + child.get(1, values));
        var incomplete = new Incomplete();
        String required = "Class " + Incomplete.class.getName() + " must override "
            + Lookup.class.getCanonicalName() + ".get(int, String[])";
        expect(() -> incomplete.get(0, values), IllegalStateException.class, required);
        expect(() -> incomplete.find(0, values), IllegalStateException.class, required);
        expect(OverrideChecks::broken, AssertionError.class,
            "Missing method referenced by " + NonAbstractForCompatibility.class);
        expect(OverrideChecks::unmarked, IllegalStateException.class,
            "Failed to find caller method unmarked annotated with " + NonAbstractForCompatibility.class);
    }
}
