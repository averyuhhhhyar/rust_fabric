# Mod protocol negotiation

Use a Fabric mod protocol to advertise a version or express a connection
requirement. A protocol describes a capability. A packet channel transports
messages. A peer may advertise a capability and still lack the specific
channel, and presence alone never grants permission.

## Register a protocol

Run the following from a common initializer. Registering the same ID twice is
an error. Use a mod ID for one implementation, a feature ID for a capability
with multiple implementations, or a fully qualified custom identifier.

```rust
use fabric::{
    content::RegistrationError,
    networking::{ModProtocol, ProtocolId},
};

fn register_protocol() -> Result<(), RegistrationError> {
    let maps = ProtocolId::feature("amber/maps")?;
    ModProtocol::new(maps, "Amber maps", "2.0.0").register()
}
```

The empty requirements above allow vanilla peers where the rest of the mod
permits them. Call `.requirements(">=2", "")` before `.register()` to
require compatible joining clients. Reverse the two arguments to require
a compatible server. This is a compatibility policy, so leave both empty
when a missing peer can fall back to ordinary behavior. Fabric resolves
version predicates and rejects protocol ID collisions across mods.

`ModProtocol::display_before("amber", ProtocolId::FEATURE)` orders the
`amber` namespace before `feature` in mismatch messages. Use distinct
namespaces and anchor one side at `mod`, `feature` or `special`. The pinned
Fabric implementation cannot insert two previously unknown namespaces in
a single call.

## Read the connected peer

```rust
use fabric::{
    event::ServerPlayConnectionEvents,
    networking::{ProtocolId, ProtocolPeer},
};

fn observe_connections() {
    let maps = ProtocolId::feature("amber/maps").expect("valid feature ID");
    ServerPlayConnectionEvents::JOIN.register_local(move |connection, _, _| {
        if let Some(version) = connection.remote_version(&maps)? {
            println!("Peer advertises Amber maps {version}");
        }
        Ok(())
    });
}
```

Read the current connection inside a local game-thread callback. The peer
methods are available on the client and server play and configuration
listeners, the server login listener and the local or server player. Some
early callbacks run off the game thread and reject live access. A missing
value can also mean negotiation has not occurred. Integrated servers may
skip the exchange. Keep a compatibility fallback and check fresh state
after a reconnect.

Request a single ID for one capability. If several values are needed,
`remote_protocols()` copies all reported ID and version pairs in one call.
`ModProtocol::get(java, &id)` and `ModProtocol::all(java)` read the local
registry, including the two directional requirements. Borrow `java` with
`view.with_java(|java, _| ...)`. Drop the borrow before reading another
live view. All returned records own their strings.

## Selection and wire checks

Only reachable registrations produce a common initializer helper and its
Panama export. A version-only client keeps one query and skips the snapshot
writer and the registration helper. Registration batches use `RFQ1`, a
64 KiB limit, big-endian two-byte lengths and standard UTF-8. Each record
starts with a key and one opcode. A declaration carries four fields, and an
ordering constraint carries the second namespace. The `RFQ2` local snapshot
carries ID, name, version, client requirement and server requirement. The
`RFQ3` remote snapshot carries ID and version. Both use the same field
encoding, at most 4,096 records and at most 1 MiB. A missing local record
is represented by a null return. Decoding rejects malformed or partial
records. No worker borrows a JVM buffer.

The [lifecycle fixture](../tests/fixtures/lifecycle/src/protocol.rs)
checks the local and remote paths independently. Its Java consumer reads
the registered protocol directly from the real Fabric registry. Run
`cargo fabric test -p lifecycle-fixture --server --client` with the managed
test toolchain. For optional-peer and version-rejection checks, include
distinct connecting clients. A successful integrated connection alone
cannot demonstrate remote negotiation.
