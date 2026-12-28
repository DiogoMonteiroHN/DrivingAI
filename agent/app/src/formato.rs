//! Em que formato é que o jogo está a enviar.
//!
//! A app só lê o formato 2026 do F1 25. Noutro, os pacotes chegam mas o engenheiro não tem o que dizer: a
//! janela e o ecrã ao vivo têm de o explicar, em vez de dizerem "Jogo ligado". Quem reconhece os formatos é
//! a verificação do PC ([`Heard`]); aqui conta-se segundo a segundo, para seguir o jogo quando o piloto o
//! muda. Um pacote solto não muda nada, e o jogo calado também não: o que fazer fica à vista até ele mudar.

use std::time::{Duration, Instant};

use drivingai_syscheck::{Heard, WrongFormat};

/// De quanto em quanto tempo a conta recomeça.
const JANELA: Duration = Duration::from_secs(1);

/// Sem um datagrama há mais do que isto, o jogo calou-se.
const CALADO: Duration = Duration::from_secs(2);

/// Com menos datagramas do que isto numa janela, ainda não se sabe (em pista o jogo manda dezenas por segundo).
const MINIMO: u32 = 10;

/// O que dizer do jogo que envia o que a app não lê: o mesmo na janela e no ecrã ao vivo (`aviso.<id>`, e
/// `aviso.<curto>` em vez de "Jogo ligado", em `docs/localizacao/textos-app.md`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
pub struct Errado {
    /// `formato`, `formatoCalado` ou `jogoAntigo`.
    pub id: &'static str,
    /// `formatoCurto` ou `jogoAntigoCurto`.
    pub curto: &'static str,
    /// O formato que chega.
    pub formato: u16,
    /// O ano do jogo, quando é anterior ao F1 25 (24: F1 24). 0 nos outros.
    pub jogo: u8,
    /// O jogo já não está a enviar: pausa, menus, ou fechado.
    pub calado: bool,
}

#[derive(Debug, Default)]
pub struct Formato {
    /// Quando começou a conta de agora, e quando chegou o último datagrama.
    desde: Option<Instant>,
    ultimo: Option<Instant>,
    agora: Heard,
    antes: Heard,
    /// O que chega e a app não lê, e quando se viu pela última vez.
    errado: Option<(WrongFormat, Instant)>,
}

impl Formato {
    /// Chegou um datagrama à porta do F1. Devolve o que se passou a saber que a app não lê: uma linha no registo
    /// por mudança, e não uma por pacote nem por pausa.
    pub fn chegou(&mut self, datagrama: &[u8], t: Instant) -> Option<WrongFormat> {
        let idade = |d: Option<Instant>| d.map(|d| t.saturating_duration_since(d));
        if idade(self.ultimo).is_none_or(|i| i > CALADO) {
            (self.desde, self.antes, self.agora) = (Some(t), Heard::default(), Heard::default());
        } else if idade(self.desde).is_none_or(|i| i >= JANELA) {
            (self.desde, self.antes) = (Some(t), std::mem::take(&mut self.agora));
        }
        self.ultimo = Some(t);
        self.agora.count(datagrama);
        let h = [self.agora, self.antes]
            .into_iter()
            .find(|h| h.datagrams >= MINIMO)?;
        let Some(w) = h.wrong_format() else {
            // Só pacotes que se percebem é que dizem que está bem: os de outra app não.
            if h.good >= MINIMO {
                self.errado = None;
            }
            return None;
        };
        let antes = self.errado.replace((w, t));
        antes.is_none_or(|(a, _)| a != w).then_some(w)
    }

    /// Outro jogo está a enviar o que se percebe: o que se sabia do F1 já não interessa.
    pub fn esquece(&mut self) {
        self.errado = None;
    }

    /// O que o jogo envia e a app não lê. Fica até ele enviar o que se percebe, ou se ligar outro jogo: é em pausa
    /// e nos menus, com o jogo calado, que o piloto vai mudar o formato e precisa das instruções à vista.
    pub fn errado(&self, t: Instant) -> Option<Errado> {
        let (w, visto) = self.errado?;
        let calado = t.saturating_duration_since(visto) > CALADO;
        let (id, curto) = match w.old_game {
            Some(_) => ("jogoAntigo", "jogoAntigoCurto"),
            None if calado => ("formatoCalado", "formatoCurto"),
            None => ("formato", "formatoCurto"),
        };
        Some(Errado {
            id,
            curto,
            formato: w.format,
            jogo: w.old_game.unwrap_or(0),
            calado,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NADA: [u16; 0] = [];

    /// O cabeçalho do F1 25, neste formato.
    fn pacote(formato: u16) -> Vec<u8> {
        pacote_de(formato, 25)
    }

    fn pacote_de(formato: u16, ano: u8) -> Vec<u8> {
        let mut b = formato.to_le_bytes().to_vec();
        b.extend([ano, 1, 0, 1, 2]);
        b.resize(40, 0);
        b
    }

    /// O texto que se mostra, e o formato.
    fn diz(f: &Formato, t: Instant) -> Option<(&'static str, u16)> {
        f.errado(t).map(|e| (e.id, e.formato))
    }

    /// Uma sessão a `por_segundo` pacotes, a partir de `inicio`; devolve o que foi para o registo.
    fn manda(f: &mut Formato, inicio: Instant, formatos: &[u16]) -> Vec<u16> {
        let ms = |i: usize| Duration::from_millis(i as u64 * 10);
        let chega = |(i, &x): (usize, &u16)| f.chegou(&pacote(x), inicio + ms(i)).map(|w| w.format);
        formatos.iter().enumerate().filter_map(chega).collect()
    }

    /// O jogo cala-se em pausa e nos menus, onde o formato se muda: o que fazer continua à vista até chegarem
    /// pacotes que se percebem.
    #[test]
    fn diz_o_formato_errado_ate_ele_mudar() {
        let t = Instant::now();
        let s = |n: u64| t + Duration::from_secs(n);
        let mut f = Formato::default();
        assert_eq!(f.errado(t), None);
        // 3 segundos em 2025: uma linha no registo, e não 300.
        assert_eq!(manda(&mut f, t, &[2025; 300]), [2025]);
        assert_eq!(diz(&f, s(3)), Some(("formato", 2025)));
        assert!(!f.errado(s(3)).unwrap().calado);
        // Pausa: já não está a enviar, mas o formato ainda é o errado, passem 3 segundos ou meia hora.
        for n in [6, 60, 1_800] {
            assert_eq!(diz(&f, s(n)), Some(("formatoCalado", 2025)), "{n}");
            assert!(f.errado(s(n)).unwrap().calado);
        }
        // Voltou igual: não se regista outra vez.
        assert_eq!(manda(&mut f, s(2_000), &[2025; 100]), NADA);
        assert_eq!(diz(&f, s(2_001)), Some(("formato", 2025)));
        // Mudou para 2026: percebe-se logo, sem esperar pelo fim da janela, e não volta a dizer-se na pausa
        // seguinte. Se errar outra vez, regista-se.
        assert_eq!(manda(&mut f, s(2_010), &[2026; 20]), NADA);
        assert_eq!(f.errado(s(2_010) + Duration::from_millis(200)), None);
        assert_eq!(f.errado(s(2_020)), None);
        assert_eq!(manda(&mut f, s(2_030), &[2024; 100]), [2024]);
        assert_eq!(diz(&f, s(2_031)), Some(("formato", 2024)));
        // Ligou-se outro jogo.
        f.esquece();
        assert_eq!(f.errado(s(2_031)), None);
    }

    /// Enquanto ele muda o formato, o que chega de outra app à mesma porta, ou um pacote perdido, não apaga as
    /// instruções nem as faz parecer de agora.
    #[test]
    fn em_pausa_so_o_jogo_apaga_o_que_se_diz() {
        let t = Instant::now();
        let s = |n: u64| t + Duration::from_secs(n);
        let mut f = Formato::default();
        assert_eq!(manda(&mut f, t, &[2025; 100]), [2025]);
        assert_eq!(manda(&mut f, s(10), &[0x7b22; 200]), NADA);
        assert_eq!(diz(&f, s(12)), Some(("formatoCalado", 2025)));
        assert_eq!(manda(&mut f, s(20), &[2026]), NADA);
        assert_eq!(diz(&f, s(20)), Some(("formatoCalado", 2025)));
    }

    /// O F1 24 não tem o formato 2026: diz-se que a app não o lê, a enviar ou em pausa, e não que o mude.
    #[test]
    fn um_jogo_anterior_nao_e_o_f1_25() {
        let t = Instant::now();
        let mut f = Formato::default();
        let ms = |n: u64| t + Duration::from_millis(n);
        let visto = (0..100).filter_map(|i| f.chegou(&pacote_de(2024, 24), ms(i * 10)));
        assert_eq!(visto.map(|w| w.old_game).collect::<Vec<_>>(), [Some(24)]);
        for (n, calado) in [(1_000, false), (60_000, true)] {
            let e = f.errado(ms(n)).unwrap();
            assert_eq!((e.id, e.curto), ("jogoAntigo", "jogoAntigoCurto"));
            assert_eq!((e.formato, e.jogo, e.calado), (2024, 24, calado));
        }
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
                let ve = diz(&f, agora);
                assert_eq!(ve, (i >= 9).then_some(("formato", 2025)), "{solto} {i}");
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
