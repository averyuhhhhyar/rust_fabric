// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.jnbt;

import com.sk89q.worldedit.math.Vector3;
import com.sk89q.worldedit.world.storage.InvalidFormatException;
import java.util.List;
import java.util.Map;

@Deprecated
public final class NBTUtils {
    private NBTUtils() {}

    private static final List<String> NAMES = List.of(
        "TAG_End", "TAG_Byte", "TAG_Short", "TAG_Int", "TAG_Long", "TAG_Float", "TAG_Double",
        "TAG_Byte_Array", "TAG_String", "TAG_List", "TAG_Compound", "TAG_Int_Array", "TAG_Long_Array"
    );

    public static String getTypeName(Class<? extends Tag<?, ?>> type) {
        int code = NBTConstants.TYPES.indexOf(type);
        if (code < 0) throw new IllegalArgumentException("Invalid tag class (" + type.getName() + ").");
        return NAMES.get(code);
    }

    public static int getTypeCode(Class<? extends Tag<?, ?>> type) {
        int code = NBTConstants.TYPES.indexOf(type);
        if (code < 0) throw new IllegalArgumentException("Invalid tag class (" + type.getName() + ")");
        return code;
    }

    public static Class<? extends Tag<?, ?>> getTypeClass(int type) {
        return NBTConstants.getClassFromType(type);
    }

    public static Vector3 toVector(ListTag<?, ?> list) {
        return Vector3.at(list.asDouble(0), list.asDouble(1), list.asDouble(2));
    }

    public static <T extends Tag<?, ?>> T getChildTag(
            Map<String, Tag<?, ?>> items, String key, Class<T> expected) throws InvalidFormatException {
        if (!items.containsKey(key)) throw new InvalidFormatException("Missing a \"" + key + "\" tag");
        var found = items.get(key);
        if (!expected.isInstance(found)) {
            throw new InvalidFormatException(key + " tag is not of tag type " + expected.getName());
        }
        return expected.cast(found);
    }
}
