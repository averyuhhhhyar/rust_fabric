// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.internal.cui;

public class SelectionShapeEvent implements CUIEvent {
    protected final String shapeName;

    public SelectionShapeEvent(String shapeName) { this.shapeName = shapeName; }
    public String getTypeId() { return "s"; }
    public String[] getParameters() { return new String[] {shapeName}; }
}
