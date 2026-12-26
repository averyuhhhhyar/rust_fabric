// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.util;

import dev.rustfabric.worldedit.SideEffects;
import java.util.Collections;
import java.util.EnumSet;
import java.util.Map;
import java.util.Set;

/** All state transitions use the same Rust presets and bitmap as the editing commands. */
public final class SideEffectSet {
    private static final SideEffect[] EFFECTS = SideEffect.values();
    private static final SideEffect.State[] STATES = SideEffect.State.values();
    private static final SideEffectSet DEFAULT = new SideEffectSet(SideEffects.preset(false));
    private static final SideEffectSet NONE = new SideEffectSet(SideEffects.preset(true));

    private final int states;
    private final Set<SideEffect> applied;

    public SideEffectSet(Map<SideEffect, SideEffect.State> settings) {
        this(SideEffects.create(encode(settings)));
    }

    private static int encode(Map<SideEffect, SideEffect.State> settings) {
        int bits = 0;
        for (SideEffect effect : EFFECTS) {
            var state = settings.getOrDefault(effect, effect.getDefaultValue());
            bits |= state.ordinal() << (2 * effect.ordinal());
        }
        return bits;
    }

    private SideEffectSet(int snapshot) {
        if (snapshot < 0) throw new IllegalArgumentException("Invalid side effects");
        states = snapshot & 0xffff;
        int mask = snapshot >>> 16;
        var values = EnumSet.noneOf(SideEffect.class);
        for (SideEffect effect : EFFECTS) {
            if ((mask & (1 << effect.ordinal())) != 0) values.add(effect);
        }
        applied = Collections.unmodifiableSet(values);
    }

    public static SideEffectSet defaults() { return DEFAULT; }
    public static SideEffectSet none() { return NONE; }

    public SideEffectSet with(SideEffect effect, SideEffect.State state) {
        return new SideEffectSet(SideEffects.update(states, effect.ordinal(), state.ordinal()));
    }

    public SideEffect.State getState(SideEffect effect) {
        return STATES[(states >>> (2 * effect.ordinal())) & 3];
    }

    public boolean shouldApply(SideEffect effect) {
        return getState(effect) != SideEffect.State.OFF;
    }

    public boolean doesApplyAny() { return !applied.isEmpty(); }
    public Set<SideEffect> getSideEffectsToApply() { return applied; }
}
