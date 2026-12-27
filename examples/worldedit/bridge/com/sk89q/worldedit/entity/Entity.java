// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.entity;

import com.sk89q.worldedit.extension.platform.Locatable;
import com.sk89q.worldedit.util.Faceted;

/** An existing entity in an extent, distinct from its detached state. */
public interface Entity extends Faceted, Locatable {
    BaseEntity getState();
    boolean remove();
}
