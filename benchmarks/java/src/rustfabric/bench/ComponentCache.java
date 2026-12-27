package rustfabric.bench;

import com.github.benmanes.caffeine.cache.Cache;
import com.github.benmanes.caffeine.cache.Caffeine;
import java.nio.charset.StandardCharsets;
import java.util.Arrays;
import java.util.LinkedHashMap;
import java.util.Random;
import java.util.concurrent.ConcurrentHashMap;
import java.util.function.Function;

/**
 * A deliberately restricted caching candidate. Immutable labels belong to a
 * known generation. A mutable stack or arbitrary Component has no such key.
 */
public final class ComponentCache {
    private static final int CAPACITY = 512;
    private static final int SIZE = 4096;
    private static final Key[] KEYS = new Key[SIZE];
    private static final String[][] TEXT = new String[2][SIZE];

    static {
        Arrays.setAll(KEYS, i -> new Key(i));
        Arrays.setAll(TEXT[0], i -> "Block " + i);
        Arrays.setAll(TEXT[1], i -> "Блок " + i);
    }

    private record Key(int index) {}
    private enum Policy { DIRECT, TABLE, LRU, CONCURRENT, CAFFEINE }

    private final Policy policy;
    private final Cache<Key, byte[]> caffeine;
    private final LinkedHashMap<Key, byte[]> recent;
    private final ConcurrentHashMap<Key, byte[]> map;
    private final byte[][] table;
    private final byte[][] ring = new byte[64][];
    private final Function<Key, byte[]> encoder = this::encode;
    private final int[] order;
    private int generation;
    private int cursor;
    private int misses;
    private boolean diagnose;

    private ComponentCache(Policy policy, int[] order) {
        this.policy = policy;
        this.order = order;
        caffeine = policy == Policy.CAFFEINE
            ? Caffeine.newBuilder().maximumSize(CAPACITY).executor(Runnable::run).build() : null;
        map = policy == Policy.CONCURRENT ? new ConcurrentHashMap<>() : null;
        recent = policy == Policy.LRU ? new LinkedHashMap<>(CAPACITY, .75f, true) : null;
        table = policy == Policy.TABLE ? new byte[SIZE][] : null;
        reset(0);
    }

    private byte[] encode(Key key) {
        if (diagnose) ++misses;
        return TEXT[generation][key.index].getBytes(StandardCharsets.UTF_8);
    }

    // All readers belonging to the previous generation have completed.
    private void reset(int next) {
        generation = next;
        cursor = 0;
        Arrays.fill(ring, null);
        switch (policy) {
            case DIRECT -> {}
            case TABLE -> Arrays.setAll(table, i -> encode(KEYS[i]));
            case LRU -> recent.clear();
            case CONCURRENT -> map.clear();
            case CAFFEINE -> {
                caffeine.invalidateAll();
                caffeine.cleanUp();
            }
        }
    }

    private byte[] get(Key key) {
        return switch (policy) {
            case DIRECT -> encode(key);
            case TABLE -> table[key.index];
            case CONCURRENT -> map.computeIfAbsent(key, encoder);
            case CAFFEINE -> caffeine.get(key, encoder);
            case LRU -> {
                var value = recent.get(key);
                if (value == null) {
                    if (recent.size() >= CAPACITY) recent.pollFirstEntry();
                    value = encode(key);
                    recent.put(key, value);
                }
                yield value;
            }
        };
    }

    private int size() {
        return switch (policy) {
            case DIRECT -> 0;
            case TABLE -> SIZE;
            case LRU -> recent.size();
            case CONCURRENT -> map.size();
            case CAFFEINE -> {
                caffeine.cleanUp();
                yield Math.toIntExact(caffeine.estimatedSize());
            }
        };
    }

    private void verify(String workload) {
        for (int epoch : new int[] {0, 1, 0}) {
            reset(epoch);
            for (var key : KEYS) {
                if (!Arrays.equals(get(key), TEXT[epoch][key.index].getBytes(StandardCharsets.UTF_8)))
                    throw new AssertionError("Stale value " + policy);
            }
        }
        reset(0);
        misses = 0;
        diagnose = true;
        batch(order.length);
        int first = misses;
        batch(order.length);
        int warm = misses - first;
        diagnose = false;
        int held = size();
        if ((policy == Policy.LRU || policy == Policy.CAFFEINE) && held > CAPACITY)
            throw new AssertionError("Excessive cache size");
        System.out.println("CACHE " + workload + " " + policy + " " + first + " " + warm + " " + held);
        reset(0);
    }

    private long batch(int count) {
        long check = 0;
        for (int i = 0; i < count; ++i) {
            int index = cursor++ & (order.length - 1);
            var bytes = get(KEYS[order[index]]);
            ring[index & 63] = bytes;
            check += bytes.length + bytes[bytes.length - 1];
        }
        return check;
    }

    private long reload(int count) {
        long check = 0;
        for (int i = 0; i < count; ++i) {
            reset(generation ^ 1);
            check += batch(64);
        }
        return check;
    }

    private static void compare(String workload) throws Throwable {
        int[] order = new int[8192];
        var random = new Random(8977);
        Arrays.setAll(order, i -> switch (workload) {
            case "hot" -> random.nextInt(10) != 0 ? random.nextInt(32) : random.nextInt(SIZE);
            case "uniform", "reload" -> random.nextInt(SIZE);
            case "evict" -> i % SIZE;
            default -> throw new IllegalArgumentException(workload);
        });
        boolean churn = workload.equals("reload");
        var variants = new Meter.Variant[Policy.values().length];
        for (var policy : Policy.values()) {
            var cache = new ComponentCache(policy, order);
            cache.verify(workload);
            variants[policy.ordinal()] = new Meter.Variant(policy.name(), churn ? cache::reload : cache::batch);
        }
        Meter.compare("labels/" + workload, churn ? 1 : 256, variants);
    }

    public static void main(String[] args) throws Throwable {
        if (args.length == 0) args = new String[] {"hot", "uniform", "evict", "reload"};
        for (String workload : args) compare(workload);
    }
}
