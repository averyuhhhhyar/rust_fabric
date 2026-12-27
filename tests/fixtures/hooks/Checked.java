import dev.example.Calculator;
import java.util.concurrent.CompletableFuture;

final class Checked {
    private static void checkVarargs() {
        String[] names = {"first", null};
        var view = (java.util.List<?>) Calculator.listView(names);
        names[0] = "changed";
        if (view.size() != 2 || view.get(0) != names[0] || view.get(1) != null
                || !((java.util.List<?>) Calculator.listView(new Object[0])).isEmpty()) {
            throw new AssertionError("Arrays.asList must retain the supplied array");
        }
        int[] numbers = {5, 0, -2};
        var stream = (java.util.stream.IntStream) Calculator.stream(numbers);
        if (!java.util.Arrays.equals(stream.toArray(), numbers)) {
            throw new AssertionError("IntStream.of(int...) must receive the array");
        }
    }

    public static void main(String[] args) {
        checkVarargs();
        // Lone surrogates and NUL are legal Java code units. Preserve identity
        // without a UTF-8 round trip, including a null reference.
        String left = new String(new char[]{0, 0xd800, 'A', 0xd83d});
        String right = new String(new char[]{0xde00, 0xdfff});
        if (Calculator.identity(left) != left || Calculator.identity(null) != null
                || !Calculator.join(left, right).equals(left + right)) {
            throw new AssertionError("Lost Java string reference or UTF-16 units");
        }
        for (char ch : new char[]{0, 0xd800, 0xdfff, 0xffff}) {
            if (!Calculator.codeUnit(ch).equals(String.valueOf(ch))) {
                throw new AssertionError("Changed UTF-16 code unit " + (int)ch);
            }
        }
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
