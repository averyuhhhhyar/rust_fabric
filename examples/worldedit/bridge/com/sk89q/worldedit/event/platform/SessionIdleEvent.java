// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.event.platform;

import com.sk89q.worldedit.event.Event;
import com.sk89q.worldedit.session.SessionKey;

/** The session's detached key remains usable after its connection closes. */
public final class SessionIdleEvent extends Event {
    private final SessionKey key;

    public SessionIdleEvent(SessionKey key) { this.key = key; }
    public SessionKey getKey() { return key; }
}
