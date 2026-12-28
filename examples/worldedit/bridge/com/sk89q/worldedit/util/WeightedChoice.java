// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.util;

import java.util.Objects;
import java.util.Optional;
import java.util.function.Function;

/** Select the most recent candidate at the smallest distance from a target. */
public class WeightedChoice<T> {
    private final Function<T, ? extends Number> score;
    private final double target;
    private T best;
    private double distance;

    public WeightedChoice(Function<T, ? extends Number> score, double target) {
        this.score = Objects.requireNonNull(score);
        this.target = target;
    }

    public void consider(T candidate) {
        Number value = Objects.requireNonNull(score.apply(Objects.requireNonNull(candidate)));
        double delta = Math.abs(target - value.doubleValue());
        if (best == null || delta <= distance) {
            best = candidate;
            distance = delta;
        }
    }

    public Optional<Choice<T>> getChoice() {
        return best == null ? Optional.empty() : Optional.of(new Choice<>(best, distance));
    }

    public static class Choice<T> {
        private final T value;
        private final double score;

        private Choice(T value, double score) {
            this.value = value;
            this.score = score;
        }

        public T getValue() { return value; }
        public double getScore() { return score; }
    }
}
