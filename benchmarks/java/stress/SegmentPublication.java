package rustfabric.stress;

import org.openjdk.jcstress.annotations.Actor;
import org.openjdk.jcstress.annotations.Expect;
import org.openjdk.jcstress.annotations.JCStressTest;
import org.openjdk.jcstress.annotations.Outcome;
import org.openjdk.jcstress.annotations.State;
import org.openjdk.jcstress.annotations.Arbiter;
import org.openjdk.jcstress.infra.results.I_Result;
import java.lang.foreign.Arena;
import java.lang.foreign.MemorySegment;
import java.lang.invoke.VarHandle;
import static java.lang.foreign.ValueLayout.JAVA_INT;

/** A read-only borrowed view of an aligned, independently owned native span. */
@JCStressTest
@Outcome(id = {"-1", "42"}, expect = Expect.ACCEPTABLE, desc = "Unpublished or fully published")
@Outcome(expect = Expect.FORBIDDEN, desc = "Published a partially initialized value")
@State
public class SegmentPublication {
    private static final VarHandle WORD = JAVA_INT.varHandle();
    private final Arena owner = Arena.ofShared();
    private final MemorySegment out = owner.allocate(128, 64);
    private final MemorySegment in = out.asReadOnly();

    @Actor
    public void publish() {
        out.set(JAVA_INT, 64, 42);
        WORD.setRelease(out, 0L, 1);
    }

    @Actor
    public void observe(I_Result result) {
        result.r1 = (int) WORD.getAcquire(in, 0L) == 1 ? in.get(JAVA_INT, 64) : -1;
    }

    @Arbiter
    public void release() {
        owner.close();
    }
}
