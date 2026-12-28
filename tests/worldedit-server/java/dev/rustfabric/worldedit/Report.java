package dev.rustfabric.worldedit;

import com.google.gson.Gson;
import com.google.gson.GsonBuilder;
import java.io.BufferedWriter;
import java.io.IOException;
import java.io.UncheckedIOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import net.fabricmc.loader.api.FabricLoader;
import net.minecraft.server.level.ServerLevel;

final class Report implements AutoCloseable {
    private static final Gson JSON = new GsonBuilder().disableHtmlEscaping().create();
    private final BufferedWriter output;

    Report(ServerLevel level, String host) {
        try {
            output = Files.newBufferedWriter(Path.of("trace.jsonl"));
        } catch (IOException e) {
            throw new UncheckedIOException(e);
        }
        var versions = new LinkedHashMap<String, String>();
        var loader = FabricLoader.getInstance();
        boolean stock = loader.isModLoaded("worldedit");
        if (stock == loader.isModLoaded("rustedit")) {
            throw new IllegalStateException("Expected exactly one of WorldEdit and RustEdit");
        }
        for (String id : List.of("minecraft", "fabricloader", "fabric-api", stock ? "worldedit" : "rustedit")) {
            var mod = loader.getModContainer(id).orElseThrow();
            if (!id.equals(mod.getMetadata().getId())) throw new IllegalStateException("Wrong mod for " + id);
            versions.put(id, mod.getMetadata().getVersion().getFriendlyString());
        }
        append(Map.of("record", "environment", "schema", 1, "versions", versions, "host", host,
            "seed", level.getSeed(), "server", level.getServer().getClass().getName(),
            "java", Runtime.version().toString(), "heapLimit", Runtime.getRuntime().maxMemory()));
    }

    // Gson can emit isolated UTF-16 surrogates in parser errors. Encode only
    // those units as JSON escapes so the UTF-8 writer preserves the exact text.
    private void writeJson(String json) throws IOException {
        int start = 0;
        for (int i = 0; i < json.length();) {
            int point = json.codePointAt(i);
            if (point >= Character.MIN_SURROGATE && point <= Character.MAX_SURROGATE) {
                output.write(json, start, i - start);
                output.write("\\u");
                output.write(Integer.toHexString(point));
                start = i + 1;
            }
            i += Character.charCount(point);
        }
        output.write(json, start, json.length() - start);
    }

    void append(Object row) {
        try {
            writeJson(JSON.toJson(row));
            output.newLine();
            output.flush();
        } catch (IOException e) {
            throw new UncheckedIOException(e);
        }
    }

    @Override
    public void close() {
        try {
            output.close();
        } catch (IOException e) {
            throw new UncheckedIOException(e);
        }
    }
}
