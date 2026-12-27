package rustfabric.bench;

import it.unimi.dsi.fastutil.objects.Object2IntOpenHashMap;
import it.unimi.dsi.fastutil.objects.Reference2IntOpenHashMap;
import it.unimi.dsi.fastutil.objects.Reference2LongOpenHashMap;
import java.util.HashMap;
import java.util.IdentityHashMap;
import java.util.Random;
import java.util.concurrent.TimeUnit;
import org.eclipse.collections.impl.map.mutable.primitive.ObjectIntHashMap;
import org.openjdk.jmh.annotations.Benchmark;
import org.openjdk.jmh.annotations.BenchmarkMode;
import org.openjdk.jmh.annotations.Mode;
import org.openjdk.jmh.annotations.OperationsPerInvocation;
import org.openjdk.jmh.annotations.OutputTimeUnit;
import org.openjdk.jmh.annotations.Param;
import org.openjdk.jmh.annotations.Scope;
import org.openjdk.jmh.annotations.Setup;
import org.openjdk.jmh.annotations.State;
import org.openjdk.jol.info.GraphLayout;

/** Identity lookups on generated catalog entries. Objects have no value equality. */
@State(Scope.Thread)
@BenchmarkMode(Mode.AverageTime)
@OutputTimeUnit(TimeUnit.NANOSECONDS)
@OperationsPerInvocation(RegistryBench.SAMPLES)
public class RegistryBench {
    public static final int SAMPLES = 4096;
    @Param({"2048", "32768"}) public int size;
    @Param({"linear", "uniform", "hot", "missing", "mixed"}) public String access;

    private final Object[] query = new Object[SAMPLES];
    private final IdentityHashMap<Object, Integer> identity = new IdentityHashMap<>();
    private final HashMap<Object, Integer> hash = new HashMap<>();
    private final Reference2IntOpenHashMap<Object> referenceInt = new Reference2IntOpenHashMap<>();
    private final Reference2LongOpenHashMap<Object> referenceLong = new Reference2LongOpenHashMap<>();
    private final Object2IntOpenHashMap<Object> objectInt = new Object2IntOpenHashMap<>();
    private final ObjectIntHashMap<Object> eclipse = new ObjectIntHashMap<>();
    private final Reference2IntOpenHashMap<Object> registry = new Reference2IntOpenHashMap<>();
    private Object[] owners;
    private int[] catalog;

    @Setup
    public void setup() {
        var random = new Random(73);
        referenceInt.defaultReturnValue(-1);
        referenceLong.defaultReturnValue(-1);
        objectInt.defaultReturnValue(-1);
        // Model DefaultedMappedRegistry returning its default raw ID on misses.
        registry.defaultReturnValue(0);
        owners = new Object[size];
        catalog = new int[size];
        for (int i = 0; i < size; ++i) {
            Object entry = new Object();
            int raw = size - i - 1;
            registry.put(entry, raw);
            owners[raw] = entry;
            catalog[raw] = i;
            identity.put(entry, i);
            hash.put(entry, i);
            referenceInt.put(entry, i);
            referenceLong.put(entry, i);
            objectInt.put(entry, i);
            eclipse.put(entry, i);
        }
        for (int i = 0; i < SAMPLES; ++i) {
            int id = random.nextInt(size);
            query[i] = switch (access) {
                case "linear" -> owners[i % size];
                case "uniform" -> owners[id];
                case "hot" -> owners[random.nextInt(10) == 0 ? id : id % 32];
                case "missing" -> new Object();
                case "mixed" -> i % 10 == 0 ? new Object() : owners[id];
                default -> throw new IllegalArgumentException(access);
            };
        }
        for (Object key : owners) verify(key);
        for (Object key : query) verify(key);
        verify(new Object());
    }

    private int fromRegistry(Object key) {
        int raw = registry.getInt(key);
        return raw >= 0 && raw < owners.length && owners[raw] == key ? catalog[raw] : -1;
    }

    private void verify(Object key) {
        int expected = identity.getOrDefault(key, -1);
        if (hash.getOrDefault(key, -1) != expected || referenceInt.getInt(key) != expected
                || referenceLong.getLong(key) != expected || objectInt.getInt(key) != expected
                || eclipse.getIfAbsent(key, -1) != expected || fromRegistry(key) != expected)
            throw new AssertionError("Registry mismatch");
    }

    @Benchmark public long identity() {
        long sum = 0;
        for (var key : query) {
            Integer id = identity.get(key);
            sum += id == null ? -1 : id;
        }
        return sum;
    }

    @Benchmark public long hash() {
        long sum = 0;
        for (var key : query) {
            Integer id = hash.get(key);
            sum += id == null ? -1 : id;
        }
        return sum;
    }

    @Benchmark public long referenceInt() {
        long sum = 0;
        for (var key : query) sum += referenceInt.getInt(key);
        return sum;
    }

    @Benchmark public long referenceLong() {
        long sum = 0;
        for (var key : query) sum += referenceLong.getLong(key);
        return sum;
    }

    @Benchmark public long objectInt() {
        long sum = 0;
        for (var key : query) sum += objectInt.getInt(key);
        return sum;
    }

    @Benchmark public long eclipse() {
        long sum = 0;
        for (var key : query) sum += eclipse.getIfAbsent(key, -1);
        return sum;
    }

    @Benchmark public long registry() {
        long sum = 0;
        for (var key : query) sum += fromRegistry(key);
        return sum;
    }

    // This diagnostic is a different process from every timing fork.
    public static void main(String[] args) {
        for (int size : new int[] {2048, 32768}) {
            var bench = new RegistryBench();
            bench.size = size;
            bench.access = "mixed";
            bench.setup();
            // Pass entries as roots so the array storing this fixture's keys is excluded.
            bench.memory("keys", bench.owners);
            bench.memory("identity", bench.identity);
            bench.memory("hash", bench.hash);
            bench.memory("referenceInt", bench.referenceInt);
            bench.memory("referenceLong", bench.referenceLong);
            bench.memory("objectInt", bench.objectInt);
            bench.memory("eclipse", bench.eclipse);
            bench.memory("remap", bench.owners, bench.catalog);
            bench.memory("registry", bench.registry, bench.owners, bench.catalog);
        }
    }

    private void memory(String name, Object... roots) {
        var graph = GraphLayout.parseInstance(roots);
        System.out.println("FOOTPRINT " + size + " " + name + " " + graph.totalCount() + " " + graph.totalSize());
    }
}
