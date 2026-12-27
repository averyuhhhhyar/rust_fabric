// SPDX-License-Identifier: GPL-3.0-or-later
package org.enginehub.linbus.tree;

public final class LinEndTag extends LinTag<Void> {
    private static final LinEndTag END = new LinEndTag();

    private LinEndTag() {
        super(net.minecraft.nbt.EndTag.INSTANCE);
    }

    public static LinEndTag instance() {
        return END;
    }

    @Override
    public LinTagType<LinEndTag> type() {
        return LinTagType.endTag();
    }

    @Override
    public Void value() {
        return null;
    }
}
