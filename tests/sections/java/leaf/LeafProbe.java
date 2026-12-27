package leaf;

import java.util.List;
import net.minecraft.client.model.geom.builders.UVPair;

/** Original cutout pattern and model doubles. The UV packing comes from the managed game. */
public final class LeafProbe {
    private static final BlockState LEAF = new BlockState(new LeavesBlock());
    private static final SingleVariant MODEL = new SingleVariant();
    private static BlockStateModelSet models = new BlockStateModelSet();
    private static int transform;
    private static Fault fault = Fault.NONE;
    private static Runnable invalidation;

    private static void check(boolean value) {
        if (!value) throw new AssertionError("leaf transform " + transform + ", " + fault);
    }

    public static void main(String[] args) {
        var coverage = new LeafCoverage();
        check(coverage.changed() && !coverage.changed());
        check(coverage.capture(new BlockState(new Object())) == null);
        for (transform = 0; transform < 8; ++transform) {
            int[] words = coverage.capture(LEAF);
            check(words != null && words.length == 48);
            for (int face = 0; face < 6; ++face) {
                for (int v = 0; v < 16; ++v) for (int u = 0; u < 16; ++u) {
                    int s = (transform & 1) == 0 ? u : 15 - u;
                    int t = (transform & 2) == 0 ? v : 15 - v;
                    int bit = (transform & 4) == 0 ? s + 16 * t : t + 16 * s;
                    int word = words[face * 8 + bit / 32];
                    check(((word >>> (bit % 32)) & 1) == (covered(face, u, v) ? 1 : 0));
                }
            }
        }
        transform = 0;
        for (Fault f : Fault.values()) {
            fault = f;
            check((coverage.capture(LEAF) != null) == (f == Fault.NONE));
        }
        invalidation.run();
        check(coverage.changed() && !coverage.changed());
        models = new BlockStateModelSet();
        check(coverage.changed() && !coverage.changed());
        check(new LeafCoverage().changed());
        System.out.println("Leaf coverage, transforms, model rejection and reload checks passed");
    }

    private static boolean covered(int face, int u, int v) {
        return (u * 5 + v * 3 + face) % 11 < 4;
    }

    enum Fault { NONE, MISSING, VARIANT, EXTRA_PART, UNASSIGNED, MISSING_FACE, SKEW, COLLAPSED,
        OFFSET, NON_FULL, ANIMATED, NON_STANDARD, BLENDED, OTHER_LAYER, MISSING_TEXTURE }
    enum Direction { WEST, EAST, DOWN, UP, NORTH, SOUTH }
    enum ChunkSectionLayer { CUTOUT, TRANSLUCENT }
    record BlockState(Object getBlock) {}
    static class LeavesBlock {}
    static class InvalidateRenderStateCallback {
        static final InvalidateRenderStateCallback EVENT = new InvalidateRenderStateCallback();
        void register(Runnable next) {
            check(invalidation == null);
            invalidation = next;
        }
    }
    static class Minecraft {
        static Minecraft getInstance() { return new Minecraft(); }
        Minecraft getModelManager() { return this; }
        BlockStateModelSet getBlockStateModelSet() { return models; }
    }
    static class RandomSource {
        static long create(long seed) { return seed; }
    }
    static class BlockStateModelSet {
        SingleVariant get(BlockState state) {
            return fault == Fault.VARIANT ? new SingleVariant() {} : MODEL;
        }
        SingleVariant missingModel() { return fault == Fault.MISSING ? MODEL : null; }
    }
    static class SingleVariant {
        void collectParts(long seed, List<BlockStateModelPart> parts) {
            parts.add(new BlockStateModelPart());
            if (fault == Fault.EXTRA_PART) parts.add(new BlockStateModelPart());
        }
    }
    static class BlockStateModelPart {
        List<BakedQuad> getQuads(Direction face) {
            if (face == null && fault != Fault.UNASSIGNED) return List.of();
            if (face == Direction.SOUTH && fault == Fault.MISSING_FACE) return List.of();
            return List.of(new BakedQuad(face));
        }
    }
    static class MissingTextureAtlasSprite {
        static String getLocation() { return "missing"; }
    }
    record BakedQuad(Direction direction) {
        BakedQuad materialInfo() { return this; }
        ChunkSectionLayer layer() {
            return fault == Fault.OTHER_LAYER ? ChunkSectionLayer.TRANSLUCENT : ChunkSectionLayer.CUTOUT;
        }
        BakedQuad sprite() { return this; }
        BakedQuad contents() { return this; }
        BakedQuad transparency() { return this; }
        boolean hasTranslucent() { return fault == Fault.BLENDED; }
        boolean isAnimated() { return fault == Fault.ANIMATED; }
        int width() { return fault == Fault.NON_STANDARD ? 32 : 16; }
        int height() { return 16; }
        String name() { return fault == Fault.MISSING_TEXTURE ? "missing" : "probe"; }
        boolean isTransparent(int frame, int x, int y) {
            check(frame == 0 && x >= 0 && x < 16 && y >= 0 && y < 16);
            return !covered(direction.ordinal(), x, y);
        }
        float getU0() { return 0.125f; }
        float getU1() { return 0.25f; }
        float getV0() { return 0.75f; }
        float getV1() { return 0.8125f; }
        long packedUV(int i) {
            int j = (transform & 4) == 0 ? i : (i >> 1) | ((i & 1) << 1);
            j ^= transform & 3;
            if (fault == Fault.COLLAPSED) j = 0;
            if (fault == Fault.SKEW && i == 2) j ^= 1;
            float u = (j & 1) == 0 ? getU0() : getU1();
            float v = (j & 2) == 0 ? getV0() : getV1();
            return UVPair.pack(fault == Fault.OFFSET ? u + 0.02f : u, v);
        }
        List<Float> position(int i) {
            int axis = direction.ordinal() / 2;
            Float[] xyz = new Float[3];
            xyz[axis] = fault == Fault.NON_FULL ? 0.5f : (float) (direction.ordinal() % 2);
            xyz[(axis + 1) % 3] = (float) (i % 2);
            xyz[(axis + 2) % 3] = (float) (i / 2);
            return List.of(xyz);
        }
    }
}
