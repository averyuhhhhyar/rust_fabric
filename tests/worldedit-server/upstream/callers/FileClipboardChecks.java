// SPDX-License-Identifier: GPL-3.0-or-later
package dev.rustfabric.worldedit.replay;

import com.sk89q.jnbt.NBTInputStream;
import com.sk89q.jnbt.NBTOutputStream;
import com.sk89q.worldedit.LocalConfiguration;
import com.sk89q.worldedit.WorldEdit;
import com.sk89q.worldedit.event.platform.PlatformsRegisteredEvent;
import com.sk89q.worldedit.extension.platform.Capability;
import com.sk89q.worldedit.extension.platform.Platform;
import com.sk89q.worldedit.extension.platform.Preference;
import com.sk89q.worldedit.extent.clipboard.BlockArrayClipboard;
import com.sk89q.worldedit.extent.clipboard.Clipboard;
import com.sk89q.worldedit.extent.clipboard.io.BuiltInClipboardFormat;
import com.sk89q.worldedit.extent.clipboard.io.ClipboardFormat;
import com.sk89q.worldedit.extent.clipboard.io.ClipboardFormats;
import com.sk89q.worldedit.extent.clipboard.io.ClipboardReader;
import com.sk89q.worldedit.extent.clipboard.io.ClipboardWriter;
import com.sk89q.worldedit.extent.clipboard.io.SchematicLoadException;
import com.sk89q.worldedit.extent.clipboard.io.SpongeSchematicReader;
import com.sk89q.worldedit.extent.clipboard.io.SpongeSchematicWriter;
import com.sk89q.worldedit.math.BlockVector3;
import com.sk89q.worldedit.regions.CuboidRegion;
import com.sk89q.worldedit.util.concurrency.LazyReference;
import com.sk89q.worldedit.util.formatting.text.TextComponent;
import com.sk89q.worldedit.util.io.ResourceLoader;
import com.sk89q.worldedit.world.DataFixer;
import com.sk89q.worldedit.world.biome.BiomeType;
import com.sk89q.worldedit.world.block.BlockType;
import com.sk89q.worldedit.world.registry.BundledRegistries;
import java.io.ByteArrayInputStream;
import java.io.ByteArrayOutputStream;
import java.io.DataOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.lang.reflect.Proxy;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.TreeSet;
import java.util.zip.GZIPOutputStream;
import org.enginehub.linbus.tree.LinCompoundTag;

@SuppressWarnings("deprecation")
public final class FileClipboardChecks {
    private static final BlockVector3 MIN = BlockVector3.at(-5, 2, 7);
    private static final BlockVector3 MAX = MIN.add(1, 1, 1);
    private static final BlockVector3 ORIGIN = MIN.add(-1, 1, 3);
    private static final BuiltInClipboardFormat SECOND = BuiltInClipboardFormat.SPONGE_V2_SCHEMATIC;

    private static void record(String name, Object result) {
        System.out.println("RF_RESULT " + name + " " + result);
    }

    private static final class Source extends ByteArrayInputStream {
        int closed;
        Source(byte[] bytes) { super(bytes); }
        @Override public void close() { closed++; }
    }

    private static final class Sink extends ByteArrayOutputStream {
        int closed;
        @Override public void close() { closed++; }
    }

    private static void registry() {
        assert BuiltInClipboardFormat.SPONGE_SCHEMATIC == SECOND;
        assert ClipboardFormats.findByAlias(" SPonGE.3 ") == BuiltInClipboardFormat.SPONGE_V3_SCHEMATIC;
        var formats = ClipboardFormats.getAll();
        record("aliases", formats.stream().map(f -> f.getName() + new TreeSet<>(f.getAliases())).toList());
        var extensions = ClipboardFormats.getFileExtensionMap();
        record("extension", new TreeSet<>(List.of(ClipboardFormats.getFileExtensionArray())) + ":" + extensions.size());
        try {
            extensions.clear();
            throw new AssertionError("mutable extensions");
        } catch (UnsupportedOperationException expected) {}
        var plugin = new ClipboardFormat() {
            @Override public String getName() { return "local"; }
            @Override public Set<String> getAliases() { return Set.of("local", "SPONGE.2"); }
            @Override public Set<String> getFileExtensions() { return Set.of("LOC"); }
            @Override public String getPrimaryFileExtension() { return "LOC"; }
            @Override public ClipboardReader getReader(InputStream input) { throw new AssertionError(); }
            @Override public ClipboardWriter getWriter(OutputStream output) { throw new AssertionError(); }
        };
        ClipboardFormats.registerClipboardFormat(plugin);
        assert ClipboardFormats.findByAlias("sponge.2") == SECOND;
        assert ClipboardFormats.findByAlias(" LOCAL ") == plugin;
        record("registration", formats.size() + ":" + extensions.containsEntry("loc", plugin));
        var label = TextComponent.of("bad version");
        var error = new SchematicLoadException(label);
        assert error.getRichMessage() == label;
        record("error", error.getMessage());
    }

    private static Clipboard sample() {
        var copy = new BlockArrayClipboard(new CuboidRegion(MIN, MAX));
        copy.setOrigin(ORIGIN);
        for (var p : copy.getRegion()) {
            var key = p.x() == MIN.x() || p.y() == MIN.y() ? "minecraft:stone" : "minecraft:dirt";
            copy.setBlock(p, BlockType.REGISTRY.get(key).getDefaultState());
            copy.setBiome(p, BiomeType.REGISTRY.get(p.y() == MIN.y() ? "minecraft:plains" : "minecraft:ocean"));
        }
        var tag = LinCompoundTag.builder().putString("id", "minecraft:chest").putString("marker", "box").build();
        copy.setBlock(MIN, BlockType.REGISTRY.get("minecraft:stone").getDefaultState().toBaseBlock(LazyReference.computed(tag)));
        return copy;
    }

    private static void roundtrip(Clipboard input, BuiltInClipboardFormat format, String name) throws Exception {
        var sink = new Sink();
        try (var writer = format.getWriter(sink)) {
            writer.write(input);
        }
        var source = new Source(sink.toByteArray());
        Clipboard copy;
        try (var reader = format.getReader(source)) {
            copy = reader.read();
        }
        assert copy.getMinimumPoint().equals(MIN) && copy.getMaximumPoint().equals(MAX) && copy.getOrigin().equals(ORIGIN);
        for (var p : input.getRegion()) {
            assert input.getBlock(p).equals(copy.getBlock(p));
            var from = format == SECOND ? p.withY(MIN.y()) : p;
            assert input.getBiome(from).equals(copy.getBiome(p));
        }
        record(name + "-cells", copy.getOrigin() + " " + copy.getBiome(MAX).id() + " " + copy.getBlock(MAX));
        assert "box".equals(copy.getFullBlock(MIN).getNbt().value().get("marker").value());
        position(copy.getFullBlock(MIN).getNbt());
        record(name + "-tags", copy.getFullBlock(MIN).getNbt().value().get("id").value());
        record(name + "-ownership", sink.closed + ":" + source.closed);
        try (var reader = format.getReader(new Source(sink.toByteArray()))) {
            record(name + "-version", reader.getDataVersion().orElseThrow());
        }
        var probes = new java.util.ArrayList<Source>();
        var detected = ClipboardFormats.findByInputStream(() -> {
            var stream = new Source(sink.toByteArray());
            probes.add(stream);
            return stream;
        });
        assert detected == format && probes.stream().allMatch(s -> s.closed == 1);
        var file = Files.createTempFile(Path.of("."), "unrelated", ".bin");
        try {
            Files.write(file, sink.toByteArray());
            assert ClipboardFormats.findByPath(file) == format && ClipboardFormats.findByFile(file.toFile()) == format;
            record(name + "-probes", detected.getName() + " " + probes.size());
        } finally {
            Files.delete(file);
        }
    }

    // Independent one-cell legacy fixtures. Neither pre-v2 format has a writer.
    private static byte[] legacy(boolean alpha) throws IOException {
        var bytes = new ByteArrayOutputStream();
        try (var output = new DataOutputStream(new GZIPOutputStream(bytes))) {
            output.writeByte(10);
            output.writeUTF("Schematic");
            for (String key : List.of("Width", "Height", "Length")) {
                output.writeByte(2);
                output.writeUTF(key);
                output.writeShort(1);
            }
            if (alpha) {
                output.writeByte(8);
                output.writeUTF("Materials");
                output.writeUTF("Alpha");
            } else {
                output.writeByte(3);
                output.writeUTF("Version");
                output.writeInt(1);
                output.writeByte(10);
                output.writeUTF("Palette");
                output.writeByte(3);
                output.writeUTF("minecraft:stone");
                output.writeInt(0);
                output.writeByte(0);
            }
            for (String key : alpha ? List.of("Blocks", "Data") : List.of("BlockData")) {
                output.writeByte(7);
                output.writeUTF(key);
                output.writeInt(1);
                output.writeByte(key.equals("Blocks") ? 1 : 0);
            }
            output.writeByte(0);
        }
        return bytes.toByteArray();
    }

    private static void legacyReaders() throws Exception {
        for (boolean alpha : new boolean[] {true, false}) {
            byte[] raw = legacy(alpha);
            var format = ClipboardFormats.findByInputStream(() -> new Source(raw));
            assert format == (alpha ? BuiltInClipboardFormat.MCEDIT_SCHEMATIC : BuiltInClipboardFormat.SPONGE_V1_SCHEMATIC);
            try (var reader = format.getReader(new Source(raw))) {
                record(format.getName(), reader.read().getBlock(BlockVector3.ZERO).getBlockType().id());
            }
            try (var reader = format.getReader(new Source(raw))) {
                record("legacy-version", reader.getDataVersion().orElse(-1));
            }
            try {
                format.getWriter(new Sink());
                throw new AssertionError("write accepted");
            } catch (IOException expected) {
                record("read-only", expected.getMessage());
            }
        }
        assert ClipboardFormats.findByInputStream(() -> new Source(new byte[] {1, 2, 3})) == null;
        var sink = new Sink();
        try (var writer = new SpongeSchematicWriter(new NBTOutputStream(sink))) {
            writer.write(sample());
        }
        var source = new Source(sink.toByteArray());
        try (var reader = new SpongeSchematicReader(new NBTInputStream(source))) {
            var copy = reader.read();
            assert copy.getOrigin().equals(ORIGIN);
        }
        record("legacy-ownership", source.closed + ":" + sink.closed);
    }

    private static void position(LinCompoundTag tag) {
        assert tag.value().get("x").value().equals(MIN.x());
        assert tag.value().get("y").value().equals(MIN.y());
        assert tag.value().get("z").value().equals(MIN.z());
    }

    private static final class OrderedFixer implements DataFixer {
        private final StringBuilder stages = new StringBuilder();

        @Override
        @SuppressWarnings("unchecked")
        public <T> T fixUp(FixType<T> type, T value, int version) {
            assert version == 5141;
            if (type == FixTypes.BLOCK_STATE) stages.append('s');
            else if (type == FixTypes.BLOCK_ENTITY) {
                stages.append('t');
                var tag = (LinCompoundTag) value;
                position(tag);
                var fields = new java.util.LinkedHashMap<String, org.enginehub.linbus.tree.LinTag<?>>(tag.value());
                fields.put("x", org.enginehub.linbus.tree.LinIntTag.of(-43));
                return (T) LinCompoundTag.of(fields);
            } else if (type == FixTypes.BIOME) stages.append('b');
            else throw new AssertionError(type);
            return value;
        }
    }

    private static final class PaletteFixer implements DataFixer {
        private int calls;

        @Override
        @SuppressWarnings("unchecked")
        public <T> T fixUp(FixType<T> type, T value, int version) {
            assert type == FixTypes.BLOCK_STATE && version == 1631 && value.equals("minecraft:stone");
            calls++;
            return (T) "minecraft:dirt";
        }
    }

    public static void main(String[] args) throws Exception {
        var api = WorldEdit.getInstance();
        var config = new LocalConfiguration() {
            @Override public void load() {}
        };
        var fixer = new java.util.concurrent.atomic.AtomicReference<DataFixer>();
        int[] dataVersion = {5141};
        var platform = (Platform) Proxy.newProxyInstance(Platform.class.getClassLoader(),
                new Class<?>[]{Platform.class}, (self, method, params) -> switch (method.getName()) {
                    case "getVersion", "getPlatformVersion" -> "1";
                    case "getPlatformName", "id", "toString" -> "test:archives";
                    case "getConfiguration" -> config;
                    case "getDataVersion" -> dataVersion[0];
                    case "getDataFixer" -> fixer.getAndSet(null);
                    case "setGameHooksEnabled" -> null;
                    case "getResourceLoader" -> (ResourceLoader) Path.of("registry")::resolve;
                    case "getCapabilities" -> Map.of(Capability.CONFIGURATION, Preference.NORMAL,
                            Capability.GAME_HOOKS, Preference.NORMAL, Capability.WORLD_EDITING, Preference.NORMAL);
                    case "getRegistries" -> BundledRegistries.getInstance();
                    case "hashCode" -> System.identityHashCode(self);
                    case "equals" -> self == params[0];
                    default -> throw new AssertionError(method);
                });
        for (String id : List.of("minecraft:air", "minecraft:stone", "minecraft:dirt")) {
            BlockType.REGISTRY.register(id, new BlockType(id));
        }
        for (String id : List.of("minecraft:ocean", "minecraft:plains")) {
            BiomeType.REGISTRY.register(id, new BiomeType(id));
        }
        api.getPlatformManager().register(platform);
        try {
            api.getEventBus().post(new PlatformsRegisteredEvent());
            registry();
            var source = sample();
            roundtrip(source, SECOND, "v2");
            roundtrip(source, BuiltInClipboardFormat.SPONGE_V3_SCHEMATIC, "v3");
            legacyReaders();
            var palette = new PaletteFixer();
            fixer.set(palette);
            try (var reader = BuiltInClipboardFormat.SPONGE_V1_SCHEMATIC.getReader(new Source(legacy(false)))) {
                var state = reader.read().getBlock(BlockVector3.ZERO);
                assert state.getBlockType().id().equals("minecraft:dirt") && palette.calls == 1;
            }
            for (var format : List.of(SECOND, BuiltInClipboardFormat.SPONGE_V3_SCHEMATIC)) {
                dataVersion[0] = 5141;
                var sink = new Sink();
                try (var writer = format.getWriter(sink)) {
                    writer.write(source);
                }
                var ordered = new OrderedFixer();
                fixer.set(ordered);
                for (int version : new int[] {5141, 5140, 5142}) {
                    dataVersion[0] = version;
                    try (var reader = format.getReader(new Source(sink.toByteArray()))) {
                        var tag = reader.read().getFullBlock(MIN).getNbt();
                        if (version <= 5141) {
                            position(tag);
                            assert fixer.get() == ordered;
                        } else {
                            assert tag.value().get("x").value().equals(-43);
                            assert ordered.stages.toString().equals(format == SECOND ? "sstb" : "sstbb")
                                    : ordered.stages;
                        }
                    }
                }
            }
        } finally {
            api.getPlatformManager().unregister(platform);
        }
    }
}
