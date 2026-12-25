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

/// O texto em partes de até `max` caracteres, sem partir frases (uma frase maior do que isso
/// fica inteira). Os tempos por extenso (`para_voz`) alongam o resumo da sessão, que com três
/// conselhos já andava perto do limite do servidor.
fn partes(texto: &str, max: usize) -> Vec<&str> {
    let mut out = Vec::new();
    let (mut inicio, mut fim) = (0, 0);
    for frase in texto.split_inclusive(". ") {
        let ate = fim + frase.len();
        if fim > inicio && texto[inicio..ate].trim_end().encode_utf16().count() > max {
            out.push(texto[inicio..fim].trim_end());
            inicio = fim;
        }
        fim = ate;
    }
    out.push(texto[inicio..].trim_end());
    out
}

impl VozCloud {
    fn cloud(&mut self, text: &str, speed: f32, volume: f32) -> Option<Pcm> {
        let cfg = self.cfg.as_ref()?;
        if self.parado_ate.is_some_and(|t| Instant::now() < t) {
            return None;
        }
        let token = self.conta.access_token()?;
        // Um resumo comprido vai em mais do que um pedido (limite do servidor).
        let som: Result<Vec<Vec<f32>>, Falha> = partes(text, voz::MAX_CHARS)
            .into_iter()
            .map(|p| voz::pedir(cfg, &self.https, &token, p, &self.lingua))
            .collect();
        match som {
            Ok(s) => drivingai_tts::finish(&s.concat(), voz::TAXA, speed, volume).ok(),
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
            // A voz do Windows corta o que passa do limite dela: vai às partes.
            Some(r) => {
                let mut som = Pcm { samples: vec![] };
                for p in partes(text, drivingai_tts::MAX_TEXT_CHARS) {
                    som.samples.extend(r.synth(p, speed, volume)?.samples);
                }
                Ok(som)
            }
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

#[cfg(test)]
mod tests {
    use super::partes;

    #[test]
    fn um_resumo_comprido_vai_as_partes_sem_partir_frases() {
        assert_eq!(partes("Boa sessão.", 600), ["Boa sessão."]);
        assert_eq!(partes("Uma. Duas. Três.", 10), ["Uma. Duas.", "Três."]);
        assert_eq!(
            partes("Curta. Uma frase maior do que o limite. Fim.", 12),
            ["Curta.", "Uma frase maior do que o limite.", "Fim."]
        );
        assert_eq!(partes("", 10), [""]);
        // O resumo mais comprido, já com os tempos por extenso.
        let melhor =
            "A tua melhor volta foi a volta 24: um minuto e quarenta e quatro vírgula quatro. ";
        let resumo = melhor.repeat(9);
        let p = partes(&resumo, drivingai_cloud::voz::MAX_CHARS);
        assert_eq!(p.len(), 2);
        assert!(
            p.iter()
                .all(|x| x.chars().count() <= 600 && x.ends_with("quatro."))
        );
        assert_eq!(p.join(" "), resumo.trim_end());
    }
}
