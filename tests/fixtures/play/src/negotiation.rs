//! Opt-in TCP probes using one Fabric test client and a real dedicated world.
//! The test runner creates a fresh process for each negotiation policy.
use fabric::{
    client::event::ClientPlayConnectionEvents,
    event::ServerPlayConnectionEvents,
    networking::{ModProtocol, ProtocolId, ProtocolPeer},
};
use std::sync::atomic::{AtomicI32, Ordering};

const CASE: &str = "RUST_FABRIC_PROTOCOL_TEST";
const VERSION: &str = "1.4.3";
const BOTH: &str = "playtest/required";
const OPTIONAL: &str = "playtest/advertised";
static SERVERS: AtomicI32 = AtomicI32::new(0);
static CLIENTS: AtomicI32 = AtomicI32::new(0);

#[fabric::java_export(
    class = "dev.rustfabric.play.ProtocolReceipt",
    name = "clientJoins",
    abi = "panama"
)]
fn client_joins() -> i32 {
    CLIENTS.load(Ordering::Acquire)
}

#[fabric::java_export(
    class = "dev.rustfabric.play.ProtocolReceipt",
    name = "serverJoins",
    abi = "panama"
)]
fn server_joins() -> i32 {
    SERVERS.load(Ordering::Acquire)
}

fn id(name: &str) -> ProtocolId {
    ProtocolId::feature(name).expect("valid probe id")
}

fn observe(peer: &impl ProtocolPeer, server: bool) -> fabric::Result<()> {
    let rows = peer.remote_protocols()?;
    // The server records all locally supported advertisements returned by
    // the client. This Fabric client records only required remote protocols.
    for (path, expected) in [
        (BOTH, Some(VERSION)),
        (OPTIONAL, server.then_some(VERSION)),
        ("playtest/never_registered", None),
    ] {
        let key = id(path);
        assert_eq!(peer.remote_version(&key)?.as_deref(), expected);
        let mut versions = rows.iter().filter(|row| row.id == key);
        assert_eq!(versions.next().map(|row| row.version.as_str()), expected);
        assert!(versions.next().is_none());
    }
    Ok(())
}

// No environment switch or hidden state in the production API.
pub fn common() -> bool {
    let Some(test) = std::env::var_os(CASE) else {
        return false;
    };
    let (client, server) = match test.to_str() {
        Some("connect") => (">=1.4", ">=1.4"),
        Some("reject-client") => (">=2", ""),
        Some("reject-server") => ("", ">=2"),
        _ => panic!("invalid protocol test {test:?}"),
    };
    ModProtocol::new(id(BOTH), "Copper relay", VERSION)
        .requirements(client, server)
        .register()
        .unwrap();
    ModProtocol::new(id(OPTIONAL), "Free relay", VERSION)
        .register()
        .unwrap();
    ServerPlayConnectionEvents::JOIN.register_local(|peer, _, _| {
        observe(peer, true)?;
        SERVERS.fetch_add(1, Ordering::Release);
        Ok(())
    });
    true
}

pub fn client() -> bool {
    if std::env::var_os(CASE).is_none() {
        return false;
    }
    ClientPlayConnectionEvents::JOIN.register_local(|peer, _, game| {
        assert!(!game.has_singleplayer_server()?);
        observe(peer, false)?;
        CLIENTS.fetch_add(1, Ordering::Release);
        Ok(())
    });
    true
}
