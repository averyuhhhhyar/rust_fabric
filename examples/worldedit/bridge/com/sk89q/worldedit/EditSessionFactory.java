// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit;

import com.sk89q.worldedit.extension.platform.Actor;
import com.sk89q.worldedit.extent.inventory.BlockBag;
import com.sk89q.worldedit.world.World;

/** @deprecated Prefer {@link WorldEdit#newEditSessionBuilder()}. */
@Deprecated
public class EditSessionFactory {
    private final WorldEdit owner;

    /** For legacy subclasses. Only the factory returned by WorldEdit has a session provider. */
    public EditSessionFactory() {
        this(null);
    }

    private EditSessionFactory(WorldEdit owner) {
        this.owner = owner;
    }

    public EditSession getEditSession(World world, int maxBlocks) {
        return create(world, maxBlocks, null, null);
    }

    public EditSession getEditSession(World world, int maxBlocks, Actor actor) {
        return create(world, maxBlocks, null, actor);
    }

    public EditSession getEditSession(World world, int maxBlocks, BlockBag blockBag) {
        return create(world, maxBlocks, blockBag, null);
    }

    public EditSession getEditSession(World world, int maxBlocks, BlockBag blockBag, Actor actor) {
        return create(world, maxBlocks, blockBag, actor);
    }

    private EditSession create(World world, int limit, BlockBag bag, Actor actor) {
        // A legacy subclass may override just one overload. Calls to the others
        // must retain the base factory's error instead of invoking the override.
        if (owner == null) throw new RuntimeException("Method needs to be implemented");
        return owner.newEditSessionBuilder().world(world).maxBlocks(limit).blockBag(bag).actor(actor).build();
    }

    static final class EditSessionFactoryImpl extends EditSessionFactory {
        EditSessionFactoryImpl(WorldEdit owner) {
            super(owner);
        }
    }
}
