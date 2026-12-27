// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! WatchdogTickingExtent sits before buffering and again before placement.
//! Keep both counters per edit, even when the native buffer spans many
//! transfer windows. Only the owner thread can refresh the Java server.
use crate::Result;
use fabric::{java::Java, server::commands::Context};

#[fabric::java_method(
    class = "com.sk89q.worldedit.coremc.internal.CoreMcWatchdog",
    name = "check"
)]
fn check(java: &mut Java, tick: bool) -> fabric::Result<bool> {}

pub(crate) fn available(source: &mut Context) -> Result<bool> {
    Ok(source.with_java(|java| check(java, false))?)
}

const INTERVAL: u8 = 100;

#[derive(Default)]
struct Pair {
    before: u8,
    world: u8,
}

impl Pair {
    #[inline]
    fn charge(&mut self, before: u8, world: u8) -> u8 {
        let mut hits = 0;
        for (counter, amount) in [(&mut self.before, before), (&mut self.world, world)] {
            *counter += amount;
            if *counter >= INTERVAL {
                *counter -= INTERVAL;
                hits += 1;
            }
        }
        hits
    }
}

pub(crate) struct Meter {
    counters: Pair,
    disabled: bool,
}

impl Meter {
    pub(crate) fn new(disabled: bool) -> Self {
        Self {
            counters: Pair::default(),
            disabled,
        }
    }

    #[inline]
    pub(crate) fn operation(&mut self, source: &mut Context, before: u8, world: u8) -> Result<()> {
        if !self.disabled {
            let hits = self.counters.charge(before, world);
            if hits > 0 {
                self.refresh(source, hits)?
            }
        }
        Ok(())
    }

    #[inline(never)]
    fn refresh(&mut self, source: &mut Context, hits: u8) -> Result<()> {
        self.disabled = !source.with_java(|java| {
            for _ in 0..hits {
                if !check(java, true)? {
                    return Ok(false);
                }
            }
            Ok(true)
        })?;
        Ok(())
    }

    // Entity roots and ordered history rows can arrive as a compact
    // slice. Only interval crossings need a call across the boundary.
    pub(crate) fn direct(&mut self, source: &mut Context, rows: usize) -> Result<()> {
        if self.disabled {
            return Ok(());
        }
        for _ in 0..rows {
            self.operation(source, 1, 1)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn both_extents_tick_before_the_hundredth_call_and_reset_independently() {
        let mut counts = Pair::default();
        for _ in 0..49 {
            assert_eq!(counts.charge(2, 1), 0)
        }
        assert_eq!(counts.charge(2, 1), 1);
        for _ in 0..49 {
            assert_eq!(counts.charge(0, 1), 0)
        }
        assert_eq!(counts.charge(0, 1), 1);
        for _ in 0..99 {
            assert_eq!(counts.charge(1, 1), 0)
        }
        assert_eq!(counts.charge(1, 1), 2);
    }

    #[test]
    fn counters_survive_transfer_windows_and_partial_repeats() {
        let mut meter = Pair::default();
        let mut hits = 0;
        for _ in 0..65536 {
            hits += usize::from(meter.charge(2, 1));
        }
        assert_eq!(hits, 1310 + 655);
        for _ in 0..65 {
            hits += usize::from(meter.charge(0, 1));
        }
        assert_eq!(hits, 1310 + 656);
        assert_eq!(meter.before, 72);
        assert_eq!(meter.world, 1);
    }
}
