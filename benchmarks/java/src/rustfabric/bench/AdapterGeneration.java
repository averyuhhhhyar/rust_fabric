package rustfabric.bench;

import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.lang.classfile.ClassFile;
import java.lang.classfile.instruction.SwitchCase;
import java.lang.constant.ClassDesc;
import java.lang.constant.MethodTypeDesc;
import java.lang.invoke.MethodHandle;
import java.lang.invoke.MethodHandles;
import java.lang.invoke.MethodType;
import java.net.URI;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;
import java.util.Locale;
import javax.tools.FileObject;
import javax.tools.ForwardingJavaFileManager;
import javax.tools.JavaFileObject;
import javax.tools.SimpleJavaFileObject;
import javax.tools.ToolProvider;
import org.objectweb.asm.ClassWriter;
import org.objectweb.asm.Label;
import org.objectweb.asm.Opcodes;

import static java.lang.constant.ConstantDescs.CD_int;
import static rustfabric.bench.Meter.Variant;

/** Single Java 25 adapter ABI, generated three ways. No classes enter release mods. */
public final class AdapterGeneration {
    private static final String NAME = "rustfabric.bench.Filter";
    private static final String METHOD = "dispatch";
    private static final int TYPE_FLAGS = Opcodes.ACC_PUBLIC | Opcodes.ACC_ABSTRACT | Opcodes.ACC_INTERFACE;
    private static final int METHOD_FLAGS = Opcodes.ACC_PUBLIC | Opcodes.ACC_STATIC;
    private static final MethodType TYPE = MethodType.methodType(int.class, int.class, int.class);
    private static final MethodTypeDesc SIGNATURE = MethodTypeDesc.of(CD_int, CD_int, CD_int);
    private static final String SOURCE = "Filter.java";
    private static volatile byte[] generated;
    private static int input;

    private static int token(int index) {
        return 31 * index + 113;
    }

    private static byte[] javac(int n) throws IOException {
        var source = new StringBuilder("package rustfabric.bench;\npublic interface Filter {\n"
            + "    static int dispatch(int id, int value) {\n        switch (id) {\n");
        for (int i = 0; i < n; ++i)
            source.append("        case ").append(i).append(": return value + ").append(token(i)).append(";\n");
        source.append("        default: return -1;\n        }\n    }\n}\n");
        var spec = new SimpleJavaFileObject(URI.create("string:///" + SOURCE), JavaFileObject.Kind.SOURCE) {
            @Override public CharSequence getCharContent(boolean ignoreErrors) { return source; }
        };
        var bytes = new ByteArrayOutputStream();
        var compiler = ToolProvider.getSystemJavaCompiler();
        var output = new SimpleJavaFileObject(URI.create("bytes:///Filter.class"), JavaFileObject.Kind.CLASS) {
            @Override public ByteArrayOutputStream openOutputStream() { return bytes; }
        };
        try (var files = new ForwardingJavaFileManager<>(
                compiler.getStandardFileManager(null, Locale.ROOT, StandardCharsets.UTF_8)) {
            @Override public JavaFileObject getJavaFileForOutput(Location location, String className,
                    JavaFileObject.Kind kind, FileObject sibling) {
                if (!className.equals(NAME) || kind != JavaFileObject.Kind.CLASS)
                    throw new AssertionError("Unexpected output " + className);
                return output;
            }
        }) {
            if (!compiler.getTask(null, files, null, List.of("-proc:none", "-g:source,lines", "-Werror"),
                    null, List.of(spec)).call()) throw new AssertionError("javac rejected generated source");
        }
        return bytes.toByteArray();
    }

    private static byte[] asm(int n) {
        var cw = new ClassWriter(ClassWriter.COMPUTE_FRAMES);
        cw.visit(Opcodes.V25, TYPE_FLAGS, NAME.replace('.', '/'), null, "java/lang/Object", null);
        cw.visitSource(SOURCE, null);
        var mv = cw.visitMethod(METHOD_FLAGS, METHOD, TYPE.descriptorString(), null, null);
        mv.visitCode();
        var missing = new Label();
        var labels = new Label[n];
        Arrays.setAll(labels, i -> new Label());
        if (n > 0) {
            mv.visitVarInsn(Opcodes.ILOAD, 0);
            mv.visitTableSwitchInsn(0, n - 1, missing, labels);
        }
        for (int i = 0; i < n; ++i) {
            mv.visitLabel(labels[i]);
            mv.visitLineNumber(5 + i, labels[i]);
            mv.visitVarInsn(Opcodes.ILOAD, 1);
            mv.visitIntInsn(token(i) <= 127 ? Opcodes.BIPUSH : Opcodes.SIPUSH, token(i));
            mv.visitInsn(Opcodes.IADD);
            mv.visitInsn(Opcodes.IRETURN);
        }
        mv.visitLabel(missing);
        mv.visitLineNumber(5 + n, missing);
        mv.visitInsn(Opcodes.ICONST_M1);
        mv.visitInsn(Opcodes.IRETURN);
        mv.visitMaxs(0, 0);
        mv.visitEnd();
        cw.visitEnd();
        return cw.toByteArray();
    }

    private static byte[] standard(int n) {
        return ClassFile.of().build(ClassDesc.of(NAME), clazz -> {
            clazz.withFlags(TYPE_FLAGS)
                .with(java.lang.classfile.attribute.SourceFileAttribute.of(SOURCE))
                .withMethodBody(METHOD, SIGNATURE, METHOD_FLAGS, code -> {
                    var missing = code.newLabel();
                    var cases = new ArrayList<SwitchCase>(n);
                    for (int i = 0; i < n; ++i) cases.add(SwitchCase.of(i, code.newLabel()));
                    if (n > 0) code.iload(0).tableswitch(0, n - 1, missing, cases);
                    for (int i = 0; i < n; ++i) {
                        code.labelBinding(cases.get(i).target()).lineNumber(5 + i)
                            .iload(1).loadConstant(token(i)).iadd().ireturn();
                    }
                    code.labelBinding(missing).lineNumber(5 + n).iconst_m1().ireturn();
                });
        });
    }

    private static final class Loader extends ClassLoader {
        MethodHandle install(byte[] bytes) throws ReflectiveOperationException {
            Class<?> type = defineClass(NAME, bytes, 0, bytes.length);
            return MethodHandles.publicLookup().findStatic(type, METHOD, TYPE);
        }
    }

    @FunctionalInterface
    private interface Emitter {
        byte[] build(int n) throws IOException;
    }

    private static Variant variant(String mode, String name, Emitter emitter, int n) throws Throwable {
        byte[] bytes = emitter.build(n);
        if (!Arrays.equals(bytes, emitter.build(n))) throw new AssertionError("Unstable " + name);
        var errors = ClassFile.of().verify(bytes);
        if (!errors.isEmpty()) throw new AssertionError(errors);
        MethodHandle call = new Loader().install(bytes);
        for (int id = -1; id <= n; id++) {
            for (int v : new int[] {0, -1, 19, Integer.MAX_VALUE, Integer.MIN_VALUE}) {
                int expected = id < 0 || id >= n ? -1 : v + token(id);
                if ((int) call.invokeExact(id, v) != expected)
                    throw new AssertionError(name + " id=" + id + " value=" + v);
            }
        }
        System.out.println("ADAPTER " + n + " " + name + " " + bytes.length);
        return switch (mode) {
            case "build" -> new Variant(name, count -> {
                long checksum = 0;
                for (int i = 0; i < count; ++i) {
                    generated = emitter.build(n);
                    checksum += generated[3] & 255;
                }
                return checksum;
            });
            case "load" -> new Variant(name, count -> {
                long checksum = 0;
                for (int i = 0; i < count; ++i) {
                    MethodHandle handle = new Loader().install(bytes);
                    checksum += (int) handle.invokeExact(i, ++input);
                }
                return checksum;
            });
            case "call" -> new Variant(name, count -> {
                int value = ++input;
                long checksum = 0;
                for (int i = 0; i < count; ++i) {
                    value = value * 1664525 + 1013904223;
                    int id = (value >>> 1) % (n + 1);
                    checksum += (int) call.invokeExact(id, value);
                }
                return checksum;
            });
            default -> throw new IllegalArgumentException("Expected build, load or call");
        };
    }

    public static void main(String[] args) throws Throwable {
        boolean checkOnly = args.length == 1 && args[0].equals("verify");
        if (checkOnly) args = new String[] {"call", "0", "1", "255", "1024"};
        if (args.length < 2) throw new IllegalArgumentException("Expected mode and adapter sizes");
        int checked = 0;
        String mode = args[0];
        for (int i = 1; i < args.length; ++i) {
            int n = Integer.parseInt(args[i]);
            if (n < 0 || n > 1024) throw new IllegalArgumentException("Expected 0 to 1024 cases");
            var methods = new Variant[] {
                variant(mode, "javac", AdapterGeneration::javac, n),
                variant(mode, "asm", AdapterGeneration::asm, n),
                variant(mode, "classfile", AdapterGeneration::standard, n)
            };
            checked += methods.length;
            if (!checkOnly) Meter.compareReset("adapter/" + mode + "/" + n,
                mode.equals("call") ? 256 : 1, () -> input = 611, methods);
        }
        if (checkOnly) System.out.println("RF_CHECK AdapterGeneration " + checked);
    }
}
