// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.internal.command;

import com.sk89q.worldedit.extension.platform.NoCapablePlatformException;
import com.sk89q.worldedit.util.formatting.text.Component;
import com.sk89q.worldedit.util.formatting.text.TextComponent;
import com.sk89q.worldedit.util.formatting.text.TranslatableComponent;
import dev.rustfabric.worldedit.ArgumentWindows;

@SuppressWarnings("serial")
public class CommandArgParseException extends RuntimeException {
    private final Component richMessage;

    public CommandArgParseException(Component richMessage) {
        this.richMessage = richMessage;
    }

    public Component getRichMessage() {
        return richMessage;
    }

    @Override
    public String getMessage() {
        if (!ArgumentWindows.active()) {
            throw new NoCapablePlatformException("No platform was found supporting CONFIGURATION");
        }
        return english(richMessage);
    }

    // English parser diagnostics only. Preserve the original component for
    // callers that need structured formatting or another translation.
    private static String english(Component message) {
        var result = new StringBuilder();
        if (message instanceof TextComponent literal) {
            result.append(literal.content());
        } else if (message instanceof TranslatableComponent translated) {
            result.append(switch (translated.key()) {
                case "worldedit.command.parse-error.invalid-escape-at-end" -> "Invalid escape at end of input";
                case "worldedit.command.parse-error.invalid-escaped-character" -> "Invalid escaped character: "
                        + (translated.args().isEmpty() ? "{0}" : english(translated.args().getFirst()));
                case "worldedit.command.parse-error.unterminated-quote" -> "Unterminated quote";
                case "worldedit.command.parse-error.expected-whitespace-after-quote" -> "Expected whitespace after quote";
                default -> translated.key();
            });
        }
        for (Component child : message.children()) result.append(english(child));
        return result.toString();
    }
}
