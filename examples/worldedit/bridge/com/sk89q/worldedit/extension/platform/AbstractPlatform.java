// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.extension.platform;

import com.sk89q.worldedit.WorldEdit;
import com.sk89q.worldedit.util.io.ResourceLoader;
import com.sk89q.worldedit.util.io.WorldEditResourceLoader;
import com.sk89q.worldedit.util.io.file.ArchiveUnpacker;
import com.sk89q.worldedit.util.translation.TranslationManager;
import com.sk89q.worldedit.world.DataFixer;
import com.sk89q.worldedit.world.World;
import java.io.IOException;
import java.io.UncheckedIOException;
import java.util.List;

/** Platform defaults for extensions without a game scheduler or a live world. */
public abstract class AbstractPlatform implements Platform {
    private ResourceLoader resources;
    private ArchiveUnpacker archives;
    private TranslationManager translations;

    @Override public synchronized ResourceLoader getResourceLoader() {
        if (resources == null) resources = new WorldEditResourceLoader(WorldEdit.getInstance());
        return resources;
    }

    @Override public synchronized TranslationManager getTranslationManager() {
        if (translations == null) {
            try {
                if (archives == null) {
                    var root = getConfiguration().getWorkingDirectoryPath();
                    archives = new ArchiveUnpacker(root.resolve(".archive-unpack"));
                }
                translations = new TranslationManager(archives, getResourceLoader());
            } catch (IOException failure) {
                throw new UncheckedIOException(failure);
            }
        }
        return translations;
    }

    @Override public int schedule(long delay, long period, Runnable task) { return -1; }
    @Override public List<? extends World> getWorlds() { return List.of(); }
    @Override public DataFixer getDataFixer() { return null; }
    @Override public void reload() { getTranslationManager().reload(); }
    @Override public long getTickCount() { return System.nanoTime() / 50_000_000L; }
}
