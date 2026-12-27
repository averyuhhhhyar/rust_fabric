// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.extension.platform;

import com.sk89q.worldedit.internal.cui.CUIEvent;
import java.io.File;

public abstract class AbstractNonPlayerActor implements Actor {
    public boolean canDestroyBedrock() { return true; }
    public boolean isPlayer() { return false; }
    public File openFileOpenDialog(String[] extensions) { return null; }
    public File openFileSaveDialog(String[] extensions) { return null; }
    public void dispatchCUIEvent(CUIEvent event) {}
}
