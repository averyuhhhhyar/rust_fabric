// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit;

import com.sk89q.worldedit.extension.factory.BlockFactory;
import com.sk89q.worldedit.extension.factory.MaskFactory;
import com.sk89q.worldedit.extension.platform.Actor;
import com.sk89q.worldedit.extension.platform.Locatable;
import com.sk89q.worldedit.extension.platform.PlatformManager;
import com.sk89q.worldedit.session.SessionManager;
import com.sk89q.worldedit.util.eventbus.EventBus;
import com.sk89q.worldedit.world.World;

/** One event bus and platform registry per WorldEdit class loader. */
public final class WorldEdit {
    private static final WorldEdit INSTANCE = new WorldEdit();

    private final EventBus eventBus = new EventBus();
    private final PlatformManager platformManager = new PlatformManager(this);
    private final SessionManager sessions = new SessionManager(this);

    private final BlockFactory blockFactory = new BlockFactory(this);
    private final MaskFactory maskFactory = new MaskFactory(this);

    private WorldEdit() {}

    public static WorldEdit getInstance() { return INSTANCE; }
    public BlockFactory getBlockFactory() { return blockFactory; }
    public MaskFactory getMaskFactory() { return maskFactory; }
    public SessionManager getSessionManager() { return sessions; }
    public EventBus getEventBus() { return eventBus; }
    public PlatformManager getPlatformManager() { return platformManager; }
    public LocalConfiguration getConfiguration() { return platformManager.getConfiguration(); }

    public EditSessionBuilder newEditSessionBuilder() { return new EditSessionBuilder(eventBus); }

    public EditSession newEditSession(World world) {
        return newEditSessionBuilder().world(world).build();
    }

    public <A extends Actor & Locatable> EditSession newEditSession(A actor) {
        return newEditSessionBuilder().locatableActor(actor).build();
    }
}
