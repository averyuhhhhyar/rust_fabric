// SPDX-License-Identifier: GPL-3.0-or-later
package org.enginehub.linbus.tree;

@FunctionalInterface
public interface ToLinTag<T extends LinTag<?>> {
    T toLinTag();
}
