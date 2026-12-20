//! Synthetic KartKraft packets for testing without the game: a 1 km track with four corners.

use flatbuffers::{FlatBufferBuilder, WIPOffset};

const TRACK_M: f32 = 1000.0;
const V_MAX: f32 = 30.0;
const DECEL: f32 = 12.0;
const ACCEL: f32 = 4.0;
const HZ: f32 = 60.0;
/// Each corner turns 90 degrees over twice this distance, so a lap closes as a square.
const CORNER_HALF_M: f32 = 40.0;
const CORNERS: [(f32, f32); 4] = [(150.0, 14.0), (380.0, 20.0), (620.0, 11.0), (850.0, 17.0)];

fn slot(index: u16) -> u16 {
    4 + 2 * index
}

/// Driver state the encoder turns into one packet.
#[derive(Clone, Copy, Debug)]
pub struct State {
    pub lap: u16,
    pub current_lap: f32,
    pub last_lap: f32,
    pub best_lap: f32,
    pub speed: f32,
    pub throttle: f32,
    pub brake: f32,
    pub accel_x: f32,
    pub accel_y: f32,
    pub world_vx: f32,
    pub world_vy: f32,
    pub track_pos: f32,
    pub slip: f32,
    pub off_track: bool,
}

/// Encodes one frame; `with_motion` = false mimics packets that leave the motion table out.
pub fn encode(s: &State, with_motion: bool) -> Vec<u8> {
    let mut b = FlatBufferBuilder::with_capacity(1024);
    let motion = with_motion.then(|| {
        let wheels: Vec<WIPOffset<_>> = (0..4)
            .map(|i| {
                let t = b.start_table();
                let surface = if s.off_track { 2u8 } else { 1u8 };
                b.push_slot::<u8>(slot(0), surface, 0);
                let rear = i == 0 || i == 3;
                b.push_slot::<f32>(slot(1), if rear { s.slip * 1.2 } else { s.slip }, 0.0);
                b.end_table(t)
            })
            .collect();
        let wheels = b.create_vector(&wheels);
        let t = b.start_table();
        b.push_slot::<f32>(slot(3), s.accel_x, 0.0);
        b.push_slot::<f32>(slot(4), s.accel_y, 0.0);
        b.push_slot::<f32>(slot(7), s.speed, 0.0);
        b.push_slot_always(slot(13), wheels);
        b.push_slot::<f32>(slot(14), s.world_vx, 0.0);
        b.push_slot::<f32>(slot(15), s.world_vy, 0.0);
        b.end_table(t)
    });
    let dash = {
        let t = b.start_table();
        b.push_slot::<f32>(slot(0), s.speed, 0.0);
        b.push_slot::<f32>(slot(3), s.throttle, 0.0);
        b.push_slot::<f32>(slot(4), s.brake, 0.0);
        b.push_slot::<i8>(slot(5), 1, 0);
        b.push_slot::<i8>(slot(6), 1, 0);
        b.push_slot::<f32>(slot(7), s.best_lap, 0.0);
        b.push_slot::<f32>(slot(8), s.current_lap, 0.0);
        b.push_slot::<f32>(slot(9), s.last_lap, 0.0);
        b.push_slot::<u16>(slot(10), s.lap, 0);
        b.end_table(t)
    };
    let vehicle = {
        let t = b.start_table();
        b.push_slot::<u8>(slot(0), 7, 0);
        b.push_slot::<i32>(slot(5), 1, 0);
        b.push_slot::<f32>(slot(7), s.track_pos, 0.0);
        b.end_table(t)
    };
    let vehicles = b.create_vector(&[vehicle]);
    let session = {
        let t = b.start_table();
        b.push_slot_always(slot(3), vehicles);
        b.end_table(t)
    };
    let name = b.create_string("Synthetic Ring");
    let track = {
        let t = b.start_table();
        b.push_slot_always(slot(0), name);
        b.push_slot::<u8>(slot(1), 4, 0);
        b.end_table(t)
    };
    let t = b.start_table();
    b.push_slot::<f32>(slot(0), s.current_lap, 0.0);
    if let Some(m) = motion {
        b.push_slot_always(slot(1), m);
    }
    b.push_slot_always(slot(2), dash);
    b.push_slot_always(slot(3), session);
    b.push_slot_always(slot(5), track);
    let root = b.end_table(t);
    b.finish(root, Some("KKFB"));
    b.finished_data().to_vec()
}

/// Target speed at distance `d`, limited by each corner's speed and the kart's braking.
fn speed_limit(d: f32, corner_speed: &[f32; 4]) -> f32 {
    let mut v = V_MAX;
    for (k, &(at, _)) in CORNERS.iter().enumerate() {
        for wrap in [-TRACK_M, 0.0, TRACK_M] {
            let ahead = at + wrap - d;
            if ahead >= 0.0 {
                v = v.min((corner_speed[k].powi(2) + 2.0 * DECEL * ahead).sqrt());
            }
        }
    }
    v
}

/// Packets for a partial lap 0, `laps` full laps, then part of one more lap.
///
/// Lap `k` drives corner `k % 4` 2 m/s slower than the others, so each corner has a best lap.
pub fn session(laps: u16) -> Vec<Vec<u8>> {
    let dt = 1.0 / HZ;
    let (mut d, mut v, mut t, mut lap) = (0.7 * TRACK_M, 20.0f32, 0.0f32, 0u16);
    let (mut last, mut best) = (0.0f32, 0.0f32);
    let mut packets = Vec::new();
    let mut n = 0u64;
    let mut heading = 0.0f32;
    while lap <= laps && !(lap == laps && d > 0.3 * TRACK_M) {
        let mut corner_speed = CORNERS.map(|c| c.1);
        if lap > 0 {
            corner_speed[(lap as usize - 1) % 4] -= 2.0;
        }
        let limit = speed_limit(d + v * dt, &corner_speed);
        let (throttle, brake, accel) = if v > limit + 0.05 {
            (0.0, 0.9, -DECEL)
        } else {
            (1.0, 0.0, ACCEL.min((limit - v) / dt))
        };
        v = (v + accel * dt).clamp(5.0, V_MAX);
        d += v * dt;
        t += dt;
        if d >= TRACK_M {
            d -= TRACK_M;
            if lap >= 1 {
                last = t;
                best = if best == 0.0 { t } else { best.min(t) };
            }
            t = 0.0;
            lap += 1;
        }
        let curvature = CORNERS
            .iter()
            .map(|&(at, _)| (1.0 - ((d - at).abs() / CORNER_HALF_M)).max(0.0))
            .fold(0.0, f32::max)
            * std::f32::consts::FRAC_PI_2
            / CORNER_HALF_M;
        heading += curvature * v * dt;
        let lat = v.powi(2) * curvature;
        let state = State {
            lap,
            current_lap: t,
            last_lap: last,
            best_lap: best,
            speed: v,
            throttle,
            brake,
            accel_x: accel,
            accel_y: lat,
            world_vx: v * heading.cos(),
            world_vy: v * heading.sin(),
            track_pos: d / TRACK_M,
            slip: lat * 0.5,
            off_track: false,
        };
        packets.push(encode(&state, n % 10 != 9));
        n += 1;
    }
    packets
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{analysis, frame, laps};

    #[test]
    fn encode_decode_round_trip() {
        let s = State {
            lap: 3,
            current_lap: 12.5,
            last_lap: 41.0,
            best_lap: 40.5,
            speed: 22.0,
            throttle: 0.75,
            brake: 0.25,
            accel_x: -3.0,
            accel_y: 9.0,
            world_vx: 3.0,
            world_vy: -4.0,
            track_pos: 0.42,
            slip: 2.5,
            off_track: true,
        };
        let f = frame::decode(&encode(&s, true)).unwrap();
        let d = f.dash.unwrap();
        assert_eq!(
            (d.lap_count, d.current_lap, d.throttle, d.pos),
            (3, 12.5, 0.75, 1)
        );
        let m = f.motion.unwrap();
        assert_eq!(m.wheels.len(), 4);
        assert_eq!(m.wheels[0].surface, frame::Surface::Grass);
        assert_eq!(m.accel_y, 9.0);
        assert_eq!((m.world_vx, m.world_vy), (3.0, -4.0));
        assert_eq!(f.session.unwrap().vehicles[0].track_pos, 0.42);
        assert_eq!(f.track.unwrap().name.as_deref(), Some("Synthetic Ring"));
        assert!(frame::decode(&encode(&s, false)).unwrap().motion.is_none());
    }

    #[test]
    fn full_chain_finds_laps_and_the_slow_corner() {
        let frames = session(5)
            .iter()
            .filter_map(|p| frame::decode(p))
            .collect::<Vec<_>>();
        let laps = laps::split(laps::samples(frames));
        assert_eq!(
            laps.iter().map(|l| l.number).collect::<Vec<_>>(),
            vec![1, 2, 3, 4]
        );
        let traces: Vec<_> = laps.iter().filter_map(analysis::Trace::from_lap).collect();
        let best = traces
            .iter()
            .min_by(|a, b| a.time.total_cmp(&b.time))
            .unwrap();
        assert_eq!(best.steer.len(), analysis::BINS);
        let drawn: f32 = (1..analysis::BINS)
            .map(|i| (best.x[i] - best.x[i - 1]).hypot(best.y[i] - best.y[i - 1]))
            .sum();
        assert!(
            (drawn / best.length_m - 1.0).abs() < 0.02,
            "path {drawn} m, lap {} m",
            best.length_m
        );
        let corners = analysis::corners(best);
        assert_eq!(corners.len(), 4, "{corners:?}");
        for (k, c) in corners.iter().enumerate() {
            let at = c.apex as f32 / 499.0 * TRACK_M;
            assert!((at - CORNERS[k].0).abs() < 25.0, "corner {k} at {at}");
        }
        let report = analysis::report(&laps, Some("Synthetic Ring"));
        assert!(report.contains("Ideal lap"), "{report}");
        let sections: Vec<&str> = report.split("### Corner ").skip(1).collect();
        assert_eq!(sections.len(), 3, "{report}");
        for section in sections {
            let corner = section.split_whitespace().next().unwrap();
            assert!(
                section.contains(&format!("Slowest pass (lap {corner})")),
                "{report}"
            );
        }
    }
}
