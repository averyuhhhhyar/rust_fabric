// SPDX-License-Identifier: GPL-3.0-or-later
package com.sk89q.worldedit.util.formatting.text;

import com.sk89q.worldedit.util.formatting.text.BlockNbtComponent.Pos;
import com.sk89q.worldedit.util.formatting.text.format.Style;
import com.sk89q.worldedit.util.kyori.Key;
import java.util.List;
import java.util.Objects;

/** WorldEdit retains child identity and unnormalized events alongside each immutable Adventure value. */
final class DynamicComponents {
    private DynamicComponents() {}

    private static <A extends dev.rustfabric.worldedit.adventure.text.ScopedComponent<A>> A styled(
            A body, Style style, List<Component> children) {
        return body.style(style.asAdventure()).children(children.stream().map(Component::asAdventure).toList());
    }

    private interface View<C extends ScopedComponent<C>, A extends dev.rustfabric.worldedit.adventure.text.ScopedComponent<A>>
            extends ScopedComponent<C> {
        @Override A asAdventure();
        C copy(A next, Style style, List<Component> children);

        @Override default C children(List<Component> values) {
            var snapshot = List.copyOf(values);
            var mapped = snapshot.stream().map(Component::asAdventure).toList();
            return copy(asAdventure().children(mapped), style(), snapshot);
        }

        @Override default C style(Style next) {
            if (next.equals(style())) return copy(asAdventure(), style(), children());
            return copy(asAdventure().style(next.asAdventure()), next, children());
        }
    }

    private abstract static class NbtBuilder<C extends NbtComponent<C, B>, B extends NbtComponentBuilder<C, B>>
            extends ComponentBuilderAdapter<C, B> implements NbtComponentBuilder<C, B> {
        String path;
        boolean interpret;
        @Override public B nbtPath(String path) { this.path = Objects.requireNonNull(path); return self(); }
        @Override public B interpret(boolean value) { interpret = value; return self(); }
    }

    record Keybind(dev.rustfabric.worldedit.adventure.text.KeybindComponent asAdventure,
            Style style, List<Component> children)
            implements KeybindComponent, View<KeybindComponent, dev.rustfabric.worldedit.adventure.text.KeybindComponent> {
        @Override public KeybindComponent copy(dev.rustfabric.worldedit.adventure.text.KeybindComponent next,
                Style style, List<Component> children) {
            return next == asAdventure && style == this.style && children == this.children
                ? this : new Keybind(next, style, children);
        }
        @Override public String keybind() { return asAdventure.keybind(); }
        @Override public KeybindComponent keybind(String keybind) {
            return copy(asAdventure.keybind(keybind), style, children);
        }
        @Override public KeybindComponent.Builder toBuilder() {
            return KeybindComponent.builder().keybind(keybind())
                .style(style).append(children);
        }
        @Override public String toString() {
            return "KeybindComponentImpl{keybind=" + keybind()
                + ", children=" + children + ", style=" + style + "}";
        }
    }

    static final class KeybindBuilder extends ComponentBuilderAdapter<KeybindComponent, KeybindComponent.Builder>
            implements KeybindComponent.Builder {
        private String keybind;

        @Override KeybindBuilder self() { return this; }
        @Override public KeybindBuilder keybind(String keybind) {
            this.keybind = Objects.requireNonNull(keybind);
            return this;
        }
        @Override KeybindComponent create(Style style, List<Component> children) {
            if (keybind == null) throw new IllegalStateException("keybind must be set");
            var body = dev.rustfabric.worldedit.adventure.text.Component.keybind(keybind);
            return new Keybind(styled(body, style, children), style, children);
        }
    }

    record Selector(dev.rustfabric.worldedit.adventure.text.SelectorComponent asAdventure,
            Style style, List<Component> children)
            implements SelectorComponent, View<SelectorComponent, dev.rustfabric.worldedit.adventure.text.SelectorComponent> {
        @Override public SelectorComponent copy(dev.rustfabric.worldedit.adventure.text.SelectorComponent next,
                Style style, List<Component> children) {
            return next == asAdventure && style == this.style && children == this.children
                ? this : new Selector(next, style, children);
        }
        @Override public String pattern() { return asAdventure.pattern(); }
        @Override public SelectorComponent pattern(String pattern) {
            return copy(asAdventure.pattern(pattern), style, children);
        }
        @Override public SelectorComponent.Builder toBuilder() {
            return SelectorComponent.builder().pattern(pattern())
                .style(style).append(children);
        }
        @Override public String toString() {
            return "SelectorComponentImpl{pattern=" + pattern()
                + ", children=" + children + ", style=" + style + "}";
        }
    }

    static final class SelectorBuilder extends ComponentBuilderAdapter<SelectorComponent, SelectorComponent.Builder>
            implements SelectorComponent.Builder {
        private String pattern;

        @Override SelectorBuilder self() { return this; }
        @Override public SelectorBuilder pattern(String pattern) {
            this.pattern = Objects.requireNonNull(pattern);
            return this;
        }
        @Override SelectorComponent create(Style style, List<Component> children) {
            if (pattern == null) throw new IllegalStateException("pattern must be set");
            var body = dev.rustfabric.worldedit.adventure.text.Component.selector(pattern);
            return new Selector(styled(body, style, children), style, children);
        }
    }

    @SuppressWarnings("deprecation") // The legacy API retains an optional display value.
    record Score(dev.rustfabric.worldedit.adventure.text.ScoreComponent asAdventure,
            Style style, List<Component> children)
            implements ScoreComponent, View<ScoreComponent, dev.rustfabric.worldedit.adventure.text.ScoreComponent> {
        @Override public ScoreComponent copy(dev.rustfabric.worldedit.adventure.text.ScoreComponent next,
                Style style, List<Component> children) {
            return next == asAdventure && style == this.style && children == this.children
                ? this : new Score(next, style, children);
        }
        @Override public String name() { return asAdventure.name(); }
        @Override public ScoreComponent name(String name) {
            return copy(asAdventure.name(name), style, children);
        }
        @Override public String objective() { return asAdventure.objective(); }
        @Override public ScoreComponent objective(String objective) {
            return copy(asAdventure.objective(objective), style, children);
        }
        @Override public String value() { return asAdventure.value(); }
        @Override public ScoreComponent value(String value) {
            return copy(asAdventure.value(value), style, children);
        }
        @Override public ScoreComponent.Builder toBuilder() {
            return ScoreComponent.builder().name(name()).objective(objective()).value(value())
                .style(style).append(children);
        }
        @Override public String toString() {
            return "ScoreComponentImpl{name=" + name() + ", objective=" + objective() + ", value=" + value()
                + ", children=" + children + ", style=" + style + "}";
        }
    }

    @SuppressWarnings("deprecation")
    static final class ScoreBuilder extends ComponentBuilderAdapter<ScoreComponent, ScoreComponent.Builder>
            implements ScoreComponent.Builder {
        private String name;
        private String objective;
        private String value;

        @Override ScoreBuilder self() { return this; }
        @Override public ScoreBuilder name(String name) {
            this.name = Objects.requireNonNull(name);
            return this;
        }
        @Override public ScoreBuilder objective(String objective) {
            this.objective = Objects.requireNonNull(objective);
            return this;
        }
        @Override public ScoreBuilder value(String value) {
            this.value = value;
            return this;
        }
        @Override ScoreComponent create(Style style, List<Component> children) {
            if (name == null) throw new IllegalStateException("name must be set");
            if (objective == null) throw new IllegalStateException("objective must be set");
            var body = dev.rustfabric.worldedit.adventure.text.Component.score(name, objective, value);
            return new Score(styled(body, style, children), style, children);
        }
    }

    record BlockNbt(dev.rustfabric.worldedit.adventure.text.BlockNBTComponent asAdventure,
            Style style, List<Component> children, Pos pos)
            implements BlockNbtComponent, View<BlockNbtComponent, dev.rustfabric.worldedit.adventure.text.BlockNBTComponent> {
        @Override public BlockNbtComponent copy(dev.rustfabric.worldedit.adventure.text.BlockNBTComponent next,
                Style style, List<Component> children) {
            return next == asAdventure && style == this.style && children == this.children
                ? this : new BlockNbt(next, style, children, pos);
        }
        @Override public String nbtPath() { return asAdventure.nbtPath(); }
        @Override public BlockNbtComponent nbtPath(String nbtPath) {
            return copy(asAdventure.nbtPath(nbtPath), style, children);
        }
        @Override public boolean interpret() { return asAdventure.interpret(); }
        @Override public BlockNbtComponent interpret(boolean interpret) {
            return copy(asAdventure.interpret(interpret), style, children);
        }
        @Override public BlockNbtComponent pos(Pos pos) {
            return new BlockNbt(asAdventure.pos(Positions.convert(pos)), style, children, pos);
        }
        @Override public BlockNbtComponent.Builder toBuilder() {
            return BlockNbtComponent.builder().nbtPath(nbtPath()).interpret(interpret()).pos(pos())
                .style(style).append(children);
        }
        @Override public String toString() {
            return "BlockNbtComponentImpl{nbtPath=" + nbtPath() + ", interpret=" + interpret() + ", pos=" + pos()
                + ", children=" + children + ", style=" + style + "}";
        }
    }

    static final class BlockNbtBuilder extends NbtBuilder<BlockNbtComponent, BlockNbtComponent.Builder>
            implements BlockNbtComponent.Builder {
        private Pos pos;

        @Override BlockNbtBuilder self() { return this; }
        @Override public BlockNbtBuilder pos(Pos pos) {
            this.pos = Objects.requireNonNull(pos);
            return this;
        }
        @Override BlockNbtComponent create(Style style, List<Component> children) {
            if (path == null) throw new IllegalStateException("nbt path must be set");
            if (pos == null) throw new IllegalStateException("pos must be set");
            var body = dev.rustfabric.worldedit.adventure.text.Component.blockNBT(
                path, interpret, Positions.convert(pos));
            return new BlockNbt(styled(body, style, children), style, children, pos);
        }
    }

    record EntityNbt(dev.rustfabric.worldedit.adventure.text.EntityNBTComponent asAdventure,
            Style style, List<Component> children)
            implements EntityNbtComponent, View<EntityNbtComponent, dev.rustfabric.worldedit.adventure.text.EntityNBTComponent> {
        @Override public EntityNbtComponent copy(dev.rustfabric.worldedit.adventure.text.EntityNBTComponent next,
                Style style, List<Component> children) {
            return next == asAdventure && style == this.style && children == this.children
                ? this : new EntityNbt(next, style, children);
        }
        @Override public String nbtPath() { return asAdventure.nbtPath(); }
        @Override public EntityNbtComponent nbtPath(String nbtPath) {
            return copy(asAdventure.nbtPath(nbtPath), style, children);
        }
        @Override public boolean interpret() { return asAdventure.interpret(); }
        @Override public EntityNbtComponent interpret(boolean interpret) {
            return copy(asAdventure.interpret(interpret), style, children);
        }
        @Override public String selector() { return asAdventure.selector(); }
        @Override public EntityNbtComponent selector(String selector) {
            return copy(asAdventure.selector(selector), style, children);
        }
        @Override public EntityNbtComponent.Builder toBuilder() {
            return EntityNbtComponent.builder().nbtPath(nbtPath()).interpret(interpret()).selector(selector())
                .style(style).append(children);
        }
        @Override public String toString() {
            return "EntityNbtComponentImpl{nbtPath=" + nbtPath() + ", interpret=" + interpret() + ", selector=" + selector()
                + ", children=" + children + ", style=" + style + "}";
        }
    }

    static final class EntityNbtBuilder extends NbtBuilder<EntityNbtComponent, EntityNbtComponent.Builder>
            implements EntityNbtComponent.Builder {
        private String selector;

        @Override EntityNbtBuilder self() { return this; }
        @Override public EntityNbtBuilder selector(String selector) {
            this.selector = Objects.requireNonNull(selector);
            return this;
        }
        @Override EntityNbtComponent create(Style style, List<Component> children) {
            if (path == null) throw new IllegalStateException("nbt path must be set");
            if (selector == null) throw new IllegalStateException("selector must be set");
            var body = dev.rustfabric.worldedit.adventure.text.Component.entityNBT(
                path, selector).interpret(interpret);
            return new EntityNbt(styled(body, style, children), style, children);
        }
    }

    record StorageNbt(dev.rustfabric.worldedit.adventure.text.StorageNBTComponent asAdventure,
            Style style, List<Component> children, Key storage)
            implements StorageNbtComponent, View<StorageNbtComponent, dev.rustfabric.worldedit.adventure.text.StorageNBTComponent> {
        @Override public StorageNbtComponent copy(dev.rustfabric.worldedit.adventure.text.StorageNBTComponent next,
                Style style, List<Component> children) {
            return next == asAdventure && style == this.style && children == this.children
                ? this : new StorageNbt(next, style, children, storage);
        }
        @Override public String nbtPath() { return asAdventure.nbtPath(); }
        @Override public StorageNbtComponent nbtPath(String nbtPath) {
            return copy(asAdventure.nbtPath(nbtPath), style, children);
        }
        @Override public boolean interpret() { return asAdventure.interpret(); }
        @Override public StorageNbtComponent interpret(boolean interpret) {
            return copy(asAdventure.interpret(interpret), style, children);
        }
        @Override public StorageNbtComponent storage(Key storage) {
            var key = dev.rustfabric.worldedit.adventure.key.Key.key(storage.namespace(), storage.value());
            return new StorageNbt(asAdventure.storage(key), style, children, storage);
        }
        @Override public StorageNbtComponent.Builder toBuilder() {
            return StorageNbtComponent.builder().nbtPath(nbtPath()).interpret(interpret()).storage(storage())
                .style(style).append(children);
        }
        @Override public String toString() {
            return "StorageNbtComponentImpl{nbtPath=" + nbtPath() + ", interpret=" + interpret() + ", storage=" + storage()
                + ", children=" + children + ", style=" + style + "}";
        }
    }

    static final class StorageNbtBuilder extends NbtBuilder<StorageNbtComponent, StorageNbtComponent.Builder>
            implements StorageNbtComponent.Builder {
        private Key storage;

        @Override StorageNbtBuilder self() { return this; }
        @Override public StorageNbtBuilder storage(Key storage) {
            this.storage = Objects.requireNonNull(storage);
            return this;
        }
        @Override StorageNbtComponent create(Style style, List<Component> children) {
            if (path == null) throw new IllegalStateException("nbt path must be set");
            if (storage == null) throw new IllegalStateException("storage must be set");
            var key = dev.rustfabric.worldedit.adventure.key.Key.key(storage.namespace(), storage.value());
            var body = dev.rustfabric.worldedit.adventure.text.Component.storageNBT(path, interpret, key);
            return new StorageNbt(styled(body, style, children), style, children, storage);
        }
    }
}
