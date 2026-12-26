package dev.rustfabric.worldedit;

import java.io.IOException;
import java.io.UncheckedIOException;
import java.nio.file.Path;
import net.fabricmc.loader.api.entrypoint.PreLaunchEntrypoint;

/** This pre-launch entrypoint is packaged only in the WorldEdit test mod. */
public final class LauncherGuard implements PreLaunchEntrypoint {
    @Override
    public void onPreLaunch() {
        try {
            GameWatch.start(Path.of(System.getProperty("rustfabric.tests.watch")));
        } catch (IOException error) {
            throw new UncheckedIOException(error);
        }
    }
}
