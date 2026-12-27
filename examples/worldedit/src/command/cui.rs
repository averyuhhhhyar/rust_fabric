// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! Server-side WorldEdit CUI. Legacy /we cui and a valid client handshake
//! both enable the protocol even without a Fabric channel announcement.
mod handshake;

use super::{Arguments, Call};
use crate::{
    Result,
    local_session::{self, LocalSession},
    regions::cui::Revision,
};
use fabric::server::{
    commands::Context,
    play::{PlayChannel, PlayConnection},
};
use handshake::Handshake;

// The external CUI protocol library owns both codecs and the PLAY
// receiver on an integrated server. It exposes neither sender identity
// nor a per-channel bound before decoding. Leave that route untouched.
static CUI: PlayChannel =
    PlayChannel::new("worldedit:cui", 256, 1024).unless_mod_loaded("worldeditcui_protocol");

pub(super) fn available() -> bool {
    CUI.is_registered()
}

#[derive(Default)]
pub(crate) struct Link(Handshake<PlayConnection>);

pub(super) fn install() {
    if let Err(error) = CUI.register(on_packet) {
        eprintln!("WorldEdit CUI registration failed: {error}");
    }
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
    for payload in state.selector.events(client.version, before) {
        if !CUI.send_unannounced(source, client.connection, payload.as_bytes())? {
            state.cui = Link::default();
            return Ok(false);
        }
    }
    Ok(true)
}
