//! Briefing do desafio semanal (passo 4.9): parado na garagem ou nas boxes, quando a pista, o
//! carro, o jogo e a condição da sessão são os do desafio da semana, o engenheiro diz em que
//! lugar está o piloto e o tempo a bater. Não é tempo real: vai pela voz da conversa
//! (PLANO §4.32), já na língua da voz.
//!
//! Só diz o que vem da classificação do desafio na conta (`classificacao_desafio_semanal`):
//! nunca nomes de outros pilotos, só o tempo do primeiro.

use crate::lingua::Lingua;
use crate::summary::spoken_time_in;

/// O que a conta diz do desafio desta semana, para este piloto.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WeeklyStanding {
    /// O piloto entrou no desafio (só assim as voltas contam).
    pub entered: bool,
    /// O lugar do piloto (1 = primeiro), quantos têm volta e o tempo dele.
    pub mine: Option<(u32, u32, u32)>,
    /// Tempo do primeiro (ms), se alguém já tem volta.
    pub leader_ms: Option<u32>,
}

/// A frase do briefing, ou `None` se não há nada a dizer.
pub fn weekly_briefing(s: WeeklyStanding, l: Lingua) -> Option<String> {
    use Lingua::*;
    if !s.entered {
        return Some(match l {
            PtPt => "Esta pista é a do desafio da semana. Entra no desafio no painel para as tuas voltas contarem.".into(),
            PtBr => "Esta pista é a do desafio da semana. Entre no desafio no painel para suas voltas contarem.".into(),
            EsEs => "Este circuito es el del desafío de la semana. Únete al desafío en el panel para que tus vueltas cuenten.".into(),
            EnGb => "This is the weekly challenge track. Join the challenge in the dashboard so your laps count.".into(),
        });
    }
    let t = |ms: u32| spoken_time_in(ms, l);
    Some(match (s.mine, s.leader_ms) {
        (Some((1, _, ms)), _) => {
            let tempo = t(ms);
            match l {
                PtPt => {
                    format!("Desafio da semana: estás em primeiro, com {tempo}. Defende o lugar.")
                }
                PtBr => format!(
                    "Desafio da semana: você está em primeiro, com {tempo}. Defenda a posição."
                ),
                EsEs => {
                    format!("Desafío de la semana: vas primero, con {tempo}. Defiende la posición.")
                }
                EnGb => format!("Weekly challenge: you're first, with {tempo}. Defend it."),
            }
        }
        (Some((p, total, ms)), Some(lider)) if p > 1 && total >= p => {
            let (tempo, lider) = (t(ms), t(lider));
            match l {
                PtPt => format!(
                    "Desafio da semana: estás no lugar {p} de {total}, com {tempo}. O primeiro tem {lider}."
                ),
                PtBr => format!(
                    "Desafio da semana: você está no lugar {p} de {total}, com {tempo}. O primeiro tem {lider}."
                ),
                EsEs => format!(
                    "Desafío de la semana: vas en el puesto {p} de {total}, con {tempo}. El primero tiene {lider}."
                ),
                EnGb => format!(
                    "Weekly challenge: you're in position {p} of {total}, with {tempo}. The leader has {lider}."
                ),
            }
        }
        (None, Some(lider)) => {
            let lider = t(lider);
            match l {
                PtPt => format!("Desafio da semana: ainda não tens volta. O primeiro tem {lider}."),
                PtBr => {
                    format!("Desafio da semana: você ainda não tem volta. O primeiro tem {lider}.")
                }
                EsEs => {
                    format!("Desafío de la semana: aún no tienes vuelta. El primero tiene {lider}.")
                }
                EnGb => {
                    format!("Weekly challenge: you don't have a lap yet. The leader has {lider}.")
                }
            }
        }
        (None, None) => match l {
            PtPt => "Desafio da semana: ainda ninguém tem volta. Podes ser o primeiro.".into(),
            PtBr => "Desafio da semana: ninguém tem volta ainda. Você pode ser o primeiro.".into(),
            EsEs => {
                "Desafío de la semana: todavía nadie tiene vuelta. Puedes ser el primero.".into()
            }
            EnGb => "Weekly challenge: nobody has a lap yet. You could be the first.".into(),
        },
        // Dados incoerentes (lugar sem primeiro, lugar 0, total menor): não se diz nada.
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn st(entered: bool, mine: Option<(u32, u32, u32)>, leader_ms: Option<u32>) -> WeeklyStanding {
        WeeklyStanding {
            entered,
            mine,
            leader_ms,
        }
    }

    #[test]
    fn each_case_in_portuguese() {
        assert_eq!(
            weekly_briefing(st(false, None, Some(80_000)), Lingua::PtPt).unwrap(),
            "Esta pista é a do desafio da semana. Entra no desafio no painel para as tuas voltas contarem."
        );
        assert_eq!(
            weekly_briefing(st(true, Some((3, 12, 83_456)), Some(82_100)), Lingua::PtPt).unwrap(),
            format!(
                "Desafio da semana: estás no lugar 3 de 12, com {}. O primeiro tem {}.",
                spoken_time_in(83_456, Lingua::PtPt),
                spoken_time_in(82_100, Lingua::PtPt)
            )
        );
        assert!(
            weekly_briefing(st(true, Some((1, 5, 82_100)), Some(82_100)), Lingua::PtPt)
                .unwrap()
                .starts_with("Desafio da semana: estás em primeiro")
        );
        assert!(
            weekly_briefing(st(true, None, Some(82_100)), Lingua::PtPt)
                .unwrap()
                .starts_with("Desafio da semana: ainda não tens volta.")
        );
        assert_eq!(
            weekly_briefing(st(true, None, None), Lingua::PtPt).unwrap(),
            "Desafio da semana: ainda ninguém tem volta. Podes ser o primeiro."
        );
    }

    #[test]
    fn every_language_and_bad_data() {
        for l in [Lingua::PtPt, Lingua::PtBr, Lingua::EsEs, Lingua::EnGb] {
            for s in [
                st(false, None, None),
                st(true, Some((2, 3, 90_000)), Some(89_000)),
                st(true, Some((1, 1, 89_000)), Some(89_000)),
                st(true, None, Some(89_000)),
                st(true, None, None),
            ] {
                let f = weekly_briefing(s, l).unwrap();
                assert!(f.len() > 20 && f.ends_with('.'), "{l:?} {f}");
            }
        }
        // Lugar sem tempo do primeiro, lugar 0 ou maior do que o total: nada.
        assert_eq!(
            weekly_briefing(st(true, Some((2, 3, 90_000)), None), Lingua::PtPt),
            None
        );
        assert_eq!(
            weekly_briefing(st(true, Some((0, 3, 90_000)), Some(1)), Lingua::PtPt),
            None
        );
        assert_eq!(
            weekly_briefing(st(true, Some((5, 3, 90_000)), Some(1)), Lingua::PtPt),
            None
        );
    }
}
