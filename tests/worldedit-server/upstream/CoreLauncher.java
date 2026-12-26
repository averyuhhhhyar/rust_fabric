package dev.rustfabric.worldedit.replay;

import com.google.gson.Gson;
import com.google.gson.GsonBuilder;
import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import java.util.concurrent.ConcurrentLinkedQueue;
import org.junit.platform.engine.TestExecutionResult;
import org.junit.platform.engine.discovery.DiscoverySelectors;
import org.junit.platform.launcher.Launcher;
import org.junit.platform.launcher.TestExecutionListener;
import org.junit.platform.launcher.TestIdentifier;
import org.junit.platform.launcher.TestPlan;
import org.junit.platform.launcher.core.LauncherDiscoveryRequestBuilder;
import org.junit.platform.launcher.core.LauncherFactory;
import org.junit.platform.launcher.listeners.SummaryGeneratingListener;

/** Isolate discovery by outer class so one missing type cannot hide other runnable suites. */
public final class CoreLauncher {
    private static final Gson JSON = new GsonBuilder().disableHtmlEscaping().create();

    private CoreLauncher() {}

    private record Problem(String id, String cause) {}
    private record Case(String id, String name, String state) {}
    private record Report(String suite, long found, List<Case> cases, List<Problem> failures) {}

    public static void main(String[] args) throws IOException {
        try (var output = Files.newBufferedWriter(Path.of("suites.jsonl"));
             var session = LauncherFactory.openSession()) {
            for (String name : args) {
                output.write(JSON.toJson(run(session.getLauncher(), name)));
                output.newLine();
                output.flush();
            }
        }
    }

    private static Report run(Launcher launcher, String name) {
        var listener = new SummaryGeneratingListener();
        var failures = new ArrayList<Problem>();
        var cases = new ConcurrentLinkedQueue<Case>();
        var recorder = new TestExecutionListener() {
            private volatile TestPlan plan;

            @Override
            public void testPlanExecutionStarted(TestPlan testPlan) {
                plan = testPlan;
            }

            @Override
            public void executionFinished(TestIdentifier test, TestExecutionResult result) {
                record(test, result.getStatus().name());
            }

            @Override
            public void executionSkipped(TestIdentifier test, String reason) {
                record(test, "SKIPPED");
                // A disabled container suppresses callbacks for its discovered children.
                if (test.isContainer()) {
                    for (var child : plan.getDescendants(test)) record(child, "SKIPPED");
                }
            }

            private void record(TestIdentifier test, String state) {
                if (test.isTest()) cases.add(new Case(test.getUniqueId(), test.getDisplayName(), state));
            }
        };
        try {
            var request = LauncherDiscoveryRequestBuilder.request()
                .selectors(DiscoverySelectors.selectClass(name))
                .build();
            launcher.execute(request, listener, recorder);
        } catch (RuntimeException | LinkageError error) {
            error.printStackTrace();
            failures.add(new Problem(name, error.toString()));
            return new Report(name, 0, List.copyOf(cases), failures);
        }
        var summary = listener.getSummary();
        for (var failure : summary.getFailures()) {
            var error = failure.getException();
            error.printStackTrace();
            failures.add(new Problem(failure.getTestIdentifier().getUniqueId(), error.toString()));
        }
        return new Report(name, summary.getTestsFoundCount(), List.copyOf(cases), failures);
    }
}
