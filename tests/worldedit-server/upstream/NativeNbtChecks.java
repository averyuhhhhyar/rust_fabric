// SPDX-License-Identifier: GPL-3.0-or-later
import dev.rustfabric.worldedit.NativeNbt;
import java.io.ByteArrayInputStream;
import java.io.ByteArrayOutputStream;
import java.io.DataInputStream;
import java.io.DataOutputStream;
import net.minecraft.nbt.CompoundTag;
import net.minecraft.nbt.IntArrayTag;
import net.minecraft.nbt.ListTag;
import net.minecraft.nbt.StringTag;
import org.enginehub.linbus.tree.LinCompoundTag;
import org.enginehub.linbus.tree.LinListTag;

/** Candidate-only check. WorldEdit's public wire list and the game list have different element types. */
public final class NativeNbtChecks {
    private NativeNbtChecks() {}

    public static void main(String[] args) throws Exception {
        if (!NativeNbtChecks.class.desiredAssertionStatus()) throw new AssertionError("Enable -ea");
        var water = new CompoundTag();
        water.putString("id", "minecraft:water");
        var palette = new ListTag();
        palette.add(StringTag.valueOf("minecraft:air"));
        palette.add(water);
        var escaped = new CompoundTag();
        escaped.putString("", "literal");
        var extra = new ListTag();
        extra.add(escaped);
        extra.add(new IntArrayTag(new int[] {1, 2}));
        extra.add(palette);
        var section = new CompoundTag();
        section.put("palette", palette);
        var sections = new ListTag();
        sections.add(section);
        var original = new CompoundTag();
        original.put("sections", sections);
        original.put("extra", extra);
        var compounds = new ListTag();
        compounds.add(water);
        compounds.add(escaped);
        original.put("compounds", compounds);
        var expected = original.copy();
        var view = NativeNbt.fromMinecraft(original);
        palette.clear();
        water.putString("id", "changed");
        assert expected.equals(NativeNbt.toMinecraft(view));
        var first = (LinCompoundTag) ((LinListTag<?>) view.value().get("sections")).get(0);
        var encoded = (LinListTag<?>) first.value().get("palette");
        assert ((LinCompoundTag) encoded.get(0)).value().containsKey("");
        assert ((LinCompoundTag) encoded.get(1)).value().containsKey("id");
        var copy = (ListTag) NativeNbt.unwrap(encoded);
        assert copy.get(0) instanceof StringTag && copy.get(1) instanceof CompoundTag;
        copy.clear();
        assert expected.equals(NativeNbt.toMinecraft(view));

        var bytes = new ByteArrayOutputStream();
        NativeNbt.writeRoot(new DataOutputStream(bytes), "chunk", view);
        var input = new DataInputStream(new ByteArrayInputStream(bytes.toByteArray()));
        var decoded = NativeNbt.readRoot(input);
        assert input.read() == -1;
        assert expected.equals(NativeNbt.toMinecraft(decoded.value()));
        System.out.println("RF_STATE mixed palette, escaped compound, nested lists and detached copies OK");
    }
}
