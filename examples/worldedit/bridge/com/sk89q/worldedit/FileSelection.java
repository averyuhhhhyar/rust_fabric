// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit;

import com.sk89q.worldedit.extension.platform.Actor;
import com.sk89q.worldedit.util.formatting.text.TranslatableComponent;
import com.sk89q.worldedit.util.io.file.FileSelectionAbortedException;
import com.sk89q.worldedit.util.io.file.FilenameException;
import com.sk89q.worldedit.util.io.file.FilenameResolutionException;
import com.sk89q.worldedit.util.io.file.InvalidFilenameException;
import dev.rustfabric.worldedit.FileNames;
import dev.rustfabric.worldedit.LocalPaths;
import java.io.File;
import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.InvalidPathException;
import java.nio.file.LinkOption;
import java.nio.file.NoSuchFileException;
import java.nio.file.Path;
import java.nio.file.attribute.BasicFileAttributes;
import java.util.Objects;

/**
 * Select a local name without opening or creating anything. A File is not a
 * capability. Callers must control the directory until the file is opened.
 * Schematic commands use their own directory handle for actual I/O.
 */
final class FileSelection {
    private FileSelection() {}

    static File select(WorldEdit api, Actor actor, File dir, String name, String defaultExt,
                       String[] extensions, boolean save) throws FilenameException {
        if (extensions != null && extensions.length == 1 && extensions[0] == null) extensions = null;
        if (name.equals("#") && actor != null) {
            File selected = save ? actor.openFileSaveDialog(extensions) : actor.openFileOpenDialog(extensions);
            if (selected == null) {
                throw new FileSelectionAbortedException(TranslatableComponent.of("worldedit.error.no-file-selected"));
            }
            return checked(api, dir, name, selected);
        }

        if (extensions == null) Objects.requireNonNull(defaultExt);
        char[] raw = name.toCharArray();
        int alternatives = save || extensions == null ? 0 : extensions.length;
        for (int index = 0; index <= alternatives; index++) {
            String ext = index == 0 ? defaultExt : extensions[index - 1];
            int mode = FileNames.candidate(raw, ext == null ? new char[0] : ext.toCharArray(), ext != null);
            if (mode < 0) throw outside(name);
            if (mode == 0) continue;
            File result = checked(api, dir, name, new File(dir, mode == 2 ? name + "." + ext : name));
            if (index == alternatives || result.exists()) return result;
        }
        throw new InvalidFilenameException(name,
            TranslatableComponent.of("worldedit.error.invalid-filename.invalid-characters"));
    }

    private static FilenameResolutionException outside(String name) {
        return new FilenameResolutionException(name,
            TranslatableComponent.of("worldedit.error.file-resolution.outside-root"));
    }

    private static File checked(WorldEdit api, File dir, String name, File selected)
            throws FilenameResolutionException {
        try {
            Path root = dir.toPath().toAbsolutePath().normalize();
            Path path = selected.toPath().toAbsolutePath().normalize();
            if (!path.startsWith(root)) throw outside(name);
            if (api.getConfiguration().allowSymlinks) {
                checkLinks(root, path, name);
            } else {
                LocalPaths.local(path, "WorldEdit");
            }
            return path.toFile();
        } catch (InvalidPathException | IOException failure) {
            throw new FilenameResolutionException(name,
                TranslatableComponent.of("worldedit.error.file-resolution.resolve-failed"));
        } catch (IllegalArgumentException link) {
            throw outside(name);
        }
    }

    // Opting into links allows aliases within the selected directory. Check
    // the leaf too, and reject dangling links instead of treating them as new files.
    private static void checkLinks(Path root, Path path, String name) throws IOException, FilenameResolutionException {
        Path current = root;
        for (Path part : root.relativize(path)) {
            current = current.resolve(part);
            BasicFileAttributes attrs;
            try {
                attrs = Files.readAttributes(current, BasicFileAttributes.class, LinkOption.NOFOLLOW_LINKS);
            } catch (NoSuchFileException missing) {
                break;
            }
            if (attrs.isSymbolicLink() && !current.toRealPath().startsWith(root.toRealPath())) {
                throw outside(name);
            }
        }
    }
}
