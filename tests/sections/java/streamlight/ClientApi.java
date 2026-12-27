package streamlight;

import java.lang.foreign.MemorySegment;
import java.util.function.BiConsumer;

/** Synchronous sink in place of the generated Panama entry point. */
final class ClientApi {
    static BiConsumer<MemorySegment, MemorySegment> sink;

    static void publish(MemorySegment words, MemorySegment metadata) {
        sink.accept(words, metadata);
    }
}
