//! Pneus (passo 3.5, parte 4): pneus frios à saída das boxes e pneus quentes em pista, pela
//! temperatura interior de cada pneu no pacote de telemetria do carro (F1 25, pacote 6). Só
//! frases já gravadas (`tyres.cold`, `tyres.hot`).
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
/// Um pneu tem de estar quente este tempo (ms) seguido para se dizer.
pub const HOT_HOLD_MS: u64 = 10_000;
/// "Pneus quentes" não se repete antes deste tempo (ms).
pub const HOT_REPEAT_MS: u64 = 120_000;
/// "Pneus quentes" no máximo tantas vezes por sessão (não vira ruído numa pista quente).
pub const HOT_MAX: u8 = 3;

pub const COLD: &str = "Pneus frios, primeira volta com cuidado.";
pub const HOT: &str = "Pneus quentes, cuidado com a patinagem.";

/// As frases dos pneus e o pedaço gravado de cada uma.
pub const PHRASES: [(&str, &str); 2] = [(COLD, "tyres.cold"), (HOT, "tyres.hot")];

#[derive(Debug, Default)]
pub struct TyreWatch {
    /// O carro estava nas boxes ou na garagem no último pacote.
    in_pits: Option<bool>,
    /// Saiu das boxes neste momento e ainda não se viu se os pneus estão frios.
    left_pits_ms: Option<u64>,
    hot_since_ms: Option<u64>,
    hot_said_ms: Option<u64>,
    hot_count: u8,
    /// "Pneus frios" já se disse nesta sessão (só na primeira saída: o texto fala da
    /// "primeira volta").
    cold_said: bool,
}

impl TyreWatch {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn reset(&mut self) {
        *self = Self::default();
    }

    /// Flashback: o aviso que estava à espera pode ter sido apagado sem ser dito; os
    /// pneus quentes podem voltar a avisar-se (o limite por sessão continua).
    pub fn on_flashback(&mut self) {
        self.hot_since_ms = None;
        if self.hot_said_ms.take().is_some() {
            self.hot_count = self.hot_count.saturating_sub(1);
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
        if was_in_pits == Some(true) && !self.cold_said {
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
            let avg = inner_c.iter().map(|&t| f32::from(t)).sum::<f32>() / 4.0;
            if avg < COLD_C {
                self.cold_said = true;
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
                self.hot_said_ms = Some(now_ms);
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
        // Um flashback devolve o último (pode ter sido apagado antes de ser dito).
        w.on_flashback();
        w.on_telemetry([120; 4], false, false, 410_000);
        assert_eq!(w.on_telemetry([120; 4], false, false, 420_000), Some(HOT));
        // Um pico curto não chega.
        let mut w = TyreWatch::new();
        for t in (0..5_000).step_by(500) {
            assert_eq!(w.on_telemetry([120; 4], false, false, t), None);
        }
        assert_eq!(w.on_telemetry([100; 4], false, false, 5_500), None);
        assert_eq!(w.on_telemetry([120; 4], false, false, 12_000), None);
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
