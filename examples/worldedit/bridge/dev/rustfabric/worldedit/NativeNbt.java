// SPDX-License-Identifier: GPL-3.0-or-later
package dev.rustfabric.worldedit;

import com.mojang.brigadier.StringReader;
import com.mojang.brigadier.exceptions.CommandSyntaxException;
import java.io.ByteArrayOutputStream;
import java.io.DataInput;
import java.io.DataOutput;
import java.io.DataOutputStream;
import java.io.IOException;
import java.io.UncheckedIOException;
import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.Map;
import java.util.Objects;
import net.minecraft.nbt.*;
import org.enginehub.linbus.common.LinTagId;
import org.enginehub.linbus.tree.*;

/**
 * Adapts game-owned NBT to WorldEdit's legacy tag descriptors. The view owns a
 * snapshot. Mutable arrays and containers never alias a live block or entity.
 */
public final class NativeNbt {
    private NativeNbt() {}

    public abstract static class View {
        protected final Tag handle;

        protected View(Tag value) {
            handle = Objects.requireNonNull(value);
        }
    }

    public static Tag unwrap(LinTag<?> tag) {
        return tag.handle.copy();
    }

    public static CompoundTag toMinecraft(LinCompoundTag tag) {
        return (CompoundTag) unwrap(tag);
    }

    public static LinRootEntry readRoot(DataInput input) throws IOException {
        // NbtIo.read discards the name. Consume just one header, then let the
        // game's bounded decoder read its payload directly from the same stream.
        if (input.readUnsignedByte() != Tag.TAG_COMPOUND) {
            throw new IOException("Expected a compound root");
        }
        String name = input.readUTF();
        CompoundTag root;
        try {
            var quota = NbtAccounter.create(64L << 20);
            root = CompoundTag.TYPE.load(input, quota);
        } catch (NbtException | ReportedNbtException | IllegalArgumentException failure) {
            throw new IOException("Invalid NBT compound", failure);
        }
        return new LinRootEntry(name, fromMinecraft(root));
    }

    public static void writeRoot(DataOutput output, String name, LinCompoundTag root) throws IOException {
        output.writeByte(Tag.TAG_COMPOUND);
        output.writeUTF(name);
        writeValue(output, root, 0);
    }

    // The game uses a HashMap for compounds. Keep WorldEdit's insertion order
    // and typed empty lists while delegating scalar and array payloads to it.
    private static void writeValue(DataOutput output, LinTag<?> value, int depth) throws IOException {
        if (depth > Tag.MAX_DEPTH) throw new IOException("NBT nesting limit exceeded");
        if (value instanceof LinCompoundTag compound) {
            for (var entry : compound.value().entrySet()) {
                var child = entry.getValue();
                output.writeByte(child.handle.getId());
                output.writeUTF(entry.getKey());
                writeValue(output, child, depth + 1);
            }
            output.writeByte(Tag.TAG_END);
        } else if (value instanceof LinListTag<?> list) {
            output.writeByte(list.elementType().id().id());
            output.writeInt(list.value().size());
            for (var child : list.value()) writeValue(output, child, depth + 1);
        } else {
            value.handle.write(output);
        }
    }

    /** Only an explicit WorldEdit text request crosses the bridge, once per root. */
    public static String display(LinCompoundTag root) {
        var bytes = new ByteArrayOutputStream();
        try {
            writeRoot(new DataOutputStream(bytes), "", root);
        } catch (IOException failure) {
            throw new UncheckedIOException(failure);
        }
        return NbtText.display(bytes.toByteArray());
    }

    public static LinCompoundTag parse(String text) throws IOException {
        String result = NbtText.diagnostic(text);
        if (result.isEmpty()) return parseValidated(text);
        // Only rewritten compound roots have this prefix. Diagnostics contain
        // either a location or an expected container, never the original tag.
        if (result.stripLeading().startsWith("{")) return parseValidated(result);
        throw new IOException(result);
    }

    static LinCompoundTag parseValidated(String text) throws IOException {
        try {
            // WorldEdit reads one root and leaves any following stream content alone.
            return fromMinecraft(TagParser.parseCompoundAsArgument(new StringReader(text)));
        } catch (CommandSyntaxException invalid) {
            throw new IOException("Invalid compound NBT", invalid);
        }
    }

    /** WorldEdit replaces whole properties instead of recursively merging them. */
    public static LinCompoundTag merge(LinCompoundTag base, LinCompoundTag supplied) {
        var fields = new LinkedHashMap<>(base.value());
        fields.putAll(supplied.value());
        return LinCompoundTag.of(fields);
    }

    public static LinCompoundTag fromMinecraft(CompoundTag tag) {
        var children = new LinkedHashMap<String, LinTag<?>>();
        for (var entry : tag.entrySet()) {
            children.put(entry.getKey(), wrap(entry.getValue()));
        }
        return LinCompoundTag.of(children);
    }

    public static LinTag<?> wrap(Tag tag) {
        return switch (tag) {
            case EndTag ignored -> LinEndTag.instance();
            case ByteTag value -> LinByteTag.of(value.value());
            case ShortTag value -> LinShortTag.of(value.value());
            case IntTag value -> LinIntTag.of(value.value());
            case LongTag value -> LinLongTag.of(value.value());
            case FloatTag value -> LinFloatTag.of(value.value());
            case DoubleTag value -> LinDoubleTag.of(value.value());
            case StringTag value -> LinStringTag.of(value.value());
            case ByteArrayTag array -> LinByteArrayTag.of(array.getAsByteArray());
            case IntArrayTag array -> LinIntArrayTag.of(array.getAsIntArray());
            case LongArrayTag array -> LinLongArrayTag.of(array.getAsLongArray());
            case CompoundTag compound -> fromMinecraft(compound);
            case ListTag list -> listView(list);
        };
    }

    private static LinListTag<?> listView(ListTag list) {
        if (list.isEmpty()) return LinListTag.empty(LinTagType.endTag());
        byte first = list.getFirst().getId();
        for (Tag entry : list) {
            if (entry.getId() != first || entry instanceof CompoundTag compound
                    && compound.size() == 1 && compound.contains("")) {
                return encodedListView(list);
            }
        }
        var values = new ArrayList<LinTag<?>>(list.size());
        for (Tag entry : list) values.add(wrap(entry));
        return LinListTag.of(LinTagType.fromId(LinTagId.fromId(first)), values);
    }

    private static LinListTag<LinCompoundTag> encodedListView(ListTag list) {
        // Legacy lists have exactly one element type. Match the game's binary
        // compound representation, escaping compounds that look like wrappers.
        var values = new ArrayList<LinCompoundTag>(list.size());
        for (Tag entry : list) {
            if (entry instanceof CompoundTag compound && !(compound.size() == 1 && compound.contains(""))) {
                values.add(fromMinecraft(compound));
            } else {
                values.add(LinCompoundTag.of(Map.of("", wrap(entry))));
            }
        }
        var view = LinListTag.of(LinTagType.compoundTag(), values);
        // The wire view stays homogeneous. Restore the actual game elements in
        // its detached backing list before exposing it, even inside compounds.
        var backing = (ListTag) view.handle;
        for (int i = 0; i < backing.size(); i++) {
            var encoded = (CompoundTag) backing.get(i);
            if (encoded.size() == 1 && encoded.contains("")) backing.set(i, encoded.get(""));
        }
        return view;
    }
}
