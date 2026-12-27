// Run the original, unmodified primitive bytecode without starting a game.
// Packed coordinates and the integer log table need the original class initializers.
import java.io.*;
import java.lang.classfile.*;
import java.lang.constant.ClassDesc;
import java.lang.invoke.MethodHandle;
import java.lang.invoke.MethodHandles;
import java.lang.invoke.MethodType;
import java.nio.file.*;
import java.util.*;
import java.util.zip.*;

public final class StaticOracle extends ClassLoader {
    private final Map<String, byte[]> classes = new HashMap<>();

    private StaticOracle() {
        // Keep the other tests isolated from the game on the app class path.
        super(ClassLoader.getPlatformClassLoader());
    }

    private void read(InputStream stream, Set<String> owners) throws IOException {
        try (var zip = new ZipInputStream(stream)) {
            for (ZipEntry file; (file = zip.getNextEntry()) != null;) {
                var path = file.getName();
                if (path.startsWith("META-INF/jars/") && path.endsWith(".jar")) {
                    read(new ByteArrayInputStream(zip.readAllBytes()), owners);
                } else if (path.endsWith(".class")) {
                    var owner = path.substring(0, path.length() - 6).replace('/', '.');
                    if (owners.contains(owner)) classes.put(owner, zip.readAllBytes());
                }
            }
        }
    }

    @Override
    protected Class<?> findClass(String name) throws ClassNotFoundException {
        if (name.equals("net.minecraft.core.BlockPos") || name.equals("net.minecraft.core.SectionPos")
                || name.equals("net.minecraft.util.Mth")) {
            return Class.forName(name, true, ClassLoader.getSystemClassLoader());
        }
        var original = classes.get(name);
        if (original == null) throw new ClassNotFoundException(name);
        var cf = ClassFile.of();
        var source = cf.parse(original);
        var bytes = cf.build(ClassDesc.of(name), builder -> {
            builder.withFlags(source.flags().flagsMask());
            for (var method : source.methods()) {
                if (method.flags().has(java.lang.reflect.AccessFlag.STATIC)
                        && method.methodType().stringValue().matches("\\([ZBCSIJFD]*\\)[ZBCSIJFD]")) {
                    builder.with(method);
                }
            }
        });
        return defineClass(name, bytes, 0, bytes.length);
    }

    private static Object decode(char type, long bits) {
        return switch (type) {
            case 'Z' -> (bits & 1) != 0;
            case 'B' -> (byte) bits;
            case 'C' -> (char) bits;
            case 'S' -> (short) bits;
            case 'I' -> (int) bits;
            case 'J' -> bits;
            case 'F' -> Float.intBitsToFloat((int) bits);
            case 'D' -> Double.longBitsToDouble(bits);
            default -> throw new AssertionError(type);
        };
    }

    private static long encode(Object value) {
        return switch (value) {
            case Boolean b -> b ? 1 : 0;
            case Character c -> (long)c;
            case Float f -> Float.floatToIntBits(f);
            case Double d -> Double.doubleToLongBits(d);
            case Number n -> n.longValue();
            default -> throw new AssertionError(value);
        };
    }

    public static void main(String[] args) throws Throwable {
        var loader = new StaticOracle();
        var owners = new HashSet<>(Files.readAllLines(Path.of("owners.txt")));
        for (var path : args) loader.read(Files.newInputStream(Path.of(path)), owners);
        var methods = new ArrayList<MethodHandle>();
        var lookup = MethodHandles.lookup();
        for (var line : Files.readAllLines(Path.of("methods.txt"))) {
            var parts = line.split(" ");
            var type = MethodType.fromMethodDescriptorString(parts[2], loader);
            // Reflection can resolve unrelated signatures on the original game
            // classes, such as Mth's Fraction overload. Look up only this descriptor.
            var owner = loader.loadClass(parts[0]);
            var access = MethodHandles.privateLookupIn(owner, lookup);
            methods.add(access.findStatic(owner, parts[1], type));
        }
        var output = new PrintWriter(System.out);
        // Compare the entire accepted set without emitting a million rows.
        for (int c = 0; c <= Character.MAX_CODE_POINT; ++c) {
            if (net.minecraft.util.StringUtil.isWhitespace(c)) output.print(c + " ");
        }
        output.println();
        for (var line : Files.readAllLines(Path.of("cases.txt"))) {
            var parts = line.split(" ");
            var method = methods.get(Integer.parseInt(parts[0]));
            var type = method.type();
            var values = new Object[type.parameterCount()];
            for (int i = 0; i < values.length; ++i) {
                char kind = type.parameterType(i).descriptorString().charAt(0);
                values[i] = decode(kind, Long.parseLong(parts[i + 1]));
            }
            try {
                output.println(encode(method.invokeWithArguments(values)));
            } catch (ArithmeticException error) {
                output.println("DivisionByZero");
            } catch (IllegalArgumentException error) {
                output.println("InvalidBounds");
            }
        }
        output.flush();
    }
}
