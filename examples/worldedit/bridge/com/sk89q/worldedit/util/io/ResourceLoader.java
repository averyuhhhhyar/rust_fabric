// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.util.io;

import java.io.IOException;
import java.net.URL;
import java.nio.file.Path;

public interface ResourceLoader {
    default URL getResource(Class<?> clazz, String pathName) throws IOException {
        checkPath(pathName);
        String name = clazz.getName();
        return getRootResource(name.substring(0, name.lastIndexOf('.')).replace('.', '/') + "/" + pathName);
    }

    default URL getRootResource(String pathName) throws IOException {
        checkPath(pathName);
        return getClass().getClassLoader().getResource(pathName);
    }

    private static void checkPath(String pathName) {
        if (pathName.startsWith("/")) throw new IllegalArgumentException("pathName must not start with /");
    }

    Path getLocalResource(String pathName);
}
