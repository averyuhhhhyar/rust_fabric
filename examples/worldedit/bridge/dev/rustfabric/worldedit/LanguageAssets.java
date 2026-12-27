// SPDX-License-Identifier: GPL-3.0-or-later
package dev.rustfabric.worldedit;

import java.io.IOException;
import java.io.InputStream;
import java.net.JarURLConnection;
import java.net.URISyntaxException;
import java.net.URL;
import java.nio.file.Files;
import java.nio.file.LinkOption;
import java.nio.file.Path;

/** Only a local file or a resource in a local JAR can supply translations. */
public final class LanguageAssets {
    private LanguageAssets() {}

    public static InputStream open(URL location) throws IOException {
        if (!"jar".equals(location.getProtocol())) {
            return Files.newInputStream(local(location), LinkOption.NOFOLLOW_LINKS);
        }
        if (!(location.openConnection() instanceof JarURLConnection jar)) {
            throw new IOException("Expected a JAR resource");
        }
        local(jar.getJarFileURL());
        jar.setUseCaches(false);
        return jar.getInputStream();
    }

    private static Path local(URL location) throws IOException {
        if (!"file".equals(location.getProtocol()) || !location.getHost().isEmpty()) {
            throw new IOException("Expected a local language resource");
        }
        try {
            Path path = LocalPaths.local(Path.of(location.toURI()), "Language resource");
            if (!Files.isRegularFile(path, LinkOption.NOFOLLOW_LINKS)) {
                throw new IOException("Expected a regular language file");
            }
            return path;
        } catch (IllegalArgumentException | URISyntaxException invalid) {
            throw new IOException("Invalid language resource", invalid);
        }
    }
}
