package dev.rustfabric.worldedit.replay;

import com.sk89q.worldedit.command.util.CreatureButcher;
import com.sk89q.worldedit.command.util.CreatureButcher.Flags;
import com.sk89q.worldedit.command.util.EntityRemover;
import com.sk89q.worldedit.command.util.EntityRemover.Type;
import com.sk89q.worldedit.entity.Entity;
import com.sk89q.worldedit.entity.metadata.EntityProperties;
import com.sk89q.worldedit.extension.platform.Actor;
import com.sk89q.worldedit.function.EntityFunction;
import java.lang.reflect.InvocationHandler;
import java.lang.reflect.Proxy;
import java.util.ArrayList;
import java.util.List;

/** Replay this plugin's unchanged bytecode on both implementations. */
public final class EntityFilterChecks {
    private static final List<String> TYPES = List.of("isProjectile", "isItem", "isFallingBlock", "isPainting",
        "isItemFrame", "isBoat", "isMinecart", "isTNT", "isExperienceOrb");
    private static final List<String> MOB = List.of("isTamed", "isNPC", "isAnimal", "isGolem", "isAmbient",
        "isTagged", "isArmorStand", "isWaterCreature");
    private final List<String> trace = new ArrayList<>();
    private final List<String> permissions = new ArrayList<>();
    private final CreatureButcher butcher = new CreatureButcher(proxy(Actor.class, (actor, method, args) -> {
        assert method.getName().equals("hasPermission");
        permissions.add((String) args[0]);
        return args[0].equals("allow");
    }));

    private boolean absent;
    private boolean player;
    private boolean living = true;
    private boolean changeOnLookup;
    private int types;
    private int categories;
    private int removals;

    private final EntityProperties properties = proxy(EntityProperties.class, (facet, method, args) -> {
        String name = method.getName();
        trace.add(name);
        if (name.equals("isPlayerDerived")) return player;
        if (name.equals("isLiving")) return living;
        int bit = TYPES.indexOf(name);
        if (bit >= 0) return (types & (1 << bit)) != 0;
        bit = MOB.indexOf(name);
        if (bit < 0) throw new AssertionError(name);
        return (categories & (1 << bit)) != 0;
    });

    private final Entity entity = proxy(Entity.class, (self, method, args) -> switch (method.getName()) {
        case "getFacet" -> {
            assert args[0] == EntityProperties.class;
            if (changeOnLookup) butcher.flags = 0;
            yield absent ? null : properties;
        }
        case "remove" -> {
            removals++;
            yield false; // A matching selection still returns true, independent of remove's result.
        }
        default -> throw new AssertionError(method);
    });

    private static <T> T proxy(Class<T> type, InvocationHandler handler) {
        return type.cast(Proxy.newProxyInstance(type.getClassLoader(), new Class<?>[]{type}, handler));
    }

    private void check(EntityFunction filter, boolean expected) throws Exception {
        int before = removals;
        trace.clear();
        boolean found = filter.apply(entity);
        assert found == expected && removals - before == (expected ? 1 : 0) : trace;
    }

    private void removers() throws Exception {
        String[] aliases = {"all", "projectile projectiles arrow arrows", "item items drop drops",
            "fallingblock fallingblocks fallingsand fallinggravel", "painting paintings art", "itemframe itemframes",
            "boat boats", "minecart minecarts cart carts", "tnt", "xp"};
        var kinds = Type.values();
        assert kinds.length == aliases.length;
        int count = 0;
        for (var kind : kinds) {
            for (String name : aliases[kind.ordinal()].split(" ")) {
                count++;
                assert Type.findByPattern(name) == kind;
                for (var query : kinds) assert query.matches(name) == (kind == query);
                var filter = EntityRemover.fromString(name).createFunction();
                for (int mask = 0; mask < 512; mask++) {
                    types = mask;
                    boolean all = kind == Type.ALL;
                    check(filter, all ? mask != 0 : (mask & (1 << (kind.ordinal() - 1))) != 0);
                    if (all) {
                        int last = mask == 0 ? 9 : Integer.numberOfTrailingZeros(mask) + 1;
                        assert trace.equals(TYPES.subList(0, last)) : trace;
                    } else {
                        assert trace.equals(List.of(TYPES.get(kind.ordinal() - 1))) : trace;
                    }
                }
            }
        }
        System.out.println("RF_RESULT names " + count + " removed " + removals);

        for (String invalid : List.of("", "Items", "item_frame", "frames", "falling", "mobs", "xp\n", "\ud800")) {
            assert Type.findByPattern(invalid) == null;
            try {
                EntityRemover.fromString(invalid);
                throw new AssertionError(invalid);
            } catch (IllegalArgumentException expected) {
                assert expected.getMessage().startsWith("Acceptable types: projectiles");
            }
        }
        try {
            Type.findByPattern(null);
            throw new AssertionError("null name");
        } catch (NullPointerException expected) {
            System.out.println("RF_RESULT invalid aliases rejected");
        }
        absent = true;
        check(EntityRemover.fromString("all").createFunction(), false);
        check(butcher.createFunction(), false);
        assert trace.isEmpty();
        absent = false;
    }

    private void mobs() throws Exception {
        // Keep an actual reference to the owner even when the compiler inlines public constants.
        assert Flags.class.getField("FRIENDLY").getInt(null) == 191;
        butcher.or(Flags.FRIENDLY, false, "unused");
        butcher.or(Flags.ANIMALS | Flags.PETS, true, "allow");
        butcher.or(Flags.PETS, false, "deny");
        butcher.or(Flags.ARMOR_STAND, true);
        assert butcher.flags == (Flags.ANIMALS | Flags.ARMOR_STAND);
        System.out.println("RF_RESULT flags " + butcher.flags + " " + permissions);
        var filter = butcher.createFunction();
        player = true;
        check(filter, false);
        assert trace.equals(List.of("isPlayerDerived"));
        player = false;
        living = false;
        check(filter, false);
        assert trace.equals(List.of("isPlayerDerived", "isLiving"));
        living = true;
        int before = removals;
        for (int flags = 0; flags < 256; flags++) {
            butcher.flags = flags;
            for (int mask = 0; mask < 256; mask++) {
                categories = mask;
                check(filter, (mask & ~flags) == 0);
            }
        }
        System.out.println("RF_RESULT masks " + (removals - before));
        categories = 0;
        butcher.flags = 0;
        check(filter, true);
        System.out.println("RF_RESULT order " + trace);
        categories = Flags.ANIMALS | Flags.PETS | Flags.GOLEMS;
        butcher.flags = Flags.ANIMALS;
        check(filter, false);
        System.out.println("RF_RESULT pet " + trace);
        butcher.flags = -1;
        changeOnLookup = true;
        check(filter, true);
        assert butcher.flags == 0 && trace.equals(List.of("isPlayerDerived", "isLiving"));
        check(filter, false);
        System.out.println("RF_RESULT snapshot " + trace);
    }

    public static void main(String[] args) throws Exception {
        var checks = new EntityFilterChecks();
        checks.removers();
        checks.mobs();
    }
}
