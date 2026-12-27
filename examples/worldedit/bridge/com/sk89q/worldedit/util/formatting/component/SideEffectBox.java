// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
package com.sk89q.worldedit.util.formatting.component;

import com.sk89q.worldedit.WorldEdit;
import com.sk89q.worldedit.util.SideEffect;
import com.sk89q.worldedit.util.SideEffectSet;
import com.sk89q.worldedit.util.concurrency.LazyReference;
import com.sk89q.worldedit.util.formatting.WorldEditText;
import com.sk89q.worldedit.util.formatting.text.Component;
import com.sk89q.worldedit.util.formatting.text.TextComponent;
import com.sk89q.worldedit.util.formatting.text.TranslatableComponent;
import com.sk89q.worldedit.util.formatting.text.event.ClickEvent;
import com.sk89q.worldedit.util.formatting.text.event.HoverEvent;
import com.sk89q.worldedit.util.formatting.text.format.TextColor;
import dev.rustfabric.worldedit.SideEffects;
import java.util.Arrays;
import java.util.List;
import java.util.Locale;

public class SideEffectBox extends PaginationBox {
    private static final LazyReference<List<SideEffect>> EFFECTS = LazyReference.from(SideEffectBox::effects);
    private static final List<SideEffect.State> BUTTONS = List.of(SideEffect.State.OFF, SideEffect.State.ON);
    private final SideEffectSet settings;

    public SideEffectBox(SideEffectSet settings) {
        super("Side Effects");
        this.settings = settings;
    }

    private static List<SideEffect> effects() {
        var visible = WorldEdit.getInstance().getPlatformManager().getSupportedSideEffects()
            .stream().filter(SideEffect::isExposed).toList();
        if (visible.size() < 2) return visible;

        // WorldEdit orders by the US translations even for viewers in other locales.
        // Capture them once, preserving provider overrides and the platform's order for ties.
        var labels = new StringBuilder();
        int[] order = new int[visible.size()];
        for (int i = 0; i < visible.size(); i++) {
            var key = TranslatableComponent.of(visible.get(i).getDisplayName());
            String label = WorldEditText.reduceToText(key, Locale.US);
            labels.append(label);
            order[i] = label.length();
        }
        char[] text = new char[labels.length()];
        labels.getChars(0, labels.length(), text, 0);
        if (!SideEffects.order(text, order)) throw new IllegalStateException("Invalid side effect labels");
        return Arrays.stream(order).mapToObj(visible::get).toList();
    }

    @Override public int getComponentsSize() { return EFFECTS.getValue().size(); }

    @Override public Component getComponent(int number) {
        var effect = EFFECTS.getValue().get(number);
        var active = settings.getState(effect);
        var line = TextComponent.builder().append(TranslatableComponent.of(effect.getDisplayName(), TextColor.YELLOW)
            .hoverEvent(HoverEvent.showText(TranslatableComponent.of(effect.getDescription()))));
        String command = "//perf -h " + effect.name().toLowerCase(Locale.US) + " ";
        for (var choice : BUTTONS) {
            var hint = choice == active
                ? TranslatableComponent.of("worldedit.sideeffect.box.current")
                : TranslatableComponent.of("worldedit.sideeffect.box.change-to",
                    TranslatableComponent.of(choice.getDisplayName()));
            line.append(TextComponent.space()).append(TranslatableComponent.of(choice.getDisplayName(),
                    choice == active ? TextColor.WHITE : TextColor.GRAY)
                .clickEvent(ClickEvent.runCommand(command + choice.name().toLowerCase(Locale.US)))
                .hoverEvent(HoverEvent.showText(hint)));
        }
        return line.build();
    }
}
