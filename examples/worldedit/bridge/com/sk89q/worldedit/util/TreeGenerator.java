// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.util;

import com.google.common.collect.ImmutableList;
import com.sk89q.worldedit.EditSession;
import com.sk89q.worldedit.MaxChangedBlocksException;
import com.sk89q.worldedit.math.BlockVector3;
import com.sk89q.worldedit.world.generation.WorldEditTreeGeneration;
import com.sk89q.worldedit.world.generation.WorldEditTreeTypes;
import java.util.Collections;
import java.util.HashMap;
import java.util.HashSet;
import java.util.Locale;
import java.util.Map;
import java.util.Set;
import java.util.concurrent.ThreadLocalRandom;

/** Legacy names used by plugin call sites predating the tree registry. */
@Deprecated
public final class TreeGenerator {
    private TreeGenerator() {}

    public static TreeType lookup(String name) { return TreeType.lookup(name); }

    @Deprecated
    public enum TreeType {
        TREE("Oak tree", "oak", "tree", "regular"),
        BIG_TREE("Large oak tree", "largeoak", "bigoak", "big", "bigtree"),
        REDWOOD("Spruce tree", "spruce", "redwood", "sequoia", "sequoioideae"),
        TALL_REDWOOD("Tall spruce tree", "tallspruce", "bigspruce", "tallredwood", "tallsequoia", "tallsequoioideae"),
        MEGA_REDWOOD("Large spruce tree", "largespruce", "megaredwood"),
        RANDOM_REDWOOD("Random spruce tree", "randspruce", "randredwood", "randomredwood", "anyredwood"),
        BIRCH("Birch tree", "birch", "white", "whitebark"),
        TALL_BIRCH("Tall birch tree", "tallbirch"),
        RANDOM_BIRCH("Random birch tree", "randbirch", "randombirch"),
        JUNGLE("Jungle tree", "jungle"),
        SMALL_JUNGLE("Small jungle tree", "smalljungle"),
        SHORT_JUNGLE("Short jungle tree", "shortjungle"),
        RANDOM_JUNGLE("Random jungle tree", "randjungle", "randomjungle"),
        JUNGLE_BUSH("Jungle bush", "junglebush", "jungleshrub"),
        RED_MUSHROOM("Red mushroom", "redmushroom", "redgiantmushroom"),
        BROWN_MUSHROOM("Brown mushroom", "brownmushroom", "browngiantmushroom"),
        CRIMSON_FUNGUS("Crimson fungus", "crimsonfungus", "rednethermushroom"),
        WARPED_FUNGUS("Warped fungus", "warpedfungus", "greennethermushroom"),
        RANDOM_MUSHROOM("Random mushroom", "randmushroom", "randommushroom"),
        SWAMP("Swamp tree", "swamp", "swamptree"),
        ACACIA("Acacia tree", "acacia"),
        DARK_OAK("Dark oak tree", "darkoak"),
        PINE("Pine tree", "pine") {
            @Override public boolean generate(EditSession session, BlockVector3 position)
                    throws MaxChangedBlocksException {
                return WorldEditTreeGeneration.handleWorldEditTrees(session.getWorld(), WorldEditTreeTypes.PINE,
                    session, position);
            }
        },
        CHORUS_PLANT("Chorus plant", "chorusplant"),
        MANGROVE("Mangrove tree", "mangrove"),
        TALL_MANGROVE("Tall mangrove tree", "tall_mangrove"),
        CHERRY("Cherry blossom", "cherry"),
        PALE_OAK("Pale oak tree", "pale_oak"),
        PALE_OAK_CREAKING("Pale oak creaking tree", "pale_oak_creaking"),
        RANDOM("Random tree", "rand", "random");

        private static final Map<String, TreeType> NAMES = new HashMap<>();
        private static final Set<String> PRIMARY = new HashSet<>();
        private static final TreeType[] TYPES = values();
        private final String name;
        public final ImmutableList<String> lookupKeys;

        static {
            for (var tree : TYPES) {
                PRIMARY.add(tree.lookupKeys.getFirst());
                for (var alias : tree.lookupKeys) NAMES.put(alias, tree);
            }
        }

        TreeType(String name, String... aliases) {
            this.name = name;
            lookupKeys = ImmutableList.copyOf(aliases);
        }

        public String getName() { return name; }
        public static Set<String> getAliases() { return Collections.unmodifiableSet(NAMES.keySet()); }
        public static Set<String> getPrimaryAliases() { return Collections.unmodifiableSet(PRIMARY); }
        public static TreeType lookup(String name) { return NAMES.get(name.toLowerCase(Locale.ROOT)); }

        private static TreeType choose(TreeType... choices) {
            return choices[ThreadLocalRandom.current().nextInt(choices.length)];
        }

        public boolean generate(EditSession session, BlockVector3 position) throws MaxChangedBlocksException {
            return switch (this) {
                case RANDOM_REDWOOD -> choose(REDWOOD, TALL_REDWOOD, MEGA_REDWOOD).generate(session, position);
                case RANDOM_BIRCH -> choose(BIRCH, TALL_BIRCH).generate(session, position);
                case RANDOM_JUNGLE -> choose(JUNGLE, SMALL_JUNGLE).generate(session, position);
                case RANDOM_MUSHROOM -> choose(RED_MUSHROOM, BROWN_MUSHROOM, CRIMSON_FUNGUS, WARPED_FUNGUS)
                    .generate(session, position);
                case RANDOM -> TYPES[ThreadLocalRandom.current().nextInt(RANDOM.ordinal())]
                    .generate(session, position);
                case SHORT_JUNGLE -> SMALL_JUNGLE.generate(session, position);
                case CHORUS_PLANT -> session.getWorld().generateTree(this, session, position.subtract(0, 1, 0));
                default -> session.getWorld().generateTree(this, session, position);
            };
        }
    }
}
