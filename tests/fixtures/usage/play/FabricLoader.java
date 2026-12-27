package net.fabricmc.loader.api;

import java.util.ArrayList;
import java.util.List;

/** Record loader lookups in the isolated PLAY bridge test. */
public interface FabricLoader {
    List<String> lookups = new ArrayList<>();

    static FabricLoader getInstance() {
        return id -> {
            lookups.add(id);
            return id.equals("fabricloader");
        };
    }

    boolean isModLoaded(String id);
}
