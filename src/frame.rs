//! Bounds-checked reader for the KartKraft `Frame` FlatBuffer (`schema/Frame.fbs`).
//!
//! Hand-written so the build needs no `flatc`. Field indices follow declaration order in the
//! schema; a malformed packet yields `None` instead of a panic.

/// The four-byte identifier the game writes after the root offset.
pub const FILE_IDENTIFIER: &[u8; 4] = b"KKFB";

#[derive(Clone, Copy)]
struct Table<'a> {
    buf: &'a [u8],
    pos: usize,
}

fn read<const N: usize>(buf: &[u8], at: usize) -> Option<[u8; N]> {
    buf.get(at..at.checked_add(N)?)?.try_into().ok()
}

fn read_u32(buf: &[u8], at: usize) -> Option<usize> {
    Some(u32::from_le_bytes(read(buf, at)?) as usize)
}

impl<'a> Table<'a> {
    /// The root table, if its vtable header lies inside the buffer.
    fn root(buf: &'a [u8]) -> Option<Self> {
        let table = Self {
            buf,
            pos: read_u32(buf, 0)?,
        };
        let soffset = i32::from_le_bytes(read(buf, table.pos)?) as i64;
        let vtable = usize::try_from(table.pos as i64 - soffset).ok()?;
        read::<2>(buf, vtable)?;
        Some(table)
    }

    fn field(&self, index: usize) -> Option<usize> {
        let soffset = i32::from_le_bytes(read(self.buf, self.pos)?) as i64;
        let vtable = usize::try_from(self.pos as i64 - soffset).ok()?;
        let vtable_len = u16::from_le_bytes(read(self.buf, vtable)?) as usize;
        let slot = 4 + 2 * index;
        if slot + 2 > vtable_len {
            return None;
        }
        match u16::from_le_bytes(read(self.buf, vtable + slot)?) {
            0 => None,
            off => Some(self.pos + off as usize),
        }
    }

    fn f32(&self, index: usize) -> f32 {
        self.field(index)
            .and_then(|at| read(self.buf, at))
            .map_or(0.0, f32::from_le_bytes)
    }

    fn i32(&self, index: usize) -> i32 {
        self.field(index)
            .and_then(|at| read(self.buf, at))
            .map_or(0, i32::from_le_bytes)
    }

    fn u16(&self, index: usize) -> u16 {
        self.field(index)
            .and_then(|at| read(self.buf, at))
            .map_or(0, u16::from_le_bytes)
    }

    fn u8(&self, index: usize) -> u8 {
        self.field(index)
            .and_then(|at| read(self.buf, at))
            .map_or(0, |[b]: [u8; 1]| b)
    }

    fn i8(&self, index: usize) -> i8 {
        self.u8(index) as i8
    }

    fn indirect(&self, at: usize) -> Option<usize> {
        at.checked_add(read_u32(self.buf, at)?)
    }

    fn table(&self, index: usize) -> Option<Table<'a>> {
        let pos = self.indirect(self.field(index)?)?;
        Some(Table { buf: self.buf, pos })
    }

    /// Returns the first element and the length, if `len * elem_size` bytes fit in the buffer.
    fn vector(&self, index: usize, elem_size: usize) -> Option<(usize, usize)> {
        let start = self.indirect(self.field(index)?)?;
        let len = read_u32(self.buf, start)?;
        let end = (start + 4).checked_add(len.checked_mul(elem_size)?)?;
        (end <= self.buf.len()).then_some((start + 4, len))
    }

    fn tables(&self, index: usize) -> Vec<Table<'a>> {
        let Some((first, len)) = self.vector(index, 4) else {
            return Vec::new();
        };
        (0..len)
            .filter_map(|i| self.indirect(first + 4 * i))
            .map(|pos| Table { buf: self.buf, pos })
            .collect()
    }

    fn string(&self, index: usize) -> Option<String> {
        let (first, len) = self.vector(index, 1)?;
        let bytes = self.buf.get(first..first.checked_add(len)?)?;
        Some(String::from_utf8_lossy(bytes).into_owned())
    }
}

/// Surface under a wheel, as the schema's `Surface` enum.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Surface {
    None,
    Asphalt,
    Grass,
    Gravel,
    Kerb,
    Sand,
    Tyre,
    Unknown(u8),
}

impl Surface {
    fn from_u8(v: u8) -> Self {
        match v {
            0 => Self::None,
            1 => Self::Asphalt,
            2 => Self::Grass,
            3 => Self::Gravel,
            4 => Self::Kerb,
            5 => Self::Sand,
            6 => Self::Tyre,
            other => Self::Unknown(other),
        }
    }

    /// True for surfaces outside the track limits.
    /// `Tyre` is left out: the game sends it for every wheel on asphalt (seen at Genk, December 2026).
    pub fn is_off_track(self) -> bool {
        matches!(self, Self::Grass | Self::Gravel | Self::Sand)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Wheel {
    pub surface: Surface,
    /// Degrees, 0 means no slip.
    pub slip_angle: f32,
}

/// Motion of the followed kart, in its local frame (m/s, m/s², deg/s).
#[derive(Clone, Debug, PartialEq)]
pub struct Motion {
    pub accel_x: f32,
    pub accel_y: f32,
    pub accel_z: f32,
    pub velocity_x: f32,
    pub velocity_y: f32,
    pub yaw_rate: f32,
    /// World-space velocity on the ground plane, m/s; integrated, it draws the track map.
    pub world_vx: f32,
    pub world_vy: f32,
    /// Clockwise from rear left: rear left, front left, front right, rear right.
    pub wheels: Vec<Wheel>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Dash {
    /// m/s
    pub speed: f32,
    pub rpm: f32,
    pub steer: f32,
    pub throttle: f32,
    pub brake: f32,
    pub gear: i8,
    pub pos: i8,
    pub best_lap: f32,
    pub current_lap: f32,
    pub last_lap: f32,
    pub lap_count: u16,
    pub sector: u16,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Vehicle {
    pub state: u8,
    pub session_pos: i32,
    pub track_pos: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Session {
    pub vehicles: Vec<Vehicle>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Track {
    pub name: Option<String>,
    pub num_sectors: u8,
}

/// One decoded packet. The game may leave out any part, so each is optional.
#[derive(Clone, Debug, PartialEq)]
pub struct Frame {
    pub timestamp: f32,
    pub motion: Option<Motion>,
    pub dash: Option<Dash>,
    pub session: Option<Session>,
    pub track: Option<Track>,
}

/// True when the packet carries the `KKFB` identifier.
pub fn has_identifier(buf: &[u8]) -> bool {
    buf.get(4..8) == Some(FILE_IDENTIFIER)
}

/// Decodes one UDP payload, or `None` when it is not a KartKraft frame.
pub fn decode(buf: &[u8]) -> Option<Frame> {
    if !has_identifier(buf) {
        return None;
    }
    let root = Table::root(buf)?;
    Some(Frame {
        timestamp: root.f32(0),
        motion: root.table(1).map(decode_motion),
        dash: root.table(2).map(decode_dash),
        session: root.table(3).map(|s| Session {
            vehicles: s
                .tables(3)
                .into_iter()
                .map(|v| Vehicle {
                    state: v.u8(0),
                    session_pos: v.i32(5),
                    track_pos: v.f32(7),
                })
                .collect(),
        }),
        track: root.table(5).map(|t| Track {
            name: t.string(0),
            num_sectors: t.u8(1),
        }),
    })
}

fn decode_motion(m: Table) -> Motion {
    Motion {
        accel_x: m.f32(3),
        accel_y: m.f32(4),
        accel_z: m.f32(5),
        velocity_x: m.f32(7),
        velocity_y: m.f32(8),
        yaw_rate: m.f32(12),
        world_vx: m.f32(14),
        world_vy: m.f32(15),
        wheels: m
            .tables(13)
            .into_iter()
            .map(|w| Wheel {
                surface: Surface::from_u8(w.u8(0)),
                slip_angle: w.f32(1),
            })
            .collect(),
    }
}

fn decode_dash(d: Table) -> Dash {
    Dash {
        speed: d.f32(0),
        rpm: d.f32(1),
        steer: d.f32(2),
        throttle: d.f32(3),
        brake: d.f32(4),
        gear: d.i8(5),
        pos: d.i8(6),
        best_lap: d.f32(7),
        current_lap: d.f32(8),
        last_lap: d.f32(9),
        lap_count: d.u16(10),
        sector: d.u16(11),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_garbage_without_panic() {
        assert!(decode(&[]).is_none());
        assert!(decode(b"xxxxKKFB").is_none());
        let mut bad = vec![0xff; 64];
        bad[4..8].copy_from_slice(FILE_IDENTIFIER);
        let _ = decode(&bad);
    }
}
