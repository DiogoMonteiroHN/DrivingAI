//! Diretor desportivo (passo 3.5, parte 3): avisos de limites de pista e penalizações dadas
//! pelo jogo ao piloto. Lê duas coisas, só do carro dele:
//!
//! - os contadores do pacote das voltas (`m_cornerCuttingWarnings`, `m_penalties`,
//!   `m_numUnservedDriveThroughPens`, `m_numUnservedStopGoPens`);
//! - o evento `PENA` do F1 25, que diz o tipo (e é a única fonte da grelha e da
//!   desclassificação, que não têm contador).
//!
//! Uma penalização com contador chega pelos dois lados, por qualquer ordem, e diz-se uma vez.
//! **O valor em segundos é o do contador**: na especificação, o campo `time` do evento é "tempo
//! ganho, ou tempo gasto a fazer a ação". Por isso o evento espera pelo contador
//! ([`ESPERA_MS`]) e só vale sozinho se este não mexer; se mexer mais tarde, já está dito. O mesmo
//! evento repetido nunca vale sozinho uma segunda vez.
//!
//! Um valor dos contadores só conta quando vem igual em dois pacotes seguidos (um instante): um
//! pacote estragado não anuncia uma penalização que não existe.
//!
//! Num flashback, os contadores voltam atrás com o jogo. Guarda-se o que valia em cada instante da
//! sessão ([`Steward::on_lap_data`]): o que o jogo mostrar a seguir compara-se com o que valia no
//! momento para onde se voltou. Assim não se repete a que já se tinha dito (mesmo que entretanto
//! tivesse sido cumprida) nem se engole a do pacote seguinte. O que se entregou depois desse momento
//! não aconteceu ([`Steward::ainda_vale`]).
//!
//! Em pista só se diz o que está gravado ([`PHRASES`]). O resto ([`SO_TEXTO`]) entrega-se na
//! mesma ao engenheiro, que o põe no painel da equipa sem o dizer (ver [`crate::Arbiter::push`]).

use std::borrow::Cow;

use crate::Lingua;

/// Frases (iguais ao catálogo PT-PT, `agent/voice/catalog/pt-PT.yaml`).
pub const LIMITS: [&str; 5] = [
    "Primeiro aviso de limites de pista.",
    "Já tens dois avisos de limites de pista.",
    "Já tens três avisos de limites de pista.",
    "Já tens quatro avisos de limites de pista.",
    "Já tens cinco avisos de limites de pista.",
];
pub const PENALTY_5S: &str = "Penalização de cinco segundos.";
pub const PENALTY_10S: &str = "Penalização de dez segundos.";
pub const DRIVE_THROUGH: &str = "Penalização de passagem pelas boxes.";

/// As frases do diretor desportivo que estão gravadas e o pedaço de cada uma.
pub const PHRASES: [(&str, &str); 8] = [
    (LIMITS[0], "limits.count.1"),
    (LIMITS[1], "limits.count.2"),
    (LIMITS[2], "limits.count.3"),
    (LIMITS[3], "limits.count.4"),
    (LIMITS[4], "limits.count.5"),
    (PENALTY_5S, "penalty.5s"),
    (PENALTY_10S, "penalty.10s"),
    (DRIVE_THROUGH, "penalty.drive_through"),
];

/// Sem gravação: só texto, no painel da equipa.
pub const STOP_GO: &str = "Penalização stop-go: para na tua box.";
pub const GRELHA: &str = "Penalização na grelha de partida.";
pub const DESCLASSIFICADO: &str = "Foste desclassificado.";
pub const TEMPO: &str = "Penalização de tempo.";

/// As frases sem gravação nas 4 línguas (PT-PT, PT-BR, ES, EN); `{}` é um número.
pub const SO_TEXTO: [[&str; 4]; 7] = [
    [
        "Já tens {} avisos de limites de pista.",
        "Você já tem {} avisos de limite de pista.",
        "Llevas {} avisos por límites de pista.",
        "That's {} track limits warnings.",
    ],
    [
        "Penalização de {} segundos.",
        "Punição de {} segundos.",
        "Sanción de {} segundos.",
        "{}-second penalty.",
    ],
    [
        TEMPO,
        "Punição de tempo.",
        "Sanción de tiempo.",
        "Time penalty.",
    ],
    [
        STOP_GO,
        "Punição stop-go: pare no seu box.",
        "Sanción stop-go: para en tu box.",
        "Stop-go penalty: stop in your box.",
    ],
    [
        GRELHA,
        "Punição no grid de largada.",
        "Sanción en la parrilla de salida.",
        "Grid penalty.",
    ],
    [
        DESCLASSIFICADO,
        "Você foi desclassificado.",
        "Has sido descalificado.",
        "You've been disqualified.",
    ],
    [
        "Penalização de 1 segundo.",
        "Punição de 1 segundo.",
        "Sanción de 1 segundo.",
        "1-second penalty.",
    ],
];

/// Uma frase sem gravação do diretor desportivo (em PT-PT) noutra língua, para o ecrã. `None` se
/// não for uma delas.
pub fn noutra_lingua(texto: &str, lingua: Lingua) -> Option<String> {
    let texto = texto.trim();
    SO_TEXTO.iter().find_map(|linha| {
        let n = match linha[0].split_once("{}") {
            Some((antes, depois)) => texto
                .strip_prefix(antes)?
                .strip_suffix(depois)
                .filter(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))?,
            None if linha[0] == texto => "",
            None => return None,
        };
        let coluna = match lingua {
            Lingua::PtPt => 0,
            Lingua::PtBr => 1,
            Lingua::EsEs => 2,
            Lingua::EnGb => 3,
        };
        Some(linha[coluna].replace("{}", n))
    })
}

/// Quanto tempo (relógio do PC) o evento espera pelo contador antes de valer sozinho. O jogo manda
/// os dois no mesmo instante; isto é folga para pacotes perdidos.
pub const ESPERA_MS: u64 = 2_000;
/// Até quando um evento que chega depois do contador ainda é o dele.
const TARDE_MS: u64 = 30_000;
/// Saltos que o jogo não dá num pacote (pacote estragado) não se dizem.
const MAX_SEGUNDOS: u8 = 120;
const MAX_SALTO: u8 = 5;
/// Mais do que isto para trás no relógio da sessão é um flashback; menos, é um pacote atrasado.
const FOLGA_S: f32 = 0.5;
/// Quantas coisas se guardam em cada lista (nunca chega perto).
const MAX_GUARDADAS: usize = 16;

/// `m_penaltyType` do evento `PENA` (apêndice da especificação do F1 25).
const PASSAGEM_PELAS_BOXES: u8 = 0;
const PARAGEM: u8 = 1;
const NA_GRELHA: u8 = 2;
const DE_TEMPO: u8 = 4;
const DESCLASSIFICACAO: u8 = 6;

/// Os contadores do piloto num pacote das voltas.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Counters {
    /// Avisos de limites de pista (cortar curvas).
    pub track_limits: u8,
    /// Segundos de penalização acumulados.
    pub penalties_s: u8,
    /// Passagens pelas boxes por cumprir.
    pub drive_throughs: u8,
    /// Penalizações stop-go por cumprir.
    pub stop_gos: u8,
}

/// Quando chegou um pacote.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Quando {
    /// Relógio da sessão (`m_sessionTime`), que volta atrás num flashback.
    pub sessao_s: f32,
    /// Relógio do PC, que nunca volta atrás.
    pub pc_ms: u64,
}

/// A chave dos avisos de limites de pista.
const LIMITES: &str = "diretor.limites";

/// O que o diretor desportivo tem a dizer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StewardCall {
    /// Cada penalização com a sua chave, mesmo que sejam iguais: duas seguidas dizem-se as duas, e
    /// um flashback que desfaz a segunda não leva a primeira. Os avisos de limites substituem-se
    /// ("três" substitui "dois").
    pub key: Cow<'static, str>,
    pub text: Cow<'static, str>,
}

impl StewardCall {
    fn novo(key: impl Into<Cow<'static, str>>, text: impl Into<Cow<'static, str>>) -> Self {
        Self {
            key: key.into(),
            text: text.into(),
        }
    }

    fn limites(n: u8) -> Self {
        let text = match LIMITS.get(usize::from(n).wrapping_sub(1)) {
            Some(t) => Cow::Borrowed(*t),
            None => SO_TEXTO[0][0].replace("{}", &n.to_string()).into(),
        };
        Self::novo(LIMITES, text)
    }

    fn segundos(n: u8) -> Self {
        match n {
            1 => Self::novo("diretor.pen.1s", SO_TEXTO[6][0]),
            5 => Self::novo("diretor.pen.5s", PENALTY_5S),
            10 => Self::novo("diretor.pen.10s", PENALTY_10S),
            n => Self::novo(
                format!("diretor.pen.{n}s"),
                SO_TEXTO[1][0].replace("{}", &n.to_string()),
            ),
        }
    }
}

/// As penalizações que têm contador.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Tipo {
    Tempo,
    Passagem,
    StopGo,
}

/// Uma penalização que chegou só por um dos lados.
#[derive(Debug, Clone, Copy)]
struct Meia {
    tipo: Tipo,
    /// Segundos (só nas de tempo). No evento, 0 se não vierem.
    segundos: u8,
    quando: Quando,
    /// O mesmo evento outra vez, há pouco: pode ser uma penalização igual logo a seguir (e o
    /// contador sobe outra vez) ou o jogo a repetir-se. Sozinho não vale.
    repetida: bool,
}

/// O que se entregou: a mensagem é a que tem este relógio do PC e este texto.
#[derive(Debug)]
struct Entregue {
    /// O instante da sessão em que a penalização foi dada.
    sessao_s: f32,
    pc_ms: u64,
    text: Cow<'static, str>,
}

#[derive(Debug, Default)]
pub struct Steward {
    /// Os contadores aceites e desde que instante da sessão valem. Só quando mudam; o último é o de
    /// agora.
    historico: Vec<(f32, Counters)>,
    /// O pacote anterior: um valor só se aceita com dois seguidos iguais.
    anterior: Option<(f32, Counters)>,
    /// O relógio da sessão no último pacote das voltas.
    relogio: Option<f32>,
    /// O que valia antes de um flashback, até ao primeiro pacote depois dele.
    antes_do_flashback: Option<Counters>,
    /// Eventos à espera do contador.
    eventos: Vec<Meia>,
    /// Eventos já ditos sozinhos: se o contador ainda subir, não se diz outra vez.
    sozinhas: Vec<Meia>,
    /// Subidas do contador já ditas, à espera do evento (que então não se diz).
    contadas: Vec<Meia>,
    /// Os eventos que chegaram (tipo e segundos, como vêm).
    vistos: Vec<(u8, u8, Quando)>,
    entregues: Vec<Entregue>,
}

impl Steward {
    pub fn new() -> Self {
        Self::default()
    }

    /// Sessão nova: os contadores do próximo pacote são a nova base (não se diz nada). Não é para
    /// os flashbacks.
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    /// O evento `PENA` do carro do piloto.
    pub fn on_penalty(
        &mut self,
        penalty_type: u8,
        segundos: u8,
        quando: Quando,
    ) -> Option<StewardCall> {
        // Pode ser o primeiro pacote depois de um flashback.
        if self.voltou_atras(quando.sessao_s) {
            self.flashback(quando.sessao_s);
        }
        let repetida = self.vistos.iter().any(|v| {
            (v.0, v.1) == (penalty_type, segundos)
                && quando.pc_ms.saturating_sub(v.2.pc_ms) < ESPERA_MS
        });
        guardar(&mut self.vistos, (penalty_type, segundos, quando));
        let (tipo, segundos) = match penalty_type {
            DE_TEMPO if (1..=MAX_SEGUNDOS).contains(&segundos) => (Tipo::Tempo, segundos),
            DE_TEMPO => (Tipo::Tempo, 0),
            PASSAGEM_PELAS_BOXES => (Tipo::Passagem, 0),
            PARAGEM => (Tipo::StopGo, 0),
            // Sem contador: diz-se já. O número de lugares não vem no evento.
            NA_GRELHA | DESCLASSIFICACAO => {
                let c = if penalty_type == NA_GRELHA {
                    StewardCall::novo("diretor.pen.grelha", GRELHA)
                } else {
                    StewardCall::novo("diretor.pen.desclassificado", DESCLASSIFICADO)
                };
                return (!repetida).then(|| self.entregar(quando.sessao_s, quando.pc_ms, c));
            }
            _ => return None,
        };
        if let Some(i) = self.contadas.iter().position(|c| c.tipo == tipo) {
            // O contador chegou primeiro e já se disse.
            let c = &mut self.contadas[i];
            if segundos > 0 && segundos < c.segundos {
                c.segundos -= segundos;
            } else {
                self.contadas.remove(i);
            }
            return None;
        }
        guardar(
            &mut self.eventos,
            Meia {
                tipo,
                segundos,
                quando,
                repetida,
            },
        );
        None
    }

    pub fn on_lap_data(&mut self, now: Counters, quando: Quando) -> Vec<StewardCall> {
        let agora = quando.sessao_s;
        if self.voltou_atras(agora) {
            self.flashback(agora);
        } else if self.relogio.is_some_and(|r| agora < r) {
            return Vec::new(); // pacote atrasado: os contadores já são outros
        }
        if agora.is_finite() {
            self.relogio = Some(agora);
        }
        self.o_que_o_jogo_nao_desfez(now, agora);

        let mut ditas: Vec<(f32, StewardCall)> = Vec::new();
        if let Some((desde, antes)) = self.anterior.replace((agora, now))
            && antes == now
        {
            let base = self.historico.last().map(|h| h.1);
            if base != Some(now) {
                guardar(&mut self.historico, (desde, now));
                // Sem base (app aberta a meio da sessão): não diz o que já vinha de trás.
                if let Some(base) = base {
                    let de = Quando {
                        sessao_s: desde,
                        ..quando
                    };
                    let calls = self.mudaram(base, now, de);
                    ditas.extend(calls.into_iter().map(|c| (desde, c)));
                }
            }
        }
        // Eventos cujo contador não mexeu: valem sozinhos.
        let ha = |m: &Meia| quando.pc_ms.saturating_sub(m.quando.pc_ms);
        self.contadas.retain(|c| ha(c) < TARDE_MS);
        let (venceram, esperam): (Vec<Meia>, _) =
            self.eventos.iter().partition(|e| ha(e) >= ESPERA_MS);
        self.eventos = esperam;
        for e in venceram.into_iter().filter(|e| !e.repetida) {
            ditas.push((e.quando.sessao_s, chamada(e.tipo, e.segundos)));
            guardar(&mut self.sozinhas, e);
        }
        ditas
            .into_iter()
            .map(|(s, c)| self.entregar(s, quando.pc_ms, c))
            .collect()
    }

    /// Depois de um flashback para `sessao_s`: esta mensagem (criada em `criada_ms`, relógio do PC)
    /// é de uma penalização ou de um aviso de antes desse momento, que continua a contar?
    pub fn ainda_vale(&self, criada_ms: u64, texto: &str, sessao_s: f32) -> bool {
        self.entregues
            .iter()
            .any(|e| e.pc_ms == criada_ms && e.text == texto && e.sessao_s <= sessao_s)
    }

    /// Os contadores passaram de `antes` para `agora`: o que há a dizer.
    fn mudaram(&mut self, antes: Counters, agora: Counters, quando: Quando) -> Vec<StewardCall> {
        let mut out = Vec::new();
        let subiu = |agora: u8, antes: u8, max: u8| {
            Some(agora.saturating_sub(antes)).filter(|n| (1..=max).contains(n))
        };
        if subiu(agora.track_limits, antes.track_limits, MAX_SALTO).is_some() {
            out.push(StewardCall::limites(agora.track_limits));
        }
        if let Some(n) = subiu(agora.penalties_s, antes.penalties_s, MAX_SEGUNDOS) {
            self.subiram_segundos(n, quando, &mut out);
        }
        for (tipo, n) in [
            (
                Tipo::Passagem,
                subiu(agora.drive_throughs, antes.drive_throughs, MAX_SALTO),
            ),
            (
                Tipo::StopGo,
                subiu(agora.stop_gos, antes.stop_gos, MAX_SALTO),
            ),
        ] {
            let mut novas = false;
            for _ in 0..n.unwrap_or(0) {
                let nova = tirar(&mut self.eventos, |e| e.tipo == tipo && !e.repetida).is_some();
                if !nova && tirar(&mut self.sozinhas, |e| e.tipo == tipo).is_some() {
                    continue; // já se disse, só com o evento
                }
                novas = true;
                if !nova && tirar(&mut self.eventos, |e| e.tipo == tipo).is_none() {
                    self.contar(tipo, 0, quando);
                }
            }
            if novas {
                out.push(chamada(tipo, 0));
            }
        }
        out
    }

    /// O contador dos segundos subiu `n`.
    fn subiram_segundos(&mut self, n: u8, quando: Quando, out: &mut Vec<StewardCall>) {
        let novo = |e: &Meia| e.tipo == Tipo::Tempo && !e.repetida;
        // O evento com esse valor.
        if tirar(&mut self.eventos, |e| novo(e) && e.segundos == n).is_some() {
            out.push(StewardCall::segundos(n));
            return;
        }
        // Já se disse, só com o evento. Com outro valor, ou sem ele, manda o do contador.
        if !self.eventos.iter().any(novo)
            && let Some(e) = tirar(&mut self.sozinhas, |e| e.segundos == n)
                .or_else(|| tirar(&mut self.sozinhas, |e| e.tipo == Tipo::Tempo))
        {
            if e.segundos != n {
                out.push(StewardCall::segundos(n));
            }
            return;
        }
        // Senão, todos os que esperavam (deu mais do que uma ao mesmo tempo, ou o `time` do evento
        // não é o valor).
        let (tempo, resto): (Vec<Meia>, _) =
            self.eventos.iter().partition(|e| e.tipo == Tipo::Tempo);
        self.eventos = resto;
        let novos: Vec<u8> = tempo
            .iter()
            .filter(|e| !e.repetida)
            .map(|e| e.segundos)
            .collect();
        // Duas diferentes de uma vez, e o total bate certo: cada uma pelo seu nome.
        if let [a, b] = novos[..]
            && a != b
            && u32::from(a) + u32::from(b) == u32::from(n)
        {
            out.extend([a, b].map(StewardCall::segundos));
            return;
        }
        out.push(StewardCall::segundos(n));
        let soma: u32 = tempo.iter().map(|e| u32::from(e.segundos)).sum();
        let falta = u32::from(n).saturating_sub(soma);
        if falta > 0 && !tempo.iter().any(|e| e.segundos == 0) {
            self.contar(Tipo::Tempo, falta as u8, quando);
        }
    }

    /// Uma subida do contador sem evento: se ele chegar depois, já está dita.
    fn contar(&mut self, tipo: Tipo, segundos: u8, quando: Quando) {
        guardar(
            &mut self.contadas,
            Meia {
                tipo,
                segundos,
                quando,
                repetida: false,
            },
        );
    }

    fn entregar(&mut self, sessao_s: f32, pc_ms: u64, mut c: StewardCall) -> StewardCall {
        if c.key != LIMITES {
            c.key = format!("{}.{pc_ms}", c.key).into();
        }
        guardar(
            &mut self.entregues,
            Entregue {
                sessao_s,
                pc_ms,
                text: c.text.clone(),
            },
        );
        c
    }

    fn voltou_atras(&self, sessao_s: f32) -> bool {
        self.relogio.is_some_and(|r| sessao_s < r - FOLGA_S)
    }

    /// Flashback para `sessao_s`: o que é de depois disso não aconteceu.
    fn flashback(&mut self, sessao_s: f32) {
        self.relogio = Some(sessao_s);
        self.anterior = None;
        let valia = self.historico.last().map(|h| h.1);
        self.antes_do_flashback = self.antes_do_flashback.or(valia);
        self.historico.retain(|h| h.0 <= sessao_s);
        for v in [&mut self.eventos, &mut self.sozinhas, &mut self.contadas] {
            v.retain(|m| m.quando.sessao_s <= sessao_s);
        }
        self.vistos.retain(|v| v.2.sessao_s <= sessao_s);
        self.entregues.retain(|e| e.sessao_s <= sessao_s);
    }

    /// O primeiro pacote depois de um flashback. Não está confirmado que o jogo desfaça todos os
    /// contadores: um que continue como estava antes do flashback já foi dito, não se repete.
    fn o_que_o_jogo_nao_desfez(&mut self, now: Counters, sessao_s: f32) {
        let Some(antes) = self.antes_do_flashback.take() else {
            return;
        };
        let Some((_, base)) = self.historico.last().copied() else {
            return;
        };
        let fica = |agora: u8, antes: u8, base: u8| {
            if agora == antes {
                base.max(agora)
            } else {
                base
            }
        };
        let nova = Counters {
            track_limits: fica(now.track_limits, antes.track_limits, base.track_limits),
            penalties_s: fica(now.penalties_s, antes.penalties_s, base.penalties_s),
            drive_throughs: fica(
                now.drive_throughs,
                antes.drive_throughs,
                base.drive_throughs,
            ),
            stop_gos: fica(now.stop_gos, antes.stop_gos, base.stop_gos),
        };
        if nova != base {
            guardar(&mut self.historico, (sessao_s, nova));
        }
    }
}

/// Tira da lista a primeira que serve.
fn tirar(v: &mut Vec<Meia>, serve: impl Fn(&Meia) -> bool) -> Option<Meia> {
    v.iter().position(serve).map(|i| v.remove(i))
}

fn chamada(tipo: Tipo, segundos: u8) -> StewardCall {
    match tipo {
        Tipo::Tempo if segundos > 0 => StewardCall::segundos(segundos),
        Tipo::Tempo => StewardCall::novo("diretor.pen.tempo", TEMPO),
        Tipo::Passagem => StewardCall::novo("diretor.pen.boxes", DRIVE_THROUGH),
        Tipo::StopGo => StewardCall::novo("diretor.pen.stopgo", STOP_GO),
    }
}

fn guardar<T>(v: &mut Vec<T>, x: T) {
    if v.len() >= MAX_GUARDADAS {
        v.remove(0);
    }
    v.push(x);
}

#[cfg(test)]
mod tests;
