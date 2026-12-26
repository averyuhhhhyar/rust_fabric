package rustfabric.bench;

import java.io.IOException;
import java.lang.foreign.MemorySegment;
import java.lang.invoke.MethodHandle;
import java.lang.invoke.MethodHandles;
import java.lang.invoke.MethodType;
import java.util.jar.JarFile;
import net.minecraft.commands.CommandSourceStack;
import net.minecraft.server.level.ServerLevel;
import net.minecraft.world.level.chunk.LevelChunkSection;

/** Only the two read helpers are needed from the previous package. No second mod is installed. */
final class PackagedReads {
    static final PackagedReads CURRENT;
    static final PackagedReads PREVIOUS;
    static final MethodType VOLUME = MethodType.methodType(void.class,
        int.class, int.class, int.class, int.class, int.class, int.class, MemorySegment.class);

    static {
        try {
            String prefix = System.getProperty("bench.prefix") + ".";
            CURRENT = new PackagedReads(Class.forName(prefix + "SectionRead"), Class.forName(prefix + "ServerCommands"));
            String previous = System.getProperty("bench.previous");
            if (previous == null) {
                PREVIOUS = null;
            } else {
                try (var jar = new JarFile(previous)) {
                    var loader = new Previous();
                    PREVIOUS = new PackagedReads(loader.read(jar, prefix + "SectionRead"),
                        loader.read(jar, prefix + "ServerCommands"));
                }
            }
        } catch (ReflectiveOperationException | IOException error) {
            throw new ExceptionInInitializerError(error);
        }
    }

    private static final class Previous extends ClassLoader {
        Previous() { super(PackagedReads.class.getClassLoader()); }

        Class<?> read(JarFile jar, String name) throws IOException {
            var entry = jar.getJarEntry(name.replace('.', '/') + ".class");
            if (entry == null) throw new IOException("Missing " + name);
            try (var input = jar.getInputStream(entry)) {
                byte[] bytes = input.readAllBytes();
                return defineClass(name, bytes, 0, bytes.length);
            }
        }
    }

    final MethodHandle clip;
    private final MethodHandle constructor;
    private final MethodHandle volume;
    private final MethodHandle loaded;

    private PackagedReads(Class<?> reader, Class<?> commands) throws ReflectiveOperationException {
        clip = MethodHandles.lookup().findStatic(reader, "clip", MethodType.methodType(void.class,
            LevelChunkSection.class, MemorySegment.class, int.class, int.class, int.class,
            int.class, int.class, int.class, int.class, int.class, int.class));
        var lookup = MethodHandles.privateLookupIn(commands, MethodHandles.lookup());
        constructor = lookup.findConstructor(commands, MethodType.methodType(void.class, CommandSourceStack.class));
        volume = lookup.findVirtual(commands, "readVolume", VOLUME);
        loaded = lookup.findStatic(commands, "readLoaded",
            VOLUME.insertParameterTypes(0, ServerLevel.class).changeReturnType(boolean.class));
    }

    MethodHandle bind(CommandSourceStack source) throws Throwable {
        return volume.bindTo(constructor.invoke(source));
    }

    void verify(ServerLevel world, int x, int y, int z, int width, int height, int depth, MemorySegment output)
            throws Throwable {
        if (!(boolean) loaded.invokeExact(world, x, y, z, width, height, depth, output))
            throw new AssertionError("Loaded-section benchmark fell back");
    }
}
