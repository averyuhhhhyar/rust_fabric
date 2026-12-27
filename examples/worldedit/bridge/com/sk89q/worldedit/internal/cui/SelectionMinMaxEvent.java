// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.internal.cui;

public class SelectionMinMaxEvent implements CUIEvent {
    protected final int min;
    protected final int max;

    public SelectionMinMaxEvent(int min, int max) {
        this.min = min;
        this.max = max;
    }

    public String getTypeId() { return "mm"; }
    public String[] getParameters() { return new String[] {Integer.toString(min), Integer.toString(max)}; }
}
