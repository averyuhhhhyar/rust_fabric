// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.world;

@SuppressWarnings("serial")
public class DataException extends Exception {
    public DataException(String message) {
        super(message);
    }

    public DataException() {}
}
