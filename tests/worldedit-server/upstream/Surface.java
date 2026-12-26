package dev.rustfabric.worldedit.replay;

import com.google.gson.Gson;
import java.io.IOException;
import java.lang.classfile.ClassFile;
import java.lang.reflect.Modifier;
import java.nio.file.Path;
import java.util.TreeSet;
import java.util.jar.JarFile;

/** Direct declarations only. Read class headers and JVM descriptors without loading game classes. */
public final class Surface {
    private Surface() {}

    private static final int LINKAGE_FLAGS = Modifier.PUBLIC | Modifier.PROTECTED | Modifier.FINAL
        | Modifier.ABSTRACT | Modifier.STATIC | Modifier.INTERFACE;

    private static boolean visible(int flags) {
        return Modifier.isPublic(flags) || Modifier.isProtected(flags);
    }

    public static void main(String[] args) throws IOException {
        var classes = ClassFile.of();
        var members = new TreeSet<String>();
        try (var jar = new JarFile(Path.of(args[0]).toFile())) {
            for (var entry : jar.stream().toList()) {
                String path = entry.getName();
                if (!path.startsWith("com/sk89q/") || !path.endsWith(".class")) continue;
                try (var stream = jar.getInputStream(entry)) {
                    var model = classes.parse(stream.readAllBytes());
                    int flags = model.flags().flagsMask();
                    if (!visible(flags)) continue;
                    String name = model.thisClass().asInternalName();
                    String superclass = model.superclass().map(p -> p.asInternalName()).orElse("");
                    members.add(name + " class " + superclass + " " + (flags & LINKAGE_FLAGS));
                    for (var iface : model.interfaces()) {
                        members.add(name + " implements " + iface.asInternalName());
                    }
                    for (var field : model.fields()) {
                        int mask = field.flags().flagsMask();
                        if (visible(mask)) {
                            members.add(name + " field " + field.fieldName().stringValue() + " "
                                + field.fieldType().stringValue() + " " + (mask & LINKAGE_FLAGS));
                        }
                    }
                    for (var method : model.methods()) {
                        int mask = method.flags().flagsMask();
                        if (visible(mask)) {
                            members.add(name + " method " + method.methodName().stringValue() + " "
                                + method.methodType().stringValue() + " " + (mask & LINKAGE_FLAGS));
                        }
                    }
                }
            }
        }
        System.out.println(new Gson().toJson(members));
    }
}
