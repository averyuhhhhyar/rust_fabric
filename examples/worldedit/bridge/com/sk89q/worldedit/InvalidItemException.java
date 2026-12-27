// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit;

@Deprecated
public class InvalidItemException extends DisallowedItemException {
    private static final long serialVersionUID = 1L;

    public InvalidItemException(String type, String message) {
        super(type, message);
    }
}
