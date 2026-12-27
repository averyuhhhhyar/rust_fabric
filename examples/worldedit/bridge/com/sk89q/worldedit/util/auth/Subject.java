// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.util.auth;

public interface Subject {
    String[] getGroups();
    void checkPermission(String permission) throws AuthorizationException;
    boolean hasPermission(String permission);
}
