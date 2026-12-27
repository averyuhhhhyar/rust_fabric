// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.internal.cui;

public class SelectionPolygonEvent implements CUIEvent {
    protected final int[] vertices;

    public SelectionPolygonEvent(int... vertices) { this.vertices = vertices; }
    public String getTypeId() { return "poly"; }

    public String[] getParameters() {
        String[] fields = new String[vertices.length];
        for (int i = 0; i < fields.length; i++) fields[i] = Integer.toString(vertices[i]);
        return fields;
    }
}
