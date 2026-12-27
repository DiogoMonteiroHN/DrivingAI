//! Os conselheiros de corrida: prioridades do stint, energia, pneus, aderência e o que o piloto pede ao
//! rádio ([`crate::pedidos`]). Cada um vive no seu ficheiro e só escreve os momentos de que precisa
//! ([`Conselheiro`]); aqui fica o que é comum: quem é chamado e quando, as ordens em vigor, o que volta a
//! quem o criou por não se ter ouvido, e
//! a sombra (o que se mede e guarda no PC, sem falar).
//!
//! Tudo isto só fala em corrida ([`Pipeline::em_corrida`]): cada conselheiro tem de o perguntar.

use drivingai_core::Lap;
use drivingai_engineer::arbiter::CORNER_KEY;
use drivingai_engineer::car_health::HealthCall;
use drivingai_engineer::priorities::{ANNOUNCE_KEY, CONFIRM_KEY};
use drivingai_engineer::speech::Recorded;
use drivingai_engineer::stint::{REAR_TYRES, SAVE_TYRES};
use drivingai_engineer::{DrivingMode, Message, Orders, Priority, ShadowLine, Topic};
use drivingai_telemetry_f1::Packet;

use crate::especialistas::{ASA, COMBUSTIVEL, DESGASTE, DISTANCIA, ELOGIO, STINT, TEMPERATURA};
use crate::pedidos::Pedidos;
use crate::{PLANO_CHUVA, PLANO_JANELA, PLANO_SC, PLANO_ULTIMA, Pipeline};

mod aderencia;
mod energia;
mod pneus;
mod prioridades;

/// O que um conselheiro faz em cada momento. Por omissão, nada. Guarda o que precisa nele próprio, e
/// enquanto corre está fora do [`Pipeline`] que recebe.
pub(crate) trait Conselheiro: Default {
    /// Chegou um pacote (já depois de lido, e de um flashback tratado).
    fn pacote(&mut self, _p: &mut Pipeline, _pacote: &Packet, _now_ms: u64) {}
    /// O carro andou (só com o pacote das voltas).
    fn progresso(&mut self, _p: &mut Pipeline, _now_ms: u64) {}
    /// Fechou uma volta. O treinador já a leu: a referência pode ser ela.
    fn volta(&mut self, _p: &mut Pipeline, _volta: &Lap, _now_ms: u64) {}
    /// Uma frase começou a ouvir-se (uma vez, mesmo que seja cortada e repetida).
    fn ouvida(&mut self, _p: &mut Pipeline, _m: &Message, _now_ms: u64) {}
    /// Uma frase saiu da fila sem se ouvir.
    fn por_ouvir(&mut self, _p: &mut Pipeline, _m: &Message) {}
    /// A frase com esta chave ainda é verdade? `None`: não é deste conselheiro.
    fn ainda_serve(&self, _p: &Pipeline, _chave: &str) -> Option<bool> {
        None
    }
    /// Flashback para `d` metros da volta `volta`: o que veio depois não aconteceu.
    fn flashback(&mut self, _p: &mut Pipeline, _volta: u8, _d: f32) {}
    /// Sessão nova: nada do que se sabia vale.
    fn sessao_nova(&mut self, _p: &mut Pipeline) {
        *self = Self::default();
    }
}

/// Regra em sombra: uma frase que ainda se diz quando o carro trava.
pub(crate) const INVADE_TRAVAGEM: &str = "voz.invade_travagem";

/// Linhas da sombra à espera de quem as leia ([`Pipeline::take_shadow`]); daí em diante perdem-se.
const MAX_SOMBRA: usize = 256;

#[derive(Debug, Default)]
pub(crate) struct Conselheiros {
    prioridades: prioridades::Prioridades,
    energia: energia::Energia,
    pneus: pneus::Pneus,
    aderencia: aderencia::Aderencia,
    pub(crate) pedidos: Pedidos,
    /// O que já se mandou fazer e ainda vale.
    pub(crate) ordens: Orders,
    /// Paragens que o piloto tinha feito quando ouviu "Poupa os pneus" ou "Cuidado com a traseira na
    /// saída das curvas lentas": a ordem vale até à seguinte.
    poupa_pneus: Option<u8>,
    sombra: Vec<ShadowLine>,
    /// Quantas vezes se chamou cada momento.
    #[cfg(test)]
    pub(crate) chamadas: std::collections::BTreeMap<&'static str, usize>,
    /// O que um conselheiro a fingir responde sobre as suas chaves.
    #[cfg(test)]
    pub(crate) serve: std::collections::BTreeMap<&'static str, bool>,
    /// Desliga as regras de corrida, para comparar com o que se dizia antes delas.
    #[cfg(test)]
    pub(crate) sem_regras: bool,
}

/// Chama os cinco conselheiros, sempre pela mesma ordem.
macro_rules! cada_um {
    ($p:ident, $momento:ident $(, $arg:expr)*) => {{
        #[cfg(test)]
        {
            *$p.conselheiros.chamadas.entry(stringify!($momento)).or_default() += 1;
        }
        cada_um!(@ $p, prioridades, $momento $(, $arg)*);
        cada_um!(@ $p, energia, $momento $(, $arg)*);
        cada_um!(@ $p, pneus, $momento $(, $arg)*);
        cada_um!(@ $p, aderencia, $momento $(, $arg)*);
        cada_um!(@ $p, pedidos, $momento $(, $arg)*);
    }};
    (@ $p:ident, $quem:ident, $momento:ident $(, $arg:expr)*) => {{
        let mut c = std::mem::take(&mut $p.conselheiros.$quem);
        c.$momento($p $(, $arg)*);
        $p.conselheiros.$quem = c;
    }};
}

impl Conselheiros {
    /// O piloto queixou-se de um conselho sobre isto (nesta curva, se a disse): larga-se. `false`: não
    /// havia nenhum.
    pub(crate) fn larga(&mut self, topic: Topic, corner: Option<u8>) -> bool {
        self.prioridades.larga(topic, corner)
    }
}

impl Pipeline {
    /// Valem as regras de voz de corrida: sessão de corrida, com qualquer modo menos o de
    /// qualificação. É a única definição: um treino em modo corrida e uma corrida em modo
    /// qualificação são como um treino.
    pub(crate) fn em_corrida(&self) -> bool {
        #[cfg(test)]
        if self.conselheiros.sem_regras {
            return false;
        }
        self.is_race() && self.prefs.mode != DrivingMode::Qualifying
    }

    /// Em vez do conselho de cada curva que corre mal, falam as prioridades do stint. O treinador
    /// continua a medir, calado.
    pub(crate) fn prioridades_mandam(&self) -> bool {
        self.em_corrida()
    }

    /// As frases que a voz tem gravadas, para quem escolhe entre várias.
    pub(crate) fn conselheiros_gravadas(&mut self, gravadas: &Recorded) {
        self.conselheiros.prioridades.set_recorded(gravadas.clone());
    }

    pub(crate) fn conselheiros_pacote(&mut self, p: &Packet, now_ms: u64) {
        cada_um!(self, pacote, p, now_ms);
    }

    pub(crate) fn conselheiros_progresso(&mut self, now_ms: u64) {
        cada_um!(self, progresso, now_ms);
    }

    pub(crate) fn conselheiros_volta(&mut self, lap: &Lap, now_ms: u64) {
        cada_um!(self, volta, lap, now_ms);
    }

    /// Uma frase começou a ouvir-se. Não se chama com a que foi cortada e se diz outra vez.
    pub(crate) fn conselheiros_ouvida(&mut self, m: &Message, now_ms: u64) {
        match m.key.as_str() {
            COMBUSTIVEL if m.text == HealthCall::SaveFuel.text() => {
                self.conselheiros.ordens.fuel = true;
            }
            // "Cuidado com a traseira na saída" também é uma ordem: acelerar mais cedo ia contra ela.
            STINT if [SAVE_TYRES, REAR_TYRES].contains(&m.text.as_str()) => {
                self.conselheiros.poupa_pneus = Some(self.corrida.pit_stops);
            }
            _ => {}
        }
        cada_um!(self, ouvida, m, now_ms);
    }

    /// Uma frase saiu da fila sem se ouvir: quem a criou pode voltar a dizê-la, se ainda for verdade.
    pub(crate) fn conselheiros_por_ouvir(&mut self, m: &Message) {
        let texto = m.text.as_str();
        let mut volta = true;
        match m.key.as_str() {
            DESGASTE | ASA | COMBUSTIVEL => {
                if let Some(c) = HealthCall::from_text(texto) {
                    self.car_health.unheard(c);
                }
                self.especialistas.por_ouvir(texto);
            }
            STINT | DISTANCIA | ELOGIO => self.especialistas.por_ouvir(texto),
            TEMPERATURA => self.tyres.unheard(texto),
            PLANO_JANELA | PLANO_ULTIMA | PLANO_SC | PLANO_CHUVA => {
                self.seguir_plano.unheard(texto);
            }
            ANNOUNCE_KEY | CONFIRM_KEY => {}
            k if k.starts_with(CORNER_KEY) => {}
            _ => volta = false,
        }
        if volta {
            self.arbiter.handed_back(m);
        }
        cada_um!(self, por_ouvir, m);
    }

    /// A frase com esta chave ainda é verdade? `None`: não é de nenhum conselheiro.
    pub(crate) fn conselheiros_ainda_serve(&self, chave: &str) -> Option<bool> {
        let c = &self.conselheiros;
        #[cfg(test)]
        if let Some(&serve) = c.serve.get(chave) {
            return Some(serve);
        }
        c.prioridades
            .ainda_serve(self, chave)
            .or_else(|| c.energia.ainda_serve(self, chave))
            .or_else(|| c.pneus.ainda_serve(self, chave))
            .or_else(|| c.aderencia.ainda_serve(self, chave))
            .or_else(|| c.pedidos.ainda_serve(self, chave))
    }

    pub(crate) fn conselheiros_flashback(&mut self, volta: u8, d: f32) {
        cada_um!(self, flashback, volta, d);
    }

    /// Sessão nova. O que a sombra já mediu fica por ler.
    pub(crate) fn conselheiros_sessao_nova(&mut self) {
        cada_um!(self, sessao_nova);
        self.conselheiros.ordens = Orders::default();
        self.conselheiros.poupa_pneus = None;
        self.coach.set_race(None);
    }

    /// As ordens que ainda valem agora: poupar combustível até ele chegar, poupar pneus até à
    /// paragem (um flashback para antes dela repõe-na).
    pub(crate) fn rever_ordens(&mut self) {
        let c = &mut self.conselheiros;
        if self.car_health.short_of_fuel() == Some(false) {
            c.ordens.fuel = false;
        }
        c.ordens.tyres = c.poupa_pneus == Some(self.corrida.pit_stops);
    }

    /// Fora de corrida, uma frase não espera pela travagem: um conselho de velocidade dura 5 a 6 s e
    /// deixava de se ouvir. Fica na sombra quantas não acabam antes dela, para se decidir depois. (Em
    /// corrida o árbitro já não as deixa sair.)
    pub(crate) fn medir_invasao(&mut self, m: &Message, ate_travar_ms: Option<u32>) {
        let espera = m.priority > Priority::High && !m.topic.mandatory();
        if let Some(ate) = ate_travar_ms.filter(|&t| espera && t < m.ms)
            && !self.prefs.speak_in_corners
        {
            let volta = self.tracker.current_lap().unwrap_or(0);
            self.para_sombra(
                ShadowLine::new(volta, INVADE_TRAVAGEM, m.text.as_str())
                    .value("dura_ms", m.ms as f32)
                    .value("ate_travar_ms", ate as f32),
            );
        }
    }

    /// Guarda uma medida para o ficheiro da sombra. Não se diz nada.
    pub(crate) fn para_sombra(&mut self, linha: ShadowLine) {
        if self.conselheiros.sombra.len() < MAX_SOMBRA {
            self.conselheiros.sombra.push(linha);
        }
    }

    /// O que as regras em sombra mediram desde a última leitura (no máximo 256 linhas à espera):
    /// a app escreve-o num ficheiro do PC.
    pub fn take_shadow(&mut self) -> Vec<ShadowLine> {
        std::mem::take(&mut self.conselheiros.sombra)
    }
}
