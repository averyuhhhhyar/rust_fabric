// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.function.operation;

import com.sk89q.worldedit.WorldEditException;
import com.sk89q.worldedit.internal.util.LogManagerCompat;
import com.sk89q.worldedit.util.formatting.text.Component;
import com.sk89q.worldedit.util.formatting.text.TextComponent;
import java.util.ArrayList;
import java.util.List;
import java.util.Set;
import java.util.concurrent.ConcurrentHashMap;

public interface Operation {
    Operation resume(RunContext run) throws WorldEditException;
    void cancel();

    @Deprecated
    default void addStatusMessages(List<String> messages) {}

    Set<String> warnedDeprecatedClasses = ConcurrentHashMap.newKeySet();

    default Iterable<Component> getStatusMessages() {
        List<String> messages = new ArrayList<>();
        addStatusMessages(messages);
        if (!messages.isEmpty() && warnedDeprecatedClasses.add(getClass().getName())) {
            LogManagerCompat.getLogger().warn(
                "An operation is using the old status message API. This will be removed in WorldEdit 8. Class: {}",
                getClass().getName());
        }
        List<Component> components = new ArrayList<>(messages.size());
        for (String message : messages) components.add(TextComponent.of(message));
        return components;
    }
}
