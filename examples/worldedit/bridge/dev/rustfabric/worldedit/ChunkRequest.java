// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
package dev.rustfabric.worldedit;

import java.nio.charset.StandardCharsets;
import java.nio.file.Path;
import java.security.GeneralSecurityException;
import java.security.MessageDigest;
import java.security.SecureRandom;
import java.util.HexFormat;
import javax.crypto.Mac;
import javax.crypto.spec.SecretKeySpec;

import net.minecraft.core.registries.Registries;
import net.minecraft.resources.ResourceKey;
import net.minecraft.server.MinecraftServer;
import net.minecraft.server.level.ServerLevel;
import net.minecraft.world.level.dimension.DimensionType;
import net.minecraft.world.level.storage.LevelResource;

/** Resolve the server's own storage layout on the owner thread. */
public final class ChunkRequest {
    private ChunkRequest() { }

    public static String startup(MinecraftServer server) {
        if (!server.isSameThread() || !server.levelKeys().isEmpty()) return "";
        return layout(server, null);
    }

    public static String live(ServerLevel level) {
        var server = level.getServer();
        if (!server.isSameThread() || server.getLevel(level.dimension()) != level) return "";
        return layout(server, level);
    }

    private static String layout(MinecraftServer server, ServerLevel current) {
        var root = server.getWorldPath(LevelResource.ROOT).toAbsolutePath().normalize();
        StringBuilder rows = new StringBuilder();
        if (current != null) append(rows, DimensionType.getStorageFolder(current.dimension(), root));
        append(rows, root);
        var stems = server.registryAccess().lookupOrThrow(Registries.LEVEL_STEM);
        for (var id : stems.keySet()) {
            var key = ResourceKey.create(Registries.DIMENSION, id);
            append(rows, DimensionType.getStorageFolder(key, root));
        }
        return rows.toString();
    }

    private static void append(StringBuilder rows, Path path) {
        var text = path.toString();
        if (!path.isAbsolute() || !path.normalize().equals(path)
                || text.indexOf('\n') != -1 || text.indexOf('\r') != -1
                || !Path.of(text).equals(path)) {
            throw new IllegalArgumentException("Invalid world storage path");
        }
        rows.append(text).append('\n');
    }

    /** A one-use, owner-only secret remains in this world until startup. */
    public static String authenticate(String key, String body, String expected) throws GeneralSecurityException {
        var hex = HexFormat.of();
        if (key.isEmpty()) {
            if (!body.isEmpty() || !expected.isEmpty()) throw new IllegalArgumentException();
            byte[] fresh = new byte[32];
            new SecureRandom().nextBytes(fresh);
            return hex.formatHex(fresh);
        }
        if (key.length() != 64 || body.isEmpty()) throw new IllegalArgumentException();
        Mac mac = Mac.getInstance("HmacSHA256");
        mac.init(new SecretKeySpec(hex.parseHex(key), "HmacSHA256"));
        byte[] signed = mac.doFinal(body.getBytes(StandardCharsets.UTF_8));
        if (!expected.isEmpty() && !MessageDigest.isEqual(signed, hex.parseHex(expected))) return "";
        return hex.formatHex(signed);
    }
}
