// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! Server-side WorldEdit CUI. Legacy /we cui and a valid client handshake
//! both enable the protocol even without a Fabric channel announcement.
mod event;
mod handshake;

use super::{Arguments, Call};
use crate::{
    Result,
    local_session::{self, LocalSession},
    regions::cui::Revision,
};
use fabric::java::{JObject, Java};
use fabric::server::{
    commands::{Context, with_java_player},
    play::{PlayChannel, PlayConnection},
};
use handshake::{Client, Handshake};

// The external CUI protocol library owns both codecs and the PLAY
// receiver on an integrated server. It exposes neither sender identity
// nor a per-channel bound before decoding. Leave that route untouched.
static CUI: PlayChannel =
    PlayChannel::new("worldedit:cui", 256, 1024).unless_mod_loaded("worldeditcui_protocol");

pub(crate) fn available() -> bool {
    CUI.is_registered()
}

#[derive(Default)]
pub(crate) struct Link(Handshake<PlayConnection>);

pub(super) fn install() {
    if let Err(error) = CUI.register(on_packet) {
        eprintln!("WorldEdit CUI registration failed: {error}");
    }
}

fn client(source: &mut Context) -> fabric::Result<Option<Client<PlayConnection>>> {
    let Some(id) = source.player_id()? else {
        return Ok(None);
    };
    let Some(owner) = local_session::existing(&id) else {
        return Ok(None);
    };
    let Ok(mut actor) = owner.try_borrow_mut() else {
        return Ok(None);
    };
    Ok(actor.current_mut().and_then(|state| state.cui.0.client()))
}

// A legacy /we cui activation has version -1. Absence, a stale token or
// another mod owning the channel must remain distinguishable from it.
const NO_CLIENT: i32 = -2;

fn checked_version<T: Eq>(peer: Client<T>, current: Option<T>) -> i32 {
    if Some(peer.connection) == current {
        peer.version
    } else {
        NO_CLIENT
    }
}

#[fabric::java_export(class = "dev.rustfabric.worldedit.CuiEvents", name = "version")]
fn version<'a>(java: &mut Java<'_, 'a>, player: JObject<'a>) -> fabric::Result<i32> {
    if !available() {
        return Ok(NO_CLIENT);
    }
    Ok(with_java_player(java, &player, |source| {
        let Some(peer) = client(source)? else {
            return Ok(NO_CLIENT);
        };
        Ok(checked_version(peer, CUI.connection(source)?))
    })?
    .unwrap_or(NO_CLIENT))
}

/// Direct JVM events share the command session's negotiation and channel.
/// Never create a session here or retain a borrow while Java sends the packet.
#[fabric::java_export(class = "dev.rustfabric.worldedit.CuiEvents", name = "send")]
fn send_event<'a>(
    java: &mut Java<'_, 'a>,
    player: JObject<'a>,
    packet: String,
) -> fabric::Result<bool> {
    if !available() {
        return Ok(false);
    }
    let sent = with_java_player(java, &player, |source| {
        let Some(peer) = client(source)? else {
            return Ok(false);
        };
        if !event::supported(peer.version, &packet) {
            return Ok(false);
        }
        CUI.send_unannounced(source, peer.connection, packet.as_bytes())
    })?;
    Ok(sent.unwrap_or(false))
}

fn on_packet(source: &mut Context, current: PlayConnection, bytes: &[u8]) -> fabric::Result<()> {
    let Some(player) = source.player_id()? else {
        return Ok(());
    };
    let session = local_session::for_actor(player);
    let Ok(mut actor) = session.try_borrow_mut() else {
        return Ok(());
    };
    let (state, _) = actor.in_world(source.dimension()?);
    if state.cui.0.accept(current, bytes) {
        dispatch(source, state, None)?;
    }
    Ok(())
}

pub(super) fn setup(call: &mut Call, args: &mut Arguments) -> Result<()> {
    args.finish()?;
    super::tool::player(call)?;
    if let Some(current) = CUI.connection(call.source)? {
        call.state.cui.0.manual(current);
        dispatch(call.source, call.state, None)?;
    }
    Ok(())
}

/// LocalSession.updateServerCUI gives a negotiated client precedence over
/// the server-side overlay. A new connection for the same player has to
/// opt in again, even if no selection change has occurred yet.
pub(super) fn active(call: &mut Call) -> fabric::Result<bool> {
    let Some(client) = call.state.cui.0.client() else {
        return Ok(false);
    };
    if CUI.connection(call.source)? == Some(client.connection) {
        return Ok(true);
    }
    call.state.cui = Link::default();
    Ok(false)
}

pub(super) fn preview(state: &LocalSession) -> Option<Revision> {
    state.cui.0.client().map(|_| state.selector.revision())
}

// Return true when the client handles this selection. Keep the old server
// outline until //drawsel off, exactly as LocalSession.dispatchCUIEvent does.
pub(super) fn changed(
    source: &mut Context,
    state: &mut LocalSession,
    before: Option<Revision>,
) -> fabric::Result<bool> {
    let Some(before) = before else {
        return Ok(false);
    };
    if state.selector.revision() == before {
        return Ok(true);
    }
    dispatch(source, state, Some(before))
}

fn dispatch(
    source: &mut Context,
    state: &mut LocalSession,
    before: Option<Revision>,
) -> fabric::Result<bool> {
    let Some(client) = state.cui.0.client() else {
        return Ok(false);
    };
    use std::ops::ControlFlow::{Break, Continue};
    let result = state
        .selector
        .send_events(client.version, before, |payload| {
            match CUI.send_unannounced(source, client.connection, payload.as_bytes()) {
                Ok(true) => Continue(()),
                other => Break(other),
            }
        });
    match result {
        Continue(()) => Ok(true),
        Break(Ok(false)) => {
            state.cui = Link::default();
            Ok(false)
        }
        Break(other) => other,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn live_version_requires_the_same_connection_for_both_protocols() {
        let mut gate = Handshake::default();
        gate.manual(9);
        let legacy = gate.client().unwrap();
        assert_eq!(checked_version(legacy, None), NO_CLIENT);
        assert_eq!(checked_version(legacy, Some(9)), -1);
        assert!(gate.accept(10, b"v|3"));
        assert_eq!(checked_version(legacy, Some(10)), NO_CLIENT);
        let current = gate.client().unwrap();
        assert_eq!(checked_version(current, Some(9)), NO_CLIENT);
        assert_eq!(checked_version(current, Some(10)), 3);
    }
}
