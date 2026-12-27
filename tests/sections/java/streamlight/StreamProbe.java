package streamlight;

import java.lang.foreign.MemorySegment;
import net.minecraft.client.Minecraft;
import net.minecraft.client.multiplayer.ClientLevel;

import static java.lang.foreign.ValueLayout.JAVA_INT;

/** Exercise the stream class compiled against the real game on one client thread. */
public final class StreamProbe {
    private static final Minecraft CLIENT = Minecraft.getInstance();
    private static final RuntimeException FAULT = new IllegalStateException("stream failure");
    private static int published;
    private static MemorySegment records, palette;
    private static Runnable onPublish;

    private static void check(boolean ok) {
        if (!ok) throw new AssertionError();
    }

    private static void reset(MemorySegment words, MemorySegment metadata) {
        published++;
        records = words;
        palette = metadata;
        onPublish.run();
        // A close while publishing must keep both views valid through the call.
        check(words.byteSize() == 4 && words.get(JAVA_INT, 0) == 1);
        check(metadata.byteSize() == 0 && metadata.scope().isAlive());
    }

    private static Object field(Object stream, String name) throws ReflectiveOperationException {
        var field = SectionStream.class.getDeclaredField(name);
        field.setAccessible(true);
        return field.get(stream);
    }

    private static Object install() throws ReflectiveOperationException {
        return install(0);
    }

    private static Object install(int extra) throws ReflectiveOperationException {
        CLIENT.level = new ClientLevel(true);
        CLIENT.beforeCamera = () -> {};
        onPublish = () -> {};
        ClientApi.sink = StreamProbe::reset;
        published = 0;
        SectionStream.install(extra | (1 << 16) | (1 << 8));
        return field(null, "stream");
    }

    private static void released(Object stream) throws ReflectiveOperationException {
        check(Boolean.FALSE.equals(field(stream, "writing")));
        for (String name : new String[]{"arena", "storage", "words", "metadata", "bytes", "active"}) {
            if (field(stream, name) != null) throw new AssertionError("Retained " + name);
        }
        check(((java.util.Map<?, ?>) field(stream, "cache")).isEmpty());
        check(((java.util.BitSet) field(stream, "known")).isEmpty());
        if (published > 0) check(!records.scope().isAlive() && !palette.scope().isAlive());
    }

    private static void failure() {
        try {
            SectionStream.tick(CLIENT, true);
            throw new AssertionError("Expected stream failure");
        } catch (RuntimeException ex) {
            if (ex != FAULT) throw ex;
        }
    }

    private static void modelReload() throws ReflectiveOperationException {
        var stream = install(1 << 17);
        var models = (LeafCoverage) field(stream, "leaves");
        models.dirty = true;
        SectionStream.tick(CLIENT, false);
        check(models.polls == 0 && published == 0);

        // A reload between the first model check and the end of collection
        // must discard this batch, even when the callback reenters tick.
        CLIENT.level.beforeHeight = () -> {
            models.dirty = true;
            SectionStream.tick(CLIENT, true);
        };
        SectionStream.tick(CLIENT, true);
        check(published == 0 && Boolean.TRUE.equals(field(stream, "needsReset")));
        CLIENT.level.beforeHeight = () -> {};
        SectionStream.tick(CLIENT, true);
        SectionStream.tick(CLIENT, true);
        check(published == 1);

        // A reload during publish must survive for the following tick.
        models.dirty = true;
        onPublish = () -> models.dirty = true;
        SectionStream.tick(CLIENT, true);
        check(published == 2);
        onPublish = () -> {};
        SectionStream.tick(CLIENT, true);
        check(published == 3);

        int polls = models.polls;
        SectionStream.tick(CLIENT, false);
        SectionStream.tick(CLIENT, false);
        check(models.polls == polls && published == 4);
        released(stream);
        SectionStream.close();
    }

    public static void main(String[] args) throws ReflectiveOperationException {
        modelReload();
        var stream = install();
        CLIENT.beforeCamera = SectionStream::close;
        SectionStream.tick(CLIENT, true);
        released(stream);
        check(published == 0 && field(null, "stream") == null);

        stream = install();
        SectionStream.tick(CLIENT, true);
        CLIENT.beforeCamera = () -> { SectionStream.close(); throw FAULT; };
        failure();
        released(stream);
        check(published == 1 && field(null, "stream") == null);

        stream = install();
        CLIENT.level.beforeHeight = SectionStream::close;
        SectionStream.tick(CLIENT, true);
        released(stream);
        check(published == 0);

        stream = install();
        int[] depth = {0};
        CLIENT.beforeCamera = () -> {
            check(++depth[0] == 1);
            SectionStream.tick(CLIENT, true);
        };
        SectionStream.tick(CLIENT, true);
        check(depth[0] == 1 && published == 1);
        CLIENT.beforeCamera = () -> { throw FAULT; };
        failure();
        released(stream);
        CLIENT.beforeCamera = () -> {};
        SectionStream.tick(CLIENT, true);
        check(published == 2);
        SectionStream.tick(CLIENT, false);
        SectionStream.tick(CLIENT, false);
        released(stream);
        check(published == 3);
        onPublish = () -> { throw FAULT; };
        failure();
        released(stream);
        onPublish = () -> {
            SectionStream.close();
            SectionStream.tick(CLIENT, true);
        };
        SectionStream.tick(CLIENT, true);
        released(stream);
        check(published == 5 && field(null, "stream") == null);

        stream = install();
        onPublish = () -> { SectionStream.close(); throw FAULT; };
        failure();
        released(stream);
        check(published == 1 && field(null, "stream") == null);
        SectionStream.close();
    }
}

/** Replaces the compiled model reader for the stream test only. LeafProbe tests the reader itself. */
final class LeafCoverage {
    int polls;
    boolean dirty;

    boolean changed() {
        ++polls;
        boolean previous = dirty;
        dirty = false;
        return previous;
    }
}
