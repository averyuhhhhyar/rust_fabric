// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.util.gson;

import com.google.gson.JsonDeserializationContext;
import com.google.gson.JsonDeserializer;
import com.google.gson.JsonElement;
import com.google.gson.JsonParseException;
import com.sk89q.worldedit.math.Vector3;
import java.lang.reflect.Type;

public class VectorAdapter implements JsonDeserializer<Vector3> {
    @Override public Vector3 deserialize(JsonElement json, Type type, JsonDeserializationContext context)
            throws JsonParseException {
        var values = GsonUtil.coordinates(json, "Vector3");
        return Vector3.at(values.get(0).getAsDouble(), values.get(1).getAsDouble(), values.get(2).getAsDouble());
    }
}
