package net.minecraft.core.registries;

import java.util.Arrays;
import java.util.Iterator;
import net.minecraft.core.DefaultedRegistry;
import net.minecraft.resources.Identifier;
import net.minecraft.world.item.Item;

public final class BuiltInRegistries {
    // The verified 26.4.1 server fixture has 1,686 entries. A larger test
    // exercises the different growth behavior of the two identity maps.
    public static final int SIZE = size();
    private static final Item[] ITEMS = new Item[SIZE];
    public static int traversals;

    private static int size() {
        int size = Integer.getInteger("bench.items", 1686);
        if (size < 32 || size > 1_048_576) throw new IllegalArgumentException("Catalog size");
        return size;
    }

    static {
        Arrays.setAll(ITEMS, i -> new Item(i));
    }

    public static Item item(int id) { return ITEMS[id]; }

    public static final DefaultedRegistry<Item> ITEM = new DefaultedRegistry<>() {
        @Override public Iterator<Item> iterator() {
            ++traversals;
            return Arrays.asList(ITEMS).iterator();
        }
        @Override public Identifier getKey(Item item) {
            return new Identifier("fixture:" + item.key());
        }
    };
}
