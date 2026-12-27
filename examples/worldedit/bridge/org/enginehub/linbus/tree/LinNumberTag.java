// SPDX-License-Identifier: GPL-3.0-or-later
package org.enginehub.linbus.tree;

import net.minecraft.nbt.NumericTag;

public abstract class LinNumberTag<T extends Number> extends LinTag<T> {
    LinNumberTag(NumericTag value) {
        super(value);
    }
}
