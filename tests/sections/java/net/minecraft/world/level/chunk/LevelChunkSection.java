package net.minecraft.world.level.chunk;

import net.minecraft.world.level.block.state.BlockState;

public final class LevelChunkSection {
    private final BlockState[] cells;
    private final PalettedContainer<BlockState> palette;

    public LevelChunkSection(BlockState... cells) {
        if (cells.length != 1 && cells.length != 4096) throw new IllegalArgumentException();
        this.cells = cells;
        palette = new PalettedContainer<>(cells.length == 1 ? 0 : 4);
    }

    public PalettedContainer<BlockState> getStates() { return palette; }

    public boolean hasOnlyAir() { return cells.length == 1 && cells[0].id() == 0; }
    public Grid getBiomes() { return new Grid(cells[0].id()); }

    public record Biome(int value) {}
    public record Grid(int base) {
        public Biome get(int x, int y, int z) {
            return new Biome(base * 64 + x + 4 * z + 16 * y);
        }
    }

    public BlockState getBlockState(int x, int y, int z) {
        if ((x | y | z) >>> 4 != 0) throw new AssertionError("Bad local position");
        return cells[cells.length == 1 ? 0 : 256 * y + 16 * z + x];
    }
}
