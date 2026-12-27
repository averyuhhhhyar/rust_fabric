//! Java emission for compiler-selected tick groups. The only dynamic
//! metadata is the group number of each actual registration in Rust.
use fabric_codegen::{
    Event,
    filters::{Atom, Change, Edge, Filter, Predicate, Snapshot},
    usage::{Layout, Plan},
};
use std::{collections::BTreeMap, fmt::Write};

mod snapshot;

const CLIENT: &str = "net.minecraft.client.Minecraft";
const PLAYER: &str = "net.minecraft.client.player.LocalPlayer";
const WORLD: &str = "net.minecraft.client.multiplayer.ClientLevel";
const LEVEL: &str = "net.minecraft.world.level.Level";

/// Do not emit a switch with every registration in one Java method. Each
/// range dispatches independently and identical registrations share a case.
const SWITCH_WIDTH: usize = 32;

struct Test {
    id: usize,
    last_group: usize,
    repeated: bool,
}

/// A primitive comparison input. A nonzero bit can also be requested by a
/// snapshot, which must use exactly the value seen by the change test.
#[derive(Clone, Copy)]
struct Sample {
    name: &'static str,
    read: &'static str,
    bit: u8,
}

impl Sample {
    const fn from_change(change: Change) -> Self {
        let (name, read, bit) = match change {
            Change::SelectedSlot => ("selectedSlot", "player.getInventory().getSelectedSlot()", 0),
            Change::BlockPosition => ("blockPosition", "player.blockPosition().asLong()", 0),
            Change::ChunkPosition => ("chunkPosition", "player.chunkPosition().pack()", 0),
            Change::Health => (
                "healthBits",
                "Float.floatToRawIntBits(player.getHealth())",
                Snapshot::HEALTH,
            ),
            Change::Coordinates => ("positionBits", "player.position()", Snapshot::POSITION),
            Change::Velocity => (
                "velocityBits",
                "player.getDeltaMovement()",
                Snapshot::VELOCITY,
            ),
        };
        Self { name, read, bit }
    }

    fn vector(self) -> bool {
        matches!(self.bit, Snapshot::POSITION | Snapshot::VELOCITY)
    }
}

#[derive(Default)]
struct State {
    fields: BTreeMap<&'static str, &'static str>,
    tests: BTreeMap<Atom, Test>,
    changes: BTreeMap<&'static str, Sample>,
    methods: String,
}

impl State {
    fn count(&mut self, name: &'static str) {
        self.fields.insert(name, "long");
    }
    fn flag(&mut self, name: &'static str) {
        self.fields.insert(name, "boolean");
    }

    fn predicate(&mut self, group: usize, test: &Predicate) -> String {
        match test {
            Predicate::Constant(value) => value.to_string(),
            Predicate::Test(atom) => {
                // Visit each one-based group in order. Reuse inside one
                // expression needs the cache even with a single listener.
                let id = self.tests.len();
                let test = self.tests.entry(atom.clone()).or_insert(Test {
                    id,
                    last_group: 0,
                    repeated: false,
                });
                test.repeated |= test.last_group == group;
                test.last_group = group;
                format!("test{}(@TEST_ARGS@)", test.id)
            }
            Predicate::Not(inner) => format!("!({})", self.predicate(group, inner)),
            Predicate::All(left, right) => {
                format!(
                    "({} && {})",
                    self.predicate(group, left),
                    self.predicate(group, right)
                )
            }
            Predicate::Any(left, right) => {
                format!(
                    "({} || {})",
                    self.predicate(group, left),
                    self.predicate(group, right)
                )
            }
        }
    }

    /// Advance all time bases before testing frequency. Edge detection and
    /// changed values observe every source tick, even off-phase or cooling down.
    fn timer(&mut self, filter: &Filter, body: &mut String) -> String {
        let t = &filter.timing;
        let mut reject = Vec::new();
        if let Some(limit) = t.take {
            self.count("delivered");
            writeln!(body, "if (delivered[slot] >= {limit}L) return false;").unwrap();
        }
        if let Some(period) = t.every.filter(|n| *n > 1) {
            self.count("phase");
            writeln!(body, "if (++phase[slot] == {period}L) phase[slot] = 0L;").unwrap();
            reject.push(format!("phase[slot] != {}L", t.offset.unwrap_or(0)));
        }
        if t.cooldown.is_some_and(|n| n > 1) {
            self.count("remaining");
            body.push_str("if (remaining[slot] != 0L) --remaining[slot];\n");
            reject.push("remaining[slot] != 0L".into());
        }
        reject.join(" || ")
    }

    fn transition(&mut self, filter: &Filter, body: &mut String) {
        let t = &filter.timing;
        if let Some(edge) = t.edge {
            self.flag("previous");
            body.push_str("boolean before = previous[slot];\n");
            if let Some(n) = t.debounce.filter(|n| *n > 1) {
                self.count("stable");
                writeln!(
                    body,
                    "if (pass != before && ++stable[slot] < {n}L) pass = before;"
                )
                .unwrap();
                body.push_str("else stable[slot] = 0L;\n");
            }
            body.push_str("previous[slot] = pass;\n");
            body.push_str(match edge {
                Edge::Enter => "pass = pass && !before;\n",
                Edge::Exit => "pass = !pass && before;\n",
                Edge::Change => "pass = pass != before;\n",
            });
        } else if let Some(n) = t.debounce.filter(|n| *n > 1) {
            self.count("stable");
            body.push_str("if (!pass) stable[slot] = 0L;\n");
            writeln!(body, "else if (stable[slot] < {n}L) ++stable[slot];").unwrap();
            writeln!(body, "pass = stable[slot] == {n}L;").unwrap();
        }
        if let Some(change) = t.changed {
            self.flag("observed");
            self.count("last");
            if Sample::from_change(change).vector() {
                self.count("lastY");
                self.count("lastZ");
                body.push_str("pass = pass && observed[slot] && (last[slot] != value || lastY[slot] != y || lastZ[slot] != z);\n");
                body.push_str("lastY[slot] = y;\nlastZ[slot] = z;\n");
            } else {
                body.push_str("pass = pass && observed[slot] && last[slot] != value;\n");
            }
            body.push_str("observed[slot] = true;\nlast[slot] = value;\n");
        }
    }

    // Only connection-scoped listeners with history need a peer stamp.
    // Clear their slot in place. Other listeners may share these arrays.
    fn peer_reset(&mut self) {
        if !self.fields.contains_key("peers") {
            return;
        }
        self.methods
            .push_str("\n            private void resetPeer(int slot, long peer) {\n");
        for (&name, &ty) in &self.fields {
            let value = match (name, ty) {
                ("peers", _) => "peer",
                (_, "boolean") => "false",
                _ => "0L",
            };
            writeln!(self.methods, "                {name}[slot] = {value};").unwrap();
        }
        self.methods.push_str("            }\n");
    }

    fn group(&mut self, index: usize, filter: &Filter, admission: Option<usize>) {
        let mut body = String::new();
        if filter.player {
            body.push_str("if (player == null) return false;\n");
        }
        if filter.world {
            body.push_str("if (world == null) return false;\n");
        }
        let t = &filter.timing;
        let tracks = t.edge.is_some() || t.changed.is_some() || t.debounce.is_some_and(|n| n > 1);
        let mut timer = String::new();
        let reject = self.timer(filter, &mut timer);
        let scoped_history = filter.scoped && (tracks || !timer.is_empty() || t.skip.is_some());
        if scoped_history {
            self.count("peers");
            body.push_str("long peer = frame.session.token;\nif (peer == 0L) return false;\n");
            body.push_str("if (peers[slot] != peer) resetPeer(slot, peer);\n");
        } else if filter.scoped {
            body.push_str("if (frame.session.token == 0L) return false;\n");
        }
        body.push_str(&timer);
        if !reject.is_empty() {
            if tracks {
                // A getter may synchronously fire more ticks. Keep this slot's
                // phase reservation even when the nested call moves the clock.
                writeln!(body, "boolean blocked = {reject};").unwrap();
            } else {
                writeln!(body, "if ({reject}) return false;").unwrap();
            }
        }
        if tracks {
            writeln!(
                body,
                "boolean pass = {};",
                self.predicate(index, &filter.predicate)
            )
            .unwrap();
            if let Some(change) = t.changed {
                let sample = Sample::from_change(change);
                let name = sample.name;
                self.changes.insert(name, sample);
                if sample.vector() {
                    writeln!(body, "frame.{name}(player);").unwrap();
                    writeln!(
                        body,
                        "long value = frame.{name}X, y = frame.{name}Y, z = frame.{name}Z;"
                    )
                    .unwrap();
                } else {
                    writeln!(body, "long value = frame.{name}(player);").unwrap();
                }
            }
        } else if filter.predicate != Predicate::Constant(true) {
            writeln!(
                body,
                "if (!({})) return false;",
                self.predicate(index, &filter.predicate)
            )
            .unwrap();
        }
        // A nested tick can replace the connection with the same player and
        // level. A retired frame must not commit over its successor's state.
        let reads = !matches!(filter.predicate, Predicate::Constant(_)) || t.changed.is_some();
        if scoped_history && reads {
            body.push_str("if (frame.session.token == 0L) return false;\n");
        }
        if tracks {
            self.transition(filter, &mut body);
            if reject.is_empty() {
                body.push_str("if (!pass) return false;\n");
            } else {
                body.push_str("if (!pass || blocked) return false;\n");
            }
        }
        // A nested invocation in a getter can consume the last delivery or
        // start a cooldown. Commit the slot only after all its reads return.
        if reads {
            if let Some(limit) = t.take {
                writeln!(body, "if (delivered[slot] >= {limit}L) return false;").unwrap();
            }
            if t.cooldown.is_some_and(|n| n > 1) {
                body.push_str("if (remaining[slot] != 0L) return false;\n");
            }
        }
        if let Some(skip) = t.skip {
            self.count("skipped");
            writeln!(body, "if (skipped[slot] < {skip}L) {{").unwrap();
            body.push_str("    ++skipped[slot];\n    return false;\n}\n");
        }
        if let Some(cooldown) = t.cooldown.filter(|n| *n > 1) {
            writeln!(body, "remaining[slot] = {cooldown}L;").unwrap();
        }
        if t.take.is_some() {
            body.push_str("++delivered[slot];\n");
        }
        // Admission follows all time/edge accounting. A busy listener sees
        // the same changes as one rejected by the authoritative Rust gate.
        if filter.admission {
            let base = admission.expect("selected async registration has busy words");
            let limit = 32 * fabric_codegen::usage::ADMISSION_WORDS;
            writeln!(body,"if (slot < {limit} && (Registrations.count({base} + (slot >>> 5)) & (1 << (slot & 31))) != 0) return false;").unwrap();
        }
        if !filter.snapshot.is_empty() {
            writeln!(body, "frame.requested |= {};", filter.snapshot.bits()).unwrap();
        }
        body.push_str("return true;\n");
        writeln!(
            self.methods,
            "\n            private boolean group{index}(int slot@PARAMS@) {{"
        )
        .unwrap();
        for line in body.lines() {
            writeln!(self.methods, "                {line}").unwrap();
        }
        self.methods.push_str("            }\n");
    }
}

fn expression(atom: &Atom, player: bool, world: bool) -> String {
    let active = if world { "" } else { "world != null && " };
    let connected = if player { "" } else { "player != null && " };
    match atom {
        Atom::ServerGuard(guard) => format!("{}.{}(source)", guard.class(), guard.method()),
        Atom::Ready => "Registrations.count(256 + EVENT) != 0".to_owned(),
        Atom::Screen(class) => format!("source.gui.screen() instanceof {class}"),
        Atom::Focused => "source.isWindowActive()".to_owned(),
        Atom::Singleplayer => format!("{active}source.hasSingleplayerServer()"),
        Atom::Multiplayer => format!("{active}!source.hasSingleplayerServer()"),
        Atom::Overworld => format!("{active}world.dimension() == {LEVEL}.OVERWORLD"),
        Atom::Nether => format!("{active}world.dimension() == {LEVEL}.NETHER"),
        Atom::End => format!("{active}world.dimension() == {LEVEL}.END"),
        Atom::Sneaking => format!("{connected}player.isShiftKeyDown()"),
        Atom::Sprinting => format!("{connected}player.isSprinting()"),
        Atom::OnGround => format!("{connected}player.onGround()"),
        Atom::InWater => format!("{connected}player.isInWater()"),
        Atom::Creative => format!("{connected}player.isCreative()"),
        Atom::Spectator => format!("{connected}player.isSpectator()"),
    }
}

fn switches(count: usize, methods: &mut String) -> String {
    const UNKNOWN: &str = "throw new LinkageError(\"Unknown tick registration \" + group)";
    if count == 1 {
        return format!(
            "                if (group == 1) return group1(slot@ARGS@);\n                {UNKNOWN};"
        );
    }
    let mut select = String::new();
    let pages = count.div_ceil(SWITCH_WIDTH);
    if pages > 1 {
        writeln!(
            select,
            "                return switch ((group - 1) / {SWITCH_WIDTH}) {{"
        )
        .unwrap();
    }
    for page in 0..pages {
        let mut branches = String::from("                return switch (group) {\n");
        let first = page * SWITCH_WIDTH + 1;
        for n in first..=count.min(first + SWITCH_WIDTH - 1) {
            writeln!(
                branches,
                "                    case {n} -> group{n}(slot@ARGS@);"
            )
            .unwrap();
        }
        writeln!(
            branches,
            "                    default -> {UNKNOWN};\n                }};"
        )
        .unwrap();
        if pages == 1 {
            return branches;
        }
        writeln!(
            select,
            "                    case {page} -> page{page}(group, slot@ARGS@);"
        )
        .unwrap();
        writeln!(methods, "\n            private boolean page{page}(int group, int slot@PARAMS@) {{\n{branches}            }}").unwrap();
    }
    writeln!(
        select,
        "                    default -> {UNKNOWN};\n                }};"
    )
    .unwrap();
    select
}

#[derive(Default)]
struct Invocation {
    shared: u8,
    fields: String,
    context: String,
    scratch: String,
    grow: String,
    prepare: String,
    params: Vec<String>,
    args: Vec<&'static str>,
}

impl Invocation {
    fn parameter(&mut self, ty: &str, name: &'static str, value: Option<&str>) {
        self.params.push(format!("{ty} {name}"));
        self.args.push(name);
        if let Some(value) = value {
            writeln!(self.prepare, "                var {name} = {value};").unwrap();
        }
    }

    fn inputs(&mut self, state: &State, groups: &[Filter], epoch: bool, owner: &str) {
        let player = groups.iter().any(|g| g.player)
            || state.tests.keys().any(|atom| {
                matches!(
                    atom,
                    Atom::Sneaking
                        | Atom::Sprinting
                        | Atom::OnGround
                        | Atom::InWater
                        | Atom::Creative
                        | Atom::Spectator
                )
            });
        let world = groups.iter().any(|g| g.world)
            || state.tests.keys().any(|atom| {
                matches!(
                    atom,
                    Atom::Singleplayer
                        | Atom::Multiplayer
                        | Atom::Overworld
                        | Atom::Nether
                        | Atom::End
                )
            });
        let source = state.tests.keys().any(|atom| {
            matches!(
                atom,
                Atom::Focused
                    | Atom::Singleplayer
                    | Atom::Multiplayer
                    | Atom::Screen(_)
                    | Atom::ServerGuard(_)
            )
        });
        if source {
            self.parameter(owner, "source", None);
        }
        if player {
            self.parameter(PLAYER, "player", (!epoch).then_some("source.player"));
            if groups.iter().any(|filter| filter.scoped) {
                self.scratch
                    .push_str("                private Session session;\n");
                self.prepare.push_str(
                    r"                var session = Session.NONE;
                if (player != null) {
                    var scope = Session.scope(source);
                    var before = scope.latest;
                    var handler = source.getConnection();
                    if (player == source.player) session = Session.capture(scope, before, handler);
                }
                frame.session = session;
",
                );
            }
        }
        if world {
            self.parameter(WORLD, "world", (!epoch).then_some("source.level"));
        }
    }

    fn timers(&mut self, state: &State, epoch: bool) {
        let mut reset = String::new();
        for (name, ty) in &state.fields {
            writeln!(self.fields, "            private {ty}[] {name};").unwrap();
            writeln!(self.grow, "                {name} = {name} == null ? new {ty}[size] : java.util.Arrays.copyOf({name}, size);").unwrap();
            let zero = if *ty == "boolean" { "false" } else { "0L" };
            writeln!(
                reset,
                "                    java.util.Arrays.fill(state.{name}, {zero});"
            )
            .unwrap();
        }
        if epoch {
            self.fields.push_str(
                "            private java.lang.ref.WeakReference<Object> lastPlayer, lastWorld;\n",
            );
            self.context.push_str(
                r"                var player = source.player;
                var world = source.level;
                if ((player == null ? state.lastPlayer != null : state.lastPlayer == null || !state.lastPlayer.refersTo(player))
                        || (world == null ? state.lastWorld != null : state.lastWorld == null || !state.lastWorld.refersTo(world))) {
                    // A getter can fire a nested tick in a new world. Leave the
                    // suspended session intact, including its in-flight limits.
                    if (state.frame != null) state = entry.state = new Tick@ID@();
                    state.lastPlayer = player == null ? null : new java.lang.ref.WeakReference<>(player);
                    state.lastWorld = world == null ? null : new java.lang.ref.WeakReference<>(world);
",
            );
            self.context.push_str(&reset);
            self.context.push_str("                }\n");
        }
    }

    /// Cache the value, never the decision. Listener baselines and delivery
    /// limits remain independent. A nested getter uses its own scratch frame.
    fn changes(&mut self, state: &State, groups: &[Filter]) {
        if state.changes.is_empty() {
            return;
        }
        self.scratch
            .push_str("                private int sampled;\n");
        // A single listener can both compare and capture the same field.
        let observed = state
            .changes
            .values()
            .fold(0, |bits, sample| bits | sample.bit);
        self.shared = observed & Snapshot::union(groups).bits();
        let guard = if self.shared != 0 {
            ""
        } else {
            "if (frame.size > 1) "
        };
        writeln!(self.prepare, "                {guard}frame.sampled = 0;").unwrap();
        for (index, &Sample { name, read, bit }) in state.changes.values().enumerate() {
            let flag = 1 << index;
            let cache = if self.shared & bit != 0 {
                "true"
            } else {
                "size > 1"
            };
            if matches!(bit, Snapshot::POSITION | Snapshot::VELOCITY) {
                writeln!(
                    self.scratch,
                    r"                private long {name}X, {name}Y, {name}Z;
                private void {name}({PLAYER} player) {{
                    if ({cache} && (sampled & {flag}) != 0) return;
                    var value = {read};
                    {name}X = Double.doubleToRawLongBits(value.x);
                    {name}Y = Double.doubleToRawLongBits(value.y);
                    {name}Z = Double.doubleToRawLongBits(value.z);
                    if ({cache}) sampled |= {flag};
                }}"
                )
                .unwrap();
                continue;
            }
            writeln!(
                self.scratch,
                r"                private long {name};
                private long {name}({PLAYER} player) {{
                    if ({cache} && (sampled & {flag}) != 0) return {name};
                    long value = {read};
                    if ({cache}) {{
                        {name} = value;
                        sampled |= {flag};
                    }}
                    return value;
                }}"
            )
            .unwrap();
        }
    }

    // Different predicates can ask for the same mutable input. Sample it
    // at first use, retaining only a primitive in this invocation's frame.
    fn shared_inputs(&mut self, state: &State) -> BTreeMap<Atom, String> {
        let mut shared = BTreeMap::new();
        if state.tests.contains_key(&Atom::Singleplayer)
            && state.tests.contains_key(&Atom::Multiplayer)
        {
            self.prepare.push_str("                frame.mode = 0;\n");
            writeln!(
                self.scratch,
                r"                private int mode;
                private boolean singleplayer({CLIENT} source) {{
                    if (mode == 0) mode = source.hasSingleplayerServer() ? 1 : -1;
                    return mode == 1;
                }}"
            )
            .unwrap();
            shared.insert(Atom::Singleplayer, "frame.singleplayer(source)".to_owned());
            shared.insert(Atom::Multiplayer, "!frame.singleplayer(source)".to_owned());
        }
        let dimensions = [
            (Atom::Overworld, "OVERWORLD"),
            (Atom::Nether, "NETHER"),
            (Atom::End, "END"),
        ];
        let selected = dimensions
            .into_iter()
            .filter(|(atom, _)| state.tests.contains_key(atom));
        if selected.clone().nth(1).is_some() {
            self.prepare
                .push_str("                frame.dimension = 0;\n");
            writeln!(
                self.scratch,
                r"                private int dimension;
                private int dimension({WORLD} world) {{
                    if (dimension != 0) return dimension;
                    var key = world.dimension();"
            )
            .unwrap();
            for (index, (atom, key)) in selected.enumerate() {
                let id = index + 1;
                writeln!(
                    self.scratch,
                    "                    if (key == {LEVEL}.{key}) return dimension = {id};"
                )
                .unwrap();
                shared.insert(atom, format!("frame.dimension(world) == {id}"));
            }
            self.scratch
                .push_str("                    return dimension = -1;\n                }\n");
        }
        shared
    }

    // When a second screen type is selected, the first reachable screen
    // test samples all memberships. Keep only the existing bits per frame,
    // including negative results for a null screen or overlapping types.
    fn screens(&mut self, state: &State) {
        writeln!(
            self.scratch,
            r"                private void sampleScreens({CLIENT} source) {{
                    var screen = source.gui.screen();"
        )
        .unwrap();
        for (atom, test) in &state.tests {
            if let Atom::Screen(class) = atom {
                let (word, bit) = (test.id / 64, test.id % 64);
                writeln!(self.scratch, r"                    if (screen instanceof {class}) matched{word} |= 1L << {bit};
                    evaluated{word} |= 1L << {bit};").unwrap();
            }
        }
        self.scratch.push_str("                }\n");
    }

    /// Each generated test runs on demand in ordinary short-circuit order.
    /// Bits exist only for predicates actually present in this event.
    fn tests(&mut self, state: &mut State, groups: &[Filter], screen: bool) {
        if state.tests.is_empty() {
            return;
        }
        let player = groups.iter().all(|g| g.player);
        let world = groups.iter().all(|g| g.world);
        let shared = self.shared_inputs(state);
        if screen {
            self.screens(state);
        }
        let mut words = BTreeMap::new();
        for (atom, test) in &state.tests {
            if !shared.contains_key(atom) {
                *words.entry(test.id / 64).or_insert(false) |=
                    test.repeated || screen && matches!(atom, Atom::Screen(_));
            }
        }
        for (word, repeat) in words {
            writeln!(
                self.scratch,
                "                private long evaluated{word}, matched{word};"
            )
            .unwrap();
            let guard = if repeat { "" } else { "if (frame.size > 1) " };
            writeln!(
                self.prepare,
                "                {guard}frame.evaluated{word} = frame.matched{word} = 0L;"
            )
            .unwrap();
        }
        for (atom, test) in &state.tests {
            let id = test.id;
            if let Some(read) = shared.get(atom) {
                let active = if world { "" } else { "world != null && " };
                writeln!(
                    state.methods,
                    r"
            private boolean test{id}(@TEST_PARAMS@) {{
                return {active}{read};
            }}"
                )
                .unwrap();
                continue;
            }
            let (word, bit) = (id / 64, id % 64);
            if screen && matches!(atom, Atom::Screen(_)) {
                writeln!(
                    state.methods,
                    r"
            private boolean test{id}(@TEST_PARAMS@) {{
                long bit = 1L << {bit};
                if ((frame.evaluated{word} & bit) == 0L) frame.sampleScreens(source);
                return (frame.matched{word} & bit) != 0L;
            }}"
                )
                .unwrap();
                continue;
            }
            let cache = if test.repeated {
                "true"
            } else {
                "frame.size > 1"
            };
            let code = expression(atom, player, world);
            writeln!(
                state.methods,
                r"
            private boolean test{id}(@TEST_PARAMS@) {{
                long bit = 1L << {bit};
                if ({cache} && (frame.evaluated{word} & bit) != 0L) return (frame.matched{word} & bit) != 0L;
                boolean result = {code};
                if ({cache}) {{
                    if (result) frame.matched{word} |= bit;
                    frame.evaluated{word} |= bit;
                }}
                return result;
            }}"
            )
            .unwrap();
        }
    }
}

fn fire(event: &Event, groups: &[Filter], layout: Layout, invocation: &mut Invocation) -> String {
    let payload =
        snapshot::Payload::emit(invocation, fabric_codegen::filters::Snapshot::union(groups));
    let mut args = vec!["source"];
    if groups.iter().any(Filter::captures_player) {
        args.push("player");
    }
    if groups.iter().any(Filter::captures_world) {
        args.push("world");
    }
    args.push("tail");
    args.extend(payload.objects);
    args.resize(layout.objects, "null");
    args.push("first");
    args.extend(payload.scalars);
    args.resize(layout.objects + layout.scalars, "0L");
    let name = if groups.iter().any(|filter| filter.scoped) {
        // Read the token after the last getter. A disconnect nested inside
        // a Java getter invalidates only the suspended session object.
        args.push("session.publish(any)");
        "fireSession"
    } else {
        "fire"
    };
    format!("{}{name}({}, {})", payload.code, event.id, args.join(", "))
}

pub(super) fn tick_source(event: &Event) -> &'static str {
    match event.args[0].ty.as_str() {
        "Minecraft" => CLIENT,
        "MinecraftServer" => "net.minecraft.server.MinecraftServer",
        "ClientLevel" => WORLD,
        "ServerLevel" => "net.minecraft.server.level.ServerLevel",
        _ => unreachable!("validated tick source"),
    }
}

// The filter parser only accepts Ready as a standalone tick operation.
// Its sole input is one event-wide count, independent of the owner and slot.
fn ready_only(groups: &[Filter]) -> bool {
    matches!(groups, [group] if group.predicate == Predicate::Test(Atom::Ready))
}

// The compiler sorts guard markers before ready. Keep all temporal
// combinations and more complex plans on the stateful implementation.
fn routed_guard(groups: &[Filter]) -> Option<&fabric_codegen::filters::ServerGuard> {
    let (guard, rest) = groups.split_first()?;
    let Predicate::Test(Atom::ServerGuard(method)) = &guard.predicate else {
        return None;
    };
    (guard.timing == Default::default() && (rest.is_empty() || ready_only(rest))).then_some(method)
}

pub(super) fn routed_tick(groups: &[Filter]) -> bool {
    ready_only(groups) || routed_guard(groups).is_some()
}

pub(super) fn uses_routes(plan: &Plan) -> bool {
    plan.filtered_interactions() || plan.filters.values().any(|groups| routed_tick(groups))
}

pub(super) fn uses_contexts(plan: &Plan) -> bool {
    plan.filters
        .values()
        .any(|groups| groups.iter().any(|g| g.interaction.is_none()) && !routed_tick(groups))
}

pub(super) fn tick(
    event: &Event,
    groups: &[Filter],
    layout: Layout,
    admission: Option<usize>,
) -> String {
    let source = tick_source(event);
    if routed_tick(groups) {
        let fire = fire(event, groups, layout, &mut Invocation::default());
        let template = if let Some(guard) = routed_guard(groups) {
            let ready = groups.len() == 2;
            super::selected(
                include_str!("../../../../java/bridge/GuardTick.java.in"),
                |key| {
                    assert_eq!(key, "ready");
                    ready
                },
            )
            .replace(
                "@OUTCOMES@",
                if ready { "4, 15, 10, 12" } else { "2, 3, 2" },
            )
            .replace("@GUARD@", &format!("{}.{}", guard.class(), guard.method()))
        } else {
            include_str!("../../../../java/bridge/ReadyTick.java.in").to_owned()
        };
        return template
            .replace("@ID@", &event.id.to_string())
            .replace("@OWNER@", &event.owner)
            .replace("@NAME@", &event.name)
            .replace("@SOURCE@", source)
            .replace("@FIRE@", &fire);
    }
    let pending = if groups.iter().any(|filter| filter.scoped) {
        " && !session.pending()"
    } else {
        ""
    };
    let mut state = State::default();
    for (index, filter) in groups.iter().enumerate() {
        state.group(index + 1, filter, admission);
    }
    state.peer_reset();
    let epoch = source == CLIENT && !state.fields.is_empty();
    let screen = state
        .tests
        .keys()
        .filter(|atom| matches!(atom, Atom::Screen(_)))
        .count()
        > 1;
    let mut invocation = Invocation::default();
    invocation.inputs(&state, groups, epoch, source);
    invocation.timers(&state, epoch);
    invocation.changes(&state, groups);
    invocation.tests(&mut state, groups, screen);
    let select = switches(groups.len(), &mut state.methods);
    let fire = fire(event, groups, layout, &mut invocation);
    let args = invocation.args.join(", ");
    let params = invocation.params.join(", ");
    let comma = if args.is_empty() { "" } else { ", " };
    let (context_args, context_params) = if epoch {
        (
            ", player, world",
            format!(", {PLAYER} player, {WORLD} world"),
        )
    } else {
        ("", String::new())
    };
    include_str!("../../../../java/bridge/Tick.java.in")
        .replace("@CONTEXT@", invocation.context.trim_end())
        .replace("@CONTEXT_ARGS@", context_args)
        .replace("@CONTEXT_PARAMS@", &context_params)
        .replace("@ID@", &event.id.to_string())
        .replace("@OWNER@", &event.owner)
        .replace("@NAME@", &event.name)
        .replace("@SOURCE@", source)
        .replace("@FIELDS@", invocation.fields.trim_end())
        .replace("@SCRATCH@", invocation.scratch.trim_end())
        .replace("@GROW@", invocation.grow.trim_end())
        .replace("@PREPARE@", invocation.prepare.trim_end())
        .replace("@FIRE@", &fire)
        .replace("@PENDING@", pending)
        .replace("@SELECT@", &select)
        .replace("@METHODS@", &state.methods)
        .replace("@ARGS@", &format!("{comma}{args}"))
        .replace("@PARAMS@", &format!("{comma}{params}"))
        .replace("@TEST_ARGS@", &args)
        .replace("@TEST_PARAMS@", &params)
}

#[cfg(test)]
mod tests {
    use super::super::adapters;
    use anyhow::Result;
    use fabric_codegen::usage::{Mode, Selection};

    fn selected(keys: &[&str]) -> Result<String> {
        let calls = keys.iter().copied().map(str::to_owned).collect();
        Ok(adapters(&Selection::new(Mode::Selected, calls).plan()?))
    }

    #[test]
    fn held_items_keep_the_gate_and_cleanup_local_to_selected_routes() -> Result<()> {
        let basic = selected(&["filter.109.server.main"])?;
        assert!(!basic.contains("class Gate") && !basic.contains("choose(a0"));
        let routed = selected(&[
            "filter.109.server.main.held_1",
            "event.ServerPlayConnectionEvents.DISCONNECT",
        ])?;
        assert_eq!(routed.matches("class Gate").count(), 1);
        assert_eq!(routed.matches("choose(a0, a1, a2)").count(), 1);
        assert_eq!(routed.matches("Held.observers").count(), 1);
        assert!(!routed.contains(".DISCONNECT.register"));
        Ok(())
    }

    #[test]
    fn sessions_add_one_primitive_only_when_requested() -> Result<()> {
        let ordinary = selected(&["filter.38.player.pending_1"])?;
        assert!(!ordinary.contains("class Session") && !ordinary.contains("fireSession("));
        let scoped = selected(&["filter.38.player.session_pending_1"])?;
        assert!(scoped.contains("long bits0, long session);"));
        assert_eq!(scoped.matches("Session.retire(a1, a0)").count(), 1);
        assert_eq!(scoped.matches("Session.retire(a0, null)").count(), 1);
        assert!(scoped.contains("return fireSession("));
        assert_eq!(
            scoped
                .matches("ClientPlayConnectionEvents.JOIN.register")
                .count(),
            1
        );
        let control = selected(&["filter.38.player.session_pending_8"])?;
        assert!(control.contains("null, null, 0L, 0L, Session.current(a2, a0).token"));
        let observed = selected(&[
            "filter.38.player.session_pending_8",
            "event.ClientPlayConnectionEvents.JOIN",
        ])?;
        assert_eq!(
            observed
                .matches("ClientPlayConnectionEvents.JOIN.register")
                .count(),
            1
        );
        assert!(observed.contains("a0, a1, a2, 0L, 0L, Session.current(a2, a0).token"));
        let read = scoped.find("stackData(player.getInventory())").unwrap();
        let mark = scoped.find("var before = scope.latest;").unwrap();
        let lookup = scoped.find("source.getConnection()").unwrap();
        let capture = scoped
            .find("Session.capture(scope, before, handler)")
            .unwrap();
        assert!(mark < lookup && lookup < capture && capture < read);
        assert_eq!(scoped.matches("source.getConnection()").count(), 1);
        assert!(read < scoped.find("first, session.publish(any))").unwrap());
        assert!(scoped.contains("if (any == 0L && !session.pending()) return;"));
        assert!(ordinary.contains("if (any == 0L) return;"));
        Ok(())
    }

    #[test]
    fn only_scoped_temporal_groups_track_peer_changes() -> Result<()> {
        let plain = selected(&[
            "filter.38.player.slot.snapshot_8",
            "filter.38.player.session_pending_8",
        ])?;
        assert!(!plain.contains("peers[") && !plain.contains("resetPeer("));
        for op in [
            "slot",
            "take_1",
            "skip_1",
            "every_2",
            "cooldown_2",
            "sneaking.when.enter",
            "sneaking.when.debounce_2",
        ] {
            let timed = selected(&[
                &format!("filter.38.player.{op}.session_pending_8"),
                "filter.38.player.take_1.snapshot_8",
            ])?;
            assert_eq!(timed.matches("resetPeer(slot, peer)").count(), 1);
            assert!(timed.contains("peers[slot] = peer;"));
            if op == "slot" {
                let read = timed
                    .find("long value = frame.selectedSlot(player);")
                    .unwrap();
                let check = timed[read..].find("frame.session.token == 0L").unwrap();
                assert!(check < timed[read..].find("last[slot] = value;").unwrap());
            }
        }
        Ok(())
    }

    #[test]
    fn saturation_checks_follow_edge_accounting_but_precede_capture() -> Result<()> {
        let ordinary = selected(&["filter.38.player.snapshot_1"])?;
        assert!(ordinary.contains("reinterpret(512L * Integer.BYTES)"));
        assert!(!ordinary.contains("slot >>> 5"));
        let filtered = selected(&[
            "filter.38.player.take_3.pending_1",
            "filter.37.player.pending_8",
        ])?;
        assert!(filtered.contains("reinterpret(576L * Integer.BYTES)"));
        assert!(filtered.contains("slot < 1024 && (Registrations.count(512 + (slot >>> 5))"));
        let gate = filtered
            .find("slot < 1024 && (Registrations.count(544 + (slot >>> 5))")
            .unwrap();
        assert!(filtered.find("++delivered[slot];").unwrap() < gate);
        assert!(gate < filtered.find("frame.requested |= 1;").unwrap());
        Ok(())
    }

    #[test]
    fn payload_readers_follow_retained_selectors_and_eligibility() -> Result<()> {
        let ordinary = selected(&["filter.38.player"])?;
        assert!(!ordinary.contains("requested"));
        let vector = selected(&["filter.38.player.snapshot_2"])?;
        assert!(vector.contains("fire(38, source, tail, first, px, py, pz)"));
        for unavailable in [
            "player.getDeltaMovement()",
            "player.getHealth()",
            "player.getInventory()",
            "frame.values",
        ] {
            assert!(!vector.contains(unavailable), "{unavailable}");
        }
        let source = selected(&[
            "filter.38.player.world",
            "filter.38.player.snapshot_1",
            "filter.38.player.sprinting.when.snapshot_14",
            "filter.38.player.sneaking.when.snapshot_15",
        ])?;
        for read in [
            "player.position()",
            "player.getDeltaMovement()",
            "player.getHealth()",
            "stackData(player.getInventory())",
        ] {
            assert_eq!(source.matches(read).count(), 1, "{read}");
            assert!(source.find("if (any == 0L) return;").unwrap() < source.find(read).unwrap());
        }
        assert!(source.contains("frame.requested |= 14;"));
        assert!(source.contains("if ((frame.requested & 1) != 0)"));
        assert!(source.contains("if ((frame.requested & 12) != 0)"));
        assert!(source.contains("frame.values = new long[4]"));
        assert!(source.contains(
            "fire(38, source, player, world, tail, inventory, overflow, first, px, py, pz)"
        ));
        Ok(())
    }

    #[test]
    fn unfiltered_owner_has_no_control_symbols_or_state_tables() -> Result<()> {
        let client = "event.ClientTickEvents.END_CLIENT_TICK";
        let server = "event.ServerTickEvents.END_SERVER_TICK";
        for key in [client, server] {
            let source = selected(&[key])?;
            for absent in [
                "dispatchCounts",
                "Registrations",
                "class Tick",
                "class Routes",
            ] {
                assert!(!source.contains(absent), "unexpected {absent}");
            }
            assert_eq!(source.matches(".register(").count(), 1);
        }
        // An ordinary listener on the other side needs no route of its own.
        for (ordinary, ready) in [(client, "filter.63.ready"), (server, "filter.38.ready")] {
            let source = selected(&[ordinary, ready])?;
            assert_eq!(source.matches("new Routes(").count(), 1);
            assert_eq!(source.matches(".register(").count(), 2);
            assert!(!source.contains("class TickContexts"));
        }
        Ok(())
    }

    #[test]
    fn changed_inputs_are_lazy_and_shared_across_registration_groups() -> Result<()> {
        let ordinary = selected(&["filter.38.player.sprinting.when"])?;
        assert!(!ordinary.contains("sampled"));
        let source = selected(&["filter.38.player.slot", "filter.38.player.slot.take_2"])?;
        assert_eq!(
            source
                .matches("player.getInventory().getSelectedSlot()")
                .count(),
            1
        );
        assert_eq!(source.matches("frame.selectedSlot(player)").count(), 2);
        assert!(source.contains("if (frame.size > 1) frame.sampled = 0;"));
        assert!(!source.contains("player.chunkPosition()"));
        assert!(!source.contains("player.blockPosition()"));
        let limited = source.split_once("if (delivered[slot] >= 2L)").unwrap().1;
        assert!(limited.contains("frame.selectedSlot(player)"));
        Ok(())
    }

    #[test]
    fn stateless_server_routes_preserve_guards_without_tick_contexts() -> Result<()> {
        let guard = "filter.63.guard_org/demo/Clock#due";
        let single = selected(&[guard])?;
        assert!(single.contains("Routes.compile(groups, 2, 3, 2)"));
        assert!(!single.contains("256 + EVENT"));
        let shared = selected(&[guard, "filter.63.ready", "filter.109.server.main.held_1"])?;
        assert!(shared.contains("Routes.compile(groups, 4, 15, 10, 12)"));
        assert!(shared.contains("Integer.compare(ready, predicate)"));
        for source in [&single, &shared] {
            assert_eq!(source.matches("org.demo.Clock.due(source)").count(), 1);
            assert_eq!(source.matches("class Routes").count(), 1);
            assert!(!source.contains("class TickContexts") && !source.contains("class Scratch"));
        }
        for stateful in [
            "filter.63.guard_org/demo/Clock#due.every_2",
            "filter.63.guard_org/demo/Clock#due.take_1",
            "filter.63.guard_org/demo/Clock#due.enter",
            "filter.63.guard_org/demo/Other#due",
        ] {
            let full = selected(&[guard, stateful, "filter.63.ready"])?;
            assert!(full.contains("class TickContexts") && full.contains("class Scratch"));
        }
        Ok(())
    }

    #[test]
    fn server_predicate_is_evaluated_once_and_can_share_readiness_routes() -> Result<()> {
        let source = selected(&[
            "filter.63.guard_org/demo/Clock#due",
            "filter.63.guard_org/demo/Clock#due.every_2",
            "filter.63.ready",
        ])?;
        assert_eq!(source.matches("org.demo.Clock.due(source)").count(), 1);
        assert_eq!(source.matches("Tick63::accept").count(), 1);
        assert!(source.contains("net.minecraft.server.MinecraftServer source"));
        assert!(source.contains("Registrations.count(256 + EVENT)"));
        assert!(
            !source.contains("net.minecraft.client.") && !source.contains("java.lang.reflect.")
        );
        Ok(())
    }

    #[test]
    fn vector_samples_share_primitive_words_only_when_selected() -> Result<()> {
        let slot = selected(&["filter.38.player.slot"])?;
        assert!(!slot.contains("lastY") && !slot.contains("lastZ"));
        let plain = selected(&["filter.38.player.every_2.snapshot_2"])?;
        assert!(!plain.contains("positionBits") && !plain.contains("frame.sampled"));
        let position = selected(&["filter.38.player.coordinates.snapshot_2"])?;
        assert_eq!(position.matches("player.position()").count(), 1);
        assert_eq!(position.matches("frame.positionBits(player)").count(), 2);
        assert!(!position.contains("getDeltaMovement") && !position.contains("frame.values"));
        let mixed = selected(&[
            "filter.38.player.velocity",
            "filter.38.player.health.snapshot_6",
        ])?;
        assert_eq!(mixed.matches("player.getDeltaMovement()").count(), 1);
        assert_eq!(mixed.matches("player.position()").count(), 1);
        assert_eq!(mixed.matches("frame.velocityBits(player)").count(), 2);
        assert!(!mixed.contains("positionBits"));
        Ok(())
    }

    #[test]
    fn health_snapshots_reuse_the_first_change_sample_even_for_one_listener() -> Result<()> {
        let plain = selected(&["filter.38.player.every_2.snapshot_8"])?;
        assert!(!plain.contains("healthBits") && !plain.contains("frame.sampled"));
        let change = selected(&["filter.38.player.health.snapshot_8"])?;
        assert_eq!(change.matches("player.getHealth()").count(), 1);
        assert_eq!(change.matches("frame.healthBits(player)").count(), 2);
        assert!(
            change
                .lines()
                .any(|line| line.trim() == "frame.sampled = 0;")
        );
        assert!(change.contains("fire(38, source, tail, first, health)"));
        Ok(())
    }

    #[test]
    fn repeating_a_test_in_one_expression_resets_its_cache_even_with_one_listener() -> Result<()> {
        let repeated = selected(&["filter.38.sneaking.sprinting.sneaking.not.or.and.when"])?;
        let reset = "frame.evaluated0 = frame.matched0 = 0L;";
        assert!(repeated.lines().any(|line| line.trim() == reset));
        assert_eq!(repeated.matches("player.isShiftKeyDown()").count(), 1);

        let once = selected(&["filter.38.sneaking.sprinting.or.when"])?;
        assert!(once.contains(&format!("if (frame.size > 1) {reset}")));
        Ok(())
    }

    #[test]
    fn screen_membership_is_sampled_only_on_demand() -> Result<()> {
        let inventory = "filter.38.player.screen_InventoryScreen.when.enter";
        let single = selected(&[inventory])?;
        assert!(single.contains("source.gui.screen() instanceof"));
        assert!(!single.contains("sampleScreens"));
        let mixed = selected(&[
            inventory,
            "filter.38.focused.when.screen_CreativeModeInventoryScreen.when",
            "filter.38.player.sprinting.when",
        ])?;
        assert_eq!(mixed.matches("source.gui.screen()").count(), 1);
        assert_eq!(mixed.matches("frame.sampleScreens(source)").count(), 2);
        assert!(mixed.contains("frame.evaluated0 = frame.matched0 = 0L;"));
        assert!(!mixed.contains("Screen screen"));
        Ok(())
    }

    #[test]
    fn related_tick_tests_share_only_the_inputs_selected_by_the_mod() -> Result<()> {
        let single = selected(&["filter.38.singleplayer.when", "filter.38.nether.when"])?;
        assert!(!single.contains("frame.mode") && !single.contains("frame.dimension"));

        let shared = selected(&[
            "filter.38.singleplayer.when",
            "filter.38.multiplayer.when",
            "filter.38.overworld.when",
            "filter.38.nether.when",
        ])?;
        assert_eq!(shared.matches("source.hasSingleplayerServer()").count(), 1);
        assert_eq!(shared.matches("world.dimension()").count(), 1);
        assert!(shared.contains("world != null && !frame.singleplayer(source)"));
        assert!(shared.contains("frame.dimension = 0;") && shared.contains("frame.mode = 0;"));
        assert!(!shared.contains("Level.END") && !shared.contains("frame.evaluated"));
        Ok(())
    }

    #[test]
    fn multiple_guards_capture_fields_once_and_keep_only_selected_state() -> Result<()> {
        let source = selected(&[
            "filter.38.player.sneaking.when",
            "filter.38.player.sneaking.when.every_20",
            "filter.38.player.sprinting.when",
        ])?;
        assert_eq!(source.matches(".register(").count(), 1);
        assert_eq!(source.matches("source.player").count(), 1);
        assert_eq!(source.matches("player.isShiftKeyDown()").count(), 1);
        assert_eq!(source.matches("player.isSprinting()").count(), 1);
        assert!(source.contains("fire(38, source, player, tail, first)"));
        assert!(source.contains("long[] phase;"));
        assert!(source.contains("address % ValueLayout.JAVA_INT.byteAlignment()"));
        assert!(source.contains("WORD.getAcquire(COUNTS"));
        assert!(source.contains("Reference.reachabilityFence(NativeBridge.class)"));
        assert!(!source.contains("skipped"));
        assert!(!source.contains("boolean[] previous;"));
        assert!(!source.contains("InventoryScreen"));
        assert!(!source.contains("Object[]"));
        assert!(!source.contains("ValueLayout.JAVA_LONG"));
        Ok(())
    }

    #[test]
    fn interactions_keep_only_the_required_routes_and_can_coexist_with_ticks() -> Result<()> {
        let hand = selected(&["filter.107.off"])?;
        assert!(!hand.contains("TickContexts"));
        assert!(!hand.contains("isClientSide()"));
        assert!(hand.contains("new Routes(107, 2, 3, 2)"));
        assert!(
            hand.contains(
                "if (selected == null) return net.minecraft.world.InteractionResult.PASS;"
            )
        );
        let both = selected(&["filter.105.server.main", "filter.38.sneaking.when"])?;
        assert!(both.contains("new Routes(105, 4, 15, 4)"));
        assert!(both.contains("class Tick38"));
        assert!(!both.contains("class Tick105"));
        assert_eq!(both.matches("class Registrations").count(), 1);
        assert_eq!(both.matches(".register(").count(), 2);
        let unfiltered = selected(&["event.UseBlockCallback.EVENT"])?;
        assert!(!unfiltered.contains("class Routes"));
        assert!(!unfiltered.contains("dispatchCounts"));
        Ok(())
    }

    #[test]
    fn nested_selections_keep_distinct_test_words_and_listener_prefixes() -> Result<()> {
        let source = selected(&["filter.38.sneaking.when"])?;
        assert!(source.contains("caller == null ? firstFrame : caller.nested()"));
        assert!(source.contains("long[] tail = frame.begin(size)"));
        assert!(source.contains("offset < size"));
        assert!(source.contains("frame.evaluated0"));
        assert!(!source.contains("frame.evaluated1"));
        Ok(())
    }

    #[test]
    fn server_ticks_emit_no_client_references_and_remove_identity_intervals() -> Result<()> {
        let source = selected(&["filter.63.every_1.cooldown_1"])?;
        assert!(!source.contains("net.minecraft.client"));
        assert!(!source.contains("phase["));
        assert!(!source.contains("remaining["));
        assert!(source.contains("fire(63, source, tail, first)"));
        Ok(())
    }

    #[test]
    fn ready_listener_reads_only_the_event_signal_count() -> Result<()> {
        let source = selected(&["filter.63.ready"])?;
        assert!(source.contains("new Routes(EVENT, 2, 3, 2)"));
        assert!(source.contains("Registrations.count(256 + EVENT) == 0 ? 0 : 1"));
        assert!(source.contains("fire(63, source, tail, first)"));
        for absent in [
            "TickContexts",
            "ThreadLocal",
            "Scratch",
            "InteractionResult",
            "source.player",
        ] {
            assert!(!source.contains(absent), "unexpected {absent}");
        }
        assert_eq!(source.matches(".register(").count(), 1);

        let mixed = selected(&["filter.63.ready", "filter.63.take_1"])?;
        assert!(!mixed.contains("class Routes"));
        assert!(mixed.contains("class TickContexts"));
        assert!(mixed.contains("Registrations.count(256 + EVENT) != 0"));

        let shared = selected(&["filter.63.ready", "filter.109.server.main.held_1"])?;
        assert_eq!(shared.matches("class Routes").count(), 1);
        assert_eq!(shared.matches("class Gate").count(), 1);
        assert!(!shared.contains("TickContexts"));
        assert!(shared.contains("fire(63, source, tail, null, first, 0L)"));
        Ok(())
    }

    #[test]
    fn large_conditions_route_through_bounded_java_methods() -> Result<()> {
        let calls = (1..=1024).map(|n| format!("filter.38.every_{n}")).collect();
        let source = adapters(&Selection::new(Mode::Selected, calls).plan()?);
        assert_eq!(source.matches("private boolean page").count(), 32);
        assert_eq!(source.matches("private boolean group").count(), 1024);
        assert_eq!(source.matches(".register(").count(), 1);
        Ok(())
    }
}
