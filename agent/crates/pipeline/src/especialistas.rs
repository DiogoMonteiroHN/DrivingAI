//! Pneus, energia, estratega e elogios: junta o que o jogo diz ao passar na meta, entrega-o às
//! regras ([`drivingai_engineer::stint`] e [`drivingai_engineer::praise`]) e põe o resultado
//! no árbitro, em nome do especialista certo. É o árbitro que escolhe a altura (uma reta, sem
//! trânsito).

use drivingai_engineer::car_health::FuelState;
use drivingai_engineer::praise::Praise;
use drivingai_engineer::stint::fuel_laps_said;
use drivingai_engineer::{
    Detail, Gap, LapStart, Message, Priority, Stint, StintCall, StintView, Topic,
};
use drivingai_telemetry_f1::LapData;

use crate::{HEALTH_TTL_MS, Pipeline, TARGET_TTL_MS};

/// Validade de uma distância (ms): dita mais tarde, já não é essa. Chega para a calma de 6 s que o
/// árbitro guarda depois de um aviso de segurança.
const GAP_TTL_MS: u64 = 8_000;
/// Quanto (ms) pode mudar uma distância que espera pela vez: mais do que isto e já não é essa.
const GAP_MUDOU_MS: u32 = 300;
/// Chave das distâncias. Deixam de valer assim que há um carro ao lado ou alguém troca de
/// posição ([`Especialistas::distancia_mudou`]), e cortadas a meio não se repetem.
pub(crate) const DISTANCIA: &str = "estratega.distancia";
/// Chave do que se diz dos pneus ao longo do stint: poupar, a traseira, ou que estão bem.
pub(crate) const STINT: &str = "pneus.stint";
/// Chaves de "Pneus gastos", dos pneus frios ou quentes, do combustível, da asa partida e dos
/// elogios (que partilham a sua com "Bateste a volta-alvo.").
pub(crate) const DESGASTE: &str = "pneus.desgaste";
pub(crate) const TEMPERATURA: &str = "pneus.temperatura";
pub(crate) const COMBUSTIVEL: &str = "energia.combustivel";
pub(crate) const ASA: &str = "dano.asa";
pub(crate) const ELOGIO: &str = "alvo.batido";

#[derive(Debug, Default)]
pub(crate) struct Especialistas {
    stint: Stint,
    /// A última frase que [`Stint`] entregou.
    ultima: Option<StintCall>,
    elogios: Praise,
    /// Os carros da frente e de trás quando o piloto passou na meta.
    frente: Option<Gap>,
    tras: Option<Gap>,
    /// Em que lugar ia (0 sem distâncias).
    posicao: u8,
}

impl Especialistas {
    pub(crate) fn on_flashback(&mut self, volta: u8) {
        self.stint.on_flashback(volta);
        (self.frente, self.tras) = (None, None);
    }

    /// Os pneus na última passagem pela meta.
    pub(crate) fn pneus(&self) -> Option<StintView> {
        self.stint.view()
    }

    /// Já se disse, na volta `volta`, quantas voltas o combustível dá.
    pub(crate) fn combustivel_dito(&mut self, volta: u8) {
        self.stint.fuel_told(volta);
    }

    /// O piloto perguntou, e ouviu na volta `volta` o que as leituras do stint também iam dizer.
    pub(crate) fn respondido(&mut self, texto: &str, volta: u8) {
        if fuel_laps_said(texto).is_some() {
            self.stint.fuel_answered(volta);
        } else {
            self.stint.answered(texto);
        }
    }

    /// Perguntou, e ouviu na volta `volta` a que distância está o carro da frente, ou o de trás.
    pub(crate) fn distancia_dita(&mut self, volta: u8, a_frente: bool, g: Gap) {
        self.stint.gap_answered(volta, a_frente, g);
    }

    /// Uma frase dos pneus, do combustível, das distâncias ou um elogio saiu da fila sem se ouvir:
    /// não conta como dita.
    pub(crate) fn por_ouvir(&mut self, texto: &str) {
        if let Some(c) = self.ultima.filter(|c| c.text() == texto) {
            self.stint.unheard(c);
        }
        self.elogios.unheard(texto);
    }

    /// Desde a meta mudou a posição do piloto, ou quem vai à frente ou atrás dele, ou uma das
    /// distâncias que se mediram: já não são "o carro da frente" nem "o carro de trás", ou já
    /// não estão a esse tempo. Quantas vezes por volta é que o jogo atualiza o tempo:
    /// ⚠️ por confirmar no jogo (se for só de vez em quando, resta o prazo da frase).
    pub(crate) fn distancia_mudou(&self, carros: &[LapData], eu: usize) -> bool {
        let em = |car: usize| carros.get(car).map(|c| c.car_position);
        let p = self.posicao;
        // `quem`: o carro que traz a distância (cada um traz a que tem para o da frente).
        let mudou = |g: Option<Gap>, lugar: Option<u8>, quem: usize| {
            g.is_some_and(|g| {
                em(eu) != Some(p)
                    || em(g.car) != lugar
                    || carros
                        .get(quem)
                        .is_none_or(|c| c.delta_to_car_in_front_ms.abs_diff(g.ms) > GAP_MUDOU_MS)
            })
        };
        mudou(self.frente, p.checked_sub(1), eu)
            || mudou(
                self.tras,
                p.checked_add(1),
                self.tras.map_or(usize::MAX, |g| g.car),
            )
    }

    /// O carro `eu` passou na meta: a que distância estão os vizinhos na classificação.
    pub(crate) fn na_meta(&mut self, carros: &[LapData], eu: usize) {
        (self.frente, self.tras) = vizinhos(carros, eu);
        let sabe = self.frente.or(self.tras).is_some();
        self.posicao = if sabe { carros[eu].car_position } else { 0 };
    }
}

/// Os carros à frente e atrás do carro `eu` na classificação, e a que distância. O jogo dá a cada carro
/// o tempo para o da frente (o de trás tem-no para nós).
pub(crate) fn vizinhos(carros: &[LapData], eu: usize) -> (Option<Gap>, Option<Gap>) {
    let pos = carros[eu].car_position;
    let em = |p: Option<u8>| {
        let p = p.filter(|&p| p > 0 && pos > 0)?;
        // Em pista (`m_resultStatus` 2) e fora das boxes.
        carros
            .iter()
            .position(|c| c.car_position == p && c.result_status == 2 && c.pit_status == 0)
    };
    let gap = |car: usize, ms: u32| (ms > 0).then_some(Gap { car, ms });
    let frente = em(pos.checked_sub(1)).and_then(|c| gap(c, carros[eu].delta_to_car_in_front_ms));
    let tras = em(pos.checked_add(1)).and_then(|c| gap(c, carros[c].delta_to_car_in_front_ms));
    (frente, tras)
}

impl Pipeline {
    /// O que se sabe da volta em que ele vai, para o [`Stint`] (sem o combustível). `para`: a volta em que ele
    /// para ([`Self::volta_da_paragem`]), que manda mais do que a janela do jogo.
    pub(crate) fn inicio_da_volta(&self, para: Option<u8>) -> LapStart {
        let c = self.corrida;
        LapStart {
            race_rules: self.em_corrida(),
            lap: c.lap,
            total_laps: c.total_laps,
            pit_window: para.map_or(c.pit_window, |v| (v, v)),
            pit_stops: self.corrida_com_trocas().pit_stops,
            in_pits: c.in_pits,
            neutral: c.safety_car != 0,
            wear: self.car_damage().map(|d| d.tyres_wear),
            tyre_trouble: self.pneus_por_ver(),
            fuel_laps: None,
            saving_fuel: false,
            ahead: self.especialistas.frente,
            behind: self.especialistas.tras,
        }
    }

    /// As contas dos pneus deste stint.
    pub(crate) fn stint(&self) -> &Stint {
        &self.especialistas.stint
    }

    /// Primeiro estado do carro de cada volta de corrida (os outros não fazem nada; fora de uma
    /// corrida não há total de voltas, e [`Stint`] cala-se).
    /// `poupa_combustivel`: acabou de se pedir para poupar combustível.
    pub(crate) fn especialistas_na_volta(&mut self, poupa_combustivel: bool, now_ms: u64) {
        let volta = self.corrida.lap;
        let corrida = self.em_corrida();
        // Quem fala do combustível enquanto falta, e quando passa a chegar, é o conselheiro. Se não chega, ou
        // só chega por se estar a poupar, quantas voltas dá não se diz: o número quer sempre dizer que chega,
        // e quem o ouvisse deixava de poupar.
        let a_poupar = corrida && self.car_health.short_of_fuel() == Some(true);
        let falta = self.car_health.fuel_state() == Some(FuelState::Short);
        let calado = poupa_combustivel || corrida && (falta || self.combustivel_sem_leitura());
        let agora = LapStart {
            fuel_laps: self.car_health.fuel_laps(volta).filter(|_| !calado),
            saving_fuel: a_poupar,
            ..self.inicio_da_volta(self.volta_da_paragem())
        };
        let call = self.especialistas.stint.on_lap(&agora);
        let sombra = self.especialistas.stint.take_shadow();
        if let Some(linha) = sombra.filter(|_| corrida) {
            self.para_sombra(linha);
        }
        let Some(call) = call else {
            return;
        };
        self.especialistas.ultima = Some(call);
        let (chave, tema, prioridade, validade) = match call {
            // Já se disse para este jogo de pneus (chegou ao limite antes).
            StintCall::TyresWorn if !self.car_health.claim_worn() => return,
            StintCall::TyresWorn => (DESGASTE, Topic::Tyres, Priority::Normal, HEALTH_TTL_MS),
            // Não chegam ao fim do stint: também se diz a quem só quer o essencial.
            StintCall::SaveTyres if corrida => {
                (STINT, Topic::Tyres, Priority::Normal, HEALTH_TTL_MS)
            }
            StintCall::SaveTyres
            | StintCall::EaseTyres
            | StintCall::RearTyres
            | StintCall::TyresOk => (STINT, Topic::Tyres, Priority::Low, HEALTH_TTL_MS),
            StintCall::FuelLaps(_) => (COMBUSTIVEL, Topic::Fuel, Priority::Low, HEALTH_TTL_MS),
            StintCall::GapAhead(_) | StintCall::GapBehind(_) => {
                (DISTANCIA, Topic::Gaps, Priority::Low, GAP_TTL_MS)
            }
        };
        let msg = Message::new(chave, tema, prioridade, call.text(), now_ms, validade);
        let entregue = self.informa(if chave == DISTANCIA {
            msg.only_now()
        } else {
            msg
        });
        if corrida && !entregue {
            // Não conta como dita: se os pneus piorarem, o aviso que não se cala ainda sai.
            self.especialistas.stint.unheard(call);
        }
    }

    /// Fechou uma volta (com o tempo do jogo): um elogio, se o merece. Chama-se antes da
    /// volta-alvo: "Bateste a volta-alvo." fica no lugar dele (mesma chave).
    pub(crate) fn elogia(&mut self, now_ms: u64) {
        let mut elogios = std::mem::take(&mut self.especialistas.elogios);
        let voltas = self.laps_que_contam();
        let n = voltas.last().map_or(0, |l| l.number);
        let texto = elogios.on_lap(&voltas, self.em_ritmo);
        self.especialistas.elogios = elogios;
        if let Some(t) = texto {
            let t = self.boa_volta(t, n);
            self.informa(
                Message::new(
                    ELOGIO,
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

    /// Informação: em "só o essencial" fica calada, a não ser que seja importante. `false`: ficou.
    fn informa(&mut self, msg: Message) -> bool {
        let cala = self.prefs.detail == Detail::Minimal && msg.priority == Priority::Low;
        if !cala {
            self.arbiter.push(msg, &self.prefs);
        }
        !cala
    }
}
