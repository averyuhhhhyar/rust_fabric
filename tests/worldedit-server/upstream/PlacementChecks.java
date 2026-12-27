package dev.rustfabric.worldedit.replay;

import com.sk89q.worldedit.IncompleteRegionException;
import com.sk89q.worldedit.LocalConfiguration;
import com.sk89q.worldedit.extension.platform.AbstractNonPlayerActor;
import com.sk89q.worldedit.extension.platform.permission.ActorSelectorLimits;
import com.sk89q.worldedit.math.BlockVector3;
import com.sk89q.worldedit.regions.selector.CuboidRegionSelector;
import com.sk89q.worldedit.session.Placement;
import com.sk89q.worldedit.session.PlacementType;
import com.sk89q.worldedit.session.SessionKey;
import com.sk89q.worldedit.util.formatting.text.Component;
import java.util.Optional;
import java.util.UUID;

/** Exercise selectors, overflow and permission changes outside the upstream Mockito cases. */
public final class PlacementChecks {
    private PlacementChecks() {}

    private record Key(UUID getUniqueId, String getName) implements SessionKey {
        public boolean isActive() { return true; }
        public boolean isPersistent() { return false; }
    }

    private static final class Caller extends AbstractNonPlayerActor {
        public String[] getGroups() { throw new AssertionError(); }
        public void checkPermission(String permission) { throw new AssertionError(permission); }
        public java.util.Locale getLocale() { throw new AssertionError(); }
        @Deprecated public void printRaw(String message) { throw new AssertionError(message); }
        @Deprecated public void printDebug(String message) { throw new AssertionError(message); }
        @Deprecated public void print(String message) { throw new AssertionError(message); }
        @Deprecated public void printError(String message) { throw new AssertionError(message); }
        private final SessionKey key = new Key(new UUID(0, 1), "selector");
        public SessionKey getSessionKey() { return key; }
        public UUID getUniqueId() { return key.getUniqueId(); }
        boolean unrestricted;
        public String getName() { return "selector"; }
        public boolean hasPermission(String permission) {
            if (!permission.equals("worldedit.limit.unrestricted")) throw new AssertionError(permission);
            return unrestricted;
        }
        public void print(Component component) { throw new AssertionError(component); }
    }

    public static void main(String[] args) throws Exception {
        LocalConfiguration config = new LocalConfiguration() {
            public void load() { defaultMaxPolygonalPoints = 35; }
        };
        var actor = new Caller();
        var limits = new ActorSelectorLimits(config, actor);
        config.load();
        if (!limits.getPolygonVertexLimit().equals(Optional.of(20))) throw new AssertionError("cap");
        actor.unrestricted = true;
        if (!limits.getPolygonVertexLimit().equals(Optional.of(35))
            || limits.getPolyhedronVertexLimit().isPresent()) throw new AssertionError("override");
        var selector = new CuboidRegionSelector();
        var first = BlockVector3.at(Integer.MAX_VALUE, -30, 9);
        if (!selector.selectPrimary(first, limits) || selector.selectPrimary(first, limits)) {
            throw new AssertionError("primary");
        }
        var place = new Placement(PlacementType.POS1, BlockVector3.at(1, 2, 3));
        if (!place.getPlacementPosition(selector, actor).equals(BlockVector3.at(Integer.MIN_VALUE, -28, 12))) {
            throw new AssertionError("offset overflow");
        }
        if (place.getInfo() == null || !place.canBeUsedBy(actor)) throw new AssertionError("position");
        try {
            PlacementType.MIN.getPlacementPosition(selector, actor);
            throw new AssertionError("incomplete selector");
        } catch (IncompleteRegionException expected) {
            if (selector.isDefined()) throw new AssertionError("defined");
        }
        selector.selectSecondary(BlockVector3.at(-8, 2, 20), limits);
        if (!PlacementType.MIN.getPlacementPosition(selector, actor).equals(BlockVector3.at(-8, -30, 9))) {
            throw new AssertionError("reversed axis");
        }
        selector.clear();
        if (selector.isDefined() || selector.getVolume() != -1) throw new AssertionError("clear");
        if (PlacementType.PLAYER.canBeUsedBy(actor)) throw new AssertionError("non-player");
        try {
            PlacementType.HERE.getPlacementPosition(selector, actor);
            throw new AssertionError("unresolved HERE");
        } catch (IllegalStateException expected) {
            if (!expected.getMessage().contains("PLAYER or WORLD")) throw expected;
        }
    }
}
