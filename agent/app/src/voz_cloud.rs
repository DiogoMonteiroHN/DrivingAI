//! Voz gerada na hora (o que não é tempo real: resumo do fim da sessão, conversa, e frases
//! que ainda não estão gravadas): primeiro a ElevenLabs através do nosso servidor (PLANO §6,
//! regra da voz), com a conta ligada; sem conta, sem internet ou com o serviço em baixo, a
//! voz do Windows. Corre na thread da voz (nunca atrasa a telemetria).

use std::sync::Arc;
use std::time::{Duration, Instant};

use drivingai_audio::{Pcm, Synth};
use drivingai_cloud::preferencias::Falha;
use drivingai_cloud::{Config, Https, voz};

use crate::conta::Conta;

/// Prazo de cada pedido de voz: mais do que isto, fala a voz do Windows (a thread da voz
/// não pode ficar presa).
const PRAZO: Duration = Duration::from_secs(6);

/// Depois de uma falha passageira (rede, limite), a ElevenLabs descansa este tempo: a voz
/// do Windows responde logo em vez de esperar pelo prazo de cada pedido.
const PAUSA_APOS_FALHA: Duration = Duration::from_secs(60);

pub struct VozCloud {
    cfg: Option<Config>,
    conta: Arc<Conta>,
    lingua: String,
    reserva: Option<Box<dyn Synth>>,
    erro_reserva: Option<String>,
    parado_ate: Option<Instant>,
}

/// O sintetizador da thread da voz: ElevenLabs com a voz do Windows como reserva.
pub fn sintetizador(conta: Arc<Conta>, lingua: &str) -> Result<Box<dyn Synth>, String> {
    let (reserva, erro_reserva) = match drivingai_tts::system_voice(lingua) {
        Ok(s) => (Some(s), None),
        Err(e) => (None, Some(e)),
    };
    Ok(Box::new(VozCloud {
        cfg: Config::from_build(),
        conta,
        lingua: lingua.to_string(),
        reserva,
        erro_reserva,
        parado_ate: None,
    }))
}

impl VozCloud {
    fn cloud(&mut self, text: &str, speed: f32, volume: f32) -> Option<Pcm> {
        let cfg = self.cfg.as_ref()?;
        if self.parado_ate.is_some_and(|t| Instant::now() < t) {
            return None;
        }
        let token = self.conta.access_token()?;
        match voz::pedir(cfg, &Https::com_prazo(PRAZO), &token, text, &self.lingua) {
            Ok(s) => drivingai_tts::finish(&s, voz::TAXA, speed, volume).ok(),
            Err(Falha::Expirada) => {
                self.conta.renovar();
                None
            }
            Err(Falha::Recusada(_)) => None,
            Err(Falha::Passageira(_)) => {
                self.parado_ate = Some(Instant::now() + PAUSA_APOS_FALHA);
                None
            }
        }
    }
}

impl Synth for VozCloud {
    fn synth(&mut self, text: &str, speed: f32, volume: f32) -> Result<Pcm, String> {
        if let Some(p) = self.cloud(text, speed, volume) {
            return Ok(p);
        }
        match self.reserva.as_mut() {
            Some(r) => r.synth(text, speed, volume),
            None => Err(self
                .erro_reserva
                .clone()
                .unwrap_or_else(|| "sem voz gerada".into())),
        }
    }
}
