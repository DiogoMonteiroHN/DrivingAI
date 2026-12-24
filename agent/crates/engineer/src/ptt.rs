//! Botão do volante para falar com o engenheiro (push-to-talk).
//!
//! Independente do jogo: recebe só "carregado / largado" e o relógio. Isso vem da leitura do
//! volante (crate `drivingai-wheel`) ou, no F1 25 sem ela, do bit da "UDP Action" escolhida
//! no evento `BUTN` (ver `TalkSource` no pipeline). Decide:
//! - **carregar e segurar** = falar (o engenheiro cala-se e ouve);
//! - **toque curto** = "repete" (o engenheiro repete a última mensagem);
//! - **preso demasiado tempo** = deixa de ouvir (botão encravado ou associado por engano).
//!
//! Nunca se usa o botão de rádio do próprio jogo.

/// Abaixo disto, carregar e largar é um toque ("repete"), não uma pergunta.
pub const TAP_MAX_MS: u64 = 350;
/// Mais do que isto com o botão carregado: deixa de ouvir.
pub const MAX_HOLD_MS: u64 = 20_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PttEvent {
    /// O piloto carregou: a voz do engenheiro pára e começa a ouvir.
    TalkStart,
    /// O piloto largou depois de falar: acabou a pergunta (com a duração).
    TalkEnd { held_ms: u64 },
    /// Toque curto: repetir a última mensagem.
    Repeat,
    /// Carregado há demasiado tempo: deixa de ouvir até o botão ser largado.
    Stuck,
}

#[derive(Debug, Clone, Default)]
pub struct PushToTalk {
    /// Desde quando está carregado (ms), se está.
    down_since: Option<u64>,
    /// Já se avisou que começou a falar (passou o tempo de um toque).
    talking: bool,
    stuck: bool,
}

impl PushToTalk {
    pub fn new() -> Self {
        Self::default()
    }

    /// O piloto está a falar agora (para o árbitro não falar por cima).
    pub fn talking(&self) -> bool {
        self.talking
    }

    /// Botão carregado neste momento (mesmo que ainda possa ser só um toque).
    pub fn pressed(&self) -> bool {
        self.down_since.is_some()
    }

    /// O engenheiro deve esperar: o botão está carregado e não está encravado. Um botão
    /// encravado (ou cujo "largar" se perdeu na rede) não pode calar o engenheiro.
    pub fn blocks_engineer(&self) -> bool {
        self.down_since.is_some() && !self.stuck
    }

    /// Novo estado do botão (carregado ou não).
    pub fn on_button(&mut self, down: bool, now_ms: u64) -> Option<PttEvent> {
        match (self.down_since, down) {
            (None, true) => {
                self.down_since = Some(now_ms);
                None
            }
            (Some(since), false) => {
                self.down_since = None;
                let held = now_ms.saturating_sub(since);
                let was_talking = std::mem::take(&mut self.talking);
                if std::mem::take(&mut self.stuck) {
                    None
                } else if was_talking {
                    Some(PttEvent::TalkEnd { held_ms: held })
                } else if held <= TAP_MAX_MS {
                    Some(PttEvent::Repeat)
                } else {
                    // Passou o tempo de um toque sem `tick` pelo meio: conta como fala.
                    Some(PttEvent::TalkEnd { held_ms: held })
                }
            }
            _ => None,
        }
    }

    /// Passagem do tempo (chamar a cada pacote): decide quando um toque passa a ser fala
    /// e quando o botão está encravado.
    pub fn tick(&mut self, now_ms: u64) -> Option<PttEvent> {
        let since = self.down_since?;
        // O relógio voltou atrás (flashback, sessão nova): conta a partir de agora.
        if now_ms < since {
            self.down_since = Some(now_ms);
            return None;
        }
        let held = now_ms - since;
        if self.stuck {
            return None;
        }
        if held > MAX_HOLD_MS {
            self.stuck = true;
            self.talking = false;
            return Some(PttEvent::Stuck);
        }
        if !self.talking && held > TAP_MAX_MS {
            self.talking = true;
            return Some(PttEvent::TalkStart);
        }
        None
    }

    /// Esquece o estado (sessão nova).
    pub fn reset(&mut self) {
        *self = Self::default();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hold_is_talk_and_short_press_is_repeat() {
        let mut p = PushToTalk::new();
        assert_eq!(p.on_button(true, 0), None);
        assert_eq!(p.tick(200), None, "ainda pode ser um toque");
        assert!(!p.talking());
        assert_eq!(p.tick(400), Some(PttEvent::TalkStart));
        assert!(p.talking());
        assert_eq!(p.tick(500), None, "só avisa uma vez");
        assert_eq!(p.on_button(true, 600), None, "repetido: nada muda");
        assert_eq!(
            p.on_button(false, 2_400),
            Some(PttEvent::TalkEnd { held_ms: 2_400 })
        );
        assert!(!p.talking() && !p.pressed());
        assert_eq!(p.on_button(false, 2_500), None);
        // Toque curto.
        assert_eq!(p.on_button(true, 3_000), None);
        assert_eq!(p.tick(3_100), None);
        assert_eq!(p.on_button(false, 3_200), Some(PttEvent::Repeat));
    }

    #[test]
    fn a_stuck_button_stops_listening() {
        let mut p = PushToTalk::new();
        p.on_button(true, 0);
        assert_eq!(p.tick(1_000), Some(PttEvent::TalkStart));
        assert!(p.blocks_engineer());
        assert_eq!(p.tick(MAX_HOLD_MS + 1), Some(PttEvent::Stuck));
        assert!(!p.talking());
        assert!(
            p.pressed() && !p.blocks_engineer(),
            "encravado não cala o engenheiro"
        );
        assert_eq!(p.tick(MAX_HOLD_MS + 5_000), None);
        assert_eq!(
            p.on_button(false, MAX_HOLD_MS + 6_000),
            None,
            "largar depois não pergunta nada"
        );
        // Volta a funcionar normalmente.
        p.on_button(true, 30_000);
        assert_eq!(p.on_button(false, 30_100), Some(PttEvent::Repeat));
    }

    #[test]
    fn release_without_ticks_still_ends_the_question() {
        let mut p = PushToTalk::new();
        p.on_button(true, 0);
        assert_eq!(
            p.on_button(false, 1_500),
            Some(PttEvent::TalkEnd { held_ms: 1_500 })
        );
    }

    #[test]
    fn clock_going_back_does_not_break() {
        let mut p = PushToTalk::new();
        p.on_button(true, 10_000);
        assert_eq!(p.tick(5_000), None);
        assert_eq!(p.tick(5_400), Some(PttEvent::TalkStart));
        p.reset();
        assert!(!p.pressed() && !p.talking());
    }
}
