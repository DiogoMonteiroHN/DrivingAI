//! Quando gravar (PLANO §4.27): só momentos que a telemetria já deteta, nunca a corrida
//! toda. A app dá cada volta fechada ([`VoltaResumo`]) e o detetor diz que momentos houve.
//!
//! - **Volta recorde:** volta válida e completa mais rápida do que a melhor desta sessão
//!   (na mesma condição). A primeira volta válida não conta: é recorde por ser a primeira.
//! - **Melhor curva:** a curva desta volta onde se ganhou mais tempo face à referência
//!   (pelo menos [`GANHO_MIN_MS`]), só se acabou há pouco o bastante para ainda estar no
//!   anel. No máximo uma a cada [`CURVA_A_CADA`] voltas.
//! - **Desafio semanal:** a volta é do desafio (a app sabe a pista e o carro) e é a melhor
//!   da sessão nele.
//! - No máximo [`MAX_POR_SESSAO`] clips por sessão. Os momentos de uma volta juntam-se num
//!   só clip e contam como um.

use crate::{Momento, TipoMomento};

/// Ganho mínimo numa curva, face à referência, para contar como "melhor curva" (ms).
pub const GANHO_MIN_MS: i32 = 150;
/// No máximo um clip de curva a cada tantas voltas.
pub const CURVA_A_CADA: u32 = 3;
/// No máximo tantos clips por sessão.
pub const MAX_POR_SESSAO: u32 = 10;

/// Uma curva de uma volta fechada.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CurvaResumo {
    pub curva: u8,
    /// Tempo no troço face à referência (ms; negativo = mais rápido).
    pub delta_ms: Option<i32>,
    /// Quanto antes do fim da volta o piloto saiu da curva (ms), se se sabe.
    pub saida_antes_do_fim_ms: Option<u32>,
}

/// O que o detetor precisa de uma volta fechada.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VoltaResumo {
    /// Muda a cada sessão nova.
    pub sessao: u32,
    /// Condição da pista, como texto estável: recordes não se misturam. Só o que muda mesmo o
    /// que é uma volta boa (seco ou molhado): cada condição tem a sua primeira volta, sem clip.
    pub condicao: String,
    /// Válida, completa, sem boxes, sem flashback.
    pub conta: bool,
    pub tempo_ms: u32,
    pub curvas: Vec<CurvaResumo>,
    /// A volta é do desafio semanal desta semana (pista e carro).
    pub desafio: bool,
}

/// Porque a última volta não deu clip (para o dizer ao piloto).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SemClip {
    /// A volta não conta: anulada, incompleta, com boxes ou com flashback.
    NaoConta,
    /// A primeira volta válida da sessão: ainda não há nada para bater.
    PrimeiraVolta,
    /// O mesmo com a pista neste estado, depois de voltas com ela noutro (seca ou molhada).
    PrimeiraNaCondicao,
    /// Não bateu a melhor volta da sessão.
    NaoMelhorou,
    /// Bateu, mas não havia vídeo dela (o gravador não estava a gravar, ou já o largou).
    SemVideo,
    /// Já se gravaram os clips todos desta sessão ([`MAX_POR_SESSAO`]).
    Teto,
}

#[derive(Debug, Default)]
pub struct Detetor {
    sessao: Option<u32>,
    /// Melhor volta da sessão por condição (ms).
    melhores: Vec<(String, u32)>,
    melhor_desafio: Option<u32>,
    voltas_desde_curva: u32,
    clips: u32,
    sem_clip: Option<SemClip>,
}

impl Detetor {
    pub fn new() -> Self {
        Self {
            voltas_desde_curva: CURVA_A_CADA,
            ..Self::default()
        }
    }

    /// Porque a última volta dada não pediu nenhum clip (`None`: pediu, ou ainda não houve
    /// voltas).
    pub fn sem_clip(&self) -> Option<SemClip> {
        self.sem_clip
    }

    /// Momentos de uma volta que fechou em `fechou_ms` (relógio do gravador).
    /// `max_atras_ms` é quanto antes do fim da volta uma curva ainda tem o "antes" do clip
    /// no anel: curvas mais antigas não se pedem. `aceita` diz se um momento dá mesmo um
    /// clip (há gravador, o vídeo ainda está no anel, o modo grava esse momento): os que
    /// não dão não contam para o teto. Dar **todas** as voltas da sessão, mesmo sem gravar,
    /// para o recorde ser o da sessão.
    pub fn volta(
        &mut self,
        v: &VoltaResumo,
        fechou_ms: u64,
        max_atras_ms: u64,
        aceita: impl Fn(&Momento) -> bool,
    ) -> Vec<Momento> {
        if self.sessao != Some(v.sessao) {
            *self = Self::new();
            self.sessao = Some(v.sessao);
        }
        self.voltas_desde_curva = self.voltas_desde_curva.saturating_add(1);
        let mut out = Vec::new();
        if !v.conta || v.tempo_ms == 0 {
            self.sem_clip = Some(SemClip::NaoConta);
            return out;
        }
        let em = |tipo| Momento {
            tipo,
            quando_ms: fechou_ms,
        };

        // Volta recorde (não a primeira).
        let anterior = self
            .melhores
            .iter()
            .find(|(c, _)| *c == v.condicao)
            .map(|(_, t)| *t);
        let outra_condicao = anterior.is_none() && !self.melhores.is_empty();
        match anterior {
            Some(t) if v.tempo_ms < t => out.push(em(TipoMomento::VoltaRecorde)),
            _ => {}
        }
        if anterior.is_none_or(|t| v.tempo_ms < t) {
            self.melhores.retain(|(c, _)| *c != v.condicao);
            self.melhores.push((v.condicao.clone(), v.tempo_ms));
        }

        // Desafio semanal: a melhor volta da sessão no desafio (a primeira também conta:
        // é a volta que o piloto vai querer ver).
        if v.desafio && self.melhor_desafio.is_none_or(|t| v.tempo_ms < t) {
            self.melhor_desafio = Some(v.tempo_ms);
            out.push(em(TipoMomento::DesafioSemanal));
        }

        // Melhor curva: a de maior ganho que ainda está no anel.
        if self.voltas_desde_curva >= CURVA_A_CADA {
            let curva = v
                .curvas
                .iter()
                .filter_map(|c| Some((c.delta_ms?, c.saida_antes_do_fim_ms?)))
                .filter(|(d, atras)| *d <= -GANHO_MIN_MS && u64::from(*atras) <= max_atras_ms)
                .min_by_key(|(d, _)| *d);
            if let Some((_, atras)) = curva {
                let m = Momento {
                    tipo: TipoMomento::MelhorCurva,
                    quando_ms: fechou_ms.saturating_sub(u64::from(atras)),
                };
                if aceita(&m) {
                    self.voltas_desde_curva = 0;
                    out.push(m);
                }
            }
        }

        // Se nada sair, foi por esta ordem: não havia momento, não havia vídeo, ou o teto.
        self.sem_clip = Some(match (out.is_empty(), anterior) {
            (false, _) => SemClip::SemVideo,
            (true, None) if outra_condicao => SemClip::PrimeiraNaCondicao,
            (true, None) => SemClip::PrimeiraVolta,
            (true, Some(_)) => SemClip::NaoMelhorou,
        });
        out.retain(|m| aceita(m));
        if !out.is_empty() {
            self.sem_clip = Some(SemClip::Teto);
        }
        // Teto por sessão. O clip dos momentos todos desta volta é um só (ver
        // `Clipper::pedir`), com o nome do mais importante, que vai primeiro.
        out.sort_by_key(|m| std::cmp::Reverse(importancia(m.tipo)));
        if self.clips >= MAX_POR_SESSAO {
            out.clear();
        }
        if !out.is_empty() {
            self.clips += 1;
            self.sem_clip = None;
        }
        out
    }

    /// Um clip pedido não ficou guardado: não conta para o teto.
    pub fn perdeu_se(&mut self) {
        self.clips = self.clips.saturating_sub(1);
    }
}

fn importancia(t: TipoMomento) -> u8 {
    match t {
        TipoMomento::DesafioSemanal => 2,
        TipoMomento::VoltaRecorde => 1,
        TipoMomento::MelhorCurva => 0,
    }
}
