// SPDX-License-Identifier: GPL-3.0-or-later
package org.enginehub.linbus.stream;

import java.io.IOException;
import org.enginehub.linbus.tree.LinRootEntry;

/** Deferred root read, owned and closed by the JNBT caller. */
@FunctionalInterface
public interface LinStream {
    LinRootEntry readRoot() throws IOException;
}
