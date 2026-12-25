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
//! ([`ESPERA_MS`]) e só vale sozinho se este não mexer.
//!
//! Num flashback nada se zera: os contadores voltam atrás com o jogo e o pacote seguinte
//! compara-se com esse. O que se esquece é o que estava à espera de um tempo apagado (pelo
//! relógio da sessão, que também volta atrás).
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

/// Quanto tempo (relógio do PC) o evento e o contador da mesma penalização podem chegar um
/// depois do outro. O jogo manda os dois no mesmo instante; isto é folga para pacotes perdidos.
pub const ESPERA_MS: u64 = 2_000;
/// Saltos que o jogo não dá num pacote (pacote estragado) não se dizem.
const MAX_SEGUNDOS: u8 = 120;
const MAX_SALTO: u8 = 5;
/// Folga do relógio da sessão entre pacotes trocados: mais do que isto para trás é um flashback.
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

/// O que o diretor desportivo tem a dizer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StewardCall {
    /// Cada penalização com a sua chave: duas seguidas dizem-se as duas; os avisos de limites
    /// substituem-se ("três" substitui "dois").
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
        Self::novo("diretor.limites", text)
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
}

#[derive(Debug, Default)]
pub struct Steward {
    last: Option<Counters>,
    /// Eventos à espera do contador.
    eventos: Vec<Meia>,
    /// Subidas do contador já ditas, à espera do evento (que então não se diz).
    contadas: Vec<Meia>,
    /// O que se entregou há pouco e o tempo da sessão em que foi.
    entregues: Vec<(f32, StewardCall)>,
}

impl Steward {
    pub fn new() -> Self {
        Self::default()
    }

    /// Sessão nova: o próximo pacote é a nova base (não se diz nada). Não é para os flashbacks.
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
        let (tipo, segundos) = match penalty_type {
            DE_TEMPO if (1..=MAX_SEGUNDOS).contains(&segundos) => (Tipo::Tempo, segundos),
            DE_TEMPO => (Tipo::Tempo, 0),
            PASSAGEM_PELAS_BOXES => (Tipo::Passagem, 0),
            PARAGEM => (Tipo::StopGo, 0),
            // Sem contador: diz-se já. O número de lugares não vem no evento.
            NA_GRELHA => {
                return self.uma_vez(StewardCall::novo("diretor.pen.grelha", GRELHA), quando);
            }
            DESCLASSIFICACAO => {
                return self.uma_vez(
                    StewardCall::novo("diretor.pen.desclassificado", DESCLASSIFICADO),
                    quando,
                );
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
            },
        );
        None
    }

    pub fn on_lap_data(&mut self, now: Counters, quando: Quando) -> Vec<StewardCall> {
        self.esquecer_o_apagado(quando);
        let mut out = Vec::new();
        // Primeiro pacote (app aberta a meio da sessão): não diz o que já vinha de trás.
        if let Some(before) = self.last.replace(now) {
            let subiu = |agora: u8, antes: u8, max: u8| {
                Some(agora.saturating_sub(antes)).filter(|n| (1..=max).contains(n))
            };
            if subiu(now.track_limits, before.track_limits, MAX_SALTO).is_some() {
                out.push(StewardCall::limites(now.track_limits));
            }
            if let Some(n) = subiu(now.penalties_s, before.penalties_s, MAX_SEGUNDOS) {
                self.subiram_segundos(n, quando, &mut out);
            }
            for (tipo, n) in [
                (
                    Tipo::Passagem,
                    subiu(now.drive_throughs, before.drive_throughs, MAX_SALTO),
                ),
                (
                    Tipo::StopGo,
                    subiu(now.stop_gos, before.stop_gos, MAX_SALTO),
                ),
            ] {
                let Some(n) = n else { continue };
                for _ in 0..n {
                    match self.eventos.iter().position(|e| e.tipo == tipo) {
                        Some(i) => {
                            self.eventos.remove(i);
                        }
                        None => guardar(
                            &mut self.contadas,
                            Meia {
                                tipo,
                                segundos: 0,
                                quando,
                            },
                        ),
                    }
                }
                out.push(chamada(tipo, 0));
            }
        }
        // Eventos cujo contador não mexeu: valem sozinhos.
        let venceu = |m: &Meia| quando.pc_ms.saturating_sub(m.quando.pc_ms) >= ESPERA_MS;
        self.contadas.retain(|c| !venceu(c));
        self.eventos.retain(|e| {
            if venceu(e) {
                out.push(chamada(e.tipo, e.segundos));
            }
            !venceu(e)
        });
        for c in &out {
            guardar(&mut self.entregues, (quando.sessao_s, c.clone()));
        }
        out
    }

    /// Depois de um flashback para `sessao_s`: o texto é de uma penalização (ou aviso) de antes
    /// desse momento, que continua a contar?
    pub fn ainda_vale(&self, texto: &str, sessao_s: f32) -> bool {
        self.entregues
            .iter()
            .any(|(t, c)| *t <= sessao_s && c.text == texto)
    }

    /// O contador dos segundos subiu `n`.
    fn subiram_segundos(&mut self, n: u8, quando: Quando, out: &mut Vec<StewardCall>) {
        // O evento com esse valor; senão, todos os que esperavam (deu mais do que uma ao mesmo
        // tempo, ou o `time` do evento não é o valor: manda o contador).
        let e_deste = |e: &Meia| e.tipo == Tipo::Tempo && e.segundos == n;
        let usados: Vec<u8> = match self.eventos.iter().position(e_deste) {
            Some(i) => vec![self.eventos.remove(i).segundos],
            None => {
                let v = self.eventos.iter().filter(|e| e.tipo == Tipo::Tempo);
                let v = v.map(|e| e.segundos).collect();
                self.eventos.retain(|e| e.tipo != Tipo::Tempo);
                v
            }
        };
        let soma: u32 = usados.iter().map(|&s| u32::from(s)).sum();
        // Duas diferentes de uma vez, e o total bate certo: cada uma pelo seu nome.
        if soma == u32::from(n) && usados.len() == 2 && usados[0] != usados[1] {
            out.extend(usados.iter().map(|&s| StewardCall::segundos(s)));
            return;
        }
        out.push(StewardCall::segundos(n));
        let falta = u32::from(n).saturating_sub(soma);
        if falta > 0 && (usados.is_empty() || !usados.contains(&0)) {
            guardar(
                &mut self.contadas,
                Meia {
                    tipo: Tipo::Tempo,
                    segundos: falta as u8,
                    quando,
                },
            );
        }
    }

    /// Entrega uma vez: o mesmo evento repetido há pouco não se diz outra vez.
    fn uma_vez(&mut self, c: StewardCall, quando: Quando) -> Option<StewardCall> {
        let repetida = self.entregues.iter().any(|(t, d)| {
            d.key == c.key && (quando.sessao_s - t).abs() * 1_000.0 < ESPERA_MS as f32
        });
        if repetida {
            return None;
        }
        guardar(&mut self.entregues, (quando.sessao_s, c.clone()));
        Some(c)
    }

    /// O relógio da sessão voltou atrás (flashback): o que é de depois disso não aconteceu.
    fn esquecer_o_apagado(&mut self, quando: Quando) {
        let apagado = |t: f32| t > quando.sessao_s + FOLGA_S;
        self.eventos.retain(|m| !apagado(m.quando.sessao_s));
        self.contadas.retain(|m| !apagado(m.quando.sessao_s));
        self.entregues.retain(|(t, _)| !apagado(*t));
    }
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
