// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.function.operation;

/** Callers can request suspension by overriding this method. */
public class RunContext {
    public boolean shouldContinue() { return true; }
}
