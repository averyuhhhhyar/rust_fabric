package rustfabric.bench;

import it.unimi.dsi.fastutil.objects.Reference2IntOpenHashMap;
import java.util.ArrayList;
import java.util.IdentityHashMap;
import java.util.Random;
import net.minecraft.core.registries.BuiltInRegistries;
import net.minecraft.world.item.Item;

/** Read the game's current registry without changing assignments or keeping it alive. */
final class ItemLookups {
    private final IdentityHashMap<Item, Integer> boxed = new IdentityHashMap<>();
    private final Reference2IntOpenHashMap<Item> primitive = new Reference2IntOpenHashMap<>();
    private final Item[] owners;
    private final int[] fromRaw;
    private final Item[] query = new Item[4096];

    ItemLookups() {
        primitive.defaultReturnValue(-1);
        var items = new ArrayList<Item>();
        int greatest = -1;
        for (Item item : BuiltInRegistries.ITEM) {
            int index = items.size();
            items.add(item);
            boxed.put(item, index);
            primitive.put(item, index);
            greatest = Math.max(greatest, BuiltInRegistries.ITEM.getId(item));
        }
        if (items.size() < 2) throw new AssertionError("Empty item registry");
        owners = new Item[Math.addExact(greatest, 1)];
        fromRaw = new int[owners.length];
        for (Item item : items) {
            int raw = BuiltInRegistries.ITEM.getId(item);
            if (raw < 0 || owners[raw] != null) throw new AssertionError("Registry collision");
            owners[raw] = item;
            fromRaw[raw] = boxed.get(item);
        }
        for (int i = 0; i < items.size(); i++) {
            Item item = items.get(i);
            if (primitive.getInt(item) != i || resolve(item) != i) throw new AssertionError("ID mismatch");
            // A stale table must reject another holder's raw ID after a remap.
            Item other = items.get((i + 1) % items.size());
            if (lookup(item, BuiltInRegistries.ITEM.getId(other)) != -1)
                throw new AssertionError("Stale raw assignment");
        }
        Item first = items.getFirst();
        if (primitive.getInt(null) != -1 || boxed.get(null) != null || resolve(null) != -1
                || lookup(first, -1) != -1 || lookup(first, owners.length) != -1)
            throw new AssertionError("Missing item accepted as the default");
        System.out.println("ITEMS " + items.size() + " RAW-SLOTS " + owners.length);
    }

    private int lookup(Item key, int id) {
        return id >= 0 && id < owners.length && key != null && owners[id] == key ? fromRaw[id] : -1;
    }

    private int resolve(Item key) {
        return lookup(key, BuiltInRegistries.ITEM.getId(key));
    }

    void compare(boolean skewed) {
        var random = new Random(147);
        var items = new ArrayList<Item>();
        for (Item item : BuiltInRegistries.ITEM) items.add(item);
        for (int i = 0; i < query.length; ++i) {
            int range = skewed && random.nextInt(10) != 0 ? Math.min(items.size(), 32) : items.size();
            query[i] = items.get(random.nextInt(range));
            if (resolve(query[i]) != boxed.get(query[i])) throw new AssertionError("Registry changed");
        }
        try {
            Meter.compare(skewed ? "items/hot" : "items/uniform", query.length,
                new Meter.Variant("identity", count -> {
                    long sum = 0;
                    for (Item item : query) {
                        Integer id = boxed.get(item);
                        sum += id == null ? -1 : id;
                    }
                    return sum;
                }),
                new Meter.Variant("fastutil", count -> {
                    long sum = 0;
                    for (Item item : query) sum += primitive.getInt(item);
                    return sum;
                }),
                new Meter.Variant("guarded-registry", count -> {
                    long sum = 0;
                    for (Item item : query) sum += resolve(item);
                    return sum;
                }));
        } catch (Throwable error) {
            throw new AssertionError("Item lookup comparison failed", error);
        }
    }
}
