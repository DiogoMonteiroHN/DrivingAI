//! Pneus, energia, estratega e elogios: junta o que o jogo diz ao passar na meta, entrega-o às
//! regras ([`drivingai_engineer::stint`] e [`drivingai_engineer::praise`]) e põe o resultado
//! no árbitro, em nome do especialista certo. É o árbitro que escolhe a altura (uma reta, sem
//! trânsito).

use drivingai_engineer::praise::Praise;
use drivingai_engineer::{Detail, Gap, LapStart, Message, Priority, Stint, StintCall, Topic};
use drivingai_telemetry_f1::{LapData, SessionKind};

use crate::{HEALTH_TTL_MS, Pipeline, TARGET_TTL_MS};

/// Validade de uma distância (ms): dita mais tarde, já não é essa.
const GAP_TTL_MS: u64 = 12_000;

#[derive(Debug, Default)]
pub(crate) struct Especialistas {
    stint: Stint,
    elogios: Praise,
    /// Os carros da frente e de trás quando o piloto passou na meta.
    frente: Option<Gap>,
    tras: Option<Gap>,
}

impl Especialistas {
    pub(crate) fn on_flashback(&mut self, volta: u8) {
        self.stint.on_flashback(volta);
        (self.frente, self.tras) = (None, None);
    }

    /// O carro `eu` passou na meta: a que distância estão os vizinhos na classificação. O
    /// jogo dá a cada carro o tempo para o da frente (o de trás tem-no para nós).
    pub(crate) fn na_meta(&mut self, carros: &[LapData], eu: usize) {
        let pos = carros[eu].car_position;
        let em = |p: Option<u8>| {
            let p = p.filter(|&p| p > 0 && pos > 0)?;
            // Em pista (`m_resultStatus` 2) e fora das boxes.
            carros
                .iter()
                .position(|c| c.car_position == p && c.result_status == 2 && c.pit_status == 0)
        };
        let gap = |car: usize, ms: u32| (ms > 0).then_some(Gap { car, ms });
        self.frente =
            em(pos.checked_sub(1)).and_then(|c| gap(c, carros[eu].delta_to_car_in_front_ms));
        self.tras = em(pos.checked_add(1)).and_then(|c| gap(c, carros[c].delta_to_car_in_front_ms));
    }
}

impl Pipeline {
    /// Primeiro estado do carro de cada volta de corrida (os outros não fazem nada).
    /// `poupa_combustivel`: acabou de se pedir para poupar combustível.
    pub(crate) fn especialistas_na_volta(&mut self, poupa_combustivel: bool, now_ms: u64) {
        if self.session_kind != SessionKind::Race {
            return;
        }
        let c = self.corrida;
        let agora = LapStart {
            lap: c.lap,
            total_laps: c.total_laps,
            pit_window: c.pit_window,
            pit_stops: c.pit_stops,
            in_pits: c.in_pits,
            neutral: c.safety_car != 0,
            wear: self.car_damage().map(|d| d.tyres_wear),
            fuel_laps: self
                .car_health
                .fuel_laps(c.lap)
                .filter(|_| !poupa_combustivel),
            ahead: self.especialistas.frente,
            behind: self.especialistas.tras,
        };
        let Some(call) = self.especialistas.stint.on_lap(&agora) else {
            return;
        };
        let (chave, tema, prioridade, validade) = match call {
            // Já se disse para este jogo de pneus (chegou ao limite antes).
            StintCall::TyresWorn if !self.car_health.claim_worn() => return,
            StintCall::TyresWorn => (
                "pneus.desgaste",
                Topic::Tyres,
                Priority::Normal,
                HEALTH_TTL_MS,
            ),
            StintCall::SaveTyres | StintCall::RearTyres => {
                ("pneus.stint", Topic::Tyres, Priority::Low, HEALTH_TTL_MS)
            }
            StintCall::FuelLaps(_) => (
                "energia.combustivel",
                Topic::Fuel,
                Priority::Low,
                HEALTH_TTL_MS,
            ),
            StintCall::GapAhead(_) | StintCall::GapBehind(_) => (
                "estratega.distancia",
                Topic::Gaps,
                Priority::Low,
                GAP_TTL_MS,
            ),
        };
        self.informa(Message::new(
            chave,
            tema,
            prioridade,
            call.text(),
            now_ms,
            validade,
        ));
    }

    /// Fechou a volta `n` (com o tempo do jogo): um elogio, se o merece. Chama-se antes da
    /// volta-alvo: "Bateste a volta-alvo." fica no lugar dele (mesma chave).
    pub(crate) fn elogia(&mut self, n: u8, now_ms: u64) {
        let mut elogios = std::mem::take(&mut self.especialistas.elogios);
        let contam = self.laps_que_contam();
        let texto = contam
            .last()
            .filter(|l| l.number == n)
            .and_then(|_| elogios.on_lap(&contam, self.em_ritmo));
        self.especialistas.elogios = elogios;
        if let Some(t) = texto {
            self.informa(
                Message::new(
                    "alvo.batido",
                    Topic::Fatigue,
                    Priority::Low,
                    t,
                    now_ms,
                    TARGET_TTL_MS,
                )
                .by(drivingai_engineer::Specialist::Performance),
            );
        }
    }

    /// Informação: em "só o essencial" fica calada, a não ser que seja importante.
    fn informa(&mut self, msg: Message) {
        if self.prefs.detail == Detail::Minimal && msg.priority == Priority::Low {
            return;
        }
        self.arbiter.push(msg, &self.prefs);
    }
}
