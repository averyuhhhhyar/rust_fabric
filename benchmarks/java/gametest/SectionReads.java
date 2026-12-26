package rustfabric.bench;

import java.lang.foreign.Arena;
import java.lang.foreign.MemorySegment;
import java.lang.foreign.ValueLayout;
import java.lang.invoke.MethodHandle;
import java.lang.invoke.MethodHandles;
import net.fabricmc.fabric.api.gametest.v1.GameTest;
import net.minecraft.commands.CommandSourceStack;
import net.minecraft.core.BlockPos;
import net.minecraft.gametest.framework.GameTestHelper;
import net.minecraft.server.level.ServerLevel;
import net.minecraft.world.level.block.Block;
import net.minecraft.world.level.block.Blocks;
import net.minecraft.world.level.chunk.LevelChunkSection;

import static rustfabric.bench.PackagedReads.CURRENT;
import static rustfabric.bench.PackagedReads.PREVIOUS;

/** Runs inside an isolated Fabric GameTest server against a real packaged adapter. */
public final class SectionReads {
    private static final MethodHandle ORDINARY;
    static {
        try {
            ORDINARY = MethodHandles.lookup().findStatic(SectionReads.class, "readOrdinary",
                PackagedReads.VOLUME.insertParameterTypes(0, CommandSourceStack.class));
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

    private void compare(String name, int size, Read ordinary, Read candidate, Read previous, Read preflight) {
        try (var arena = Arena.ofConfined()) {
            var reference = arena.allocate(size * 4L, 64);
            var out = arena.allocate(size * 4L, 64);
            ordinary.into(reference); // Explicitly warm the chunk cache.
            if (preflight != null) preflight.into(out);
            out.fill((byte) -1);
            candidate.into(out);
            Runnable reset = () -> {
                check(name, reference, out);
                out.fill((byte) -1);
                cursor = 0;
            };
            int batch = Math.clamp(256 / size, 1, 256);
            var control = new Meter.Variant("ordinary", n -> sample(ordinary, out, size, n));
            var selected = new Meter.Variant("sections", n -> sample(candidate, out, size, n));
            if (previous == null) {
                Meter.compareReset(name, batch, reset, control, selected);
            } else {
                var baseline = new Meter.Variant("before", n -> sample(previous, out, size, n));
                Meter.compareReset(name, batch, reset, baseline, selected, control);
            }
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
    private static void readOrdinary(CommandSourceStack source, int x0, int y0, int z0,
            int width, int height, int depth, MemorySegment out) {
        if (!source.getServer().isSameThread()) throw new AssertionError("Off-thread read");
        var world = source.getLevel();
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
    }

    private static Read volumeReader(MethodHandle read, int x, int y, int z, int w, int h, int d) {
        return output -> { read.invokeExact(x, y, z, w, h, d, output); };
    }

    private void volume(ServerLevel world, BlockPos start, int width, int height, int depth) {
        int x = start.getX(), y = start.getY(), z = start.getZ();
        try {
            var source = world.getServer().createCommandSourceStack(world);
            Read control = volumeReader(ORDINARY.bindTo(source), x, y, z, width, height, depth);
            Read selected = volumeReader(CURRENT.bind(source), x, y, z, width, height, depth);
            Read before = PREVIOUS == null ? null
                : volumeReader(PREVIOUS.bind(source), x, y, z, width, height, depth);
            Read guard = output -> {
                CURRENT.verify(world, x, y, z, width, height, depth, output);
                if (PREVIOUS != null) PREVIOUS.verify(world, x, y, z, width, height, depth, output);
            };
            compare("volume/" + width + "x" + height + "x" + depth,
                width * height * depth, control, selected, before, guard);
        } catch (Throwable error) {
            throw new IllegalStateException("Could not invoke the packaged volume reader", error);
        }
    }

    private static Read paletteReader(MethodHandle read, LevelChunkSection section) {
        return output -> { read.invokeExact(section, output, 0, 16, 256, 0, 0, 0, 16, 16, 16); };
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
        Read before = PREVIOUS == null ? null : paletteReader(PREVIOUS.clip, section);
        compare("palette/" + pattern + "/" + section.getStates().bitsPerEntry() + "bits", 4096,
            ordinary, paletteReader(CURRENT.clip, section), before, null);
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
        if (Boolean.getBoolean("bench.focused")) {
            for (String pattern : new String[] {"stone", "layers", "stripes", "sparse"})
                sequence.thenExecuteAfter(1, () -> palette(section, pattern));
            sequence.thenExecuteAfter(1, () -> volume(world, start, 1, 1, 1));
            sequence.thenSucceed();
            return;
        }
        for (String pattern : new String[] {"stone", "cave-air", "layers", "stripes", "sparse"})
            sequence.thenExecuteAfter(1, () -> palette(section, pattern));
        for (int size : new int[] {1, 2, 4, 16, 32, 64, 128})
            sequence.thenExecuteAfter(1, () -> volume(world, start, size, Math.min(size, 64), size));
        sequence.thenExecuteAfter(1, () -> volume(world, start, 1, 16, 1));
        var column = new BlockPos(start.getX(), world.getMinY(), start.getZ());
        sequence.thenExecuteAfter(1, () -> volume(world, column, 1, world.getHeight(), 1));
        var items = new ItemLookups();
        sequence.thenExecuteAfter(1, () -> items.compare(false));
        sequence.thenExecuteAfter(1, () -> items.compare(true));
        sequence.thenSucceed();
    }
}
