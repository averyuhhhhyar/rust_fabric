// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.util.gson;

import com.google.gson.JsonDeserializationContext;
import com.google.gson.JsonDeserializer;
import com.google.gson.JsonElement;
import com.google.gson.JsonParseException;
import com.sk89q.worldedit.math.BlockVector3;
import java.lang.reflect.Type;

public class BlockVectorAdapter implements JsonDeserializer<BlockVector3> {
    @Override public BlockVector3 deserialize(JsonElement json, Type type, JsonDeserializationContext context)
            throws JsonParseException {
        var values = GsonUtil.coordinates(json, "BlockVector3");
        return BlockVector3.at(values.get(0).getAsInt(), values.get(1).getAsInt(), values.get(2).getAsInt());
    }
}
