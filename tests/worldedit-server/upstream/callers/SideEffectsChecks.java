package dev.rustfabric.worldedit.replay;

import com.sk89q.worldedit.util.SideEffect;
import com.sk89q.worldedit.util.SideEffectSet;
import java.util.EnumMap;
import java.util.Map;

public final class SideEffectsChecks {
    private SideEffectsChecks() {}

    public static void main(String[] args) {
        var defaults = new SideEffectSet(Map.of());
        for (var effect : SideEffect.values()) {
            assert defaults.getState(effect) == effect.getDefaultValue();
            assert defaults.getState(effect) == SideEffectSet.defaults().getState(effect);
            System.out.println("RF_RESULT default " + effect.getDisplayName() + " " + effect.getDescription()
                + " " + effect.getDefaultValue().getDisplayName() + " " + effect.isExposed()
                + " " + SideEffectSet.none().getState(effect));
        }
        var effects = SideEffect.values();
        var states = SideEffect.State.values();
        for (int code = 0; code < 6561; code++) {
            int remaining = code;
            var settings = new EnumMap<SideEffect, SideEffect.State>(SideEffect.class);
            for (var effect : effects) {
                settings.put(effect, states[remaining % 3]);
                remaining /= 3;
            }
            var set = new SideEffectSet(settings);
            assert set.doesApplyAny() == (code != 0);
            for (var effect : effects) {
                assert set.getState(effect) == settings.get(effect);
                assert set.shouldApply(effect) == (set.getState(effect) != SideEffect.State.OFF);
                assert set.getSideEffectsToApply().contains(effect) == set.shouldApply(effect);
            }
            var chosen = effects[code % effects.length];
            var copy = set.with(chosen, SideEffect.State.DELAYED);
            assert copy.getState(chosen) == SideEffect.State.DELAYED;
            assert set.getState(chosen) == settings.get(chosen);
        }
        try {
            defaults.getSideEffectsToApply().clear();
            throw new AssertionError("Mutable side effects");
        } catch (UnsupportedOperationException expected) {
            System.out.println("RF_RESULT 6561 immutable configurations");
        }
    }
}
