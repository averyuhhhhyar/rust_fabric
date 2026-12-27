// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.jnbt;

import java.util.List;
import org.enginehub.linbus.tree.LinListTag;
import org.enginehub.linbus.tree.LinTag;

@Deprecated
public final class ListTag<EV, E extends LinTag<EV>> extends Tag<Object, LinListTag<E>> {
    public ListTag(LinListTag<E> tag) {
        super(tag);
    }

    @Override
    public List<? extends Tag<EV, E>> getValue() {
        return linTag.value().stream().map(LinBusConverter::<EV, E>toJnbtTag).toList();
    }
}
