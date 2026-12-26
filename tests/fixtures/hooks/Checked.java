import dev.example.Calculator;
import java.util.concurrent.CompletableFuture;

final class Checked {
    public static void main(String[] args) {
        try {
            Calculator.panicTest();
            throw new AssertionError("missing Java exception");
        } catch (RuntimeException expected) {
            if (Calculator.sum(4, 2) != 6) throw new AssertionError("failed recovery");
        }
        try {
            Calculator.require(false);
            throw new AssertionError("uncaught Panama panic");
        } catch (IllegalStateException expected) {
            Calculator.require(Calculator.answer() == 42);
        }
        var workers = new CompletableFuture<?>[8];
        for (int i = 0; i < workers.length; ++i) {
            workers[i] = CompletableFuture.runAsync(() -> {
                for (int n = 0; n < 512; ++n) {
                    if (Calculator.roundTrip(-n) != n || Calculator.sum(1L, n) != n + 1L
                        || !Calculator.label("値", n, "🙂").equals("値" + n + "🙂")
                        || Calculator.product(n, -123456789) != -123456789L * n
                        || Calculator.batch(new int[]{n, Integer.MAX_VALUE}, 2, new byte[]{-8}) != 2147483641L + n
                        || Calculator.batch(new int[0], n, new byte[0]) != n
                        || Calculator.positive(true, n) != (n > 0)
                        || Calculator.positive(false, n)) {
                        throw new AssertionError("bad callback");
                    }
                }
            });
        }
        CompletableFuture.allOf(workers).join();
        System.out.println("4096 concurrent checked hook calls passed");
    }
}
