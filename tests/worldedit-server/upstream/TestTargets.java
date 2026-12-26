import com.sun.source.tree.ClassTree;
import com.sun.source.tree.IdentifierTree;
import com.sun.source.tree.ImportTree;
import com.sun.source.tree.MemberReferenceTree;
import com.sun.source.tree.MemberSelectTree;
import com.sun.source.tree.MethodTree;
import com.sun.source.tree.NewClassTree;
import com.sun.source.util.JavacTask;
import com.sun.source.util.TreePathScanner;
import com.sun.source.util.Trees;
import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.List;
import java.util.Set;
import java.util.TreeSet;
import javax.lang.model.element.Element;
import javax.lang.model.element.TypeElement;
import javax.lang.model.util.Elements;
import javax.lang.model.util.Types;
import javax.tools.Diagnostic;
import javax.tools.DiagnosticCollector;
import javax.tools.JavaFileObject;
import javax.tools.ToolProvider;

/** Ask javac which methods and fields the pinned test sources actually reference. */
final class TestTargets extends TreePathScanner<Void, Void> {
    private static final Set<String> TESTS = Set.of("Test", "ParameterizedTest", "TestFactory", "Property");
    private final Trees trees;
    private final Elements elements;
    private final Types types;
    private final Set<String> rows = new TreeSet<>();
    private String owner;
    private String method = "<fixture>";

    private TestTargets(JavacTask task) {
        trees = Trees.instance(task);
        elements = task.getElements();
        types = task.getTypes();
    }

    public static void main(String[] args) throws IOException {
        if (args.length != 2) throw new IllegalArgumentException("Expected source and report directories");
        Path source = Path.of(args[0]);
        Path output = Path.of(args[1]);
        var compiler = ToolProvider.getSystemJavaCompiler();
        var diagnostics = new DiagnosticCollector<JavaFileObject>();
        try (var files = compiler.getStandardFileManager(diagnostics, null, null);
             var paths = Files.walk(source)) {
            var sources = paths.filter(p -> p.toString().endsWith(".java")).sorted().toList();
            var options = List.of("-proc:none", "-classpath", Files.readString(output.resolve("compile.txt")));
            var task = (JavacTask) compiler.getTask(null, files, diagnostics, options, null,
                files.getJavaFileObjectsFromPaths(sources));
            var units = task.parse();
            task.analyze();
            var errors = diagnostics.getDiagnostics().stream()
                .filter(d -> d.getKind() == Diagnostic.Kind.ERROR).toList();
            if (!errors.isEmpty()) throw new IllegalStateException(errors.toString());
            var scanner = new TestTargets(task);
            for (var unit : units) scanner.scan(unit, null);
            Files.write(output.resolve("targets.tsv"), scanner.rows);
        }
    }

    @Override
    public Void visitImport(ImportTree tree, Void unused) {
        return null; // Resolve uses at their call sites, including statically imported members.
    }

    @Override
    public Void visitClass(ClassTree tree, Void unused) {
        String previous = owner;
        var type = (TypeElement) trees.getElement(getCurrentPath());
        owner = elements.getBinaryName(type).toString();
        super.visitClass(tree, unused);
        owner = previous;
        return null;
    }

    @Override
    public Void visitMethod(MethodTree tree, Void unused) {
        String previous = method;
        method = tree.getName().toString();
        for (var annotation : tree.getModifiers().getAnnotations()) {
            String type = annotation.getAnnotationType().toString();
            if (TESTS.contains(type)) add("test", type);
        }
        super.visitMethod(tree, unused);
        method = previous;
        return null;
    }

    private void add(String kind, String detail) {
        rows.add(String.join("\t", owner, method, kind, detail));
    }

    private void member() {
        Element symbol = trees.getElement(getCurrentPath());
        if (owner == null || symbol == null) return;
        Element enclosing = symbol instanceof TypeElement ? symbol : symbol.getEnclosingElement();
        if (!(enclosing instanceof TypeElement type) || trees.getPath(type) != null) return;
        String name = elements.getBinaryName(type).toString();
        if (!name.startsWith("com.sk89q.")) return;
        if (symbol instanceof TypeElement) {
            add("type", name);
        } else {
            add("member", name + "#" + symbol.getSimpleName() + " " + types.erasure(symbol.asType()));
        }
    }

    @Override
    public Void visitIdentifier(IdentifierTree tree, Void unused) {
        member();
        return super.visitIdentifier(tree, unused);
    }

    @Override
    public Void visitNewClass(NewClassTree tree, Void unused) {
        member();
        return super.visitNewClass(tree, unused);
    }

    @Override
    public Void visitMemberReference(MemberReferenceTree tree, Void unused) {
        member();
        return super.visitMemberReference(tree, unused);
    }

    @Override
    public Void visitMemberSelect(MemberSelectTree tree, Void unused) {
        member();
        return super.visitMemberSelect(tree, unused);
    }
}
