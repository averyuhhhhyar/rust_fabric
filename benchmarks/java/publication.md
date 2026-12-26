# Publication of subscriptions and ready work

```sh
cargo test -p cargo-fabric checked_tick_publication -- --ignored --nocapture
```

The checked release fixture loads its unchanged adapter. In one JVM a reader watches the actual native count word while the game thread appends 136 callbacks from the first. It checks that each published count admits a complete prefix of the subscription layout. In the other JVM two independent queues publish ready work to the same event. A metadata-only observer reads with the adapter's acquire operation. The game thread checks worker completions and cancellation through the generated adapter. The queue probes include immediate Tokio futures and Rayon jobs. These checks exercise the path that a Java-only happens-before model cannot cover. They test the current JVM, CPU and fixture. They do not establish cross-platform memory ordering on all hardware.

A Linux x86-64 run on Temurin 25.0.5.1 observed 137 registrations, 10,000 delivered results and 150,272 separate metadata reads. The number of reads depends on scheduling. The test checks actual readiness and delivery, with a deadline for stalled publication. It never expects that exact read count. The second game tick after each drain catches duplicate delivery. Java workers inspect only metadata. The mock player, client and server remain on their originating thread.

The fixture uses the actual packaged bridge. The existing event tests still instrument selected copies to count transitions, and the separate full-API samples test uses its own packaged adapter. JNI checking stays enabled in all of these JVMs. Run the dedicated and client game tests separately for lifecycle and renderer coverage.
