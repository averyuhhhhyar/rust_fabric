// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.util.auth;

/** Live permission lookup used by the selector and session limits. */
public interface Subject {
    boolean hasPermission(String permission);
}
