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

    public BlockState getBlockState(int x, int y, int z) {
        if ((x | y | z) >>> 4 != 0) throw new AssertionError("Bad local position");
        return cells[cells.length == 1 ? 0 : 256 * y + 16 * z + x];
    }
}
