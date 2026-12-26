package rustfabric.bench;

import java.io.IOException;
import java.lang.classfile.ClassFile;
import java.lang.classfile.Instruction;
import java.lang.classfile.attribute.CodeAttribute;
import java.lang.classfile.instruction.InvokeInstruction;
import java.nio.file.Path;
import java.util.zip.ZipFile;

/**
 * Examine generated adapters without defining them or loading a native mod.
 * Counts refer to bytecode sites. Only a runtime profile can establish cost.
 */
public final class Audit {
    private Audit() {}

    public static void main(String... paths) throws IOException {
        if (paths.length == 0) throw new IllegalArgumentException("Specify a mod JAR");
        System.out.println("jar\tclass\tbytes\tmethod\tdescriptor\tcode\tnew\tarray\tinvokedynamic"
            + "\tboxing\tstrings\treflect\tmethodHandle\tnative\tmonitor");
        for (String path : paths) {
            try (var zip = new ZipFile(path)) {
                var entries = zip.entries();
                while (entries.hasMoreElements()) {
                    var entry = entries.nextElement();
                    if (!entry.getName().endsWith(".class")) continue;
                    try (var stream = zip.getInputStream(entry)) {
                        inspect(Path.of(path).getFileName(), stream.readAllBytes());
                    }
                }
            }
        }
    }

    private static void inspect(Path jar, byte[] bytes) {
        var model = ClassFile.of().parse(bytes);
        var owner = model.thisClass().asInternalName();
        for (var method : model.methods()) {
            int length = 0;
            int objects = 0, arrays = 0, indy = 0, boxes = 0, strings = 0;
            int reflection = 0, handles = 0, monitors = 0;
            var flags = method.flags();
            if (flags.has(java.lang.reflect.AccessFlag.SYNCHRONIZED)) ++monitors;
            if (method.code().orElse(null) instanceof CodeAttribute code) {
                length = code.codeLength();
                for (var element : code) {
                    if (!(element instanceof Instruction ins)) continue;
                    switch (ins.opcode()) {
                        case NEW -> ++objects;
                        case ANEWARRAY, NEWARRAY, MULTIANEWARRAY -> ++arrays;
                        case INVOKEDYNAMIC -> ++indy;
                        case MONITORENTER -> ++monitors;
                        default -> {}
                    }
                    if (ins instanceof InvokeInstruction invoke) {
                        String type = invoke.owner().asInternalName();
                        String name = invoke.name().stringValue();
                        if (name.equals("valueOf") && boxed(type)
                                && invoke.type().stringValue().charAt(2) == ')') ++boxes;
                        if ((type.equals("java/lang/String") && name.equals("getBytes"))
                                || name.equals("getString") || name.equals("toString")) ++strings;
                        if (type.startsWith("java/lang/reflect/")
                                || type.equals("java/lang/invoke/MethodHandles$Lookup")
                                || type.equals("java/lang/Class") && name.startsWith("getDeclared")) {
                            ++reflection;
                        }
                        if (type.equals("java/lang/invoke/MethodHandle") && name.startsWith("invoke")) {
                            ++handles;
                        }
                    }
                }
            }
            System.out.printf("%s\t%s\t%d\t%s\t%s\t%d\t%d\t%d\t%d\t%d\t%d\t%d\t%d\t%d\t%d%n",
                jar, owner, bytes.length, method.methodName().stringValue(),
                method.methodType().stringValue(), length, objects, arrays, indy, boxes, strings,
                reflection, handles, flags.has(java.lang.reflect.AccessFlag.NATIVE) ? 1 : 0, monitors);
        }
    }

    private static boolean boxed(String owner) {
        return switch (owner) {
            case "java/lang/Integer", "java/lang/Long", "java/lang/Float", "java/lang/Double",
                 "java/lang/Short", "java/lang/Character", "java/lang/Byte", "java/lang/Boolean" -> true;
            default -> false;
        };
    }
}
