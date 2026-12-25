//! Os extras da volta no pipeline (contrato: `docs/formatos/EXTRAS-DA-VOLTA.md`): entrega cada
//! pacote ao gravador e dá os extras de cada volta quando ela sai.
//!
//! Uma falha aqui nunca chega à volta normal, ao rádio nem ao ecrã: um *panic* apanha-se, os
//! extras ficam desligados até à sessão seguinte e o motivo segue para o registo da app.

use std::panic::{AssertUnwindSafe, catch_unwind};

use drivingai_extras::{ExtrasVolta, Gravador, Quadro};
use drivingai_telemetry_f1::Packet;

/// Quadros de sessões diferentes por ler (os mais antigos saem primeiro).
const MAX_QUADROS: usize = 2;
/// Depois da classificação final o quadro ainda muda (últimos tempos): no máximo um por isto.
const QUADRO_CADA_MS: u64 = 2_000;

pub(crate) struct Extras {
    gravador: Gravador,
    /// Guarda também os dados dos outros carros (o servidor é que diz).
    concorrentes: bool,
    /// Rebentou nesta sessão: não se grava mais nada até à seguinte.
    desligado: bool,
    erro: Option<&'static str>,
    /// Voltas desta sessão que já saíram e não foram desfeitas.
    emitidas: [bool; 256],
    /// Já saiu alguma volta desta sessão, mesmo que depois a tenham desfeito.
    saiu_volta: bool,
    quadros: Vec<(u32, Box<Quadro>)>,
    quadro_ms: Option<u64>,
    /// Para os testes: o próximo pacote rebenta.
    #[cfg(test)]
    pub(crate) rebentar: bool,
}

impl Extras {
    pub(crate) fn novo() -> Self {
        Self {
            gravador: Gravador::novo(),
            concorrentes: false,
            desligado: false,
            erro: None,
            emitidas: [false; 256],
            saiu_volta: false,
            quadros: Vec::new(),
            quadro_ms: None,
            #[cfg(test)]
            rebentar: false,
        }
    }

    fn protegido<T>(&mut self, f: impl FnOnce(&mut Gravador) -> T) -> Option<T> {
        if self.desligado {
            return None;
        }
        let g = &mut self.gravador;
        // O estado que fica a meio deita-se fora a seguir: por isso não há mal em seguir.
        match catch_unwind(AssertUnwindSafe(|| f(g))) {
            Ok(v) => Some(v),
            Err(_) => {
                self.gravador = Gravador::novo();
                self.gravador.com_concorrentes(self.concorrentes);
                self.desligado = true;
                self.erro = Some(
                    "os extras da volta pararam por um erro interno: voltam na próxima sessão \
                     (as voltas normais continuam)",
                );
                None
            }
        }
    }

    /// Liga ou desliga os dados dos outros carros (ver [`Gravador::com_concorrentes`]).
    pub(crate) fn com_concorrentes(&mut self, ligado: bool) {
        self.concorrentes = ligado;
        self.gravador.com_concorrentes(ligado);
        if !ligado {
            self.quadros.clear();
        }
    }

    /// `flashback`: a volta e a distância (m) para onde o jogo voltou, se foi este pacote que o
    /// mostrou.
    pub(crate) fn ler(
        &mut self,
        f1: bool,
        packet: &Packet,
        flashback: Option<(u8, f32)>,
        generation: u32,
        now_ms: u64,
    ) {
        #[cfg(test)]
        let rebentar = std::mem::take(&mut self.rebentar);
        self.protegido(|g| {
            #[cfg(test)]
            assert!(!rebentar, "um erro de propósito, para o teste");
            g.ler(f1, packet, flashback);
        });
        // Depois do fim, os tempos que faltam chegam sem o piloto fechar mais voltas.
        if matches!(
            packet,
            Packet::FinalClassification(_) | Packet::SessionHistory(_)
        ) && self.gravador.acabou()
            && self
                .quadro_ms
                .is_none_or(|t| now_ms.saturating_sub(t) >= QUADRO_CADA_MS)
        {
            self.quadro(generation);
            self.quadro_ms = Some(now_ms);
        }
    }

    /// Os extras da volta `numero`, que saiu agora. Se a volta com este número já tinha saído e
    /// não foi desfeita, vai sem eles: não se sabe qual das duas fica no servidor.
    pub(crate) fn volta(&mut self, numero: u8, tempo_ms: Option<u32>) -> Option<Box<ExtrasVolta>> {
        let repetida = std::mem::replace(&mut self.emitidas[usize::from(numero)], true);
        self.saiu_volta = true;
        let x = self.protegido(|g| g.volta(numero, tempo_ms)).flatten();
        x.filter(|_| !repetida).map(Box::new)
    }

    /// Um flashback desfez esta volta, que já tinha saído.
    pub(crate) fn desfeita(&mut self, numero: u8) {
        self.emitidas[usize::from(numero)] = false;
    }

    pub(crate) fn nova_sessao(&mut self) {
        self.gravador.limpar();
        self.desligado = false;
        self.emitidas = [false; 256];
        self.saiu_volta = false;
        self.quadro_ms = None;
    }

    /// Deixa pronto o quadro dos concorrentes, se mudou desde a última vez. Antes da primeira volta
    /// da sessão fica para depois: a app ainda não tem onde o guardar e perdia-se.
    pub(crate) fn quadro(&mut self, generation: u32) {
        if !self.saiu_volta {
            return;
        }
        let Some(q) = self.protegido(Gravador::quadro).flatten() else {
            return;
        };
        match self.quadros.last_mut() {
            Some((g, antigo)) if *g == generation => *antigo = q,
            _ => {
                if self.quadros.len() >= MAX_QUADROS {
                    self.quadros.remove(0);
                }
                self.quadros.push((generation, q));
            }
        }
    }

    pub(crate) fn tirar_quadros(&mut self) -> Vec<(u32, Box<Quadro>)> {
        std::mem::take(&mut self.quadros)
    }

    pub(crate) fn tirar_erro(&mut self) -> Option<&'static str> {
        self.erro.take()
    }

    pub(crate) fn bytes(&self) -> usize {
        self.gravador.bytes()
    }
}
