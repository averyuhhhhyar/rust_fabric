package dev.rustfabric.worldedit.replay;

import com.google.gson.JsonParseException;
import com.sk89q.worldedit.math.BlockVector3;
import com.sk89q.worldedit.math.Vector3;
import com.sk89q.worldedit.util.WeightedChoice;
import com.sk89q.worldedit.util.formatting.text.Component;
import com.sk89q.worldedit.util.function.LevenshteinDistance;
import com.sk89q.worldedit.util.gson.GsonUtil;
import com.sk89q.worldedit.world.biome.BiomeData;
import com.sk89q.worldedit.world.biome.BiomeType;
import com.sk89q.worldedit.world.biome.Biomes;
import com.sk89q.worldedit.world.registry.BiomeRegistry;
import java.util.ArrayList;
import java.util.List;
import java.util.regex.Pattern;

/** Stock-compiled registry callbacks and vector decoding without an attached world. */
@SuppressWarnings({"deprecation", "removal"})
public final class AdapterChecks {
    private AdapterChecks() {}

    private static void distance() {
        var metric = new LevenshteinDistance("Blue_Ice", false, LevenshteinDistance.STANDARD_CHARS);
        assert metric.apply("blUe iCe") == 0 && metric.apply(null) == null;
        System.out.println("RF_RESULT separators " + metric.apply("Blue-ices"));
        var ordering = new LevenshteinDistance("Xa", false, Pattern.compile("X"));
        System.out.println("RF_RESULT filtering " + ordering.apply("Xa") + " " + ordering.apply("xa"));
        System.out.println("RF_RESULT units " + LevenshteinDistance.distance("😺X", "\ud83dX")
                + " " + new LevenshteinDistance("a", true).apply("A"));
        try {
            LevenshteinDistance.distance(null, "a");
            throw new AssertionError();
        } catch (IllegalArgumentException expected) {
            System.out.println("RF_RESULT null " + expected.getMessage());
        }
    }

    private static void choices() {
        var scores = new WeightedChoice<Integer>(n -> n, 4.5);
        assert scores.getChoice().isEmpty();
        scores.consider(3);
        var first = scores.getChoice().orElseThrow();
        scores.consider(5);
        scores.consider(4);
        var best = scores.getChoice().orElseThrow();
        System.out.println("RF_RESULT choice " + first.getValue() + " " + first.getScore()
                + " " + best.getValue() + " " + best.getScore());
        var special = new WeightedChoice<Double>(n -> n, 0);
        special.consider(Double.NaN);
        special.consider(0.0);
        System.out.println("RF_RESULT nan " + special.getChoice().orElseThrow().getValue());
    }

    private static void names() {
        var cold = new BiomeType("test:cold");
        var last = new BiomeType("test:last");
        var missing = new BiomeType("test:missing");
        var seen = new ArrayList<String>();
        var registry = new BiomeRegistry() {
            @Override public Component getRichName(BiomeType type) { throw new AssertionError(); }
            @Override public BiomeData getData(BiomeType type) {
                seen.add(type.id());
                if (type == missing) return null;
                return () -> type == cold ? "Cold Ocean" : "cold-ocean";
            }
        };
        var biomes = List.of(cold, last);
        assert Biomes.findBiomeByName(List.of(), "cold", registry) == null;
        assert Biomes.findBiomeByName(biomes, "COLD_ocean", registry) == last;
        System.out.println("RF_RESULT lookup " + seen);
        seen.clear();
        assert Biomes.findBiomeByName(biomes, "bold_ocean", registry) == last;
        assert Biomes.findBiomeByName(biomes, "oldoceans", registry) == null;
        System.out.println("RF_RESULT cutoff " + seen);
        seen.clear();
        try {
            Biomes.findBiomeByName(List.of(last, missing), "cold ocean", registry);
            throw new AssertionError();
        } catch (NullPointerException expected) {
            System.out.println("RF_RESULT missing " + seen);
        }
    }

    private static void vectors() {
        var gson = GsonUtil.createBuilder().create();
        var v = gson.fromJson("[-1.75, 3.5, \"1e2\"]", Vector3.class);
        var b = gson.fromJson("[-1.75, 3.5, \"5\"]", BlockVector3.class);
        System.out.println("RF_RESULT precise " + v.x() + " " + v.y() + " " + v.z());
        System.out.println("RF_RESULT truncated " + b.x() + " " + b.y() + " " + b.z());
        assert gson.fromJson("null", Vector3.class) == null;
        for (Class<?> type : List.of(Vector3.class, BlockVector3.class)) {
            try {
                gson.fromJson("[1, 2]", type);
                throw new AssertionError();
            } catch (JsonParseException expected) {
                System.out.println("RF_RESULT arity " + expected.getMessage());
            }
        }
        System.out.println("RF_RESULT escape " + GsonUtil.stringValue("<&\n\"😺") + " " + GsonUtil.stringValue(null));
    }

    public static void main(String[] args) {
        distance();
        choices();
        names();
        vectors();
    }
}
