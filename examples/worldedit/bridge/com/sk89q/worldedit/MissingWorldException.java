// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit;

import com.sk89q.worldedit.util.formatting.text.TranslatableComponent;

public class MissingWorldException extends WorldEditException {
    private static final long serialVersionUID = 1L;

    public MissingWorldException() {
        super(TranslatableComponent.of("worldedit.error.missing-world"));
    }
}
