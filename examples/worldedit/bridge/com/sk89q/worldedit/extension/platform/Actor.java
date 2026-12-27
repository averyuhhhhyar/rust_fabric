// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.extension.platform;

import com.sk89q.worldedit.internal.cui.CUIEvent;
import com.sk89q.worldedit.session.SessionOwner;
import com.sk89q.worldedit.util.Identifiable;
import com.sk89q.worldedit.util.auth.Subject;
import com.sk89q.worldedit.util.formatting.text.Component;
import com.sk89q.worldedit.util.formatting.text.format.TextColor;
import java.io.File;
import java.util.Locale;

/** Live command actor. Retain the detached session key instead of the actor. */
public interface Actor extends Identifiable, SessionOwner, Subject {
    String getName();
    default String getDisplayName() { return getName(); }

    @Deprecated void printRaw(String message);
    @Deprecated void printDebug(String message);
    @Deprecated void print(String message);
    @Deprecated void printError(String message);
    default void printError(Component message) { print(message.color(TextColor.RED)); }
    default void printInfo(Component message) { print(message.color(TextColor.LIGHT_PURPLE)); }
    default void printDebug(Component message) { print(message.color(TextColor.GRAY)); }
    void print(Component message);

    boolean canDestroyBedrock();
    boolean isPlayer();
    File openFileOpenDialog(String[] extensions);
    File openFileSaveDialog(String[] extensions);
    Locale getLocale();
    void dispatchCUIEvent(CUIEvent event);
    default void sendAnnouncements() {}
}
