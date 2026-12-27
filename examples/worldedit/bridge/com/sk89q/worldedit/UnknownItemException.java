// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit;

@Deprecated
public class UnknownItemException extends WorldEditException {
    private static final long serialVersionUID = 1L;
    private final String type;

    public UnknownItemException(String type) {
        this.type = type;
    }

    public String getID() { return type; }
}
