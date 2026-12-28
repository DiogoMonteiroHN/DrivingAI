//! Chamar o piloto às boxes por iniciativa do engenheiro: "Paramos na volta doze." duas voltas antes da volta
//! ideal do jogo, "Box nesta volta." nela, e outra vez a quem não parou e tem os pneus gastos. Em que voltas,
//! decide [`StopOrders`]; aqui vê-se onde é que se diz, e o que ele pediu manda mais: com uma paragem pedida
//! ouve o lembrete dela ([`crate::pedidos`]), e quem disse que fica em pista não ouve nada disto.
//!
//! São ordens do plano, não são segurança: passam pelo árbitro, esperam por um sítio onde caibam e caducam no
//! fim da volta.
//!
//! Quem de fora precisa de saber se o engenheiro manda parar pergunta por [`Boxes::le`]: se a conta rebentar, é
//! a chamada às boxes que se desliga, e não quem perguntou ([`super::rede`]).

use drivingai_engineer::car_health::WORN_PCT;
use drivingai_engineer::race_follow::RaceNow;
use drivingai_engineer::speech::corrida::{BOX_NESTA_VOLTA, PARAMOS_NA_VOLTA, com_numero};
use drivingai_engineer::stint::NEW_SET_PCT;
use drivingai_engineer::{Message, Priority, ShadowLine, Specialist, StopHeard, StopOrders, Topic};
use drivingai_telemetry_f1::{Event, Packet};

use super::{Conselheiro, Quem};
use crate::pedidos::{BOX, LEMBRETE, Pedidos, e_resposta};
use crate::{PLANO_CHUVA, PLANO_SC, PLANO_ULTIMA, Pipeline, REPETE, pneu_mais_gasto};

/// Chave de "Paramos na volta N.".
pub(crate) const PLANO_VOLTA: &str = "plano-volta";
/// Regra em sombra: a janela que o jogo dá em cada volta depois de uma paragem. ⚠️ Por confirmar no jogo se
/// passa a ser a da seguinte.
pub(crate) const JANELA_DEPOIS: &str = "paragem.janela_depois";
/// Regra em sombra: pneus novos sem o jogo contar uma paragem. ⚠️ Por confirmar no jogo se é o que acontece com a
/// bandeira vermelha.
pub(crate) const TROCA_SEM_PARAGEM: &str = "paragem.pneus_sem_paragem";
/// Validade (ms): mais do que uma volta. Sai antes se já não for verdade ([`Boxes::ainda_serve`]).
const VALE_MS: u64 = 180_000;
/// Quanto espera a ordem (ms) por um sítio onde caiba [nosso]: metade, mais ou menos, do que o carro demora a
/// passar [`LEMBRETE`]. Depois diz-se fora de uma curva, como as outras frases importantes.
const ATE_CABER_MS: u64 = 10_000;
/// Em que parte da volta se lê a janela para a sombra: já não é a de antes de ele passar a meta.
const MEIO_DA_VOLTA: f32 = 0.5;
/// Quanto tempo (ms) depois de as luzes se apagarem não se lhe diz em que volta se para [nosso]: vai no meio do
/// pelotão, e ainda faltam voltas.
const PARTIDA_MS: u64 = 30_000;

/// Um sítio da corrida: a volta e os metros.
type Sitio = (u8, f32);

#[derive(Debug, Default)]
pub(crate) struct Boxes {
    regra: StopOrders,
    /// Onde recebeu pneus novos sem o jogo contar uma paragem. Para quem o chama às boxes já parou.
    trocas: Vec<Sitio>,
    /// O desgaste (%) do mais gasto, visto em pista com estas paragens feitas.
    visto: Option<(u8, f32)>,
    /// Paragens que o jogo contava no último pacote das voltas.
    contadas: u8,
    /// Quando as luzes se apagaram (a partida, ou outra depois de uma bandeira vermelha).
    luzes_ms: Option<u64>,
    /// Onde se calou "Janela de paragem aberta." a primeira vez, por ele ir ouvir a ordem.
    calou_a_janela: Option<Sitio>,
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
    /// [`Pipeline::corrida_com_trocas`]: para quem o chama às boxes, trocar de pneus é parar.
    fn corrida(&self, p: &Pipeline) -> RaceNow {
        let trocas = u8::try_from(self.trocas.len()).unwrap_or(u8::MAX);
        RaceNow {
            pit_stops: p.corrida.pit_stops.saturating_add(trocas),
            ..p.corrida
        }
    }

    /// O que diz a regra, para quem não é este conselheiro. `None`: está desligado, ou rebentou agora.
    fn le<T>(&self, p: &Pipeline, f: impl FnOnce(&StopOrders, &RaceNow) -> T) -> Option<T> {
        let rede = &p.conselheiros.rede;
        rede.le(Quem::Boxes, || f(&self.regra, &self.corrida(p)))
    }

    /// O engenheiro pode chamá-lo agora: está em corrida e em pista, ele não pediu outra coisa, e há como o
    /// dizer. (`pedidos` à parte: pode ser ele quem pergunta.)
    pub(crate) fn manda(&self, p: &Pipeline, pedidos: &Pedidos) -> bool {
        p.em_corrida()
            && !p.conselheiros.desligado(Quem::Boxes)
            && !pedidos.pediu_paragem()
            && !pedidos.fica_em(&self.corrida(p))
            && !p.prefs.is_muted(Topic::Tyres)
            && p.pode_parar()
            && p.gravadas.can_say(BOX_NESTA_VOLTA)
    }

    /// Manda parar nesta volta, mesmo que ele já o tenha ouvido.
    pub(crate) fn manda_parar(&self, p: &Pipeline, pedidos: &Pedidos) -> bool {
        let manda = self.le(p, |regra, c| regra.box_this_lap(c, gastos(p)));
        manda == Some(true) && self.manda(p, pedidos)
    }

    /// A volta em que o engenheiro o manda parar: esta, ou a ideal que ainda está para vir.
    pub(crate) fn volta(&self, p: &Pipeline, pedidos: &Pedidos) -> Option<u8> {
        let volta = p.corrida.lap;
        if self.manda_parar(p, pedidos) {
            return Some(volta);
        }
        let (ideal, _) = self.janela(p)?;
        (ideal > volta && self.manda(p, pedidos)).then_some(ideal)
    }

    /// "Janela de paragem aberta." não se diz a quem ouve a ordem, nem a quem já a ouviu.
    pub(crate) fn em_vez_da_janela(&self, p: &Pipeline, pedidos: &Pedidos) -> bool {
        self.le(p, |regra, c| regra.was_ordered(c)) == Some(true) || self.manda(p, pedidos)
    }

    /// "Janela de paragem aberta." calou-se aqui, porque ele ia ouvir a ordem.
    pub(crate) fn cala_a_janela(&mut self, volta: u8, m: f32) {
        self.calou_a_janela.get_or_insert((volta, m));
    }

    /// Já se calou uma vez. Se entretanto ele disse que fica em pista, já não se lhe diz: era falar-lhe outra vez
    /// do que ele acabou de recusar.
    pub(crate) fn janela_calada(&self) -> bool {
        self.calou_a_janela.is_some()
    }

    /// A janela da paragem que falta fazer ([`StopOrders::window`]).
    pub(crate) fn janela(&self, p: &Pipeline) -> Option<(u8, u8)> {
        self.le(p, |regra, c| regra.window(c))?
    }

    /// Acabou de ouvir (ou vai ouvir) que é agora que se para: falar-lhe de uma volta que está para vir era o
    /// contrário.
    fn para_ja(p: &Pipeline) -> bool {
        p.corrida.safety_car == 1
            || [PLANO_SC, PLANO_CHUVA]
                .iter()
                .any(|k| p.arbiter.waiting(k) || p.ouviu_nesta_volta(k))
    }

    /// Voltou à pista com pneus claramente menos gastos, e o jogo não contou nenhuma paragem: com a bandeira
    /// vermelha pode ser assim (⚠️ por confirmar no jogo). Mandar parar quem acabou de receber pneus novos era o
    /// contrário do que lhe serve.
    fn ver_troca(&mut self, p: &mut Pipeline) {
        let c = p.corrida;
        // (Antes da partida ainda se escolhem os pneus, nas boxes o jogo ainda pode contá-la, e a meio de um
        // flashback o desgaste desce sem se trocar nada.)
        let corre = p.is_race() && (p.arrancou || c.lap >= 2);
        if !corre || c.in_pits || p.a_voltar_atras {
            return;
        }
        let Some(gasto) = p.car_damage().and_then(pneu_mais_gasto) else {
            return;
        };
        let antes = self.visto.filter(|v| v.0 == c.pit_stops).map(|v| v.1);
        self.visto = Some((c.pit_stops, gasto));
        if let Some(antes) = antes.filter(|a| gasto < a - NEW_SET_PCT) {
            self.trocas.push((c.lap, p.distancia_volta));
            p.para_sombra(
                ShadowLine::new(c.lap, TROCA_SEM_PARAGEM, "")
                    .value("antes_pct", antes)
                    .value("agora_pct", gasto)
                    .value("paragens", c.pit_stops.into())
                    .value("vermelha", u8::from(p.vermelha.is_some()).into()),
            );
        }
    }

    /// O jogo só contou a paragem depois de o carro voltar à pista: é a mesma troca, e não duas.
    fn ver_contada(&mut self, c: &RaceNow) {
        if c.pit_stops > self.contadas {
            self.trocas
                .retain(|&(volta, _)| volta.saturating_add(1) < c.lap);
        }
        self.contadas = c.pit_stops;
    }

    /// Depois de uma paragem, uma vez por volta: a janela que o jogo dá, e se as ordens contavam com ela.
    fn medir(&mut self, p: &mut Pipeline) {
        let c = self.corrida(p);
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
                .value("paragens", p.corrida.pit_stops.into())
                .value("parou_na", parou)
                .value("vale", u8::from(vale).into()),
        );
    }
}

impl Conselheiro for Boxes {
    fn pacote(&mut self, p: &mut Pipeline, pacote: &Packet, now_ms: u64) {
        match pacote {
            Packet::CarDamage(_) => self.ver_troca(p),
            Packet::Event(e) if matches!(e.event, Event::LightsOut) => {
                self.luzes_ms = Some(now_ms);
            }
            _ => {}
        }
    }

    fn progresso(&mut self, p: &mut Pipeline, now_ms: u64) {
        self.ver_contada(&p.corrida);
        let corrida = self.corrida(p);
        self.regra.update(&corrida);
        self.medir(p);
        // Na partida, não. E na volta 1 ainda não se sabe onde ele trava, para a frase não calhar em cima disso:
        // espera pela meta, se ainda vai a tempo.
        let agora_mesmo = |t| now_ms.saturating_sub(t) < PARTIDA_MS;
        let na_partida = self.luzes_ms.is_some_and(agora_mesmo);
        let cedo = |n: u8| na_partida || corrida.lap == 1 && n > 2;
        let volta = self.regra.announce(&corrida);
        let volta =
            volta.filter(|&n| !cedo(n) && !p.arbiter.waiting(PLANO_VOLTA) && !Self::para_ja(p));
        let agora = p.parte_da_volta().is_some_and(|x| LEMBRETE.contains(&x))
            && self.regra.box_this_lap(&corrida, gastos(p))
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
                Some((n, _)) if m.text == com_numero(PARAMOS_NA_VOLTA, n) => StopHeard::Asked(n),
                _ => return,
            },
            _ => return,
        };
        let corrida = self.corrida(p);
        self.regra.heard(&corrida, p.distancia_volta, ouviu);
        // Ouviu-o de uma maneira: a outra, que esperava pela vez, era a mesma frase segundos depois.
        let mut fila = p.arbiter.pending().iter();
        if let Some(k) = fila.find(|x| x.text == m.text).map(|x| x.key.clone()) {
            p.ja_ouvida(&k);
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
                    .is_some_and(|n| self.regra.still_on(&self.corrida(p), n))
                    && self.manda(p, pedidos)
                    && !Self::para_ja(p),
            ),
            _ => None,
        }
    }

    fn flashback(&mut self, _p: &mut Pipeline, volta: u8, d: f32) {
        self.regra.on_flashback(volta, d);
        self.medida = self.medida.filter(|&n| n < volta);
        // O que veio depois não aconteceu, e o desgaste volta a ler-se.
        let antes = |s: &Sitio| *s <= (volta, d);
        self.trocas.retain(antes);
        self.calou_a_janela = self.calou_a_janela.filter(antes);
        self.visto = None;
    }
}

impl Pipeline {
    /// O que o jogo diz da corrida, com as trocas de pneus que ele não contou como paragens.
    pub(crate) fn corrida_com_trocas(&self) -> RaceNow {
        self.conselheiros.boxes.corrida(self)
    }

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
        let (pedidos, boxes) = (&self.conselheiros.pedidos, &self.conselheiros.boxes);
        let c = self.corrida_com_trocas();
        c.pit_stops == 0 && c.window_ends_this_lap() && !pedidos.recusa_a_ultima(&c)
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
