//! O painel "Pneus e condições", pacote a pacote e pelo pipeline inteiro. Todos os valores são
//! simulados (não são de uma sessão a sério).

use super::*;
use drivingai_telemetry_f1::{
    CarTelemetry, Event, MAX_CARS, PACKET_FORMAT_2026, PacketCarDamage, PacketCarStatus,
    PacketCarTelemetry, PacketEvent, PacketId, Piso, WeatherForecast,
};

fn header(uid: u64, id: PacketId) -> Header {
    Header {
        packet_format: PACKET_FORMAT_2026,
        game_year: 25,
        game_major_version: 1,
        game_minor_version: 0,
        packet_version: 1,
        packet_id: id as u8,
        session_uid: uid,
        session_time: 0.0,
        frame_identifier: 0,
        overall_frame_identifier: 0,
        player_car_index: 0,
        secondary_player_car_index: 255,
    }
}

fn sessao_com(uid: u64, tipo: u8, formula: u8, ceu: u8) -> PacketSession {
    let bytes = crate::tests::session(ceu, 31);
    let Ok(Packet::Session(mut s)) = drivingai_telemetry_f1::parse(&bytes) else {
        panic!("sessão de teste");
    };
    s.header = header(uid, PacketId::Session);
    s.session_type = tipo;
    s.formula = formula;
    s.air_temperature = 24;
    *s
}

fn amostra(tipo: u8, minutos: u8, ceu: u8, chuva: u8) -> WeatherForecast {
    WeatherForecast {
        session_type: tipo,
        time_offset_min: minutos,
        weather: ceu,
        track_temperature: 30,
        track_temperature_change: 2,
        air_temperature: 22,
        air_temperature_change: 2,
        rain_percentage: chuva,
    }
}

fn estado(uid: u64, real: u8, visual: u8) -> PacketCarStatus {
    let mut cars = [CarStatus::default(); MAX_CARS];
    cars[0] = CarStatus {
        fuel_in_tank: 12.44,
        fuel_capacity: 110.0,
        fuel_remaining_laps: 1.26,
        actual_tyre_compound: real,
        visual_tyre_compound: visual,
        tyres_age_laps: 7,
        ers_store_energy: 2_520_000.0,
        ers_deploy_mode: 2,
        ..CarStatus::default()
    };
    PacketCarStatus {
        header: header(uid, PacketId::CarStatus),
        cars,
    }
}

fn danos(uid: u64, desgaste: [f32; 4]) -> PacketCarDamage {
    let mut cars = [CarDamage::default(); MAX_CARS];
    cars[0].tyres_wear = desgaste;
    PacketCarDamage {
        header: header(uid, PacketId::CarDamage),
        cars,
    }
}

/// `interior` pela ordem do jogo: trás esq., trás dir., frente esq., frente dir.
fn telemetria(uid: u64, interior: [u8; 4]) -> PacketCarTelemetry {
    let mut cars = [CarTelemetry::default(); MAX_CARS];
    cars[0].tyres_inner_temperature = interior;
    cars[0].tyres_surface_temperature = interior.map(|t| t.saturating_add(7));
    cars[0].tyres_pressure_psi = [21.04, 21.2, 23.4, 23.5];
    PacketCarTelemetry {
        header: header(uid, PacketId::CarTelemetry),
        cars,
        mfd_panel_index: 255,
        mfd_panel_index_secondary: 255,
        suggested_gear: 0,
    }
}

fn ler(r: &mut Recolha, p: Packet) {
    ler_em(r, p, 0);
}

fn ler_em(r: &mut Recolha, p: Packet, ms: u64) {
    r.ler(Game::F1_25, &p, ms);
}

/// Telemetria com estas temperaturas interiores de `de` a `ate` (ms), 10 vezes por segundo.
fn rolar(r: &mut Recolha, interior: [u8; 4], de: u64, ate: u64) {
    for ms in (de..=ate).step_by(100) {
        ler_em(
            r,
            Packet::CarTelemetry(Box::new(telemetria(1, interior))),
            ms,
        );
    }
}

const TREINO: u8 = 1;
const QUALIFICACAO: u8 = 5;

const CORRIDA: u8 = 15;
const CONTRARRELOGIO: u8 = 18;

/// Uma corrida de F1 com tudo o que o jogo manda.
fn corrida() -> Recolha {
    let mut r = Recolha::default();
    let mut s = sessao_com(1, CORRIDA, 0, 1);
    s.weather_forecast = vec![
        amostra(CORRIDA, 0, 1, 5),
        amostra(CORRIDA, 5, 1, 20),
        amostra(CORRIDA, 10, 3, 60),
        amostra(CORRIDA, 15, 3, 70),
        amostra(CORRIDA, 30, 4, 90),
        // De outra sessão do fim de semana: não conta.
        amostra(1, 45, 5, 100),
    ];
    ler(&mut r, Packet::Session(Box::new(s)));
    ler(&mut r, Packet::CarStatus(Box::new(estado(1, 18, 17))));
    ler(
        &mut r,
        Packet::CarDamage(Box::new(danos(1, [9.6, 10.2, 14.0, 12.4]))),
    );
    ler(
        &mut r,
        Packet::CarTelemetry(Box::new(telemetria(1, [88, 90, 94, 116]))),
    );
    r
}

#[test]
fn a_race_shows_everything_the_game_says() {
    let p = corrida().painel();
    let pn = p.pneus.expect("há pneus");
    // Frente em cima, trás em baixo (o jogo manda trás primeiro).
    assert_eq!(
        pn.rodas.map(|r| r.desgaste_pct),
        [Some(14), Some(12), Some(10), Some(10)]
    );
    assert_eq!(
        pn.rodas.map(|r| r.interior_c),
        [Some(94), Some(116), Some(88), Some(90)]
    );
    assert_eq!(pn.rodas[0].superficie_c, Some(101));
    assert_eq!(
        pn.rodas.map(|r| r.pressao_dpsi),
        [Some(234), Some(235), Some(210), Some(212)]
    );
    assert_eq!(
        (pn.composto, pn.c, pn.voltas),
        (Some("medio"), Some(3), Some(7))
    );
    assert!(!pn.frios && !p.contrarrelogio);
    assert_eq!((p.ceu, p.pista_c, p.ar_c), (Some(1), Some(31), Some(24)));
    let pv = p.previsao.expect("há previsão");
    let m: Vec<_> = pv
        .mudancas
        .iter()
        .flatten()
        .map(|m| (m.minutos, m.ceu, m.chuva_pct))
        .collect();
    assert_eq!(m, [(10, 3, 60), (30, 4, 90)], "só as mudanças");
    assert_eq!((pv.ate_min, pv.chuva_max_pct), (30, 90));
    let c = p.combustivel.expect("há combustível");
    assert_eq!((c.voltas_d, c.margem, c.kg_d), (Some(13), true, Some(124)));
    let b = p.bateria.expect("há bateria");
    assert_eq!((b.pct, b.mj_d, b.modo), (Some(63), 25, Some(2)));
    assert!(p.danos.iter().all(Option::is_none));
    // O F1 25 não dá vento.
    assert_eq!(p.vento_kmh, None);
}

#[test]
fn time_trial_never_shows_wear_or_fuel() {
    let mut r = Recolha::default();
    ler(
        &mut r,
        Packet::Session(Box::new(sessao_com(1, CONTRARRELOGIO, 0, 0))),
    );
    ler(&mut r, Packet::CarStatus(Box::new(estado(1, 16, 16))));
    ler(&mut r, Packet::CarDamage(Box::new(danos(1, [0.0; 4]))));
    ler(
        &mut r,
        Packet::CarTelemetry(Box::new(telemetria(1, [90; 4]))),
    );
    let p = r.painel();
    assert!(p.contrarrelogio);
    assert_eq!(p.combustivel, None);
    let pn = p.pneus.expect("as temperaturas contam");
    assert!(pn.rodas.iter().all(|r| r.desgaste_pct.is_none()));
    assert_eq!((pn.voltas, pn.composto), (None, Some("macio")));
    assert_eq!(pn.rodas[0].interior_c, Some(90));
}

#[test]
fn zero_wear_on_all_tyres_is_not_shown_as_zero() {
    let mut r = corrida();
    ler(&mut r, Packet::CarDamage(Box::new(danos(1, [0.0; 4]))));
    let rodas = r.painel().pneus.expect("há pneus").rodas;
    assert!(rodas.iter().all(|r| r.desgaste_pct.is_none()));
    // Pneus novos já em pista: o jogo conta, 0 % é verdade.
    ler(
        &mut r,
        Packet::CarDamage(Box::new(danos(1, [0.2, 0.2, 0.3, 0.6]))),
    );
    let rodas = r.painel().pneus.expect("há pneus").rodas;
    assert_eq!(rodas[0].desgaste_pct, Some(0));
    assert_eq!(rodas[1].desgaste_pct, Some(1));
}

#[test]
fn nothing_from_the_session_packet_yet() {
    let mut r = Recolha::default();
    ler(&mut r, Packet::CarStatus(Box::new(estado(1, 18, 17))));
    ler(&mut r, Packet::CarDamage(Box::new(danos(1, [5.0; 4]))));
    let p = r.painel();
    // Sem saber a sessão nem a categoria: nem desgaste, nem combustível, nem composto.
    let pn = p.pneus.expect("há pneus");
    assert_eq!(
        (pn.composto, pn.voltas, pn.rodas[0].desgaste_pct),
        (None, None, None)
    );
    assert_eq!((p.combustivel, p.bateria, p.ceu), (None, None, None));
}

#[test]
fn a_new_session_car_or_game_forgets_the_old_values() {
    let mut r = corrida();
    // Outra sessão: só o que ela já disse.
    ler(
        &mut r,
        Packet::Session(Box::new(sessao_com(2, CORRIDA, 0, 0))),
    );
    let p = r.painel();
    assert_eq!((p.pneus, p.combustivel, p.bateria), (None, None, None));
    assert_eq!((p.ceu, p.previsao), (Some(0), None));

    // Outro carro na mesma sessão.
    let mut r = corrida();
    let mut e = estado(1, 16, 16);
    e.header.player_car_index = 3;
    ler(&mut r, Packet::CarStatus(Box::new(e)));
    let p = r.painel();
    let pn = p.pneus.expect("o estado do carro novo");
    assert_eq!(pn.rodas, [Roda::default(); 4], "nada do carro anterior");
    assert_eq!((pn.composto, p.combustivel), (None, None));

    // Espectador (índice 255, ou `m_isSpectating`): nada de carro.
    let mut r = corrida();
    let mut d = danos(1, [50.0; 4]);
    d.header.player_car_index = 255;
    ler(&mut r, Packet::CarDamage(Box::new(d)));
    assert_eq!(r.painel().pneus, None);
    let mut r = corrida();
    let mut s = sessao_com(1, CORRIDA, 0, 0);
    s.is_spectating = true;
    ler(&mut r, Packet::Session(Box::new(s)));
    ler(&mut r, Packet::CarStatus(Box::new(estado(1, 18, 17))));
    assert_eq!(r.painel().pneus, None);
    assert_eq!(r.painel().ceu, Some(0), "as condições continuam");

    // Pacotes com o cabeçalho a zeros (bug do F1 25) não apagam nada.
    let mut r = corrida();
    let antes = r.painel();
    ler(&mut r, Packet::CarDamage(Box::new(danos(0, [99.0; 4]))));
    assert_eq!(r.painel(), antes);
}

#[test]
fn the_same_number_is_another_compound_in_another_category() {
    // F1: 20 é o C1, com o nome do composto visual.
    assert_eq!(composto(0, 20, 18), (Some("duro"), Some(1)));
    assert_eq!(composto(13, 22, 16), (Some("macio"), Some(6)));
    assert_eq!(composto(8, 7, 7), (Some("intermedio"), None));
    assert_eq!(composto(0, 8, 8), (Some("chuva"), None));
    // Número real desconhecido: fica o nome, sem o C.
    assert_eq!(composto(0, 99, 17), (Some("medio"), None));
    // F2: nunca "C1"; o nome vem das tabelas da F2.
    assert_eq!(composto(2, 20, 20), (Some("macio"), None));
    assert_eq!(composto(2, 11, 19), (Some("superMacio"), None));
    assert_eq!(composto(2, 15, 15), (Some("chuva"), None));
    // Um carro de F2 com o visual da F1 (16 a 18): a especificação não o diz, sem nome.
    assert_eq!(composto(2, 20, 18), (None, None));
    // Clássicos: seco e chuva.
    assert_eq!(composto(1, 9, 9), (Some("seco"), None));
    assert_eq!(composto(1, 10, 10), (Some("chuva"), None));
    // Categoria desconhecida: sem nome.
    assert_eq!(composto(4, 18, 17), (None, None));
    assert_eq!(composto(200, 18, 17), (None, None));
}

#[test]
fn an_f2_car_has_no_ers_and_no_f1_limits() {
    let mut r = Recolha::default();
    ler(
        &mut r,
        Packet::Session(Box::new(sessao_com(1, CORRIDA, 2, 0))),
    );
    let mut e = estado(1, 20, 20);
    e.cars[0].ers_store_energy = 0.0;
    ler(&mut r, Packet::CarStatus(Box::new(e)));
    ler(
        &mut r,
        Packet::CarTelemetry(Box::new(telemetria(1, [120; 4]))),
    );
    let p = r.painel();
    let pn = p.pneus.expect("há pneus");
    assert_eq!((pn.composto, pn.c), (Some("macio"), None));
    assert_eq!(pn.rodas[0].interior_c, Some(120), "o número mostra-se");
    assert!(!pn.rodas[0].quente && !pn.frios, "os limites são da F1");
    assert_eq!(p.bateria, None);
}

#[test]
fn temperature_limits_only_on_dry_tyres_and_dry_weather() {
    let com = |ceu: u8, visual: u8, graus: u8| {
        let mut r = Recolha::default();
        ler(
            &mut r,
            Packet::Session(Box::new(sessao_com(1, CORRIDA, 0, ceu))),
        );
        ler(&mut r, Packet::CarStatus(Box::new(estado(1, 18, visual))));
        rolar(&mut r, [graus; 4], 0, HOT_HOLD_MS);
        let pn = r.painel().pneus.expect("há pneus");
        (pn.frios, pn.rodas[0].quente)
    };
    assert_eq!(com(0, 17, 65), (true, false));
    assert_eq!(com(0, 17, 70), (false, false));
    assert_eq!(com(0, 17, 116), (false, true));
    assert_eq!(com(3, 17, 65), (false, false), "a chover");
    assert_eq!(com(0, 7, 65), (false, false), "intermédios");
    assert_eq!(com(0, 99, 65), (false, false), "composto desconhecido");
    // Sem temperaturas (zeros) não são "frios"; um valor impossível não é "quente".
    assert_eq!(com(0, 17, 0), (false, false));
    assert_eq!(com(0, 17, 255), (false, false));
}

/// "Quente" pede o mesmo tempo seguido que o aviso de voz: à volta do limite não acende e
/// apaga o aviso (nem o painel mexe).
#[test]
fn a_tyre_around_the_limit_does_not_flicker() {
    let quentes = |r: &Recolha| r.painel().pneus.expect("há pneus").rodas.map(|r| r.quente);
    let mut r = corrida();
    // Ordem do jogo: trás primeiro. A da frente direita (a última) oscila entre 115 e 116.
    let mut ms = 0;
    for _ in 0..20 {
        for graus in [115, 116] {
            rolar(&mut r, [88, 90, 94, graus], ms, ms + 1_400);
            assert_eq!(quentes(&r), [false; 4], "aos {ms} ms");
            ms += 1_500;
        }
    }
    // Sempre acima: ao fim de 10 s diz-se, só nesse pneu.
    rolar(&mut r, [88, 90, 94, 115], ms, ms);
    ms += 100;
    rolar(&mut r, [88, 90, 94, 116], ms, ms + HOT_HOLD_MS - 100);
    assert_eq!(quentes(&r), [false; 4]);
    ms += HOT_HOLD_MS;
    rolar(&mut r, [88, 90, 94, 116], ms, ms);
    assert_eq!(quentes(&r), [false, true, false, false]);
    // Arrefeceu: deixa de se dizer logo.
    rolar(&mut r, [88, 90, 94, 115], ms + 100, ms + 100);
    assert_eq!(quentes(&r), [false; 4]);
}

#[test]
fn cold_tyres_around_the_limit_do_not_flicker() {
    let frios = |r: &Recolha| r.painel().pneus.expect("há pneus").frios;
    let mut r = corrida();
    let mut ms = 0;
    for _ in 0..10 {
        rolar(&mut r, [69; 4], ms, ms + 400);
        assert!(frios(&r));
        rolar(&mut r, [70; 4], ms + 500, ms + 900);
        assert!(frios(&r), "à volta do limite continua a dizer-se");
        ms += 1_000;
    }
    rolar(&mut r, [71; 4], ms, ms + FRIOS_FICA_MS);
    assert!(!frios(&r));
}

/// O mesmo campo do jogo tem dois significados: margem em corrida, depósito nos treinos.
#[test]
fn fuel_laps_say_what_they_measure() {
    let com = |tipo: u8, voltas: f32| {
        let mut r = Recolha::default();
        ler(&mut r, Packet::Session(Box::new(sessao_com(1, tipo, 0, 0))));
        let mut e = estado(1, 18, 17);
        e.cars[0].fuel_in_tank = 39.57;
        e.cars[0].fuel_remaining_laps = voltas;
        ler(&mut r, Packet::CarStatus(Box::new(e)));
        let c = r.painel().combustivel.expect("há combustível");
        assert_eq!(c.kg_d, Some(396));
        (c.voltas_d, c.margem)
    };
    assert_eq!(com(CORRIDA, 2.63), (Some(26), true));
    assert_eq!(com(CORRIDA, -0.4), (Some(-4), true), "falta combustível");
    assert_eq!(com(TREINO, 15.19), (Some(152), false));
    assert_eq!(
        com(TREINO, -0.4),
        (None, false),
        "o depósito não é negativo"
    );
    // Qualificação e sessões desconhecidas: não se sabe o que mede, só os kg.
    assert_eq!(com(QUALIFICACAO, 15.19), (None, false));
    assert_eq!(com(10, 15.19), (None, false));
    assert_eq!(com(77, 15.19), (None, false));
}

#[test]
fn broken_values_never_get_through() {
    let mut r = Recolha::default();
    let mut s = sessao_com(1, CORRIDA, 0, 9);
    s.track_temperature = 127;
    s.weather_forecast = vec![amostra(CORRIDA, 5, 77, 20), amostra(CORRIDA, 10, 3, 200)];
    ler(&mut r, Packet::Session(Box::new(s)));
    let mut e = estado(1, 18, 17);
    e.cars[0].fuel_in_tank = f32::NAN;
    e.cars[0].ers_store_energy = f32::INFINITY;
    ler(&mut r, Packet::CarStatus(Box::new(e.clone())));
    let mut d = danos(1, [f32::NAN, f32::INFINITY, -3.0, 250.0]);
    d.cars[0].front_left_wing_damage = 255;
    d.cars[0].brakes_damage = [0, 200, 12, 3];
    ler(&mut r, Packet::CarDamage(Box::new(d)));
    let mut t = telemetria(1, [255; 4]);
    t.cars[0].tyres_pressure_psi = [f32::NAN, f32::INFINITY, -1.0, 9999.0];
    ler(&mut r, Packet::CarTelemetry(Box::new(t)));
    let p = r.painel();
    assert_eq!((p.ceu, p.pista_c, p.previsao), (None, None, None));
    assert_eq!((p.combustivel, p.bateria), (None, None));
    let pn = p.pneus.expect("há pneus");
    assert!(
        pn.rodas.iter().all(|r| r.desgaste_pct.is_none()
            && r.interior_c.is_none()
            && r.pressao_dpsi.is_none())
    );
    assert_eq!(
        p.danos.iter().flatten().collect::<Vec<_>>(),
        [&("travoes", Some(12))]
    );
    let j = p.to_json();
    assert!(!j.contains("NaN") && !j.contains("inf"), "{j}");
    // Combustível impossível, bateria acima do que o regulamento deixa: sem percentagem.
    e.cars[0].fuel_in_tank = 5.0;
    e.cars[0].fuel_remaining_laps = 1.0e30;
    e.cars[0].ers_store_energy = 4_600_000.0;
    ler(&mut r, Packet::CarStatus(Box::new(e)));
    let p = r.painel();
    assert_eq!(
        p.combustivel.map(|c| (c.voltas_d, c.kg_d)),
        Some((None, Some(50)))
    );
    assert_eq!(p.bateria.map(|b| (b.pct, b.mj_d)), Some((None, 46)));
}

#[test]
fn an_empty_battery_is_only_zero_after_it_had_charge() {
    let mut r = corrida();
    let mut e = estado(1, 18, 17);
    e.cars[0].ers_store_energy = 0.0;
    ler(&mut r, Packet::CarStatus(Box::new(e.clone())));
    assert_eq!(r.painel().bateria.and_then(|b| b.pct), Some(0));
    let mut r = Recolha::default();
    ler(
        &mut r,
        Packet::Session(Box::new(sessao_com(1, CORRIDA, 0, 0))),
    );
    ler(&mut r, Packet::CarStatus(Box::new(e)));
    assert_eq!(r.painel().bateria, None, "nunca teve carga: não se sabe");
}

#[test]
fn damage_lists_faults_first_and_then_the_biggest() {
    let mut r = corrida();
    let mut d = danos(1, [70.0, 10.0, 10.0, 10.0]);
    d.cars[0].front_left_wing_damage = 12;
    d.cars[0].floor_damage = 40;
    d.cars[0].drs_fault = true;
    ler(&mut r, Packet::CarDamage(Box::new(d)));
    let p = r.painel();
    assert_eq!(
        p.danos.iter().flatten().copied().collect::<Vec<_>>(),
        [("drs", None), ("fundo", Some(40)), ("asaEsq", Some(12))]
    );
    let rodas = p.pneus.expect("há pneus").rodas;
    assert_eq!(rodas.map(|r| r.gasto), [false, false, true, false]);
}

#[test]
fn a_dry_forecast_says_until_when() {
    let mut r = Recolha::default();
    let mut s = sessao_com(1, CORRIDA, 0, 0);
    s.weather_forecast = vec![
        amostra(CORRIDA, 0, 0, 0),
        amostra(CORRIDA, 15, 0, 10),
        amostra(CORRIDA, 30, 0, 5),
    ];
    ler(&mut r, Packet::Session(Box::new(s)));
    let pv = r.painel().previsao.expect("há previsão");
    assert!(pv.mudancas.iter().all(Option::is_none));
    assert_eq!((pv.ate_min, pv.chuva_max_pct), (30, 10));
}

#[test]
fn other_games_show_only_what_they_publish() {
    for jogo in [Game::IRacing, Game::Acc, Game::Lmu] {
        let mut r = Recolha::default();
        // Os pacotes do F1 traduzidos (com zeros onde o jogo não diz nada) não contam.
        r.ler(
            jogo,
            &Packet::Session(Box::new(sessao_com(9, CORRIDA, 0, 0))),
            0,
        );
        r.ler(
            jogo,
            &Packet::CarTelemetry(Box::new(telemetria(9, [0; 4]))),
            0,
        );
        assert_eq!(r.painel(), Painel::default());
        r.ler(
            jogo,
            &Packet::Ambiente(Ambiente {
                session_uid: 9,
                piso: Some(Piso::Humido),
                chuva: Some(true),
                pista_c: Some(23.6),
                ar_c: None,
                vento_ms: Some(5.0),
            }),
            0,
        );
        // Sem pneus, e a página diz porquê.
        assert_eq!(
            r.painel().to_json(),
            "{\"semPneus\":1,\"chuva\":1,\"piso\":\"humida\",\"pista\":24,\"vento\":18}"
        );
        // Valores estragados.
        r.ler(
            jogo,
            &Packet::Ambiente(Ambiente {
                session_uid: 9,
                pista_c: Some(4000.0),
                ar_c: Some(f32::NAN),
                vento_ms: Some(900.0),
                ..Ambiente::default()
            }),
            0,
        );
        assert_eq!(r.painel().to_json(), "{\"semPneus\":1}");
    }
    // Um "Ambiente" nunca vem do F1 25.
    let mut r = Recolha::default();
    ler(
        &mut r,
        Packet::Ambiente(Ambiente {
            session_uid: 9,
            vento_ms: Some(5.0),
            ..Ambiente::default()
        }),
    );
    assert_eq!(r.painel(), Painel::default());
}

#[test]
fn publishes_at_most_twice_per_second_and_only_changes() {
    let hub = LiveHub::new();
    let mut r = corrida();
    r.publicar(&hub, 1_000);
    let (v1, j) = hub.painel_json();
    assert!(j.contains("\"comp\":\"medio\""), "{j}");
    // Mudou logo a seguir: espera pelo intervalo.
    ler(
        &mut r,
        Packet::CarDamage(Box::new(danos(1, [20.0, 20.0, 30.0, 30.0]))),
    );
    r.publicar(&hub, 1_200);
    assert_eq!(hub.painel_json().0, v1);
    r.publicar(&hub, 1_500);
    let (v2, j) = hub.painel_json();
    assert!(v2 > v1 && j.contains("\"desg\":30"), "{j}");
    // Igual: a mesma versão (o ecrã não recebe nada).
    r.publicar(&hub, 2_000);
    assert_eq!(hub.painel_json().0, v2);
    // Sessão nova: os valores antigos saem já, sem esperar.
    ler(
        &mut r,
        Packet::Session(Box::new(sessao_com(2, CORRIDA, 0, 0))),
    );
    r.publicar(&hub, 2_050);
    let (v3, j) = hub.painel_json();
    assert!(v3 > v2 && !j.contains("pneus"), "{j}");
}

/// Pelo pipeline inteiro, com os datagramas do jogo.
#[test]
fn the_pipeline_publishes_the_panel_and_clears_it() {
    use drivingai_engineer::DriverPrefs;
    let hub = LiveHub::new();
    let mut p = crate::Pipeline::new(hub.clone(), DriverPrefs::default(), 25);
    assert_eq!(&*hub.painel_json().1, "{}");
    let mut t = 0;
    let mut volta = |p: &mut crate::Pipeline| {
        for b in [
            crate::tests::session(0, 31),
            crate::tests::car_status(17, 4, 110.0, 1.5),
            crate::tests::car_damage(22.0),
            crate::tests::lap_data(3, 100.0, 5_000, 0),
        ] {
            t += 600;
            p.on_datagram(&b, t);
        }
    };
    volta(&mut p);
    let j = hub.painel_json().1;
    assert!(
        j.contains("\"comp\":\"medio\"") && j.contains("\"desg\":22"),
        "{j}"
    );
    // "Reiniciar sessão" (o mesmo id): esquece tudo já neste pacote.
    p.on_packet(
        &Packet::Event(PacketEvent {
            header: header(42, PacketId::Event),
            event: Event::SessionStarted,
        }),
        60_000,
    );
    assert_eq!(&*hub.painel_json().1, "{}");
    volta(&mut p);
    assert!(hub.painel_json().1.contains("\"desg\":22"));
    // Outro jogo: nada do F1 fica no ecrã.
    p.set_source(crate::Source {
        game: Game::Lmu,
        ..Default::default()
    });
    p.on_datagram(&crate::tests::car_damage(22.0), 90_000);
    assert_eq!(&*hub.painel_json().1, "{}");
}

/// Um pacote do jogo que não fala do carro nem da sessão.
fn outro(uid: u64, id: PacketId, tamanho: usize) -> Vec<u8> {
    let mut b = Vec::new();
    b.extend(PACKET_FORMAT_2026.to_le_bytes());
    b.extend([25, 1, 0, 1, id as u8]);
    b.extend(uid.to_le_bytes());
    b.resize(27, 0);
    b.extend([0u8, 255]);
    b.resize(tamanho, 0);
    b
}

/// Depois da corrida, no lobby online, o jogo continua a mandar pacotes (Lobby Info duas
/// vezes por segundo, botões), mas nenhum fala do carro: os valores da corrida saem do ecrã.
#[test]
fn packets_that_say_nothing_about_the_car_do_not_keep_old_values() {
    use drivingai_engineer::DriverPrefs;
    for (uid, id, tamanho) in [
        (42, PacketId::LobbyInfo, 1062),
        (77, PacketId::LobbyInfo, 1062),
        (0, PacketId::Event, 45),
    ] {
        let hub = LiveHub::new();
        let mut p = crate::Pipeline::new(hub.clone(), DriverPrefs::default(), 25);
        let mut b = outro(uid, id, tamanho);
        if id == PacketId::Event {
            b[29..33].copy_from_slice(b"BUTN");
        }
        assert!(drivingai_telemetry_f1::parse(&b).is_ok(), "pacote de teste");
        for (i, d) in [
            crate::tests::session(0, 31),
            crate::tests::car_status(17, 4, 110.0, 1.5),
            crate::tests::car_damage(22.0),
            crate::tests::lap_data(3, 100.0, 5_000, 0),
        ]
        .iter()
        .enumerate()
        {
            p.on_datagram(d, i as u64 * 600);
        }
        assert!(hub.painel_json().1.contains("\"desg\":22"));
        for t in (2_000..=8_000).step_by(500) {
            p.on_datagram(&b, t);
        }
        assert_eq!(&*hub.painel_json().1, "{}", "{uid} {id:?}");
    }
}

/// Cada parte esquece-se sozinha: se só a sessão continua a vir, ficam só as condições.
#[test]
fn each_part_expires_on_its_own() {
    let hub = LiveHub::new();
    let mut r = corrida();
    r.publicar(&hub, 0);
    for ms in (500..=4_500).step_by(500) {
        ler_em(
            &mut r,
            Packet::Session(Box::new(sessao_com(1, CORRIDA, 0, 1))),
            ms,
        );
        r.publicar(&hub, ms);
    }
    assert!(hub.painel_json().1.contains("\"pneus\""), "ainda recente");
    ler_em(
        &mut r,
        Packet::Session(Box::new(sessao_com(1, CORRIDA, 0, 1))),
        5_000,
    );
    r.publicar(&hub, 5_000);
    assert_eq!(&*hub.painel_json().1, "{\"ceu\":1,\"pista\":31,\"ar\":24}");
    // Volta a vir: volta a aparecer.
    ler_em(
        &mut r,
        Packet::CarStatus(Box::new(estado(1, 18, 17))),
        5_500,
    );
    r.publicar(&hub, 5_500);
    assert!(hub.painel_json().1.contains("\"comp\":\"medio\""));
}
