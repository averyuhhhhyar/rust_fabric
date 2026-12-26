package dev.rustfabric.worldedit;

import java.nio.charset.StandardCharsets;
import java.security.MessageDigest;
import java.security.NoSuchAlgorithmException;
import java.util.ArrayList;
import java.util.HexFormat;
import java.util.IdentityHashMap;
import java.util.List;
import java.util.Map;
import java.util.TreeMap;
import net.minecraft.commands.arguments.blocks.BlockStateParser;
import net.minecraft.core.BlockPos;
import net.minecraft.core.Holder;
import net.minecraft.world.level.biome.Biome;
import net.minecraft.world.level.chunk.PalettedContainer;
import net.minecraft.world.level.Level;
import net.minecraft.world.level.block.Block;
import net.minecraft.world.level.block.Blocks;
import net.minecraft.world.level.block.state.BlockState;

/** Compare exact block positions and properties as well as totals reported in chat. */
final class Region {
    private final Level level;
    private final int minX;
    private final int minY;
    private final int minZ;
    private final int width;
    private final int height;
    private final int length;
    private final BlockState[] previous;
    private final List<Holder<Biome>> initialBiomes = new ArrayList<>();
    private final IdentityHashMap<BlockState, String> names = new IdentityHashMap<>();
    private static final int RESET = Block.UPDATE_CLIENTS | Block.UPDATE_KNOWN_SHAPE | Block.UPDATE_SUPPRESS_DROPS;

    record State(int changed, int occupied, String hash, String biomes, Map<String, Integer> blocks,
                 Map<String, String> blockEntities, List<String> sample) {}

    Region(Level level, int minX, int minY, int minZ, int width, int height, int length) {
        this.level = level;
        this.minX = minX;
        this.minY = minY;
        this.minZ = minZ;
        this.width = width;
        this.height = height;
        this.length = length;
        previous = new BlockState[width * height * length];
    }

    /** Restore the original resolved biome of every sampled block between command groups. */
    void resetGroup() {
        reset();
        boolean first = initialBiomes.isEmpty();
        int index = 0;
        for (int y = minY; y < minY + height; y++) {
            for (int z = minZ; z < minZ + length; z++) {
                for (int x = minX; x < minX + width; x++, index++) {
                    var current = level.getBiome(x, y, z);
                    if (first) {
                        initialBiomes.add(current);
                    } else if (current != initialBiomes.get(index)) {
                        var chunk = level.getChunk(x >> 4, z >> 4);
                        var section = chunk.getSection(chunk.getSectionIndex(y));
                        var biomes = (PalettedContainer<Holder<Biome>>) section.getBiomes();
                        biomes.getAndSet(x & 15, y & 15, z & 15, initialBiomes.get(index));
                        chunk.markUnsaved();
                    }
                }
            }
        }
    }

    void reset() {
        var pos = new BlockPos.MutableBlockPos();
        BlockState air = Blocks.AIR.defaultBlockState();
        int index = 0;
        for (int y = minY; y < minY + height; y++) {
            for (int z = minZ; z < minZ + length; z++) {
                for (int x = minX; x < minX + width; x++) {
                    pos.set(x, y, z);
                    if (level.getBlockState(pos) != air) level.setBlock(pos, air, RESET);
                    previous[index++] = air;
                }
            }
        }
    }

    State capture() {
        var digest = digest();
        var pos = new BlockPos.MutableBlockPos();
        var palette = new IdentityHashMap<BlockState, Integer>();
        var blocks = new TreeMap<String, Integer>();
        var data = new TreeMap<String, String>();
        List<String> sample = new ArrayList<>();
        int index = 0;
        int changed = 0;
        int occupied = 0;
        for (int y = minY; y < minY + height; y++) {
            for (int z = minZ; z < minZ + length; z++) {
                for (int x = minX; x < minX + width; x++, index++) {
                    pos.set(x, y, z);
                    var state = level.getBlockState(pos);
                    if (state != previous[index]) {
                        previous[index] = state;
                        changed++;
                        if (sample.size() < 8) sample.add(pos.toShortString() + " " + name(state));
                    }
                    if (state == Blocks.AIR.defaultBlockState()) continue;
                    occupied++;
                    update(digest, index);
                    Integer id = palette.get(state);
                    if (id == null) {
                        id = palette.size();
                        palette.put(state, id);
                        byte[] bytes = name(state).getBytes(StandardCharsets.UTF_8);
                        update(digest, ~id);
                        update(digest, bytes.length);
                        digest.update(bytes);
                    } else {
                        update(digest, id);
                    }
                    blocks.merge(name(state), 1, Integer::sum);
                    if (state.hasBlockEntity()) {
                        var entity = level.getBlockEntity(pos);
                        data.put(pos.toShortString(), entity == null ? "missing" :
                            entity.saveWithFullMetadata(level.registryAccess()).toString());
                    }
                }
            }
        }
        return new State(changed, occupied, HexFormat.of().formatHex(digest.digest()), biomeHash(), blocks, data, sample);
    }

    private String biomeHash() {
        // 26.4 stores individual block biomes. Hash the start and name of each
        // run, including the first one, in the same order as the block digest.
        var digest = digest();
        Object last = null;
        int index = 0;
        for (int y = minY; y < minY + height; y++) {
            for (int z = minZ; z < minZ + length; z++) {
                for (int x = minX; x < minX + width; x++, index++) {
                    var biome = level.getBiome(x, y, z);
                    if (biome == last) continue;
                    last = biome;
                    update(digest, index);
                    digest.update(biome.unwrapKey().orElseThrow().identifier().toString()
                        .getBytes(StandardCharsets.UTF_8));
                    digest.update((byte) 0);
                }
            }
        }
        return HexFormat.of().formatHex(digest.digest());
    }

    private String name(BlockState state) {
        return names.computeIfAbsent(state, BlockStateParser::serialize);
    }

    private static MessageDigest digest() {
        try {
            return MessageDigest.getInstance("SHA-256");
        } catch (NoSuchAlgorithmException e) {
            throw new AssertionError(e);
        }
    }

    private static void update(MessageDigest digest, int value) {
        digest.update((byte) value);
        digest.update((byte) (value >>> 8));
        digest.update((byte) (value >>> 16));
        digest.update((byte) (value >>> 24));
    }
}
