// SPDX-License-Identifier: GPL-3.0-or-later
package dev.rustfabric.worldedit.replay;

import com.sk89q.worldedit.extent.clipboard.io.share.ClipboardShareDestinations;
import com.sk89q.worldedit.extent.clipboard.io.share.ClipboardShareMetadata;

/** Candidate only. Never invoke an external sharing service in an upstream control. */
public final class ShareBoundaryChecks {
    private ShareBoundaryChecks() {}

    public static void main(String[] args) throws Exception {
        var service = ClipboardShareDestinations.findByAlias("ehpaste");
        var metadata = new ClipboardShareMetadata(service.getDefaultFormat(), "local", "owner");
        try {
            service.share(metadata, stream -> { throw new AssertionError("Unexpected serialization"); });
            throw new AssertionError("Unexpected sharing result");
        } catch (UnsupportedOperationException expected) {
            assert "Schematic sharing is disabled.".equals(expected.getMessage());
        }
    }
}
