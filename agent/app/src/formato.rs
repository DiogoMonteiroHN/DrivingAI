//! Em que formato é que o jogo está a enviar.
//!
//! A app só lê o formato 2026 do F1 25. Noutro, os pacotes chegam mas o engenheiro não tem o que dizer: a
//! janela e o ecrã ao vivo têm de o explicar, em vez de dizerem "Jogo ligado". Quem reconhece os formatos é
//! a verificação do PC ([`Heard`]); aqui conta-se segundo a segundo, para seguir o jogo quando o piloto o
//! muda. Um pacote solto não muda nada.

use std::time::{Duration, Instant};

use drivingai_syscheck::Heard;

/// De quanto em quanto tempo a conta recomeça.
const JANELA: Duration = Duration::from_secs(1);

/// Sem um datagrama há mais do que isto, não se diz nada do formato: o jogo parou.
const CALADO: Duration = Duration::from_secs(2);

/// Com menos datagramas do que isto numa janela, ainda não se sabe (em pista o jogo manda dezenas por segundo).
const MINIMO: u32 = 10;

#[derive(Debug, Default)]
pub struct Formato {
    /// Quando começou a conta de agora, e quando chegou o último datagrama.
    desde: Option<Instant>,
    ultimo: Option<Instant>,
    agora: Heard,
    antes: Heard,
    /// O formato errado que já foi para o registo.
    registado: Option<u16>,
}

impl Formato {
    /// Chegou um datagrama à porta do F1. Devolve o formato errado, se é novidade: uma linha no registo por
    /// mudança, e não uma por pacote nem por pausa.
    pub fn chegou(&mut self, datagrama: &[u8], t: Instant) -> Option<u16> {
        let idade = |d: Option<Instant>| d.map(|d| t.saturating_duration_since(d));
        if idade(self.ultimo).is_none_or(|i| i > CALADO) {
            (self.desde, self.antes, self.agora) = (Some(t), Heard::default(), Heard::default());
        } else if idade(self.desde).is_none_or(|i| i >= JANELA) {
            (self.desde, self.antes) = (Some(t), std::mem::take(&mut self.agora));
        }
        self.ultimo = Some(t);
        self.agora.count(datagrama);
        let errado = self.errado(t);
        if errado.is_none() && self.agora.datagrams < MINIMO || errado == self.registado {
            return None;
        }
        self.registado = errado;
        errado
    }

    /// O jogo está a enviar neste formato, que a app não lê.
    pub fn errado(&self, t: Instant) -> Option<u16> {
        if t.saturating_duration_since(self.ultimo?) > CALADO {
            return None;
        }
        [self.agora, self.antes]
            .into_iter()
            .find(|h| h.datagrams >= MINIMO)?
            .wrong_format()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NADA: [u16; 0] = [];

    /// O cabeçalho dos jogos de F1, neste formato.
    fn pacote(formato: u16) -> Vec<u8> {
        let mut b = formato.to_le_bytes().to_vec();
        b.extend([25, 1, 0, 1, 2]);
        b.resize(40, 0);
        b
    }

    /// Uma sessão a `por_segundo` pacotes, a partir de `inicio`; devolve o que foi para o registo.
    fn manda(f: &mut Formato, inicio: Instant, formatos: &[u16]) -> Vec<u16> {
        let ms = |i: usize| Duration::from_millis(i as u64 * 10);
        let chega = |(i, &x): (usize, &u16)| f.chegou(&pacote(x), inicio + ms(i));
        formatos.iter().enumerate().filter_map(chega).collect()
    }

    #[test]
    fn diz_o_formato_errado_e_esquece_o_quando_o_jogo_para() {
        let t = Instant::now();
        let s = |n: u64| t + Duration::from_secs(n);
        let mut f = Formato::default();
        assert_eq!(f.errado(t), None);
        // 3 segundos em 2025: uma linha no registo, e não 300.
        assert_eq!(manda(&mut f, t, &[2025; 300]), [2025]);
        assert_eq!(f.errado(s(3)), Some(2025));
        // Calou-se: já não se diz nada. Voltou igual: não se regista outra vez.
        assert_eq!(f.errado(s(6)), None);
        assert_eq!(manda(&mut f, s(10), &[2025; 100]), NADA);
        assert_eq!(f.errado(s(11)), Some(2025));
        // Mudou para 2026: percebe-se logo, sem esperar pelo fim da janela. Se errar outra vez, regista-se.
        assert_eq!(manda(&mut f, s(20), &[2026; 20]), NADA);
        assert_eq!(f.errado(s(20) + Duration::from_millis(200)), None);
        assert_eq!(manda(&mut f, s(30), &[2024; 100]), [2024]);
        assert_eq!(f.errado(s(31)), Some(2024));
    }

    #[test]
    fn um_pacote_solto_nao_muda_nada() {
        let t = Instant::now();
        // Um de 2025 a cada 50, no meio do formato certo (e logo o primeiro).
        let mistura = |quase: u16, solto: u16| -> Vec<u16> {
            let qual = |i: usize| if i.is_multiple_of(50) { solto } else { quase };
            (0..400).map(qual).collect()
        };
        let mut f = Formato::default();
        for (i, x) in mistura(2026, 2025).into_iter().enumerate() {
            let agora = t + Duration::from_millis(i as u64 * 10);
            assert_eq!(f.chegou(&pacote(x), agora), None);
            assert_eq!(f.errado(agora), None, "{i}");
        }
        // Ao contrário também não: um de 2026 perdido não faz o jogo ligado. Diz o formato que chega.
        for solto in [2026, 2024] {
            let mut f = Formato::default();
            for (i, x) in mistura(2025, solto).into_iter().enumerate() {
                let agora = t + Duration::from_millis(i as u64 * 10);
                f.chegou(&pacote(x), agora);
                let ve = f.errado(agora);
                assert_eq!(ve, (i >= 9).then_some(2025), "{solto} {i}");
            }
        }
        // Poucos pacotes não chegam para acusar o jogo.
        let mut f = Formato::default();
        assert_eq!(manda(&mut f, t, &[2025; 9]), NADA);
        assert_eq!(f.errado(t), None);
    }

    /// Pacotes de outra app, que não são de F1, não são um formato errado.
    #[test]
    fn outra_app_nao_e_o_f1_noutro_formato() {
        let t = Instant::now();
        let mut f = Formato::default();
        for _ in 0..100 {
            assert_eq!(f.chegou(&pacote(0x7b22), t), None);
        }
        assert_eq!(f.errado(t), None);
    }
}
