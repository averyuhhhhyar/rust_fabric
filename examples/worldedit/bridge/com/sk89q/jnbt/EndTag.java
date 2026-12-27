// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.jnbt;

import org.enginehub.linbus.tree.LinEndTag;

@Deprecated
public final class EndTag extends Tag<Object, LinEndTag> {
    public EndTag() {
        super(LinEndTag.instance());
    }

    @Override
    public Object getValue() {
        return linTag.value();
    }
}
