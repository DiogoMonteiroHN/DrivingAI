//! Memória do iRacing SDK de exemplo, construída a partir da documentação do SDK
//! (`irsdk_defines.h`): não são dados gravados do jogo.

use std::collections::HashMap;

use crate::irsdk::{HEADER_SIZE, VAR_HEADER_SIZE};

pub const BOOL: i32 = 1;
pub const INT: i32 = 2;
pub const FLOAT: i32 = 4;
pub const DOUBLE: i32 = 5;

fn size(kind: i32) -> usize {
    match kind {
        0 | BOOL => 1,
        DOUBLE => 8,
        _ => 4,
    }
}

/// As variáveis que o tradutor usa, com os tipos da documentação do SDK.
pub fn standard_vars() -> Vec<(&'static str, i32, usize)> {
    vec![
        ("SessionTime", DOUBLE, 1),
        ("SessionNum", INT, 1),
        ("SessionState", INT, 1),
        ("SessionUniqueID", INT, 1),
        ("SessionFlags", 3, 1),
        ("SessionTimeRemain", DOUBLE, 1),
        ("Speed", FLOAT, 1),
        ("Throttle", FLOAT, 1),
        ("Brake", FLOAT, 1),
        ("SteeringWheelAngle", FLOAT, 1),
        ("SteeringWheelAngleMax", FLOAT, 1),
        ("Gear", INT, 1),
        ("RPM", FLOAT, 1),
        ("Lap", INT, 1),
        ("LapCompleted", INT, 1),
        ("LapDist", FLOAT, 1),
        ("LapDistPct", FLOAT, 1),
        ("LapCurrentLapTime", FLOAT, 1),
        ("LapLastLapTime", FLOAT, 1),
        ("OnPitRoad", BOOL, 1),
        ("IsOnTrack", BOOL, 1),
        ("IsInGarage", BOOL, 1),
        ("PlayerTrackSurface", INT, 1),
        ("PlayerCarMyIncidentCount", INT, 1),
        ("PlayerCarPosition", INT, 1),
        ("TrackTempCrew", FLOAT, 1),
        ("AirTemp", FLOAT, 1),
        ("TrackWetness", INT, 1),
        ("WeatherDeclaredWet", BOOL, 1),
        ("CarIdxTrackSurface", INT, 64),
    ]
}

pub struct Mem {
    vars: Vec<(String, i32, usize, usize)>,
    buf_len: usize,
    pub session_info: String,
    pub session_info_update: i32,
    pub status: i32,
    pub ver: i32,
    values: HashMap<String, Vec<u8>>,
}

impl Mem {
    pub fn new(vars: &[(&str, i32, usize)]) -> Self {
        let mut off = 0;
        let mut out = Vec::new();
        for &(name, kind, count) in vars {
            out.push((name.to_string(), kind, off, count));
            off += size(kind) * count;
        }
        Self {
            vars: out,
            buf_len: off.div_ceil(16) * 16,
            session_info: String::new(),
            session_info_update: 1,
            status: 1,
            ver: 2,
            values: HashMap::new(),
        }
    }

    pub fn standard() -> Self {
        let mut m = Self::new(&standard_vars());
        m.session_info = SAMPLE_YAML.to_string();
        m.set_bool("IsOnTrack", true);
        m.set_i32("PlayerTrackSurface", 3);
        m.set_f32("SteeringWheelAngleMax", 7.0);
        for i in 0..64 {
            m.set_i32_at("CarIdxTrackSurface", i, -1);
        }
        m
    }

    fn var(&self, name: &str) -> (i32, usize, usize) {
        let v = self
            .vars
            .iter()
            .find(|v| v.0 == name)
            .unwrap_or_else(|| panic!("variável {name} não existe"));
        (v.1, v.2, v.3)
    }

    fn put(&mut self, name: &str, i: usize, bytes: &[u8]) {
        let (kind, _, count) = self.var(name);
        assert!(i < count);
        let e = self
            .values
            .entry(name.to_string())
            .or_insert_with(|| vec![0; size(kind) * count]);
        let at = i * size(kind);
        e[at..at + bytes.len()].copy_from_slice(bytes);
    }

    pub fn set_f32(&mut self, name: &str, v: f32) {
        match self.var(name).0 {
            DOUBLE => self.put(name, 0, &f64::from(v).to_le_bytes()),
            FLOAT => self.put(name, 0, &v.to_le_bytes()),
            _ => self.put(name, 0, &(v as i32).to_le_bytes()),
        }
    }

    pub fn set_i32(&mut self, name: &str, v: i32) {
        self.put(name, 0, &v.to_le_bytes());
    }

    pub fn set_i32_at(&mut self, name: &str, i: usize, v: i32) {
        self.put(name, i, &v.to_le_bytes());
    }

    pub fn set_bool(&mut self, name: &str, v: bool) {
        self.put(name, 0, &[u8::from(v)]);
    }

    /// A memória inteira, com a amostra atual no buffer `tick % 3` (3 buffers, como o
    /// iRacing usa) e `tickCount = tick`.
    pub fn bytes(&self, tick: i32) -> Vec<u8> {
        let num_buf = 3usize;
        let var_off = HEADER_SIZE;
        let info_off = var_off + self.vars.len() * VAR_HEADER_SIZE;
        let info = self.session_info.as_bytes();
        let info_len = info.len() + 1;
        let buf0 = (info_off + info_len).div_ceil(16) * 16;
        let total = buf0 + num_buf * self.buf_len;
        let mut m = vec![0u8; total];
        let w =
            |m: &mut Vec<u8>, at: usize, v: i32| m[at..at + 4].copy_from_slice(&v.to_le_bytes());
        w(&mut m, 0, self.ver);
        w(&mut m, 4, self.status);
        w(&mut m, 8, 60);
        w(&mut m, 12, self.session_info_update);
        w(&mut m, 16, info_len as i32);
        w(&mut m, 20, info_off as i32);
        w(&mut m, 24, self.vars.len() as i32);
        w(&mut m, 28, var_off as i32);
        w(&mut m, 32, num_buf as i32);
        w(&mut m, 36, self.buf_len as i32);
        let latest = tick.rem_euclid(num_buf as i32) as usize;
        for b in 0..num_buf {
            let at = 48 + b * 16;
            // Os outros buffers têm amostras mais antigas.
            let t = if b == latest {
                tick
            } else {
                tick - 1 - b as i32
            };
            w(&mut m, at, t);
            w(&mut m, at + 4, (buf0 + b * self.buf_len) as i32);
        }
        for (k, (name, kind, off, count)) in self.vars.iter().enumerate() {
            let at = var_off + k * VAR_HEADER_SIZE;
            w(&mut m, at, *kind);
            w(&mut m, at + 4, *off as i32);
            w(&mut m, at + 8, *count as i32);
            m[at + 16..at + 16 + name.len()].copy_from_slice(name.as_bytes());
        }
        m[info_off..info_off + info.len()].copy_from_slice(info);
        let base = buf0 + latest * self.buf_len;
        for (name, kind, off, _) in &self.vars {
            let _ = kind;
            if let Some(v) = self.values.get(name) {
                m[base + off..base + off + v.len()].copy_from_slice(v);
            }
        }
        m
    }
}

/// `SessionInfo` de exemplo, com a forma da documentação do SDK (indentação de 1 espaço,
/// listas com `- ` ao nível das chaves) e um nome de equipa com `:` (como acontece no jogo).
pub const SAMPLE_YAML: &str = "---
WeekendInfo:
 TrackName: exemplo gp
 TrackID: 524
 TrackLength: 4.65 km
 TrackLengthOfficial: 4.68 km
 TrackDisplayName: Pista de Exemplo
 SessionID: 0
 SubSessionID: 0
 WeekendOptions:
  NumStarters: 0
  StartingGrid: single file

SessionInfo:
 Sessions:
 - SessionNum: 0
   SessionLaps: unlimited
   SessionTime: unlimited
   SessionType: Practice
   SessionName: PRACTICE
 - SessionNum: 1
   SessionLaps: 12
   SessionTime: 1800.0000 sec
   SessionType: Race
   SessionName: RACE

DriverInfo:
 DriverCarIdx: 2
 DriverSetupName: baseline.sto
 Drivers:
 - CarIdx: 0
   UserName: Pace Car
   CarID: 11
   CarIsPaceCar: 1
 - CarIdx: 1
   UserName: Outro Piloto
   TeamName: Equipa: Azul #1
   CarID: 132
   CarIsPaceCar: 0
 - CarIdx: 2
   UserName: Piloto
   CarID: 132
   CarScreenName: Carro de Exemplo
   CarIsPaceCar: 0

...
";
