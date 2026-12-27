// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.util.asset;

import java.util.concurrent.Callable;

/** A deferred lookup for the caller's executor. */
public class AssetLoadTask<T> implements Callable<T> {
    private final AssetLoader<T> loader;
    private final String name;

    public AssetLoadTask(AssetLoader<T> loader, String assetName) {
        this.loader = loader;
        name = assetName;
    }

    @Override public T call() {
        return loader.getAsset(name);
    }
}
