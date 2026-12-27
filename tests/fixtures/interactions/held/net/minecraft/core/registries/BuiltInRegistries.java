package net.minecraft.core.registries;

import java.util.Optional;
import net.minecraft.resources.Identifier;

public final class BuiltInRegistries {
    // Equal labels represent distinct runtime entries.
    public static final Object AXE = new String("tool");
    public static final Object STICK = new String("tool");
    public static final BuiltInRegistries ITEM = new BuiltInRegistries();
    public static int resolutions;
    public static Runnable onResolve;

    public Optional<Object> getOptional(Identifier key) {
        ++resolutions;
        var callback = onResolve;
        onResolve = null;
        if (callback != null) callback.run();
        return switch (key.key()) {
            case "demo:axe" -> Optional.of(AXE);
            case "demo:stick" -> Optional.of(STICK);
            default -> Optional.empty();
        };
    }
}
