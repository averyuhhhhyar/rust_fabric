package dev.rustfabric.tests;

import dev.tests.RegistryProbe;
import it.unimi.dsi.fastutil.ints.Int2IntLinkedOpenHashMap;
import it.unimi.dsi.fastutil.ints.Int2IntMap;
import it.unimi.dsi.fastutil.ints.Int2IntMaps;
import net.fabricmc.fabric.api.event.registry.RegistryIdRemapCallback;
import net.minecraft.core.Registry;
import net.minecraft.core.registries.BuiltInRegistries;
import net.minecraft.resources.Identifier;
import net.minecraft.world.item.Item;

final class RegistrySyncChecks {
    private static <T> void check(int index, Registry<T> registry, String path) {
        var key = Identifier.parse("rustfabric_lifecycle:" + path);
        T value = registry.getOptional(key).orElseThrow();
        if (RegistryProbe.read(index) != registry.getId(value)) throw new AssertionError("Wrong raw ID for " + key);
    }

    static void additions() {
        check(0, BuiltInRegistries.ITEM, "gem");
        check(1, BuiltInRegistries.BLOCK, "beacon_brick");
        check(2, BuiltInRegistries.FLUID, "nectar");
        check(3, BuiltInRegistries.ENTITY_TYPE, "glider");
        check(4, BuiltInRegistries.ITEM, "gem");
        if (RegistryProbe.read(5) != -1) throw new AssertionError("Preexisting items replayed");
    }

    static void verify() {
        additions();
        // No connection occurs on a dedicated GameTest server. Exercise the
        // actual Fabric invoker with all current IDs unchanged, without mutating
        // registry contents or simulating a real network synchronization.
        var registry = BuiltInRegistries.ITEM;
        var identity = new Int2IntLinkedOpenHashMap();
        for (Item item : registry) {
            int raw = registry.getId(item);
            identity.put(raw, raw);
        }
        int before = RegistryProbe.read(7);
        RegistryIdRemapCallback.event(registry).invoker().onRemap(new RegistryIdRemapCallback.RemapState<Item>() {
            public Int2IntMap getRawIdChangeMap() { return Int2IntMaps.unmodifiable(identity); }
            public Identifier getIdFromOld(int id) { return identity.containsKey(id) ? registry.getKey(registry.byId(id)) : null; }
            public Identifier getIdFromNew(int id) { return getIdFromOld(id); }
        });
        if (RegistryProbe.read(7) != before + 1 || RegistryProbe.read(6) != RegistryProbe.read(0)) {
            throw new AssertionError("Missing or duplicated registry remap");
        }
    }
}
