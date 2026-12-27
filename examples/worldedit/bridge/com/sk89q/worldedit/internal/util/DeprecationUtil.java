// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.internal.util;

import com.sk89q.worldedit.WorldEdit;
import com.sk89q.worldedit.extension.platform.Capability;
import com.sk89q.worldedit.internal.Constants;
import com.sk89q.worldedit.world.block.BlockCategories;
import com.sk89q.worldedit.world.block.BlockType;
import com.sk89q.worldedit.world.block.BlockTypes;
import java.lang.reflect.Method;
import java.util.StringJoiner;

/** Compatibility checks for delegated calls and version-dependent block data. */
public class DeprecationUtil {
    private DeprecationUtil() {}

    public static void checkDelegatingOverride(Class<?> implementingClass) {
        var frame = StackWalker.getInstance().walk(stack -> stack.skip(1).findFirst())
            .orElseThrow(() -> new AssertionError("No caller found"));
        // The upstream guard resolves the binary name in its own loader.
        Class<?> owner;
        try {
            owner = Class.forName(frame.getClassName());
        } catch (ClassNotFoundException cause) {
            throw new AssertionError("Caller class missing?", cause);
        }
        for (Method method : owner.getDeclaredMethods()) {
            if (!method.getName().equals(frame.getMethodName())) continue;
            var annotation = method.getAnnotation(NonAbstractForCompatibility.class);
            if (annotation == null) continue;
            Method previous;
            try {
                previous = implementingClass.getMethod(annotation.delegateName(), annotation.delegateParams());
            } catch (NoSuchMethodException cause) {
                throw new AssertionError("Missing method referenced by " + NonAbstractForCompatibility.class, cause);
            }
            if (previous.getDeclaringClass().getName().equals(frame.getClassName())) {
                throw new IllegalStateException("Class " + implementingClass.getName()
                    + " must override " + signature(method));
            }
            return;
        }
        throw new IllegalStateException("Failed to find caller method " + frame.getMethodName()
            + " annotated with " + NonAbstractForCompatibility.class);
    }

    @SuppressWarnings("deprecation")
    public static boolean isSign(BlockType type) {
        return type == BlockTypes.SIGN || type == BlockTypes.WALL_SIGN || BlockCategories.SIGNS.contains(type);
    }

    public static String getHeadOwnerKey() {
        int version = WorldEdit.getInstance().getPlatformManager()
            .queryCapability(Capability.GAME_HOOKS).getDataVersion();
        return version >= Constants.DATA_VERSION_MC_1_16 ? "SkullOwner" : "Owner";
    }

    private static String signature(Method method) {
        StringJoiner parameters = new StringJoiner(", ", "(", ")");
        for (Class<?> type : method.getParameterTypes()) parameters.add(type.getSimpleName());
        // Starting with the canonical name preserves the error for local or anonymous owners.
        return new StringBuilder(method.getDeclaringClass().getCanonicalName())
            .append('.').append(method.getName()).append(parameters).toString();
    }
}
