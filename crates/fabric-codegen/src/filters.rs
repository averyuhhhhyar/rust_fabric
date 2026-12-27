//! Decode retained event registrations at build time. Only a closed set of
//! typed operations can reach Java emission. No source snippets or class
//! names from a mod's binary are used as Java expressions.
use crate::{Behavior, Event, Projection, usage::screen};
use anyhow::{Context, Result, bail, ensure};
use serde::Serialize;
use std::collections::BTreeMap;

mod snapshot;
pub use snapshot::Snapshot;

/// The group number is its one-based position in the sorted marker list for
/// this event. Group zero is always the unfiltered registration. Registrations
/// of one group share predicates, never listener counters or transition state.
pub type Groups = BTreeMap<i32, Vec<Filter>>;

#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Atom {
    Ready,
    ServerGuard(ServerGuard),
    Screen(String),
    Sneaking,
    Sprinting,
    OnGround,
    InWater,
    Creative,
    Spectator,
    Focused,
    Singleplayer,
    Multiplayer,
    Overworld,
    Nether,
    End,
}

/// Only qualified identifiers may reach Java emission. Packaging also checks
/// the declaring class and the exact static descriptor in the mod's bytecode.
#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd, Serialize)]
pub struct ServerGuard {
    class: String,
    method: String,
}

impl ServerGuard {
    fn parse(name: &str) -> Result<Self> {
        fn identifier(s: &str) -> bool {
            !s.is_empty()
                && s.bytes().enumerate().all(|(i, b)| {
                    b.is_ascii_alphabetic()
                        || b == b'_'
                        || b == b'$'
                        || i != 0 && b.is_ascii_digit()
                })
        }
        let (owner, method) = name
            .split_once('#')
            .context("expected a server predicate class and method")?;
        ensure!(
            owner.contains('/') && owner.split('/').all(identifier) && identifier(method),
            "invalid server predicate class or method"
        );
        Ok(Self {
            class: owner.replace('/', "."),
            method: method.to_owned(),
        })
    }

    pub fn class(&self) -> &str {
        &self.class
    }
    pub fn method(&self) -> &str {
        &self.method
    }
}

#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Predicate {
    Constant(bool),
    Test(Atom),
    Not(Box<Self>),
    All(Box<Self>, Box<Self>),
    Any(Box<Self>, Box<Self>),
}

impl Predicate {
    fn invert(self) -> Self {
        match self {
            Self::Constant(value) => Self::Constant(!value),
            Self::Not(inner) => *inner,
            other => Self::Not(Box::new(other)),
        }
    }

    // Fold identities without reordering field reads or expanding a predicate.
    fn combine(self, other: Self, all: bool) -> Self {
        match (self, other) {
            (Self::Constant(c), term) | (term, Self::Constant(c)) => {
                if c == all {
                    term
                } else {
                    Self::Constant(c)
                }
            }
            (a, b) if a == b => a,
            (Self::Not(a), b) | (b, Self::Not(a)) if *a == b => Self::Constant(!all),
            (a, b) if all => Self::All(Box::new(a), Box::new(b)),
            (a, b) => Self::Any(Box::new(a), Box::new(b)),
        }
    }
}

#[derive(Debug, Clone, Copy, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Edge {
    Enter,
    Exit,
    Change,
}

#[derive(Debug, Clone, Copy, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Change {
    SelectedSlot,
    BlockPosition,
    ChunkPosition,
    Coordinates,
    Velocity,
    Health,
}

#[derive(Debug, Default, Eq, PartialEq, Serialize)]
pub struct Timing {
    pub every: Option<u32>,
    pub offset: Option<u32>,
    pub skip: Option<u32>,
    pub take: Option<u32>,
    pub cooldown: Option<u32>,
    pub debounce: Option<u32>,
    pub edge: Option<Edge>,
    pub changed: Option<Change>,
}

/// These event arguments are stable for the lifetime of an invocation. Live
/// held stacks and blocks remain subject to changes by an earlier listener.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Side {
    Client,
    Server,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Hand {
    Main,
    Off,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
pub struct Interaction {
    pub side: Option<Side>,
    pub hand: Option<Hand>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub held: Option<u16>,
}

pub fn supports_interaction(event: &Event) -> bool {
    let [player, level, hand, ..] = event.args.as_slice() else {
        return false;
    };
    event.behavior == Behavior::FirstNonPass
        && !event.client
        && event.module == "fabric-events-interaction-v0"
        && player.ty == "Player"
        && level.ty == "Level"
        && hand.ty == "InteractionHand"
        && hand.by_value
        && !level.nullable
        && !hand.nullable
}

impl Interaction {
    fn parse(ops: &str) -> Result<Self> {
        let mut side = None;
        let mut hand = None;
        let mut held = None;
        for token in ops.split('.') {
            ensure!(held.is_none(), "held item selector must be last");
            match token {
                _ if token.starts_with("held_") && side == Some(Side::Server) => {
                    let slot: u16 = token[5..].parse().context("invalid held item slot")?;
                    ensure!(token == format!("held_{slot}"), "invalid held item slot");
                    held = Some(slot);
                }
                "client" if hand.is_none() => assign(&mut side, Side::Client, "side")?,
                "server" if hand.is_none() => assign(&mut side, Side::Server, "side")?,
                "main" => assign(&mut hand, Hand::Main, "hand")?,
                "off" => assign(&mut hand, Hand::Off, "hand")?,
                _ => bail!("invalid interaction filter {token:?}"),
            }
        }
        Ok(Self { side, hand, held })
    }

    pub fn accepts(self, side: Side, hand: Hand) -> bool {
        self.side.is_none_or(|wanted| wanted == side)
            && self.hand.is_none_or(|wanted| wanted == hand)
    }
}

#[derive(Debug, Serialize)]
pub struct Filter {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub interaction: Option<Interaction>,
    pub key: String,
    pub player: bool,
    pub world: bool,
    pub predicate: Predicate,
    pub timing: Timing,
    #[serde(skip_serializing_if = "Snapshot::is_empty")]
    pub snapshot: Snapshot,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub admission: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub scoped: bool,
}

fn assign<T>(field: &mut Option<T>, value: T, name: &str) -> Result<()> {
    ensure!(
        field.replace(value).is_none(),
        "duplicate event filter {name}"
    );
    Ok(())
}

fn duration(timing: &mut Timing, token: &str) -> Result<()> {
    let (name, value) = token.split_once('_').context("unknown timing operation")?;
    let n: u32 = value.parse().context("invalid tick count")?;
    ensure!(n > 0 || name == "offset", "zero {name} interval");
    let field = match name {
        "every" => &mut timing.every,
        "offset" => &mut timing.offset,
        "skip" => &mut timing.skip,
        "take" => &mut timing.take,
        "cooldown" => &mut timing.cooldown,
        "debounce" => &mut timing.debounce,
        _ => bail!("unknown timing operation {name}"),
    };
    assign(field, n, name)
}

fn atom(api: &Projection, token: &str) -> Result<Atom> {
    Ok(match token {
        "sneaking" => Atom::Sneaking,
        "sprinting" => Atom::Sprinting,
        "ground" => Atom::OnGround,
        "water" => Atom::InWater,
        "creative" => Atom::Creative,
        "spectator" => Atom::Spectator,
        "focused" => Atom::Focused,
        "singleplayer" => Atom::Singleplayer,
        "multiplayer" => Atom::Multiplayer,
        "overworld" => Atom::Overworld,
        "nether" => Atom::Nether,
        "end" => Atom::End,
        _ => {
            let name = token
                .strip_prefix("screen_")
                .context("unknown client predicate")?;
            ensure!(screen(name), "expected a projected screen");
            Atom::Screen(
                api.classes
                    .get(name)
                    .context("unprojected screen")?
                    .java
                    .clone(),
            )
        }
    })
}

fn parse(api: &Projection, event: &Event, key: &str, ops: &str) -> Result<Filter> {
    let mut filter = Filter {
        interaction: None,
        key: key.to_owned(),
        player: false,
        world: false,
        predicate: Predicate::Constant(true),
        timing: Timing::default(),
        snapshot: Snapshot::default(),
        admission: false,
        scoped: false,
    };
    if supports_interaction(event) {
        filter.interaction = Some(Interaction::parse(ops)?);
        return Ok(filter);
    }
    let [owner] = event.args.as_slice() else {
        bail!("tick filters need a single argument")
    };
    ensure!(
        event.behavior == Behavior::Notify
            && matches!(event.family(), "ClientTickEvents" | "ServerTickEvents"),
        "event does not support tick filters"
    );
    let client = owner.ty == "Minecraft";
    // Delivery hints cannot be combined with temporal limits. Signals
    // shared by several queues may wake a listener with an empty queue.
    if ops == "ready" {
        filter.predicate = Predicate::Test(Atom::Ready);
        return Ok(filter);
    }
    let t = &mut filter.timing;
    let mut stack = Vec::new();
    for token in ops.split('.') {
        ensure!(
            filter.snapshot.is_empty(),
            "snapshot must end a tick filter"
        );
        let scope = token.strip_prefix("session_");
        let selector = scope.unwrap_or(token);
        if let Some(mask) = selector
            .strip_prefix("snapshot_")
            .or_else(|| selector.strip_prefix("pending_"))
        {
            filter.admission = selector.starts_with("pending_");
            filter.scoped = scope.is_some();
            ensure!(client && filter.player, "snapshot requires a player");
            filter.snapshot = Snapshot::parse(mask)?;
            continue;
        }
        match token {
            "enter" => assign(&mut t.edge, Edge::Enter, "transition")?,
            "exit" => assign(&mut t.edge, Edge::Exit, "transition")?,
            "change" => assign(&mut t.edge, Edge::Change, "transition")?,
            "player" if client && !filter.player => filter.player = true,
            "world" if client && !filter.world => filter.world = true,
            "slot" if client => assign(&mut t.changed, Change::SelectedSlot, "changed")?,
            "position" if client => assign(&mut t.changed, Change::BlockPosition, "changed")?,
            "health" if client => assign(&mut t.changed, Change::Health, "changed")?,
            "coordinates" if client => assign(&mut t.changed, Change::Coordinates, "changed")?,
            "velocity" if client => assign(&mut t.changed, Change::Velocity, "changed")?,
            "chunk" if client => assign(&mut t.changed, Change::ChunkPosition, "changed")?,
            "and" | "or" => {
                let b = stack.pop().context("missing right predicate")?;
                let a: Predicate = stack.pop().context("missing left predicate")?;
                stack.push(a.combine(b, token == "and"));
            }
            "not" => {
                let inner = stack.pop().context("missing negated predicate")?;
                stack.push(inner.invert());
            }
            "when" => {
                let condition = stack.pop().context("missing condition")?;
                filter.predicate = filter.predicate.combine(condition, true);
            }
            _ if token.starts_with("guard_") && owner.ty == "MinecraftServer" => {
                ensure!(
                    filter.predicate == Predicate::Constant(true),
                    "duplicate server predicate"
                );
                let guard = ServerGuard::parse(&token["guard_".len()..])?;
                filter.predicate = Predicate::Test(Atom::ServerGuard(guard));
            }
            _ if token.starts_with("screen_") && client => {
                stack.push(Predicate::Test(atom(api, token)?))
            }
            _ if token.contains('_') => duration(t, token)?,
            _ if client => stack.push(Predicate::Test(atom(api, token)?)),
            _ => bail!("invalid tick filter {token:?}"),
        }
    }
    ensure!(stack.is_empty(), "unused predicate operands");
    ensure!(
        t.offset
            .is_none_or(|offset| t.every.is_some_and(|every| offset < every)),
        "offset must be smaller than the period"
    );
    ensure!(
        t.changed.is_none() || filter.player,
        "changed requires a captured player"
    );
    Ok(filter)
}

impl Filter {
    /// A pure snapshot listener only needs the guard in Java. Pass borrowed
    /// player and world references to Rust for live callbacks only.
    pub fn captures_player(&self) -> bool {
        self.player && self.snapshot.is_empty()
    }

    pub fn captures_world(&self) -> bool {
        self.world && self.snapshot.is_empty()
    }
}

/// References captured by the Java guard. Every registration of this
/// event shares one nullable slot per requested reference at event entry.
pub(super) fn captures(groups: &[Filter]) -> impl Iterator<Item = crate::Argument> {
    [
        (
            groups.iter().any(Filter::captures_player),
            "LocalPlayer",
            "player",
        ),
        (
            groups.iter().any(Filter::captures_world),
            "ClientLevel",
            "world",
        ),
    ]
    .into_iter()
    .filter(|(needed, _, _)| *needed)
    .map(|(_, ty, name)| crate::Argument {
        ty: ty.to_owned(),
        name: name.to_owned(),
        by_value: false,
        nullable: true,
    })
}

pub(super) fn collect<'a>(
    api: &Projection,
    events: &[Event],
    calls: impl Iterator<Item = &'a String>,
    graph: &mut BTreeMap<String, Vec<String>>,
) -> Result<Groups> {
    let mut groups = Groups::new();
    for key in calls {
        let Some(record) = key.strip_prefix("filter.") else {
            continue;
        };
        let (id, ops) = record
            .split_once('.')
            .context("missing event filter operations")?;
        let id: i32 = id.parse().context("invalid event filter id")?;
        let event = events
            .iter()
            .find(|event| event.id == id)
            .context("unknown event filter id")?;
        let filter = parse(api, event, key, ops).with_context(|| format!("invalid {key:?}"))?;
        let mut deps = vec![event.key()];
        if filter
            .interaction
            .is_some_and(|action| action.held.is_some())
        {
            graph.entry("server.held_gate".into()).or_default();
            deps.push("server.held_gate".into());
        }
        if filter.scoped {
            // Internal JOIN needs the connection identity, never the sender.
            // A real JOIN listener retains all three arguments separately.
            graph.entry("session.join".into()).or_default();
            deps.push("session.join".into());
            deps.push("event.ClientPlayConnectionEvents.DISCONNECT".into());
            deps.push("event.ClientLifecycleEvents.CLIENT_STOPPING".into());
        }
        if filter.snapshot.inventory {
            deps.push("snapshot.Inventory".into());
        }
        deps.extend(captures(std::slice::from_ref(&filter)).map(|arg| format!("type.{}", arg.ty)));
        graph.insert(key.clone(), deps);
        groups.entry(id).or_default().push(filter);
    }
    Ok(groups)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::usage::{Mode, Selection};

    #[test]
    fn interaction_filters_preserve_roots_and_reject_wrong_shapes() -> Result<()> {
        for id in 105..=109 {
            let key = format!("filter.{id}.server.main");
            let plan = Selection::new(Mode::Selected, [key].into()).plan()?;
            assert_eq!(plan.events.len(), 1);
            let action = plan.filters[&id][0].interaction.unwrap();
            assert!(action.accepts(Side::Server, Hand::Main));
            assert!(!action.accepts(Side::Client, Hand::Main));
            assert!(!action.accepts(Side::Server, Hand::Off));
            let shape = crate::usage::Layout::arguments(&plan.events[0]);
            assert_eq!(plan.layout.objects, shape.objects + 1);
            assert_eq!(plan.layout.scalars, shape.scalars + 1);
            assert!(plan.has_type("Level"));
            assert!(!plan.has_type("LocalPlayer"));
            assert!(!plan.includes("table.items"));
        }
        for key in [
            "filter.38.server",
            "filter.63.main",
            "filter.105.main.off",
            "filter.105.server.client",
            "filter.105.main.client",
            "filter.107.sneaking.when",
            "filter.109.main.exit",
            "filter.109.ready",
            "filter.109.client.held_1",
            "filter.109.held_1",
            "filter.109.server.held_65536",
            "filter.109.server.held_01",
            "filter.109.server.held_1.main",
            "filter.109.server.held_1.held_2",
        ] {
            assert!(
                Selection::new(Mode::Selected, [key.to_owned()].into())
                    .plan()
                    .is_err(),
                "{key}"
            );
        }
        Ok(())
    }

    #[test]
    fn selected_registration_retains_only_its_captured_views() -> Result<()> {
        let key = "filter.38.player.screen_InventoryScreen.when.enter";
        let calls = [
            key,
            "filter.38.sneaking.sprinting.or.when.every_20.offset_8",
            key,
        ]
        .into_iter()
        .map(str::to_owned)
        .collect();
        let plan = Selection::new(Mode::Selected, calls).plan()?;
        assert_eq!(plan.events.len(), 1);
        assert_eq!(
            plan.events[0].key(),
            "event.ClientTickEvents.END_CLIENT_TICK"
        );
        assert!(plan.has_type("LocalPlayer"));
        assert!(plan.has_type("Minecraft"));
        assert!(!plan.has_type("InventoryScreen"));
        assert!(!plan.has_type("ClientLevel"));
        assert!(!plan.includes("table.items"));
        let groups = &plan.filters[&38];
        assert_eq!(groups.len(), 2);
        assert_eq!(groups[0].key, key);
        assert_eq!(groups[0].timing.edge, Some(Edge::Enter));
        assert_eq!(
            groups[0].predicate,
            Predicate::Test(Atom::Screen(
                "net.minecraft.client.gui.screens.inventory.InventoryScreen".into()
            ))
        );
        assert_eq!(groups[1].timing.every, Some(20));
        assert_eq!(groups[1].timing.offset, Some(8));
        Ok(())
    }

    #[test]
    fn server_predicates_require_a_qualified_method_and_server_owner() -> Result<()> {
        let valid = "filter.63.every_3.guard_org/demo_2/Clock#isDue";
        let plan = Selection::new(Mode::Selected, [valid.to_owned()].into()).plan()?;
        let entry = &plan.filters[&63][0];
        let Predicate::Test(Atom::ServerGuard(guard)) = &entry.predicate else {
            panic!("missing server predicate")
        };
        assert_eq!(
            (guard.class(), guard.method()),
            ("org.demo_2.Clock", "isDue")
        );
        assert_eq!(entry.timing.every, Some(3));
        for invalid in [
            "filter.38.guard_org/demo/Clock#due",
            "filter.64.guard_org/demo/Clock#due",
            "filter.63.guard_org/demo/Clock#due.guard_org/demo/Clock#due",
            "filter.63.guard_Clock#due",
            "filter.63.guard_org/demo/Clock",
            "filter.63.guard_org/demo/Clock#",
            "filter.63.guard_org//Clock#due",
            "filter.63.guard_org/1Clock#due",
            "filter.63.guard_org/Clock#due()",
            "filter.63.guard_org/Clock#due#other",
            "filter.63.guard_org/Clock#due;return",
        ] {
            assert!(
                Selection::new(Mode::Selected, [invalid.to_owned()].into())
                    .plan()
                    .is_err(),
                "{invalid}"
            );
        }
        Ok(())
    }

    #[test]
    fn vector_changes_need_no_new_payload_fields() -> Result<()> {
        for (key, change, live, width) in [
            (
                "filter.38.player.coordinates",
                Change::Coordinates,
                true,
                (3, 1),
            ),
            (
                "filter.38.player.velocity.snapshot_4",
                Change::Velocity,
                false,
                (2, 4),
            ),
            (
                "filter.38.player.coordinates.snapshot_6",
                Change::Coordinates,
                false,
                (3, 4),
            ),
        ] {
            let plan = Selection::new(Mode::Selected, [key.to_owned()].into()).plan()?;
            assert_eq!(plan.filters[&38][0].timing.changed, Some(change));
            assert_eq!(plan.has_type("LocalPlayer"), live);
            assert_eq!((plan.layout.objects, plan.layout.scalars), width);
            assert!(!plan.includes("snapshot.Inventory"));
        }
        Ok(())
    }

    #[test]
    fn observed_health_uses_a_scalar_only_for_an_owned_snapshot() -> Result<()> {
        for (key, live, width) in [
            ("filter.38.player.health", true, (3, 1)),
            ("filter.38.player.health.snapshot_8", false, (2, 2)),
        ] {
            let plan = Selection::new(Mode::Selected, [key.to_owned()].into()).plan()?;
            assert_eq!(plan.filters[&38][0].timing.changed, Some(Change::Health));
            assert_eq!(plan.has_type("LocalPlayer"), live);
            assert_eq!((plan.layout.objects, plan.layout.scalars), width);
            assert!(!plan.includes("snapshot.Inventory"));
        }
        Ok(())
    }

    #[test]
    fn a_temporal_registration_works_on_every_tick_source() -> Result<()> {
        let api = crate::projection();
        let catalog = crate::catalog();
        for id in [37, 38, 39, 40, 62, 63, 64, 65] {
            let key = format!("filter.{id}.every_4294967295.offset_0.skip_1.take_2.cooldown_3");
            let mut graph = BTreeMap::new();
            let groups = collect(&api, &catalog.events, std::iter::once(&key), &mut graph)?;
            assert_eq!(groups[&id][0].timing.every, Some(u32::MAX));
            assert_eq!(graph[&key].len(), 1);
        }
        Ok(())
    }

    #[test]
    fn folds_predicates_without_reordering_short_circuit_terms() {
        let atom = Predicate::Test(Atom::InWater);
        assert_eq!(atom.clone().invert().invert(), atom);
        for all in [true, false] {
            assert_eq!(atom.clone().combine(atom.clone(), all), atom);
            assert_eq!(
                atom.clone().combine(atom.clone().invert(), all),
                Predicate::Constant(!all)
            );
            assert_eq!(atom.clone().combine(Predicate::Constant(all), all), atom);
        }
    }

    #[test]
    fn rejects_invalid_operators_untrusted_class_names_and_unsupported_events() {
        let api = crate::projection();
        let catalog = crate::catalog();
        for key in [
            "filter.",
            "filter.-42.when",
            "filter.38.",
            "filter.38.not",
            "filter.38.player.player",
            "filter.38.position",
            "filter.38.coordinates",
            "filter.38.velocity",
            "filter.38.player.coordinates.position",
            "filter.38.player.velocity.health",
            "filter.63.velocity",
            "filter.38.health",
            "filter.38.player.health.slot",
            "filter.38.player.health.health",
            "filter.63.health",
            "filter.38.exit.enter",
            "filter.38.sneaking",
            "filter.38.sneaking.or.when",
            "filter.38.unknown.when",
            "filter.38.screen_BogusScreen.when",
            "filter.38.screen_InventoryScreen).when",
            "filter.38.screen_LocalPlayer.when",
            "filter.38.every_0",
            "filter.38.every_1.every_2",
            "filter.38.offset_0",
            "filter.38.every_2.offset_2",
            "filter.38.take_4294967296",
            "filter.37.every_-1",
            "filter.56.every_5",
            "filter.63.player",
            "filter.63.world",
            "filter.65.sneaking.when",
            "filter.105.every_1",
        ] {
            let mut graph = BTreeMap::new();
            let result = collect(
                &api,
                &catalog.events,
                std::iter::once(&key.to_owned()),
                &mut graph,
            );
            assert!(result.is_err(), "accepted {key}");
        }
    }
}
