package dev.rustfabric.worldedit.replay;

import com.google.gson.JsonParser;
import com.sk89q.worldedit.WorldEdit;
import com.sk89q.worldedit.WorldEditManifest;
import com.sk89q.worldedit.WorldEditManifest.Kind;
import java.io.InputStreamReader;
import java.nio.charset.StandardCharsets;
import java.nio.file.Path;
import java.util.jar.JarFile;

/** Assert port attribution against the descriptor in the actual product. */
public final class ManifestChecks {
    private ManifestChecks() {}

    public static void main(String[] args) throws Exception {
        var owner = WorldEdit.class.getProtectionDomain().getCodeSource();
        assert owner.equals(WorldEditManifest.class.getProtectionDomain().getCodeSource());
        try (var jar = new JarFile(Path.of(owner.getLocation().toURI()).toFile());
             var reader = new InputStreamReader(jar.getInputStream(jar.getJarEntry("fabric.mod.json")),
                 StandardCharsets.UTF_8)) {
            var metadata = JsonParser.parseReader(reader).getAsJsonObject();
            assert metadata.get("id").getAsString().equals("rustedit");
            assert metadata.getAsJsonObject("breaks").get("worldedit").getAsString().equals("*");
            assert !metadata.has("provides");
            String version = metadata.get("version").getAsString();
            assert version.contains("+rustfabric") : version;
            var manifest = WorldEditManifest.load();
            assert manifest.getWorldEditKind() == Kind.MOD;
            assert manifest.getWorldEditKind().folderName.equals("mods");
            assert version.equals(manifest.getWorldEditVersion());
            assert version.equals(WorldEdit.getVersion());
            assert WorldEdit.getVersion() == WorldEdit.getVersion();
        }
    }
}
