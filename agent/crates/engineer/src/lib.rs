//! Engenheiro de corrida: motor de regras, equipa virtual e árbitro de mensagens.
//!
//! Ver `.claude/skills/engenheiro-de-corrida/SKILL.md` e `.claude/skills/equipa-virtual/SKILL.md`.

pub mod answers;
pub mod arbiter;
pub mod budget;
pub mod car_health;
pub mod conditions;
pub mod corners;
pub mod duel;
pub mod energy;
pub mod fatigue;
pub mod fuel_lift;
pub mod grip;
pub mod learn;
pub mod lingua;
pub mod live;
pub mod official;
pub mod orders;
pub mod para_voz;
pub mod praise;
pub mod prefs;
pub mod priorities;
pub mod ptt;
pub mod race_follow;
pub mod shadow;
pub mod speech;
pub mod spotter;
pub mod steward;
pub mod stint;
pub mod stop_orders;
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

pub use answers::{Answer, Facts};
pub use arbiter::{Arbiter, Decision, DrivingState, Message, Priority, SayWindow, in_corner};
pub use budget::{Budget, Theme};
pub use corners::{
    Corner, CornerAdvice, CornerMetric, Finding, compare, corner_brief, detect_corners,
    lap_measures, lap_metrics, renumber_like,
};
pub use duel::{duel_call, mate_gains};
pub use fatigue::{fatigue_call, in_rhythm, off_track_call};
pub use fuel_lift::{FuelRace, LiftPlan, fuel_too_much};
pub use lingua::Lingua;
pub use live::{Call, Condition, LiveCoach};
pub use official::{OfficialCorner, number_corners, official_corners};
pub use orders::Orders;
pub use para_voz::para_voz;
pub use prefs::{CallTiming, Detail, DriverPrefs, DrivingMode, PrefChange, Topic};
pub use priorities::{Here, LapEnd, Priorities, PriorityCall};
pub use ptt::{PttEvent, PushToTalk};
pub use race_follow::{RaceFollow, RaceNow};
pub use shadow::{ShadowLine, Voice};
pub use speech::corrida::Manda;
pub use stint::{Gap, LapStart, Stint, StintCall, StintView};
pub use stop_orders::{StopHeard, StopOrders};
pub use summary::{
    LapFacts, RaceInfo, StartTyre, challenge_briefing, race_plan, session_summary, spoken_time,
    spoken_time_in,
};
pub use team::{Specialist, TeamBoard, TeamLine, TeamStatus, TeamSummary};
pub use voice_request::{Question, VoiceRequest, best_lap_call};
pub use wear::{TyreSample, WearLearner, WearRate};
