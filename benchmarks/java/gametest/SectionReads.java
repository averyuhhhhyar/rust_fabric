package rustfabric.bench;

import java.lang.foreign.Arena;
import java.lang.foreign.MemorySegment;
import java.lang.foreign.ValueLayout;
import java.lang.invoke.MethodHandle;
import java.lang.invoke.MethodHandles;
import java.lang.invoke.MethodType;
import net.fabricmc.fabric.api.gametest.v1.GameTest;
import net.minecraft.core.BlockPos;
import net.minecraft.gametest.framework.GameTestHelper;
import net.minecraft.server.level.ServerLevel;
import net.minecraft.world.level.block.Block;
import net.minecraft.world.level.block.Blocks;
import net.minecraft.world.level.chunk.LevelChunkSection;

/** Runs inside an isolated Fabric GameTest server against a real packaged adapter. */
public final class SectionReads {
    private static final MethodHandle ORDINARY;
    private static final MethodHandle VOLUME;
    private static final MethodHandle CLIP;
    static {
        try {
            String prefix = System.getProperty("bench.prefix");
            var adapter = Class.forName(prefix + ".ServerCommands");
            var reader = Class.forName(prefix + ".SectionRead");
            var lookup = MethodHandles.lookup();
            var signature = MethodType.methodType(boolean.class, ServerLevel.class,
                int.class, int.class, int.class, int.class, int.class, int.class, MemorySegment.class);
            ORDINARY = lookup.findStatic(SectionReads.class, "readOrdinary", signature);
            VOLUME = MethodHandles.privateLookupIn(adapter, lookup).findStatic(adapter, "readLoaded", signature);
            CLIP = lookup.findStatic(reader, "clip", MethodType.methodType(void.class,
                LevelChunkSection.class, MemorySegment.class, int.class, int.class, int.class,
                int.class, int.class, int.class, int.class, int.class, int.class));
        } catch (ReflectiveOperationException ex) {
            throw new ExceptionInInitializerError(ex);
        }
    }

    @FunctionalInterface
    private interface Read {
        void into(MemorySegment output) throws Throwable;
    }

    private int cursor;

    private long sample(Read reader, MemorySegment out, int size, int count) throws Throwable {
        long sum = 0;
        for (int i = 0; i < count; ++i) {
            reader.into(out);
            cursor = (cursor + 79) % size;
            sum += out.getAtIndex(ValueLayout.JAVA_INT, cursor);
        }
        return sum;
    }

    private void compare(String name, int size, Read ordinary, Read candidate) {
        try (var arena = Arena.ofConfined()) {
            var reference = arena.allocate(size * 4L, 64);
            var out = arena.allocate(size * 4L, 64);
            ordinary.into(reference); // Explicitly warm the chunk cache.
            out.fill((byte) -1);
            candidate.into(out);
            Meter.compareReset(name, 1, () -> {
                check(name, reference, out);
                out.fill((byte) -1);
                cursor = 0;
            },
                new Meter.Variant("ordinary", n -> sample(ordinary, out, size, n)),
                new Meter.Variant("sections", n -> sample(candidate, out, size, n)));
            check(name, reference, out);
        } catch (Throwable error) {
            throw new IllegalStateException("Benchmark failed in " + name, error);
        }
    }

    private static void check(String name, MemorySegment reference, MemorySegment out) {
        long diff = reference.mismatch(out);
        if (diff != -1) throw new AssertionError(name + " differs at word " + diff / 4);
    }

    // Keep the old loop and the same call signature as the new reader.
    private static boolean readOrdinary(ServerLevel world, int x0, int y0, int z0,
            int width, int height, int depth, MemorySegment out) {
        var pos = new BlockPos.MutableBlockPos();
        int i = 0;
        for (int y = 0; y < height; ++y) {
            for (int z = 0; z < depth; ++z) {
                for (int x = 0; x < width; ++x) {
                    pos.set(x0 + x, y0 + y, z0 + z);
                    int id = world.isInWorldBounds(pos) ? Block.getId(world.getBlockState(pos)) : -1;
                    out.setAtIndex(ValueLayout.JAVA_INT, i++, id);
                }
            }
        }
        return true;
    }

    private void volume(ServerLevel world, BlockPos start, int width, int height, int depth) {
        int x0 = start.getX(), y0 = start.getY(), z0 = start.getZ();
        Read ordinary = out -> {
            boolean loaded = (boolean) ORDINARY.invokeExact(world, x0, y0, z0, width, height, depth, out);
            if (!loaded) throw new AssertionError("control read failed");
        };
        Read fast = out -> {
            boolean loaded = (boolean) VOLUME.invokeExact(world, x0, y0, z0, width, height, depth, out);
            if (!loaded) throw new AssertionError("warm read fell back");
        };
        compare("volume/" + width + "x" + height + "x" + depth, width * height * depth, ordinary, fast);
    }

    private void palette(LevelChunkSection original, String pattern) {
        // This section is detached. Never mutate a live world's backing storage.
        var state = pattern.equals("cave-air") ? Blocks.CAVE_AIR.defaultBlockState() : Blocks.STONE.defaultBlockState();
        var section = new LevelChunkSection(original.getStates().recreate(state, 0), original.getBiomes());
        if (!pattern.equals("stone") && !pattern.equals("cave-air")) {
            for (int i = 0; i < 4096; ++i) {
                boolean dirt = switch (pattern) {
                    case "layers" -> (i & 256) == 0;
                    case "stripes" -> (i & 1) == 0;
                    case "sparse" -> i % 101 == 0;
                    default -> throw new IllegalArgumentException(pattern);
                };
                if (dirt) section.setBlockState(i & 15, i >>> 8, i >>> 4 & 15, Blocks.DIRT.defaultBlockState());
            }
        }
        Read ordinary = out -> {
            for (int i = 0; i < 4096; ++i) {
                int id = Block.getId(section.getBlockState(i & 15, i >>> 8, i >>> 4 & 15));
                out.setAtIndex(ValueLayout.JAVA_INT, i, id);
            }
        };
        Read fast = out -> {
            CLIP.invokeExact(section, out, 0, 16, 256, 0, 0, 0, 16, 16, 16);
        };
        compare("palette/" + pattern + "/" + section.getStates().bitsPerEntry() + "bits", 4096, ordinary, fast);
    }

    @GameTest
    public void sections(GameTestHelper test) {
        var world = test.getLevel();
        // Test origins vary between servers. Preserve identical local offsets.
        var origin = test.absolutePos(new BlockPos(1, 1, 1));
        var start = new BlockPos((origin.getX() & ~15) - 3, (origin.getY() & ~15) - 6,
            (origin.getZ() & ~15) - 2);
        var section = world.getChunkAt(start).getSection(world.getSectionIndex(start.getY()));
        var sequence = test.startSequence();
        // One comparison per tick keeps the server watchdog active.
        for (String pattern : new String[] {"stone", "cave-air", "layers", "stripes", "sparse"})
            sequence.thenExecuteAfter(1, () -> palette(section, pattern));
        for (int size : new int[] {1, 2, 4, 16, 32, 64, 128})
            sequence.thenExecuteAfter(1, () -> volume(world, start, size, Math.min(size, 64), size));
        sequence.thenSucceed();
    }
}
