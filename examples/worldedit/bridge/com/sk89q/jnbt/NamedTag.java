// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.jnbt;

import java.util.Objects;

@Deprecated
public class NamedTag {
    private final String name;
    private final Tag<?, ?> tag;

    public NamedTag(String name, Tag<?, ?> tag) {
        this.name = Objects.requireNonNull(name);
        this.tag = Objects.requireNonNull(tag);
    }

    public String getName() {
        return name;
    }

    public Tag<?, ?> getTag() {
        return tag;
    }
}
