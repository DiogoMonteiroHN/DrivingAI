//! Pedidos de clip: espera que o anel tenha o vídeo de depois do momento e junta os
//! pedaços que o cobrem.

use crate::join::{JoinError, join_segments};
use crate::ring::{Ring, Segment};
use crate::{ClipPronto, MAX_CLIP_BYTES, MAX_CLIP_MS, Momento, Perfil};

/// Quantos pedidos podem estar à espera ao mesmo tempo (os outros são recusados: não se
/// junta vídeo sem fim se a telemetria disparar muitos momentos seguidos).
pub const MAX_PEDIDOS: usize = 4;

/// Um momento a cobrir de `de_ms` a `ate_ms`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Pedido {
    momento: Momento,
    de_ms: u64,
    ate_ms: u64,
}

/// O que aconteceu a um pedido.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Resultado {
    Pronto(ClipPronto),
    /// Não havia vídeo que servisse (anel vazio, pedaços estragados, grande demais).
    Falhou {
        momento: Momento,
        erro: JoinError,
    },
}

/// O anel mais os pedidos à espera.
#[derive(Debug)]
pub struct Clipper {
    perfil: Perfil,
    ring: Ring,
    pedidos: Vec<Pedido>,
    /// Fim do último clip feito: um momento já coberto por ele não gera outro clip igual.
    ultimo_ate_ms: Option<u64>,
}

impl Clipper {
    pub fn new(perfil: Perfil) -> Self {
        Self {
            perfil,
            ring: Ring::new(perfil.anel_ms, perfil.anel_max_bytes),
            pedidos: Vec::new(),
            ultimo_ate_ms: None,
        }
    }

    pub fn perfil(&self) -> Perfil {
        self.perfil
    }

    pub fn ring(&self) -> &Ring {
        &self.ring
    }

    /// Pede um clip à volta de `momento`. Devolve `false` se for recusado: momento que o
    /// modo leve não grava, já coberto pelo último clip, ou demasiados pedidos à espera.
    pub fn pedir(&mut self, momento: Momento) -> bool {
        if self.perfil.modo == crate::Modo::Leve && !momento.tipo.no_modo_leve() {
            return false;
        }
        if self
            .ultimo_ate_ms
            .is_some_and(|ate| momento.quando_ms <= ate)
        {
            return false;
        }
        if self.pedidos.iter().any(|p| momento.quando_ms <= p.ate_ms) {
            // Dois momentos colados (ex.: melhor curva e volta recorde na mesma volta): o
            // clip que já vai sair cobre os dois; fica o mais importante.
            if let Some(p) = self
                .pedidos
                .iter_mut()
                .find(|p| momento.quando_ms <= p.ate_ms)
                && prioridade(momento.tipo) > prioridade(p.momento.tipo)
            {
                p.momento.tipo = momento.tipo;
            }
            return false;
        }
        if self.pedidos.len() >= MAX_PEDIDOS {
            return false;
        }
        let ate_ms = momento.quando_ms + self.perfil.depois_ms;
        let de_ms = momento
            .quando_ms
            .saturating_sub(self.perfil.antes_ms)
            .max(ate_ms.saturating_sub(MAX_CLIP_MS));
        self.pedidos.push(Pedido {
            momento,
            de_ms,
            ate_ms,
        });
        true
    }

    /// Junta um pedaço ao anel e devolve os pedidos que ficaram prontos com ele.
    pub fn push(&mut self, seg: Segment) -> Vec<Resultado> {
        if !self.ring.push(seg) {
            return Vec::new();
        }
        let fim = self.ring.end_ms().unwrap_or(0);
        self.resolver(|p| fim >= p.ate_ms)
    }

    /// Fecha os pedidos à espera com o vídeo que houver (fim da sessão ou da captura).
    pub fn flush(&mut self) -> Vec<Resultado> {
        self.resolver(|_| true)
    }

    /// Fecha, com o vídeo que houver, os pedidos cujo fim (`ate_ms`) passou há mais de
    /// `espera_ms` sem chegar vídeo que o cubra.
    pub fn expirar(&mut self, agora_ms: u64, espera_ms: u64) -> Vec<Resultado> {
        self.resolver(|p| agora_ms >= p.ate_ms.saturating_add(espera_ms))
    }

    /// Esquece o vídeo e os pedidos (clips desligados ou o jogo fechou).
    pub fn clear(&mut self) {
        self.ring.clear();
        self.pedidos.clear();
    }

    fn resolver(&mut self, pronto: impl Fn(&Pedido) -> bool) -> Vec<Resultado> {
        let (prontos, espera): (Vec<_>, Vec<_>) = self.pedidos.drain(..).partition(|p| pronto(p));
        self.pedidos = espera;
        prontos.into_iter().map(|p| self.fazer(p)).collect()
    }

    fn fazer(&mut self, p: Pedido) -> Resultado {
        let segs = self.ring.window(p.de_ms, p.ate_ms);
        if segs.is_empty() {
            return Resultado::Falhou {
                momento: p.momento,
                erro: JoinError::Vazio,
            };
        }
        let bytes: Vec<&[u8]> = segs.iter().map(|s| s.mp4.as_slice()).collect();
        match join_segments(&bytes, MAX_CLIP_BYTES) {
            Ok((mp4, usados)) => {
                let usados = &segs[usados];
                let de_ms = usados.first().map_or(p.de_ms, |s| s.start_ms);
                let ate_ms = usados.last().map_or(p.ate_ms, |s| s.end_ms);
                self.ultimo_ate_ms = Some(ate_ms);
                Resultado::Pronto(ClipPronto {
                    momento: p.momento,
                    de_ms,
                    ate_ms,
                    mp4,
                })
            }
            Err(erro) => Resultado::Falhou {
                momento: p.momento,
                erro,
            },
        }
    }
}

fn prioridade(t: crate::TipoMomento) -> u8 {
    match t {
        crate::TipoMomento::MelhorCurva => 0,
        crate::TipoMomento::VoltaRecorde => 1,
        crate::TipoMomento::DesafioSemanal => 2,
    }
}
