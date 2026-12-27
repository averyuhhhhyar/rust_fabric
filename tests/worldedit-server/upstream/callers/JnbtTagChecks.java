package dev.rustfabric.worldedit.replay;

import com.sk89q.jnbt.*;
import com.sk89q.worldedit.world.storage.InvalidFormatException;
import java.io.ByteArrayInputStream;
import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.Objects;
import org.enginehub.linbus.common.LinTagId;
import org.enginehub.linbus.format.snbt.LinStringIO;
import org.enginehub.linbus.stream.LinStream;
import org.enginehub.linbus.tree.LinCompoundTag;
import org.enginehub.linbus.tree.LinRootEntry;
import org.enginehub.linbus.tree.LinTagType;

/** Compile once against stock WorldEdit, then call the same descriptors on both implementations. */
@SuppressWarnings("deprecation")
public final class JnbtTagChecks {
    private JnbtTagChecks() {}

    public static void main(String[] args) throws Exception {
        var origin = Tag.class.getProtectionDomain().getCodeSource();
        for (Class<?> type : List.of(CompoundTag.class, ListTag.class, LinBusConverter.class,
                LinCompoundTag.class, LinStringIO.class, LinTagId.class, LinStream.class)) {
            assert origin.equals(type.getProtectionDomain().getCodeSource()) : type;
        }
        extended();
        List<Tag<?, ?>> values = List.of(
            new ByteTag(Byte.MIN_VALUE), new ShortTag(Short.MAX_VALUE), new IntTag(-1),
            new LongTag(Long.MAX_VALUE), new FloatTag(-0.0f), new DoubleTag(2.25),
            new ByteArrayTag(new byte[] {0, -1}), new IntArrayTag(new int[] {-42}),
            new LongArrayTag(new long[] {Long.MIN_VALUE}), new StringTag("héllo"));
        var entries = new LinkedHashMap<String, Tag<?, ?>>();
        for (Tag<?, ?> value : values) {
            var converted = LinBusConverter.toJnbtTag(value.toLinTag());
            assert converted.getClass() == value.getClass();
            assert converted.toLinTag() == value.toLinTag();
            assert Objects.deepEquals(converted.getValue(), value.getValue());
            entries.put(value.getClass().getSimpleName(), value);
            System.out.println("RF_RESULT leaf " + value.getClass().getSimpleName());
        }
        var end = new EndTag();
        var same = LinBusConverter.toJnbtTag(end.toLinTag());
        assert same.getClass() == EndTag.class && same.toLinTag() == end.toLinTag();
        System.out.println("RF_RESULT end");

        var child = new CompoundTag(entries);
        entries.clear();
        assert child.containsKey("IntTag") && !child.containsKey("missing");
        assert child.getValue().size() == values.size();
        assert ((IntTag) child.getValue().get("IntTag")).getValue() == -1;
        var wrapped = child.setValue(Map.of("child", child));
        var inner = (CompoundTag) wrapped.getValue().get("child");
        assert child.toLinTag().equals(inner.toLinTag());
        assert !child.containsKey("child");
        immutable(() -> child.getValue().clear());
        System.out.println("RF_RESULT compound " + inner.getValue().size());

        for (String[] invalid : new String[][] {
                {"{}", "1: Unexpected token: '}', expected Text"},
                {"{id:'minecraft:chest',Items:[]}", "28: Unexpected token: ']'"},
                {"{invalid}", "8: Unexpected token: '}', expected ':'"},
                {"{'😺':[]}", "6: Unexpected token: ']'"},
                {"{a:{b}}", "5: Unexpected token: '}', expected ':'"}}) {
            try {
                LinCompoundTag.readFrom(LinStringIO.readFromString(invalid[0]));
                throw new AssertionError("Accepted " + invalid[0]);
            } catch (Exception failure) {
                // WorldEdit reports the diagnostic in its public NoMatchException.
                String expected = "At character index " + invalid[1];
                assert expected.equals(failure.getMessage()) : failure;
            }
        }

        var tree = LinCompoundTag.readFrom(LinStringIO.readFromString("{names:[one,two]}"));
        var list = tree.getListTag("names", LinTagType.stringTag());
        assert tree.getTag("names", LinTagType.listTag()).asTypeChecked(LinTagType.stringTag()) == list;
        assert tree.findListTag("names", LinTagType.stringTag()) == list;
        assert tree.findListTag("names", LinTagType.intTag()) == null;
        assert tree.findListTag("missing", LinTagType.stringTag()) == null;
        fails(java.util.NoSuchElementException.class, () -> tree.getTag("missing", LinTagType.intTag()));
        fails(IllegalStateException.class, () -> tree.getTag("names", LinTagType.intTag()));
        fails(IllegalStateException.class, () -> tree.getListTag("names", LinTagType.intTag()));
        fails(IllegalStateException.class, () -> list.asTypeChecked(LinTagType.compoundTag()));
        var names = new ListTag<>(list);
        assert names.toLinTag() == list;
        assert names.getValue().get(1).getValue().equals("two");
        assert new CompoundTag(tree).getValue().get("names") instanceof ListTag<?, ?>;
        immutable(() -> names.getValue().clear());
        System.out.println("RF_RESULT list " + names.getValue().size());
    }

    private static void immutable(Runnable change) {
        try {
            change.run();
            throw new AssertionError("Mutable tag view");
        } catch (UnsupportedOperationException expected) {
            // WorldEdit returns read-only compound and list values.
        }
    }

    private static void extended() throws Exception {
        var child = CompoundTagBuilder.create()
            .putString("id", "minecraft:oak_sign")
            .putByte("b", (byte) -4).putShort("s", (short) 234).putInt("i", -9)
            .putDouble("d", 123.75).putLong("l", Long.MAX_VALUE).putFloat("f", 8.5f)
            .putByteArray("b[]", new byte[] {1, -2}).putIntArray("i[]", new int[] {3, -4})
            .putLongArray("l[]", new long[] {5, -6}).put("nested", new IntTag(-1)).build();
        assert child.getString("id").equals("minecraft:oak_sign");
        assert child.getLong("l") == Long.MAX_VALUE && child.getDouble("d") == 123.75;
        assert child.getFloat("f") == 8.5f && child.getShort("s") == 234 && child.getByte("b") == -4;
        assert child.getByteArray("b[]")[0] == 1 && child.getLongArray("l[]")[1] == -6;
        var array = child.getIntArray("i[]");
        array[1] = 0;
        assert child.getIntArray("i[]")[1] == -4;
        assert child.getInt("d") == 0 && child.asInt("d") == 123 && child.getInt("nested") == -1;
        assert child.asLong("s") == 234 && child.asDouble("i") == -9.0;
        assert child.getString("i").isEmpty() && child.asDouble("id") == 0.0;
        assert child.getByteArray("?").length + child.getIntArray("?").length + child.getLongArray("?").length == 0;
        System.out.println("RF_RESULT numeric and defensive copies");

        var names = ListTagBuilder.createWith(new StringTag("red")).add(new StringTag("blue")).build();
        var copy = child.createBuilder().remove("b").putAll(Map.of("names", names)).build();
        assert !copy.containsKey("b") && child.containsKey("b");
        assert copy.getList("names").size() == 2 && copy.getList("names", IntTag.class).isEmpty();
        assert copy.getList("names", StringTag.class).get(1).getValue().equals("blue");
        assert copy.getListTag("missing").getType().equals(EndTag.class);
        assert names.getType() == StringTag.class && names.getString(0).equals("red");
        assert names.getIfExists(1).getValue().equals("blue") && names.getIfExists(2) == null;
        assert names.getLong(0) == 0 && names.getString(8).isEmpty();
        assert names.getList(0).isEmpty() && names.getList(0, IntTag.class).isEmpty();
        assert names.setValue(List.of()).getValue().isEmpty() && names.getValue().size() == 2;
        fails(IndexOutOfBoundsException.class, () -> names.getString(-1));
        fails(IllegalArgumentException.class, () -> ListTagBuilder.createWith());
        System.out.println("RF_RESULT list builder and indexes");

        var ints = ListTagBuilder.create(IntTag.class).addAll(List.of(new IntTag(1), new IntTag(-2))).build();
        assert ints.asInt(1) == -2 && ints.getInt(0) == 1;
        assert ints.asLong(1) == -2 && ints.asDouble(1) == -2 && ints.asInt(7) == 0;
        assert ints.getDouble(0) == 0 && ints.getFloat(0) == 0 && ints.getByte(0) == 0 && ints.getShort(0) == 0;
        assert ints.getByteArray(9).length + ints.getIntArray(0).length == 0;
        var vector = NBTUtils.toVector(ints);
        assert vector.x() == 1 && vector.y() == -2 && vector.z() == 0;
        var nested = new CompoundTag(LinCompoundTag.readFrom(LinStringIO.readFromString("{x:[[1]]}")));
        fails(ClassCastException.class, () -> nested.getListTag("x").getListTag(0));
        System.out.println("RF_RESULT list numeric and nested behavior");

        for (int id = 0; id <= NBTConstants.TYPE_LONG_ARRAY; id++) {
            var type = NBTConstants.getClassFromType(id);
            assert NBTUtils.getTypeClass(id) == type;
            assert NBTUtils.getTypeCode(type) == id;
            assert NBTUtils.getTypeName(type).startsWith("TAG_");
        }
        assert NBTUtils.getTypeName(LongArrayTag.class).equals("TAG_Long_Array");
        assert NBTUtils.getChildTag(child.getValue(), "i", IntTag.class).getValue() == -9;
        fails(InvalidFormatException.class, () -> NBTUtils.getChildTag(child.getValue(), "?", ByteTag.class));
        fails(InvalidFormatException.class, () -> NBTUtils.getChildTag(child.getValue(), "i", ByteTag.class));
        fails(IllegalArgumentException.class, () -> NBTUtils.getTypeClass(-1));
        fails(IllegalArgumentException.class, () -> NBTUtils.getTypeClass(13));
        System.out.println("RF_RESULT type table and validation");

        var buffer = new ByteArrayOutputStream();
        try (var out = new NBTOutputStream(buffer)) {
            assert LinBusConverter.convertStream(out) == LinBusConverter.convertStream(out);
            out.writeNamedTag("first", child);
        }
        byte[] bytes = buffer.toByteArray();
        try (var in = new NBTInputStream(new ByteArrayInputStream(bytes))) {
            NamedTag root = in.readNamedTag();
            assert root.getName().equals("first") && root.getTag().toLinTag().equals(child.toLinTag());
        }
        try (var in = new NBTInputStream(new ByteArrayInputStream(bytes))) {
            var root = LinRootEntry.readFrom(LinBusConverter.convertStream(in));
            assert root.name().equals("first") && root.value().equals(child.toLinTag());
        }
        try (var in = new NBTInputStream(new ByteArrayInputStream(new byte[0]))) {
            fails(IOException.class, in::readNamedTag);
        }
        fails(NullPointerException.class, () -> new NamedTag("name", null));
        System.out.println("RF_RESULT named roots and stream conversion");
    }

    @FunctionalInterface
    private interface Attempt {
        void run() throws Exception;
    }

    private static void fails(Class<? extends Exception> type, Attempt attempt) throws Exception {
        try {
            attempt.run();
            throw new AssertionError("Expected " + type);
        } catch (Exception e) {
            if (!type.isInstance(e)) throw e;
        }
    }
}
