//! Minecraft's server goal selector arbitrates priorities and shared controls.
//! Calls into Rust carry only primitive snapshots and never retain a live mob.
use super::{MobType, RegistrationError, write_key};

/// Exclusive Minecraft controls. Two running goals cannot share a control.
#[derive(Clone, Copy, Debug)]
pub struct Controls(u8);

impl Controls {
    pub const NONE: Self = Self(0);
    pub const MOVE: Self = Self(1);
    pub const LOOK: Self = Self(2);
    pub const JUMP: Self = Self(4);
    pub const TARGET: Self = Self(8);

    pub const fn with(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }
}

/// A snapshot taken for one scheduler decision or action.
#[derive(Clone, Copy, Debug)]
pub struct GoalContext {
    pub entity_id: i32,
    pub tick: i32,
    pub health: f32,
    pub data: i32,
    pub target_id: Option<i32>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GoalCheck {
    Start,
    Continue,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GoalEvent {
    Start,
    Tick,
    Stop,
}

/// Effects run synchronously on the same server tick. Commands requiring a
/// control the goal does not own are ignored. Target actions require a live
/// target. Updating custom data preserves all signed integer values.
#[derive(Clone, Copy, Debug, Default)]
#[must_use]
pub struct GoalAction {
    data: Option<i32>,
    effects: u8,
}

impl GoalAction {
    pub const NONE: Self = Self {
        data: None,
        effects: 0,
    };

    pub const fn set_data(mut self, data: i32) -> Self {
        self.data = Some(data);
        self
    }

    /// Look at the current target. Requires [Controls::LOOK].
    pub const fn face_target(mut self) -> Self {
        self.effects |= 2;
        self
    }

    /// Navigate toward the target at the mob's movement speed. Requires [Controls::MOVE].
    pub const fn follow_target(mut self) -> Self {
        self.effects |= 1;
        self
    }

    /// Request one jump. Requires [Controls::JUMP].
    pub const fn jump(mut self) -> Self {
        self.effects |= 4;
        self
    }

    /// Forget this target. Requires [Controls::TARGET].
    pub const fn clear_target(mut self) -> Self {
        self.effects |= 8;
        self
    }

    fn encode(self, controls: Controls) -> i64 {
        let effects = i64::from(self.effects & controls.0) << 33;
        let data = self
            .data
            .map_or(0, |value| 1_i64 << 32 | i64::from(value as u32));
        effects | data
    }
}

type Check = fn(GoalCheck, GoalContext) -> bool;
type React = fn(GoalEvent, GoalContext) -> GoalAction;

#[derive(Clone, Copy, Debug)]
enum Kind {
    Nearest {
        key: &'static str,
        must_see: bool,
    },
    Custom {
        controls: Controls,
        check: Check,
        react: React,
    },
}

/// A target selection rule or custom Rust goal. Lower numeric priorities win.
/// Order determines ties, as in Minecraft's goal selectors.
#[derive(Clone, Copy, Debug)]
#[must_use]
pub struct Goal {
    priority: u8,
    kind: Kind,
}

impl Goal {
    /// Acquire the nearest attackable living entity of this type within
    /// follow range. Minecraft handles visibility, teams and loss of target.
    pub const fn nearest(priority: u8, key: &'static str, must_see: bool) -> Self {
        Self {
            priority,
            kind: Kind::Nearest { key, must_see },
        }
    }

    /// Check eligibility before starting and while running. The scheduler
    /// calls `react` at start, on active ticks and on interruption or stop.
    pub const fn custom(priority: u8, controls: Controls, check: Check, react: React) -> Self {
        Self {
            priority,
            kind: Kind::Custom {
                controls,
                check,
                react,
            },
        }
    }

    fn dispatch(self, stage: u8, ctx: GoalContext) -> i64 {
        let Kind::Custom {
            controls,
            check,
            react,
        } = self.kind
        else {
            return -1;
        };
        match stage {
            0 => i64::from(check(GoalCheck::Start, ctx)),
            1 => i64::from(check(GoalCheck::Continue, ctx)),
            2 => react(GoalEvent::Start, ctx).encode(controls),
            3 => react(GoalEvent::Tick, ctx).encode(controls),
            4 => react(GoalEvent::Stop, ctx).encode(controls),
            _ => -1,
        }
    }
}

impl MobType {
    /// Install target selection and behavior on the logical server only.
    pub fn goals(mut self, goals: &'static [Goal]) -> Self {
        if !fabric_bindings::CONTENT_MOB_GOALS {
            let _: crate::Result<()> =
                fabric_bindings::omitted("__rustfabric_use_v2[content.mob_goals]__");
        }
        self.goals = goals;
        self
    }
}

pub(super) fn encode(goals: &[Goal], out: &mut Vec<u8>) -> Result<(), RegistrationError> {
    out.push(u8::try_from(goals.len()).map_err(|_| RegistrationError::DescriptorFull)?);
    for goal in goals {
        out.push(goal.priority);
        match goal.kind {
            Kind::Nearest { key, must_see } => {
                out.push(16 | u8::from(must_see));
                write_key(key, out)?;
            }
            Kind::Custom { controls, .. } => out.push(controls.0),
        }
        if out.len() > 65536 {
            return Err(RegistrationError::DescriptorFull);
        }
    }
    Ok(())
}

#[doc(hidden)]
pub fn dispatch(
    slot: i32,
    opcode: i32,
    id: i32,
    tick: i32,
    health: f32,
    data: i32,
    target: i64,
) -> i64 {
    let Some(goal) = super::FACTORIES
        .get()
        .and_then(|table| table.get(slot as usize))
        .and_then(|entry| entry.goals.get((opcode as usize) >> 8))
    else {
        return -1;
    };
    let target_id = match target {
        -1 => None,
        0..=0xffff_ffff => Some(target as i32),
        _ => return -1,
    };
    goal.dispatch(
        opcode as u8,
        GoalContext {
            entity_id: id,
            tick,
            health,
            data,
            target_id,
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn actions_respect_controls_and_preserve_all_payload_bits() {
        let action = GoalAction::NONE
            .set_data(-1)
            .face_target()
            .follow_target()
            .jump()
            .clear_target();
        assert_eq!(action.encode(Controls::NONE), 0x1_ffff_ffff);
        assert_eq!(
            action.encode(Controls::MOVE.with(Controls::JUMP)),
            0xb_ffff_ffff
        );
        assert_eq!(GoalAction::NONE.encode(Controls::LOOK), 0);
        let mut out = Vec::new();
        let target = Goal::nearest(2, "demo:pet", true);
        let watch = Goal::custom(3, Controls::LOOK, |_, _| true, |_, _| GoalAction::NONE);
        encode(&[target, watch], &mut out).unwrap();
        assert_eq!(out, b"\x02\x02\x11\x00\x08demo:pet\x03\x02");
        assert!(encode(&[Goal::nearest(1, "missing", false)], &mut out).is_err());
        assert!(encode(&[watch; 256], &mut out).is_err());
    }
}
