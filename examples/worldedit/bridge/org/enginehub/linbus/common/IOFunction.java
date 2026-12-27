// SPDX-License-Identifier: GPL-3.0-or-later
package org.enginehub.linbus.common;

import java.io.IOException;

@FunctionalInterface
public interface IOFunction<T, R> {
    R apply(T input) throws IOException;
}
