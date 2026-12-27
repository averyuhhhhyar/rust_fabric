package rustfabric.stress;

import org.openjdk.jcstress.annotations.Actor;
import org.openjdk.jcstress.annotations.Expect;
import org.openjdk.jcstress.annotations.JCStressTest;
import org.openjdk.jcstress.annotations.Outcome;
import org.openjdk.jcstress.annotations.State;
import org.openjdk.jcstress.annotations.Arbiter;
import org.openjdk.jcstress.infra.results.III_Result;
import java.lang.invoke.MethodHandles;
import java.lang.invoke.VarHandle;

/** No callback can consume the final permit twice. */
@JCStressTest
@Outcome(id = {"1, 0, 1", "0, 1, 1"}, expect = Expect.ACCEPTABLE, desc = "One successful claim")
@Outcome(expect = Expect.FORBIDDEN, desc = "Double admission, missed claim or lost accounting")
@State
public class SinglePermit {
    private static final VarHandle BUSY;
    static {
        try {
            BUSY = MethodHandles.lookup().findVarHandle(SinglePermit.class, "busy", int.class);
        } catch (ReflectiveOperationException ex) {
            throw new ExceptionInInitializerError(ex);
        }
    }

    private int busy;

    @Actor
    public void producerA(III_Result result) {
        result.r1 = BUSY.compareAndSet(this, 0, 1) ? 1 : 0;
    }

    @Actor
    public void producerB(III_Result result) {
        result.r2 = BUSY.compareAndSet(this, 0, 1) ? 1 : 0;
    }

    @Arbiter
    public void release(III_Result result) {
        result.r3 = (int) BUSY.getAndSet(this, 0);
    }
}
