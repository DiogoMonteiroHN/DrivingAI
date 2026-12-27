//! Pneus (passo 3.5, parte 4): pneus frios à saída das boxes e pneus quentes em pista, pela
//! temperatura interior de cada pneu no pacote de telemetria do carro (F1 25, pacote 6). Só
//! frases já gravadas (`tyres.cold`, `tyres.hot`, `session.out_lap`).
//!
//! Em corrida, à saída das boxes diz-se [`OUT_LAP`] ([`OutLap`]), em cada paragem; [`COLD`] fala da
//! "primeira volta" e fica para os treinos e a qualificação.
//!
//! ⚠️ POR CONFIRMAR no PC do Diogo com o F1 25: os limites [`COLD_C`] e [`HOT_C`] são uma
//! primeira estimativa para pneus secos (não vêm da especificação nem de medições). Com chuva
//! (pneus intermédios ou de chuva, que trabalham mais frios) não se diz nada até se ler o
//! composto do pacote de estado do carro.

/// Média das temperaturas interiores (°C) abaixo da qual os pneus estão frios.
pub const COLD_C: f32 = 70.0;
/// Temperatura interior (°C) de um pneu acima da qual está quente demais.
pub const HOT_C: f32 = 115.0;
/// Depois de sair das boxes, espera este tempo (ms) antes de ver se estão frios.
pub const OUT_DELAY_MS: u64 = 3_000;
/// "Pneus frios" fala da primeira volta: se ninguém o ouviu, já não se diz passado este tempo (ms)
/// desde a saída.
pub const COLD_UNTIL_MS: u64 = 60_000;
/// Um pneu tem de estar quente este tempo (ms) seguido para se dizer.
pub const HOT_HOLD_MS: u64 = 10_000;
/// "Pneus quentes" não se repete antes deste tempo (ms).
pub const HOT_REPEAT_MS: u64 = 120_000;
/// "Pneus quentes" no máximo tantas vezes por sessão (não vira ruído numa pista quente).
pub const HOT_MAX: u8 = 3;

/// "Volta de saída" serve na primeira reta depois das boxes: passado este tempo (ms) já não se diz.
pub const OUT_LAP_MS: u64 = 25_000;

pub use crate::speech::corrida::VOLTA_DE_SAIDA as OUT_LAP;
pub const COLD: &str = "Pneus frios, primeira volta com cuidado.";
pub const HOT: &str = "Pneus quentes, cuidado com a patinagem.";

/// As frases dos pneus e o pedaço gravado de cada uma.
pub const PHRASES: [(&str, &str); 2] = [(COLD, "tyres.cold"), (HOT, "tyres.hot")];

/// Os quatro pneus estão frios, em média? `false` também quando o jogo não manda temperaturas (zeros).
fn cold(inner_c: [u8; 4]) -> bool {
    let sum: f32 = inner_c.iter().map(|&t| f32::from(t)).sum();
    sum > 0.0 && sum / 4.0 < COLD_C
}

/// A volta de saída, em corrida: uma vez em cada saída das boxes.
#[derive(Debug, Default)]
pub struct OutLap {
    in_pits: bool,
    /// Saiu neste momento, e ainda não se ouviu nada.
    left_ms: Option<u64>,
}

impl OutLap {
    /// Pacote de telemetria. `true` enquanto [`OUT_LAP`] servir: acabou de sair e os pneus estão frios.
    pub fn on_telemetry(&mut self, inner_c: [u8; 4], in_pits: bool, now_ms: u64) -> bool {
        if std::mem::replace(&mut self.in_pits, in_pits) && !in_pits {
            self.left_ms = Some(now_ms);
        }
        let since = self.left_ms.map(|t| now_ms.saturating_sub(t));
        if in_pits || since.is_some_and(|s| s > OUT_LAP_MS) {
            self.left_ms = None;
            return false;
        }
        since.is_some_and(|s| s >= OUT_DELAY_MS) && cold(inner_c)
    }

    /// Já se ouviu nesta saída.
    pub fn heard(&mut self) {
        self.left_ms = None;
    }

    /// Flashback: não se sabe se a saída ainda aconteceu. O pacote seguinte diz se está nas boxes.
    pub fn on_flashback(&mut self) {
        *self = Self::default();
    }
}

#[derive(Debug, Default)]
pub struct TyreWatch {
    /// O carro estava nas boxes ou na garagem no último pacote.
    in_pits: Option<bool>,
    /// Saiu das boxes neste momento e ainda não se viu se os pneus estão frios.
    left_pits_ms: Option<u64>,
    hot_since_ms: Option<u64>,
    hot_said_ms: Option<u64>,
    /// O "Pneus quentes" antes desse.
    hot_before_ms: Option<u64>,
    hot_count: u8,
    /// "Pneus frios" já se disse nesta sessão, à saída das boxes deste momento (só na primeira
    /// saída: o texto fala da "primeira volta").
    cold_said: Option<u64>,
    /// Ninguém ouviu "Pneus frios": só se volta a dizer até [`COLD_UNTIL_MS`].
    cold_missed: bool,
}

impl TyreWatch {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn reset(&mut self) {
        *self = Self::default();
    }

    /// Flashback: recomeça a contar os 10 s de pneu quente.
    pub fn on_flashback(&mut self) {
        // Os limites (intervalo e máximo por sessão) continuam: um flashback não os pode anular.
        self.hot_since_ms = None;
    }

    /// Há um pneu quente demais, ou houve há pouco?
    pub fn hot(&self, now_ms: u64) -> bool {
        let recent = |t: u64| now_ms.saturating_sub(t) < HOT_REPEAT_MS;
        self.hot_since_ms.is_some() || self.hot_said_ms.is_some_and(recent)
    }

    /// Este aviso saiu da fila sem se ouvir: não conta como dito, e volta a dizer-se se os pneus
    /// continuarem assim.
    pub fn unheard(&mut self, text: &str) {
        match text {
            COLD if self.cold_said.is_some() => {
                (self.left_pits_ms, self.cold_missed) = (self.cold_said.take(), true);
            }
            HOT if self.hot_said_ms.is_some() => {
                self.hot_said_ms = self.hot_before_ms.take();
                self.hot_count = self.hot_count.saturating_sub(1);
            }
            _ => {}
        }
    }

    /// Um pacote de telemetria do carro do piloto. `inner_c`: temperatura interior dos 4
    /// pneus; `in_pits`: nas boxes ou na garagem; `wet`: está a chover (não se diz nada).
    pub fn on_telemetry(
        &mut self,
        inner_c: [u8; 4],
        in_pits: bool,
        wet: bool,
        now_ms: u64,
    ) -> Option<&'static str> {
        let was_in_pits = self.in_pits.replace(in_pits);
        if in_pits {
            self.left_pits_ms = None;
            self.hot_since_ms = None;
            return None;
        }
        if was_in_pits == Some(true) && self.cold_said.is_none() {
            self.left_pits_ms = Some(now_ms);
        }
        // Zeros = o jogo ainda não mandou temperaturas: não se julga.
        if wet || inner_c.iter().all(|&t| t == 0) {
            self.left_pits_ms = None;
            self.hot_since_ms = None;
            return None;
        }
        if let Some(t) = self.left_pits_ms
            && now_ms.saturating_sub(t) >= OUT_DELAY_MS
        {
            self.left_pits_ms = None;
            let late = self.cold_missed && now_ms.saturating_sub(t) >= COLD_UNTIL_MS;
            if cold(inner_c) && !late {
                self.cold_said = Some(t);
                return Some(COLD);
            }
        }
        if inner_c.iter().any(|&t| f32::from(t) > HOT_C) {
            let since = *self.hot_since_ms.get_or_insert(now_ms);
            if now_ms.saturating_sub(since) >= HOT_HOLD_MS
                && self.hot_count < HOT_MAX
                && self
                    .hot_said_ms
                    .is_none_or(|s| now_ms.saturating_sub(s) >= HOT_REPEAT_MS)
            {
                self.hot_before_ms = self.hot_said_ms.replace(now_ms);
                self.hot_count += 1;
                return Some(HOT);
            }
        } else {
            self.hot_since_ms = None;
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_out_lap_is_said_at_every_stop_while_the_tyres_are_cold() {
        let (frios, quentes) = ([60; 4], [85; 4]);
        let mut o = OutLap::default();
        // Em pista desde o princípio: não saiu de lado nenhum.
        assert!(!o.on_telemetry(frios, false, 0));
        for saida in [100_000u64, 900_000] {
            assert!(!o.on_telemetry(frios, true, saida - 1_000));
            assert!(!o.on_telemetry(frios, false, saida));
            assert!(!o.on_telemetry(frios, false, saida + OUT_DELAY_MS - 1));
            assert!(o.on_telemetry(frios, false, saida + OUT_DELAY_MS));
            assert!(!o.on_telemetry(quentes, false, saida + 4_000), "já quentes");
            assert!(!o.on_telemetry([0; 4], false, saida + 4_000), "sem dados");
            assert!(o.on_telemetry(frios, false, saida + 5_000), "por ouvir");
            o.heard();
            assert!(!o.on_telemetry(frios, false, saida + 6_000));
        }
        // Ninguém a ouviu a tempo: já não é a primeira reta.
        o.on_telemetry(frios, true, 2_000_000);
        o.on_telemetry(frios, false, 2_001_000);
        assert!(!o.on_telemetry(frios, false, 2_001_000 + OUT_LAP_MS + 1));
        assert!(!o.on_telemetry(frios, false, 2_001_000 + 5_000));
        // Voltou para antes da paragem.
        o.on_telemetry(frios, true, 3_000_000);
        o.on_flashback();
        assert!(!o.on_telemetry(frios, false, 3_004_000));
        assert!(!o.on_telemetry(frios, false, 3_008_000));
        assert_eq!(crate::speech::pieces(OUT_LAP).unwrap(), ["session.out_lap"]);
    }

    #[test]
    fn hot_tyres_are_remembered_for_a_while() {
        let mut w = TyreWatch::new();
        assert!(!w.hot(0));
        w.on_telemetry([120; 4], false, false, 1_000);
        assert!(w.hot(1_000));
        w.on_telemetry([120; 4], false, false, 1_000 + HOT_HOLD_MS);
        w.on_telemetry([90; 4], false, false, 20_000);
        assert!(w.hot(20_000), "acabou de se dizer que estavam quentes");
        assert!(!w.hot(1_000 + HOT_HOLD_MS + HOT_REPEAT_MS));
    }

    #[test]
    fn cold_once_after_leaving_the_pits() {
        let mut w = TyreWatch::new();
        assert_eq!(w.on_telemetry([50; 4], true, false, 0), None);
        assert_eq!(w.on_telemetry([50; 4], false, false, 1_000), None);
        assert_eq!(w.on_telemetry([50; 4], false, false, 3_000), None);
        assert_eq!(w.on_telemetry([50; 4], false, false, 4_000), Some(COLD));
        assert_eq!(
            w.on_telemetry([50; 4], false, false, 5_000),
            None,
            "uma vez"
        );
        // Segunda saída das boxes na mesma sessão: já não se diz (fala da "primeira volta").
        w.on_telemetry([50; 4], true, false, 5_500);
        w.on_telemetry([50; 4], false, false, 5_600);
        assert_eq!(w.on_telemetry([50; 4], false, false, 9_000), None);
        // Já quentes à saída: nada.
        let mut w = TyreWatch::new();
        w.on_telemetry([90; 4], true, false, 6_000);
        w.on_telemetry([90; 4], false, false, 6_100);
        assert_eq!(w.on_telemetry([90; 4], false, false, 10_000), None);
        // A app aberta com o carro já em pista: não se sabe se acabou de sair.
        let mut w = TyreWatch::new();
        assert_eq!(w.on_telemetry([50; 4], false, false, 0), None);
        assert_eq!(w.on_telemetry([50; 4], false, false, 10_000), None);
    }

    #[test]
    fn hot_after_ten_seconds_and_not_again_for_two_minutes() {
        let mut w = TyreWatch::new();
        let mut said = Vec::new();
        for t in (0..300_000).step_by(500) {
            if let Some(s) = w.on_telemetry([100, 120, 100, 100], false, false, t) {
                said.push((t, s));
            }
        }
        assert_eq!(said, [(10_000, HOT), (130_000, HOT), (250_000, HOT)]);
        // No máximo 3 por sessão.
        assert_eq!(w.on_telemetry([120; 4], false, false, 400_000), None);
        // Flashbacks seguidos não anulam o máximo nem o intervalo.
        for k in 0..10u64 {
            w.on_flashback();
            for t in (0..30_000).step_by(1_000) {
                assert_eq!(
                    w.on_telemetry([120; 4], false, false, 400_000 + k * 30_000 + t),
                    None
                );
            }
        }
    }

    #[test]
    fn what_nobody_heard_is_said_again_while_it_is_true() {
        // Quentes: logo, e o intervalo e o máximo contam só as que se ouviram.
        let mut w = TyreWatch::new();
        let mut said = Vec::new();
        for t in (0..500_000).step_by(500) {
            if let Some(s) = w.on_telemetry([100, 120, 100, 100], false, false, t) {
                said.push(t);
                if said.len() <= 2 {
                    w.unheard(s);
                }
            }
        }
        assert_eq!(said, [10_000, 10_500, 11_000, 131_000, 251_000]);
        // A segunda, dois minutos depois, que ninguém ouviu: conta o intervalo desde a primeira.
        let mut w = TyreWatch::new();
        w.on_telemetry([120; 4], false, false, 0);
        assert_eq!(w.on_telemetry([120; 4], false, false, 10_000), Some(HOT));
        assert_eq!(w.on_telemetry([120; 4], false, false, 130_000), Some(HOT));
        w.unheard(HOT);
        assert_eq!(w.on_telemetry([100; 4], false, false, 131_000), None);
        for t in [132_000, 141_000] {
            assert_eq!(w.on_telemetry([120; 4], false, false, t), None);
        }
        assert_eq!(w.on_telemetry([120; 4], false, false, 142_000), Some(HOT));
        // Frios: só na primeira volta depois das boxes, e só se ainda estiverem.
        let saiu = |quente_ms: u64, agora: u64| {
            let mut w = TyreWatch::new();
            w.on_telemetry([50; 4], true, false, 0);
            w.on_telemetry([50; 4], false, false, 1_000);
            assert_eq!(w.on_telemetry([50; 4], false, false, 4_000), Some(COLD));
            w.unheard(COLD);
            let t = if agora >= quente_ms { 90 } else { 50 };
            let outra = w.on_telemetry([t; 4], false, false, agora);
            assert_eq!(w.on_telemetry([50; 4], false, false, agora + 500), None);
            outra
        };
        assert_eq!(saiu(u64::MAX, 25_000), Some(COLD));
        assert_eq!(saiu(20_000, 25_000), None);
        assert_eq!(saiu(u64::MAX, 1_000 + COLD_UNTIL_MS), None);
        // A que ninguém disse não se devolve.
        let mut w = TyreWatch::new();
        w.unheard(COLD);
        w.unheard(HOT);
        assert_eq!(format!("{w:?}"), format!("{:?}", TyreWatch::new()));
    }

    #[test]
    fn rain_and_missing_data_say_nothing() {
        let mut w = TyreWatch::new();
        w.on_telemetry([40; 4], true, true, 0);
        for t in (0..20_000).step_by(500) {
            assert_eq!(w.on_telemetry([40; 4], false, true, t), None);
        }
        let mut w = TyreWatch::new();
        w.on_telemetry([0; 4], true, false, 0);
        for t in (0..20_000).step_by(500) {
            assert_eq!(w.on_telemetry([0; 4], false, false, t), None);
        }
    }

    #[test]
    fn every_tyre_phrase_is_in_the_pt_pt_catalog() {
        let cat = include_str!("../../../voice/catalog/pt-PT.yaml");
        for (text, id) in PHRASES {
            let line = format!("{{id: {id}, tipo: fim, texto: \"{text}\"}}");
            assert!(cat.contains(&line), "{line}");
            assert_eq!(crate::speech::pieces(text).unwrap(), [id]);
        }
    }
}
