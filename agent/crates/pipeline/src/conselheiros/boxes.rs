//! Chamar o piloto às boxes por iniciativa do engenheiro: "Paramos na volta doze." duas voltas antes da volta
//! ideal do jogo, "Box nesta volta." nela, e outra vez a quem não parou e tem os pneus gastos. Em que voltas,
//! decide [`StopOrders`]; aqui vê-se onde é que se diz, e o que ele pediu manda mais: com uma paragem pedida
//! ouve o lembrete dela ([`crate::pedidos`]), e quem disse que fica em pista não ouve nada disto.
//!
//! São ordens do plano, não são segurança: passam pelo árbitro, esperam por um sítio onde caibam e caducam no
//! fim da volta.

use drivingai_engineer::car_health::WORN_PCT;
use drivingai_engineer::speech::corrida::{BOX_NESTA_VOLTA, PARAMOS_NA_VOLTA, com_numero};
use drivingai_engineer::{Message, Priority, ShadowLine, Specialist, StopHeard, StopOrders, Topic};

use super::Conselheiro;
use crate::pedidos::{BOX, LEMBRETE, Pedidos, e_resposta};
use crate::{PLANO_CHUVA, PLANO_SC, PLANO_ULTIMA, Pipeline, REPETE, pneu_mais_gasto};

/// Chave de "Paramos na volta N.".
pub(crate) const PLANO_VOLTA: &str = "plano-volta";
/// Regra em sombra: a janela que o jogo dá em cada volta depois de uma paragem. ⚠️ Por confirmar no jogo se
/// passa a ser a da seguinte.
pub(crate) const JANELA_DEPOIS: &str = "paragem.janela_depois";
/// Validade (ms): mais do que uma volta. Sai antes se já não for verdade ([`Boxes::ainda_serve`]).
const VALE_MS: u64 = 180_000;
/// Quanto espera a ordem (ms) por um sítio onde caiba [nosso]: metade, mais ou menos, do que o carro demora a
/// passar [`LEMBRETE`]. Depois diz-se fora de uma curva, como as outras frases importantes.
const ATE_CABER_MS: u64 = 10_000;
/// Em que parte da volta se lê a janela para a sombra: já não é a de antes de ele passar a meta.
const MEIO_DA_VOLTA: f32 = 0.5;

#[derive(Debug, Default)]
pub(crate) struct Boxes {
    regra: StopOrders,
    /// A volta de que fala a última "Paramos na volta N." que se entregou.
    a_dizer: Option<u8>,
    /// A última volta que se mediu na sombra.
    medida: Option<u8>,
}

/// Os pneus já passaram o limite de gastos.
fn gastos(p: &Pipeline) -> bool {
    let pior = p.car_damage().and_then(pneu_mais_gasto);
    pior.is_some_and(|w| w >= WORN_PCT)
}

impl Boxes {
    /// O engenheiro pode chamá-lo agora: está em corrida e em pista, ele não pediu outra coisa, e há como o
    /// dizer. (`pedidos` à parte: pode ser ele quem pergunta.)
    pub(crate) fn manda(&self, p: &Pipeline, pedidos: &Pedidos) -> bool {
        p.em_corrida()
            && !p.conselheiros.desligado(super::Quem::Boxes)
            && !pedidos.pediu_paragem()
            && !pedidos.fica_em(p.corrida.lap)
            && !p.prefs.is_muted(Topic::Tyres)
            && p.pode_parar()
            && p.gravadas.can_say(BOX_NESTA_VOLTA)
    }

    /// Manda parar nesta volta, mesmo que ele já o tenha ouvido.
    pub(crate) fn manda_parar(&self, p: &Pipeline, pedidos: &Pedidos) -> bool {
        self.regra.box_this_lap(&p.corrida, gastos(p)) && self.manda(p, pedidos)
    }

    /// A volta em que o engenheiro o manda parar: esta, ou a ideal que ainda está para vir.
    pub(crate) fn volta(&self, p: &Pipeline, pedidos: &Pedidos) -> Option<u8> {
        let volta = p.corrida.lap;
        if self.manda_parar(p, pedidos) {
            return Some(volta);
        }
        let (ideal, _) = self.regra.window(&p.corrida)?;
        (ideal > volta && self.manda(p, pedidos)).then_some(ideal)
    }

    /// "Janela de paragem aberta." não se diz a quem ouve a ordem, nem a quem já a ouviu.
    pub(crate) fn em_vez_da_janela(&self, p: &Pipeline, pedidos: &Pedidos) -> bool {
        self.regra.was_ordered(&p.corrida) || self.manda(p, pedidos)
    }

    /// A janela da paragem que falta fazer ([`StopOrders::window`]).
    pub(crate) fn janela(&self, p: &Pipeline) -> Option<(u8, u8)> {
        self.regra.window(&p.corrida)
    }

    /// Acabou de ouvir (ou vai ouvir) que é agora que se para: falar-lhe de uma volta que está para vir era o
    /// contrário.
    fn para_ja(p: &Pipeline) -> bool {
        p.corrida.safety_car == 1
            || [PLANO_SC, PLANO_CHUVA]
                .iter()
                .any(|k| p.arbiter.waiting(k) || p.ouviu_nesta_volta(k))
    }

    /// Depois de uma paragem, uma vez por volta: a janela que o jogo dá, e se as ordens contavam com ela.
    fn medir(&mut self, p: &mut Pipeline) {
        let c = p.corrida;
        if c.pit_stops == 0 || self.medida == Some(c.lap) || !p.em_corrida() {
            return;
        }
        if p.parte_da_volta().is_none_or(|x| x < MEIO_DA_VOLTA) {
            return;
        }
        self.medida = Some(c.lap);
        let vale = self.regra.window(&c).is_some();
        let parou = self.regra.last_stop().map_or(f32::NAN, f32::from);
        p.para_sombra(
            ShadowLine::new(c.lap, JANELA_DEPOIS, "")
                .value("ideal", c.pit_window.0.into())
                .value("ultima", c.pit_window.1.into())
                .value("paragens", c.pit_stops.into())
                .value("parou_na", parou)
                .value("vale", u8::from(vale).into()),
        );
    }
}

impl Conselheiro for Boxes {
    fn progresso(&mut self, p: &mut Pipeline, now_ms: u64) {
        self.regra.update(&p.corrida);
        self.medir(p);
        let volta = self.regra.announce(&p.corrida);
        let volta = volta.filter(|_| !p.arbiter.waiting(PLANO_VOLTA) && !Self::para_ja(p));
        let agora = p.parte_da_volta().is_some_and(|x| LEMBRETE.contains(&x))
            && self.regra.box_this_lap(&p.corrida, gastos(p))
            && !p.sabe_que_para_nesta_volta();
        if volta.is_none() && !agora || !self.manda(p, &p.conselheiros.pedidos) {
            return;
        }
        let nova = |chave, prioridade, texto: String| {
            Message::new(chave, Topic::Tyres, prioridade, texto, now_ms, VALE_MS)
                .by(Specialist::Strategist)
        };
        if let Some(n) = volta {
            let texto = com_numero(PARAMOS_NA_VOLTA, n);
            if p.gravadas.can_say(&texto) {
                self.a_dizer = Some(n);
                let m = nova(PLANO_VOLTA, Priority::Normal, texto).off_budget();
                p.arbiter.push(m, &p.prefs);
            }
        }
        if agora {
            let m = nova(BOX, Priority::High, BOX_NESTA_VOLTA.into()).when_it_fits(ATE_CABER_MS);
            p.arbiter.push(m, &p.prefs);
        }
    }

    fn ouvida(&mut self, p: &mut Pipeline, m: &Message, _now_ms: u64) {
        if !p.em_corrida() || m.key == REPETE {
            return;
        }
        let pediu = p.conselheiros.pedidos.pediu_paragem();
        let ouviu = match m.key.as_str() {
            PLANO_ULTIMA => StopHeard::Told,
            BOX if !pediu => StopHeard::Order,
            _ if m.text == BOX_NESTA_VOLTA => StopHeard::Told,
            PLANO_VOLTA => match self.a_dizer {
                Some(n) => StopHeard::Lap(n),
                None => return,
            },
            // Perguntou quando se para, e ficou a saber.
            k if e_resposta(k) && !pediu => match self.janela(p) {
                Some((n, _)) if m.text == com_numero(PARAMOS_NA_VOLTA, n) => StopHeard::Lap(n),
                _ => return,
            },
            _ => return,
        };
        self.regra.heard(&p.corrida, p.distancia_volta, ouviu);
        // Ouviu-o de uma maneira: a outra, que esperava pela vez, era a mesma frase segundos depois.
        if m.text == BOX_NESTA_VOLTA {
            let mut fila = p.arbiter.pending().iter();
            if let Some(k) = fila.find(|x| x.text == m.text).map(|x| x.key.clone()) {
                p.ja_ouvida(&k);
            }
        }
    }

    fn por_ouvir(&mut self, _p: &mut Pipeline, m: &Message) {
        // Foi cortada a meio e já não se diz outra vez: afinal não o soube.
        if m.is_repeat() {
            match m.key.as_str() {
                BOX | PLANO_ULTIMA => self.regra.unheard(true),
                PLANO_VOLTA => self.regra.unheard(false),
                _ => {}
            }
        }
    }

    fn ainda_serve(&self, p: &Pipeline, chave: &str) -> Option<bool> {
        let pedidos = &p.conselheiros.pedidos;
        match chave {
            // (Com uma paragem pedida é o lembrete dela, e já respondeu por ele quem o deu.)
            BOX => Some(
                self.manda_parar(p, pedidos)
                    && p.parte_da_volta().is_some_and(|x| x <= *LEMBRETE.end())
                    && !p.ouviu_nesta_volta(PLANO_ULTIMA),
            ),
            PLANO_VOLTA => Some(
                self.a_dizer
                    .is_some_and(|n| self.regra.still_on(&p.corrida, n))
                    && self.manda(p, pedidos)
                    && !Self::para_ja(p),
            ),
            _ => None,
        }
    }

    fn flashback(&mut self, _p: &mut Pipeline, volta: u8, d: f32) {
        self.regra.on_flashback(volta, d);
        self.medida = self.medida.filter(|&n| n < volta);
    }
}

impl Pipeline {
    /// A volta em que ele para: a que pediu ou, se não pediu nada, a da ordem do engenheiro.
    pub(crate) fn volta_da_paragem(&self) -> Option<u8> {
        let c = &self.conselheiros;
        c.pedidos
            .volta_em_que_para(self.corrida.lap)
            .or_else(|| c.boxes.volta(self, &c.pedidos))
    }

    /// Já se disse (ou vai dizer-se) que é nesta volta que se para: a última da janela, a que o piloto pediu ou
    /// a da ordem do engenheiro.
    pub(crate) fn para_nesta_volta(&self) -> bool {
        let c = &self.corrida;
        let (pedidos, boxes) = (&self.conselheiros.pedidos, &self.conselheiros.boxes);
        c.pit_stops == 0 && c.window_ends_this_lap() && !pedidos.fica_em(c.lap)
            || pedidos.para_em(c.lap)
            || boxes.manda_parar(self, pedidos)
    }

    /// Nesta volta já ouviu que era para parar nela, ou está à espera da vez para se lhe dizer, venha de onde
    /// vier: não se lhe diz duas vezes.
    pub(crate) fn sabe_que_para_nesta_volta(&self) -> bool {
        let volta = self.corrida.lap;
        let mesma = |chave: &str, texto: &str| chave == PLANO_ULTIMA || texto == BOX_NESTA_VOLTA;
        self.arbiter
            .pending()
            .iter()
            .any(|m| mesma(&m.key, &m.text))
            || self
                .said
                .iter()
                .rev()
                .take_while(|s| s.lap == volta)
                .any(|s| mesma(&s.key, &s.text))
    }
}
