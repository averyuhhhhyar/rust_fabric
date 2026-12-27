// SPDX-License-Identifier: GPL-3.0-or-later
package dev.rustfabric.worldedit.replay;

import com.sk89q.worldedit.NotABlockException;
import com.sk89q.worldedit.blocks.BaseItemStack;
import com.sk89q.worldedit.entity.BaseEntity;
import com.sk89q.worldedit.extension.platform.AbstractPlayerActor;
import com.sk89q.worldedit.extension.platform.Platform;
import com.sk89q.worldedit.extent.inventory.BlockBag;
import com.sk89q.worldedit.math.BlockVector3;
import com.sk89q.worldedit.math.Vector3;
import com.sk89q.worldedit.session.SessionKey;
import com.sk89q.worldedit.util.Direction;
import com.sk89q.worldedit.util.HandSide;
import com.sk89q.worldedit.util.Location;
import com.sk89q.worldedit.util.TargetBlock;
import com.sk89q.worldedit.util.auth.AuthorizationException;
import com.sk89q.worldedit.util.formatting.text.Component;
import com.sk89q.worldedit.util.formatting.text.TextComponent;
import com.sk89q.worldedit.util.formatting.text.format.TextColor;
import com.sk89q.worldedit.world.NullWorld;
import com.sk89q.worldedit.world.World;
import com.sk89q.worldedit.world.block.BlockStateHolder;
import com.sk89q.worldedit.world.block.BlockType;
import com.sk89q.worldedit.world.gamemode.GameModes;
import com.sk89q.worldedit.world.item.ItemType;
import com.sk89q.worldedit.world.weather.WeatherTypes;
import java.lang.reflect.Proxy;
import java.util.ArrayList;
import java.util.List;
import java.util.Locale;
import java.util.UUID;

/** Independent of a running Minecraft server. Do not initialize the game registries here. */
public final class ActorChecks {
    private ActorChecks() {}

    private static final class Visitor extends AbstractPlayerActor {
        Location location = new Location(NullWorld.getInstance(), -0.5, 2.5, -2.1, 45f, 12f);
        Component received;
        boolean permitted;

        public World getWorld() { return (World) location.getExtent(); }
        public Location getLocation() { return location; }
        public boolean setLocation(Location target) { location = target; return true; }
        public boolean trySetPosition(Vector3 pos, float pitch, float yaw) {
            return setLocation(new Location(getWorld(), pos, yaw, pitch));
        }
        public String getName() { return "visitor"; }
        public boolean hasPermission(String key) {
            if (!key.equals("worldedit.override.bedrock")) throw new AssertionError(key);
            return permitted;
        }
        public UUID getUniqueId() { throw new AssertionError(); }
        public SessionKey getSessionKey() { throw new AssertionError(); }
        public String[] getGroups() { throw new AssertionError(); }
        public Locale getLocale() { return Locale.US; }
        public void print(Component message) { received = message; }
        @Deprecated public void print(String message) { throw new AssertionError(message); }
        @Deprecated public void printRaw(String message) { throw new AssertionError(message); }
        @Deprecated public void printError(String message) { throw new AssertionError(message); }
        @Deprecated public void printDebug(String message) { throw new AssertionError(message); }
        public BaseItemStack getItemInHand(HandSide hand) {
            if (hand != HandSide.OFF_HAND) throw new AssertionError(hand);
            return new BaseItemStack(new ItemType("stick") {
                @Override public Component getRichName() { return TextComponent.of("stick"); }
                @Override public BlockType getBlockType() { return null; }
            });
        }
        public BlockBag getInventoryBlockBag() { return null; }
        public void giveItem(BaseItemStack item) { throw new AssertionError(); }
        public <B extends BlockStateHolder<B>> void sendFakeBlock(BlockVector3 pos, B block) { throw new AssertionError(); }
        public BaseEntity getState() { throw new AssertionError(); }
        public <T> T getFacet(Class<? extends T> type) { throw new AssertionError(); }
    }

    public static void main(String[] args) throws Exception {
        var actor = new Visitor();
        assert GameModes.get("adventure") == GameModes.ADVENTURE;
        assert GameModes.get("unknown") == null;
        actor.setGameMode(GameModes.SPECTATOR);
        assert actor.getGameMode() == GameModes.SURVIVAL;
        var world = actor.getWorld();
        world.setWeather(WeatherTypes.RAIN, 8);
        assert world.getWeather() == WeatherTypes.CLEAR && world.getRemainingWeatherDuration() == 0;
        assert WeatherTypes.get("thunder_storm") == WeatherTypes.THUNDER_STORM;
        effects();
        assert actor.isPlayer() && actor.getExtent() == actor.getWorld();
        assert actor.getName().equals(actor.getDisplayName());
        assert actor.getBlockOn().toVector().equals(Vector3.at(-1, 1, -3));
        assert actor.trySetPosition(Vector3.ONE);
        assert actor.location.getPitch() == 12 && actor.location.getYaw() == 45;
        assert !actor.canDestroyBedrock();
        try {
            actor.checkPermission("worldedit.override.bedrock");
            throw new AssertionError("Permission was not denied");
        } catch (AuthorizationException denied) {
            assert denied.getRichMessage() != null;
            assert denied.getMessage().startsWith("You are not permitted") : denied.getMessage();
        }
        actor.permitted = true;
        actor.checkPermission("worldedit.override.bedrock");
        assert actor.canDestroyBedrock();
        actor.printDebug(TextComponent.of("debug"));
        assert actor.received.color() == TextColor.GRAY;
        actor.printInfo(TextComponent.of("info"));
        assert actor.received.color() == TextColor.LIGHT_PURPLE;
        actor.printError(TextComponent.of("error"));
        assert actor.received.color() == TextColor.RED;
        try {
            actor.getBlockInHand(HandSide.OFF_HAND);
            throw new AssertionError("Non-block item accepted");
        } catch (NotABlockException invalid) {
            assert invalid.getMessage().equals("The item 'stick' is not a block.") : invalid.getMessage();
        }
        assert actor.equals(new Visitor()) && actor.hashCode() == "visitor".hashCode();
        assert !actor.remove();
        try {
            actor.clone();
            throw new AssertionError("Cloned actor");
        } catch (CloneNotSupportedException expected) {
            assert expected.getMessage().equals("Not supported");
        }
        System.out.println("RF_ACTOR permissions, messages, held items and movement OK");
        if (args.length == 0) {
            facing(actor);
            traces(actor);
        }
    }

    private static void facing(Visitor actor) {
        Direction[] compass = {
            Direction.SOUTH, Direction.SOUTHWEST, Direction.WEST, Direction.NORTHWEST,
            Direction.NORTH, Direction.NORTHEAST, Direction.EAST, Direction.SOUTHEAST
        };
        for (int index = 0; index < 8; index++) {
            float edge = 45 * index + 22.5f;
            actor.location = actor.location.setDirection(Math.nextDown(edge), 67.5f);
            assert actor.getCardinalDirection() == compass[index];
            actor.location = actor.location.setDirection(edge, -67.5f);
            assert actor.getCardinalDirection() == compass[(index + 1) % 8];
            actor.location = actor.location.setDirection(edge, Math.nextUp(67.5f));
            assert actor.getCardinalDirection(180) == Direction.DOWN;
            actor.location = actor.location.setDirection(edge, Math.nextDown(-67.5f));
            assert actor.getCardinalDirection(180) == Direction.UP;
        }
        actor.location = actor.location.setDirection(-90f, 0);
        assert actor.getCardinalDirection(-90) == Direction.NORTH;
        actor.location = actor.location.setDirection(Float.NaN, 0);
        assert actor.getCardinalDirection() == null;
        System.out.println("RF_ACTOR compass edges and offset OK");
    }

    @SuppressWarnings("deprecation")
    private static void effects() {
        var played = new ArrayList<Integer>();
        var level = new NullWorld() {
            @Override public boolean playEffect(Vector3 point, int id, int data) {
                assert id == 2001 && data == 9;
                played.add((int) point.x());
                return true;
            }
        };
        var block = new BlockType("test:block") {
            @Override public int getLegacyId() { return 9; }
        };
        var scheduled = new ArrayList<Runnable>();
        var scheduler = (Platform) Proxy.newProxyInstance(Platform.class.getClassLoader(),
            new Class<?>[] { Platform.class }, (self, method, args) -> {
                assert method.getName().equals("schedule") && args[0].equals(0L) && args[1].equals(1L);
                scheduled.add((Runnable) args[2]);
                return scheduled.size() == 1 ? -1 : 42;
            });
        assert !level.queueBlockBreakEffect(scheduler, BlockVector3.ZERO, block, -1);
        for (int x = 6; x > 0; x--) {
            assert level.queueBlockBreakEffect(scheduler, BlockVector3.at(x, 0, 0), block, x);
        }
        assert scheduled.size() == 2 && played.isEmpty();
        var tick = scheduled.getLast();
        tick.run();
        assert played.equals(List.of(1, 2));
        tick.run();
        assert played.equals(List.of(1, 2, 3));
        for (int i = 0; i < 4; i++) tick.run();
        assert played.equals(List.of(1, 2, 3, 4, 5, 6));
        for (int i = 0; i < 99; i++) {
            assert level.queueBlockBreakEffect(scheduler, BlockVector3.ZERO, block, i);
        }
        tick.run();
        assert played.size() == 36;
    }

    private static void traces(Visitor actor) {
        actor.location = new Location(actor.getWorld(), -0.5, 62, 15.5, 0f, 0f);
        var positions = new ArrayList<Integer>();
        var hit = actor.getBlockTrace(7, false, point -> {
            positions.add(point.z());
            return point.z() == 18;
        });
        assert positions.equals(List.of(16, 17, 18));
        assert hit.toVector().equals(Vector3.at(-1, 63, 18));
        assert actor.getBlockTrace(3, false, point -> false) == null;
        assert actor.getBlockTrace(3, true, point -> false).toVector().equals(hit.toVector());
        assert actor.getBlockTraceFace(3, false, point -> false) == null;
        var beyond = actor.getBlockTraceFace(3, true, point -> false);
        assert Float.isNaN(beyond.getYaw()) && Float.isNaN(beyond.getPitch());
        var trace = new TargetBlock(actor, 40, 0.25);
        trace.setStopMask(point -> {
            trace.setStopMask(next -> next.z() == 34);
            return false;
        });
        assert trace.getTargetBlock().getBlockZ() == 34;
        assert trace.getPreviousBlock().getBlockZ() == 33;
        var error = new IllegalStateException();
        trace.setSolidMask(point -> { throw error; });
        try {
            trace.getSolidTargetBlock();
            throw new AssertionError("Solid-mask exception lost");
        } catch (IllegalStateException expected) {
            assert expected == error;
        }
        assert trace.getCurrentBlock().getBlockZ() == 35;
        trace.setSolidMask(point -> true);
        assert trace.getSolidTargetBlock().getBlockZ() == 36;
        System.out.println("RF_ACTOR trace order, continuation, failure and last face OK");
    }
}
