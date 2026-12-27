// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! LocalSession.handleCUIInitializationMessage and WorldEditCommands.cui.
//! The version belongs to this connection, not the long-lived session map.
use crate::util::numbers::integer;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Client<T> {
    pub(super) connection: T,
    pub(super) version: i32,
    pub(super) manual: bool,
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Handshake<T> {
    client: Option<Client<T>>,
    failed: Option<(T, u8)>,
}

impl<T> Default for Handshake<T> {
    fn default() -> Self {
        Self {
            client: None,
            failed: None,
        }
    }
}

impl<T: Copy + Eq> Handshake<T> {
    pub(super) fn client(&self) -> Option<Client<T>> {
        self.client
    }

    fn reset_if_changed(&mut self, current: T) {
        if self.client.is_some_and(|c| c.connection != current)
            || self
                .failed
                .is_some_and(|(connection, _)| connection != current)
        {
            *self = Self::default();
        }
    }

    pub(super) fn manual(&mut self, current: T) {
        self.reset_if_changed(current);
        // A manual activation uses legacy cuboid fallback until a version
        // has been supplied. Repeating it does not downgrade a live client.
        self.client.get_or_insert(Client {
            connection: current,
            version: -1,
            manual: true,
        });
    }

    pub(super) fn accept(&mut self, current: T, bytes: &[u8]) -> bool {
        self.reset_if_changed(current);
        if bytes.is_empty() || bytes.len() > 256 {
            return false;
        }
        // A repeated init requests a fresh selection from the server,
        // without renegotiating the protocol (as in LocalSession).
        if self.client.is_some() {
            return true;
        }
        let attempts = self.failed.map_or(0, |(_, attempts)| attempts);
        if attempts > 3 {
            return false;
        }
        // The optional '+' denotes multi-selection in the codec. The
        // server only consumes event type and arguments for handshake.
        let bytes = bytes.strip_prefix(b"+").unwrap_or(bytes);
        let Some((&event, args)) = bytes.split_first() else {
            return false;
        };
        if !event.eq_ignore_ascii_case(&b'v') {
            return false;
        }
        let Some(version) = args.strip_prefix(b"|") else {
            return false;
        };
        // Do not enable a broken connection on a negative version.
        let Some(version) = std::str::from_utf8(version)
            .ok()
            .and_then(integer)
            .filter(|v| *v >= 0)
        else {
            self.failed = Some((current, attempts + 1));
            return false;
        };
        self.failed = None;
        self.client = Some(Client {
            connection: current,
            version,
            manual: false,
        });
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn repeat_setup_keeps_negotiation_and_reconnect_drops_it() {
        let mut gate = Handshake::default();
        assert!(gate.accept(4, "+V|４".as_bytes()));
        assert!(gate.accept(4, b"v|0"));
        gate.manual(4);
        assert_eq!(
            gate.client(),
            Some(Client {
                connection: 4,
                version: 4,
                manual: false
            })
        );
        assert!(!gate.accept(5, b"?"));
        assert!(gate.client().is_none());
        gate.manual(5);
        assert_eq!(
            gate.client(),
            Some(Client {
                connection: 5,
                version: -1,
                manual: true
            })
        );
    }

    #[test]
    fn finite_failures_belong_only_to_one_connection() {
        let mut gate = Handshake::default();
        for ignored in [b"".as_slice(), b"v", b"p|2", b"unknown|0", &[0; 257]] {
            assert!(!gate.accept(1, ignored));
        }
        for bad in [b"v|".as_slice(), b"v|3|", b"v|bad", b"v|-1"] {
            assert!(!gate.accept(1, bad));
        }
        assert!(!gate.accept(1, b"v|4"));
        assert!(gate.accept(2, b"v|4"));
    }
}
