use fabric::{
    event::ServerLifecycleEvents,
    networking::{ModProtocol, ProtocolId, ProtocolPeer},
};

fn sample() -> ModProtocol {
    ModProtocol::new(
        ProtocolId::feature("rustfabric_lifecycle/notice").unwrap(),
        "Lifecycle ✓🦀",
        "1.0.0",
    )
}
fn unknown() -> ProtocolId {
    ProtocolId::special("rustfabric_lifecycle/absent").unwrap()
}

pub fn register() {
    sample().register().unwrap();
    ModProtocol::display_before("rustfabric_lifecycle", "feature").unwrap();
    ServerLifecycleEvents::SERVER_STARTED.register_local(|server| {
        server.with_java(|java, _| {
            let protocol = sample();
            let ours = ModProtocol::get(java, &protocol.id)?.unwrap();
            assert_eq!(ours, protocol);
            assert!(ModProtocol::get(java, &unknown())?.is_none());
            assert_eq!(
                ModProtocol::all(java)?
                    .iter()
                    .filter(|row| **row == ours)
                    .count(),
                1
            );
            println!("RUST_FABRIC_MOD_PROTOCOL_LOCAL");
            Ok(())
        })
    });
}

// Local singleplayer connections may skip the network exchange. Either way,
// the one-key and multi-key API must observe the same context for this peer.
pub fn check_peer(peer: &impl ProtocolPeer) -> fabric::Result<()> {
    let key = sample().id;
    assert!(peer.remote_version(&unknown())?.is_none());
    let observed = peer.remote_version(&key)?;
    let rows = peer.remote_protocols()?;
    assert_eq!(
        observed.as_deref(),
        rows.iter()
            .find(|e| e.id == key)
            .map(|e| e.version.as_str())
    );
    if let Some(version) = observed.as_deref() {
        assert_eq!(version, "1.0.0");
    }
    println!("RUST_FABRIC_MOD_PROTOCOL_PEER {}", observed.is_some());
    Ok(())
}
