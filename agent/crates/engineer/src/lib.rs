//! Engenheiro de corrida: motor de regras, equipa virtual e árbitro de mensagens.
//!
//! Ver `.claude/skills/engenheiro-de-corrida/SKILL.md` e `.claude/skills/equipa-virtual/SKILL.md`.

pub mod corners;

pub use corners::{
    Corner, CornerAdvice, Finding, board_phrase, compare, corner_brief, detect_corners,
};
