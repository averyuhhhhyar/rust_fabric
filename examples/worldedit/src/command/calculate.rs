// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! UtilityCommands.calc. The program and reply are owned Rust data. Only
//! the server thread resolves the current recipient or invokes Minecraft.
use super::{
    Arguments, Call,
    feedback::{self, span},
};
use crate::{
    Error, Result,
    internal::expression::{Expression, ExpressionError},
};
use fabric::{
    event::{ServerLifecycleEvents, ServerPlayerEvents, ServerTickEvents},
    server::commands::{self, Context},
    tasks::{BoundedTasks, Ready},
};
use std::{cell::RefCell, collections::HashMap, sync::Arc};

static REPLIES: Ready = Ready::new();

thread_local! {
    static TASKS: BoundedTasks<Completed> = BoundedTasks::new(32).notify(&REPLIES);
    static SESSIONS: RefCell<HashMap<String,Arc<()>>> = RefCell::default();
}

struct Recipient {
    id: String,
    name: String,
    dimension: String,
    generation: Arc<()>,
}

impl Recipient {
    fn current(&self) -> bool {
        SESSIONS.with_borrow(|sessions| {
            sessions
                .get(&self.id)
                .is_some_and(|current| Arc::ptr_eq(current, &self.generation))
        })
    }

    fn capture(id: String, name: String, dimension: String) -> Self {
        let generation = SESSIONS
            .with_borrow_mut(|sessions| Arc::clone(sessions.entry(id.clone()).or_default()));
        Self {
            id,
            name,
            dimension,
            generation,
        }
    }

    fn disconnect(id: &str) {
        SESSIONS.with_borrow_mut(|sessions| sessions.remove(id));
    }
}

struct Completed {
    recipient: Recipient,
    result: Reply,
}

enum Reply {
    Number(String, String),
    Error(ExpressionError),
}

impl Reply {
    fn compute(mut expression: Expression, label: String, timeout: i32) -> Self {
        match expression.evaluate_with_timeout(&[], &(), timeout) {
            Ok(number) => Self::Number(label, format_number(number)),
            Err(error) => Self::Error(error),
        }
    }

    fn send(self, source: &mut Context) -> fabric::Result<()> {
        match self {
            Self::Number(label, value) => source.reply_styled(&[
                span(&label, feedback::PRIMARY),
                span(&value, feedback::PRIMARY),
            ]),
            Self::Error(error) => source.reply_styled(&[
                span("An error occurred", feedback::ERROR),
                span(": ", feedback::ERROR),
                span(&error.message, feedback::ERROR),
            ]),
        }
    }
}

pub(super) fn install() {
    // A UUID may be reused on a later connection. Keep its owner token
    // separate from the identifier to invalidate results from previous logins.
    for event in [ServerPlayerEvents::JOIN, ServerPlayerEvents::LEAVE] {
        event.register_local(|player| {
            commands::with_server_player(player, |source| {
                if let Some(id) = source.player_id()? {
                    Recipient::disconnect(&id);
                }
                Ok(())
            })?;
            Ok(())
        });
    }
    ServerLifecycleEvents::SERVER_STOPPED.register_local(|_| {
        TASKS.with(BoundedTasks::cancel_all);
        SESSIONS.with_borrow_mut(HashMap::clear);
        Ok(())
    });
    ServerTickEvents::END_SERVER_TICK
        .when_ready(&REPLIES)
        .register_local(|server| {
            TASKS.with(|tasks| {
                tasks.try_for_each_ready(|Completed { recipient, result }| {
                    if !recipient.current() {
                        return Ok(());
                    }
                    let Some(player) = server.player_list()?.player_by_name(&recipient.name)?
                    else {
                        return Ok(());
                    };
                    commands::with_server_player(&player, |source| {
                        if source.player_id()?.as_deref() == Some(recipient.id.as_str())
                            && source.dimension()? == recipient.dimension
                            && source.has_permission("worldedit:calc")?
                        {
                            result.send(source)?;
                        }
                        Ok(())
                    })?;
                    Ok(())
                })
            })
        });
}

pub(super) fn timeout(call: &mut Call) -> Result<i32> {
    let config = crate::settings::load(call.source)?;
    let mut timeout = call.state.timeout.unwrap_or(config.calculation_timeout);
    let limit = config.max_calculation_timeout;
    if limit >= 0
        && (timeout < 0 || timeout > limit)
        && !call
            .source
            .has_permission("worldedit:timeout.unrestricted")?
    {
        timeout = limit;
        crate::local_session::SessionLimit::Timeout.store(call.source, call.state, limit)?;
    }
    Ok(timeout)
}

/// GeneralCommands.timeout accepts a negative value as -1. SessionManager
/// reapplies any permission cap when the actor next uses the session.
pub(super) fn set_timeout(call: &mut Call, args: &mut Arguments) -> Result<()> {
    let config = crate::settings::load(call.source)?;
    let value = args
        .next()
        .map(|raw| super::arguments::integer(raw, "[limit]").map(|n| n.max(-1)))
        .transpose()?;
    args.finish()?;
    let timeout = value.unwrap_or(config.calculation_timeout);
    let max = config.max_calculation_timeout;
    let denied = max >= 0
        && timeout > max
        && !call
            .source
            .has_permission("worldedit:timeout.unrestricted")?;
    let (prefix, value, color) = if denied {
        ("Your maximum allowable timeout is ", max, feedback::ERROR)
    } else {
        crate::local_session::SessionLimit::Timeout.store(call.source, call.state, timeout)?;
        ("Timeout time set to ", timeout, feedback::PRIMARY)
    };
    // The Java command discards the immutable component returned by
    // append, so the optional return-to-default hint is absent in game.
    call.source.reply_styled(&[
        span(prefix, color),
        span(&value.to_string(), color),
        span("ms.", color),
    ])?;
    Ok(())
}

pub(super) fn calculate(call: &mut Call, args: &mut Arguments) -> Result<()> {
    let first = args.required("<input...>")?;
    let words: Vec<_> = std::iter::once(first)
        .chain(std::iter::from_fn(|| args.next()))
        .collect();
    let input = words.join(" ");
    let expression = match Expression::compile(&input, &[]) {
        Ok(expr) => expr,
        Err(error) => {
            call.source.reply_styled(&[
                span("'", feedback::ERROR),
                span(&input, feedback::ERROR),
                span(
                    "' could not be parsed as a valid expression: '",
                    feedback::ERROR,
                ),
                span(&error.message, feedback::ERROR),
                span("'", feedback::ERROR),
            ])?;
            return Ok(());
        }
    };
    let label = format!("[{}] = ", words.join(", "));
    let timeout = timeout(call)?;
    let (Some(id), Some(name)) = (call.source.player_id()?, call.source.player_name()?) else {
        // A non-player command source cannot be looked up in a later tick.
        Reply::compute(expression, label, timeout).send(call.source)?;
        return Ok(());
    };
    let recipient = Recipient::capture(id, name, call.source.dimension()?);
    TASKS
        .with(|tasks| {
            tasks.try_submit_cpu(move || Completed {
                recipient,
                result: Reply::compute(expression, label, timeout),
            })
        })
        .map_err(|_| Error::message("Too many pending calculations."))
}

// The English WorldEdit number pattern is #,##0.#####.
fn format_number(value: f64) -> String {
    if value == f64::INFINITY {
        return "∞".to_owned();
    }
    if value == f64::NEG_INFINITY {
        return "-∞".to_owned();
    }
    if value.is_nan() {
        return "NaN".to_owned();
    }
    let raw = format!("{:.5}", value.abs());
    let (digits, fraction) = raw.split_once('.').expect("fixed-point decimal");
    let mut output = String::with_capacity(raw.len() + digits.len() / 3 + 1);
    if value.is_sign_negative() {
        output.push('-');
    }
    for (i, c) in digits.char_indices() {
        if i != 0 && (digits.len() - i).is_multiple_of(3) {
            output.push(',');
        }
        output.push(c);
    }
    let fraction = fraction.trim_end_matches('0');
    if !fraction.is_empty() {
        output.push('.');
        output.push_str(fraction);
    }
    output
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn format_reference_values() {
        for (value, expected) in [
            (std::f64::consts::PI, "3.14159"),
            (12_345_678.125, "12,345,678.125"),
            (-0.0, "-0"),
            (0.3, "0.3"),
            (42., "42"),
            (f64::INFINITY, "∞"),
            (f64::NEG_INFINITY, "-∞"),
            (f64::NAN, "NaN"),
        ] {
            assert_eq!(format_number(value), expected);
        }
    }

    #[test]
    fn no_completion_crosses_a_reconnect_with_the_same_profile() {
        let connect =
            || Recipient::capture("abc".into(), "Player".into(), "minecraft:overworld".into());
        let previous = connect();
        let sibling = connect();
        assert!(previous.current() && sibling.current());
        Recipient::disconnect("abc");
        let next = connect();
        assert!(!previous.current() && !sibling.current() && next.current());
        SESSIONS.with_borrow_mut(HashMap::clear);
        assert!(!next.current());
    }
}
