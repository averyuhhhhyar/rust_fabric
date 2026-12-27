# Event builders

Use a builder when a callback only matters at certain times. The existing `register` form still handles every tick. This example selects the survival inventory at entry and avoids a Rust-side open flag.

```rust
use fabric::client::event::ClientTickEvents;
use fabric::event::filter::{Player, Screen};
use fabric::minecraft::client::gui::InventoryScreen;

ClientTickEvents::END_CLIENT_TICK
    .require_player()
    .when(Screen::is::<InventoryScreen>())
    .on_enter()
    .snapshot(Player::inventory())
    .register(|items| {
        for (slot, stack) in items.iter().enumerate() {
            if !stack.is_empty() {
                println!("Slot {slot}: {} x{}", stack.name(), stack.count());
            }
        }
        Ok(())
    });
```

Use the marker `fabric::event::filter::Screen` for a generated predicate. If you already have a borrowed GUI screen during a callback, its `screen.is::<T>()?` method performs a live check. The first form lets the adapter reject ticks before calling Rust. The second makes sense for a decision based on a change you just applied.

## Choose a tick source

Use `ClientTickEvents` from `fabric::client::event` or `ServerTickEvents` from `fabric::event`. Start and end ticks of a client, server or level support frequency, limit and cooldown controls. Client ticks that receive `Minecraft` additionally support player, world, screen, connection, focus, dimension and transition tests. Unsupported methods are absent from the corresponding type.

```rust
use fabric::client::event::ClientTickEvents;
use fabric::event::{ServerTickEvents, filter::{Overworld, Player}};

ServerTickEvents::END_SERVER_TICK.every::<100>().register_local(|server| {
    let _ = server;
    Ok(())
});

ClientTickEvents::END_CLIENT_TICK
    .require_player()
    .require_world()
    .in_dimension::<Overworld>()
    .while_focused()
    .when(Player::is_sneaking() & Player::is_on_ground() & !Player::is_in_water())
    .unless(Player::is_spectator() | Player::is_creative())
    .every::<20>()
    .offset::<3>()
    .register_local(|client| {
        let id = client.player().id()?;
        let world = client.world();
        let _ = (id, world);
        Ok(())
    });
```

The client view dereferences to `Minecraft`. A call to `require_player()` adds an infallible `player()` reference. A call to `require_world()` adds a `world()` reference. Both use the objects captured by Java at the start of this event. If a preceding callback replaces the player, the old reference remains valid until the event ends. Its fields can still change. To retain data after dispatch, copy the fields you need into owned Rust values.

## Combine predicates

- Chain `when` clauses for a conjunction. Use `&`, `|`, `!` and parentheses inside a clause. The generated predicates evaluate in short-circuit order.
- Player tests include `is_sneaking`, `is_sprinting`, `is_on_ground`, `is_in_water`, `is_creative` and `is_spectator`. Each positive player test rejects a missing player. Negating one can admit a missing player. Add `require_player()` when the callback needs that player.
- `singleplayer()` requires a client world and a local integrated server. `multiplayer()` requires a client world with no local integrated server. `in_dimension::<Overworld>()`, `in_dimension::<Nether>()` and `in_dimension::<TheEnd>()` compare the active level's key.
- For a runtime setting use `.when_rust(move |client| Ok(enabled.load(Ordering::Acquire)))` after the static filter. Put cheap static checks first. The runtime test receives the same captured input as the callback. It runs in Rust after Java decides to dispatch and counts towards the selected timing budget.

### Check a server deadline in Java

Use a declared Java predicate when the earliest useful test lives in your mod’s JVM state. For example, a cache can check whether its next refresh is due on the server that fired the event. Supply a public class through the mod’s `java-sources` or `java-classes` directory with a `public static boolean due(net.minecraft.server.MinecraftServer server)` method. The packager checks the exact descriptor. The generated adapter calls the method directly on the current server thread.

```rust
use fabric::event::{ServerTickEvents, filter::ServerTickPredicate};

struct Maintenance;
impl ServerTickPredicate for Maintenance {
    const CLASS: &'static str = "org.example.Maintenance";
    const METHOD: &'static str = "due";
}

ServerTickEvents::END_SERVER_TICK.when_java::<Maintenance>()
    .register_local(|server| {
        // Perform owner-thread work for this server.
        let _ = server;
        Ok(())
    });
```

Use a read-only test. Store deadlines separately for each server, clear them when that server stops and check ownership again before applying results. A false test suppresses this registration. Other listeners, including ready work queues, remain independent. Repeated tests of the same method share the first result for one invocation. A nested tick evaluates it afresh. If the test throws, the exception propagates and this invocation skips dispatch.

## Timing semantics

Builder order expresses a policy. Java advances it in the following sequence on each source tick.

1. Select this event's owner by identity on the game thread. A client player or level replacement clears that owner's timer and change history. Missing required objects reject the tick.
2. Advance the frequency phase and the cooldown. `every::<N>()` selects ticks N, 2N and so on. `offset::<K>()` selects ticks whose remainder is K and must follow `every` with K below N. The phase resets at N and never relies on Minecraft's wrapping tick counter.
3. Test the combined condition. `debounce::<N>()` alone requires N consecutive positive observations. With an edge it accepts each new state after N consecutive observations. The initial state is false. `on_enter()` selects false to true, `on_exit()` true to false and `on_change()` either edge. With `require_player()`, `on_exit()` only fires while the same player and world remain present. Losing or replacing that player clears the history without emitting an exit. Use a disconnect handler to release session resources.
4. `require_player().changed(Player::selected_slot())` compares the selected inventory slot with the preceding tick. The other selectors are `block_position()`, `chunk_position()`, `position()`, `velocity()` and `health()`. The first observation establishes a baseline. Listeners watching the same value share its first read on each tick. Each registration tracks its own baseline and delivery limits. A nested tick takes its own sample.
5. Apply frequency and cooldown to the result. Edges and changes observe off-phase ticks too. A filtered-out edge is consumed. `skip::<N>()` discards the first N remaining matches. `take::<N>()` stops after N delivered matches. `once()` means `take::<1>()`. `cooldown::<N>()` keeps successful matches at least N source ticks apart.

Use `.require_player().changed(Player::health()).snapshot(Player::health())` to update a health display after damage or healing. Use `.changed(Player::position())` for movement within a block or `.changed(Player::velocity())` for changes in delta movement. A snapshot of the same field reuses the value that triggered the change. Each of the three vector components compares its exact `f64` bits, and health compares its `f32` bits. Positive and negative zero differ. A repeated NaN with the same bits is unchanged.

Counts are positive `u32` constants, except that zero is valid for an offset. Duplicate limits, conflicting transitions and out-of-range offsets fail during compilation. A single filter may use up to 239 bytes of discovery metadata. Move unusually long or runtime-dependent tails to a Rust guard.

A screen resize or resource reload that keeps the same matching screen type does not create another entry. After a tick without that screen, reopening it creates a fresh entry. Disconnects, world changes, server changes and player replacements establish a new client context. Level ticks have independent state per level and server ticks per server. Callbacks registered while another callback runs do not join the current invocation. Their first eligible invocation starts from a fresh history. Listener removal is currently unsupported.

### Nested events

Each invocation captures its player, level and current registration count before selecting listeners. A predicate getter supplied by another mod can fire a nested tick. That tick completes synchronously with a fresh predicate cache and eligibility mask. Within one session a slot reserves its phase when visited. It commits the observed transition and remaining delivery budget after its getters return. Thus a nested tick can see an earlier slot's committed transition while the current slot still waits for a getter. A nested match may consume the last delivery of `once()` or start a cooldown before the outer getter returns. The outer selection checks those limits again.

A new player or world observed by a nested tick starts its own session. Completing the interrupted selection with its captured values cannot modify the replacement session's timers. An exception from a Java getter interrupts selection and propagates to its caller. Prior observations and reservations are never rolled back.

## Capture owned fields before dispatch

Place `snapshot(...)` after `require_player()` and all generated tests. Choose a field or a tuple. Inventory slots use the same order and empty-slot markers as `inventory.snapshot()?`. Position and velocity become `[f64; 3]`, health becomes `f32`, and a tuple arrives in the order you wrote.

```rust
use fabric::{client::event::ClientTickEvents, event::filter::Player};

ClientTickEvents::END_CLIENT_TICK
    .require_player()
    .every::<20>()
    .snapshot((Player::position(), Player::velocity(), Player::health()))
    .register_local(|([x, y, z], motion, health)| {
        println!("Player at {x}, {y}, {z} with health {health} and velocity {motion:?}");
        Ok(())
    });
```

Java reads the fields requested by eligible listeners once per event, on the game thread. A change test samples its field during filtering. Java gathers the remaining snapshot fields before the first Rust callback. Several inventory listeners share the resulting immutable Rust allocation. The compiler selects the stack fields the whole mod observes. For example, asking only for slot counts avoids converting display names and enumerating item keys. An empty eligibility mask skips snapshot capture and listener delivery. An earlier callback can change the player or a stack without changing these snapshots. Use a live view when you need the new values.

After filtering, any remaining reads occur in inventory, position, velocity and health order. A modded getter can run more game logic between reads. The tuple records the values returned by those reads. No lock freezes the game during capture. If a getter invokes the same event again, each invocation has separate scratch data. If a getter throws, Java propagates the exception and skips that dispatch.

The bridge places up to three raw numeric words beside the eligibility mask. A larger tuple uses a reusable Java array for the remaining words. Rust copies the words before calling listeners. Inventory data uses one selected byte payload per eligible tick. No listener borrows a JVM array. Live player and world handles are omitted when only snapshot listeners need the guards.

```rust
use fabric::{client::event::ClientTickEvents, event::filter::Player};

ClientTickEvents::END_CLIENT_TICK
    .require_player()
    .changed(Player::selected_slot())
    .snapshot(Player::inventory())
    .ordered()
    .queue::<4>()
    .cancel_on_disconnect()
    .timeout(std::time::Duration::from_secs(2))
    .register_async(|slots| async move {
        let occupied = slots.iter().filter(|stack| !stack.is_empty()).count();
        println!("{occupied} occupied slots");
    })
    .expect("start Tokio");
```

### Bound async work per listener

`register_async` requires the default `async` feature. By default it starts at most one future per registration and drops later inputs while that future runs. Configure an owned snapshot before registering it to change admission. The example processes one inventory at a time and keeps up to four more waiting. Use this pattern when the future will await I/O. For a small synchronous computation like counting slots alone, prefer `register_local` and avoid starting a task.

- `ordered()` limits the registration to one running future. Choose `max_concurrency::<N>()` instead to allow up to N running futures. Concurrent futures can complete out of order.
- `queue::<K>()` keeps up to K additional inputs in arrival order. New inputs are dropped while full. `keep_latest()` replaces the one waiting input with the newest snapshot. `skip_if_busy()` discards an input when all running slots are occupied. Choose one policy per listener.
- `timeout(duration)` starts the timer when execution starts. Time in a queue does not count. A timeout, client stop or opt-in disconnect requests cooperative cancellation. A running poll can finish, and its slot stays occupied until the future is dropped. Verify the session and target again before applying results on the game thread.
- `cancel_on_disconnect()` scopes queued and running inputs to a client connection. Disconnecting one client leaves another client's inputs intact. An outer tick suspended during a nested disconnect cannot submit new work for that retired session. Changing dimensions alone does not request cancellation. When the connection changes, this listener starts fresh timing and change history even if the client keeps the same player and level objects. Other listeners retain their own history until the player or level changes.

Register on the client thread. Fabric can deliver a disconnect on a network thread. Java retires the exact connection before notifying Rust. Joining a replacement connection also requests cancellation of the old work, even if every tick is ineligible or the listener is full. A late disconnect for a previous connection leaves the new one active. Cleanup runs before your lifecycle callbacks, even when a callback fails. Unscoped workers continue across disconnects until client shutdown.

Capacity belongs to a registration across sessions. For example, with `ordered()` a running poll from the old connection can temporarily occupy the only slot. A waiting slot can hold the new session's first input until that poll exits. Dropping a future cannot undo external side effects or cancel independently spawned tasks. Keep the work inside the registered future and validate its target again before applying a result.

By default, Java checks the first 1,024 registration slots before requesting snapshot data. The same check applies to `skip_if_busy()` and `queue::<K>()`. The `keep_latest()` policy always needs a fresh snapshot. Each tick event using these policies adds a 128-byte bitset. The adapter reads one word for an eligible listener. A full listener still advances its edge, cooldown and delivery counters. Rust always checks capacity on submission. Registrations after the first 1,024 can still incur snapshot and dispatch costs while busy. A match may therefore consume a `take` allowance without starting work. Use `register_local` to apply immediate ordered changes on the game thread.

## Where the work runs

The Rust builder is zero-sized unless it carries a runtime timeout. Only a reachable registration leaves a marker in the compiler's discovery library. Cargo Fabric validates the marker, generates a matching Java adapter and assigns a group number in the final Rust library. The proc macro does no downloads. A helper in another module can accept a generic tick. Selection follows the instantiated Rust code even across module boundaries.

```rust
use fabric::client::event::ClientEvent;
use fabric::event::Tick;

fn periodic<const ID: i32>(tick: Tick<ID, ClientEvent>) {
    tick.every::<20>().register(|_| Ok(()));
}
```

Java registers one Fabric adapter for an active event. It reads the group list once during installation. A private read-only native segment exposes a registration count so later registrations can refresh that list even after a long run of rejected ticks. The actual groups are copied under a Rust lock only on setup or refresh. Java never receives a pointer to callback storage.

Register during initialization whenever possible. A synchronous event callback can add the first listener for another event. Server commands, server-thread suggestion providers and PLAY receivers can also activate a server event. Java installs the adapter when the callback returns, even if it raised an exception after registering. A callback that runs before that return cannot rely on the new adapter. Added listeners enter an existing event on a later invocation.

Keep client-local registrations on the client thread. A background task cannot install a new Java adapter by itself. If an asynchronous result changes which events matter, register up front and update state on the owning game thread.

On the Minecraft thread the generated adapter evaluates predicates and timing, using shared primitive flags for repeated tests. It sends the first 64 eligible slots in one word. A reusable array carries extra words for larger sets. Rust snapshots those words before running code that might reenter Java. An empty selection normally skips the native call. If a tick discovers a replacement connection before `JOIN`, the adapter may need one call with an empty mask to cancel the previous connection’s work. This releases capacity even when that work has filled the listener’s queue.

Local callbacks run first in their registration order. One eligible ordinary callback runs inline. Multiple ordinary notification callbacks can use the existing Rayon pool and scoped game-thread reader. Use `register_local` when ordering matters or several writes must stay together. Nested events run inline. Rust never moves a live Java reference to a worker thread.

Fabric can deliver play and configuration `DISCONNECT` on Netty. The same applies to client configuration `INIT` and `START`, and server `BEFORE_CONFIGURE` and `CONFIGURE`. Their `register_local` callbacks require `Send + Sync` on both client and server. Local callbacks run in registration order on Fabric's calling thread before ordinary callbacks. Off the owner thread, live getters, writes, snapshots and raw Java access return an error. The opaque event arguments still reach each callback. Copy only thread-safe data and defer game changes to a tick after checking the current session. Never block Netty waiting for that tick.

## Filter a player interaction

`AttackBlockCallback`, `AttackEntityCallback`, `UseBlockCallback`, `UseEntityCallback` and `UseItemCallback` expose `server_side()`, `client_side()`, `main_hand()` and `off_hand()`. Choose at most one side and one hand. Omit either guard to allow both. This shared registration handles a main-hand block attack on the logical server, including single player.

```rust
use fabric::{event::AttackBlockCallback, minecraft::InteractionResult};

AttackBlockCallback::EVENT
    .server_side()
    .main_hand()
    .register_local(|_player, _level, _hand, _position, _face| {
        Ok(InteractionResult::Pass)
    });
```

The generated adapter precomputes one eligibility mask per selected combination of hand and side. A hand-only filter never calls the level getter. An empty route immediately returns Fabric's `Pass`. Rust visits selected callbacks in registration order and stops at the first other result. These decisions are synchronous. Check mutable conditions, such as a held stack or targeted block, inside the callback so earlier callbacks' changes remain visible. Never use a hand check to authorize a world edit.

The adapter captures the current registration list before reading the logical side. A new callback registered by a nested invocation becomes visible on a subsequent event. Integrated servers and clients can fire the same adapter on different threads. They share immutable masks and keep player and level references scoped to each invocation.

### Skip unrelated held items

A server tool can publish the item keys it accepts when its settings change. Reuse a numeric slot in your command and your callback. Each player's slots are independent.

```rust
use fabric::{
    event::{AttackBlockCallback, HeldItems},
    minecraft::InteractionResult,
    server::commands::{self, Command},
};

static TOOLS: HeldItems<1> = HeldItems::new();
commands::register(Command::new("enabletool", |actor, _, _| {
    let accepted = actor.publish_items(&TOOLS, ["minecraft:wooden_axe"])?;
    Ok(i32::from(accepted))
})).unwrap();

AttackBlockCallback::EVENT.server_side().main_hand().held_in(&TOOLS)
    .register_local(|player, _, _, _, _| {
        // Repeat any required live checks before changing the world.
        let _ = player;
        Ok(InteractionResult::Pass)
    });
```

Call `publish_items` on the server thread. It returns `false` for missing players, unused slots, invalid keys or lists longer than 1,024 entries. Each key can have at most 512 bytes. Invalid lists discard the previous rule for that slot. If the command runs in another level, for example through `with_level`, publication also returns `false` and clears the player's old rule. Publish again from the player's current level.

Java resolves keys against the running registry during publication. It compares item identity once for listeners sharing a slot. A published empty list rejects every stack. Calling `forget_items(&TOOLS)` restores ordinary delivery for that player. `clear_published_items(&TOOLS)` clears the slot for every player on the same server.

The filter admits callbacks if the list is missing or invalid. Publish again after a level change, reconnect or data pack reload. A new player object needs its own publication. The filter uses the stack at event entry. Use it only when a later change by another callback should leave eligibility unchanged. Always check permissions and live state before applying edits.

## Bring worker results back to a game thread

With the `parallel` feature, `fabric::tasks::BoundedTasks<T>` runs an owned CPU calculation on the same bounded Rayon pool used by ordinary notifications. Use a thread-local queue for a server thread and a static readiness signal for its tick registration.

```rust
use fabric::{event::ServerTickEvents, tasks::{BoundedTasks, Ready}};

static RESULTS: Ready = Ready::new();
thread_local! {
    static COUNTS: BoundedTasks<usize> = BoundedTasks::new(8).notify(&RESULTS);
}

fn submit(blocks: Vec<u32>, wanted: u32) -> bool {
    COUNTS.with(|queue| queue.try_submit_cpu(move || {
        blocks.into_iter().filter(|&id| id == wanted).count()
    }).is_ok())
}

fn register_delivery() {
    ServerTickEvents::END_SERVER_TICK.when_ready(&RESULTS).register_local(|_| {
        COUNTS.with(|queue| {
            for count in queue.drain_ready() {
                println!("{count} matching blocks");
            }
        });
        Ok(())
    });
}
```

Call both the submitter and the drain on the same server thread. `submit` returns false when the queue is full or the worker pool cannot accept work. Capacity includes running jobs and undelivered results. Drain in completion order and confirm that the player, permissions and destination are still valid before changing a world. The shared readiness signal is a hint. Another server or queue can wake the listener when this queue is empty. A dedicated readiness listener avoids native event dispatch when no subscribed signal has results.

With the `async` feature use `queue.try_submit_async(future)` for I/O. The future must own its input and return `T`. Tokio polls it on the same runtime that drives `register_async`. CPU and async submissions to the same queue share its capacity. Keep CPU-heavy loops on Rayon so parked I/O can resume promptly.

If applying a result can fail, use `queue.try_for_each_ready(|result| apply(result))`. The attempted result is consumed. After an error or panic, the remaining results stay queued for the next tick. Delivery never holds the queue lock. A nested delivery attempt returns immediately.

Call `COUNTS.with(BoundedTasks::cancel_all)` when a session ends. Parked futures wake and are dropped. An in-progress poll may finish. The queue discards results from that generation even after fresh work starts. Already-running CPU work may finish, but delivery is suppressed. Jobs awaiting cancellation occupy capacity until released. Futures on Tokio accept only owned data. A CPU worker must never block waiting for an action on the originating game thread.
