# Publish an event for other mods

Use an existing Fabric event to observe Minecraft. Use `#[fabric::custom_event]`
when your own mod defines a point where other mods can participate. The
packager emits one public Java interface per declaration and installs your
Rust function as a listener on that interface's `EVENT`. Fabric owns the
invoker and listener order. Choose a package you own and keep the class,
method name, parameter list and return type stable for Java consumers.

## Let another mod veto a jump

Place the declaration in the Rust crate with your `#[fabric::init]` type.

```rust
#[fabric::custom_event(
    class = "dev.example.AllowJump",
    name = "allow",
    behavior = "stop_on_false",
    phases = "example:rules,fabric:default,example:late",
    phase = "example:rules"
)]
fn allow_jump(height: i32) -> bool {
    (1..=4).contains(&height)
}
```

Compile the Java consumer against the packaged JAR. Declare the provider as
a mod dependency when the integration is required. During initialization,
register a second rule in the default phase.

```java
import dev.example.AllowJump;

AllowJump.EVENT.register(height -> height != 3);
```

Call `AllowJump.fire(height)` at the point where the game action can still
be cancelled. The result is the same as `AllowJump.EVENT.invoker().allow(height)`.
For height five the Rust listener rejects the jump and the Java listener
does no work. For height three the Rust listener accepts and the Java listener
vetoes it. This example defines a contract. Installing it alone does not
intercept vanilla jumps.

To fire it from Rust, bind the generated static method. Use the current
callback's Java context and propagate errors to its caller.

```rust
use fabric::java::Java;

#[fabric::java_method(class = "dev.example.AllowJump", name = "fire")]
fn ask_listeners(java: &mut Java, height: i32) -> fabric::Result<bool> {}
```

A direct call to `allow_jump(3)` checks only your Rust rule. A call to
`ask_listeners(java, 3)?` goes through the full Fabric invoker and returns
`false` with the above subscriber. Do not call the invoker recursively
from the same listener or hold a lock required by another subscriber.
A round trip through Java is useful when another mod can affect the result.
Keep private Rust calculations as ordinary function calls.

## Choose the rule for combining results

Use a synchronous free function. The Java method defaults to the Rust
function name. Use `name = "onFailure"` to rename a callback that would
otherwise match a public `java.lang.Object` method such as `notify()`.
An overload with different parameters such as `notify(int)` is legal.
The generated interface reserves `fire` and `createEvent`.
A non-void listener needs an explicit `behavior`.

| `behavior` | Result | How listeners combine |
| --- | --- | --- |
| `invoke_all` (default for a void function) | `()` | Call each listener in order |
| `stop_on_false` | `bool` | Stop on the first veto |
| `stop_on_true` | `bool` | Stop on the first success |
| `all_true` | `bool` | Require every vote and visit every listener |
| `any_true` | `bool` | Require at least one positive vote and visit every listener |
| `chain` | One argument's type | Pass each result to the next listener in the unique argument of that type |
| `first_non_null` | Java reference | Stop at the first non-null reference |

For a chain, the JVM descriptor must have exactly one parameter with the
return type. For example `fn scale(factor: i64, value: i32) -> i32` transforms
`value` and keeps `factor` fixed. Two `i32` arguments would be ambiguous.

## Choose phases and error handling

- Omit `phases` for ordinary registration. Otherwise provide ordered,
  comma-separated namespaced identifiers, including `fabric:default`
  exactly once. Select the Rust phase with `phase`. Its default is
  `fabric:default`. Other mods can register listeners in any declared phase.
- Leave `factory` unset to use Fabric's generated invoker. An ordered phase
  list selects `createWithPhases`. The alternative `factory = "array"`
  uses the array-backed factory. `factory = "direct"` supplies an empty
  invoker and allows Fabric to call a single listener directly.
  Explicit factories cannot be combined with a phase list.
- Use `exceptions = "propagate"` for the first exception, or
  `"add_suppressed"` to retain later failures on the first exception.
  `"suppress"` and `"suppress_and_log"` handle listener exceptions in
  Fabric. A direct listener requires propagation. Keep ordinary Rust
  error handling in the listener.

## Keep the callback on its calling thread

The event runs on the thread that fires it. A custom event provides no
automatic access to Minecraft from a worker. JNI is the default and can
supply a leading `&mut Java` parameter to the Rust listener. It is absent
from the public JVM signature. Keep borrowed references inside the callback.
Use owned Rust data for worker tasks. For a primitive-only listener,
`abi = "panama"` accepts primitive inputs and a primitive or void result.
It cannot receive Java contexts, fallible results or slices here.

The [Rust fixture](../tests/fixtures/lifecycle/src/custom_events.rs)
declares all six factory shapes. Its [Java consumer](../tests/fixtures/lifecycle/gametests/java/dev/rustfabric/tests/CustomEventTest.java)
exercises a Rust caller, chaining, exception aggregation, phases, a full
vote and a short-circuiting Panama listener. Run the fixture with
`cargo fabric test -p lifecycle-fixture --server`. For the built-in
callback inventory see [Fabric coverage](fabric-coverage.md#methods-returning-events).
