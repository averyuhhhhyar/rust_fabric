// Run the original, unmodified primitive bytecode without starting a game.
// Class initializers and instance state are deliberately outside this test.
import java.io.*;
import java.lang.classfile.*;
import java.lang.constant.ClassDesc;
import java.lang.invoke.MethodType;
import java.lang.reflect.*;
import java.nio.file.*;
import java.util.*;
import java.util.zip.*;

public final class StaticOracle extends ClassLoader {
    private final Map<String, byte[]> classes = new HashMap<>();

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

    public static void main(String[] args) throws Exception {
        var loader = new StaticOracle();
        var owners = new HashSet<>(Files.readAllLines(Path.of("owners.txt")));
        for (var path : args) loader.read(Files.newInputStream(Path.of(path)), owners);
        var methods = new ArrayList<Method>();
        for (var line : Files.readAllLines(Path.of("methods.txt"))) {
            var parts = line.split(" ");
            var type = MethodType.fromMethodDescriptorString(parts[2], loader);
            var method = loader.loadClass(parts[0]).getDeclaredMethod(parts[1], type.parameterArray());
            method.setAccessible(true);
            methods.add(method);
        }
        var output = new PrintWriter(System.out);
        for (var line : Files.readAllLines(Path.of("cases.txt"))) {
            var parts = line.split(" ");
            var method = methods.get(Integer.parseInt(parts[0]));
            var params = method.getParameterTypes();
            var values = new Object[params.length];
            for (int i = 0; i < params.length; ++i) {
                values[i] = decode(params[i].descriptorString().charAt(0), Long.parseLong(parts[i + 1]));
            }
            try {
                output.println(encode(method.invoke(null, values)));
            } catch (InvocationTargetException error) {
                switch (error.getCause()) {
                    case ArithmeticException e -> output.println("DivisionByZero");
                    case IllegalArgumentException e -> output.println("InvalidBounds");
                    default -> throw error;
                }
            }
        }
        output.flush();
    }
}
