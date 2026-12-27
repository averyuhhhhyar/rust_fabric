// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! One synchronous search for a JVM actor. A failed teleport may mutate
//! the world, so never read beyond the next candidate or cache its material.
use super::{ceiling_feet, ground_floor, headroom};
use fabric::java::{JObject, Java};

#[fabric::java_method(class = "dev.rustfabric.worldedit.ActorColumn")]
fn query(java: &mut Java, column: &JObject<'_>, action: i32, y: i32) -> fabric::Result<bool> {}

#[fabric::java_export(class = "dev.rustfabric.worldedit.ActorMovement")]
fn scan<'local>(
    java: &mut Java<'_, 'local>,
    column: JObject<'local>,
    mode: i32,
    first: i32,
    bound: i32,
    initial: i32,
    amount: i32,
) -> fabric::Result<bool> {
    walk(mode, first, bound, initial, amount, |action, y| {
        query(java, &column, action as i32, y)
    })
}

// Keep these values paired with ActorColumn.query. Only primitive values
// cross this boundary. The caller owns the actor and its current extent.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(i32)]
enum Action {
    Solid,
    Harmful,
    Floor,
    Move,
    Float,
    InRange,
}

fn walk<E>(
    mode: i32,
    first: i32,
    bound: i32,
    initial: i32,
    amount: i32,
    mut ask: impl FnMut(Action, i32) -> Result<bool, E>,
) -> Result<bool, E> {
    use Action::*;
    match mode {
        0 => {
            let mut free = 0u8;
            for y in first..=headroom(first, bound, amount) {
                // WorldEdit uses a byte and only retries after finding a fresh pair.
                free = if ask(Solid, y)? {
                    0
                } else {
                    free.wrapping_add(1)
                };
                let feet = y.wrapping_sub(1);
                if free == 2 && (feet == first || ask(Move, feet)?) {
                    return Ok(true);
                }
            }
        }
        1 => {
            for y in (ground_floor(first, bound, amount)..=first).rev() {
                if ask(Solid, y)? && ask(Move, y.wrapping_add(1))? {
                    return Ok(true);
                }
            }
        }
        2 | 3 => {
            let mut stand = |y: i32| -> Result<bool, E> {
                Ok(!ask(Harmful, y.wrapping_add(1))?
                    && !ask(Harmful, y)?
                    && ask(Floor, y.wrapping_sub(1))?
                    && ask(Move, y)?)
            };
            if mode == 2 {
                for y in first..=headroom(first, bound, amount) {
                    if stand(y)? {
                        return Ok(true);
                    }
                }
            } else {
                let min = bound.wrapping_add(1).min(first.wrapping_sub(amount));
                for y in (min..=first).rev() {
                    if stand(y)? {
                        return Ok(true);
                    }
                }
            }
        }
        4 => {
            for y in first..=bound {
                if ask(Solid, y)? {
                    return match ceiling_feet(y, initial, amount) {
                        Some(feet) => ask(Float, feet),
                        None => Ok(false),
                    };
                }
            }
        }
        5 => {
            let head = bound
                .wrapping_add(1)
                .min(initial.wrapping_add(amount))
                .wrapping_add(1);
            // The height limit can change during movement. Consult the live
            // world for every probe, including the cell just beyond the target.
            for y in first..=i32::MAX {
                if !ask(InRange, y)? || ask(Solid, y)? || y > head {
                    break;
                }
                if y == head {
                    return ask(Float, y.wrapping_sub(1));
                }
            }
        }
        _ => {}
    }
    Ok(false)
}

#[cfg(test)]
mod tests {
    use super::{Action::*, *};

    #[test]
    fn stand_probes_head_then_feet_then_floor_and_retries() {
        let mut calls = Vec::new();
        let result = walk(2, -2, 10, 0, 9, |action, y| {
            calls.push((action, y));
            Ok::<_, ()>(match action {
                Harmful => y == 0,
                Floor => true,
                Move => y == 1,
                _ => unreachable!(),
            })
        });
        assert_eq!(result, Ok(true));
        assert_eq!(
            calls,
            [
                (Harmful, -1),
                (Harmful, -2),
                (Floor, -3),
                (Move, -2),
                (Harmful, 0),
                (Harmful, 1),
                (Harmful, 0),
                (Harmful, 2),
                (Harmful, 1),
                (Floor, 0),
                (Move, 1),
            ]
        );
    }

    #[test]
    fn stop_on_error_and_reenter_without_borrowing_a_prior_scan() {
        let mut visits = 0;
        let result = walk(4, 2, 50, 0, 1, |action, y| {
            visits += 1;
            assert_eq!(action, Solid);
            if y == 4 {
                let free = walk(0, 3, 7, 0, 256, |_, _| Ok::<_, ()>(false));
                assert_eq!(free, Ok(true));
                return Err("failed read");
            }
            Ok(false)
        });
        assert_eq!(result, Err("failed read"));
        assert_eq!(visits, 3);
    }

    #[test]
    fn retry_after_byte_wrap_and_stop_before_overflow() {
        let mut attempts = Vec::new();
        let result = walk(0, 0, 319, 0, 319, |action, y| {
            if action == Move {
                attempts.push(y);
            }
            Ok::<_, ()>(action == Solid && y == 0)
        });
        assert_eq!(result, Ok(false));
        assert_eq!(attempts, [1, 257]);
        assert_eq!(
            walk::<()>(0, i32::MAX, i32::MAX, 0, 0, |_, _| unreachable!()),
            Ok(false)
        );
    }
}
