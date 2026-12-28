//! Os conselheiros de corrida: prioridades do stint, energia, pneus, aderência, a chamada às boxes e o que o
//! piloto pede ao rádio ([`crate::pedidos`]). Cada um vive no seu ficheiro e só escreve os momentos de que
//! precisa ([`Conselheiro`]); aqui fica o que é comum: quem é chamado e quando, as ordens em vigor, o que
//! volta a quem o criou por não se ter ouvido, o que uma resposta já disse, e a sombra (o que se mede e guarda
//! no PC, sem falar). Se um rebentar, só esse se cala ([`rede`]).
//!
//! Tudo isto só fala em corrida ([`Pipeline::em_corrida`]): cada conselheiro tem de o perguntar.

use drivingai_core::Lap;
use drivingai_engineer::answers::Losses;
use drivingai_engineer::arbiter::CORNER_KEY;
use drivingai_engineer::car_health::{HealthCall, WORN, WORN_PCT, asks_to_save_fuel};
use drivingai_engineer::priorities::{ANNOUNCE_KEY, CONFIRM_KEY, SLIP_KEY};
use drivingai_engineer::speech::Recorded;
use drivingai_engineer::stint::{
    NEW_SET_PCT, REAR_TYRES, SAVE_TYRES, fuel_laps_said, gap_said_ahead,
};
use drivingai_engineer::{
    Detail, DrivingMode, Message, Orders, Priority, ShadowLine, StintCall, Topic,
};
use drivingai_telemetry_f1::Packet;

use crate::especialistas::{ASA, COMBUSTIVEL, DESGASTE, DISTANCIA, ELOGIO, STINT, TEMPERATURA};
use crate::pedidos::{BOX, Pedidos, e_resposta};
use crate::{PLANO_CHUVA, PLANO_JANELA, PLANO_SC, PLANO_ULTIMA, Pipeline, pneu_mais_gasto};

mod aderencia;
mod boxes;
mod energia;
mod pneus;
mod prioridades;
mod rede;

pub(crate) use boxes::PLANO_VOLTA;
#[cfg(test)]
pub(crate) use boxes::{JANELA_DEPOIS, TROCA_SEM_PARAGEM};
pub(crate) use energia::da_bateria;
pub use pneus::CarroNaJanela;
#[cfg(test)]
pub(crate) use pneus::LEVANTOU;
pub(crate) use pneus::{CHEGA, LEVANTAR, SAIDA};
pub(crate) use rede::Quem;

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

/// Os pneus que o carro trazia num momento.
#[derive(Debug, Clone, Copy)]
struct PneusDeEntao {
    paragens: u8,
    /// O desgaste (%) do mais gasto. `None`: lê-se no próximo estado do carro.
    gasto: Option<f32>,
    /// A ordem foi "Cuidado com a traseira na saída das curvas lentas".
    traseira: bool,
}

#[derive(Debug, Default)]
pub(crate) struct Conselheiros {
    prioridades: prioridades::Prioridades,
    energia: energia::Energia,
    pneus: pneus::Pneus,
    aderencia: aderencia::Aderencia,
    pub(crate) boxes: boxes::Boxes,
    pub(crate) pedidos: Pedidos,
    pub(crate) rede: rede::Rede,
    /// O que já se mandou fazer e ainda vale.
    pub(crate) ordens: Orders,
    /// Quando o piloto ouviu "Poupa os pneus" ou "Cuidado com a traseira na saída das curvas lentas": a
    /// ordem vale enquanto forem os mesmos pneus.
    poupa_pneus: Option<PneusDeEntao>,
    /// A ordem que acabou por serem outros pneus, e em que volta: um flashback pode repô-la.
    poupava_pneus: Option<(u8, PneusDeEntao)>,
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

/// Chama os seis conselheiros, sempre pela mesma ordem. O que rebentar cala-se, e os outros seguem
/// ([`Pipeline::chama`]).
macro_rules! cada_um {
    ($p:ident, $momento:ident $(, $arg:expr)*) => {{
        #[cfg(test)]
        {
            *$p.conselheiros.chamadas.entry(stringify!($momento)).or_default() += 1;
        }
        cada_um!(@ $p, Prioridades, prioridades, $momento $(, $arg)*);
        cada_um!(@ $p, Energia, energia, $momento $(, $arg)*);
        cada_um!(@ $p, Pneus, pneus, $momento $(, $arg)*);
        cada_um!(@ $p, Aderencia, aderencia, $momento $(, $arg)*);
        cada_um!(@ $p, Boxes, boxes, $momento $(, $arg)*);
        cada_um!(@ $p, Pedidos, pedidos, $momento $(, $arg)*);
    }};
    (@ $p:ident, $quem:ident, $campo:ident, $momento:ident $(, $arg:expr)*) => {
        $p.chama(
            Quem::$quem,
            stringify!($momento),
            |c| &mut c.$campo,
            |c, p| c.$momento(p $(, $arg)*),
        )
    };
}

impl Conselheiros {
    /// O piloto, que vai `aqui` (volta e metros), queixou-se de um conselho sobre isto, ou do que uma curva
    /// acabou de lhe custar (nesta curva, se a disse): larga-se. `false`: não havia nenhum.
    pub(crate) fn larga(&mut self, topic: Topic, corner: Option<u8>, aqui: (u8, f32)) -> bool {
        self.prioridades.larga(topic, corner, aqui)
    }

    /// Onde o piloto perde tempo nas últimas voltas.
    pub(crate) fn onde_perde(&self) -> Option<Losses> {
        let c = &self.prioridades;
        self.rede.le(Quem::Prioridades, || c.onde_perde())?
    }

    /// A curva que ele ouviu há menos de uma volta que lhe custou tempo, e quanto (ms).
    pub(crate) fn acabou_de_perder(&self, p: &Pipeline) -> Option<(u8, f32)> {
        let c = &self.prioridades;
        self.rede.le(Quem::Prioridades, || c.acabou_de_perder(p))?
    }

    /// O que se pede agora na curva da prioridade (PT-PT), se se pode pedir.
    pub(crate) fn o_que_fazer(&self, p: &Pipeline) -> Option<String> {
        let c = &self.prioridades;
        self.rede.le(Quem::Prioridades, || c.o_que_fazer(p))?
    }

    /// Dos pneus, o que se mandou foi ter cuidado com a traseira, e não poupá-los.
    pub(crate) fn ordem_e_da_traseira(&self) -> bool {
        self.poupa_pneus.is_some_and(|p| p.traseira)
    }

    /// Este rebentou nesta sessão, e já não se chama.
    pub(crate) fn desligado(&self, quem: Quem) -> bool {
        self.rede.desligado(quem)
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
        self.arruma_quem_rebentou();
        if matches!(p, Packet::CarDamage(_)) {
            self.ver_pneus_novos();
        }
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
            k if e_resposta(k) => self.respondeu(m, now_ms),
            COMBUSTIVEL if asks_to_save_fuel(&m.text) => {
                self.conselheiros.ordens.fuel = true;
            }
            // "Cuidado com a traseira na saída" também é uma ordem: acelerar mais cedo ia contra ela.
            STINT if [SAVE_TYRES, REAR_TYRES].contains(&m.text.as_str()) => {
                self.ordem_dos_pneus(&m.text);
            }
            _ => {}
        }
        cada_um!(self, ouvida, m, now_ms);
    }

    /// A frase que ele cortou para perguntar diz-se do princípio: já conta como ouvida, mas a resposta que diz o
    /// mesmo, à espera da vez, era ouvi-lo duas vezes seguidas.
    pub(crate) fn ouviu_outra_vez(&mut self, m: &Message) {
        if e_resposta(&m.key) {
            return;
        }
        let fila = self.arbiter.pending().iter();
        let iguais = fila.filter(|x| e_resposta(&x.key) && x.text == m.text);
        let chaves: Vec<String> = iguais.map(|x| x.key.clone()).collect();
        for k in chaves {
            self.ja_ouvida(&k);
        }
    }

    /// O piloto já ouviu o mesmo que a frase com esta chave lhe ia dizer: sai da fila, e não volta a quem a
    /// criou.
    pub(crate) fn ja_ouvida(&mut self, chave: &str) {
        let vazia = Message::new(chave, Topic::Safety, Priority::Low, "", 0, 0);
        self.arbiter.push(vazia, &self.prefs);
    }

    /// O piloto ouviu uma ordem para estes pneus.
    fn ordem_dos_pneus(&mut self, texto: &str) {
        self.conselheiros.poupa_pneus = Some(PneusDeEntao {
            paragens: self.corrida.pit_stops,
            gasto: self.car_damage().and_then(pneu_mais_gasto),
            traseira: texto == REAR_TYRES,
        });
    }

    /// O que ele ouviu por perguntar pelos pneus é uma ordem que o engenheiro lhe ia dar agora, por si? Com o
    /// tema calado, ou uma leitura que em "só o essencial" não se diz, só respondeu.
    pub(crate) fn resposta_e_ordem(&self, texto: &str) -> bool {
        if !self.em_corrida() || ![SAVE_TYRES, REAR_TYRES].contains(&texto) {
            return false;
        }
        let mut fila = self.arbiter.pending().iter();
        if fila.any(|m| m.key == STINT && m.text == texto) {
            return true;
        }
        let pede = self
            .stint()
            .asks(&self.inicio_da_volta(self.volta_da_paragem()));
        let dizia = |c: StintCall| {
            c.text() == texto
                && !self.prefs.is_muted(Topic::Tyres)
                && (c == StintCall::SaveTyres || self.prefs.detail != Detail::Minimal)
        };
        pede.is_some_and(dizia)
    }

    /// Perguntou, e ouviu a resposta `m`. O que esperava pela vez para lhe dizer o mesmo já não se diz: conta
    /// como ouvido.
    fn respondeu(&mut self, m: &Message, now_ms: u64) {
        if !self.em_corrida() {
            return;
        }
        let ordem = self.resposta_e_ordem(&m.text);
        let voltas = fuel_laps_said(&m.text).is_some();
        let distancia = gap_said_ahead(&m.text);
        let mesmo = |x: &Message| match x.key.as_str() {
            STINT | DESGASTE => x.text == m.text,
            // (As voltas que o combustível dá, contadas de outro sítio, são o mesmo. O pedido para o poupar
            // também, dito de uma maneira ou da outra.)
            COMBUSTIVEL => {
                asks_to_save_fuel(&x.text) && asks_to_save_fuel(&m.text)
                    || voltas && fuel_laps_said(&x.text).is_some()
            }
            // A distância de agora para o mesmo carro.
            DISTANCIA => distancia.is_some() && gap_said_ahead(&x.text) == distancia,
            ANNOUNCE_KEY => x.text == m.text,
            _ => false,
        };
        let pendentes = self.arbiter.pending().iter();
        let esperavam: Vec<Message> = pendentes.filter(|x| mesmo(x)).cloned().collect();
        for x in esperavam {
            self.ja_ouvida(&x.key);
            self.conselheiros_ouvida(&x, now_ms);
        }
        if ordem {
            self.ordem_dos_pneus(&m.text);
        } else if [SAVE_TYRES, REAR_TYRES].contains(&m.text.as_str()) {
            // Só respondeu: se um dia for mesmo para dizer, diz-se.
            return;
        }
        if m.text == WORN && !self.pneus_gastos_agora() {
            // Já não são os pneus de que se falava: o aviso destes ainda está por dizer.
            return;
        }
        if m.text == WORN {
            self.car_health.claim_worn();
        }
        let volta = self.corrida.lap;
        if let Some((a_frente, g)) = distancia.and_then(|f| Some((f, self.distancia_para(f)?))) {
            self.especialistas.distancia_dita(volta, a_frente, g);
        }
        self.especialistas.respondido(&m.text, volta);
    }

    /// "Pneus gastos" é verdade destes: já passaram o limite, ou estão a uma ou duas voltas dele.
    fn pneus_gastos_agora(&self) -> bool {
        let gasto = self.car_damage().and_then(pneu_mais_gasto);
        gasto.is_some_and(|w| w >= WORN_PCT)
            || self.stint().asks(&self.inicio_da_volta(None)) == Some(StintCall::TyresWorn)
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
            ANNOUNCE_KEY | CONFIRM_KEY | SLIP_KEY => {}
            k if k.starts_with(CORNER_KEY) => {}
            LEVANTAR | CHEGA | SAIDA | PLANO_VOLTA | BOX => {}
            k if da_bateria(k) => {}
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
        // Os pedidos antes das boxes: "Box nesta volta." é o lembrete dele ou, se não pediu, a ordem.
        self.pergunta_a(Quem::Prioridades, chave, || {
            c.prioridades.ainda_serve(self, chave)
        })
        .or_else(|| self.pergunta_a(Quem::Energia, chave, || c.energia.ainda_serve(self, chave)))
        .or_else(|| self.pergunta_a(Quem::Pneus, chave, || c.pneus.ainda_serve(self, chave)))
        .or_else(|| {
            self.pergunta_a(Quem::Aderencia, chave, || {
                c.aderencia.ainda_serve(self, chave)
            })
        })
        .or_else(|| self.pergunta_a(Quem::Pedidos, chave, || c.pedidos.ainda_serve(self, chave)))
        .or_else(|| self.pergunta_a(Quem::Boxes, chave, || c.boxes.ainda_serve(self, chave)))
    }

    pub(crate) fn conselheiros_flashback(&mut self, volta: u8, d: f32) {
        let c = &mut self.conselheiros;
        if let Some((_, antes)) = c.poupava_pneus.take_if(|(n, _)| volta <= *n) {
            c.poupa_pneus = Some(antes);
        } else if let Some(p) = &mut c.poupa_pneus {
            // Os mesmos pneus, com menos voltas.
            p.gasto = None;
        }
        cada_um!(self, flashback, volta, d);
    }

    /// Sessão nova. O que a sombra já mediu fica por ler.
    pub(crate) fn conselheiros_sessao_nova(&mut self) {
        self.liga_todos();
        cada_um!(self, sessao_nova);
        self.conselheiros.ordens = Orders::default();
        (
            self.conselheiros.poupa_pneus,
            self.conselheiros.poupava_pneus,
        ) = (None, None);
        self.coach.set_race(None);
    }

    /// As ordens que ainda valem agora: poupar combustível até o piloto ouvir que já chega, poupar pneus
    /// até à paragem (um flashback para antes dela repõe-na).
    pub(crate) fn rever_ordens(&mut self) {
        let a_poupar = self.mandou_poupar_combustivel();
        let c = &mut self.conselheiros;
        c.ordens.fuel = a_poupar;
        if !a_poupar {
            c.ordens.lift.clear();
        }
        let paragens = self.corrida.pit_stops;
        c.ordens.tyres = c.poupa_pneus.is_some_and(|p| p.paragens == paragens);
    }

    /// As ordens em vigor e as que esperam na fila pela vez: um conselho que as contrariasse saía segundos antes
    /// delas.
    fn ordens_e_na_fila(&self) -> Orders {
        let mut o = self.conselheiros.ordens.clone();
        for m in self.arbiter.pending() {
            let texto = m.text.as_str();
            o.fuel |= m.key == COMBUSTIVEL && asks_to_save_fuel(texto);
            o.tyres |= m.key == STINT && [SAVE_TYRES, REAR_TYRES].contains(&texto);
        }
        o
    }

    /// Pneus menos gastos do que quando se mandou poupar são outros, mesmo que o jogo não conte uma paragem
    /// (com bandeira vermelha, ⚠️ por confirmar no jogo): a ordem era para os de antes.
    fn ver_pneus_novos(&mut self) {
        let Some(gasto) = self.car_damage().and_then(pneu_mais_gasto) else {
            return;
        };
        let volta = self.corrida.lap;
        let c = &mut self.conselheiros;
        let Some(p) = &mut c.poupa_pneus else {
            return;
        };
        if gasto < *p.gasto.get_or_insert(gasto) - NEW_SET_PCT {
            c.poupava_pneus = c.poupa_pneus.take().map(|antes| (volta, antes));
            self.coach.out_of_pits();
        }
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
