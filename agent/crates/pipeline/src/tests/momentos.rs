//! As ultrapassagens, a chegada à meta e o setup nas boxes, com o pipeline inteiro (números
//! inventados). A deteção em si testa-se em `crate::momentos`.

use super::*;
use crate::TipoMomento::{Chegada, Ultrapassagem};
use drivingai_telemetry_f1::PacketLapData;

/// Uma corrida com o piloto (carro 0) a 70 m/s atrás de outro (carro 1) a 60, a 60 Hz.
struct Corrida {
    p: Pipeline,
    uid: u64,
    /// Tempo de jogo e do PC (ms).
    jogo_ms: u64,
    pc_ms: u64,
    /// Metros do piloto e do outro.
    eu: f32,
    outro: f32,
    estado: u8,
    volta: u8,
}

impl Corrida {
    fn nova(game: Game, tipo: Vec<u8>) -> Self {
        let mut p = Pipeline::new(LiveHub::new(), DriverPrefs::default(), 25);
        p.set_source(Source {
            game,
            ..Source::default()
        });
        p.on_datagram(&tipo, 0);
        Self {
            p,
            uid: 42,
            jogo_ms: 0,
            pc_ms: 0,
            eu: 1_000.0,
            outro: 1_030.0,
            estado: 2,
            volta: 1,
        }
    }

    fn voltas(&self) -> Box<PacketLapData> {
        let b = lap_data(self.volta, self.eu, self.jogo_ms as u32 + 20_000, 0);
        let Ok(Packet::LapData(mut l)) = parse(&with_uid(b, self.uid)) else {
            unreachable!()
        };
        l.header.session_time = self.jogo_ms as f32 / 1_000.0;
        for (k, (m, outro)) in [(self.eu, self.outro), (self.outro, self.eu)]
            .into_iter()
            .enumerate()
        {
            let c = &mut l.cars[k];
            (c.lap_distance_m, c.current_lap_num) = (m, self.volta);
            c.car_position = 1 + u8::from(outro > m);
            (c.result_status, c.driver_status) = (2, 4);
        }
        l.cars[0].result_status = self.estado;
        l
    }

    fn ate(&mut self, jogo_ms: u64) {
        while self.jogo_ms < jogo_ms {
            self.jogo_ms += 16;
            self.pc_ms += 16;
            self.eu += 70.0 * 0.016;
            self.outro += 60.0 * 0.016;
            let b = with_uid(telemetry(252.0, 1.0, 0.0, 8, 0.0), self.uid);
            let Ok(Packet::CarTelemetry(mut t)) = parse(&b) else {
                unreachable!()
            };
            t.header.session_time = self.jogo_ms as f32 / 1_000.0;
            t.cars[1].speed_kmh = 216;
            self.p.on_packet(&Packet::CarTelemetry(t), self.pc_ms);
            let l = Packet::LapData(self.voltas());
            self.p.on_packet(&l, self.pc_ms);
        }
    }

    /// Um evento do jogo, agora.
    fn evento(&mut self, codigo: &[u8; 4]) {
        let mut b = with_uid(lights(codigo), self.uid);
        // `m_sessionTime`, a seguir ao id da sessão.
        b[15..19].copy_from_slice(&(self.jogo_ms as f32 / 1_000.0).to_le_bytes());
        self.p.on_datagram(&b, self.pc_ms);
    }

    /// O piloto outra vez 30 m atrás do outro.
    fn atras(&mut self) {
        (self.eu, self.outro) = (1_000.0, 1_030.0);
    }

    fn momentos(&mut self) -> Vec<(TipoMomento, u64)> {
        let m = self.p.take_moments();
        assert!(m.iter().all(|m| m.generation == self.p.generation()));
        m.iter().map(|m| (m.tipo, m.quando_ms)).collect()
    }
}

#[test]
fn overtakes_and_the_finish_come_out_of_a_race() {
    let mut c = Corrida::nova(Game::F1_25, race_session(20, 0, 0));
    c.ate(7_900);
    assert_eq!(c.momentos(), []);
    c.ate(10_000);
    let m = c.momentos();
    assert!(
        matches!(m[..], [(Ultrapassagem, 3_000..=3_050)]),
        "o instante é o da passagem: {m:?}"
    );
    assert_eq!(c.momentos(), [], "lidos uma vez");
    c.estado = 3;
    c.ate(12_000);
    assert!(matches!(c.momentos()[..], [(Chegada, 10_000..=10_050)]));
}

/// Num treino não há momentos destes; nos jogos que só dizem a posição do piloto, só a chegada.
#[test]
fn practice_has_none_and_other_games_only_have_the_finish() {
    let mut c = Corrida::nova(Game::F1_25, session(0, 30));
    c.ate(10_000);
    c.estado = 3;
    c.ate(12_000);
    assert_eq!(c.momentos(), []);
    for game in [Game::IRacing, Game::Acc, Game::Lmu] {
        assert!(!game.sees_overtakes());
        let mut c = Corrida::nova(game, race_session(20, 0, 0));
        c.ate(10_000);
        c.estado = 3;
        c.ate(12_000);
        assert!(matches!(c.momentos()[..], [(Chegada, _)]), "{game:?}");
    }
}

/// O jogo volta atrás para antes da passagem, com o menu do flashback pelo meio.
#[test]
fn a_flashback_undoes_an_overtake_waiting_to_be_confirmed() {
    let mut c = Corrida::nova(Game::F1_25, race_session(20, 0, 0));
    c.ate(2_000);
    let antes = (c.jogo_ms, c.eu, c.outro);
    c.ate(6_000);
    c.pc_ms += 3_000;
    (c.jogo_ms, c.eu, c.outro) = antes;
    // O outro foge: desta vez o piloto não o passa.
    c.outro += 200.0;
    c.ate(15_000);
    assert_eq!(c.momentos(), []);
}

/// Com bandeira vermelha a corrida está parada: nem as passagens de depois dela contam, nem a que
/// estava por confirmar.
#[test]
fn a_red_flag_stops_the_overtakes() {
    // A passagem é aos 3 s.
    for bandeira in [2_000, 5_000] {
        let mut c = Corrida::nova(Game::F1_25, race_session(20, 0, 0));
        c.ate(bandeira);
        c.evento(b"RDFL");
        c.ate(15_000);
        assert_eq!(c.momentos(), [], "bandeira aos {bandeira} ms");
        // Acabar a corrida continua a contar.
        c.estado = 3;
        c.ate(16_000);
        assert!(matches!(c.momentos()[..], [(Chegada, _)]));
    }
    // A que já estava confirmada fica.
    let mut c = Corrida::nova(Game::F1_25, race_session(20, 0, 0));
    c.ate(9_000);
    c.evento(b"RDFL");
    c.ate(20_000);
    assert!(matches!(c.momentos()[..], [(Ultrapassagem, _)]));
}

/// Voltam a contar com a nova partida; e, se o jogo não disser que as luzes se apagaram, duas
/// voltas depois da bandeira.
#[test]
fn overtakes_count_again_after_the_restart() {
    let mut c = Corrida::nova(Game::F1_25, race_session(20, 0, 0));
    c.ate(2_000);
    c.evento(b"RDFL");
    c.ate(30_000);
    c.evento(b"LGOT");
    c.atras();
    c.ate(45_000);
    let m = c.momentos();
    assert!(matches!(m[..], [(Ultrapassagem, 32_900..=33_100)]), "{m:?}");
    for (voltas, conta) in [(1, 0), (2, 1)] {
        let mut c = Corrida::nova(Game::F1_25, race_session(20, 0, 0));
        c.ate(2_000);
        c.evento(b"RDFL");
        c.ate(10_000);
        for _ in 0..voltas {
            c.volta += 1;
            c.atras();
            // Antes de passar o outro.
            c.ate(c.jogo_ms + 1_000);
        }
        c.ate(c.jogo_ms + 10_000);
        assert_eq!(c.momentos().len(), conta, "{voltas} voltas depois");
    }
}

/// Um flashback para antes da bandeira desfá-la; para depois dela, não. Numa sessão nova já não há
/// bandeira.
#[test]
fn a_red_flag_is_undone_by_a_flashback_or_a_new_session() {
    for (para, conta) in [(1_000, 1), (2_600, 0)] {
        let mut c = Corrida::nova(Game::F1_25, race_session(20, 0, 0));
        c.ate(para);
        let antes = (c.jogo_ms, c.eu, c.outro);
        if para > 2_000 {
            c.evento(b"RDFL");
        }
        c.ate(5_000);
        if para < 2_000 {
            c.evento(b"RDFL");
        }
        c.ate(8_000);
        c.pc_ms += 3_000;
        (c.jogo_ms, c.eu, c.outro) = antes;
        c.ate(15_000);
        assert_eq!(c.momentos().len(), conta, "para {para} ms");
    }
    let mut c = Corrida::nova(Game::F1_25, race_session(20, 0, 0));
    c.ate(2_000);
    c.evento(b"RDFL");
    c.ate(4_000);
    c.uid = 43;
    c.p.on_datagram(&with_uid(race_session(20, 0, 0), 43), c.pc_ms);
    c.atras();
    c.ate(20_000);
    assert_eq!(c.momentos().len(), 1);
}

/// Uma ultrapassagem por confirmar numa sessão não passa para a seguinte, mesmo que o relógio
/// do jogo siga.
#[test]
fn a_new_session_starts_from_scratch() {
    let mut c = Corrida::nova(Game::F1_25, race_session(20, 0, 0));
    c.ate(5_000);
    c.uid = 43;
    c.p.on_datagram(&with_uid(race_session(20, 0, 0), 43), c.pc_ms);
    c.ate(15_000);
    assert_eq!(c.momentos(), []);
}

/// Se ninguém as ler (o gravador sem janela), não crescem sem fim.
#[test]
fn unread_moments_have_a_limit() {
    let mut c = Corrida::nova(Game::F1_25, race_session(20, 0, 0));
    for _ in 0..40 {
        c.estado = 2;
        c.ate(c.jogo_ms + 100);
        c.estado = 3;
        c.ate(c.jogo_ms + 100);
    }
    assert_eq!(c.p.take_moments().len(), MAX_MOMENTOS);
}

/// Na volta em que o carro entra nas boxes, o jogo manda um setup que não é o do piloto: numa
/// corrida não se troca o que havia. O primeiro depois de sair conta (a asa pode ter mudado).
#[test]
fn a_setup_sent_while_in_the_pits_does_not_replace_the_drivers() {
    let asa = |c: &Corrida| c.p.setup.map(|s| s.front_wing);
    let volta = |c: &mut Corrida, boxes: u8, garagem: bool| {
        let mut l = c.voltas();
        l.cars[0].pit_status = boxes;
        l.cars[0].driver_status = if garagem { 0 } else { 4 };
        c.p.on_packet(&Packet::LapData(l), 0);
    };
    for (tipo, nas_boxes) in [
        (race_session(20, 0, 0), Some(31)),
        (session(0, 30), Some(9)),
    ] {
        let mut c = Corrida::nova(Game::F1_25, tipo);
        volta(&mut c, 0, false);
        c.p.on_datagram(&car_setups(31), 0);
        // A entrar, e parado na garagem.
        for (boxes, garagem) in [(1, false), (2, false), (0, true)] {
            volta(&mut c, boxes, garagem);
            c.p.on_datagram(&car_setups(9), 0);
            assert_eq!(asa(&c), nas_boxes);
        }
        volta(&mut c, 0, false);
        assert_eq!(asa(&c), nas_boxes);
        c.p.on_datagram(&car_setups(33), 0);
        assert_eq!(asa(&c), Some(33));
    }
}
