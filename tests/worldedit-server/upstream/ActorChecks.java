// SPDX-License-Identifier: GPL-3.0-or-later
package dev.rustfabric.worldedit.replay;

import com.sk89q.worldedit.NotABlockException;
import com.sk89q.worldedit.blocks.BaseItemStack;
import com.sk89q.worldedit.entity.BaseEntity;
import com.sk89q.worldedit.extension.platform.AbstractPlayerActor;
import com.sk89q.worldedit.math.BlockVector3;
import com.sk89q.worldedit.math.Vector3;
import com.sk89q.worldedit.session.SessionKey;
import com.sk89q.worldedit.util.Direction;
import com.sk89q.worldedit.util.HandSide;
import com.sk89q.worldedit.util.Location;
import com.sk89q.worldedit.util.auth.AuthorizationException;
import com.sk89q.worldedit.util.formatting.text.Component;
import com.sk89q.worldedit.util.formatting.text.TextComponent;
import com.sk89q.worldedit.util.formatting.text.format.TextColor;
import com.sk89q.worldedit.world.NullWorld;
import com.sk89q.worldedit.world.World;
import com.sk89q.worldedit.world.block.BlockStateHolder;
import com.sk89q.worldedit.world.block.BlockType;
import com.sk89q.worldedit.world.item.ItemType;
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
        public void giveItem(BaseItemStack item) { throw new AssertionError(); }
        public <B extends BlockStateHolder<B>> void sendFakeBlock(BlockVector3 pos, B block) { throw new AssertionError(); }
        public BaseEntity getState() { throw new AssertionError(); }
        public <T> T getFacet(Class<? extends T> type) { throw new AssertionError(); }
    }

    public static void main(String[] args) throws Exception {
        var actor = new Visitor();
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
        if (args.length == 0) facing(actor);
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
}
