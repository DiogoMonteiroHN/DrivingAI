//! Engenheiro de corrida: motor de regras, equipa virtual e árbitro de mensagens.
//!
//! Ver `.claude/skills/engenheiro-de-corrida/SKILL.md` e `.claude/skills/equipa-virtual/SKILL.md`.

pub mod arbiter;
pub mod car_health;
pub mod conditions;
pub mod corners;
pub mod duel;
pub mod fatigue;
pub mod learn;
pub mod lingua;
pub mod live;
pub mod official;
pub mod para_voz;
pub mod praise;
pub mod prefs;
pub mod ptt;
pub mod race_follow;
pub mod speech;
pub mod spotter;
pub mod steward;
pub mod stint;
pub mod summary;
pub mod target;
pub mod team;
#[cfg(test)]
mod testlaps;
pub mod tyres;
pub mod voice_request;
pub mod wear;
pub mod weekly;
mod zones;

pub use arbiter::{Arbiter, Decision, DrivingState, Message, Priority, in_corner};
pub use corners::{
    Corner, CornerAdvice, CornerMetric, Finding, board_phrase, compare, corner_brief,
    detect_corners, lap_measures, lap_metrics, renumber_like,
};
pub use duel::{duel_call, mate_gains};
pub use fatigue::{fatigue_call, in_rhythm, off_track_call};
pub use lingua::Lingua;
pub use live::{Call, Condition, LiveCoach};
pub use official::{OfficialCorner, number_corners, official_corners};
pub use para_voz::para_voz;
pub use prefs::{CallTiming, Detail, DriverPrefs, DrivingMode, PrefChange, Topic};
pub use ptt::{PttEvent, PushToTalk};
pub use race_follow::{RaceFollow, RaceNow};
pub use stint::{Gap, LapStart, Stint, StintCall};
pub use summary::{
    RaceInfo, StartTyre, challenge_briefing, race_plan, session_summary, spoken_time,
    spoken_time_in,
};
pub use team::{Specialist, TeamBoard, TeamLine, TeamStatus, TeamSummary};
pub use voice_request::{VoiceRequest, best_lap_call};
pub use wear::{TyreSample, WearLearner, WearRate};
