//! Fan curves: 8 points of (temperature °C, fan duty %), as the firmware stores them.
//!
//! Wire format (16 bytes): bytes 0..8 are temperatures, bytes 8..16 are duty
//! percentages, point i = (bytes[i], bytes[8 + i]).

use serde::{Deserialize, Serialize};

/// Above this temperature a user curve may not run the fan slower than the factory curve.
pub const SAFETY_FLOOR_FROM_C: u8 = 85;
/// If the CPU or GPU stays at or above this, the watchdog restores factory curves.
pub const HARD_LIMIT_C: u8 = 95;
/// How long (seconds) the hard limit must hold before the watchdog acts.
pub const HARD_LIMIT_HOLD_S: u64 = 10;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct CurvePoint {
    pub temp_c: u8,
    pub duty: u8,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FanCurve {
    pub points: [CurvePoint; 8],
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error, Serialize)]
pub enum CurveError {
    #[error("point {point}: temperature {temp} °C must be between 20 and 110")]
    TempOutOfRange { point: usize, temp: u8 },
    #[error("point {point}: fan speed {duty}% must be between 0 and 100")]
    DutyOutOfRange { point: usize, duty: u8 },
    #[error("point {point}: temperatures must rise from left to right")]
    TempNotRising { point: usize },
    #[error("point {point}: fan speed can't drop as temperature rises")]
    DutyFalling { point: usize },
    #[error("the firmware returned an empty or malformed curve")]
    Malformed,
}

impl FanCurve {
    pub fn from_bytes(b: &[u8]) -> Result<Self, CurveError> {
        if b.len() < 16 || b[..16].iter().all(|x| *x == 0) {
            return Err(CurveError::Malformed);
        }
        let mut points = [CurvePoint { temp_c: 0, duty: 0 }; 8];
        for (i, p) in points.iter_mut().enumerate() {
            *p = CurvePoint { temp_c: b[i], duty: b[8 + i] };
        }
        Ok(FanCurve { points })
    }

    pub fn to_bytes(&self) -> [u8; 16] {
        let mut out = [0u8; 16];
        for (i, p) in self.points.iter().enumerate() {
            out[i] = p.temp_c;
            out[8 + i] = p.duty;
        }
        out
    }

    pub fn validate(&self) -> Result<(), CurveError> {
        for (i, p) in self.points.iter().enumerate() {
            if !(20..=110).contains(&p.temp_c) {
                return Err(CurveError::TempOutOfRange { point: i + 1, temp: p.temp_c });
            }
            if p.duty > 100 {
                return Err(CurveError::DutyOutOfRange { point: i + 1, duty: p.duty });
            }
            if i > 0 {
                let prev = self.points[i - 1];
                if p.temp_c <= prev.temp_c {
                    return Err(CurveError::TempNotRising { point: i + 1 });
                }
                if p.duty < prev.duty {
                    return Err(CurveError::DutyFalling { point: i + 1 });
                }
            }
        }
        Ok(())
    }

    /// Fan duty at `temp`, interpolating linearly between points.
    pub fn duty_at(&self, temp: f64) -> f64 {
        let p = &self.points;
        if temp <= p[0].temp_c as f64 {
            return p[0].duty as f64;
        }
        for w in p.windows(2) {
            let (a, b) = (w[0], w[1]);
            if temp <= b.temp_c as f64 {
                let t = (temp - a.temp_c as f64) / (b.temp_c as f64 - a.temp_c as f64);
                return a.duty as f64 + t * (b.duty as f64 - a.duty as f64);
            }
        }
        p[7].duty as f64
    }

    /// Raise every point at or above [`SAFETY_FLOOR_FROM_C`] to at least the factory
    /// duty at that temperature. Returns the safe curve and whether anything changed.
    pub fn with_safety_floor(&self, factory: &FanCurve) -> (FanCurve, bool) {
        let mut out = self.clone();
        let mut changed = false;
        for p in out.points.iter_mut() {
            if p.temp_c >= SAFETY_FLOOR_FROM_C {
                let floor = factory.duty_at(p.temp_c as f64).ceil().min(100.0) as u8;
                if p.duty < floor {
                    p.duty = floor;
                    changed = true;
                }
            }
        }
        // Keep duties non-decreasing after raising.
        for i in 1..8 {
            if out.points[i].duty < out.points[i - 1].duty {
                out.points[i].duty = out.points[i - 1].duty;
                changed = true;
            }
        }
        (out, changed)
    }

    /// A conservative default used when the firmware can't be read (demo mode).
    pub fn reference() -> Self {
        let t = [30, 40, 50, 60, 70, 80, 90, 100];
        let d = [0, 10, 20, 35, 55, 65, 80, 100];
        let mut points = [CurvePoint { temp_c: 0, duty: 0 }; 8];
        for i in 0..8 {
            points[i] = CurvePoint { temp_c: t[i], duty: d[i] };
        }
        FanCurve { points }
    }
}
