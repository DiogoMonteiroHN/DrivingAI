//! Condições em pista (passo 3.9): chuva prevista, começa a chover, chuva forte, pista a
//! secar, Safety Car e Virtual Safety Car. Lê o pacote de sessão do jogo e diz cada mudança
//! uma só vez, com as frases gravadas da biblioteca (`rain.*`, `flag.*`).
//!
//! Códigos do jogo (os do leitor `drivingai_telemetry_f1::packets::session`):
//! tempo 0 limpo … 3 chuva fraca, 4 chuva forte, 5 tempestade; Safety Car 0 nenhum,
//! 1 Safety Car, 2 virtual, 3 volta de formação.
//!
//! Confirmado na especificação oficial da EA (*Data Output from F1 25: 2026 Season Pack*
//! v1.2): os códigos de `m_weather` e `m_safetyCarStatus` acima, e que cada amostra da
//! previsão traz o tipo de sessão a que se refere.
//!
//! ⚠️ POR CONFIRMAR no PC do Diogo com o F1 25: a especificação diz só "time in minutes the
//! forecast is for"; assume-se que `time_offset_min` conta a partir de agora (e não do início
//! da sessão), e que `weather` é o céu (não a pista molhada).

/// Tempo a partir do qual é chuva.
const CHUVA: u8 = 3;
/// Tempo a partir do qual é chuva forte.
const CHUVA_FORTE: u8 = 4;
/// Intervalo mínimo entre dois avisos de chuva (ms): se o tempo oscilar no limite, não se
/// repete "Começa a chover." / "A pista está a secar." a cada pacote.
pub const INTERVALO_CHUVA_MS: u64 = 60_000;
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
    /// Conselho de condução para a condição nova: depois do aviso, sem pressa.
    Conselho(String),
}

/// "Chuva dentro de 5 minutos.", com o minuto gravado mais próximo por baixo (nunca prometer chuva mais tarde).
/// `None`: é daqui a mais tempo do que se pode dizer.
pub fn chuva_dentro_de(minutos: u8) -> Option<String> {
    let longe = *MINUTOS_GRAVADOS.last()?;
    let gravados = MINUTOS_GRAVADOS.iter().rev();
    let n = gravados.copied().find(|&n| n <= minutos.max(1))?;
    (minutos <= longe).then(|| match n {
        1 => "Chuva dentro de 1 minuto.".into(),
        n => format!("Chuva dentro de {n} minutos."),
    })
}

/// Com este tempo (código do jogo) está a chover?
pub fn chove(tempo: u8) -> bool {
    tempo >= CHUVA
}

/// E está a chover com força ("Chuva forte.")?
pub fn chove_muito(tempo: u8) -> bool {
    tempo >= CHUVA_FORTE
}

/// "Chuva forte.", quando começa e a quem pergunta.
pub const CHUVA_FORTE_TEXTO: &str = "Chuva forte.";

#[derive(Debug, Default)]
pub struct Condicoes {
    tempo: Option<u8>,
    safety_car: Option<u8>,
    /// A chuva que vem já foi avisada (até chover ou a previsão mudar).
    chuva_avisada: bool,
    /// Quando foi dito o último aviso de mudança de chuva (começa, forte, a secar).
    ultimo_chuva_ms: Option<u64>,
    /// O Safety Car de que o piloto sabe: o do último aviso que se ouviu
    /// ([`Self::bandeira_ouvida`]).
    safety_car_ouvido: Option<u8>,
    /// O tempo, o aviso da previsão e a hora como estavam antes do último aviso de chuva.
    antes_da_chuva: Option<(Option<u8>, bool, Option<u64>)>,
}

impl Condicoes {
    pub fn new() -> Self {
        Self::default()
    }

    /// O aviso do Safety Car (ou da bandeira verde) começou a ser dito.
    pub fn bandeira_ouvida(&mut self) {
        self.safety_car_ouvido = self.safety_car;
    }

    /// Um flashback tirou da fila o aviso do Safety Car antes de se ouvir: o pacote seguinte
    /// compara-se com o que o piloto sabe, e avisa outra vez se ainda for verdade.
    pub fn bandeira_por_ouvir(&mut self) {
        self.safety_car = self.safety_car_ouvido;
    }

    /// O mesmo, com o aviso de chuva.
    pub fn chuva_por_ouvir(&mut self) {
        if let Some(antes) = self.antes_da_chuva.take() {
            (self.tempo, self.chuva_avisada, self.ultimo_chuva_ms) = antes;
        }
    }

    /// Um pacote de sessão novo. `previsao`: só as amostras desta sessão.
    pub fn on_session(
        &mut self,
        tempo: u8,
        safety_car: u8,
        previsao: &[Previsao],
        now_ms: u64,
    ) -> Vec<Aviso> {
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
        if out.is_empty() && self.safety_car_ouvido.is_none() {
            self.safety_car_ouvido = self.safety_car;
        }

        // Chuva a começar, a ficar forte ou a parar (o primeiro pacote só guarda o estado).
        let chuva_prevista = previsao.iter().any(|p| p.tempo >= CHUVA);
        let pode = self
            .ultimo_chuva_ms
            .is_none_or(|t| now_ms.saturating_sub(t) >= INTERVALO_CHUVA_MS);
        let antes_n = out.len();
        let estava = (self.tempo, self.chuva_avisada, self.ultimo_chuva_ms);
        if let Some(antes) = self.tempo
            && antes != tempo
            && pode
        {
            if antes < CHUVA && tempo >= CHUVA {
                out.push(Aviso::Importante(if tempo >= CHUVA_FORTE {
                    CHUVA_FORTE_TEXTO.into()
                } else {
                    "Começa a chover.".into()
                }));
                out.push(Aviso::Conselho("Com esta chuva, trava mais cedo.".into()));
            } else if antes < CHUVA_FORTE && tempo >= CHUVA_FORTE {
                out.push(Aviso::Importante(CHUVA_FORTE_TEXTO.into()));
                out.push(Aviso::Conselho("Evita as zebras e a linha pintada.".into()));
            } else if antes >= CHUVA && tempo < CHUVA && !chuva_prevista {
                // Só se não vier mais chuva (senão diz-se a previsão).
                out.push(Aviso::Importante("A pista está a secar.".into()));
            }
        }
        if out.len() > antes_n {
            self.ultimo_chuva_ms = Some(now_ms);
        }
        // Com o intervalo a correr, o estado só avança quando se pode avisar (a mudança não
        // se perde: diz-se no fim do intervalo, se ainda for verdade).
        if pode || self.tempo.is_none() {
            self.tempo = Some(tempo);
        }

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
                    if let Some(t) = chuva_dentro_de(m) {
                        self.chuva_avisada = true;
                        out.push(Aviso::Importante(t));
                    }
                }
                Some(_) => {}
            }
        }
        if out.len() > antes_n {
            self.antes_da_chuva = Some(estava);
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
            c.on_session(1, 0, &prev, 100000),
            [Aviso::Importante("Chuva dentro de 10 minutos.".into())]
        );
        assert!(c.on_session(1, 0, &prev, 200000).is_empty(), "só uma vez");
        // Previsão sem chuva: volta a poder avisar.
        assert!(c.on_session(1, 0, &[p(5, 1)], 300000).is_empty());
        assert_eq!(
            c.on_session(1, 0, &[p(45, 3)], 400000),
            [],
            "longe demais para avisar"
        );
        assert_eq!(
            c.on_session(1, 0, &[p(7, 3)], 500000),
            [Aviso::Importante("Chuva dentro de 5 minutos.".into())],
            "o minuto gravado por baixo"
        );
        let mut c = Condicoes::new();
        assert_eq!(
            c.on_session(1, 0, &[p(0, 3)], 600000),
            [Aviso::Importante("Chuva dentro de 1 minuto.".into())]
        );
    }

    #[test]
    fn rain_starts_gets_heavy_and_dries() {
        let mut c = Condicoes::new();
        assert!(
            c.on_session(1, 0, &[], 700000).is_empty(),
            "o primeiro pacote só guarda"
        );
        assert_eq!(
            c.on_session(3, 0, &[], 800000),
            [
                Aviso::Importante("Começa a chover.".into()),
                Aviso::Conselho("Com esta chuva, trava mais cedo.".into())
            ]
        );
        assert_eq!(
            c.on_session(4, 0, &[], 900000),
            [
                Aviso::Importante("Chuva forte.".into()),
                Aviso::Conselho("Evita as zebras e a linha pintada.".into())
            ]
        );
        assert!(c.on_session(5, 0, &[], 1000000).is_empty());
        assert_eq!(
            c.on_session(2, 0, &[], 1100000),
            [Aviso::Importante("A pista está a secar.".into())]
        );
        let mut c = Condicoes::new();
        c.on_session(0, 0, &[], 1200000);
        assert_eq!(
            c.on_session(4, 0, &[], 1300000),
            [
                Aviso::Importante("Chuva forte.".into()),
                Aviso::Conselho("Com esta chuva, trava mais cedo.".into())
            ],
            "de seco a forte: um aviso só (e o conselho)"
        );
    }

    #[test]
    fn rain_warnings_wait_a_minute_and_drying_only_without_more_rain() {
        let mut c = Condicoes::new();
        c.on_session(2, 0, &[], 0);
        assert_eq!(
            c.on_session(3, 0, &[], 1_000)[0],
            Aviso::Importante("Começa a chover.".into())
        );
        // Oscila no limite: nada durante o intervalo.
        assert!(c.on_session(2, 0, &[], 2_000).is_empty());
        assert!(c.on_session(3, 0, &[], 3_000).is_empty());
        assert!(c.on_session(2, 0, &[], 4_000).is_empty());
        // Passado o intervalo, a mudança que ainda é verdade diz-se.
        assert_eq!(
            c.on_session(2, 0, &[], 1_000 + INTERVALO_CHUVA_MS),
            [Aviso::Importante("A pista está a secar.".into())]
        );
        // Parou, mas vem mais chuva: diz-se a previsão, não "a secar".
        let mut c = Condicoes::new();
        c.on_session(3, 0, &[], 0);
        assert_eq!(
            c.on_session(1, 0, &[p(10, 3)], 100_000),
            [Aviso::Importante("Chuva dentro de 10 minutos.".into())]
        );
    }

    #[test]
    fn safety_car_and_virtual_safety_car() {
        let mut c = Condicoes::new();
        assert!(
            c.on_session(0, 3, &[], 1400000).is_empty(),
            "volta de formação"
        );
        assert!(c.on_session(0, 0, &[], 1500000).is_empty());
        assert_eq!(
            c.on_session(0, 1, &[], 1600000),
            [Aviso::Critico("Safety Car.".into())]
        );
        assert!(c.on_session(0, 1, &[], 1700000).is_empty(), "só na mudança");
        assert_eq!(
            c.on_session(0, 0, &[], 1800000),
            [Aviso::Critico("Bandeira verde.".into())]
        );
        assert_eq!(
            c.on_session(0, 2, &[], 1900000),
            [Aviso::Critico("Virtual Safety Car.".into())]
        );
        assert_eq!(
            c.on_session(0, 0, &[], 2000000),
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
            "Com esta chuva, trava mais cedo.",
            "Evita as zebras e a linha pintada.",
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
