// SPDX-License-Identifier: GPL-3.0-or-later
package com.sk89q.worldedit.util.formatting.text.renderer;

import com.sk89q.worldedit.util.formatting.text.BlockNbtComponent;
import com.sk89q.worldedit.util.formatting.text.Component;
import com.sk89q.worldedit.util.formatting.text.EntityNbtComponent;
import com.sk89q.worldedit.util.formatting.text.KeybindComponent;
import com.sk89q.worldedit.util.formatting.text.ScoreComponent;
import com.sk89q.worldedit.util.formatting.text.SelectorComponent;
import com.sk89q.worldedit.util.formatting.text.StorageNbtComponent;
import com.sk89q.worldedit.util.formatting.text.TextComponent;
import com.sk89q.worldedit.util.formatting.text.TranslatableComponent;
import com.sk89q.worldedit.util.formatting.text.event.HoverEvent;
import com.sk89q.worldedit.util.formatting.text.format.Style;
import java.text.MessageFormat;
import java.util.IdentityHashMap;
import java.util.List;
import java.util.Objects;
import java.util.function.BiFunction;

/** Use Adventure to expand the format while preserving legacy WorldEdit event payloads. */
public abstract class TranslatableComponentRenderer<C> extends AbstractComponentRenderer<C> {
    public static <C> TranslatableComponentRenderer<C> from(BiFunction<C, String, MessageFormat> lookup) {
        Objects.requireNonNull(lookup);
        return new TranslatableComponentRenderer<>() {
            @Override protected MessageFormat translation(C context, String key) {
                return lookup.apply(context, key);
            }
        };
    }

    protected abstract MessageFormat translation(C context, String key);

    @Override protected Component renderKeybind(KeybindComponent value, C context) {
        return finish(value, value.children(List.of()), context);
    }

    @Override protected Component renderSelector(SelectorComponent value, C context) {
        return finish(value, value.children(List.of()), context);
    }

    @Override protected Component renderScore(ScoreComponent value, C context) {
        return finish(value, value.children(List.of()), context);
    }

    @Override protected Component renderBlockNbt(BlockNbtComponent value, C context) {
        return finish(value, value.children(List.of()), context);
    }

    @Override protected Component renderEntityNbt(EntityNbtComponent value, C context) {
        return finish(value, value.children(List.of()), context);
    }

    @Override protected Component renderStorageNbt(StorageNbtComponent value, C context) {
        return finish(value, value.children(List.of()), context);
    }

    @Override protected Component renderText(TextComponent text, C context) {
        if (text.children().isEmpty() && text.hoverEvent() == null && text.insertion() == null) return text;
        return finish(text, TextComponent.of(text.content()), context);
    }

    @Override protected Component renderTranslatable(TranslatableComponent message, C context) {
        var format = translation(context, message.key());
        // An unknown key leaves its arguments and hover text for the receiving client.
        if (format == null) return message;
        var expansion = new Expansion(message.args());
        var body = message.asAdventure().children(List.of())
            .style(dev.rustfabric.worldedit.adventure.text.format.Style.empty());
        var translated = (dev.rustfabric.worldedit.adventure.text.TextComponent) expansion.render(body, format);
        // The zero-argument case commits the rendered body directly. For formatted
        // arguments, WorldEdit applies styling before expansion and during finalization.
        var styled = renderedStyle(message, context);
        var result = TextComponent.builder(translated.content()).style(styled);
        if (message.args().isEmpty()) return result.build();
        for (var child : translated.children()) {
            var argument = expansion.arguments.get(child);
            result.append(argument == null ? Component.fromAdventure(child) : render(argument, context));
        }
        return finish(message, result.build(), context);
    }

    private Style renderedStyle(Component original, C context) {
        // WorldEdit renders colors, decorations and events, but strips shift-click insertion text.
        var style = original.style().insertion(null);
        var hover = style.hoverEvent();
        if (hover != null) style = style.hoverEvent(HoverEvent.of(hover.action(), render(hover.value(), context)));
        return style;
    }

    private Component finish(Component original, Component result, C context) {
        var style = renderedStyle(original, context);
        var children = original.children();
        if (children.isEmpty()) return result.style(style);
        var combined = new java.util.ArrayList<>(result.children());
        for (var child : children) combined.add(render(child, context));
        return result.style(style).children(combined);
    }

    // Each invocation has its own argument table, even for nested translations.
    // A literal that happens to have the same content as an argument must stay a literal.
    private static final class Expansion
            extends dev.rustfabric.worldedit.adventure.text.renderer.TranslatableComponentRenderer<MessageFormat> {
        private final IdentityHashMap<dev.rustfabric.worldedit.adventure.text.Component, Component> arguments;

        Expansion(List<Component> args) {
            arguments = new IdentityHashMap<>(args.size());
            for (var arg : args) {
                arguments.put(arg.asAdventure(), arg);
            }
        }

        @Override protected MessageFormat translate(String key, MessageFormat format) { return format; }

        @Override public dev.rustfabric.worldedit.adventure.text.Component render(
                dev.rustfabric.worldedit.adventure.text.Component component, MessageFormat format) {
            if (component == dev.rustfabric.worldedit.adventure.text.Component.empty()
                    && arguments.containsKey(component)) {
                // Adventure omits its empty singleton in child lists. WorldEdit exposes that
                // argument. Preserve the slot by object identity, never by matching user text.
                var slot = dev.rustfabric.worldedit.adventure.text.Component.text("\uFFFC");
                arguments.put(slot, arguments.get(component));
                return slot;
            }
            if (arguments.containsKey(component)) return component;
            return super.render(component, format);
        }
    }
}
