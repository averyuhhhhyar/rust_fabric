// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit;

/** Mutable limits supplied by a WorldEdit platform to selectors and expression callers. */
public abstract class LocalConfiguration {
    public java.util.Set<String> disallowedBlocks = new java.util.HashSet<>();
    public String defaultLocaleName = "default";
    public java.util.Locale defaultLocale = java.util.Locale.getDefault();

    public void setDefaultLocaleName(String name) {
        defaultLocaleName = name;
        defaultLocale = name.equals("default") ? java.util.Locale.getDefault()
            : java.util.Locale.forLanguageTag(name.replace('_', '-'));
    }
    public int defaultChangeLimit = -1;
    public int maxChangeLimit = -1;
    public int defaultVerticalHeight = 256;
    public int defaultMaxPolygonalPoints = -1;
    public int maxPolygonalPoints = 20;
    public int defaultMaxPolyhedronPoints = -1;
    public int maxPolyhedronPoints = 20;
    public int calculationTimeout = 100;
    public int maxCalculationTimeout = 300;

    public abstract void load();
}
