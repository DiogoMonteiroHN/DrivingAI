//! O que fazer quando o jogo deixa de enviar dados (menu, pausa, fim da sessão, jogo fechado).
//! A telemetria não diz porquê, por isso conta o tempo:
//!
//! - [`VOLTAS`]: a última volta fechada segue para a fila. Se afinal era o ecrã de um
//!   flashback que volta para dentro dela, o pipeline desfá-la (ver `take_undone_laps`) e a que
//!   a substitui segue depois: nem se perde nem fica a dobrar.
//! - [`FALADO`]: o engenheiro diz o resumo até agora.
//! - A sessão conta como acabada e o resumo da licença segue. O servidor guarda **um** por
//!   sessão, por isso o prazo depende do que o jogo já disse: [`ACABADA`] se a sessão ou a
//!   corrida do piloto acabou; [`SESSAO`] num treino, qualificação ou contrarrelógio;
//!   [`CORRIDA`] numa corrida a meio (uma pausa para jantar não pode custar a corrida limpa).
//!   Se o piloto voltar depois disso, as voltas vão para a mesma sessão da cloud; só as
//!   contagens da licença ficam as de antes da pausa (e o registo diz-o).

use std::time::{Duration, Instant};

use drivingai_pipeline::SessionPhase;

pub const VOLTAS: Duration = Duration::from_secs(10);
pub const FALADO: Duration = Duration::from_secs(60);
pub const ACABADA: Duration = Duration::from_secs(60);
pub const SESSAO: Duration = Duration::from_secs(30 * 60);
pub const CORRIDA: Duration = Duration::from_secs(3 * 60 * 60);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fazer {
    /// Mandar para a fila a volta que está à espera.
    Voltas,
    /// Dizer o resumo até agora.
    Resumo,
    /// Dar a sessão por acabada.
    Fechar,
}

/// Uma paragem do jogo: cada coisa faz-se uma vez, até voltar a chegar um pacote.
#[derive(Debug, Default)]
pub struct Paragem {
    /// O último pacote, quando se começou a contar.
    pacote: Option<Instant>,
    voltas: bool,
    resumo: bool,
    fechada: bool,
}

impl Paragem {
    /// O que há a fazer agora (uma coisa de cada vez, por ordem). `ultimo`: quando chegou o
    /// último pacote do jogo; sem nenhum desde que a app abriu, nada.
    pub fn ver(
        &mut self,
        ultimo: Option<Instant>,
        agora: Instant,
        fase: SessionPhase,
    ) -> Option<Fazer> {
        if ultimo != self.pacote {
            *self = Self {
                pacote: ultimo,
                ..Self::default()
            };
        }
        let parado = agora.saturating_duration_since(ultimo?);
        let fechar = match fase {
            SessionPhase::Over => ACABADA,
            SessionPhase::Open => SESSAO,
            SessionPhase::RaceUnfinished => CORRIDA,
        };
        if parado > VOLTAS && !self.voltas {
            self.voltas = true;
            Some(Fazer::Voltas)
        } else if parado > FALADO && !self.resumo {
            self.resumo = true;
            Some(Fazer::Resumo)
        } else if parado > fechar && !self.fechada {
            self.fechada = true;
            Some(Fazer::Fechar)
        } else {
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Os segundos (um a um, como o ciclo do agente) em que há algo a fazer.
    fn paragem(p: &mut Paragem, t0: Instant, ate: u64, fase: SessionPhase) -> Vec<(u64, Fazer)> {
        (0..=ate)
            .filter_map(|s| {
                p.ver(Some(t0), t0 + Duration::from_secs(s), fase)
                    .map(|f| (s, f))
            })
            .collect()
    }

    #[test]
    fn cada_coisa_na_sua_hora_e_uma_so_vez() {
        let t0 = Instant::now();
        assert_eq!(
            paragem(&mut Paragem::default(), t0, 4 * 3600, SessionPhase::Open),
            vec![
                (11, Fazer::Voltas),
                (61, Fazer::Resumo),
                (1_801, Fazer::Fechar)
            ]
        );
    }

    #[test]
    fn a_sessao_que_o_jogo_acabou_fecha_logo_e_a_corrida_a_meio_espera_muito() {
        let t0 = Instant::now();
        assert_eq!(
            paragem(&mut Paragem::default(), t0, 4 * 3600, SessionPhase::Over).last(),
            Some(&(62, Fazer::Fechar))
        );
        assert_eq!(
            paragem(
                &mut Paragem::default(),
                t0,
                4 * 3600,
                SessionPhase::RaceUnfinished
            )
            .last(),
            Some(&(10_801, Fazer::Fechar))
        );
    }

    #[test]
    fn voltar_a_receber_pacotes_recomeca_a_contagem() {
        let t0 = Instant::now();
        let mut p = Paragem::default();
        assert_eq!(
            p.ver(None, t0, SessionPhase::Open),
            None,
            "nunca houve jogo"
        );
        // Uma pausa de 40 s, e depois o piloto continua e pára de vez.
        assert_eq!(
            paragem(&mut p, t0, 40, SessionPhase::Open),
            vec![(11, Fazer::Voltas)]
        );
        let t1 = t0 + Duration::from_secs(41);
        assert_eq!(p.ver(Some(t1), t1, SessionPhase::Open), None);
        assert_eq!(
            paragem(&mut p, t1, 2_000, SessionPhase::Open),
            vec![
                (11, Fazer::Voltas),
                (61, Fazer::Resumo),
                (1_801, Fazer::Fechar)
            ]
        );
    }
}
