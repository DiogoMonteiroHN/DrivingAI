//! O que o piloto pede ao rádio: perguntas sobre a corrida, "box", queixas, "repete" e o que quer que o
//! engenheiro mude. O texto percebe-se em [`drivingai_engineer::voice_request`] e as respostas fazem-se
//! em [`drivingai_engineer::answers`]; aqui juntam-se os factos, guarda-se a paragem que ele pediu e
//! lembra-se dela na volta certa.
//!
//! Sem ele pedir nada, quem o chama às boxes é o engenheiro ([`crate::conselheiros`], as boxes). Com uma
//! paragem pedida manda o que ele disse, e quem disse que fica em pista não é chamado.
//!
//! A um pedido responde-se sempre com voz. Enquanto a resposta a uma pergunta espera por uma reta, os
//! factos dela continuam a ler-se: o que se ouve é o de agora.
//!
//! **A app não mexe no jogo:** a paragem pede-a o piloto, no jogo.

use std::ops::RangeInclusive;

use drivingai_engineer::answers::{self, Answer, Facts, Stop};
use drivingai_engineer::arbiter::CORNER_KEY;
use drivingai_engineer::car_health::FuelState;
use drivingai_engineer::priorities::{ANNOUNCE_KEY, SLIP_KEY};
use drivingai_engineer::race_follow::RaceNow;
use drivingai_engineer::speech::corrida::{BOX_NESTA_VOLTA, VER_PAINEL};
use drivingai_engineer::stint::{REAR_TYRES, SAVE_MIN_LAPS};
use drivingai_engineer::voice_request::{self, NOT_UNDERSTOOD, Question, StopLap, VoiceRequest};
use drivingai_engineer::{
    Gap, Lingua, Message, PrefChange, Priority, Specialist, Stint, StintCall, Topic,
};
use drivingai_telemetry_f1::Packet;

use crate::conselheiros::{Conselheiro, LEVANTAR, PLANO_VOLTA, Quem};
use crate::especialistas::{DESGASTE, STINT, TEMPERATURA, vizinhos};
use crate::{
    FOLGA_RESPOSTA_MS, Game, PLANO_CHUVA, PLANO_JANELA, PLANO_SC, PLANO_ULTIMA, Pipeline,
    REPEAT_TTL_MS, REPETE, SessionPhase, lap_before, painel, pneu_mais_gasto,
};

mod assuntos;

/// Princípio da chave de uma resposta. Cada assunto tem a sua ([`chave`]): a dois pedidos seguidos
/// responde-se aos dois.
pub(crate) const RESPOSTA: &str = "voice_reply";
/// Chave do que se diz a quem fala sem haver quem o ouça.
const SEM_OUVINTE: &str = "voice_reply.no_listener";
/// Chave de "Box nesta volta.": o lembrete da paragem que ele pediu ou, sem pedido, a ordem do engenheiro.
pub(crate) const BOX: &str = "pedido.box";

/// Em que parte da volta se lembra a paragem [nosso]: já perto das boxes, e ainda a tempo. Depois disto,
/// "box" é para a volta seguinte.
pub(crate) const LEMBRETE: RangeInclusive<f32> = 0.60..=0.85;
/// Quanto tempo (ms) depois do pedido, no mínimo.
const DEPOIS_DO_PEDIDO_MS: u64 = 20_000;
/// De quanto em quanto tempo (ms) se leem outra vez os factos de uma resposta à espera.
const LER_OUTRA_VEZ_MS: u64 = 500;
/// Quantas mudanças do que ele quer se guardam, para um flashback as desfazer.
const MAX_MUDANCAS: usize = 16;

/// Quando é que ele quer parar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Quando {
    /// "Box."
    Ja,
    /// "Box na próxima volta."
    NaSeguinte,
    /// "Vou parar na volta doze."
    Numa(StopLap),
    /// "Vou parar."
    SemDizer,
}

/// Que volta da janela de paragem ele espera.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Janela {
    Ideal,
    Ultima,
}

/// A paragem que o piloto pediu. Vale na volta `alvo` e, se ele não parou, na seguinte.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Parar {
    alvo: u8,
    /// É uma volta da janela de paragem: se o jogo a mudar entretanto, muda com ela.
    janela: Option<Janela>,
    /// Quando o pediu.
    ms: u64,
}

/// Disse que fica em pista.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Fica {
    /// "Mais uma volta": só nesta.
    Nesta(u8),
    /// "Não vou parar": até pedir uma paragem.
    AteMudar,
}

/// O que ele quer fazer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
struct Vontade {
    parar: Option<Parar>,
    fica: Option<Fica>,
}

/// O que ele queria antes de mudar, e onde é que mudou.
#[derive(Debug, Clone, Copy)]
struct Mudanca {
    volta: u8,
    m: f32,
    antes: Vontade,
}

/// De que é uma resposta.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Assunto {
    Pergunta(Question),
    /// "Box", "afinal não": uma responde à outra, e nada mais as substitui.
    Paragem,
    Outro,
}

/// Uma resposta dada, e o que o ecrã mostra com ela.
#[derive(Debug, Clone)]
struct Resposta {
    assunto: Assunto,
    a: Answer,
}

#[derive(Debug, Default)]
pub(crate) struct Pedidos {
    quer: Vontade,
    /// As últimas mudanças, para um flashback as desfazer.
    mudancas: Vec<Mudanca>,
    nas_boxes: bool,
    /// Paragens feitas, no último pacote ([`Pipeline::corrida_com_trocas`]).
    paragens: u8,
    /// A última resposta de cada assunto.
    respostas: Vec<Resposta>,
    lidos_ms: u64,
    /// Do último pacote das voltas: as distâncias, o lugar e o tempo da última volta (0: não se sabe).
    a_frente: Option<Gap>,
    atras: Option<Gap>,
    lugar: u8,
    ultima_ms: u32,
    /// Compostos (categoria, real, visual) dos jogos de pneus que ele já usou, pela ordem.
    compostos: Vec<(u8, u8)>,
    /// O jogo deu uma janela de paragem nesta corrida: conta com uma paragem.
    houve_janela: bool,
    /// Já ouviu até ao fim, nesta sessão, que o ecrã diz porque é que ninguém o ouve.
    sabe_que_nao_ouvem: bool,
    /// O que se leu para responder aos outros assuntos (danos, chuva, penalizações…).
    colhido: assuntos::Colhido,
}

/// O que se vê na janela antes de parar: só o que o jogo diz, sem conselho (F1 25, em corrida).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Paragem {
    /// A volta em que o piloto pediu para parar.
    pub pedida: Option<u8>,
    /// A janela de paragem do jogo (volta ideal, última), da paragem que falta fazer.
    pub janela: Option<(u8, u8)>,
    /// Compostos já usados, sem repetir ("macio", "medio", "duro", "intermedio", "chuva").
    pub compostos: Vec<&'static str>,
    /// Só usou um composto de seco e a regra dos dois compostos aplica-se.
    pub falta_composto: bool,
    /// Desgaste (%) do pneu mais gasto e qual é ("fe", "fd", "te" ou "td": frente ou trás, esquerda ou
    /// direita).
    pub gasto: Option<(&'static str, u8)>,
    /// Dano (%) na asa da frente, do lado pior.
    pub dano_asa: Option<u8>,
    /// A asa da frente de agora, e a que fica na próxima paragem.
    pub asa: Option<u8>,
    pub proxima_asa: Option<f32>,
}

fn chave(assunto: Assunto) -> &'static str {
    let q = match assunto {
        Assunto::Outro => return RESPOSTA,
        Assunto::Paragem => return "voice_reply.box",
        Assunto::Pergunta(q) => q,
    };
    match q {
        Question::Fuel => "voice_reply.fuel",
        Question::GapAhead => "voice_reply.gap_ahead",
        Question::GapBehind => "voice_reply.gap_behind",
        Question::LastLap => "voice_reply.last_lap",
        Question::BestLap => "voice_reply.best_lap",
        Question::PitWindow => "voice_reply.pit_window",
        Question::Tyres => "voice_reply.tyres",
        Question::TyresLast => "voice_reply.tyres_last",
        Question::Battery => "voice_reply.battery",
        Question::WhereLosing => "voice_reply.where_losing",
        Question::Race => "voice_reply.race",
        Question::Other(s) => assuntos::chave(s),
    }
}

/// Esta chave é a da resposta a um pedido do piloto: ouve-se mesmo depois de um flashback, e não é uma
/// ordem nova.
pub(crate) fn e_resposta(chave: &str) -> bool {
    chave.starts_with(RESPOSTA)
}

/// Uma resposta que é só uma frase: o ecrã mostra o que se ouve.
fn so(frase: impl Into<String>) -> Answer {
    Answer {
        say: frase.into(),
        screen: String::new(),
    }
}

/// O que o ecrã mostra quando os pedidos por voz param por um erro.
fn pedidos_pararam(l: Lingua) -> &'static str {
    match l {
        Lingua::PtPt => {
            "Os pedidos por voz pararam por um erro e voltam na próxima sessão. Se pediste uma paragem, já não \
             ta lembro. «Fico em pista» ainda funciona. Os avisos continuam."
        }
        Lingua::PtBr => {
            "Os pedidos por voz pararam por um erro e voltam na próxima sessão. Se você pediu uma parada, não \
             vou mais lembrar. «Fico na pista» ainda funciona. Os avisos continuam."
        }
        Lingua::EsEs => {
            "Las peticiones por voz se han parado por un error y vuelven en la próxima sesión. Si pediste una \
             parada, ya no te la recordaré. «Me quedo en pista» todavía funciona. Los avisos siguen."
        }
        Lingua::EnGb => {
            "Voice requests have stopped because of an error and will be back in the next session. If you asked \
             for a stop, I will not remind you. \"Stay out\" still works. The warnings carry on."
        }
    }
}

/// Conselhos de ritmo e de pneus, onde levantar o pé e o que uma curva acabou de custar: não se dizem na volta
/// em que ele para. (A volta de saída é depois da paragem.)
fn de_ritmo_ou_pneus(chave: &str) -> bool {
    let chaves = [
        ANNOUNCE_KEY,
        SLIP_KEY,
        STINT,
        DESGASTE,
        TEMPERATURA,
        LEVANTAR,
        "duelo",
    ];
    chave.starts_with(CORNER_KEY) || chaves.contains(&chave)
}

impl Pedidos {
    /// É nesta volta que ele para?
    pub(crate) fn para_em(&self, volta: u8) -> bool {
        self.quer
            .parar
            .is_some_and(|q| volta.wrapping_sub(q.alvo) <= 1)
    }

    /// Na volta `volta`: aquela em que ele disse que para. (Se já passou e não parou, é nesta.)
    pub(crate) fn volta_em_que_para(&self, volta: u8) -> Option<u8> {
        let q = self.quer.parar?;
        Some(if lap_before(q.alvo, volta) {
            volta
        } else {
            q.alvo
        })
    }

    /// Pediu uma paragem que ainda não fez.
    pub(crate) fn pediu_paragem(&self) -> bool {
        self.quer.parar.is_some()
    }

    /// Disse que nesta volta fica em pista. "Não vou parar" era sobre a paragem que faltava então: feita uma, já
    /// não vale (também com os pedidos parados, em que ninguém o apaga). `c`: [`Pipeline::corrida_com_trocas`].
    pub(crate) fn fica_em(&self, c: &RaceNow) -> bool {
        match self.quer.fica {
            Some(Fica::Nesta(v)) => v == c.lap,
            Some(Fica::AteMudar) => c.pit_stops <= self.paragens,
            None => false,
        }
    }

    /// Disse que não para, em nenhuma volta, e ainda vale.
    fn nao_para(&self, c: &RaceNow) -> bool {
        self.quer.fica == Some(Fica::AteMudar) && self.fica_em(c)
    }

    /// Pediu uma volta que ainda está para vir.
    pub(crate) fn para_depois(&self, volta: u8) -> bool {
        self.quer.parar.is_some_and(|q| lap_before(volta, q.alvo))
    }

    /// "Última volta da janela: para nesta volta." ia contra o que ele disse: fica em pista, ou para mais à
    /// frente.
    pub(crate) fn recusa_a_ultima(&self, c: &RaceNow) -> bool {
        self.fica_em(c) || self.para_depois(c.lap)
    }

    /// O que se guarda dos pedidos que rebentaram: só que ele não vai parar, se o disse.
    pub(crate) fn so_se_fica(&self) -> Option<Self> {
        (self.quer.fica == Some(Fica::AteMudar)).then(|| Self {
            quer: Vontade {
                parar: None,
                ..self.quer
            },
            paragens: self.paragens,
            ..Self::default()
        })
    }

    /// Passa a querer isto, aqui.
    fn muda(&mut self, volta: u8, m: f32, quer: Vontade) {
        let antes = std::mem::replace(&mut self.quer, quer);
        if antes == quer {
            return;
        }
        if self.mudancas.len() >= MAX_MUDANCAS {
            self.mudancas.remove(0);
        }
        self.mudancas.push(Mudanca { volta, m, antes });
    }

    /// A paragem que pediu ainda está por fazer.
    fn ainda_quer(&self, p: &Pipeline) -> bool {
        let volta = p.corrida.lap;
        (self.para_depois(volta) || self.para_em(volta)) && p.pode_parar()
    }

    /// Está na altura de lhe lembrar a paragem, e ainda não se lhe lembrou nesta volta?
    fn lembra(&self, p: &Pipeline, now_ms: u64) -> bool {
        self.quer.parar.is_some_and(|q| {
            self.para_em(p.corrida.lap)
                && now_ms >= q.ms.saturating_add(DEPOIS_DO_PEDIDO_MS)
                && p.parte_da_volta().is_some_and(|x| LEMBRETE.contains(&x))
        }) && !p.sabe_que_para_nesta_volta()
            // Primeiro o que lhe responde.
            && !p.arbiter.waiting(chave(Assunto::Paragem))
            && p.gravadas.can_say(BOX_NESTA_VOLTA)
    }

    /// O jogo mudou a janela enquanto ele esperava por ela.
    fn segue_a_janela(&mut self, p: &Pipeline) {
        let volta = p.corrida.lap;
        if let Some(q) = &mut self.quer.parar
            && let Some(qual) = q.janela
            && lap_before(volta, q.alvo)
            && let Some(nova) = p.volta_da_janela(qual)
        {
            q.alvo = nova;
        }
    }

    /// As respostas a perguntas que esperam por uma reta dizem o que há agora.
    fn ler_outra_vez(&mut self, p: &mut Pipeline) {
        let pergunta = |r: &Resposta| matches!(r.assunto, Assunto::Pergunta(_));
        let espera = |r: &Resposta| pergunta(r) && p.arbiter.waiting(chave(r.assunto));
        if !self.respostas.iter().any(espera) {
            return;
        }
        let f = self.factos(p);
        for r in &mut self.respostas {
            let (Assunto::Pergunta(q), chave) = (r.assunto, chave(r.assunto)) else {
                continue;
            };
            let Some(m) = p.arbiter.pending().iter().find(|m| m.key == chave) else {
                continue;
            };
            r.a = p.resposta(q, &f);
            if m.text != r.a.say {
                let mut m = m.clone();
                m.text.clone_from(&r.a.say);
                p.arbiter.push(m, &p.prefs);
            }
        }
    }

    /// Os compostos que ele já usou, sem repetir.
    fn compostos_usados(&self, p: &Pipeline) -> Vec<&'static str> {
        let formula = p.formula().map_or(u8::MAX, |f| f.0);
        let mut compostos = Vec::new();
        for &(real, visual) in &self.compostos {
            // Um que não se conhece: não se sabe quantos foram.
            let Some(nome) = painel::composto(formula, real, visual).0 else {
                return Vec::new();
            };
            if !compostos.contains(&nome) {
                compostos.push(nome);
            }
        }
        compostos
    }

    /// Só usou um composto de seco e a regra dos dois compostos aplica-se. A regra é a da F1 a seco. O jogo não diz
    /// se a aplica: conta-se com ela quando ele conta com uma paragem. ⚠️ Por confirmar no jogo.
    fn falta_composto(&self, p: &Pipeline) -> bool {
        self.houve_janela
            && p.f1_tyres()
            && !p.coach.condition().is_wet()
            && matches!(self.compostos_usados(p)[..], ["macio" | "medio" | "duro"])
    }

    /// O que se sabe agora, para responder.
    fn factos(&self, p: &Pipeline) -> Facts {
        let volta = p.corrida.lap;
        let (corrida, f1) = (p.is_race(), p.source.game == Game::F1_25);
        // O que se mediu é do início da volta: tira-se a parte que já se andou. Medido a poupar, é quantas dá a
        // quem deixar de o fazer.
        let andou = p.andou();
        let medido = p.car_health.fuel_laps(volta).map(|v| v - andou);
        let combustivel = p.voltas_sem_poupar().or(medido);
        let painel = p.painel.painel();
        // Tudo a zero: este jogo não conta o desgaste, ou ainda não começou.
        let desgaste = p.car_damage().map(|d| d.tyres_wear);
        let desgaste = desgaste.filter(|w| w.iter().any(|&x| x > 0.0));
        let bateria = p.car_status().filter(|_| painel.bateria.is_some());
        let bateria = bateria.and_then(painel::bateria_pct);
        let voltas = p.tracker.laps();
        let agora = p.tracker.current_lap().map_or(0, usize::from);
        let ordem = p.conselheiros.ordens.tyres;
        let da_traseira = p.conselheiros.ordem_e_da_traseira();
        // Os pneus duram até à paragem que ele pediu, ou à que o engenheiro manda.
        let boxes = &p.conselheiros.boxes;
        let paragens = p.corrida_com_trocas().pit_stops;
        let manda = boxes.manda_parar(p, self);
        let para = self.volta_em_que_para(volta);
        let stint = p.inicio_da_volta(para.or_else(|| boxes.volta(p, self)));
        let ainda_serve = ordem && Stint::laps_left(&stint).is_some_and(|n| n >= 2);
        // Atrás do Safety Car não se gastam, e na volta em que para já não há nada a fazer por eles.
        let pede = corrida && !p.pista_neutra() && !self.para_em(volta) && !manda;
        let regra = p.stint().asks(&stint).filter(|_| pede);
        let faltam = p.faltam(volta).filter(|&n| corrida && n > 0);
        let poupa = matches!(regra, Some(StintCall::SaveTyres | StintCall::EaseTyres))
            || pede && ainda_serve && !da_traseira;
        Facts {
            lap: volta,
            measures_fuel: corrida && f1,
            fuel_laps: combustivel.filter(|_| corrida && f1),
            fuel_to_go: faltam
                .filter(|_| p.em_corrida())
                .map(|n| f32::from(n) - andou),
            laps_to_go: faltam,
            position: if corrida { self.lugar } else { 0 },
            ahead_ms: self.a_frente.map(|g| g.ms).filter(|_| corrida),
            behind_ms: self.atras.map(|g| g.ms).filter(|_| corrida),
            last: Some(self.ultima_ms).filter(|&t| t > 0),
            best: voltas.best_lap().map(|l| (l.number, l.time_ms)),
            no_valid_lap: voltas.laps().len() + 1 == agora
                && voltas.laps().iter().all(|l| !l.valid),
            pit_window: p.corrida.window().filter(|_| corrida),
            pit_stops: paragens,
            next_window: paragens > 0 && boxes.janela(p).is_some(),
            box_now: manda,
            compound_due: corrida && f1 && self.falta_composto(p),
            asked_stop: self.quer.parar.map(|q| q.alvo),
            stays_out: self.nao_para(&p.corrida_com_trocas()),
            race_stopped: corrida && p.corrida_parada(),
            late_in_lap: p.tarde_na_volta(),
            wear: desgaste.filter(|_| painel.pneus.is_some()),
            fuel_only_saving: corrida && p.so_chega_a_poupar(),
            fuel_unmeasured: p.car_health.unsaved_unknown(),
            fuel_short: p.em_corrida() && p.car_health.fuel_state() == Some(FuelState::Short),
            tyres_worn: regra == Some(StintCall::TyresWorn),
            save_tyres: poupa,
            rear_tyres: regra == Some(StintCall::RearTyres) || pede && ainda_serve && da_traseira,
            tyres_said_fine: p.stint().said_fine(),
            tyres_doubt: ordem || p.pneus_por_ver(),
            tyres_end: p.stint().wear_at_the_end(&stint).filter(|_| corrida),
            tyres_soon: p.stint().wear_soon(&stint).filter(|_| corrida),
            battery_pct: bateria,
            battery_lap: p.bateria_da_volta().filter(|_| bateria.is_some()),
            mode_left_on: p.modo_esquecido(),
            compares_corners: p.em_corrida(),
            losses: p.conselheiros.onde_perde().filter(|_| p.em_corrida()),
            just_lost: p
                .conselheiros
                .acabou_de_perder(p)
                .filter(|_| p.em_corrida()),
            more: self.mais(p),
        }
    }

    fn guarda(&mut self, assunto: Assunto, a: Answer) {
        self.respostas
            .retain(|r| chave(r.assunto) != chave(assunto));
        self.respostas.push(Resposta { assunto, a });
    }
}

impl Conselheiro for Pedidos {
    fn pacote(&mut self, p: &mut Pipeline, pacote: &Packet, now_ms: u64) {
        self.colhido.pacote(p, pacote, now_ms);
        match pacote {
            Packet::LapData(l) => {
                if let Some(i) = l.header.player_index() {
                    (self.a_frente, self.atras) = vizinhos(&l.cars, i);
                    self.lugar = l.cars[i].car_position;
                    self.ultima_ms = l.cars[i].last_lap_time_ms;
                }
            }
            Packet::Session(_) => {
                self.houve_janela |= p.is_race() && p.corrida.window().is_some();
            }
            Packet::SessionHistory(h)
                if h.car().is_some() && h.car() == h.header.player_index() =>
            {
                let n = usize::from(h.num_tyre_stints).min(h.stints.len());
                let jogos = h.stints[..n].iter();
                self.compostos = jogos
                    .map(|s| (s.actual_compound, s.visual_compound))
                    .collect();
            }
            _ => {}
        }
    }

    fn progresso(&mut self, p: &mut Pipeline, now_ms: u64) {
        // "Não vou parar" era sobre a paragem que afinal fez: a seguinte é outra.
        let paragens = p.corrida_com_trocas().pit_stops;
        if paragens > self.paragens && self.quer.fica.is_some() {
            let quer = Vontade {
                fica: None,
                ..self.quer
            };
            self.muda(p.corrida.lap, p.distancia_volta, quer);
        }
        self.paragens = paragens;
        if self.quer.parar.is_some() {
            if self.ainda_quer(p) {
                self.segue_a_janela(p);
            } else {
                let quer = Vontade {
                    parar: None,
                    ..self.quer
                };
                self.muda(p.corrida.lap, p.distancia_volta, quer);
            }
        }
        // Acabou de entrar: "a paragem pede-se no jogo" chegava tarde. Ao que ele pede já lá dentro
        // responde-se.
        if p.corrida.in_pits && !self.nas_boxes {
            let k = chave(Assunto::Paragem);
            p.arbiter.withdraw(|m| m.key == k);
        }
        self.nas_boxes = p.corrida.in_pits;
        if self.lembra(p, now_ms) {
            let m = Message::new(
                BOX,
                Topic::Safety,
                Priority::High,
                BOX_NESTA_VOLTA,
                now_ms,
                0,
            );
            let m = m.by(Specialist::Strategist).reply();
            p.arbiter.push(m, &p.prefs);
        }
        if now_ms.abs_diff(self.lidos_ms) >= LER_OUTRA_VEZ_MS {
            self.lidos_ms = now_ms;
            self.ler_outra_vez(p);
        }
    }

    /// O lembrete só serve até à parte da volta em que já não dá para entrar nas boxes. Ele e "Última volta
    /// da janela: para nesta volta." dizem o mesmo: ouve-se um dos dois.
    fn ainda_serve(&self, p: &Pipeline, chave: &str) -> Option<bool> {
        match chave {
            // (Sem pedido, é a ordem do engenheiro: respondem por ela as boxes.)
            BOX if self.pediu_paragem() => Some(
                self.ainda_quer(p)
                    && self.para_em(p.corrida.lap)
                    && p.parte_da_volta().is_some_and(|x| x <= *LEMBRETE.end())
                    && !p.ouviu_nesta_volta(PLANO_ULTIMA),
            ),
            PLANO_ULTIMA
                if p.ouviu_nesta_volta(BOX) || self.recusa_a_ultima(&p.corrida_com_trocas()) =>
            {
                Some(false)
            }
            PLANO_JANELA
                if self.pediu_paragem() || p.conselheiros.boxes.em_vez_da_janela(p, self) =>
            {
                Some(false)
            }
            // Os pneus vão mudar.
            STINT if self.para_em(p.corrida.lap) || p.conselheiros.boxes.manda_parar(p, self) => {
                Some(false)
            }
            _ => None,
        }
    }

    fn ouvida(&mut self, p: &mut Pipeline, m: &Message, _now_ms: u64) {
        self.ja_ouviu_o_mesmo(p, m);
    }

    fn flashback(&mut self, p: &mut Pipeline, volta: u8, d: f32) {
        // O que ele mudou depois deste ponto não aconteceu, nem a resposta a isso: volta a valer o que
        // queria.
        let depois = |c: &Mudanca| lap_before(volta, c.volta) || volta == c.volta && d < c.m;
        if let Some(i) = self.mudancas.iter().position(depois) {
            self.quer = self.mudancas[i].antes;
            self.mudancas.truncate(i);
            let k = chave(Assunto::Paragem);
            p.arbiter.withdraw(|m| m.key == k);
        }
        self.nas_boxes = false;
        self.ler_outra_vez(p);
    }
}

impl Pipeline {
    /// O piloto disse isto ao rádio (texto reconhecido no PC, na língua da voz). Faz o que ele pediu e
    /// põe a resposta na fila do engenheiro (só frases gravadas; espera por uma reta). Devolve o que se
    /// vai ouvir (PT-PT), para o registo; `None` se só se repete a última frase. O texto do ecrã está em
    /// [`Self::escrito`] e, já, no ecrã ao vivo.
    pub fn on_driver_said(&mut self, heard: &str, now_ms: u64) -> Option<String> {
        self.ouve(heard, false, now_ms)
    }

    /// Como [`Self::on_driver_said`], quando à frase pode faltar um bocado (quem a gravou é que sabe). O que
    /// decide a paragem não se aceita assim: ele ouve "Não percebi, podes repetir?". O resto faz-se na mesma.
    pub fn on_driver_said_cut(&mut self, heard: &str, now_ms: u64) -> Option<String> {
        self.ouve(heard, true, now_ms)
    }

    /// Faz o que ele disse. Se isto rebentar, ou se os pedidos já pararam nesta sessão, ouve sempre alguma
    /// coisa, e o ecrã diz porquê.
    fn ouve(&mut self, heard: &str, cut: bool, now_ms: u64) -> Option<String> {
        if !self.conselheiros.desligado(Quem::Pedidos)
            && let Some(diz) = self.com_rede(|p| p.said(heard, cut, now_ms))
        {
            return diz;
        }
        self.arbiter.driver_heard();
        Some(self.sem_pedidos(heard, cut, now_ms))
    }

    /// Os pedidos pararam. O que ele quer que o engenheiro mude ("cala-te", "fala menos") não depende deles, e
    /// continua a valer. "Fico em pista" também: sem isso o engenheiro mandava-o parar e ele não o podia calar.
    /// Ao resto diz-se que pararam.
    fn sem_pedidos(&mut self, heard: &str, cut: bool, now_ms: u64) -> String {
        let muda = |p: &mut Self| match voice_request::interpret(heard, p.lingua) {
            VoiceRequest::Command(c) => Some((Assunto::Outro, so(p.apply_spoken(c)))),
            VoiceRequest::Free(t) => Some((Assunto::Outro, so(p.apply_spoken(&t)))),
            pede if cut && pede.decides_stop() => None,
            pede @ (VoiceRequest::StayOut | VoiceRequest::Cancel) => {
                let a = p.paragem_pedida(&pede, now_ms)?;
                p.decidiu_a_paragem(&pede);
                Some((Assunto::Paragem, a))
            }
            _ => None,
        };
        match self.com_rede(muda).flatten() {
            Some((assunto, a)) if a.say != NOT_UNDERSTOOD => self.entrega(assunto, a, now_ms),
            _ => self.diz_que_os_pedidos_pararam(now_ms),
        }
    }

    /// "Tens os detalhes no painel.", e o ecrã diz que os pedidos por voz pararam, que uma paragem que ele
    /// tenha pedido já não se lhe lembra, e que ainda pode dizer que fica em pista.
    pub(crate) fn diz_que_os_pedidos_pararam(&mut self, now_ms: u64) -> String {
        let a = Answer {
            say: VER_PAINEL.into(),
            screen: pedidos_pararam(self.lingua).into(),
        };
        self.entrega(Assunto::Outro, a, now_ms)
    }

    fn said(&mut self, heard: &str, cut: bool, now_ms: u64) -> Option<String> {
        let pede = match voice_request::interpret(heard, self.lingua) {
            VoiceRequest::Ask(_)
                if voice_request::wants_topic_back(heard, self.lingua, &self.prefs) =>
            {
                VoiceRequest::Free(heard.trim().to_string())
            }
            r if cut && r.decides_stop() => VoiceRequest::UnsureStop,
            r => r,
        };
        self.arbiter.driver_heard();
        if let Some(a) = self.paragem_pedida(&pede, now_ms) {
            self.decidiu_a_paragem(&pede);
            return Some(self.entrega(Assunto::Paragem, a, now_ms));
        }
        let a = match pede {
            VoiceRequest::Repeat if self.repeat_last(now_ms) => {
                self.ja_se_percebeu();
                return None;
            }
            VoiceRequest::Repeat => answers::nothing_to_repeat(&self.gravadas, self.lingua),
            VoiceRequest::Ask(q) => return Some(self.pergunta(q, now_ms)),
            VoiceRequest::AskOtherCar => answers::other_car(&self.gravadas, self.lingua),
            // Só se diz que se percebeu se havia mesmo um conselho, e se largou.
            VoiceRequest::Complaint { topic, corner } if self.larga_o_conselho(topic, corner) => {
                so("Entendido.")
            }
            VoiceRequest::Command(c) => so(self.apply_spoken(c)),
            VoiceRequest::Free(t) => so(self.apply_spoken(&t)),
            VoiceRequest::UnsureStop => answers::unsure_stop(self.lingua),
            _ => so(NOT_UNDERSTOOD),
        };
        Some(self.entrega(Assunto::Outro, a, now_ms))
    }

    /// Ele repetiu, e já se percebeu: um "Não percebi, podes repetir?" por ouvir já não se diz.
    fn ja_se_percebeu(&mut self) {
        self.arbiter.forget(|m| m.text == NOT_UNDERSTOOD);
    }

    /// O piloto falou, e não se percebeu nada (ou o reconhecimento falhou, ou chegou tarde demais): o que ele
    /// cortou já não espera por isso, e pede-se-lhe para repetir. Calado, ele ficava a pensar que o "box" dele
    /// tinha valido. Devolve o que se vai ouvir, como [`Self::on_driver_said`].
    pub fn on_driver_not_heard(&mut self, now_ms: u64) -> String {
        self.arbiter.driver_heard();
        self.entrega(Assunto::Outro, so(NOT_UNDERSTOOD), now_ms)
    }

    /// O piloto falou, e não há quem o ouça (o modelo da voz ainda a descarregar, ou o PC não serve): o que ele
    /// cortou não espera por isso. Não se lhe pede para repetir, porque também não se ouvia. Se o ecrã lhe diz
    /// porquê (`ecra_diz`), ouve "Tens os detalhes no painel.", uma vez inteira por sessão: calado, ele não sabia
    /// se o pedido valeu. Sem isso no ecrã, a frase mandava-o ver o que lá não está. Devolve se a pôs na fila.
    pub fn on_driver_with_no_listener(&mut self, ecra_diz: bool, now_ms: u64) -> bool {
        self.arbiter.driver_heard();
        let vem = self.arbiter.waiting(SEM_OUVINTE) || self.arbiter.saying(SEM_OUVINTE);
        if vem || self.conselheiros.pedidos.sabe_que_nao_ouvem || !ecra_diz {
            return false;
        }
        let msg = Message::new(
            SEM_OUVINTE,
            Topic::Safety,
            Priority::High,
            VER_PAINEL,
            now_ms,
            REPEAT_TTL_MS,
        );
        // Não diz nada da corrida: um aviso de segurança ou uma penalização não esperam por ela.
        self.responde(msg.by(Specialist::Engineer).yielding(true));
        true
    }

    /// A frase que se estava a dizer acabou, sem ninguém a cortar. O "Tens os detalhes no painel." só conta aqui:
    /// cortado, ele ficava a ouvir "Tens os…" e mais nada na sessão toda.
    pub(crate) fn ouviu_ate_ao_fim(&mut self) {
        self.conselheiros.pedidos.sabe_que_nao_ouvem |= self.arbiter.saying(SEM_OUVINTE);
    }

    /// Há (ou deixou de haver) quem ouça o piloto: sem ninguém, o ecrã não diz que o está a ouvir. Passando a
    /// haver, o "Tens os detalhes no painel." que ainda não se disse já não serve.
    pub fn set_listener(&mut self, ha: bool) {
        self.sem_ouvinte = !ha;
        if ha {
            self.arbiter.forget(|m| m.key == SEM_OUVINTE);
        }
    }

    /// O que não se repete a quem pede "repete": "Não percebi, podes repetir?" e "Tens os detalhes no painel."
    /// dito a quem ninguém ouvia. Ele quer a frase de antes.
    pub(crate) fn nao_se_repete(chave: &str, texto: &str) -> bool {
        texto == NOT_UNDERSTOOD || chave == SEM_OUVINTE
    }

    /// O que ele acabou de decidir sobre a paragem tira já da fila o que lhe ia mandar o contrário.
    fn decidiu_a_paragem(&mut self, pede: &VoiceRequest) {
        self.sabe_da_paragem(pede);
        self.o_que_ja_nao_serve();
    }

    /// Ele disse o que quer da paragem: o que se lhe estava a dizer sobre ela, e ele cortou para responder, não
    /// se diz outra vez. O que ainda não ouviu só sai se a decisão dele já o diz: quem pede "box" sem saber
    /// que chove tem de ouvir para que pneus.
    fn sabe_da_paragem(&mut self, pede: &VoiceRequest) {
        let decidiu: &[&str] = match pede {
            VoiceRequest::HowToStop => return,
            VoiceRequest::WantsStop | VoiceRequest::BoxNextLap | VoiceRequest::BoxOn(_) => &[],
            VoiceRequest::BoxNow => &[PLANO_SC, PLANO_ULTIMA, BOX],
            _ => &[PLANO_ULTIMA, BOX],
        };
        for k in [PLANO_SC, PLANO_CHUVA, PLANO_ULTIMA, BOX, PLANO_VOLTA] {
            let mut fila = self.arbiter.pending().iter();
            if fila.any(|m| m.key == k && (m.is_repeat() || decidiu.contains(&k))) {
                self.ja_ouvida(k);
            }
        }
    }

    /// O que ele disse sobre parar nas boxes, e a resposta. `None`: não é sobre isso, ou é um "cancela"
    /// sem nada para cancelar.
    fn paragem_pedida(&mut self, pede: &VoiceRequest, now_ms: u64) -> Option<Answer> {
        Some(match *pede {
            VoiceRequest::BoxNow => self.quer_parar(Quando::Ja, now_ms),
            VoiceRequest::BoxNextLap => self.quer_parar(Quando::NaSeguinte, now_ms),
            VoiceRequest::BoxOn(l) => self.quer_parar(Quando::Numa(l), now_ms),
            VoiceRequest::WantsStop => self.quer_parar(Quando::SemDizer, now_ms),
            VoiceRequest::StayOut => self.fica(Fica::AteMudar),
            // "Cancela" é a paragem que pediu, ou a que o engenheiro lhe manda fazer agora.
            VoiceRequest::Cancel
                if self.conselheiros.pedidos.pediu_paragem() || self.manda_parar() =>
            {
                self.fica(Fica::AteMudar)
            }
            VoiceRequest::NotThisLap => self.fica(Fica::Nesta(self.corrida.lap)),
            VoiceRequest::HowToStop => self.paragem_no_jogo(Stop::NoReminder),
            _ => return None,
        })
    }

    /// O engenheiro, por iniciativa própria, manda parar nesta volta.
    fn manda_parar(&self) -> bool {
        let c = &self.conselheiros;
        c.boxes.manda_parar(self, &c.pedidos)
    }

    /// Responde a uma pergunta com o que se sabe agora (também a quem carrega no botão para a ouvir outra
    /// vez). Se isto rebentar, diz-se que os pedidos pararam.
    pub(crate) fn pergunta(&mut self, q: Question, now_ms: u64) -> String {
        if self.conselheiros.desligado(Quem::Pedidos) {
            return self.diz_que_os_pedidos_pararam(now_ms);
        }
        self.com_rede(|p| p.responde_a(q, now_ms))
            .unwrap_or_else(|| VER_PAINEL.into())
    }

    fn responde_a(&mut self, q: Question, now_ms: u64) -> String {
        let f = self.conselheiros.pedidos.factos(self);
        let a = self.resposta(q, &f);
        self.entrega(Assunto::Pergunta(q), a, now_ms)
    }

    /// A resposta a uma pergunta. A quem quer saber onde perde tempo, o ecrã também diz o que fazer na curva
    /// da prioridade.
    fn resposta(&self, q: Question, f: &Facts) -> Answer {
        let mut f = *f;
        f.more.corner = self.curva_pedida(q);
        let mut a = answers::answer(q, &f, &self.gravadas, self.lingua);
        let faz = (q == Question::WhereLosing && self.em_corrida())
            .then(|| self.conselheiros.o_que_fazer(self))
            .flatten();
        if let Some(t) = faz.and_then(|t| self.na_lingua(&t)) {
            a.screen = format!("{} {t}", a.screen);
        }
        a
    }

    /// A distância de agora para o carro da frente (`a_frente`) ou para o de trás.
    pub(crate) fn distancia_para(&self, a_frente: bool) -> Option<Gap> {
        let pedidos = &self.conselheiros.pedidos;
        if a_frente {
            pedidos.a_frente
        } else {
            pedidos.atras
        }
    }

    /// Esta chave é a da resposta a uma pergunta: qual foi?
    pub(crate) fn pergunta_da_chave(&self, k: &str) -> Option<Question> {
        // (De que curva era só o sabe a resposta que se deu.)
        let mut dadas = self.conselheiros.pedidos.respostas.iter();
        let dada = dadas.find_map(|r| match r.assunto {
            Assunto::Pergunta(q) if chave(r.assunto) == k => Some(q),
            _ => None,
        });
        let dela = |&q: &Question| chave(Assunto::Pergunta(q)) == k;
        dada.or_else(|| Question::ALL.into_iter().find(dela))
    }

    fn entrega(&mut self, assunto: Assunto, a: Answer, now_ms: u64) -> String {
        let percebeu = a.say != NOT_UNDERSTOOD;
        if percebeu {
            self.ja_se_percebeu();
        }
        let msg = Message::new(
            chave(assunto),
            Topic::Safety,
            Priority::High,
            a.say.clone(),
            now_ms,
            REPEAT_TTL_MS,
        )
        .by(Specialist::Engineer)
        // Não diz nada da corrida: uma penalização não espera por ela.
        .yielding(!percebeu);
        self.responde(msg);
        // Escrita, vê-se já: a voz pode ter de esperar por uma reta.
        if !a.screen.is_empty() {
            self.radio.clone_from(&a.screen);
        }
        let diz = a.say.clone();
        self.conselheiros.pedidos.guarda(assunto, a);
        diz
    }

    /// Entrega a resposta a um pedido do piloto. Em corrida sai logo na primeira reta onde caiba
    /// ([`Message::reply`]), que pode só voltar daqui a uma volta; fora dela espera a sua vez, como as
    /// outras frases.
    fn responde(&mut self, mut msg: Message) {
        if self.em_corrida() {
            msg = msg.reply();
            let volta_ms = self.coach.reference().map_or(0, |r| u64::from(r.time_ms));
            let vale = msg.created_ms.saturating_add(volta_ms + FOLGA_RESPOSTA_MS);
            msg.expires_ms = msg.expires_ms.max(vale);
        }
        self.arbiter.push(msg, &self.prefs);
    }

    /// Um pedido de preferência dito ao rádio; devolve a resposta. Um modo pedido por voz
    /// passa a ser escolha do piloto (deixa de seguir a sessão).
    fn apply_spoken(&mut self, text: &str) -> String {
        let before = self.prefs.mode;
        let r = if self.em_corrida() {
            self.prefs.apply_command_racing(text)
        } else {
            self.prefs.apply_command(text)
        };
        let reply = match r {
            PrefChange::Applied(t) | PrefChange::Refused(t) => t,
            PrefChange::NotUnderstood => return NOT_UNDERSTOOD.to_string(),
        };
        if self.prefs.mode != before || reply.starts_with("Modo ") {
            self.mode_auto = false;
        }
        reply
    }

    /// O que o ecrã mostra desta frase, na língua da voz: uma resposta mostra mais do que se ouve.
    /// `None`: não há texto nessa língua.
    pub fn escrito(&self, m: &Message) -> Option<String> {
        let chave = if m.key == REPETE {
            &self.a_repetir
        } else {
            &m.key
        };
        self.resposta_escrita(chave)
            .filter(|a| a.say == m.text)
            .map(|a| a.screen.clone())
            .or_else(|| self.na_lingua(&m.text))
    }

    fn resposta_escrita(&self, k: &str) -> Option<&Answer> {
        let dadas = &self.conselheiros.pedidos.respostas;
        let r = dadas.iter().find(|r| chave(r.assunto) == k)?;
        Some(&r.a).filter(|a| !a.screen.is_empty())
    }

    /// O texto da última resposta, para a janela a mostrar logo que o piloto pergunta. `None`: mostra-se
    /// quando se ouvir.
    pub fn ultima_resposta(&self) -> Option<&str> {
        let r = self.conselheiros.pedidos.respostas.last()?;
        Some(r.a.screen.as_str()).filter(|t| !t.is_empty())
    }

    /// Guarda a paragem que ele pediu, se se pode lembrar dela, e responde.
    fn quer_parar(&mut self, quando: Quando, now_ms: u64) -> Answer {
        let agora = self.corrida.lap;
        // "Vou parar" na volta em que o engenheiro o manda parar é a resposta a isso: é nesta.
        let mandada = quando == Quando::SemDizer && self.manda_parar();
        let pedidos = &self.conselheiros.pedidos;
        // "Vou parar" depois de "box" é insistir: não muda a volta que ele já disse.
        let antes = pedidos
            .quer
            .parar
            .filter(|_| quando == Quando::SemDizer && pedidos.ainda_quer(self));
        let (alvo, janela) = match (quando, antes) {
            (_, Some(q)) if lap_before(agora, q.alvo) => (q.alvo, q.janela),
            (_, Some(_)) => (self.volta_que_da(), None),
            (Quando::Ja, _) => (self.volta_que_da(), None),
            (Quando::NaSeguinte, _) => (agora.wrapping_add(1), None),
            (Quando::SemDizer, _) if mandada => (self.volta_que_da(), None),
            (Quando::SemDizer, _) => match self.volta_da_janela(Janela::Ideal) {
                Some(v) => (v, Some(Janela::Ideal)),
                None => (agora.wrapping_add(1), None),
            },
            (Quando::Numa(l), _) => self.volta_dita(l),
        };
        let total = self.corrida.total_laps;
        let ha_volta = !lap_before(alvo, self.volta_que_da()) && (total == 0 || alvo <= total);
        let parar = (self.pode_parar() && ha_volta).then_some(Parar {
            alvo,
            janela,
            ms: now_ms,
        });
        let (volta, m) = (agora, self.distancia_volta);
        let quer = Vontade { parar, fica: None };
        self.conselheiros.pedidos.muda(volta, m, quer);
        self.paragem_no_jogo(match quando {
            _ if parar.is_none() => Stop::NoReminder,
            _ if alvo == agora => Stop::Now,
            Quando::SemDizer if !mandada && (antes.is_none() || janela.is_some()) => {
                Stop::WaitsFor(alvo)
            }
            _ => Stop::OnLap(alvo),
        })
    }

    /// A volta que ele disse. Zero: não há janela, ou já passou, e não se sabe qual é.
    fn volta_dita(&self, l: StopLap) -> (u8, Option<Janela>) {
        let corrida = self.corrida_com_trocas();
        let agora = corrida.lap;
        match l {
            StopLap::Lap(n) => (n, None),
            StopLap::In(n) => (agora.saturating_add(n), None),
            StopLap::WindowEnd => match self.volta_da_janela(Janela::Ultima) {
                Some(v) => (v, Some(Janela::Ultima)),
                None if corrida.pit_stops == 0 && corrida.window_ends_this_lap() => (agora, None),
                None => (0, None),
            },
        }
    }

    fn paragem_no_jogo(&self, quando: Stop) -> Answer {
        let f = self.conselheiros.pedidos.factos(self);
        answers::stop(quando, &f, &self.gravadas, self.lingua)
    }

    /// Fica em pista. Se é só nesta volta, a paragem que era para ela (a que pediu, ou a que o engenheiro
    /// manda fazer) passa para a seguinte.
    fn fica(&mut self, fica: Fica) -> Answer {
        let agora = self.corrida.lap;
        let quer = self.conselheiros.pedidos.quer;
        let mandada = self.manda_parar().then_some(Parar {
            alvo: agora,
            janela: None,
            ms: self.clock_ms,
        });
        let total = self.corrida.total_laps;
        let parar = match (fica, quer.parar.or(mandada)) {
            (Fica::Nesta(_), Some(q)) if !lap_before(agora, q.alvo) => Some(Parar {
                alvo: agora.wrapping_add(1),
                janela: None,
                ..q
            })
            .filter(|q| total == 0 || q.alvo <= total),
            (Fica::Nesta(_), q) => q,
            (Fica::AteMudar, _) => None,
        };
        // Já tinha dito que não parava em nenhuma: "mais uma volta" não muda isso.
        let vale = quer.fica.filter(|&f| f == Fica::AteMudar).unwrap_or(fica);
        let quer = Vontade {
            parar,
            fica: Some(vale),
        };
        let m = self.distancia_volta;
        self.conselheiros.pedidos.muda(agora, m, quer);
        // (Com os pedidos parados ninguém conta as paragens: é desta que ele fala.)
        self.conselheiros.pedidos.paragens = self.corrida_com_trocas().pit_stops;
        match fica {
            Fica::Nesta(_) => {
                answers::not_this_lap(parar.map(|q| q.alvo), &self.gravadas, self.lingua)
            }
            Fica::AteMudar => answers::stay_out(&self.gravadas, self.lingua),
        }
    }

    /// Larga o conselho de que o piloto se queixou (o desta curva, se a disse). `false`: não havia nenhum.
    fn larga_o_conselho(&mut self, topic: Topic, corner: Option<u8>) -> bool {
        let aqui = (self.corrida.lap, self.distancia_volta);
        let largou = self.em_corrida() && self.conselheiros.larga(topic, corner, aqui);
        if largou {
            self.arbiter
                .forget(|m| m.key.starts_with(CORNER_KEY) || m.key == ANNOUNCE_KEY);
        }
        largou
    }

    /// Está em corrida, em pista, e ainda pode parar nas boxes.
    pub(crate) fn pode_parar(&self) -> bool {
        let c = &self.corrida;
        self.em_corrida()
            && (self.arrancou || c.lap >= 2)
            && c.lap > 0
            && !c.in_pits
            && !self.corrida_parada()
            && !self.fora_da_corrida()
            && self.session_phase() != SessionPhase::Over
    }

    /// Terminou, abandonou ou foi desclassificado, ou está a ver outro carro: não há paragem para fazer.
    pub(crate) fn fora_da_corrida(&self) -> bool {
        self.terminou || self.a_assistir
    }

    /// A volta ideal da janela da paragem que falta, ou a última, se ainda está para vir.
    fn volta_da_janela(&self, qual: Janela) -> Option<u8> {
        let (ideal, ultima) = self.conselheiros.boxes.janela(self)?;
        let volta = match qual {
            Janela::Ideal => ideal,
            Janela::Ultima => ultima,
        };
        (volta > self.corrida.lap).then_some(volta)
    }

    /// Que parte da volta já andou (0 a 1).
    pub(crate) fn parte_da_volta(&self) -> Option<f32> {
        let len = self.tracker.track_length_m().filter(|l| *l > 0.0)?;
        let x = self.distancia_volta / len;
        x.is_finite().then(|| x.clamp(0.0, 1.0))
    }

    /// O que já se andou desta volta, para contar combustível: sem se saber, conta-se como toda.
    pub(crate) fn andou(&self) -> f32 {
        self.parte_da_volta().unwrap_or(1.0)
    }

    /// A primeira volta em que ele ainda pode entrar nas boxes.
    fn volta_que_da(&self) -> u8 {
        self.corrida
            .lap
            .wrapping_add(u8::from(self.tarde_na_volta()))
    }

    /// A meta desta volta já está perto de mais: para parar, só na seguinte.
    fn tarde_na_volta(&self) -> bool {
        self.parte_da_volta().is_some_and(|x| x > *LEMBRETE.end())
    }

    /// Esta frase já se ouviu nesta volta.
    pub(crate) fn ouviu_nesta_volta(&self, chave: &str) -> bool {
        let volta = self.corrida.lap;
        let nesta = self.said.iter().rev().take_while(|s| s.lap == volta);
        nesta.into_iter().any(|s| s.key == chave)
    }

    /// Na volta em que ele para, os conselhos de ritmo e de pneus que esperavam pela vez não se dizem. Um pouco
    /// antes dela já não vale a pena poupar os pneus, nem dizer que aguentam.
    pub(crate) fn calar_na_volta_da_paragem(&mut self) {
        let volta = self.corrida.lap;
        let Some(alvo) = self.volta_da_paragem() else {
            return;
        };
        let faltam = alvo.wrapping_sub(volta).saturating_add(1);
        if faltam == 1 {
            self.arbiter.withdraw(|m| de_ritmo_ou_pneus(&m.key));
        } else if faltam < SAVE_MIN_LAPS {
            self.arbiter
                .withdraw(|m| m.key == STINT && m.text != REAR_TYRES);
        }
    }

    /// O que se vê antes de parar. `None` fora de uma corrida do F1 25 e depois de ela acabar.
    pub fn paragem(&self) -> Option<Paragem> {
        let corre = self.is_race() && self.session_phase() != SessionPhase::Over;
        if self.source.game != Game::F1_25 || !corre {
            return None;
        }
        let pedidos = &self.conselheiros.pedidos;
        let danos = self.car_damage();
        let gasto = danos.and_then(|d| {
            let maior = pneu_mais_gasto(d).filter(|w| *w > 0.0)?;
            let i = d.tyres_wear.iter().position(|w| *w == maior)?;
            // A ordem do jogo.
            Some((["te", "td", "fe", "fd"][i], maior.round() as u8))
        });
        let dano_asa = danos.map(|d| d.front_left_wing_damage.max(d.front_right_wing_damage));
        Some(Paragem {
            pedida: pedidos.quer.parar.map(|q| q.alvo),
            janela: self.conselheiros.boxes.janela(self),
            compostos: pedidos.compostos_usados(self),
            falta_composto: pedidos.falta_composto(self),
            gasto,
            dano_asa: dano_asa.filter(|p| *p <= 100),
            asa: self.setup.map(|s| s.front_wing).filter(|a| *a > 0),
            proxima_asa: self.proxima_asa,
        })
    }
}
