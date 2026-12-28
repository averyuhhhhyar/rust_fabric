// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.util.gson;

import com.google.gson.Gson;
import com.google.gson.GsonBuilder;
import com.google.gson.JsonArray;
import com.google.gson.JsonElement;
import com.google.gson.JsonParseException;
import com.sk89q.worldedit.math.BlockVector3;
import com.sk89q.worldedit.math.Vector3;

public final class GsonUtil {
    private static final Gson STRINGS = new Gson();

    private GsonUtil() {}

    public static GsonBuilder createBuilder() {
        return new GsonBuilder()
                .registerTypeAdapter(Vector3.class, new VectorAdapter())
                .registerTypeAdapter(BlockVector3.class, new BlockVectorAdapter());
    }

    public static String stringValue(String value) {
        return STRINGS.toJson(value);
    }

    static JsonArray coordinates(JsonElement json, String type) {
        var values = json.getAsJsonArray();
        if (values.size() != 3) throw new JsonParseException("Expected array of 3 length for " + type);
        return values;
    }
}
