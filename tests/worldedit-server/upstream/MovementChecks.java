// SPDX-License-Identifier: GPL-3.0-or-later
package dev.rustfabric.worldedit.replay;

import com.sk89q.worldedit.LocalConfiguration;
import com.sk89q.worldedit.WorldEdit;
import com.sk89q.worldedit.blocks.BaseItemStack;
import com.sk89q.worldedit.entity.BaseEntity;
import com.sk89q.worldedit.event.platform.PlatformsRegisteredEvent;
import com.sk89q.worldedit.extension.platform.AbstractPlayerActor;
import com.sk89q.worldedit.extension.platform.Capability;
import com.sk89q.worldedit.extension.platform.Platform;
import com.sk89q.worldedit.extension.platform.Preference;
import com.sk89q.worldedit.extent.inventory.BlockBag;
import com.sk89q.worldedit.math.BlockVector3;
import com.sk89q.worldedit.math.Vector3;
import com.sk89q.worldedit.registry.state.Property;
import com.sk89q.worldedit.session.SessionKey;
import com.sk89q.worldedit.util.HandSide;
import com.sk89q.worldedit.util.Location;
import com.sk89q.worldedit.util.SideEffect;
import com.sk89q.worldedit.util.SideEffectSet;
import com.sk89q.worldedit.util.formatting.text.Component;
import com.sk89q.worldedit.world.NullWorld;
import com.sk89q.worldedit.world.World;
import com.sk89q.worldedit.world.block.BaseBlock;
import com.sk89q.worldedit.world.block.BlockState;
import com.sk89q.worldedit.world.block.BlockStateHolder;
import com.sk89q.worldedit.world.block.BlockType;
import com.sk89q.worldedit.world.registry.BlockCategoryRegistry;
import com.sk89q.worldedit.world.registry.BlockMaterial;
import com.sk89q.worldedit.world.registry.BundledRegistries;
import java.lang.reflect.Proxy;
import java.util.Locale;
import java.util.Map;
import java.util.Random;
import java.util.Set;
import java.util.UUID;

/** Offline caller replay. Compile once against the pinned WorldEdit API and compare all observations. */
public final class MovementChecks {
    private MovementChecks() {}

    private static final StringBuilder trail = new StringBuilder();
    private static final RuntimeException denied = new IllegalStateException("Refused read");

    private static BlockType type(String name, boolean air, boolean solid) {
        BlockMaterial material = (BlockMaterial) Proxy.newProxyInstance(BlockMaterial.class.getClassLoader(),
            new Class<?>[]{BlockMaterial.class}, (self, method, args) -> switch (method.getName()) {
                case "isAir" -> air;
                case "isSolid" -> solid;
                default -> throw new AssertionError(method);
            });
        return new BlockType("minecraft:" + name) {
            @Override public BlockMaterial getMaterial() { return material; }
            @Override public Map<String, ? extends Property<?>> getPropertyMap() { return Map.of(); }
        };
    }

    private static final BlockType fire = type("fire", false, false);
    private static final BlockType lava = type("lava", false, false);
    private static final BlockType stone = type("stone", false, true);
    private static final BlockType glass = type("glass", false, true);
    private static final BlockType air = type("air", true, false);
    private static final BlockType water = type("water", false, false);

    private static final class Terrain extends NullWorld {
        private final BlockState[] levels = new BlockState[21];
        private int reads;
        private int rejectAt;
        private Runnable reenter;
        private boolean throughWall;
        private BlockVector3 support;

        @Override public int getMinY() { trail.append("min "); return -4; }
        @Override public int getMaxY() { trail.append("max "); return 16; }

        @Override public BlockState getBlock(BlockVector3 p) {
            trail.append("read ").append(p.x()).append(',').append(p.y()).append(',').append(p.z()).append(' ');
            if (++reads == rejectAt) throw denied;
            if (reenter != null) {
                var nested = reenter;
                reenter = null;
                nested.run();
            }
            if (p.equals(support)) return glass.getDefaultState();
            if (throughWall) {
                return (p.z() == 6 || p.z() == 7 || p.y() == 0 ? stone : air).getDefaultState();
            }
            int offset = p.y() + 4;
            return offset < 0 || offset >= levels.length ? air.getDefaultState() : levels[offset];
        }

        @Override public BaseBlock getFullBlock(BlockVector3 p) { return getBlock(p).toBaseBlock(); }
        @Override public <B extends BlockStateHolder<B>> boolean setBlock(BlockVector3 p, B block, SideEffectSet effects) {
            if (block.getBlockType() != glass) throw new AssertionError(block);
            trail.append("glass ").append(p.y()).append(' ');
            support = p;
            return true;
        }

        @Override public Set<SideEffect> applySideEffects(BlockVector3 p, BlockState old, SideEffectSet effects) {
            trail.append("apply ").append(p.y()).append(' ');
            return Set.of();
        }
    }

    private static final class Visitor extends AbstractPlayerActor {
        final Terrain world = new Terrain();
        Location pos;
        int refusals;
        boolean allowed;

        Visitor(int y) {
            pos = new Location(world, -8.25, y, 3.5, 0f, 0f);
        }

        @Override public String getName() { return "visitor"; }
        @Override public Locale getLocale() { return Locale.ROOT; }
        @Override public World getWorld() { trail.append("world "); return world; }
        @Override public Location getLocation() { trail.append("pos "); return pos; }
        @Override public boolean setLocation(Location location) {
            var p = location.toVector();
            trail.append("move ").append(p.x()).append(',').append(p.y()).append(',').append(p.z()).append(' ');
            if (refusals-- > 0) return false;
            pos = location;
            return true;
        }
        @Override public boolean trySetPosition(Vector3 position, float pitch, float yaw) {
            return setLocation(new Location(world, position, yaw, pitch));
        }
        @Override protected boolean isAllowedToFly() { trail.append("allowed "); return allowed; }
        @Override protected void setFlying(boolean flying) { trail.append("fly ").append(flying).append(' '); }

        public UUID getUniqueId() { throw new AssertionError(); }
        public SessionKey getSessionKey() { throw new AssertionError(); }
        public String[] getGroups() { throw new AssertionError(); }
        public boolean hasPermission(String key) { throw new AssertionError(); }
        public void print(Component message) { throw new AssertionError(); }
        @Deprecated public void print(String message) { throw new AssertionError(); }
        @Deprecated public void printRaw(String message) { throw new AssertionError(); }
        @Deprecated public void printError(String message) { throw new AssertionError(); }
        @Deprecated public void printDebug(String message) { throw new AssertionError(); }
        public BaseItemStack getItemInHand(HandSide hand) { throw new AssertionError(); }
        public BlockBag getInventoryBlockBag() { throw new AssertionError(); }
        public void giveItem(BaseItemStack item) { throw new AssertionError(); }
        public BaseEntity getState() { throw new AssertionError(); }
        public <T> T getFacet(Class<? extends T> type) { throw new AssertionError(); }
    }

    private static void record(int i, boolean result) {
        System.out.println("RF_MOVE " + i + " " + result + " " + trail);
        trail.setLength(0);
    }

    private static void replay(LocalConfiguration config) {
        var random = new Random(11391697);
        var palette = new BlockType[]{air, air, air, air, stone, stone, lava, water, fire};
        for (int i = 0; i < 450; i++) {
            var actor = new Visitor(random.nextInt(25) - 6);
            var cells = actor.world.levels;
            for (int index = 0; index < cells.length; index++) {
                cells[index] = palette[random.nextInt(palette.length)].getDefaultState();
            }
            actor.refusals = random.nextInt(3);
            actor.allowed = random.nextBoolean();
            int amount = random.nextInt(10) - 2;
            config.defaultVerticalHeight = random.nextInt(24);
            boolean result = switch (i % 9) {
                case 0 -> { actor.findFreePosition(); yield true; }
                case 1 -> { actor.setOnGround(actor.pos); yield true; }
                case 2 -> actor.ascendLevel();
                case 3 -> actor.descendLevel();
                case 4 -> actor.ascendToCeiling(amount, false);
                case 5 -> actor.ascendToCeiling(amount);
                case 6 -> actor.ascendUpwards(amount, false);
                case 7 -> actor.ascendUpwards(amount);
                default -> {
                    actor.world.throughWall = true;
                    yield actor.passThroughForwardWall(amount);
                }
            };
            record(i, result);
        }
        var actor = new Visitor(3);
        actor.world.throughWall = true;
        actor.world.rejectAt = 1;
        try {
            actor.ascendLevel();
            throw new AssertionError("Missing world callback failure");
        } catch (RuntimeException failure) {
            if (failure != denied) throw failure;
        }
        actor.world.reenter = () -> actor.setOnGround(actor.pos);
        actor.findFreePosition();
        actor.floatAt(-1, 7, 0, true);
        assert actor.world.support.equals(BlockVector3.at(-1, 6, 0));
        actor.allowed = true;
        actor.floatAt(1, 14, 1, false);
        assert actor.pos.getBlockY() == 14;
        record(450, true);
    }

    public static void main(String[] args) {
        var config = new LocalConfiguration() { @Override public void load() {} };
        var registries = new BundledRegistries() {
            @Override public BlockCategoryRegistry getBlockCategoryRegistry() {
                return id -> id.equals("minecraft:fire") ? Set.of(fire) : Set.of();
            }
        };
        var platform = (Platform) Proxy.newProxyInstance(Platform.class.getClassLoader(),
            new Class<?>[]{Platform.class}, (self, method, params) -> switch (method.getName()) {
                case "getVersion", "getPlatformVersion" -> "1";
                case "getPlatformName", "id", "toString" -> "test:movement";
                case "getConfiguration" -> config;
                case "getCapabilities" -> Map.of(Capability.CONFIGURATION, Preference.NORMAL,
                    Capability.GAME_HOOKS, Preference.NORMAL);
                case "getRegistries" -> registries;
                case "getWatchdog", "setGameHooksEnabled" -> null;
                case "hashCode" -> System.identityHashCode(self);
                case "equals" -> self == params[0];
                default -> throw new AssertionError(method);
            });
        var api = WorldEdit.getInstance();
        api.getPlatformManager().register(platform);
        try {
            api.getEventBus().post(new PlatformsRegisteredEvent());
            for (var type : new BlockType[]{air, lava, glass, stone, fire, water}) {
                BlockType.REGISTRY.register(type.id(), type);
            }
            replay(config);
        } finally {
            api.getPlatformManager().unregister(platform);
        }
    }
}
