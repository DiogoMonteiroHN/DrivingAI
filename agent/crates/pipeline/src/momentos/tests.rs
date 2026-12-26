//! Corridas a fingir (números inventados): dois ou mais carros a 10 pacotes por segundo.

use super::TipoMomento::{Chegada, Ultrapassagem};
use super::*;
use drivingai_telemetry_f1::Header;

const PISTA: f32 = 5_000.0;
const PASSO_MS: u64 = 100;

#[derive(Clone, Copy)]
struct Carro {
    /// Metros desde a partida (a volta 1 começa nos 0).
    total: f32,
    /// m/s
    v: f32,
    boxes: u8,
    estado: u8,
}

fn carro(total: f32, v: f32) -> Carro {
    Carro {
        total,
        v,
        boxes: 0,
        estado: EM_PISTA,
    }
}

/// O carro 0 é o do piloto. As posições são pela distância, como no jogo, ou as que se mandar.
struct Cena {
    m: Momentos,
    carros: Vec<Carro>,
    posicoes: Option<Vec<u8>>,
    prova: Prova,
    /// Relógio do jogo e o do PC (ms): só o primeiro volta atrás.
    jogo_ms: u64,
    pc_ms: u64,
    vistos: Vec<(TipoMomento, u64)>,
}

impl Cena {
    fn nova(carros: &[Carro]) -> Self {
        Self {
            m: Momentos::default(),
            carros: carros.to_vec(),
            posicoes: None,
            prova: Prova {
                corrida: true,
                ve_os_outros: true,
                neutra: false,
                parada: false,
                pista_m: PISTA,
            },
            jogo_ms: 0,
            pc_ms: 0,
            vistos: Vec::new(),
        }
    }

    fn passo(&mut self) {
        self.jogo_ms += PASSO_MS;
        self.pc_ms += PASSO_MS;
        for c in &mut self.carros {
            c.total += c.v * PASSO_MS as f32 / 1_000.0;
        }
        self.mostrar();
    }

    /// Os pacotes desta imagem.
    fn mostrar(&mut self) {
        let mut cars = [LapData::default(); MAX_CARS];
        let mut velocidades = [CarTelemetry::default(); MAX_CARS];
        for (k, c) in self.carros.iter().enumerate() {
            let a_frente = self.carros.iter().filter(|o| o.total > c.total).count();
            cars[k] = LapData {
                lap_distance_m: c.total.rem_euclid(PISTA),
                current_lap_num: (c.total / PISTA).floor().max(0.0) as u8 + 1,
                car_position: self.posicoes.as_ref().map_or(a_frente as u8 + 1, |p| p[k]),
                pit_status: c.boxes,
                driver_status: 4,
                result_status: c.estado,
                ..LapData::default()
            };
            velocidades[k].speed_kmh = (c.v * 3.6) as u16;
        }
        self.m.velocidades(&velocidades);
        let p = PacketLapData {
            header: Header {
                packet_format: 2026,
                game_year: 25,
                game_major_version: 1,
                game_minor_version: 0,
                packet_version: 1,
                packet_id: 2,
                session_uid: 1,
                session_time: self.jogo_ms as f32 / 1_000.0,
                frame_identifier: 0,
                overall_frame_identifier: 0,
                player_car_index: 0,
                secondary_player_car_index: 255,
            },
            cars,
            time_trial_pb_car_idx: 255,
            time_trial_rival_car_idx: 255,
        };
        self.m.ler(&p, self.prova, self.pc_ms, &mut self.vistos);
    }

    fn ate(&mut self, jogo_ms: u64) -> &mut Self {
        while self.jogo_ms < jogo_ms {
            self.passo();
        }
        self
    }

    fn tipos(&self) -> Vec<TipoMomento> {
        self.vistos.iter().map(|v| v.0).collect()
    }
}

/// O piloto a 70 m/s, 30 m atrás de um carro a 60: passa-o aos 3 s.
fn a_apanhar() -> Cena {
    Cena::nova(&[carro(1_000.0, 70.0), carro(1_030.5, 60.0)])
}

#[test]
fn ultrapassagem_limpa_conta_no_instante_da_passagem() {
    let mut c = a_apanhar();
    c.ate(8_000);
    assert_eq!(c.vistos, [], "ainda não passaram 5 s");
    c.ate(20_000);
    assert_eq!(c.vistos, [(Ultrapassagem, 3_100)]);
}

#[test]
fn se_o_outro_responde_logo_nao_houve_ultrapassagem() {
    let mut c = a_apanhar();
    c.ate(6_000);
    c.carros[1].v = 90.0;
    c.ate(8_000);
    assert!(c.carros[1].total > c.carros[0].total);
    c.ate(12_000);
    assert_eq!(c.vistos, []);
    // Mais tarde passa-o outra vez, e fica à frente: conta essa.
    c.carros[1].v = 30.0;
    c.ate(30_000);
    assert_eq!(c.tipos(), [Ultrapassagem]);
    assert!(c.vistos[0].1 > 12_000, "{:?}", c.vistos);
}

#[test]
fn lugares_ganhos_com_as_boxes_nao_contam() {
    // O outro na via das boxes, ou parado lá dentro.
    for (boxes, v) in [(1, 22.0), (2, 0.0)] {
        let mut c = a_apanhar();
        c.carros[1].boxes = boxes;
        c.carros[1].v = v;
        c.ate(20_000);
        assert!(c.carros[0].total > c.carros[1].total);
        assert_eq!(c.vistos, [], "boxes {boxes}");
    }
    // A sair das boxes quando o piloto passa: ainda é da paragem.
    let mut c = a_apanhar();
    c.carros[1].boxes = 1;
    c.ate(1_500);
    c.carros[1].boxes = 0;
    c.ate(20_000);
    assert_eq!(c.vistos, []);
    // Abrandou para entrar nas boxes: entra logo a seguir à passagem.
    let mut c = a_apanhar();
    c.ate(5_000);
    c.carros[1].boxes = 1;
    c.ate(20_000);
    assert_eq!(c.vistos, []);
    // O piloto nas boxes.
    let mut c = a_apanhar();
    c.carros[0].boxes = 1;
    c.ate(20_000);
    assert_eq!(c.vistos, []);
}

#[test]
fn um_abandono_ou_um_carro_parado_nao_contam() {
    // O jogo dá-o como abandonado (7) ou por terminar (4) e põe-no em último.
    for estado in [4, 7] {
        let mut c = a_apanhar();
        c.carros[1].estado = estado;
        c.ate(20_000);
        assert_eq!(c.vistos, [], "estado {estado}");
    }
    // Parado em pista, mesmo que o jogo ainda o dê como em corrida.
    let mut c = a_apanhar();
    c.carros[1].v = 0.0;
    c.ate(20_000);
    assert_eq!(c.vistos, []);
    // Ia avariado: abandona logo a seguir à passagem.
    let mut c = a_apanhar();
    c.ate(6_000);
    c.carros[1].estado = 7;
    c.ate(20_000);
    assert_eq!(c.vistos, []);
}

/// O carro da frente bate: ainda vai depressa quando o piloto o passa, e só depois pára. O jogo
/// demora a dá-lo como fora de corrida.
#[test]
fn um_carro_que_bateu_e_ainda_rolava_nao_conta() {
    // 30 m à frente do piloto, a perder 30 m/s² desde que bateu.
    let bateu = |parado_ate_v: f32| {
        let mut c = Cena::nova(&[carro(1_000.0, 65.0), carro(1_030.0, 65.0)]);
        while c.carros[1].v > parado_ate_v {
            c.carros[1].v = (c.carros[1].v - 3.0).max(parado_ate_v);
            c.passo();
        }
        assert_eq!(c.m.por_confirmar.len(), 1, "passou-o ainda a andar");
        c
    };
    let mut c = bateu(0.0);
    c.ate(10_000);
    c.carros[1].estado = 7;
    c.ate(20_000);
    assert_eq!(c.vistos, []);
    // O piloto acaba a corrida logo a seguir: só a chegada.
    let mut c = bateu(0.0);
    c.ate(4_000);
    c.carros[0].estado = TERMINOU;
    c.ate(20_000);
    assert_eq!(c.vistos, [(Chegada, 4_100)]);
    // Só travou mais cedo do que o piloto e segue atrás dele: conta.
    let mut c = bateu(20.0);
    c.ate(3_000);
    c.carros[1].v = 60.0;
    c.ate(20_000);
    assert_eq!(c.tipos(), [Ultrapassagem]);
}

#[test]
fn dobrar_um_carro_nao_conta() {
    // O outro leva uma volta de atraso: vai 30 m à frente em pista e atrás na classificação.
    let mut c = Cena::nova(&[carro(11_000.0, 70.0), carro(6_030.0, 60.0)]);
    c.ate(20_000);
    assert_eq!(c.vistos, []);
    // Uma volta à frente do piloto, a trocar de lugar com ele por outra razão.
    let mut c = Cena::nova(&[carro(6_000.0, 70.0), carro(11_030.0, 60.0)]);
    c.posicoes = Some(vec![5, 4]);
    c.ate(4_000);
    c.posicoes = Some(vec![4, 5]);
    c.ate(20_000);
    assert_eq!(c.vistos, []);
}

#[test]
fn acertos_de_posicoes_nao_contam() {
    // O outro vai perto mas sempre à frente do piloto, longe, ou a mais de meia volta (pelo
    // caminho mais curto parece ir atrás).
    for longe in [40.0, 600.0, 3_000.0] {
        let mut c = Cena::nova(&[carro(1_000.0, 60.0), carro(1_000.0 + longe, 60.0)]);
        c.posicoes = Some(vec![5, 4]);
        c.ate(3_000);
        c.posicoes = Some(vec![4, 5]);
        c.ate(20_000);
        assert_eq!(c.vistos, [], "{longe} m");
    }
    // Passou-o, mas o jogo devolveu o lugar ao outro.
    let mut c = a_apanhar();
    c.ate(5_000);
    c.posicoes = Some(vec![2, 1]);
    c.ate(20_000);
    assert_eq!(c.vistos, []);
}

#[test]
fn com_safety_car_ou_na_formacao_nao_conta() {
    let mut c = a_apanhar();
    c.prova.neutra = true;
    c.ate(5_000);
    c.prova.neutra = false;
    c.ate(20_000);
    assert_eq!(c.vistos, []);
}

#[test]
fn um_flashback_para_antes_desfaz_a_que_esta_por_confirmar() {
    // Para antes da passagem, e o piloto já não passa.
    let mut c = a_apanhar();
    c.ate(2_000);
    let antes = c.carros.clone();
    c.ate(6_000);
    assert_eq!(c.m.por_confirmar.len(), 1);
    (c.jogo_ms, c.carros) = (2_000, antes.clone());
    c.m.voltou(2.0);
    assert!(c.m.por_confirmar.is_empty());
    c.carros[0].v = 60.0;
    c.ate(20_000);
    assert_eq!(c.vistos, []);
    // Se passa outra vez, conta essa, com a hora dela (os 4 s que se desfizeram já passaram).
    let mut c = a_apanhar();
    c.ate(6_000);
    (c.jogo_ms, c.carros) = (2_000, antes);
    c.ate(20_000);
    assert_eq!(c.vistos, [(Ultrapassagem, 7_100)]);
    // Para depois da passagem: ela aconteceu.
    let mut c = a_apanhar();
    c.ate(4_000);
    let depois = c.carros.clone();
    c.ate(6_000);
    (c.jogo_ms, c.carros) = (4_000, depois);
    c.ate(20_000);
    assert_eq!(c.vistos, [(Ultrapassagem, 3_100)]);
}

/// O outro passa o piloto e um flashback desfá-lo: o piloto volta a estar à frente, mas não
/// ultrapassou ninguém.
#[test]
fn recuperar_o_lugar_com_um_flashback_nao_e_ultrapassar() {
    let mut c = Cena::nova(&[carro(1_030.5, 60.0), carro(1_000.0, 70.0)]);
    c.ate(2_000);
    let antes = c.carros.clone();
    c.ate(6_000);
    (c.jogo_ms, c.carros) = (2_000, antes);
    c.carros[1].v = 60.0;
    c.ate(20_000);
    assert_eq!(c.vistos, []);
}

/// Uma pausa logo a seguir à passagem (o relógio do jogo pára) não a confirma.
#[test]
fn a_pausa_nao_conta_para_confirmar() {
    let mut c = a_apanhar();
    c.ate(4_000);
    for _ in 0..200 {
        c.pc_ms += PASSO_MS;
        c.mostrar();
    }
    assert_eq!(c.vistos, []);
    c.ate(20_000);
    assert_eq!(c.vistos, [(Ultrapassagem, 3_100)]);
}

#[test]
fn varios_carros_de_uma_vez_sao_um_momento() {
    let mut c = Cena::nova(&[
        carro(1_000.0, 70.0),
        carro(1_030.5, 60.0),
        carro(1_030.8, 60.0),
        // Este fica para mais tarde.
        carro(1_060.5, 60.0),
    ]);
    c.ate(20_000);
    assert_eq!(c.vistos, [(Ultrapassagem, 3_100), (Ultrapassagem, 6_100)]);
}

/// Na passagem o piloto já cruzou a meta e o outro ainda não: vão em voltas diferentes.
#[test]
fn passar_em_cima_da_meta_conta() {
    for atras_da_meta in [205.0, 216.8, 240.0] {
        let eu = 2.0 * PISTA - atras_da_meta;
        let mut c = Cena::nova(&[carro(eu, 70.0), carro(eu + 30.5, 60.0)]);
        c.ate(20_000);
        assert_eq!(c.vistos, [(Ultrapassagem, 3_100)], "{atras_da_meta} m");
    }
}

#[test]
fn a_chegada_conta_com_e_sem_ultrapassagens() {
    // Sozinho.
    let mut c = Cena::nova(&[carro(1_000.0, 70.0), carro(3_000.0, 60.0)]);
    c.ate(10_000);
    c.carros[0].estado = TERMINOU;
    c.ate(30_000);
    assert_eq!(c.vistos, [(Chegada, 10_100)], "uma vez só");
    // Passa um carro mesmo antes da meta: fica confirmada nessa altura.
    let mut c = a_apanhar();
    c.ate(5_000);
    c.carros[0].estado = TERMINOU;
    c.ate(6_000);
    c.carros[1].estado = TERMINOU;
    c.ate(20_000);
    assert_eq!(c.vistos, [(Ultrapassagem, 3_100), (Chegada, 5_100)]);
    // O outro volta a passá-lo antes da meta: só a chegada.
    let mut c = a_apanhar();
    c.ate(4_000);
    c.carros[1].v = 120.0;
    c.ate(5_000);
    c.carros[0].estado = TERMINOU;
    c.ate(20_000);
    assert_eq!(c.vistos, [(Chegada, 5_100)]);
}

#[test]
fn sem_ver_o_piloto_a_acabar_nao_ha_chegada() {
    // A app abriu já com a corrida acabada.
    let mut c = a_apanhar();
    c.carros[0].estado = TERMINOU;
    c.ate(20_000);
    assert_eq!(c.vistos, []);
    // Abandonou, foi desclassificado, não se classificou ou retirou-se.
    for estado in [4, 5, 6, 7] {
        let mut c = Cena::nova(&[carro(1_000.0, 70.0), carro(3_000.0, 60.0)]);
        c.ate(5_000);
        c.carros[0].estado = estado;
        c.ate(20_000);
        assert_eq!(c.vistos, [], "estado {estado}");
    }
}

#[test]
fn fora_de_uma_corrida_nao_ha_momentos() {
    let mut c = a_apanhar();
    c.prova.corrida = false;
    c.ate(10_000);
    c.carros[0].estado = TERMINOU;
    c.ate(20_000);
    assert_eq!(c.vistos, []);
}

/// Num jogo que só dá a posição do piloto, só a chegada.
#[test]
fn sem_os_outros_carros_so_ha_chegada() {
    let mut c = a_apanhar();
    c.prova.ve_os_outros = false;
    c.ate(10_000);
    c.carros[0].estado = TERMINOU;
    c.ate(20_000);
    assert_eq!(c.vistos, [(Chegada, 10_100)]);
}
