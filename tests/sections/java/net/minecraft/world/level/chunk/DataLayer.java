package net.minecraft.world.level.chunk;

/** Probe only. Reject accidentally expanding a constant, or sampling a dense plane by cell. */
public record DataLayer(int constant, byte[] packed) {
    public DataLayer(int value) { this(value, null); }
    public DataLayer(byte[] data) { this(-1, data); }

    public boolean isDefinitelyHomogenous() { return packed == null; }

    public int get(int x, int y, int z) {
        if (packed != null || (x | y | z) != 0) throw new AssertionError("Unexpected light sample");
        return constant;
    }

    public byte[] getData() {
        if (packed == null) throw new AssertionError("Expanded a constant layer");
        return packed;
    }
}
