// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.fabric;

import com.sk89q.worldedit.coremc.CoreMcAdapter;
import com.sk89q.worldedit.coremc.internal.CoreMcPlatform;
import com.sk89q.worldedit.fabric.internal.FabricWorldEdit;

public final class FabricAdapter extends CoreMcAdapter {
    private static final FabricAdapter INSTANCE = new FabricAdapter();

    private FabricAdapter() {}

    public static FabricAdapter get() { return INSTANCE; }

    @Override
    protected CoreMcPlatform getPlatform() { return FabricWorldEdit.getPlatform(); }
}
