//! Acompanhar a gravação durante a sessão: quando começar, quando desistir de um gravador que
//! não grava, quando voltar a tentar (com calma) e o que dizer ao piloto.
//!
//! Tudo aqui é lógica pura (o relógio vem de fora), para se testar sem Windows nem jogo. A
//! app dá um passo por segundo.

use std::collections::VecDeque;
use std::time::{Duration, Instant};

use crate::TipoMomento;
use crate::gravador::{Erro, Saude};
use crate::momentos::SemClip;

/// Com dados do jogo a chegar e este tempo sem vídeo novo, o gravador está encravado. Um
/// pedaço pode demorar até ~25 s a sair (15 s esticado e 10 s a fechar).
pub const SEM_VIDEO: Duration = Duration::from_secs(30);
/// Jogo aberto sem janela que se possa gravar: volta-se a ver de tanto em tanto.
pub const OUTRA_JANELA: Duration = Duration::from_secs(15);
/// A janela do jogo fechou (ex.: mudou entre janela e ecrã inteiro): espera curta.
const JANELA_FECHOU: Duration = Duration::from_secs(5);
/// Esperas depois de cada falha seguida, em segundos (a última repete-se).
const ESPERAS_S: [u64; 4] = [5, 15, 30, 60];
/// A gravar bem há este tempo, as falhas antigas deixam de contar.
const CORREU_BEM: Duration = Duration::from_secs(60);

/// O que se passa com a gravação, para o piloto. Verdadeiro: "a gravar" só com vídeo a sair.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Situacao {
    /// O jogo não está a enviar dados.
    EsperaJogo,
    /// O jogo envia dados, mas não há janela dele que se possa gravar neste PC.
    SemJanela,
    /// Ainda sem o primeiro vídeo.
    AArrancar,
    AGravar,
    /// O Windows recusou a captura, ou não sai vídeo. Volta-se a tentar.
    Recusada,
}

impl Situacao {
    pub const fn slug(self) -> &'static str {
        match self {
            Self::EsperaJogo => "espera_jogo",
            Self::SemJanela => "sem_janela",
            Self::AArrancar => "a_arrancar",
            Self::AGravar => "a_gravar",
            Self::Recusada => "recusada",
        }
    }
}

/// O que a app faz a seguir.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Passo {
    Nada,
    /// Tentar gravar (e dizer o resultado em [`Vigia::arrancou`]).
    Comecar,
    /// Deitar fora o gravador: parou ou encravou. `Some`: o erro, para os registos.
    Largar(Option<String>),
}

/// O estado da gravação ao longo de uma sessão de jogo.
#[derive(Debug, Default)]
pub struct Vigia {
    /// Falhas seguidas (arranque recusado, captura que parou com erro, ou sem vídeo).
    falhas: u32,
    /// Não tentar antes disto.
    proxima: Option<Instant>,
    /// Quando começou o gravador atual.
    comecou: Option<Instant>,
    /// Última vez que o jogo não estava a enviar dados (menus, pausa): nessa altura pode não
    /// haver imagens novas, e isso não é uma falha.
    sem_dados: Option<Instant>,
    /// A última tentativa não encontrou a janela.
    sem_janela: bool,
}

impl Vigia {
    /// Um passo, com o jogo aberto e os clips ligados. `a_chegar`: chegam dados do jogo neste
    /// momento. `saude`: a do gravador, se houver um. Só se começa a gravar com dados a
    /// chegar: sem eles o jogo pode já ter fechado, e a janela que falta não é uma falha.
    pub fn passo(&mut self, agora: Instant, a_chegar: bool, saude: Option<&Saude>) -> Passo {
        if !a_chegar {
            self.sem_dados = Some(agora);
        }
        let Some(s) = saude else {
            return if a_chegar && self.proxima.is_none_or(|t| agora >= t) {
                Passo::Comecar
            } else {
                Passo::Nada
            };
        };
        if s.parou {
            match &s.falha {
                Some(_) => self.falhou(agora),
                None => self.proxima = Some(agora + JANELA_FECHOU),
            }
            return Passo::Largar(s.falha.clone());
        }
        let ultimo = s.ultimo_pedaco.and_then(|d| agora.checked_sub(d));
        let desde = [self.comecou, self.sem_dados, ultimo]
            .into_iter()
            .flatten()
            .max();
        if desde.is_some_and(|t| agora.saturating_duration_since(t) >= SEM_VIDEO) {
            self.falhou(agora);
            let porque = s
                .falha
                .clone()
                .unwrap_or_else(|| "o Windows não deu imagens do jogo".into());
            return Passo::Largar(Some(format!(
                "{} s sem vídeo: {porque}",
                SEM_VIDEO.as_secs()
            )));
        }
        if s.ultimo_pedaco.is_some()
            && self
                .comecou
                .is_some_and(|t| agora.saturating_duration_since(t) >= CORREU_BEM)
        {
            self.falhas = 0;
        }
        Passo::Nada
    }

    /// O resultado de uma tentativa de gravar.
    pub fn arrancou(&mut self, agora: Instant, r: Result<(), &Erro>) {
        self.sem_janela = matches!(r, Err(Erro::SemJanela(_)));
        match r {
            Ok(()) => self.comecou = Some(agora),
            Err(Erro::SemJanela(_)) => self.proxima = Some(agora + OUTRA_JANELA),
            Err(_) => self.falhou(agora),
        }
    }

    fn falhou(&mut self, agora: Instant) {
        let i = (self.falhas as usize).min(ESPERAS_S.len() - 1);
        self.proxima = Some(agora + Duration::from_secs(ESPERAS_S[i]));
        self.falhas = self.falhas.saturating_add(1);
    }

    /// O que dizer ao piloto. `a_chegar`: chegam dados do jogo neste momento.
    pub fn situacao(&self, a_chegar: bool, saude: Option<&Saude>) -> Situacao {
        match saude {
            Some(s) if s.ultimo_pedaco.is_some() && !s.parou => Situacao::AGravar,
            None if !a_chegar => Situacao::EsperaJogo,
            None if self.sem_janela => Situacao::SemJanela,
            // Depois de uma falha, só volta a dizer que está bem quando sair vídeo.
            _ if self.falhas > 0 => Situacao::Recusada,
            _ => Situacao::AArrancar,
        }
    }
}

/// Passagens pela meta lembradas.
const MAX_LINHAS: usize = 8;

#[derive(Debug, Clone, Copy)]
struct Passagem {
    /// A volta que começou aqui.
    volta: u8,
    quando: Instant,
    /// Viu-se o número mudar, com dados a chegar antes e depois: a hora é a da meta.
    certa: bool,
    /// Os dados pararam depois desta passagem (pausa): o relógio da volta também.
    pausa: bool,
}

/// Quando o carro passou na meta, no relógio real (o da volta do jogo pára nas pausas). A
/// volta fechada só chega à app muito depois (~800 m, ou 20 s).
#[derive(Debug, Default)]
pub struct Linhas {
    passagens: VecDeque<Passagem>,
    com_dados: bool,
}

impl Linhas {
    /// A volta em curso neste momento (`None`: não chegam dados do jogo).
    pub fn ver(&mut self, volta: Option<u8>, agora: Instant) {
        match volta {
            Some(n) if self.passagens.back().is_none_or(|p| p.volta != n) => {
                self.passagens.push_back(Passagem {
                    volta: n,
                    quando: agora,
                    certa: self.com_dados,
                    pausa: false,
                });
                if self.passagens.len() > MAX_LINHAS {
                    self.passagens.pop_front();
                }
            }
            Some(_) => {}
            // Uma pausa logo a seguir à meta não pode fazer esquecer a hora da meta.
            None => {
                if let Some(p) = self.passagens.back_mut() {
                    p.pausa = true;
                }
            }
        }
        self.com_dados = volta.is_some();
    }

    /// Quando acabou a volta `numero`: quando começou a seguinte. Se a seguinte não começou
    /// (a última de uma corrida), a hora em que esta começou mais o tempo dela, se não houve
    /// pausas. `None`: não se sabe ao certo (antes nenhum clip do que um do sítio errado).
    pub fn fim(&self, numero: u8, tempo: Duration, agora: Instant) -> Option<Instant> {
        let seguinte = numero.wrapping_add(1);
        let p = self
            .passagens
            .iter()
            .rev()
            .find(|p| p.volta == seguinte || p.volta == numero)?;
        if !p.certa {
            return None;
        }
        if p.volta == seguinte {
            return Some(p.quando);
        }
        let fim = p.quando + tempo;
        (!p.pausa && fim <= agora).then_some(fim)
    }
}

/// O último clip, ou porque não o houve, para o piloto.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ultimo {
    Guardado {
        tipo: TipoMomento,
        /// Quando se guardou (segundos desde 1970).
        unix_s: u64,
    },
    Sem(SemClip),
    /// Guardou-se, mas quase sem imagem ([`crate::ClipPronto::quase_sem_imagem`]).
    SemImagem,
    /// Pediu-se o clip, mas não se conseguiu juntar ou guardar.
    Perdido,
    /// A pasta dos clips está cheia.
    Cheia,
}

impl Ultimo {
    pub const fn slug(self) -> &'static str {
        match self {
            Self::Guardado { .. } => "guardado",
            Self::Sem(SemClip::NaoConta) => "nao_conta",
            Self::Sem(SemClip::PrimeiraVolta) => "primeira",
            Self::Sem(SemClip::PrimeiraNaCondicao) => "primeira_condicao",
            Self::Sem(SemClip::NaoMelhorou) => "nao_melhorou",
            Self::Sem(SemClip::Corrida) => "corrida",
            Self::Sem(SemClip::SemVideo) => "sem_video",
            Self::Sem(SemClip::Teto) => "teto",
            Self::SemImagem => "sem_imagem",
            Self::Perdido => "perdido",
            Self::Cheia => "cheia",
        }
    }

    /// O que fica à vista depois disto: um clip guardado nesta sessão (ou o aviso de que saiu
    /// sem imagem) não sai por uma volta normal a seguir, só por outro clip ou por um problema.
    /// Numa corrida, "ainda sem clips" não tapa nada do que já aconteceu nela.
    pub fn depois_de(self, antes: Option<Self>) -> Self {
        match (self, antes) {
            (Self::Sem(SemClip::Corrida), Some(antes)) => antes,
            (
                Self::Sem(
                    SemClip::NaoConta
                    | SemClip::PrimeiraVolta
                    | SemClip::PrimeiraNaCondicao
                    | SemClip::NaoMelhorou,
                ),
                Some(clip @ (Self::Guardado { .. } | Self::SemImagem)),
            ) => clip,
            _ => self,
        }
    }
}
