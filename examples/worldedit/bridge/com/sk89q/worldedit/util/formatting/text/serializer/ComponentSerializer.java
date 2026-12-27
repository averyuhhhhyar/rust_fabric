// SPDX-License-Identifier: GPL-3.0-or-later
package com.sk89q.worldedit.util.formatting.text.serializer;

import com.sk89q.worldedit.util.formatting.text.Component;

/** Public codec contract used by WorldEdit callers with an erased representation type. */
public interface ComponentSerializer<I extends Component, O extends Component, R> {
    O deserialize(R value);

    R serialize(I component);
}
