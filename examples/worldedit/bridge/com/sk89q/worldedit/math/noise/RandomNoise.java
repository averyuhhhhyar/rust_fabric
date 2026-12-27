// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.math.noise;

import com.sk89q.worldedit.math.Vector2;
import com.sk89q.worldedit.math.Vector3;
import java.util.Random;

/** A caller may supply a seeded Java random stream. */
public class RandomNoise implements NoiseGenerator {
    private final Random stream;

    public RandomNoise() { this(new Random()); }
    public RandomNoise(Random source) { stream = source; }
    @Override public float noise(Vector2 position) { return stream.nextFloat(); }
    @Override public float noise(Vector3 position) { return stream.nextFloat(); }
}
