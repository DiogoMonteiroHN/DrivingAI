//! Um conselheiro que rebenta (*panic*) não cala o engenheiro inteiro. É o que os extras da volta já fazem
//! ([`crate::extras`]), por conselheiro: desliga-se só esse até à sessão seguinte, o que ele sabia, as ordens
//! em vigor que deu e as frases dele que esperavam pela vez deitam-se fora, e o motivo segue para o registo da
//! app. O carro ao lado, as bandeiras, o diretor e os outros conselheiros continuam.
//!
//! **O que pode ficar a meio.** Enquanto corre, o conselheiro está fora do [`Pipeline`] e recebe-o por
//! `&mut`: se rebenta, o estado dele perde-se inteiro (fica um novo), mas o que já tinha mudado no `Pipeline`
//! fica. É aceitável porque só mexe lá por chamadas que acabam o que começam, e nenhuma guarda outra a meio:
//!
//! - a fila do árbitro: a frase entrou inteira ou não entrou, e as dele saem a seguir;
//! - `said`, o carro, o combustível e os pneus só os lê, ou marca-lhes uma frase como dita ou por dizer: no
//!   pior caso uma frase dessas diz-se uma vez a mais, ou a menos;
//! - a sombra: falta uma linha;
//! - as ordens em vigor refazem-se logo ([`Pipeline::rever_ordens`]) sem o que era dele.
//!
//! **Quem lê o que outro sabe.** As prioridades, o resumo do carro ou os pedidos precisam de saber em que volta o
//! engenheiro manda parar, ou onde ele perde tempo. Essas contas são do conselheiro que as faz: passam por
//! [`Rede::le`] e, se rebentarem, desliga-se esse, e não quem perguntou.
//!
//! Dos pedidos por voz que rebentaram guarda-se uma coisa: ele disse que fica em pista. Já não o podia voltar a
//! dizer, e o engenheiro mandava-o parar contra a vontade dele ([`crate::pedidos::Pedidos::so_se_fica`]).
//!
//! Um *panic* não deixa memória estragada (o projeto não tem `unsafe`), e sem rebentar isto não custa nada que
//! se meça: é uma chamada e um teste de um bit por conselheiro.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::atomic::{AtomicU8, Ordering::Relaxed};
use std::sync::{Mutex, PoisonError};

use drivingai_engineer::arbiter::CORNER_KEY;
use drivingai_engineer::priorities::{ANNOUNCE_KEY, CONFIRM_KEY, SLIP_KEY};

use super::boxes::PLANO_VOLTA;
use super::{CHEGA, Conselheiro, Conselheiros, LEVANTAR, SAIDA, da_bateria};
use crate::Pipeline;
use crate::pedidos::{BOX, e_resposta};

/// O momento em que outro lê o que este conselheiro sabe ([`Rede::le`]).
const LEITURA: &str = "leitura";

/// Quem é cada conselheiro.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Quem {
    Prioridades,
    Energia,
    Pneus,
    Aderencia,
    Boxes,
    Pedidos,
}

impl Quem {
    #[cfg(test)]
    pub(crate) const TODOS: [Quem; 6] = [
        Quem::Prioridades,
        Quem::Energia,
        Quem::Pneus,
        Quem::Aderencia,
        Quem::Boxes,
        Quem::Pedidos,
    ];

    fn bit(self) -> u8 {
        1 << self as u8
    }

    /// Como se lhe chama no registo.
    fn nome(self) -> &'static str {
        match self {
            Quem::Prioridades => "prioridades das curvas",
            Quem::Energia => "bateria",
            Quem::Pneus => "pneus e combustível",
            Quem::Aderencia => "aderência",
            Quem::Boxes => "chamada às boxes",
            Quem::Pedidos => "pedidos por voz",
        }
    }

    /// A frase com esta chave é dele? `corrida`: valem as regras de voz de corrida (fora delas, os conselhos
    /// das curvas são do treinador).
    fn dele(self, chave: &str, corrida: bool) -> bool {
        match self {
            Quem::Prioridades => {
                [ANNOUNCE_KEY, CONFIRM_KEY, SLIP_KEY].contains(&chave)
                    || corrida && chave.starts_with(CORNER_KEY)
            }
            Quem::Energia => da_bateria(chave),
            Quem::Pneus => [SAIDA, LEVANTAR, CHEGA].contains(&chave),
            Quem::Aderencia => false,
            Quem::Boxes => [PLANO_VOLTA, BOX].contains(&chave),
            Quem::Pedidos => chave == BOX || e_resposta(chave),
        }
    }
}

/// Quem está desligado, e porquê.
#[derive(Debug, Default)]
pub(crate) struct Rede {
    desligados: AtomicU8,
    /// Quem rebentou, e em que momento, onde não se pode mexer em nada (só a ler): arruma-se a seguir.
    por_arrumar: Mutex<Vec<(Quem, &'static str)>>,
    /// Para o registo da app. Só quem foi e o que fazia: nada do piloto.
    erros: Vec<String>,
    /// Para os testes: rebenta uma vez, a este conselheiro, neste momento, depois de ele fazer o que tinha a
    /// fazer. Sem isto um erro num teste não se apanha: o teste falha, como sempre.
    #[cfg(test)]
    pub(crate) rebentar: std::sync::Mutex<Option<(Quem, &'static str)>>,
    #[cfg(test)]
    pub(crate) apanha: bool,
    /// Para os testes: quantas vezes passa por esse momento antes de rebentar.
    #[cfg(test)]
    pub(crate) espera: std::sync::atomic::AtomicUsize,
}

impl Rede {
    pub(crate) fn desligado(&self, quem: Quem) -> bool {
        self.desligados.load(Relaxed) & quem.bit() != 0
    }

    /// Faz `f`, e apanha-lhe o erro. `None`: rebentou.
    fn apanhar<T>(f: impl FnOnce() -> T, _propaga: bool) -> Option<T> {
        match catch_unwind(AssertUnwindSafe(f)) {
            Ok(v) => Some(v),
            #[cfg(test)]
            Err(e) if _propaga => std::panic::resume_unwind(e),
            Err(_) => None,
        }
    }

    #[cfg(test)]
    fn propaga(&self) -> bool {
        !self.apanha
    }

    #[cfg(not(test))]
    fn propaga(&self) -> bool {
        false
    }

    /// Para os testes: é agora que este rebenta?
    #[cfg(test)]
    fn rebenta(&self, quem: Quem, momento: &str) {
        let mut r = self.rebentar.lock().unwrap_or_else(|e| e.into_inner());
        let e_este = |r: &mut (Quem, &'static str)| {
            let este = r.0 == quem && r.1 == momento;
            let faltam = self.espera.load(Relaxed);
            if este && faltam > 0 {
                self.espera.store(faltam - 1, Relaxed);
            }
            este && faltam == 0
        };
        let agora = r.take_if(e_este).is_some();
        drop(r);
        assert!(!agora, "um erro de propósito, para o teste");
    }

    #[cfg(not(test))]
    fn rebenta(&self, _quem: Quem, _momento: &str) {}

    /// Faz esta conta, que é deste conselheiro, onde não se pode mexer em nada. `None`: está desligado, ou
    /// rebentou agora, e desliga-se ([`Pipeline::arruma_quem_rebentou`]).
    fn tenta<T>(&self, quem: Quem, momento: &'static str, f: impl FnOnce() -> T) -> Option<T> {
        if self.desligado(quem) {
            return None;
        }
        let fez = || {
            self.rebenta(quem, momento);
            f()
        };
        let r = Self::apanhar(fez, self.propaga());
        if r.is_none() {
            self.desligados.fetch_or(quem.bit(), Relaxed);
            let mut fila = self
                .por_arrumar
                .lock()
                .unwrap_or_else(PoisonError::into_inner);
            fila.push((quem, momento));
        }
        r
    }

    /// O que este conselheiro sabe, para quem precisa de o ler ([`Self::tenta`]).
    pub(crate) fn le<T>(&self, quem: Quem, f: impl FnOnce() -> T) -> Option<T> {
        self.tenta(quem, LEITURA, f)
    }
}

impl Pipeline {
    /// Chama um conselheiro neste momento, fora do [`Pipeline`] que ele recebe. Se rebentar, desliga-se.
    pub(super) fn chama<C: Conselheiro>(
        &mut self,
        quem: Quem,
        momento: &'static str,
        onde: fn(&mut Conselheiros) -> &mut C,
        f: impl FnOnce(&mut C, &mut Pipeline),
    ) {
        if self.conselheiros.rede.desligado(quem) {
            return;
        }
        let mut c = std::mem::take(onde(&mut self.conselheiros));
        let propaga = self.conselheiros.rede.propaga();
        let fez = Rede::apanhar(
            || {
                f(&mut c, self);
                self.conselheiros.rede.rebenta(quem, momento);
            },
            propaga,
        );
        *onde(&mut self.conselheiros) = c;
        if fez.is_none() {
            self.desliga(quem, momento);
        }
    }

    /// Pergunta a um conselheiro se a frase com esta chave ainda serve. Se rebentar, ou se já está desligado,
    /// a que era dele não serve. (As respostas ao piloto ficam: a última diz-lhe que os pedidos pararam.)
    pub(super) fn pergunta_a(
        &self,
        quem: Quem,
        chave: &str,
        f: impl FnOnce() -> Option<bool>,
    ) -> Option<bool> {
        let r = self.conselheiros.rede.tenta(quem, "ainda_serve", f);
        r.unwrap_or_else(|| {
            let dele = quem != Quem::Pedidos && quem.dele(chave, self.em_corrida());
            dele.then_some(false)
        })
    }

    /// Faz o que o piloto pediu por voz. `None`: rebentou, e os pedidos ficam desligados.
    pub(crate) fn com_rede<T>(&mut self, f: impl FnOnce(&mut Pipeline) -> T) -> Option<T> {
        let propaga = self.conselheiros.rede.propaga();
        let fez = Rede::apanhar(
            || {
                let r = f(self);
                self.conselheiros.rede.rebenta(Quem::Pedidos, "falou");
                r
            },
            propaga,
        );
        if fez.is_none() {
            self.desliga(Quem::Pedidos, "falou");
        }
        fez
    }

    /// Arruma o que ficou de quem rebentou onde não se podia mexer em nada ([`Rede::tenta`]).
    pub(crate) fn arruma_quem_rebentou(&mut self) {
        let fila = self.conselheiros.rede.por_arrumar.get_mut();
        for (quem, momento) in std::mem::take(fila.unwrap_or_else(PoisonError::into_inner)) {
            self.desliga(quem, momento);
        }
    }

    /// Este rebentou: não se chama mais nesta sessão, e nada do que mandou continua a valer.
    fn desliga(&mut self, quem: Quem, momento: &'static str) {
        let c = &mut self.conselheiros;
        *c.rede.desligados.get_mut() |= quem.bit();
        c.rede.erros.push(format!(
            "conselheiro \"{}\": parou por um erro interno ({momento}) e volta na próxima sessão (os avisos \
             de segurança e os outros conselheiros continuam)",
            quem.nome()
        ));
        // Nada de ordens velhas: um conselheiro novo não mandou nada.
        match quem {
            Quem::Prioridades => {
                c.prioridades = Default::default();
                c.prioridades.set_recorded(self.gravadas.clone());
            }
            Quem::Energia => c.energia = Default::default(),
            Quem::Pneus => c.pneus = Default::default(),
            Quem::Aderencia => c.aderencia = Default::default(),
            Quem::Boxes => c.boxes = Default::default(),
            // (A esquecer a sessão de antes, nem isso: era dela.)
            Quem::Pedidos => {
                let fica = c.pedidos.so_se_fica().filter(|_| momento != "sessao_nova");
                c.pedidos = fica.unwrap_or_default();
            }
        }
        self.rever_ordens();
        let corrida = self.em_corrida();
        self.arbiter.forget(|m| quem.dele(&m.key, corrida));
        if quem == Quem::Pedidos {
            self.diz_que_os_pedidos_pararam(self.clock_ms);
        }
    }

    /// Sessão nova: todos voltam.
    pub(super) fn liga_todos(&mut self) {
        *self.conselheiros.rede.desligados.get_mut() = 0;
        let fila = self.conselheiros.rede.por_arrumar.get_mut();
        fila.unwrap_or_else(PoisonError::into_inner).clear();
    }

    /// Os conselheiros que pararam por um erro, uma vez cada um, para o registo da app (o que segue no
    /// "Reportar problema"). Não leva nada do piloto.
    pub fn take_advisor_errors(&mut self) -> Vec<String> {
        std::mem::take(&mut self.conselheiros.rede.erros)
    }
}
