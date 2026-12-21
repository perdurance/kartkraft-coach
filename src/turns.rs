//! Real turn numbers for known circuits. A speed minimum is not a turn: flat-out turns have
//! none, so counting minima gives numbers that no driver at the circuit would recognise.

use crate::analysis::{BINS, Corner, Trace};
use std::f32::consts::{PI, TAU};

const LENGTH_TOLERANCE: f32 = 0.04;
/// Bins on each side of a turn over which its direction is read.
const REACH: usize = 6;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Turn {
    pub number: usize,
    /// Share of the lap, 0 to 1.
    pub at: f32,
    pub right: bool,
}

struct Circuit {
    length_m: f32,
    turns: &'static [Turn],
}

const fn turn(number: usize, at: f32, right: bool) -> Turn {
    Turn { number, at, right }
}

/// Karting Genk, full circuit. Numbers follow the KartletiX guide (13 turns), checked against
/// the aerial map in the circuit's 2026 race briefing. Length is the driven line in the game.
const GENK: Circuit = Circuit {
    length_m: 1265.0,
    turns: &[
        turn(1, 0.112, true),
        turn(2, 0.156, false),
        turn(3, 0.200, false),
        turn(4, 0.269, false),
        turn(5, 0.333, true),
        turn(6, 0.475, true),
        turn(7, 0.491, false),
        turn(8, 0.525, true),
        turn(9, 0.571, true),
        turn(10, 0.621, false),
        turn(11, 0.729, true),
        turn(12, 0.768, false),
        turn(13, 0.884, true),
    ],
};

const CIRCUITS: &[Circuit] = &[GENK];

/// Heading change in radians around bin `i`, positive to the right.
fn bend(t: &Trace, i: usize) -> f32 {
    let heading = |a: usize, b: usize| (t.y[b] - t.y[a]).atan2(t.x[b] - t.x[a]);
    let (a, b) = (i.saturating_sub(REACH), (i + REACH).min(BINS - 1));
    (heading(i, b) - heading(a, i) + PI).rem_euclid(TAU) - PI
}

/// The turns of the circuit `t` was driven on, or none when it is not a known one.
///
/// Recognised by length and by the direction of each turn, with one miss allowed for a lap
/// that ran wide.
pub fn of(t: &Trace) -> &'static [Turn] {
    if t.x.len() != BINS || t.y.len() != BINS {
        return &[];
    }
    CIRCUITS
        .iter()
        .find(|c| {
            let fits = |u: &&Turn| {
                let b = bend(t, (u.at * (BINS - 1) as f32).round() as usize);
                b.abs() > 0.05 && (b > 0.0) == u.right
            };
            (t.length_m / c.length_m - 1.0).abs() < LENGTH_TOLERANCE
                && c.turns.iter().filter(fits).count() + 1 >= c.turns.len()
        })
        .map_or(&[], |c| c.turns)
}

/// Gives each corner of `reference` the number of the real turn at its apex, and the last turn
/// its span covers. Corners keep their plain count when two would share a number.
pub fn number(reference: &Trace, corners: &mut [Corner]) {
    let turns = of(reference);
    let share = |bin: usize| bin as f32 / (BINS - 1) as f32;
    let named: Vec<usize> = corners
        .iter()
        .filter_map(|c| {
            let (at, right) = (share(c.apex), bend(reference, c.apex) > 0.0);
            turns
                .iter()
                .filter(|u| u.right == right)
                .min_by(|a, b| (a.at - at).abs().total_cmp(&(b.at - at).abs()))
                .map(|u| u.number)
        })
        .collect();
    if named.len() != corners.len() || named.windows(2).any(|w| w[0] >= w[1]) {
        return;
    }
    for (c, n) in corners.iter_mut().zip(named) {
        let inside = |u: &&Turn| (share(c.start)..share(c.end)).contains(&u.at);
        c.number = n;
        c.first = turns.iter().find(inside).map_or(n, |u| u.number.min(n));
        c.last = turns.iter().rfind(inside).map_or(n, |u| u.number.max(n));
    }
}
