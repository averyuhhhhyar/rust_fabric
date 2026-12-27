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

public abstract class AbstractComponentRenderer<C> implements ComponentRenderer<C> {
    @Override public Component render(Component component, C context) {
        if (component instanceof TextComponent text) return renderText(text, context);
        if (component instanceof TranslatableComponent message) return renderTranslatable(message, context);
        if (component instanceof KeybindComponent value) return renderKeybind(value, context);
        if (component instanceof SelectorComponent value) return renderSelector(value, context);
        if (component instanceof ScoreComponent value) return renderScore(value, context);
        if (component instanceof BlockNbtComponent value) return renderBlockNbt(value, context);
        if (component instanceof EntityNbtComponent value) return renderEntityNbt(value, context);
        if (component instanceof StorageNbtComponent value) return renderStorageNbt(value, context);
        return component;
    }

    protected abstract Component renderKeybind(KeybindComponent value, C context);
    protected abstract Component renderSelector(SelectorComponent value, C context);
    protected abstract Component renderScore(ScoreComponent value, C context);
    protected abstract Component renderBlockNbt(BlockNbtComponent value, C context);
    protected abstract Component renderEntityNbt(EntityNbtComponent value, C context);
    protected abstract Component renderStorageNbt(StorageNbtComponent value, C context);
    protected abstract Component renderText(TextComponent text, C context);
    protected abstract Component renderTranslatable(TranslatableComponent message, C context);
}
