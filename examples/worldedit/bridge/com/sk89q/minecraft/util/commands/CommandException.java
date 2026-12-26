// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.minecraft.util.commands;

import java.util.ArrayList;
import java.util.List;
import java.util.Objects;

@Deprecated
@SuppressWarnings("serial")
public class CommandException extends Exception {

    private final List<String> commandStack = new ArrayList<>();

    public CommandException() {
        super();
    }

    public CommandException(String message) {
        super(message);
    }

    public CommandException(String message, Throwable t) {
        super(message, t);
    }

    public CommandException(Throwable t) {
        super(t);
    }

    public void prependStack(String name) {
        commandStack.add(name);
    }

    /**
     * Gets the command that was called, which will include the sub-command
     * (i.e. "/br sphere").
     *
     * @param prefix the command shebang character (such as "/") -- may be empty
     * @param spacedSuffix a suffix to put at the end (optional) -- may be null
     * @return the command that was used
     */
    public String getCommandUsed(String prefix, String spacedSuffix) {
        var builder = new StringBuilder(Objects.requireNonNull(prefix));
        for (int i = commandStack.size() - 1; i >= 0; i--) {
            if (i < commandStack.size() - 1) builder.append(' ');
            builder.append(commandStack.get(i));
        }
        if (spacedSuffix != null) {
            if (!builder.isEmpty()) builder.append(' ');
            builder.append(spacedSuffix);
        }
        return builder.toString().trim();
    }
}
