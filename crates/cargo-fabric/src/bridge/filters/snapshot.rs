//! Populate only fields needed by at least one eligible listener. The per-depth
//! scratch stores primitive words, never game objects or transient byte arrays.
use super::{Change, Invocation, Sample};
use fabric_codegen::filters::Snapshot;
use std::fmt::Write;

#[derive(Default)]
pub(super) struct Payload {
    pub code: String,
    pub objects: Vec<&'static str>,
    pub scalars: Vec<&'static str>,
}

impl Payload {
    fn vector(&mut self, inv: &Invocation, change: Change, names: [&'static str; 3]) {
        let Sample { bit, name, read } = Sample::from_change(change);
        writeln!(self.code, "long {} = 0L;", names.join(" = 0L, ")).unwrap();
        writeln!(self.code, "if ((frame.requested & {bit}) != 0) {{").unwrap();
        if inv.shared & bit != 0 {
            writeln!(self.code, "    frame.{name}(player);").unwrap();
            for (word, axis) in names.into_iter().zip(["X", "Y", "Z"]) {
                writeln!(self.code, "    {word} = frame.{name}{axis};").unwrap();
            }
        } else {
            writeln!(self.code, "    var value = {read};").unwrap();
            for (word, axis) in names.into_iter().zip(["x", "y", "z"]) {
                writeln!(
                    self.code,
                    "    {word} = Double.doubleToRawLongBits(value.{axis});"
                )
                .unwrap();
            }
        }
        self.code.push_str("}\n");
        self.scalars.extend(names);
    }

    fn overflow(&mut self, inv: &mut Invocation, fields: Snapshot) {
        let mut bits = 0;
        if fields.position && fields.velocity {
            bits |= Snapshot::VELOCITY;
        }
        if fields.health {
            bits |= Snapshot::HEALTH;
        }
        let count = fields.overflow();
        inv.scratch
            .push_str("                private long[] values;\n");
        writeln!(
            self.code,
            r"long[] overflow = null;
if ((frame.requested & {bits}) != 0) {{
    if (frame.values == null) frame.values = new long[{count}];
    overflow = frame.values;"
        )
        .unwrap();
        for (index, word) in self.scalars.drain(fields.inline()..).enumerate() {
            writeln!(self.code, "    overflow[{index}] = {word};").unwrap();
        }
        self.code.push_str("}\n");
        self.objects.push("overflow");
    }

    pub(super) fn emit(inv: &mut Invocation, fields: Snapshot) -> Self {
        let mut payload = Self::default();
        if fields.is_empty() {
            return payload;
        }
        inv.scratch
            .push_str("                private int requested;\n");
        inv.prepare
            .push_str("                frame.requested = 0;\n");
        if fields.inventory {
            writeln!(
                payload.code,
                r"byte[] inventory = null;
if ((frame.requested & {}) != 0) {{
    try {{
        inventory = stackData(player.getInventory());
    }} catch (java.io.IOException failure) {{
        throw new java.io.UncheckedIOException(failure);
    }}
}}",
                Snapshot::INVENTORY
            )
            .unwrap();
            payload.objects.push("inventory");
        }
        if fields.position {
            payload.vector(inv, Change::Coordinates, ["px", "py", "pz"]);
        }
        if fields.velocity {
            payload.vector(inv, Change::Velocity, ["vx", "vy", "vz"]);
        }
        if fields.health {
            let read = if inv.shared & Snapshot::HEALTH != 0 {
                "frame.healthBits(player)"
            } else {
                Sample::from_change(Change::Health).read
            };
            writeln!(
                payload.code,
                "long health = (frame.requested & {}) == 0 ? 0L : {read};",
                Snapshot::HEALTH
            )
            .unwrap();
            payload.scalars.push("health");
        }
        if fields.overflow() != 0 {
            payload.overflow(inv, fields);
        }
        payload.code = payload.code.replace('\n', "\n                ");
        payload
    }
}
