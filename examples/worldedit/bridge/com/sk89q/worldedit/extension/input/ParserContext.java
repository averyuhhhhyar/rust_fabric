// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.extension.input;

import com.sk89q.worldedit.LocalSession;
import com.sk89q.worldedit.extension.platform.Actor;
import com.sk89q.worldedit.extent.Extent;
import com.sk89q.worldedit.util.formatting.text.TranslatableComponent;
import com.sk89q.worldedit.world.World;

/** Live references and parse flags for one parser or completion request. */
public class ParserContext {
    private Extent extent;
    private World world;
    private Actor actor;
    private LocalSession session;
    private boolean restricted = true;
    private boolean tryLegacy = true;
    private boolean preferWildcard;

    public ParserContext() {}

    public ParserContext(ParserContext source) {
        extent = source.extent;
        world = source.world;
        actor = source.actor;
        session = source.session;
        restricted = source.restricted;
        tryLegacy = source.tryLegacy;
        preferWildcard = source.preferWildcard;
    }

    public Extent getExtent() { return extent; }
    public void setExtent(Extent value) { extent = value; }
    public World getWorld() { return world; }
    public void setWorld(World value) {
        world = value;
        setExtent(value);
    }
    public LocalSession getSession() { return session; }
    public void setSession(LocalSession value) { session = value; }
    public Actor getActor() { return actor; }
    public void setActor(Actor value) { actor = value; }
    public boolean isRestricted() { return restricted; }
    public void setRestricted(boolean value) { restricted = value; }
    public boolean isTryingLegacy() { return tryLegacy; }
    public void setTryLegacy(boolean value) { tryLegacy = value; }
    public boolean isPreferringWildcard() { return preferWildcard; }
    public void setPreferringWildcard(boolean value) { preferWildcard = value; }


    private static <T> T require(T value, String name) throws InputParseException {
        if (value == null) {
            throw new InputParseException(TranslatableComponent.of("worldedit.error.missing-" + name));
        }
        return value;
    }

    public Extent requireExtent() throws InputParseException { return require(getExtent(), "extent"); }
    public World requireWorld() throws InputParseException { return require(getWorld(), "world"); }
    public LocalSession requireSession() throws InputParseException { return require(getSession(), "session"); }
    public Actor requireActor() throws InputParseException { return require(getActor(), "actor"); }
}
