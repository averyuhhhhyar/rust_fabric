// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.extension.factory;

import com.sk89q.worldedit.WorldEdit;
import com.sk89q.worldedit.blocks.BaseItem;
import com.sk89q.worldedit.extension.factory.parser.DefaultItemParser;
import com.sk89q.worldedit.internal.registry.AbstractFactory;

public class ItemFactory extends AbstractFactory<BaseItem> {
    public ItemFactory(WorldEdit worldEdit) {
        super(worldEdit, new DefaultItemParser(worldEdit));
    }
}
