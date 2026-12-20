//! Condições em pista (passo 3.9): chuva prevista, começa a chover, chuva forte, pista a
//! secar, Safety Car e Virtual Safety Car. Lê o pacote de sessão do jogo e diz cada mudança
//! uma só vez, com as frases gravadas da biblioteca (`rain.*`, `flag.*`).
//!
//! Códigos do jogo (os do leitor `drivingai_telemetry_f1::packets::session`):
//! tempo 0 limpo … 3 chuva fraca, 4 chuva forte, 5 tempestade; Safety Car 0 nenhum,
//! 1 Safety Car, 2 virtual, 3 volta de formação.

/// Tempo a partir do qual é chuva.
const CHUVA: u8 = 3;
/// Tempo a partir do qual é chuva forte.
const CHUVA_FORTE: u8 = 4;
/// Minutos com frase gravada ("Chuva dentro de N minutos.").
pub const MINUTOS_GRAVADOS: [u8; 8] = [1, 2, 3, 5, 10, 15, 20, 30];

/// Uma amostra da previsão do jogo para a sessão de agora.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Previsao {
    pub minutos: u8,
    pub tempo: u8,
}

/// O que o engenheiro tem a dizer, por prioridade.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Aviso {
    /// Bandeiras e Safety Car: dizem-se já.
    Critico(String),
    /// Chuva: diz-se na próxima reta.
    Importante(String),
}

#[derive(Debug, Default)]
pub struct Condicoes {
    tempo: Option<u8>,
    safety_car: Option<u8>,
    /// A chuva que vem já foi avisada (até chover ou a previsão mudar).
    chuva_avisada: bool,
}

impl Condicoes {
    pub fn new() -> Self {
        Self::default()
    }

    /// Um pacote de sessão novo. `previsao`: só as amostras desta sessão.
    pub fn on_session(&mut self, tempo: u8, safety_car: u8, previsao: &[Previsao]) -> Vec<Aviso> {
        let mut out = Vec::new();
        // Safety Car (a volta de formação não conta).
        if let Some(antes) = self.safety_car
            && antes != safety_car
        {
            match (antes, safety_car) {
                (_, 1) => out.push(Aviso::Critico("Safety Car.".into())),
                (_, 2) => out.push(Aviso::Critico("Virtual Safety Car.".into())),
                (1 | 2, 0) => out.push(Aviso::Critico("Bandeira verde.".into())),
                _ => {}
            }
        }
        self.safety_car = Some(safety_car);

        // Chuva a começar, a ficar forte ou a parar (o primeiro pacote só guarda o estado).
        if let Some(antes) = self.tempo
            && antes != tempo
        {
            if antes < CHUVA && tempo >= CHUVA {
                out.push(Aviso::Importante(if tempo >= CHUVA_FORTE {
                    "Chuva forte.".into()
                } else {
                    "Começa a chover.".into()
                }));
            } else if antes < CHUVA_FORTE && tempo >= CHUVA_FORTE {
                out.push(Aviso::Importante("Chuva forte.".into()));
            } else if antes >= CHUVA && tempo < CHUVA {
                out.push(Aviso::Importante("A pista está a secar.".into()));
            }
        }
        self.tempo = Some(tempo);

        // Chuva prevista: o primeiro aviso, quando a previsão a põe a 30 minutos ou menos.
        if tempo >= CHUVA {
            self.chuva_avisada = false;
        } else {
            let primeira = previsao
                .iter()
                .filter(|p| p.tempo >= CHUVA)
                .map(|p| p.minutos)
                .min();
            match primeira {
                None => self.chuva_avisada = false,
                Some(m) if !self.chuva_avisada => {
                    // O minuto gravado mais próximo por baixo (nunca prometer chuva mais tarde).
                    if let Some(&n) = MINUTOS_GRAVADOS.iter().rev().find(|&&n| n <= m.max(1))
                        && m <= 30
                    {
                        self.chuva_avisada = true;
                        out.push(Aviso::Importante(if n == 1 {
                            "Chuva dentro de 1 minuto.".into()
                        } else {
                            format!("Chuva dentro de {n} minutos.")
                        }));
                    }
                }
                Some(_) => {}
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(minutos: u8, tempo: u8) -> Previsao {
        Previsao { minutos, tempo }
    }

    #[test]
    fn rain_forecast_is_said_once_with_a_recorded_minute() {
        let mut c = Condicoes::new();
        let prev = [p(0, 1), p(5, 1), p(10, 3), p(15, 4)];
        assert_eq!(
            c.on_session(1, 0, &prev),
            [Aviso::Importante("Chuva dentro de 10 minutos.".into())]
        );
        assert!(c.on_session(1, 0, &prev).is_empty(), "só uma vez");
        // Previsão sem chuva: volta a poder avisar.
        assert!(c.on_session(1, 0, &[p(5, 1)]).is_empty());
        assert_eq!(
            c.on_session(1, 0, &[p(45, 3)]),
            [],
            "longe demais para avisar"
        );
        assert_eq!(
            c.on_session(1, 0, &[p(7, 3)]),
            [Aviso::Importante("Chuva dentro de 5 minutos.".into())],
            "o minuto gravado por baixo"
        );
        let mut c = Condicoes::new();
        assert_eq!(
            c.on_session(1, 0, &[p(0, 3)]),
            [Aviso::Importante("Chuva dentro de 1 minuto.".into())]
        );
    }

    #[test]
    fn rain_starts_gets_heavy_and_dries() {
        let mut c = Condicoes::new();
        assert!(
            c.on_session(1, 0, &[]).is_empty(),
            "o primeiro pacote só guarda"
        );
        assert_eq!(
            c.on_session(3, 0, &[]),
            [Aviso::Importante("Começa a chover.".into())]
        );
        assert_eq!(
            c.on_session(4, 0, &[]),
            [Aviso::Importante("Chuva forte.".into())]
        );
        assert!(c.on_session(5, 0, &[]).is_empty());
        assert_eq!(
            c.on_session(2, 0, &[]),
            [Aviso::Importante("A pista está a secar.".into())]
        );
        let mut c = Condicoes::new();
        c.on_session(0, 0, &[]);
        assert_eq!(
            c.on_session(4, 0, &[]),
            [Aviso::Importante("Chuva forte.".into())],
            "de seco a forte: uma frase só"
        );
    }

    #[test]
    fn safety_car_and_virtual_safety_car() {
        let mut c = Condicoes::new();
        assert!(c.on_session(0, 3, &[]).is_empty(), "volta de formação");
        assert!(c.on_session(0, 0, &[]).is_empty());
        assert_eq!(
            c.on_session(0, 1, &[]),
            [Aviso::Critico("Safety Car.".into())]
        );
        assert!(c.on_session(0, 1, &[]).is_empty(), "só na mudança");
        assert_eq!(
            c.on_session(0, 0, &[]),
            [Aviso::Critico("Bandeira verde.".into())]
        );
        assert_eq!(
            c.on_session(0, 2, &[]),
            [Aviso::Critico("Virtual Safety Car.".into())]
        );
        assert_eq!(
            c.on_session(0, 0, &[]),
            [Aviso::Critico("Bandeira verde.".into())]
        );
    }

    #[test]
    fn every_warning_has_recorded_pieces() {
        let mut textos = vec![
            "Safety Car.",
            "Virtual Safety Car.",
            "Bandeira verde.",
            "Começa a chover.",
            "Chuva forte.",
            "A pista está a secar.",
        ]
        .into_iter()
        .map(String::from)
        .collect::<Vec<_>>();
        textos.push("Chuva dentro de 1 minuto.".into());
        for n in MINUTOS_GRAVADOS.iter().skip(1) {
            textos.push(format!("Chuva dentro de {n} minutos."));
        }
        for t in textos {
            assert!(crate::speech::pieces(&t).is_some(), "{t}");
        }
    }
}
