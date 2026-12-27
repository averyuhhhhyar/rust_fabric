// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.function.operation;

import com.sk89q.worldedit.MaxChangedBlocksException;
import com.sk89q.worldedit.WorldEditException;

public final class Operations {
    private Operations() {}

    public static void complete(Operation operation) throws WorldEditException {
        while (operation != null) operation = operation.resume(new RunContext());
    }

    public static void completeLegacy(Operation operation) throws MaxChangedBlocksException {
        try {
            complete(operation);
        } catch (MaxChangedBlocksException limit) {
            throw limit;
        } catch (WorldEditException failure) {
            throw new RuntimeException(failure);
        }
    }

    public static void completeBlindly(Operation operation) {
        try {
            complete(operation);
        } catch (WorldEditException failure) {
            throw new RuntimeException(failure);
        }
    }
}
