//! Turns decoded frames into samples of the followed kart, and samples into complete laps.

use crate::frame::{Dash, Frame, Motion, Session};

/// The state of the followed kart at one packet, with missing parts carried forward.
#[derive(Clone, Debug)]
pub struct Sample {
    pub dash: Dash,
    pub motion: Motion,
    /// Fraction of the lap from 0 to 1, when the player's entry in the session was found.
    pub track_pos: Option<f32>,
}

/// One lap from start line to start line.
#[derive(Clone, Debug)]
pub struct Lap {
    pub number: u16,
    /// Seconds, as the game reported it at the next start line.
    pub time: f32,
    /// The game's best lap of the session once this lap is done; `None` when it sends 0.
    pub game_best: Option<f32>,
    pub samples: Vec<Sample>,
}

/// Finds the player's own kart in the session list.
///
/// Rule: the vehicle whose `sessionPos` equals the dash position; with one vehicle, that one.
fn player_track_pos(session: &Session, dash: &Dash) -> Option<f32> {
    match session.vehicles.as_slice() {
        [only] => Some(only.track_pos),
        many => many
            .iter()
            .find(|v| v.session_pos == dash.pos as i32)
            .map(|v| v.track_pos),
    }
}

/// Builds samples in packet order; a sample starts once both dash and motion were seen.
pub fn samples(frames: impl IntoIterator<Item = Frame>) -> Vec<Sample> {
    let (mut dash, mut motion, mut session): (Option<Dash>, Option<Motion>, Option<Session>) =
        (None, None, None);
    let mut out = Vec::new();
    for frame in frames {
        let has_new_data = frame.dash.is_some() || frame.motion.is_some();
        dash = frame.dash.or(dash);
        motion = frame.motion.or(motion);
        session = frame.session.or(session);
        if let (true, Some(d), Some(m)) = (has_new_data, &dash, &motion) {
            let track_pos = session.as_ref().and_then(|s| player_track_pos(s, d));
            out.push(Sample {
                dash: d.clone(),
                motion: m.clone(),
                track_pos,
            });
        }
    }
    out
}

/// Splits samples where the lap counter changes and keeps only laps seen from line to line.
///
/// Lap 0 is the time before the first line, so it is never a lap. The first and the last
/// group in a recording are partial unless a counter change bounds them on both sides.
pub fn split(samples: Vec<Sample>) -> Vec<Lap> {
    let mut groups: Vec<Vec<Sample>> = Vec::new();
    for s in samples {
        match groups.last_mut() {
            Some(g) if g[0].dash.lap_count == s.dash.lap_count => g.push(s),
            _ => groups.push(vec![s]),
        }
    }
    let mut laps = Vec::new();
    for i in 1..groups.len().saturating_sub(1) {
        let group = &groups[i];
        let next = &groups[i + 1][0].dash;
        let number = group[0].dash.lap_count;
        let previous = groups[i - 1][0].dash.lap_count;
        if number == 0 || previous + 1 != number || next.lap_count != number + 1 {
            continue;
        }
        let time = if next.last_lap > 0.0 {
            next.last_lap
        } else {
            group.last().map_or(0.0, |s| s.dash.current_lap)
        };
        laps.push(Lap {
            number,
            time,
            game_best: (next.best_lap > 0.0).then_some(next.best_lap),
            samples: group.clone(),
        });
    }
    laps
}

/// Builds laps one frame at a time, with the same rules as `samples` followed by `split`.
///
/// The recorder feeds it live, so the per-lap debrief agrees with the report on the session file.
#[derive(Default)]
pub struct LapBuilder {
    dash: Option<Dash>,
    motion: Option<Motion>,
    session: Option<Session>,
    group: Vec<Sample>,
    /// The group began where the counter went up by one, so its first sample is the start line.
    group_bounded: bool,
}

impl LapBuilder {
    /// Adds one frame; returns the lap that the frame completes, if any.
    pub fn push(&mut self, frame: &Frame) -> Option<Lap> {
        let has_new_data = frame.dash.is_some() || frame.motion.is_some();
        if let Some(d) = &frame.dash {
            self.dash = Some(d.clone());
        }
        if let Some(m) = &frame.motion {
            self.motion = Some(m.clone());
        }
        if let Some(s) = &frame.session {
            self.session = Some(s.clone());
        }
        let (true, Some(d), Some(m)) = (has_new_data, &self.dash, &self.motion) else {
            return None;
        };
        let sample = Sample {
            dash: d.clone(),
            motion: m.clone(),
            track_pos: self.session.as_ref().and_then(|s| player_track_pos(s, d)),
        };
        let Some(first) = self.group.first() else {
            self.group.push(sample);
            return None;
        };
        if first.dash.lap_count == sample.dash.lap_count {
            self.group.push(sample);
            return None;
        }
        let number = first.dash.lap_count;
        let next = sample.dash.clone();
        let group = std::mem::replace(&mut self.group, vec![sample]);
        let bounded = std::mem::replace(&mut self.group_bounded, next.lap_count == number + 1);
        if !bounded || number == 0 || next.lap_count != number + 1 {
            return None;
        }
        let time = if next.last_lap > 0.0 {
            next.last_lap
        } else {
            group.last().map_or(0.0, |s| s.dash.current_lap)
        };
        Some(Lap {
            number,
            time,
            game_best: (next.best_lap > 0.0).then_some(next.best_lap),
            samples: group,
        })
    }

    /// Forgets everything, as when a new session file starts after a pause.
    pub fn reset(&mut self) {
        *self = Self::default();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::frame::Vehicle;

    fn dash(lap: u16, current: f32, last: f32) -> Dash {
        Dash {
            speed: 10.0,
            rpm: 0.0,
            steer: 0.0,
            throttle: 1.0,
            brake: 0.0,
            gear: 1,
            pos: 2,
            best_lap: 0.0,
            current_lap: current,
            last_lap: last,
            lap_count: lap,
            sector: 1,
        }
    }

    fn motion() -> Motion {
        Motion {
            accel_x: 0.0,
            accel_y: 0.0,
            accel_z: 0.0,
            velocity_x: 0.0,
            velocity_y: 0.0,
            yaw_rate: 0.0,
            world_vx: 0.0,
            world_vy: 0.0,
            wheels: vec![],
        }
    }

    fn frame(d: Option<Dash>, m: Option<Motion>, s: Option<Session>) -> Frame {
        Frame {
            timestamp: 0.0,
            motion: m,
            dash: d,
            session: s,
            track: None,
        }
    }

    #[test]
    fn carries_parts_forward_and_matches_player() {
        let session = Session {
            vehicles: vec![
                Vehicle {
                    state: 7,
                    session_pos: 1,
                    track_pos: 0.9,
                },
                Vehicle {
                    state: 7,
                    session_pos: 2,
                    track_pos: 0.4,
                },
            ],
        };
        let out = samples([
            frame(Some(dash(1, 1.0, 0.0)), None, None),
            frame(None, Some(motion()), Some(session)),
            frame(Some(dash(1, 2.0, 0.0)), None, None),
        ]);
        assert_eq!(out.len(), 2);
        assert_eq!(out[0].track_pos, Some(0.4));
        assert_eq!(out[1].dash.current_lap, 2.0);
    }

    #[test]
    fn the_live_builder_finds_the_same_laps_as_split() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("fixtures/genk-2026-12-20-best-63.884.kkraw.gz");
        let frames: Vec<Frame> = crate::rawlog::read_all(&path)
            .unwrap()
            .iter()
            .filter_map(|p| crate::frame::decode(&p.bytes))
            .collect();
        let mut builder = LapBuilder::default();
        let live: Vec<Lap> = frames.iter().filter_map(|f| builder.push(f)).collect();
        let batch = split(samples(frames));
        let key = |laps: &[Lap]| {
            laps.iter()
                .map(|l| (l.number, l.time, l.samples.len()))
                .collect::<Vec<_>>()
        };
        assert_eq!(batch.len(), 7);
        assert_eq!(key(&live), key(&batch));
    }

    #[test]
    fn a_jump_in_the_lap_counter_starts_no_lap() {
        let mut s = Vec::new();
        for (lap, last) in [(1, 0.0), (2, 41.5), (5, 40.0), (6, 39.0), (7, 38.0)] {
            for t in 0..3 {
                s.push(Sample {
                    dash: dash(lap, t as f32, last),
                    motion: motion(),
                    track_pos: None,
                });
            }
        }
        let frames: Vec<Frame> = s
            .iter()
            .map(|x| frame(Some(x.dash.clone()), Some(x.motion.clone()), None))
            .collect();
        let mut builder = LapBuilder::default();
        let live: Vec<u16> = frames
            .iter()
            .filter_map(|f| builder.push(f))
            .map(|l| l.number)
            .collect();
        let batch: Vec<u16> = split(s).iter().map(|l| l.number).collect();
        assert_eq!(batch, vec![6]);
        assert_eq!(live, batch);
    }

    #[test]
    fn keeps_only_bounded_laps() {
        let mut s = Vec::new();
        for (lap, last) in [(0, 0.0), (1, 0.0), (2, 41.5), (3, 40.25)] {
            for t in 0..3 {
                s.push(Sample {
                    dash: dash(lap, t as f32, last),
                    motion: motion(),
                    track_pos: None,
                });
            }
        }
        let laps = split(s);
        assert_eq!(
            laps.iter().map(|l| l.number).collect::<Vec<_>>(),
            vec![1, 2]
        );
        assert_eq!(laps[0].time, 41.5);
        assert_eq!(laps[1].time, 40.25);
    }

    #[test]
    fn keeps_both_runs_when_the_game_restarts_the_lap_counter() {
        let mut s = Vec::new();
        let runs = [(0, 0.0), (1, 0.0), (2, 41.5), (3, 40.25), (4, 39.0)];
        let restart = [(0, 0.0), (1, 0.0), (2, 42.0), (3, 41.0)];
        for (lap, last) in runs.into_iter().chain(restart) {
            for t in 0..3 {
                s.push(Sample {
                    dash: dash(lap, t as f32, last),
                    motion: motion(),
                    track_pos: None,
                });
            }
        }
        let laps = split(s);
        assert_eq!(
            laps.iter().map(|l| (l.number, l.time)).collect::<Vec<_>>(),
            vec![(1, 41.5), (2, 40.25), (3, 39.0), (1, 42.0), (2, 41.0)]
        );
    }
}
