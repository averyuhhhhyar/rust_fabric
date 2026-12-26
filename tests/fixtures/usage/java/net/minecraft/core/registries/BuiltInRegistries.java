package net.minecraft.core.registries;

import java.util.Iterator;
import java.util.List;
import net.minecraft.core.DefaultedRegistry;
import net.minecraft.resources.Identifier;
import net.minecraft.world.item.Item;
import net.minecraft.world.level.block.Block;

// Count actual traversals, including the first-use data transfer.
public final class BuiltInRegistries {
    private static final class CountingRegistry<T> implements DefaultedRegistry<T> {
        private final T value;
        private final Identifier key;
        private final Runnable count;

        CountingRegistry(T value, String key, Runnable count) {
            this.value = value;
            this.key = new Identifier(key);
            this.count = count;
        }

        @Override public Iterator<T> iterator() {
            count.run();
            return List.of(value).iterator();
        }

        @Override public Identifier getKey(T entry) {
            if (entry != value) throw new AssertionError();
            return key;
        }
    }

    public static int itemReads;
    public static int blockReads;
    public static final Item TEST_ITEM = new Item();
    public static final DefaultedRegistry<Item> ITEM =
        new CountingRegistry<>(TEST_ITEM, "demo:custom", () -> itemReads++);
    public static final DefaultedRegistry<Block> BLOCK =
        new CountingRegistry<>(new Block(), "minecraft:stone", () -> blockReads++);
}
