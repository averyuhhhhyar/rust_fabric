// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.coremc.internal;

import com.sk89q.worldedit.util.formatting.WorldEditText;
import com.sk89q.worldedit.util.formatting.text.Component;
import com.sk89q.worldedit.util.formatting.text.serializer.gson.GsonComponentSerializer;
import java.util.Locale;
import java.util.function.Consumer;
import net.minecraft.ChatFormatting;
import net.minecraft.core.HolderLookup;
import net.minecraft.network.chat.MutableComponent;

final class ActorMessages {
    private ActorMessages() {}

    static MutableComponent render(Component message, Locale locale, HolderLookup.Provider registry) {
        var translated = WorldEditText.format(message, locale);
        return ComponentConverter.Serializer.fromJson(GsonComponentSerializer.INSTANCE.serialize(translated), registry);
    }

    static void lines(String message, ChatFormatting color, Consumer<MutableComponent> target) {
        for (String line : message.split("\n")) {
            var text = net.minecraft.network.chat.Component.literal(line);
            target.accept(color == null ? text : text.withStyle(color));
        }
    }
}
