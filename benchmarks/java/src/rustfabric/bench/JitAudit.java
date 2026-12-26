package rustfabric.bench;

import com.chrisnewland.jitwatch.core.IJITListener;
import com.chrisnewland.jitwatch.model.IMetaMember;
import com.chrisnewland.jitwatch.model.JITEvent;
import com.chrisnewland.jitwatch.parser.hotspot.HotSpotLogParser;
import java.io.File;
import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.HashSet;
import java.util.Locale;

/** Read one real HotSpot compilation log through JITWatch, without starting a UI. */
public final class JitAudit implements IJITListener {
    private boolean started, finished;
    private int warnings;

    @Override public void handleReadStart() { started = true; }
    @Override public void handleReadComplete() { finished = true; }
    @Override public void handleJITEvent(JITEvent event) {}
    @Override public void handleLogEntry(String entry) {}
    @Override public void handleErrorEntry(String entry) {
        ++warnings;
        System.err.println(entry);
    }

    private void extract(File source, Path target, String prefix) throws IOException {
        var parser = new HotSpotLogParser(this);
        parser.processLogFile(source, (title, message) -> {
            throw new IllegalStateException(title + " " + message);
        });
        if (!started || !finished) throw new IOException("Incomplete JITWatch parse");
        var model = parser.getModel();
        var seen = new HashSet<IMetaMember>();
        int rows = 0;
        try (var out = Files.newBufferedWriter(target)) {
            out.write("method\tparameters\tid\tcompiler\ttier\tosr\tbytecode\tnative\tms\n");
            for (var event : model.getEventListCopy()) {
                var method = event.getEventMember();
                if (method == null || !method.getFullyQualifiedMemberName().startsWith(prefix)
                        || !seen.add(method)) continue;
                for (var c : method.getCompilations()) {
                    if (c.isFailed() || c.getTagNMethod() == null || c.getTagTaskDone() == null) continue;
                    out.write(String.format(Locale.ROOT, "%s\t%s\t%s\t%s\t%d\t%b\t%d\t%d\t%d%n",
                        method.getFullyQualifiedMemberName(), String.join(",", method.getParamTypeNames()),
                        c.getCompileID(), c.getCompiler(), c.getLevel(), c.isOSR(), c.getBytecodeSize(),
                        c.getNativeSize(), c.getCompilationDuration()));
                    ++rows;
                }
            }
        }
        System.out.printf(Locale.ROOT, "%d completed compilations under %s, %d parser warnings%n",
            rows, prefix, warnings);
        if (rows == 0) throw new IOException("No matching compiled methods");
    }

    public static void main(String[] args) throws IOException {
        new JitAudit().extract(new File(args[0]), Path.of(args[1]), args[2]);
    }
}
