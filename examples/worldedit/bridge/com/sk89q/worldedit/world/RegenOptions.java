// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.world;

import java.util.Objects;
import java.util.OptionalLong;

/** Settings for one extent regeneration. A null seed selects the source world's seed. */
public abstract class RegenOptions {
    RegenOptions() {}

    public static Builder builder() { return new Settings(); }
    public abstract OptionalLong getSeed();
    abstract boolean isRegenBiomes();
    public final boolean shouldRegenBiomes() { return isRegenBiomes(); }

    public abstract static class Builder {
        public final Builder seed(Long value) {
            return seed(value == null ? OptionalLong.empty() : OptionalLong.of(value));
        }

        abstract Builder seed(OptionalLong seed);
        public abstract Builder regenBiomes(boolean value);
        public abstract RegenOptions build();
    }

    private static final class Settings extends Builder {
        private OptionalLong seed = OptionalLong.empty();
        private boolean biomes;

        @Override Builder seed(OptionalLong value) {
            seed = Objects.requireNonNull(value);
            return this;
        }

        @Override public Builder regenBiomes(boolean value) {
            biomes = value;
            return this;
        }

        @Override public RegenOptions build() { return new Options(seed, biomes); }
    }

    private static final class Options extends RegenOptions {
        private final OptionalLong seed;
        private final boolean biomes;

        Options(OptionalLong seed, boolean biomes) {
            this.seed = seed;
            this.biomes = biomes;
        }

        @Override public OptionalLong getSeed() { return seed; }
        @Override boolean isRegenBiomes() { return biomes; }

        @Override public boolean equals(Object other) {
            return other instanceof RegenOptions options
                && seed.equals(options.getSeed()) && biomes == options.isRegenBiomes();
        }

        @Override public int hashCode() {
            // Match the generated value type used by existing callers.
            return (1_000_003 ^ seed.hashCode()) * 1_000_003 ^ Boolean.hashCode(biomes);
        }

        @Override public String toString() {
            return "RegenOptions{seed=" + seed + ", regenBiomes=" + biomes + "}";
        }
    }
}
