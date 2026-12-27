package net.minecraft.core;

/** Coordinate keys for the isolated probe, without bootstrapping Minecraft's codecs. */
public record SectionPos(int x, int y, int z) {
    public static SectionPos of(int x, int y, int z) {
        return new SectionPos(x, y, z);
    }

    public static int blockToSectionCoord(double value) {
        return (int) Math.floor(value) >> 4;
    }

    public static long asLong(int x, int y, int z) {
        return ((long) x << 42) | ((z & 0x3fffffL) << 20) | (y & 0xfffffL);
    }

    public long asLong() {
        return asLong(x, y, z);
    }
}
