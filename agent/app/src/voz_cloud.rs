//! Voz gerada na hora (PLANO §6, regra da voz):
//! - **tempo real** (carro em pista; frase ainda sem pedaços gravados): só a voz do Windows,
//!   local, sem nunca esperar pela rede;
//! - **conversa** (resumo do fim da sessão, perguntas, debrief): a ElevenLabs através do
//!   nosso servidor, com a conta ligada; sem conta, sem internet ou com o serviço em baixo,
//!   a voz do Windows.
//!
//! Corre na thread da voz (nunca atrasa a telemetria). Renovar a sessão corre noutra thread.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use drivingai_audio::{Pcm, Synth};
use drivingai_cloud::preferencias::Falha;
use drivingai_cloud::{Config, Https, voz};

use crate::conta::Conta;

/// Prazo de cada pedido de voz: mais do que isto, fala a voz do Windows (a thread da voz
/// não pode ficar presa).
const PRAZO: Duration = Duration::from_secs(6);

/// Sem plano pago (403): só se volta a perguntar depois disto (o piloto pode subscrever).
const PAUSA_SEM_PLANO: Duration = Duration::from_secs(30 * 60);

/// Depois de uma falha passageira (rede, limite), a ElevenLabs descansa este tempo: a voz
/// do Windows responde logo em vez de esperar pelo prazo de cada pedido.
const PAUSA_APOS_FALHA: Duration = Duration::from_secs(60);

pub struct VozCloud {
    cfg: Option<Config>,
    /// Uma ligação para todos os pedidos (não se repete o TLS em cada frase).
    https: Https,
    /// Uma renovação da sessão de cada vez, fora da thread da voz.
    renovando: Arc<AtomicBool>,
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
        https: Https::com_prazo(PRAZO),
        renovando: Arc::new(AtomicBool::new(false)),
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
        match voz::pedir(cfg, &self.https, &token, text, &self.lingua) {
            Ok(s) => drivingai_tts::finish(&s, voz::TAXA, speed, volume).ok(),
            Err(Falha::Expirada) => {
                // Renovar a sessão demora (rede, várias tentativas): noutra thread. Até lá,
                // a voz do Windows.
                self.parado_ate = Some(Instant::now() + PAUSA_APOS_FALHA);
                if !self.renovando.swap(true, Ordering::SeqCst) {
                    let (conta, flag) = (self.conta.clone(), self.renovando.clone());
                    let _ = std::thread::Builder::new()
                        .name("voz-renovar".into())
                        .spawn(move || {
                            conta.renovar();
                            flag.store(false, Ordering::SeqCst);
                        });
                }
                None
            }
            // Plano grátis (só frases gravadas): não voltar a pedir tão cedo.
            Err(Falha::Recusada(403)) => {
                self.parado_ate = Some(Instant::now() + PAUSA_SEM_PLANO);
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

impl VozCloud {
    fn local(&mut self, text: &str, speed: f32, volume: f32) -> Result<Pcm, String> {
        match self.reserva.as_mut() {
            Some(r) => r.synth(text, speed, volume),
            None => Err(self
                .erro_reserva
                .clone()
                .unwrap_or_else(|| "sem voz gerada".into())),
        }
    }
}

impl Synth for VozCloud {
    /// Tempo real: só a voz local (nunca a rede).
    fn synth(&mut self, text: &str, speed: f32, volume: f32) -> Result<Pcm, String> {
        self.local(text, speed, volume)
    }

    /// Conversa: a ElevenLabs pelo nosso servidor; se não der, a voz local.
    fn synth_conversation(&mut self, text: &str, speed: f32, volume: f32) -> Result<Pcm, String> {
        match self.cloud(text, speed, volume) {
            Some(p) => Ok(p),
            None => self.local(text, speed, volume),
        }
    }
}
