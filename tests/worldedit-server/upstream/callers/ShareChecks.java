// SPDX-License-Identifier: GPL-3.0-or-later
package dev.rustfabric.worldedit.replay;

import com.sk89q.worldedit.extension.platform.Actor;
import com.sk89q.worldedit.extent.clipboard.io.BuiltInClipboardFormat;
import com.sk89q.worldedit.extent.clipboard.io.ClipboardFormat;
import com.sk89q.worldedit.extent.clipboard.io.share.BuiltInClipboardShareDestinations;
import com.sk89q.worldedit.extent.clipboard.io.share.ClipboardShareDestination;
import com.sk89q.worldedit.extent.clipboard.io.share.ClipboardShareDestinations;
import com.sk89q.worldedit.extent.clipboard.io.share.ClipboardShareMetadata;
import com.sk89q.worldedit.extent.clipboard.io.share.ShareOutputProvider;
import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.util.HexFormat;
import java.util.Set;
import java.util.TreeSet;
import java.util.function.Consumer;

public final class ShareChecks {
    private ShareChecks() {}

    private static final class Memory implements ClipboardShareDestination {
        private final boolean available;
        private String result;

        Memory(boolean available) { this.available = available; }

        @Override public String getName() { return "Memory"; }
        @Override public Set<String> getAliases() { return Set.of("MEM", "ehpaste"); }
        @Override public ClipboardFormat getDefaultFormat() { return BuiltInClipboardFormat.SPONGE_V3_SCHEMATIC; }
        @Override public boolean supportsFormat(ClipboardFormat format) {
            return available && format == getDefaultFormat();
        }

        @Override public Consumer<Actor> share(ClipboardShareMetadata metadata, ShareOutputProvider serializer)
                throws IOException, com.sk89q.worldedit.WorldEditException {
            var bytes = new ByteArrayOutputStream();
            serializer.writeTo(bytes);
            byte[] saved = bytes.toByteArray();
            return actor -> result = metadata.name() + "/" + metadata.author() + "." +
                    metadata.format().getPrimaryFileExtension() + "=" + HexFormat.of().formatHex(saved);
        }
    }

    public static void main(String[] args) throws Exception {
        var live = ClipboardShareDestinations.getAll();
        var builtin = BuiltInClipboardShareDestinations.ENGINEHUB_PASTEBIN;
        var destination = ClipboardShareDestinations.findByAlias("  ehPASTE ");
        assert destination == builtin && live.size() == 1;
        assert ClipboardShareDestinations.findByAlias("ENGINEHUB_PASTE") == destination;
        System.out.println("RF_RESULT share-names " + destination.getName() + " " + new TreeSet<>(destination.getAliases()));
        System.out.println("RF_RESULT share-default " + destination.getDefaultFormat().getName() + " "
                + destination.supportsFormat(BuiltInClipboardFormat.SPONGE_V3_SCHEMATIC));
        try {
            ClipboardShareDestinations.registerClipboardShareDestination(new Memory(false));
            throw new AssertionError("missing format check");
        } catch (IllegalStateException expected) {
            assert live.size() == 1 && ClipboardShareDestinations.findByAlias("mem") == null;
            System.out.println("RF_RESULT share-invalid " + expected.getMessage());
        }
        var local = new Memory(true);
        ClipboardShareDestinations.registerClipboardShareDestination(local);
        assert ClipboardShareDestinations.findByAlias("ehpaste") == destination;
        var registered = ClipboardShareDestinations.findByAlias(" mem ");
        assert registered == local;
        System.out.println("RF_RESULT share-services " + live.stream().map(ClipboardShareDestination::getName).toList());
        try {
            live.clear();
            throw new AssertionError("writable registry");
        } catch (UnsupportedOperationException expected) {
            System.out.println("RF_RESULT share-live " + live.size());
        }
        var format = registered.getDefaultFormat();
        var metadata = new ClipboardShareMetadata(format, "sample", "owner");
        assert metadata.equals(new ClipboardShareMetadata(format, "sample", "owner"));
        var done = registered.share(metadata, stream -> stream.write(new byte[]{0, 1, (byte) 255}));
        assert local.result == null;
        done.accept(null);
        System.out.println("RF_RESULT share-local " + local.result);
        var failure = new IOException("cancel");
        try {
            registered.share(metadata, stream -> { throw failure; });
            throw new AssertionError("missing exception");
        } catch (IOException expected) {
            System.out.println("RF_RESULT share-io " + (expected == failure));
        }
    }
}
