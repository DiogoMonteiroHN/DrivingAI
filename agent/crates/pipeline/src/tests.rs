//! Sessões simuladas em bytes, como o jogo as envia, a passar pelo agente inteiro.

use super::*;
use drivingai_engineer::PttEvent;
use std::time::Duration;

mod a_tempo;
mod assuntos;
mod boxes;
mod cenas;
mod conselheiros;
mod corrida_inteira;
mod cruzamentos;
mod diretor;
mod energia;
mod especialistas;
mod juntas;
mod justo;
mod meta;
mod momentos;
mod mudancas;
mod numeracao;
mod passagem;
mod pedidos;
mod pedidos_e_pneus;
mod pneus;
mod prioridades;
mod radio;
mod rede;

const LEN: f32 = 4000.0;
const VMAX: f32 = 300.0 / 3.6;

fn header(id: u8) -> Vec<u8> {
    let mut b = Vec::with_capacity(1500);
    b.extend(2026u16.to_le_bytes());
    b.extend([25, 1, 20, 1, id]);
    b.extend(42u64.to_le_bytes());
    b.extend(0f32.to_le_bytes());
    b.extend(0u32.to_le_bytes());
    b.extend(0u32.to_le_bytes());
    b.extend([0u8, 255]);
    b
}

pub(crate) fn session(weather: u8, track_temp: i8) -> Vec<u8> {
    let mut b = header(1);
    b.resize(926, 0);
    b[29] = weather;
    b[30] = track_temp as u8;
    b[33..35].copy_from_slice(&(LEN as u16).to_le_bytes());
    b[FORMULA] = 13;
    b
}

/// `m_formula` no pacote de sessão: depois da pista (36).
const FORMULA: usize = 37;

/// O mesmo pacote com outra categoria de carro (2 = F2, 13 = F1 2026).
fn with_formula(mut b: Vec<u8>, formula: u8) -> Vec<u8> {
    b[FORMULA] = formula;
    b
}

fn motion(x: f32, z: f32) -> Vec<u8> {
    let mut b = header(0);
    b.extend(x.to_le_bytes());
    b.extend(0f32.to_le_bytes());
    b.extend(z.to_le_bytes());
    b.resize(1325, 0);
    b
}

/// Posição numa pista circular (só para o mapa nos testes).
fn circle(d: f32) -> (f32, f32) {
    circle_of(LEN, d)
}

fn circle_of(len: f32, d: f32) -> (f32, f32) {
    let a = d / len * std::f32::consts::TAU;
    let r = len / std::f32::consts::TAU;
    (r * a.cos(), r * a.sin())
}

fn telemetry(v_kmh: f32, thr: f32, brk: f32, gear: i8, steer: f32) -> Vec<u8> {
    let mut b = header(6);
    b.extend((v_kmh as u16).to_le_bytes());
    b.extend(thr.to_le_bytes());
    b.extend(steer.to_le_bytes());
    b.extend(brk.to_le_bytes());
    b.push(0);
    b.push(gear as u8);
    b.resize(1448, 0);
    b
}

pub(crate) fn lap_data(lap: u8, d: f32, t: u32, last: u32) -> Vec<u8> {
    let mut b = header(2);
    b.extend(last.to_le_bytes());
    b.extend(t.to_le_bytes());
    b.extend([0u8; 12]);
    b.extend(d.to_le_bytes());
    b.extend([0u8; 8]);
    b.push(1);
    b.push(lap);
    b.extend([0u8; 3]);
    b.push(0);
    b.extend([0u8; 6]);
    b.push(4); // em pista
    b.resize(1399, 0);
    b
}

/// Curvas: (ápice m, velocidade mínima km/h, mudança, travagem m/s²).
type Corners = [(f32, f32, i8, f32); 3];
const TRACK: Corners = [
    (700.0, 90.0, 2, 40.0),
    (1800.0, 160.0, 4, 40.0),
    (3000.0, 120.0, 3, 40.0),
];

fn speed(c: &[(f32, f32, i8, f32)], d: f32) -> (f32, bool) {
    let mut v = VMAX;
    let mut braking = false;
    for &(apex, vmin, _, decel) in c {
        let vmin = vmin / 3.6;
        let lim = if d <= apex {
            (vmin * vmin + 2.0 * decel * (apex - d)).sqrt()
        } else {
            (vmin * vmin + 2.0 * 9.0 * (d - apex)).sqrt()
        };
        if lim < v {
            v = lim;
            braking = d <= apex;
        }
    }
    (v, braking)
}

/// Gera os datagramas de uma volta a 60 Hz; devolve-os com o tempo (ms) de cada um e o
/// tempo da volta.
fn lap(number: u8, c: &Corners, last_ms: u32, t0_ms: u64) -> (Vec<(u64, Vec<u8>)>, u32) {
    lap_of(LEN, number, c, last_ms, t0_ms)
}

fn lap_of(
    len: f32,
    number: u8,
    c: &[(f32, f32, i8, f32)],
    last_ms: u32,
    t0_ms: u64,
) -> (Vec<(u64, Vec<u8>)>, u32) {
    let mut out = Vec::new();
    let (mut d, mut t) = (0.0f32, 0.0f32);
    while d < len {
        let (v, braking) = speed(c, d);
        let near = c.iter().find(|x| (d - x.0).abs() < 40.0);
        let gear = near.map_or(8, |x| x.2);
        let now = t0_ms + (t * 1000.0) as u64;
        let thr = if braking {
            0.0
        } else if near.is_some() {
            0.5
        } else {
            1.0
        };
        let steer = if near.is_some() { 0.4 } else { 0.0 };
        out.push((
            now,
            telemetry(v * 3.6, thr, if braking { 1.0 } else { 0.0 }, gear, steer),
        ));
        let (x, z) = circle_of(len, d);
        out.push((now, motion(x, z)));
        out.push((now, lap_data(number, d, (t * 1000.0) as u32, last_ms)));
        d += v / 60.0;
        t += 1.0 / 60.0;
    }
    (out, (t * 1000.0) as u32)
}

fn run(laps: &[Corners]) -> (Pipeline, Vec<(u64, String)>) {
    let mut p = Pipeline::new(LiveHub::new(), DriverPrefs::default(), 25);
    let mut said = Vec::new();
    let mut now = 0u64;
    let mut last = 0u32;
    p.on_datagram(&session(0, 30), now);
    for (i, c) in laps.iter().enumerate() {
        let (packets, t) = lap(i as u8 + 1, c, last, now);
        for (ts, b) in packets {
            for dec in p.on_datagram(&b, ts) {
                let (Decision::Say(m) | Decision::Interrupt(m)) = dec;
                said.push((ts, m.text));
            }
            now = ts;
        }
        last = t + i as u32; // tempos diferentes ao ms
    }
    p.on_datagram(&lap_data(laps.len() as u8 + 1, 0.0, 0, last), now + 20);
    (p, said)
}

#[test]
fn the_engineer_speaks_about_the_slow_corner_on_the_next_straight() {
    let mut slow = TRACK;
    slow[0].3 = 22.0; // trava cedo na curva 1 na volta 2
    let (_, said) = run(&[TRACK, slow]);
    let c1 = said
        .iter()
        .filter(|(_, t)| t == "Curva 1: trava 15 metros mais tarde.")
        .count();
    assert_eq!(
        c1, 1,
        "dito uma vez, sem repetir no resumo da volta: {said:?}"
    );
}

#[test]
fn nothing_to_say_when_the_driver_repeats_the_reference() {
    let (p, said) = run(&[TRACK, TRACK]);
    assert!(said.is_empty(), "{said:?}");
    assert!(p.transcript().is_empty());
}

#[test]
fn live_screen_snapshot_is_filled() {
    let mut slow = TRACK;
    slow[2].1 = 100.0;
    let (p, _) = run(&[TRACK, slow, TRACK]);
    let s = p.snapshot();
    assert!(s.target_ms.is_some() && s.ideal_ms.is_some());
    assert_eq!(s.track_length_m, LEN);
    assert_eq!(s.microsectors.len(), drivingai_core::DEFAULT_MICROSECTORS);
    let json = s.to_json();
    assert!(json.contains("\"len\":4000"), "{json}");
}

#[test]
fn rain_switches_the_reference() {
    let mut p = Pipeline::new(LiveHub::new(), DriverPrefs::default(), 25);
    p.on_datagram(&session(0, 40), 0);
    assert_eq!(p.condition(), Condition::DryHot);
    p.on_datagram(&session(4, 22), 10);
    assert_eq!(p.condition(), Condition::HeavyRain);
}

#[test]
fn garbage_does_not_break_anything() {
    let mut p = Pipeline::new(LiveHub::new(), DriverPrefs::default(), 25);
    for n in [0usize, 1, 29, 500, 4096] {
        assert!(p.on_datagram(&vec![0xAB; n], 0).is_empty());
    }
    let _ = p.snapshot().to_json();
}

#[test]
fn track_map_is_drawn_from_the_reference_lap() {
    let (p, _) = run(&[TRACK, TRACK]);
    let s = p.snapshot();
    assert!(s.map_version >= 1, "mapa publicado");
    assert!(s.pos.is_some());
}

fn with_uid(mut b: Vec<u8>, uid: u64) -> Vec<u8> {
    b[7..15].copy_from_slice(&uid.to_le_bytes());
    b
}

/// Distância de um pacote Lap Data gerado por `lap_data` (`None` noutros pacotes).
fn dist_of(b: &[u8]) -> Option<f32> {
    (b.len() == 1399).then(|| f32::from_le_bytes(b[49..53].try_into().unwrap()))
}

#[test]
fn track_map_has_the_track_shape_and_the_corners() {
    let hub = LiveHub::new();
    let mut p = Pipeline::new(hub.clone(), DriverPrefs::default(), 25);
    let mut now = 0u64;
    let mut last = 0u32;
    p.on_datagram(&session(0, 30), now);
    for n in 1..=2u8 {
        let (packets, t) = lap(n, &TRACK, last, now);
        for (ts, b) in packets {
            p.on_datagram(&b, ts);
            now = ts;
        }
        last = t + u32::from(n);
    }
    p.on_datagram(&lap_data(3, 0.0, 0, last), now + 20);
    let map = hub.map_json();
    let pts = map.matches("],[").count();
    assert!(pts > 300, "contorno com pontos a cada 10 m: {pts}");
    // Cada curva fica no sítio do ápice (raio da pista circular: 637 m).
    for (apex, ..) in TRACK {
        let n = n_of(apex);
        let (x, z) = circle(apex);
        let key = format!("[{n},");
        let corners = &map[map.find("\"corners\":").expect("curvas")..];
        let at = corners
            .find(&key)
            .unwrap_or_else(|| panic!("curva {n} em {corners}"));
        let rest = &corners[at + key.len()..];
        let nums: Vec<f32> = rest
            .split(']')
            .next()
            .unwrap()
            .split(',')
            .map(|v| v.parse().unwrap())
            .collect();
        assert!(
            (nums[0] - x).abs() < 15.0 && (nums[1] - z).abs() < 15.0,
            "curva {n}: {nums:?} vs ({x}, {z})"
        );
    }
}

/// Número da curva com este ápice (pela ordem da pista).
fn n_of(apex: f32) -> u8 {
    TRACK.iter().position(|c| c.0 == apex).unwrap() as u8 + 1
}

#[test]
fn a_new_session_forgets_the_old_track() {
    let hub = LiveHub::new();
    let mut p = Pipeline::new(hub.clone(), DriverPrefs::default(), 25);
    let mut slow = TRACK;
    slow[0].3 = 22.0;
    let mut now = 0u64;
    let mut last = 0u32;
    p.on_datagram(&session(0, 30), now);
    for (i, c) in [TRACK, slow].iter().enumerate() {
        let (packets, t) = lap(i as u8 + 1, c, last, now);
        for (ts, b) in packets {
            p.on_datagram(&b, ts);
            now = ts;
        }
        last = t + i as u32;
    }
    p.on_datagram(&lap_data(3, 0.0, 0, last), now + 20);
    let before = p.snapshot();
    assert!(before.target_ms.is_some() && before.map_version >= 1);
    assert!(!p.transcript().is_empty());
    // Outra pista: sessão nova.
    p.on_datagram(&with_uid(session(0, 30), 43), now + 40);
    let after = p.snapshot();
    assert_eq!(after.target_ms, None, "sem o alvo da pista anterior");
    assert_eq!(after.ideal_ms, None);
    assert_eq!(after.radio, "");
    assert!(after.map_version > before.map_version);
    assert_eq!(&*hub.map_json(), "{\"pts\":[],\"corners\":[]}");
    assert!(p.transcript().is_empty(), "transcrição é por sessão");
}

#[test]
fn a_flashback_erases_what_the_engineer_said_after_that_point() {
    let mut p = Pipeline::new(LiveHub::new(), DriverPrefs::default(), 25);
    let mut slow = TRACK;
    slow[0].3 = 22.0; // trava cedo na curva 1
    let mut now = 0u64;
    p.on_datagram(&session(0, 30), now);
    let (packets, t1) = lap(1, &TRACK, 0, now);
    for (ts, b) in packets {
        p.on_datagram(&b, ts);
        now = ts;
    }
    // Volta 2 até aos 1200 m: o engenheiro comenta a curva 1.
    let (packets, _) = lap(2, &slow, t1, now);
    for (ts, b) in packets {
        if dist_of(&b).is_some_and(|d| d > 1200.0) {
            break;
        }
        p.on_datagram(&b, ts);
        now = ts;
    }
    assert!(
        p.transcript().iter().any(|t| t.starts_with("Curva 1:")),
        "{:?}",
        p.transcript()
    );
    // Flashback para os 300 m da volta 2 e volta refeita como a referência.
    let (redo, _) = lap(2, &TRACK, t1, 0);
    let mut first = true;
    for (ts, b) in redo {
        if !dist_of(&b).is_none_or(|d| d >= 300.0) && first {
            continue;
        }
        first = false;
        p.on_datagram(&b, now + 20 + ts);
    }
    assert!(
        p.transcript().iter().all(|t| !t.starts_with("Curva 1:")),
        "o que foi desfeito não fica na transcrição: {:?}",
        p.transcript()
    );
    assert!(!p.snapshot().radio.starts_with("Curva 1:"));
}

#[test]
fn a_flashback_into_the_reference_lap_falls_back_to_the_previous_best() {
    let mut p = Pipeline::new(LiveHub::new(), DriverPrefs::default(), 25);
    let mut slower = TRACK;
    slower[1].1 = 140.0; // volta 1 mais lenta na curva 2
    let mut now = 0u64;
    p.on_datagram(&session(0, 30), now);
    let (packets, t1) = lap(1, &slower, 0, now);
    for (ts, b) in packets {
        p.on_datagram(&b, ts);
        now = ts;
    }
    let (packets, t2) = lap(2, &TRACK, t1, now);
    for (ts, b) in packets {
        p.on_datagram(&b, ts);
        now = ts;
    }
    assert!(t2 < t1);
    // Volta 3 começa (a volta 2 fecha com o tempo oficial e passa a ser o alvo).
    for k in 0..5u32 {
        p.on_datagram(&lap_data(3, k as f32 * 10.0, k * 100, t2 + 1), now + 20);
        now += 20;
    }
    assert_eq!(p.snapshot().target_ms, Some(t2 + 1));
    assert_eq!(p.snapshot().lap, 3);
    // Flashback para os 3900 m da volta 2: ela deixa de existir até ser acabada.
    p.on_datagram(&lap_data(2, 3900.0, t2 - 1000, t1), now + 20);
    let s = p.snapshot();
    assert_eq!(s.lap, 2);
    assert_eq!(s.target_ms, Some(t1), "volta 1 passa a ser o alvo");
    assert!(s.ideal_ms.is_some_and(|i| i <= t1));
}

#[test]
fn after_a_flashback_into_the_previous_lap_old_advice_is_not_repeated() {
    let mut p = Pipeline::new(LiveHub::new(), DriverPrefs::default(), 25);
    let mut slow = TRACK;
    slow[0].3 = 22.0; // trava cedo na curva 1 na volta 2
    let mut now = 0u64;
    let mut said = Vec::new();
    p.on_datagram(&session(0, 30), now);
    let (packets, t1) = lap(1, &TRACK, 0, now);
    for (ts, b) in packets {
        p.on_datagram(&b, ts);
        now = ts;
    }
    let (packets, t2) = lap(2, &slow, t1, now);
    for (ts, b) in packets {
        for dec in p.on_datagram(&b, ts) {
            let (Decision::Say(m) | Decision::Interrupt(m)) = dec;
            said.push(m.text);
        }
        now = ts;
    }
    assert_eq!(
        said.iter().filter(|t| t.starts_with("Curva 1:")).count(),
        1,
        "{said:?}"
    );
    // Volta 3 começa; flashback para os 3900 m da volta 2 e acaba-a.
    for k in 0..5u32 {
        p.on_datagram(&lap_data(3, k as f32 * 10.0, k * 100, t2), now + 20);
        now += 20;
    }
    let mut after = Vec::new();
    let (redo, _) = lap(2, &slow, t1, 0);
    let base = now + 20;
    let mut started = false;
    for (ts, b) in redo {
        if !started && !dist_of(&b).is_some_and(|d| d >= 3900.0) {
            continue;
        }
        started = true;
        for dec in p.on_datagram(&b, base + ts) {
            let (Decision::Say(m) | Decision::Interrupt(m)) = dec;
            after.push(m.text);
        }
        now = base + ts;
    }
    for k in 0..200u64 {
        for dec in p.on_datagram(
            &lap_data(3, k as f32 * 5.0, k as u32 * 60, t2 + 7),
            now + 20 * k,
        ) {
            let (Decision::Say(m) | Decision::Interrupt(m)) = dec;
            after.push(m.text);
        }
    }
    assert!(
        after.iter().all(|t| !t.starts_with("Curva 1: trava ")),
        "não repete o que já disse sobre a curva 1: {after:?}"
    );
    assert_eq!(
        p.transcript()
            .iter()
            .filter(|t| t.starts_with("Curva 1:"))
            .count(),
        1,
        "{:?}",
        p.transcript()
    );
}

/// Evento `BUTN` com os botões carregados.
fn buttons_event(status: u32) -> Vec<u8> {
    let mut b = header(3);
    b.extend(b"BUTN");
    b.extend(status.to_le_bytes());
    b.resize(45, 0);
    b
}

const ACTION1: u32 = 0x0010_0000;

#[test]
fn holding_the_wheel_button_silences_the_engineer_and_listens() {
    let hub = LiveHub::new();
    let mut p = Pipeline::new(hub, DriverPrefs::default(), 25);
    let mut slow = TRACK;
    slow[0].3 = 22.0; // trava cedo na curva 1 na volta 2: há uma dica para dizer
    let mut now = 0u64;
    p.on_datagram(&session(0, 30), now);
    let (packets, t1) = lap(1, &TRACK, 0, now);
    for (ts, b) in packets {
        p.on_datagram(&b, ts);
        now = ts;
    }
    // Na volta 2, o piloto segura o botão antes da curva 1 e só larga na reta seguinte.
    let (packets, _) = lap(2, &slow, t1, now);
    let mut said_while_talking = Vec::new();
    let mut said_after = Vec::new();
    let (mut pressed, mut released) = (false, false);
    for (ts, b) in packets {
        let d = dist_of(&b);
        let mut batch = Vec::new();
        if !pressed && d.is_some_and(|d| d > 500.0) {
            pressed = true;
            batch.push(buttons_event(ACTION1));
        }
        if pressed && !released && d.is_some_and(|d| d > 1000.0) {
            released = true;
            batch.push(buttons_event(0));
        }
        batch.push(b);
        let decs: Vec<Decision> = batch.iter().flat_map(|b| p.on_datagram(b, ts)).collect();
        for dec in decs {
            let (Decision::Say(m) | Decision::Interrupt(m)) = dec;
            if pressed && !released {
                said_while_talking.push(m.text);
            } else if released {
                said_after.push(m.text);
            }
        }
    }
    assert!(said_while_talking.is_empty(), "{said_while_talking:?}");
    assert!(
        said_after.iter().any(|t| t.starts_with("Curva 1:")),
        "a dica espera e é dita depois: {said_after:?}"
    );
    let evs = p.take_talk_events();
    assert!(
        evs.iter()
            .any(|e| matches!(e, PttEvent::TalkEnd { held_ms } if *held_ms > 3_000)),
        "{evs:?}"
    );
}

#[test]
fn a_short_tap_repeats_the_last_message() {
    let (mut p, said) = run(&[TRACK, {
        let mut s = TRACK;
        s[0].3 = 22.0;
        s
    }]);
    let last = said.last().expect("disse alguma coisa").1.clone();
    let t = said.last().unwrap().0 + 20_000;
    let mut again = Vec::new();
    let mut packets = vec![(t, buttons_event(ACTION1)), (t + 150, buttons_event(0))];
    // Na reta (sem curvas por perto), repete logo.
    packets.extend((0..10u64).map(|k| (t + 200 + k * 100, lap_data(3, 0.0, 0, 1))));
    for (ts, b) in packets {
        for dec in p.on_datagram(&b, ts) {
            let (Decision::Say(m) | Decision::Interrupt(m)) = dec;
            again.push(m.text);
        }
    }
    assert_eq!(again, vec![last]);
    assert_eq!(p.take_talk_events(), vec![PttEvent::Repeat]);
}

/// Pacotes na reta (sem curvas por perto), para o árbitro poder falar; devolve o que disse.
fn straight_after(p: &mut Pipeline, t: u64) -> Vec<String> {
    let mut out = Vec::new();
    for k in 0..10u64 {
        for dec in p.on_datagram(&lap_data(3, 0.0, 0, 1), t + k * 100) {
            let (Decision::Say(m) | Decision::Interrupt(m)) = dec;
            out.push(m.text);
        }
    }
    out
}

#[test]
fn the_button_is_pressed_before_it_counts_as_talking() {
    let mut p = Pipeline::new(LiveHub::new(), DriverPrefs::default(), 25);
    p.on_datagram(&session(0, 30), 0);
    assert!(!p.talk_pressed());
    // Logo ao carregar (ainda pode ser um toque): o microfone já pode abrir.
    p.on_datagram(&buttons_event(ACTION1), 10);
    assert!(p.talk_pressed());
    p.on_datagram(&buttons_event(0), 100);
    assert!(!p.talk_pressed());
    // Preso mais de 20 s: deixa de contar (o microfone fecha).
    p.on_datagram(&buttons_event(ACTION1), 1_000);
    p.on_datagram(&lap_data(1, 0.0, 0, 1), 22_000);
    assert!(!p.talk_pressed());
}

#[test]
fn a_spoken_mode_request_is_applied_and_answered_with_a_recorded_phrase() {
    let mut p = Pipeline::new(LiveHub::new(), DriverPrefs::default(), 25);
    p.on_datagram(&session(0, 30), 0);
    // O que o Whisper tiny ouviu num pedaço gravado "Modo corrida." (com o erro dele).
    let r = p.on_driver_said("Mado corrida, modo corrida,", 1_000);
    assert_eq!(r.as_deref(), Some("Modo corrida."));
    assert_eq!(p.prefs().mode, DrivingMode::Race);
    assert!(
        !p.mode_is_auto(),
        "pedido por voz: o modo deixa de seguir a sessão"
    );
    let said = straight_after(&mut p, 1_100);
    assert_eq!(said, vec!["Modo corrida.".to_string()]);
    assert!(drivingai_engineer::speech::pieces(&said[0]).is_some());
}

#[test]
fn a_spoken_request_in_spanish_and_one_not_understood() {
    let mut p = Pipeline::new(LiveHub::new(), DriverPrefs::default(), 25);
    p.set_language(
        drivingai_engineer::Lingua::EsEs,
        Arc::new(|t: &str| Some(t.to_string())),
    );
    p.on_datagram(&session(0, 30), 0);
    assert_eq!(
        p.on_driver_said("A partir de ahora, solo lo esencial.", 1_000)
            .as_deref(),
        Some("Só o essencial a partir de agora.")
    );
    assert_eq!(p.prefs().detail, drivingai_engineer::Detail::Minimal);
    assert_eq!(
        straight_after(&mut p, 1_100),
        vec!["Só o essencial a partir de agora.".to_string()]
    );
    assert_eq!(
        p.on_driver_said("Música,", 20_000).as_deref(),
        Some("Não percebi, podes repetir?")
    );
    let said = straight_after(&mut p, 25_000);
    assert_eq!(said, vec!["Não percebi, podes repetir?".to_string()]);
}

#[test]
fn spoken_repeat_and_best_lap() {
    let mut slow = TRACK;
    slow[0].3 = 22.0;
    let (mut p, said) = run(&[TRACK, slow]);
    let last = said.last().expect("disse alguma coisa").clone();
    let t = last.0 + 20_000;
    assert_eq!(p.on_driver_said("Repete!", t), None);
    assert_eq!(straight_after(&mut p, t + 100), [last.1]);
    // A melhor volta, com o número e o tempo dela, em pedaços gravados.
    let best = p.tracker.laps().best_lap().map(|l| (l.number, l.time_ms));
    let r = p.on_driver_said("Qual é a minha melhor volta?", t + 30_000);
    let (n, ms) = best.expect("há melhor volta");
    let text = r.expect("há resposta");
    assert_eq!(Some(text.clone()), drivingai_engineer::best_lap_call(n, ms));
    assert!(
        drivingai_engineer::speech::pieces(&text).is_some(),
        "{text}"
    );
}

/// Sem melhor volta também se responde. Aqui ainda não veio nenhum pacote das voltas: não se sabe se há
/// alguma.
#[test]
fn no_best_lap_yet_is_also_answered() {
    let mut p = Pipeline::new(LiveHub::new(), DriverPrefs::default(), 25);
    p.on_datagram(&session(0, 30), 0);
    let painel = "Tens os detalhes no painel.";
    let r = p.on_driver_said("qual é a minha melhor volta", 1_000);
    assert_eq!(r.as_deref(), Some(painel));
    assert_eq!(straight_after(&mut p, 1_100), [painel]);
}

#[test]
fn other_buttons_and_another_action_do_nothing() {
    let mut p = Pipeline::new(LiveHub::new(), DriverPrefs::default(), 25);
    p.on_datagram(&session(0, 30), 0);
    // Botão A (bit 0) e UDP Action 2: não são o botão para falar.
    p.on_datagram(&buttons_event(0x0000_0001 | 0x0020_0000), 10);
    p.on_datagram(&buttons_event(0), 2_000);
    assert!(p.take_talk_events().is_empty());
    // Com a UDP Action 2 escolhida, passa a contar.
    p.said.push(Said {
        key: String::new(),
        lap: 1,
        distance_m: 0.0,
        corner: None,
        text: "olá".into(),
        conversa: false,
        passou: false,
        topic: None,
        obrigatoria: false,
        later_m: None,
    });
    assert!(p.set_talk_action(2));
    assert!(!p.set_talk_action(13));
    p.on_datagram(&buttons_event(0x0020_0000), 3_000);
    p.on_datagram(&buttons_event(0), 3_100);
    assert_eq!(p.take_talk_events(), vec![PttEvent::Repeat]);
}

#[test]
fn repeating_the_summary_goes_to_the_conversation_voice() {
    let (mut p, _) = run(&[TRACK, TRACK, TRACK]);
    p.set_language(
        drivingai_engineer::Lingua::EnGb,
        std::sync::Arc::new(|_: &str| None),
    );
    let resumo = p.session_summary(false).join(" ");
    assert!(resumo.starts_with("Summary so far"));
    assert!(p.set_talk_action(2));
    let mut ditas = Vec::new();
    for (b, ts) in [
        (buttons_event(0x0020_0000), 900_000),
        (buttons_event(0), 900_100),
    ] {
        for dec in p.on_datagram(&b, ts) {
            let (Decision::Say(m) | Decision::Interrupt(m)) = dec;
            ditas.push(m.text);
        }
    }
    assert_eq!(p.take_talk_events(), vec![PttEvent::Repeat]);
    // Não vai pela voz de pista (em EN ficaria calado): sai para a voz da conversa.
    assert!(ditas.iter().all(|t| *t != resumo), "{ditas:?}");
    assert_eq!(p.take_repeat_conversation(), Some(resumo));
    assert_eq!(p.take_repeat_conversation(), None);
}

/// Duas voltas com a dica da curva 1 na volta 2; o botão carregado aos 500 m da volta 2.
/// `release_at`: distância onde chega o "largar" (`None` = perdeu-se na rede).
fn drive_with_button(release_at: Option<f32>) -> (Pipeline, Vec<String>) {
    let mut p = Pipeline::new(LiveHub::new(), DriverPrefs::default(), 25);
    let mut slow = TRACK;
    slow[0].3 = 22.0;
    slow[2].3 = 22.0;
    let mut now = 0u64;
    p.on_datagram(&session(0, 30), now);
    let (packets, t1) = lap(1, &TRACK, 0, now);
    for (ts, b) in packets {
        p.on_datagram(&b, ts);
        now = ts;
    }
    let (packets, _) = lap(2, &slow, t1, now);
    let mut said = Vec::new();
    let (mut pressed, mut released) = (false, false);
    for (ts, b) in packets {
        let d = dist_of(&b);
        let mut batch = Vec::new();
        if !pressed && d.is_some_and(|d| d > 500.0) {
            pressed = true;
            batch.push(buttons_event(ACTION1));
        }
        if let Some(r) = release_at
            && pressed
            && !released
            && d.is_some_and(|d| d > r)
        {
            released = true;
            batch.push(buttons_event(0));
        }
        batch.push(b);
        for b in batch {
            for dec in p.on_datagram(&b, ts) {
                let (Decision::Say(m) | Decision::Interrupt(m)) = dec;
                said.push(m.text);
            }
        }
    }
    (p, said)
}

#[test]
fn a_stuck_button_does_not_silence_the_engineer() {
    // O "largar" perdeu-se: passados 20 s o botão conta como encravado e o engenheiro
    // volta a falar (a dica da curva 3 é dita).
    let (mut p, said) = drive_with_button(None);
    let evs = p.take_talk_events();
    assert!(evs.contains(&PttEvent::Stuck), "{evs:?}");
    assert!(said.iter().any(|t| t.starts_with("Curva 3:")), "{said:?}");
}

#[test]
fn after_the_question_tips_wait_the_normal_gap() {
    let (_, said) = drive_with_button(Some(1000.0));
    assert!(said.iter().any(|t| t.starts_with("Curva 1:")), "{said:?}");
    // E o intervalo mínimo conta a partir do fim da pergunta: verificado no pipeline com
    // um relógio fixo.
    let mut p = Pipeline::new(LiveHub::new(), DriverPrefs::default(), 25);
    p.on_datagram(&session(0, 30), 0);
    p.on_datagram(&buttons_event(ACTION1), 1_000);
    p.on_datagram(&lap_data(1, 10.0, 100, 0), 2_000);
    p.on_datagram(&buttons_event(0), 3_000);
    p.arbiter.push(
        Message::new(
            "tip",
            Topic::Braking,
            Priority::Normal,
            "dica",
            3_000,
            10_000,
        ),
        &DriverPrefs::default(),
    );
    assert!(p.on_datagram(&lap_data(1, 20.0, 200, 0), 3_100).is_empty());
    let later = p.on_datagram(&lap_data(1, 30.0, 300, 0), 6_000);
    assert_eq!(later.len(), 1, "dita depois do intervalo");
}

#[test]
fn talking_does_not_cut_a_critical_warning() {
    let mut p = Pipeline::new(LiveHub::new(), DriverPrefs::default(), 25);
    p.on_datagram(&session(0, 30), 0);
    p.arbiter.push(
        Message::new(
            "yellow",
            Topic::Safety,
            Priority::Critical,
            "Bandeira amarela.",
            0,
            5_000,
        ),
        &DriverPrefs::default(),
    );
    assert_eq!(p.on_datagram(&lap_data(1, 10.0, 100, 0), 100).len(), 1);
    assert!(p.saying_critical());
    p.on_datagram(&buttons_event(ACTION1), 200);
    p.on_datagram(&lap_data(1, 20.0, 200, 0), 700);
    assert_eq!(p.take_talk_events(), vec![PttEvent::TalkStart]);
    assert!(p.saying_critical(), "o aviso crítico acaba de ser dito");
}

#[test]
fn nothing_to_repeat_is_not_announced() {
    let mut p = Pipeline::new(LiveHub::new(), DriverPrefs::default(), 25);
    p.on_datagram(&session(0, 30), 0);
    p.on_datagram(&buttons_event(ACTION1), 100);
    p.on_datagram(&buttons_event(0), 200);
    assert!(p.take_talk_events().is_empty());
}

#[test]
fn the_newest_button_events_are_kept() {
    let mut p = Pipeline::new(LiveHub::new(), DriverPrefs::default(), 25);
    p.on_datagram(&session(0, 30), 0);
    p.said.push(Said {
        key: String::new(),
        lap: 1,
        distance_m: 0.0,
        corner: None,
        text: "olá".into(),
        conversa: false,
        passou: false,
        topic: None,
        obrigatoria: false,
        later_m: None,
    });
    let mut t = 0;
    for _ in 0..70 {
        p.on_datagram(&buttons_event(ACTION1), t);
        p.on_datagram(&buttons_event(0), t + 100);
        t += 1_000;
    }
    p.on_datagram(&buttons_event(ACTION1), t);
    p.on_datagram(&lap_data(1, 0.0, 0, 0), t + 500);
    let evs = p.take_talk_events();
    assert_eq!(evs.len(), MAX_TALK_EVENTS);
    assert_eq!(evs.last(), Some(&PttEvent::TalkStart));
}

#[test]
fn real_speech_duration_replaces_the_estimate_only_while_speaking() {
    let mut p = Pipeline::new(LiveHub::new(), DriverPrefs::default(), 25);
    // Calado: não começa a "falar" só por receber uma duração.
    p.set_speech_duration(1_000, Duration::from_secs(2));
    assert_eq!(p.speaking_until_ms, 0);
    p.speaking_until_ms = 5_000;
    p.set_speech_duration(1_000, Duration::from_millis(1_800));
    assert_eq!(p.speaking_until_ms, 2_800);
    // Duração absurda: no máximo 30 s.
    p.set_speech_duration(1_000, Duration::MAX);
    assert_eq!(p.speaking_until_ms, 31_000);
}

fn session_of_type(t: u8) -> Vec<u8> {
    let mut b = session(0, 30);
    // m_sessionType: depois de weather, trackTemp, airTemp, totalLaps e trackLength.
    b[35] = t;
    b
}

#[test]
fn driving_mode_follows_the_session_until_the_driver_chooses() {
    use drivingai_engineer::DrivingMode;
    let mut p = Pipeline::new(LiveHub::new(), DriverPrefs::default(), 25);
    assert!(p.mode_is_auto());
    p.on_datagram(&session_of_type(15), 0);
    assert_eq!(p.prefs_mut().mode, DrivingMode::Race);
    p.on_datagram(&session_of_type(7), 10);
    assert_eq!(p.prefs_mut().mode, DrivingMode::Qualifying);
    // O piloto escolhe: a sessão deixa de mandar.
    p.set_driving_mode(Some(DrivingMode::SaveTyres));
    p.on_datagram(&session_of_type(15), 20);
    assert_eq!(p.prefs_mut().mode, DrivingMode::SaveTyres);
    // Volta ao automático: segue logo a sessão atual.
    p.set_driving_mode(None);
    assert_eq!(p.prefs_mut().mode, DrivingMode::Race);
}

/// O ecrã ao vivo (25 Hz) não pode ficar mais caro a cada volta: numa sessão longa o
/// custo de cada instantâneo deve ser parecido com o do início.
/// Lento em debug (constrói 60 voltas): corre no CI em release (`--ignored`).
#[test]
#[ignore]
fn live_snapshot_cost_does_not_grow_with_the_number_of_laps() {
    fn cost(p: &Pipeline) -> std::time::Duration {
        let t = std::time::Instant::now();
        for _ in 0..500 {
            std::hint::black_box(p.snapshot());
        }
        t.elapsed()
    }
    let (short, _) = run(&[TRACK; 4]);
    let (long, _) = run(&[TRACK; 60]);
    let (a, b) = (cost(&short), cost(&long));
    assert!(
        b < a * 4,
        "4 voltas: {a:?}; 60 voltas: {b:?} por 500 instantâneos"
    );
}

#[test]
fn closed_laps_come_out_once_with_the_session_context() {
    let (mut p, _) = run(&[TRACK, TRACK, TRACK]);
    // A última fica à espera (um flashback para trás da meta podia apagá-la).
    let mut closed = p.take_closed_laps();
    assert_eq!(
        closed.iter().map(|c| c.lap.number).collect::<Vec<_>>(),
        vec![1, 2]
    );
    p.flush_closed_laps();
    closed.extend(p.take_closed_laps());
    let numbers: Vec<u8> = closed.iter().map(|c| c.lap.number).collect();
    assert_eq!(numbers, vec![1, 2, 3]);
    // A temperatura da pista do pacote de sessão (30 °C em `run`) vai com cada volta.
    assert!(closed.iter().all(|c| c.track_temp_c == Some(30)));
    assert!(closed.iter().all(|c| c.generation == closed[0].generation));
    assert!(
        closed.iter().all(|c| c.track_id.is_some()),
        "pista vem do pacote de sessão"
    );
    assert!(closed.iter().all(|c| !c.lap.samples().is_empty()));
    // Com referência (a partir da 2.ª volta), cada volta leva as medidas das curvas.
    assert!(!closed[1].corners.is_empty(), "{:?}", closed[1].corners);
    assert!(closed[1].corners.iter().all(|m| m.delta_ms.is_some()));
    assert!(p.take_closed_laps().is_empty(), "cada volta sai uma só vez");
    // A volta que desenhou o mapa leva-o; as curvas têm a numeração das medidas.
    let com_mapa: Vec<_> = closed.iter().filter(|c| c.map.is_some()).collect();
    assert!(!com_mapa.is_empty(), "uma volta leva o mapa");
    let mapa = com_mapa[0].map.as_ref().unwrap();
    assert!(mapa.points.len() > 10);
    let medidas: std::collections::BTreeSet<u8> =
        closed[1].corners.iter().map(|m| m.corner).collect();
    let no_mapa: std::collections::BTreeSet<u8> = mapa.corners.iter().map(|c| c.0).collect();
    assert!(medidas.is_subset(&no_mapa), "{medidas:?} vs {no_mapa:?}");
}

/// O jogo dá a volta por anulada neste pacote das voltas.
fn anulada(mut b: Vec<u8>) -> Vec<u8> {
    let i = header(2).len() + 37;
    b[i] = 1;
    b
}

/// Conduz voltas seguidas a partir da `primeira`: cada uma com as curvas e, se for o caso, o
/// sítio (m) onde o jogo a anula. Devolve a hora do último pacote e o tempo da última volta.
fn conduz(
    p: &mut Pipeline,
    primeira: u8,
    laps: &[(Corners, Option<f32>)],
    mut now: u64,
    mut last: u32,
) -> (u64, u32) {
    for (i, (c, onde)) in laps.iter().enumerate() {
        let (packets, t) = lap(primeira + i as u8, c, last, now);
        for (ts, b) in packets {
            let falta = onde.is_some_and(|m| dist_of(&b).is_some_and(|d| d >= m));
            p.on_datagram(&if falta { anulada(b) } else { b }, ts);
            now = ts;
        }
        last = t + i as u32;
    }
    let seguinte = primeira + laps.len() as u8;
    p.on_datagram(&lap_data(seguinte, 0.0, 0, last), now + 20);
    (now + 20, last)
}

fn numeros(c: &[drivingai_engineer::CornerMetric]) -> Vec<u8> {
    c.iter().map(|m| m.corner).collect()
}

#[test]
fn every_lap_of_the_session_gets_its_corners_measured() {
    // Como no teste real: duas voltas anuladas, a 3 é a primeira que conta e a 4 é anulada.
    let mut lenta = TRACK;
    lenta[0].1 = 75.0;
    let mut p = Pipeline::new(LiveHub::new(), DriverPrefs::default(), 25);
    p.on_datagram(&session(0, 30), 0);
    let falta = Some(1700.0);
    conduz(
        &mut p,
        1,
        &[
            (lenta, falta),
            (TRACK, falta),
            (TRACK, None),
            (TRACK, falta),
        ],
        0,
        0,
    );
    let mut voltas = p.take_closed_laps();
    // A volta 3 já saiu (a 4 fechou): as anteriores medem-se com ela.
    let tarde = p.take_late_corners();
    p.flush_closed_laps();
    voltas.extend(p.take_closed_laps());
    assert_eq!(
        voltas.iter().map(|v| v.lap.number).collect::<Vec<_>>(),
        vec![1, 2, 3, 4]
    );
    // Onde foram anuladas (com a folga de um pacote).
    let onde = |i: usize| voltas[i].lap.invalidated_m;
    assert!(onde(0).is_some_and(|m| (1700.0..1702.0).contains(&m)));
    assert_eq!(onde(2), None);
    // A própria referência: medida, sem uma diferença de zeros inventada.
    assert_eq!(numeros(&voltas[2].corners), vec![1, 2, 3]);
    assert!(voltas[2].corners.iter().all(|m| m.delta_ms.is_none()));
    assert!(voltas[3].corners.iter().all(|m| m.delta_ms.is_some()));
    // As duas primeiras saíram sem medidas; chegam depois, com a mesma numeração.
    assert!(voltas[0].corners.is_empty() && voltas[1].corners.is_empty());
    assert_eq!(tarde.len(), 1);
    let (geracao, medidas) = &tarde[0];
    assert_eq!(*geracao, voltas[2].generation);
    assert_eq!(medidas.iter().map(|m| m.0).collect::<Vec<_>>(), vec![1, 2]);
    assert!(medidas.iter().all(|m| numeros(&m.1) == vec![1, 2, 3]));
    let c1 = &medidas[0].1[0];
    assert!(c1.delta_ms.is_some_and(|d| d > 50), "{c1:?}");
    assert!((c1.min_speed_kmh - 75.0).abs() < 3.0, "{c1:?}");
    assert!(p.take_late_corners().is_empty(), "saem uma só vez");
}

#[test]
fn a_session_without_a_valid_lap_is_measured_only_when_it_ends() {
    let mut p = Pipeline::new(LiveHub::new(), DriverPrefs::default(), 25);
    p.on_datagram(&session(0, 30), 0);
    let mut lenta = TRACK;
    lenta[1].1 = 120.0;
    conduz(&mut p, 1, &[(TRACK, Some(700.0)), (lenta, Some(0.0))], 0, 0);
    // Uma pausa (o jogo calado) não decide nada: ainda pode vir uma volta que conte.
    p.flush_closed_laps();
    assert_eq!(p.take_closed_laps().len(), 2);
    assert!(p.take_late_corners().is_empty());
    // O jogo diz que a sessão acabou.
    let mut send = header(3);
    send.extend(b"SEND");
    send.resize(45, 0);
    p.on_datagram(&send, 999_000);
    let resumo = p.take_end_summary();
    let tarde = p.take_late_corners();
    assert_eq!(tarde.len(), 1);
    let medidas = &tarde[0].1;
    assert_eq!(medidas.iter().map(|m| m.0).collect::<Vec<_>>(), vec![1, 2]);
    for (_, c) in medidas {
        assert_eq!(numeros(c), vec![1, 2, 3]);
        assert!(c.iter().all(|m| m.delta_ms.is_none()));
    }
    // A volta anulada só disse onde são as curvas: não há referência nem melhor volta.
    assert!(p.coach.reference().is_none());
    assert_eq!(p.snapshot().target_ms, None);
    assert_eq!(resumo.len(), 1, "{resumo:?}");
    p.finish_corner_metrics();
    assert!(p.take_late_corners().is_empty());
}

#[test]
fn a_new_session_measures_what_the_old_one_left_behind() {
    let mut p = Pipeline::new(LiveHub::new(), DriverPrefs::default(), 25);
    p.on_datagram(&session(0, 30), 0);
    let (now, _) = conduz(
        &mut p,
        1,
        &[(TRACK, Some(700.0)), (TRACK, Some(700.0))],
        0,
        0,
    );
    p.on_datagram(&with_uid(session(0, 30), 77), now + 100);
    let voltas = p.take_closed_laps();
    assert_eq!(voltas.len(), 2);
    let tarde = p.take_late_corners();
    assert_eq!(tarde.len(), 1);
    assert_eq!(tarde[0].0, voltas[0].generation, "da sessão que acabou");
    assert_eq!(tarde[0].1.len(), 2);
    // A sessão nova não herda a numeração nem voltas por medir.
    assert!(p.session_corners.is_empty());
    p.finish_corner_metrics();
    assert!(p.take_late_corners().is_empty());
}

#[test]
fn laps_in_the_rain_wait_for_a_reference_in_the_rain() {
    let mut p = Pipeline::new(LiveHub::new(), DriverPrefs::default(), 25);
    p.on_datagram(&session(0, 30), 0);
    let (now, last) = conduz(&mut p, 1, &[(TRACK, None), (TRACK, None)], 0, 0);
    p.on_datagram(&session(4, 22), now + 10);
    assert_eq!(p.condition(), Condition::HeavyRain);
    let mut molhada = TRACK;
    molhada[0].1 = 70.0;
    let (now, last) = conduz(
        &mut p,
        3,
        &[(molhada, Some(700.0)), (TRACK, Some(700.0))],
        now + 20,
        last,
    );
    p.flush_closed_laps();
    // Há uma referência, mas com a pista seca: não serve para comparar.
    assert!(p.take_late_corners().is_empty());
    // Nem quando a pista volta a secar e a referência do seco é outra vez a de agora.
    p.on_datagram(&session(0, 30), now + 10);
    assert_eq!(p.condition(), Condition::Dry);
    conduz(&mut p, 5, &[(TRACK, None)], now + 20, last);
    p.flush_closed_laps();
    assert!(p.take_late_corners().is_empty());
    p.finish_corner_metrics();
    let tarde = p.take_late_corners();
    let medidas = &tarde[0].1;
    assert_eq!(medidas.iter().map(|m| m.0).collect::<Vec<_>>(), vec![3, 4]);
    assert!(
        medidas
            .iter()
            .all(|m| numeros(&m.1) == vec![1, 2, 3] && m.1.iter().all(|c| c.delta_ms.is_none()))
    );
}

#[test]
fn a_lap_erased_by_a_flashback_is_never_measured() {
    let mut p = Pipeline::new(LiveHub::new(), DriverPrefs::default(), 25);
    p.on_datagram(&session(0, 30), 0);
    let (now, _) = conduz(&mut p, 1, &[(TRACK, Some(700.0))], 0, 0);
    // Volta atrás da meta e o piloto sai antes de a fechar outra vez.
    p.on_datagram(&lap_data(1, 3900.0, 60_000, 0), now + 50);
    p.flush_closed_laps();
    p.finish_corner_metrics();
    assert!(p.take_closed_laps().is_empty());
    assert!(p.take_late_corners().is_empty());
}

#[test]
fn a_lap_saved_by_a_flashback_is_not_measured_against_itself() {
    let mut p = Pipeline::new(LiveHub::new(), DriverPrefs::default(), 25);
    p.on_datagram(&session(0, 30), 0);
    // Anulada perto do fim; o piloto volta atrás e acaba-a limpa: passa a ser a referência.
    let (now, t1) = conduz(&mut p, 1, &[(TRACK, Some(3950.0))], 0, 0);
    let (redo, _) = lap(1, &TRACK, 0, now);
    for (ts, b) in redo {
        if dist_of(&b).is_some_and(|d| d >= 3900.0) {
            p.on_datagram(&b, ts);
        }
    }
    p.on_datagram(&lap_data(2, 0.0, 0, t1 + 5), now + 200_000);
    p.flush_closed_laps();
    p.finish_corner_metrics();
    let voltas = p.take_closed_laps();
    assert_eq!(voltas.len(), 1);
    assert!(voltas[0].lap.valid);
    assert_eq!(voltas[0].lap.invalidated_m, None);
    assert_eq!(numeros(&voltas[0].corners), vec![1, 2, 3]);
    assert!(voltas[0].corners.iter().all(|m| m.delta_ms.is_none()));
    assert!(p.take_late_corners().is_empty(), "já saiu medida");
}

/// Põe o setor e os tempos dos setores 1 e 2 num pacote das voltas, como o jogo os manda.
fn com_setores(mut b: Vec<u8>, s1: u32, s2: u32) -> Vec<u8> {
    let Some(d) = dist_of(&b) else { return b };
    let h = header(2).len();
    let setor = if d < 1300.0 {
        0
    } else if d < 2600.0 {
        1
    } else {
        2
    };
    let mut poe = |i: usize, ms: u32| {
        b[i..i + 2].copy_from_slice(&((ms % 60_000) as u16).to_le_bytes());
        b[i + 2] = (ms / 60_000) as u8;
    };
    poe(h + 8, if setor >= 1 { s1 } else { 0 });
    poe(h + 11, if setor >= 2 { s2 } else { 0 });
    b[h + 36] = setor;
    b
}

#[test]
fn closed_laps_carry_the_game_sectors() {
    let mut p = Pipeline::new(LiveHub::new(), DriverPrefs::default(), 25);
    p.on_datagram(&session(0, 30), 0);
    let (v1, t1) = lap(1, &TRACK, 0, 0);
    let mut now = 0;
    for (ts, b) in v1 {
        p.on_datagram(&com_setores(b, 20_000, 21_500), ts);
        now = ts;
    }
    // Volta 2: flashback do terceiro setor para o primeiro, com um setor 1 novo.
    let (v2, t2) = lap(2, &TRACK, t1, now);
    let ate = |b: &[u8], m: f32| dist_of(b).is_some_and(|d| d > m);
    for (ts, b) in v2.iter().take_while(|(_, b)| !ate(b, 3000.0)) {
        p.on_datagram(&com_setores(b.clone(), 25_000, 22_000), *ts);
        now = *ts;
    }
    let mut desde = None;
    for (ts, b) in v2.iter().skip_while(|(_, b)| !ate(b, 1000.0)) {
        let base = *desde.get_or_insert(*ts);
        let t = now + 20 + (*ts - base);
        p.on_datagram(&com_setores(b.clone(), 19_000, 21_000), t);
    }
    now += 20 + v2.last().unwrap().0;
    // Volta 3: sem setores (outro jogo, ou pacotes perdidos). Tempos diferentes ao ms.
    let t2 = t2 + 1;
    let (v3, t3) = lap(3, &TRACK, t2, now);
    for (ts, b) in v3 {
        p.on_datagram(&b, ts);
        now = ts;
    }
    for k in 0..5u32 {
        p.on_datagram(&lap_data(4, k as f32 * 10.0, k * 100, t3 + 2), now + 20);
        now += 20;
    }
    p.flush_closed_laps();
    let voltas = p.take_closed_laps();
    let s: Vec<_> = voltas
        .iter()
        .map(|c| (c.lap.number, c.setores_ms))
        .collect();
    assert_eq!(
        s,
        vec![
            (1, Some([20_000, 21_500, t1 - 41_500])),
            (2, Some([19_000, 21_000, t2 - 40_000])),
            (3, None),
        ]
    );
}

#[test]
fn two_laps_with_exactly_the_same_time_are_both_official() {
    let mut p = Pipeline::new(LiveHub::new(), DriverPrefs::default(), 25);
    p.on_datagram(&session(0, 30), 0);
    let (mut now, mut last) = (0, 0);
    for n in 1..=2 {
        let (v, t) = lap(n, &TRACK, last, now);
        for (ts, b) in v {
            p.on_datagram(&com_setores(b, 20_000, 21_500), ts);
            now = ts;
        }
        assert!(last == 0 || last == t, "as duas voltas têm o mesmo tempo");
        last = t;
    }
    // O jogo manda sempre o mesmo valor: não há como ver que mudou. Diz-o o histórico da sessão.
    for k in 0..70u32 {
        now += 17;
        p.on_datagram(&lap_data(3, k as f32, k * 17, last), now);
    }
    p.on_datagram(&meta::historico(0, &[last, last]), now);
    p.flush_closed_laps();
    let voltas = p.take_closed_laps();
    let v: Vec<_> = voltas
        .iter()
        .map(|c| (c.lap.number, c.lap.time_ms, c.lap.time_estimated))
        .collect();
    assert_eq!(v, vec![(1, last, false), (2, last, false)]);
    assert_eq!(voltas[1].setores_ms, Some([20_000, 21_500, last - 41_500]));
}

#[test]
fn sectors_need_the_official_time_of_the_same_lap() {
    let mut v = drivingai_core::Lap::new(5, 90_000, true, 4000.0, Vec::new());
    assert_eq!(
        crate::setores_da_volta(&v, Some((5, 30_000, 31_000))),
        Some([30_000, 31_000, 29_000])
    );
    assert_eq!(crate::setores_da_volta(&v, None), None);
    assert_eq!(crate::setores_da_volta(&v, Some((4, 30_000, 31_000))), None);
    // Setores que não cabem no tempo da volta.
    assert_eq!(crate::setores_da_volta(&v, Some((5, 60_000, 30_000))), None);
    assert_eq!(crate::setores_da_volta(&v, Some((5, u32::MAX, 1))), None);
    v.time_estimated = true;
    assert_eq!(crate::setores_da_volta(&v, Some((5, 30_000, 31_000))), None);
}

#[test]
fn closed_lap_waits_until_the_next_lap_is_past_800_m() {
    let mut p = Pipeline::new(LiveHub::new(), DriverPrefs::default(), 25);
    let mut now = 0u64;
    p.on_datagram(&session(0, 30), now);
    let (packets, t1) = lap(1, &TRACK, 0, now);
    for (ts, b) in packets {
        p.on_datagram(&b, ts);
        now = ts;
    }
    // Começo da volta 2 (até aos 500 m): a volta 1 ainda pode voltar atrás.
    let (packets, _) = lap(2, &TRACK, t1, now);
    let mut rest = Vec::new();
    for (ts, b) in packets {
        if dist_of(&b).is_some_and(|d| d > 500.0) || !rest.is_empty() {
            rest.push((ts, b));
            continue;
        }
        p.on_datagram(&b, ts);
    }
    assert!(p.take_closed_laps().is_empty(), "ainda à espera aos 500 m");
    // Passados os 800 m, sai.
    for (ts, b) in rest {
        if dist_of(&b).is_some_and(|d| d > 1000.0) {
            break;
        }
        p.on_datagram(&b, ts);
    }
    let out = p.take_closed_laps();
    assert_eq!(
        out.iter().map(|c| c.lap.number).collect::<Vec<_>>(),
        vec![1]
    );
}

#[test]
fn a_flashback_behind_the_line_drops_the_held_lap_and_it_closes_again_once() {
    let mut p = Pipeline::new(LiveHub::new(), DriverPrefs::default(), 25);
    let mut now = 0u64;
    p.on_datagram(&session(0, 30), now);
    let (packets, t1) = lap(1, &TRACK, 0, now);
    for (ts, b) in packets {
        p.on_datagram(&b, ts);
        now = ts;
    }
    let (packets, t2) = lap(2, &TRACK, t1, now);
    for (ts, b) in packets {
        p.on_datagram(&b, ts);
        now = ts;
    }
    // Volta 3 começa (volta 2 à espera); flashback para os 3900 m da volta 2.
    for k in 0..5u32 {
        p.on_datagram(&lap_data(3, k as f32 * 10.0, k * 100, t2 + 3), now + 20);
        now += 20;
    }
    assert_eq!(
        p.take_closed_laps()
            .iter()
            .map(|c| c.lap.number)
            .collect::<Vec<_>>(),
        vec![1]
    );
    let (redo, _) = lap(2, &TRACK, t1, 0);
    let base = now + 20;
    let mut started = false;
    for (ts, b) in redo {
        if !started && !dist_of(&b).is_some_and(|d| d >= 3900.0) {
            continue;
        }
        started = true;
        p.on_datagram(&b, base + ts);
        now = base + ts;
    }
    for k in 0..400u64 {
        p.on_datagram(
            &lap_data(3, k as f32 * 5.0, k as u32 * 60, t2 + 7),
            now + 20 * k,
        );
    }
    let out = p.take_closed_laps();
    assert_eq!(
        out.iter().map(|c| c.lap.number).collect::<Vec<_>>(),
        vec![2],
        "a volta 2 sai uma só vez, a refeita"
    );
    assert_eq!(out[0].lap.time_ms, t2 + 7, "é a versão depois do flashback");
}

#[test]
fn a_flashback_behind_the_line_then_quitting_never_sends_the_erased_lap() {
    let mut p = Pipeline::new(LiveHub::new(), DriverPrefs::default(), 25);
    let mut now = 0u64;
    p.on_datagram(&session(0, 30), now);
    let (packets, t1) = lap(1, &TRACK, 0, now);
    for (ts, b) in packets {
        p.on_datagram(&b, ts);
        now = ts;
    }
    let (packets, t2) = lap(2, &TRACK, t1, now);
    for (ts, b) in packets {
        p.on_datagram(&b, ts);
        now = ts;
    }
    for k in 0..5u32 {
        p.on_datagram(&lap_data(3, k as f32 * 10.0, k * 100, t2 + 3), now + 20);
        now += 20;
    }
    assert_eq!(
        p.take_closed_laps()
            .iter()
            .map(|c| c.lap.number)
            .collect::<Vec<_>>(),
        vec![1],
        "a volta 2 está à espera"
    );
    // Flashback para os 3900 m da volta 2 e o piloto sai antes da meta.
    p.on_datagram(&lap_data(2, 3900.0, 60_000, t1), now + 20);
    p.flush_closed_laps();
    assert!(
        p.take_closed_laps().is_empty(),
        "a volta apagada pelo flashback não sai"
    );
}

/// Duas voltas inteiras e a terceira começada (`metros`); a volta 1 já se leu. Devolve o
/// pipeline, a hora do último pacote e os tempos das voltas 1 e 2.
fn duas_voltas_e_o_inicio_da_terceira(metros: f32) -> (Pipeline, u64, u32, u32) {
    let mut p = Pipeline::new(LiveHub::new(), DriverPrefs::default(), 25);
    let mut now = 0u64;
    p.on_datagram(&session(0, 30), now);
    let (packets, t1) = lap(1, &TRACK, 0, now);
    for (ts, b) in packets {
        p.on_datagram(&b, ts);
        now = ts;
    }
    let (packets, t2) = lap(2, &TRACK, t1, now);
    for (ts, b) in packets {
        p.on_datagram(&b, ts);
        now = ts;
    }
    for k in 0..5u32 {
        now += 20;
        p.on_datagram(&lap_data(3, metros / 4.0 * k as f32, k * 100, t2 + 3), now);
    }
    assert_eq!(voltas_lidas(&mut p), vec![1], "a volta 2 está à espera");
    (p, now, t1, t2)
}

fn voltas_lidas(p: &mut Pipeline) -> Vec<u8> {
    p.take_closed_laps().iter().map(|c| c.lap.number).collect()
}

#[test]
fn a_lap_still_leaves_when_the_car_stops_right_after_the_line() {
    let (mut p, t0, _, t2) = duas_voltas_e_o_inicio_da_terceira(300.0);
    // Parado aos 300 m (ou na garagem), com o jogo a enviar.
    let mut saiu_aos = None;
    for ms in (0..60_000u64).step_by(100) {
        p.on_datagram(&lap_data(3, 300.0, 400 + ms as u32, t2 + 3), t0 + ms);
        if !voltas_lidas(&mut p).is_empty() {
            saiu_aos = Some(ms);
            break;
        }
    }
    let ms = saiu_aos.expect("a volta 2 tem de sair sem chegar aos 800 m");
    assert!((19_000..=21_000).contains(&ms), "saiu aos {ms} ms");
}

#[test]
fn a_flashback_after_a_lap_already_left_undoes_it_and_it_closes_again_once() {
    let (mut p, now, t1, t2) = duas_voltas_e_o_inicio_da_terceira(40.0);
    // O jogo pára de enviar (menu do flashback): a app faz sair a volta 2.
    p.flush_closed_laps();
    assert_eq!(voltas_lidas(&mut p), vec![2]);
    assert!(p.take_undone_laps().is_empty());
    // Afinal era um flashback, para os 3900 m da volta 2.
    let (redo, _) = lap(2, &TRACK, t1, 0);
    let base = now + 15_000;
    let mut fim = base;
    for (ts, b) in redo {
        if dist_of(&b).is_none_or(|d| d < 3900.0) {
            continue;
        }
        fim = base + ts;
        p.on_datagram(&b, fim);
        // A ordem é avisada logo, antes de a volta fechar outra vez.
        if ts > 0 && dist_of(&b).is_some_and(|d| d < 3950.0) {
            assert!(voltas_lidas(&mut p).is_empty());
        }
    }
    assert_eq!(p.take_undone_laps(), vec![(p.generation(), 2)]);
    assert!(p.take_undone_laps().is_empty(), "uma só vez");
    for k in 1..400u64 {
        p.on_datagram(
            &lap_data(3, k as f32 * 5.0, k as u32 * 60, t2 + 7),
            fim + 20 * k,
        );
    }
    let out = p.take_closed_laps();
    assert_eq!(out.len(), 1, "nem se perde nem vai a dobrar");
    assert_eq!(out[0].lap.number, 2);
    assert_eq!(out[0].lap.time_ms, t2 + 7, "é a versão depois do flashback");
    assert!(p.take_undone_laps().is_empty());
}

/// Flashback para os 3900 m da volta `n`, que acaba outra vez a partir daí (anulada, se
/// `anulada_agora`) e passa a meta. Devolve a hora do último pacote e o tempo dela.
fn refaz_o_fim(
    p: &mut Pipeline,
    n: u8,
    curvas: &Corners,
    anulada_agora: bool,
    now: u64,
    last: u32,
) -> (u64, u32) {
    let (packets, t) = lap(n, curvas, last, now);
    let mut fim = now;
    for (ts, b) in packets {
        if dist_of(&b).is_some_and(|d| d >= 3900.0) {
            p.on_datagram(&if anulada_agora { anulada(b) } else { b }, ts);
            fim = ts;
        }
    }
    p.on_datagram(&lap_data(n + 1, 0.0, 0, t), fim + 20);
    (fim + 20, t)
}

#[test]
fn late_corners_are_never_measured_against_a_lap_a_flashback_erased() {
    let mut lenta = TRACK;
    lenta[0].1 = 75.0;
    let mut mais_lenta = TRACK;
    mais_lenta[0].1 = 60.0;
    let mut p = Pipeline::new(LiveHub::new(), DriverPrefs::default(), 25);
    p.on_datagram(&session(0, 30), 0);
    // A volta 1 é anulada (sai sem medidas); a 2 passa a referência.
    let (now, last) = conduz(&mut p, 1, &[(lenta, Some(700.0)), (TRACK, None)], 0, 0);
    // Jogo parado mais do que a app espera: a volta 2 sai. A volta 1 mede-se com ela, mas
    // ainda não segue: a cloud não deixa mudar medidas já enviadas.
    p.flush_closed_laps();
    assert_eq!(voltas_lidas(&mut p), vec![1, 2]);
    assert!(p.take_late_corners().is_empty());
    // Era o ecrã de um flashback: a volta 2 acaba outra vez, agora anulada.
    let (now, last) = refaz_o_fim(&mut p, 2, &TRACK, true, now + 15_000, last);
    assert_eq!(p.take_undone_laps(), vec![(p.generation(), 2)]);
    p.flush_closed_laps();
    assert_eq!(voltas_lidas(&mut p), vec![2]);
    assert!(p.take_late_corners().is_empty(), "já não há referência");
    // A volta 3 conta: as duas medem-se com ela, uma só vez, quando a 4 fecha.
    conduz(&mut p, 3, &[(mais_lenta, None), (TRACK, None)], now, last);
    let tarde = p.take_late_corners();
    assert_eq!(tarde.len(), 1);
    let medidas = &tarde[0].1;
    let mut n: Vec<u8> = medidas.iter().map(|m| m.0).collect();
    n.sort_unstable();
    assert_eq!(n, vec![1, 2]);
    // Com a volta 2 apagada, a volta 1 perdia tempo na curva 1; com a 3 (a boa) ganha-o.
    for (n, c) in medidas {
        assert!(c[0].delta_ms.is_some_and(|d| d < -50), "volta {n}: {c:?}");
    }
    p.finish_corner_metrics();
    assert!(p.take_late_corners().is_empty());
}

#[test]
fn a_flashback_in_the_rain_does_not_lose_the_dry_reference_that_is_left() {
    let mut lenta = TRACK;
    lenta[0].1 = 75.0;
    let mut p = Pipeline::new(LiveHub::new(), DriverPrefs::default(), 25);
    p.on_datagram(&session(0, 30), 0);
    // Seco: a volta 2 é a melhor. Começa a chover na 3, e o piloto volta atrás para a 2, que
    // acaba à chuva.
    let (now, last) = conduz(&mut p, 1, &[(lenta, None), (TRACK, None)], 0, 0);
    p.on_datagram(&session(4, 22), now + 10);
    let (now, last) = refaz_o_fim(&mut p, 2, &TRACK, false, now + 20, last);
    assert_eq!(p.condition(), Condition::HeavyRain);
    // Volta o seco: a volta 1 continua a existir e é com ela que a 3 se compara.
    p.on_datagram(&session(0, 30), now + 10);
    assert_eq!(p.condition(), Condition::Dry);
    assert!(p.snapshot().target_ms.is_some(), "a volta 1 é o alvo");
    let mut rapida = TRACK;
    rapida[0].1 = 95.0;
    conduz(&mut p, 3, &[(rapida, None)], now + 20, last);
    p.flush_closed_laps();
    let voltas = p.take_closed_laps();
    let v3 = voltas.last().expect("volta 3");
    assert_eq!((v3.lap.number, numeros(&v3.corners)), (3, vec![1, 2, 3]));
    let d1 = v3.corners[0].delta_ms;
    assert!(d1.is_some_and(|d| d < -50), "{d1:?}");
}

#[test]
fn a_lap_that_left_early_gets_its_corners_once_they_can_be_measured() {
    let mut lenta = TRACK;
    lenta[0].1 = 75.0;
    let mut p = Pipeline::new(LiveHub::new(), DriverPrefs::default(), 25);
    p.on_datagram(&session(0, 30), 0);
    // A volta 1 (anulada) sai com o jogo parado, sem medidas.
    let (now, last) = conduz(&mut p, 1, &[(lenta, Some(700.0))], 0, 0);
    p.flush_closed_laps();
    let voltas = p.take_closed_laps();
    assert_eq!(voltas.len(), 1);
    assert!(voltas[0].corners.is_empty());
    // O piloto continua. A 2 é a referência e leva as dela; as da 1 seguem à parte.
    let (now, last) = conduz(&mut p, 2, &[(TRACK, None)], now + 40_000, last);
    p.flush_closed_laps();
    let voltas = p.take_closed_laps();
    assert_eq!(numeros(&voltas[0].corners), vec![1, 2, 3]);
    conduz(&mut p, 3, &[(lenta, Some(700.0))], now, last);
    let tarde = p.take_late_corners();
    assert_eq!(tarde.len(), 1);
    assert_eq!(tarde[0].0, p.generation());
    assert_eq!(tarde[0].1.len(), 1, "só a volta 1");
    let (n, c) = &tarde[0].1[0];
    assert_eq!(*n, 1);
    assert!(c[0].delta_ms.is_some_and(|d| d > 50), "{c:?}");
}

#[test]
fn a_session_closed_after_a_long_stop_is_measured_and_can_still_go_on() {
    let mut p = Pipeline::new(LiveHub::new(), DriverPrefs::default(), 25);
    p.on_datagram(&session(0, 30), 0);
    let (now, last) = conduz(&mut p, 1, &[(TRACK, Some(700.0))], 0, 0);
    // Jogo parado há muito: a sessão conta como acabada e a volta diz onde são as curvas.
    p.flush_closed_laps();
    p.finish_corner_metrics();
    assert_eq!(voltas_lidas(&mut p), vec![1]);
    let tarde = p.take_late_corners();
    assert_eq!(numeros(&tarde[0].1[0].1), vec![1, 2, 3]);
    assert!(tarde[0].1[0].1.iter().all(|m| m.delta_ms.is_none()));
    // Afinal o piloto voltou: as voltas novas medem-se, com os mesmos números; a 1 não se
    // mede outra vez.
    conduz(
        &mut p,
        2,
        &[(TRACK, None), (TRACK, None)],
        now + 2_000_000,
        last,
    );
    p.flush_closed_laps();
    let voltas = p.take_closed_laps();
    assert_eq!(voltas.len(), 2);
    for v in &voltas {
        assert_eq!(numeros(&v.corners), vec![1, 2, 3]);
        assert_eq!(v.generation, tarde[0].0, "a mesma sessão");
    }
    assert!(voltas[1].corners.iter().all(|m| m.delta_ms.is_some()));
    p.finish_corner_metrics();
    assert!(p.take_late_corners().is_empty());
}

#[test]
fn late_corners_of_a_lap_erased_before_they_are_read_go_away_with_it() {
    let mut p = Pipeline::new(LiveHub::new(), DriverPrefs::default(), 25);
    p.on_datagram(&session(0, 30), 0);
    let laps = [(TRACK, Some(700.0)), (TRACK, Some(700.0))];
    let (now, last) = conduz(&mut p, 1, &laps, 0, 0);
    p.flush_closed_laps();
    p.finish_corner_metrics();
    assert_eq!(voltas_lidas(&mut p), vec![1, 2]);
    refaz_o_fim(&mut p, 2, &TRACK, true, now + 15_000, last);
    assert_eq!(p.take_undone_laps(), vec![(p.generation(), 2)]);
    let tarde = p.take_late_corners();
    assert_eq!(tarde.len(), 1);
    assert_eq!(tarde[0].1.iter().map(|m| m.0).collect::<Vec<_>>(), vec![1]);
}

#[test]
fn only_a_real_flashback_undoes_a_lap_that_already_left() {
    // Flashback dentro da volta em curso: a volta 2 aconteceu mesmo.
    let (mut p, now, _, t2) = duas_voltas_e_o_inicio_da_terceira(400.0);
    p.flush_closed_laps();
    assert_eq!(voltas_lidas(&mut p), vec![2]);
    p.on_datagram(&lap_data(3, 100.0, 50, t2 + 3), now + 15_000);
    assert!(p.take_undone_laps().is_empty());
    // Recomeçar (início da volta, relógio a zero): nunca apaga o que já foi guardado.
    let (mut p, now, t1, _) = duas_voltas_e_o_inicio_da_terceira(40.0);
    p.flush_closed_laps();
    assert_eq!(voltas_lidas(&mut p), vec![2]);
    p.on_datagram(&lap_data(2, 5.0, 0, t1), now + 15_000);
    assert!(p.take_undone_laps().is_empty());
    let (mut p, now, t1, _) = duas_voltas_e_o_inicio_da_terceira(40.0);
    p.flush_closed_laps();
    p.on_datagram(&lap_data(2, 3900.0, 0, t1), now + 15_000);
    assert!(p.take_undone_laps().is_empty(), "o relógio não condiz");
    // Volta lida pela app só depois do flashback: sai daqui, sem nada por desfazer.
    let (mut p, now, t1, _) = duas_voltas_e_o_inicio_da_terceira(40.0);
    p.flush_closed_laps();
    p.on_datagram(&lap_data(2, 3900.0, 60_000, t1), now + 15_000);
    assert!(p.take_closed_laps().is_empty() && p.take_undone_laps().is_empty());
}

#[test]
fn the_session_phase_says_when_it_is_really_over() {
    let mut p = Pipeline::new(LiveHub::new(), DriverPrefs::default(), 25);
    p.on_datagram(&session_of_type(18), 0);
    assert_eq!(p.session_phase(), SessionPhase::Open);
    p.on_datagram(&session_of_type(15), 1);
    assert_eq!(p.session_phase(), SessionPhase::RaceUnfinished);
    p.on_datagram(&lights(b"SEND"), 2);
    assert_eq!(p.session_phase(), SessionPhase::Over);
    // Sessão nova: volta ao princípio.
    p.on_datagram(&with_uid(session_of_type(18), 99), 3);
    assert_eq!(p.session_phase(), SessionPhase::Open);
}

#[test]
fn session_summary_comes_once_and_again_only_with_new_laps() {
    let (mut p, _) = run(&[TRACK, TRACK, TRACK]);
    let r = p.session_summary(false);
    assert!(!r.is_empty());
    assert!(r[0].starts_with("Resumo até agora: "), "{r:?}");
    assert!(
        r.iter().any(|l| l.starts_with("A tua melhor volta")),
        "{r:?}"
    );
    assert!(p.session_summary(false).is_empty(), "não se repete");
    // Fica na transcrição.
    assert!(
        p.transcript()
            .iter()
            .any(|t| t.starts_with("Resumo até agora"))
    );
}

#[test]
fn the_summary_follows_the_voice_language() {
    let (mut p, _) = run(&[TRACK, TRACK, TRACK]);
    p.set_language(
        drivingai_engineer::Lingua::EnGb,
        std::sync::Arc::new(|_: &str| None),
    );
    let r = p.session_summary(false);
    assert!(r[0].starts_with("Summary so far: 3 laps"), "{r:?}");
    assert!(
        r.iter().any(|l| l.starts_with("Your best lap was lap ")),
        "{r:?}"
    );
    // Na transcrição fica o que se disse (em inglês).
    assert!(
        p.transcript()
            .iter()
            .any(|t| t.starts_with("Summary so far"))
    );
}

#[test]
fn the_game_ending_the_session_gives_the_final_summary_once() {
    let (mut p, _) = run(&[TRACK, TRACK, TRACK]);
    let mut send = header(3);
    send.extend(b"SEND");
    send.resize(45, 0);
    p.on_datagram(&send, 999_000);
    let r = p.take_end_summary();
    assert!(r[0].starts_with("Sessão terminada: "), "{r:?}");
    assert!(p.take_end_summary().is_empty());
    // Já dito: o "resumo até agora" (jogo parado) não se repete.
    assert!(p.session_summary(false).is_empty());
}

/// Pacote de sessão com o estado do Safety Car e uma previsão (sessão do tipo 0).
fn session_with(weather: u8, safety_car: u8, forecast: &[(u8, u8)]) -> Vec<u8> {
    let mut b = session(weather, 30);
    // Depois das 21 zonas de comissários (5 bytes cada, a partir do byte 48).
    b[153] = safety_car;
    b[155] = forecast.len() as u8;
    for (i, &(min, w)) in forecast.iter().enumerate() {
        let o = 156 + i * 8;
        b[o] = 0; // m_sessionType igual ao da sessão (b[35] = 0)
        b[o + 1] = min;
        b[o + 2] = w;
    }
    b
}

#[test]
fn safety_car_and_rain_are_announced_once() {
    let mut p = Pipeline::new(LiveHub::new(), DriverPrefs::default(), 25);
    let mut said = Vec::new();
    let mut ouvir = |p: &mut Pipeline, b: Vec<u8>, t: u64| {
        for dec in p.on_datagram(&b, t) {
            let (Decision::Say(m) | Decision::Interrupt(m)) = dec;
            said.push(m.text);
            // A voz diz a frase em meio segundo (como a app avisa o pipeline).
            p.set_speech_duration(t, Duration::from_millis(500));
        }
    };
    ouvir(&mut p, session_with(1, 0, &[(5, 1)]), 0);
    ouvir(&mut p, session_with(1, 1, &[(5, 1)]), 1_000);
    ouvir(&mut p, session_with(1, 1, &[(5, 1)]), 2_000);
    ouvir(&mut p, session_with(1, 0, &[(10, 3)]), 60_000);
    ouvir(&mut p, session_with(1, 0, &[(10, 3)]), 61_000);
    ouvir(&mut p, session_with(1, 0, &[(10, 3)]), 75_000);
    assert_eq!(
        said,
        [
            "Safety Car.",
            "Bandeira verde.",
            "Chuva dentro de 10 minutos."
        ],
        "cada mudança uma vez"
    );
}

#[test]
fn the_live_screen_shows_the_radio_and_the_team_in_the_voice_language() {
    let mut p = Pipeline::new(LiveHub::new(), DriverPrefs::default(), 25);
    // Voz ES: só o "Safety Car." tem texto (pedaço gravado) nesta língua.
    p.set_language(
        drivingai_engineer::Lingua::EsEs,
        std::sync::Arc::new(|m: &str| {
            (m == "Safety Car.").then(|| "Coche de seguridad.".to_string())
        }),
    );
    p.on_datagram(&session_with(1, 0, &[(5, 1)]), 0);
    assert_eq!(
        p.na_lingua("Safety Car.").as_deref(),
        Some("Coche de seguridad.")
    );
    p.on_datagram(&session_with(1, 1, &[(10, 3)]), 1_000);
    assert_eq!(
        p.snapshot().radio,
        "Coche de seguridad.",
        "o rádio na língua da voz"
    );
    let team = p.snapshot().team;
    let linha = |id: &str| team.iter().find(|t| t.id == id).cloned().unwrap();
    assert_eq!(linha("spotter").text, "Coche de seguridad.");
    // A chuva não tem texto em ES: não vai em português (nem no JSON).
    assert_eq!(linha("meteorologia").text, "");
    // O rádio continua com a última frase dita (a chuva não foi dita em ES).
    assert_eq!(p.snapshot().radio, "Coche de seguridad.");
    let j = p.snapshot().to_json();
    assert!(
        j.contains("[\"spotter\",\"a\",\"Coche de seguridad.\",1]"),
        "{j}"
    );
    assert!(!j.contains("Chuva"), "{j}");
}

#[test]
fn the_team_panel_says_who_observed_what() {
    let mut p = Pipeline::new(LiveHub::new(), DriverPrefs::default(), 25);
    assert!(p.snapshot().team.iter().all(|t| t.status == "i"));
    p.on_datagram(&session_with(1, 0, &[(5, 1)]), 0);
    p.on_datagram(&session_with(1, 1, &[(10, 3)]), 1_000);
    let team = p.snapshot().team;
    assert_eq!(team.len(), 9);
    let linha = |id: &str| team.iter().find(|t| t.id == id).cloned().unwrap();
    // O Safety Car é do spotter (dito já, crítico); a chuva é da meteorologia (à espera).
    let spot = linha("spotter");
    assert_eq!(
        (spot.status, spot.text.as_str(), spot.said),
        ("a", "Safety Car.", true)
    );
    let met = linha("meteorologia");
    assert_eq!(met.text, "Chuva dentro de 10 minutos.");
    assert_eq!(met.status, "a");
    assert!(!met.said);
    assert_eq!(linha("pneus").status, "i");
    // O mesmo painel no JSON do ecrã ao vivo.
    assert!(
        p.snapshot()
            .to_json()
            .contains("[\"spotter\",\"a\",\"Safety Car.\",1]")
    );
}

#[test]
fn licence_counts_after_the_last_closed_lap_still_reach_the_final_summary() {
    let (mut p, _) = run(&[TRACK, TRACK, TRACK]);
    let laps = p.take_closed_laps();
    assert!(!laps.is_empty());
    assert_eq!(laps[0].licenca.contactos, 0);
    let geracao = laps[0].generation;
    // Batida depois da última volta emitida (o piloto é o carro 0): conta no resumo final.
    let mut coll = header(3);
    coll.extend(b"COLL");
    coll.extend([0u8, 5, 2]);
    coll.resize(45, 0);
    p.on_datagram(&coll, 998_000);
    assert!(p.take_licence_summaries().is_empty(), "só no fim da sessão");
    let mut send = header(3);
    send.extend(b"SEND");
    send.resize(45, 0);
    p.on_datagram(&send, 999_000);
    // A volta à espera sai primeiro, já com o toque.
    let ultima = p.take_closed_laps();
    assert!(ultima.iter().all(|c| c.licenca.contactos == 1));
    let fim = p.take_licence_summaries();
    assert_eq!(fim.len(), 1);
    assert_eq!(fim[0].0, geracao);
    assert_eq!(fim[0].1.contactos, 1);
    // Fechar a app depois: o mesmo resumo (não acumula cópias).
    p.flush_closed_laps();
    let de_novo = p.take_licence_summaries();
    assert_eq!(de_novo.len(), 1);
    assert_eq!(de_novo[0].1.contactos, 1);
}

/// Corrida de `laps` voltas com janela de paragem (`ideal`, `latest`).
fn race_session(laps: u8, ideal: u8, latest: u8) -> Vec<u8> {
    let mut b = session_of_type(15);
    b[32] = laps;
    // Depois das 64 amostras da previsão (156 + 64 × 8): precisão, IA, 3 ids de 4 bytes.
    b[682] = ideal;
    b[683] = latest;
    b
}

/// Na grelha: volta 1, antes da linha, parado (ou a `kmh`), com o estado e os danos do
/// carro sem composto conhecido nem combustível (o plano não fala de pneus nem combustível).
fn on_grid(p: &mut Pipeline, kmh: f32, now: u64) {
    on_grid_with(p, kmh, now, &car_status(0, 0, 0.0, 0.0), 0.0);
}

fn on_grid_with(p: &mut Pipeline, kmh: f32, now: u64, status: &[u8], wear: f32) {
    p.on_datagram(&lap_data(1, -50.0, 0, 0), now);
    p.on_datagram(status, now);
    p.on_datagram(&car_damage(wear), now);
    p.on_datagram(&telemetry(kmh, 0.0, 0.0, 1, 0.0), now);
}

fn lights(code: &[u8; 4]) -> Vec<u8> {
    let mut b = header(3);
    b.extend(code);
    b.push(2);
    b.resize(45, 0);
    b
}

#[test]
fn race_plan_is_said_once_on_the_grid_before_the_lights() {
    let mut p = Pipeline::new(LiveHub::new(), DriverPrefs::default(), 25);
    // Só a sessão (a app abriu agora): sem telemetria não se sabe se está parado.
    p.on_datagram(&race_session(28, 12, 16), 0);
    assert!(p.take_briefing().is_empty(), "sem telemetria, nada");
    on_grid(&mut p, 0.0, 100);
    p.on_datagram(&race_session(28, 12, 16), 200);
    let plano = p.take_briefing();
    assert_eq!(plano.len(), 1);
    assert!(
        plano[0]
            .starts_with("Plano de corrida: 28 voltas. Janela de paragem: o ideal é na volta 12"),
        "{plano:?}"
    );
    p.on_datagram(&race_session(28, 12, 16), 700);
    assert!(p.take_briefing().is_empty(), "uma vez por sessão");

    // Os semáforos já começaram: não se diz.
    let mut p = Pipeline::new(LiveHub::new(), DriverPrefs::default(), 25);
    on_grid(&mut p, 0.0, 0);
    p.on_datagram(&lights(b"STLG"), 50);
    p.on_datagram(&race_session(28, 12, 16), 100);
    assert!(p.take_briefing().is_empty());

    // A andar, ou já na volta 2 (a app abriu a meio da corrida): não se diz.
    for (kmh, volta) in [(80.0, 1u8), (0.0, 2)] {
        let mut p = Pipeline::new(LiveHub::new(), DriverPrefs::default(), 25);
        p.on_datagram(&lap_data(volta, 100.0, 0, 0), 0);
        p.on_datagram(&telemetry(kmh, 0.0, 0.0, 1, 0.0), 0);
        p.on_datagram(&race_session(28, 12, 16), 100);
        assert!(p.take_briefing().is_empty(), "{kmh} km/h, volta {volta}");
    }

    // Treino: não há plano de corrida.
    let mut p = Pipeline::new(LiveHub::new(), DriverPrefs::default(), 25);
    on_grid(&mut p, 0.0, 0);
    p.on_datagram(&session_of_type(1), 100);
    assert!(p.take_briefing().is_empty());
}

#[test]
fn the_race_plan_is_cut_when_the_start_begins() {
    for corte in ["luzes", "a andar"] {
        let mut p = Pipeline::new(LiveHub::new(), DriverPrefs::default(), 25);
        on_grid(&mut p, 0.0, 0);
        p.on_datagram(&race_session(28, 12, 16), 100);
        assert_eq!(p.take_briefing().len(), 1);
        // A app diz-o (20 s de voz).
        p.set_conversation_duration(100, std::time::Duration::from_secs(20));
        assert!(!p.take_cut_conversation());
        if corte == "luzes" {
            p.on_datagram(&lights(b"LGOT"), 5_000);
        } else {
            p.on_datagram(&telemetry(30.0, 0.5, 0.0, 1, 0.0), 5_000);
        }
        assert!(p.take_cut_conversation(), "{corte}");
        assert!(!p.take_cut_conversation(), "uma vez");
    }
    // Já acabou de falar: nada a cortar.
    let mut p = Pipeline::new(LiveHub::new(), DriverPrefs::default(), 25);
    on_grid(&mut p, 0.0, 0);
    p.on_datagram(&race_session(28, 12, 16), 100);
    p.take_briefing();
    p.set_conversation_duration(100, std::time::Duration::from_secs(2));
    p.on_datagram(&lights(b"STLG"), 30_000);
    assert!(!p.take_cut_conversation());
}

/// Pacote Car Setups (1233 bytes) com a asa da frente `asa` no carro do piloto (o 0).
fn car_setups(asa: u8) -> Vec<u8> {
    let mut b = header(5);
    for i in 0..24 {
        let a = if i == 0 { asa } else { 0 };
        b.extend([a, 20, 60, 55]);
        for x in [-3.5f32, -2.0, 0.05, 0.2] {
            b.extend(x.to_le_bytes());
        }
        b.extend([21, 10, 15, 8, 30, 60, 95, if i == 0 { 56 } else { 0 }, 80]);
        for x in [22.5f32, 22.5, 25.0, 25.0] {
            b.extend(x.to_le_bytes());
        }
        b.push(0);
        b.extend(10f32.to_le_bytes());
    }
    b.extend(0f32.to_le_bytes());
    assert_eq!(b.len(), 1233);
    b
}

#[test]
fn closed_laps_carry_the_car_setup() {
    let mut p = Pipeline::new(LiveHub::new(), DriverPrefs::default(), 25);
    let mut now = 0u64;
    p.on_datagram(&session(0, 30), now);
    p.on_datagram(&car_setups(31), now);
    // Um pacote sem setup (tudo a zeros) não apaga o último setup bom.
    p.on_datagram(
        &car_setups(0)
            .iter()
            .enumerate()
            .map(|(i, &b)| if i >= 29 { 0 } else { b })
            .collect::<Vec<u8>>(),
        now,
    );
    let mut t = 0;
    for n in 1..=2 {
        let (packets, t1) = lap(n, &TRACK, t, now);
        for (ts, b) in packets {
            p.on_datagram(&b, ts);
            now = ts;
        }
        t = t1;
    }
    p.flush_closed_laps();
    let laps = p.take_closed_laps();
    assert!(!laps.is_empty());
    let s = laps[0].setup.expect("setup da volta");
    assert_eq!((s.front_wing, s.brake_bias), (31, 56));
}

#[test]
fn regular_laps_near_the_best_mean_the_driver_is_in_rhythm() {
    let (p, _) = run(&[TRACK, TRACK, TRACK, TRACK, TRACK, TRACK]);
    assert!(p.in_rhythm(), "voltas iguais à referência: em ritmo");
    let (p, _) = run(&[TRACK, TRACK]);
    assert!(!p.in_rhythm(), "poucas voltas");
}

/// O que o rádio diz com estes pacotes (texto das mensagens), a partir de `t0`.
fn said_with(p: &mut Pipeline, packets: &[Vec<u8>], t0: u64) -> Vec<String> {
    let mut out = Vec::new();
    for (k, b) in packets.iter().enumerate() {
        for d in p.on_datagram(b, t0 + k as u64 * 500) {
            let (Decision::Say(m) | Decision::Interrupt(m)) = d;
            out.push(m.text.clone());
        }
    }
    out
}

#[test]
fn race_plan_is_followed_on_track_after_the_start() {
    let mut p = Pipeline::new(LiveHub::new(), DriverPrefs::default(), 25);
    on_grid(&mut p, 0.0, 0);
    p.on_datagram(&lights(b"LGOT"), 50);
    // Volta 12 (a ideal), numa reta: "janela aberta", uma vez. (Só em modo de qualificação: com as regras de
    // corrida, em vez dela ouve-se a ordem de parar, ver `tests/boxes.rs`.)
    p.set_driving_mode(Some(DrivingMode::Qualifying));
    let v12 = [
        lap_data(12, 100.0, 0, 0),
        race_session(28, 12, 16),
        race_session(28, 12, 16),
    ];
    let said = said_with(&mut p, &v12, 1_000);
    assert_eq!(said, ["Janela de paragem aberta."], "{said:?}");
    assert!(said_with(&mut p, &v12, 10_000).is_empty(), "uma vez");
    // Volta 16 (a última) sem ter parado: "para nesta volta".
    let v16 = [lap_data(16, 100.0, 0, 0), race_session(28, 12, 16)];
    assert_eq!(
        said_with(&mut p, &v16, 20_000),
        ["Última volta da janela: para nesta volta."]
    );
    // A frase é gravada nas 4 línguas.
    assert_eq!(
        drivingai_engineer::speech::pieces("Última volta da janela: para nesta volta."),
        Some(vec!["plan.pit_window_last".to_string()])
    );

    // Volta de formação (plano já dito na grelha, semáforos ainda por apagar): a chuva a
    // começar não manda parar.
    let mut p = Pipeline::new(LiveHub::new(), DriverPrefs::default(), 25);
    on_grid(&mut p, 0.0, 0);
    p.on_datagram(&race_session(28, 12, 16), 100);
    assert_eq!(p.take_briefing().len(), 1, "plano dito na grelha");
    let mut chuva = race_session(28, 12, 16);
    chuva[29] = 3;
    let mut pacotes = vec![
        lap_data(1, 100.0, 0, 0),
        race_session(28, 12, 16),
        chuva.clone(),
    ];
    // 20 s numa reta, para haver tempo de dizer tudo o que estiver à espera.
    for _ in 0..40 {
        pacotes.push(lap_data(1, 100.0, 0, 0));
        pacotes.push(chuva.clone());
    }
    let said = said_with(&mut p, &pacotes, 1_000);
    assert!(said.iter().any(|t| t == "Começa a chover."), "{said:?}");
    assert!(said.iter().all(|t| !t.contains("intermédios")), "{said:?}");

    // Treino ou qualificação: nada.
    let mut p = Pipeline::new(LiveHub::new(), DriverPrefs::default(), 25);
    let mut treino = race_session(28, 12, 16);
    treino[35] = 1;
    assert!(said_with(&mut p, &[lap_data(12, 100.0, 0, 0), treino], 0).is_empty());
}

#[test]
fn closed_laps_say_which_game_and_track() {
    let (mut p, _) = run(&[TRACK, TRACK, TRACK]);
    p.flush_closed_laps();
    let closed = p.take_closed_laps();
    assert!(!closed.is_empty());
    for c in &closed {
        assert_eq!(c.game, Game::F1_25);
        assert_eq!(c.track_key, c.track_id.map(|t| format!("pista:{t}")));
        assert_eq!(c.car_key.as_deref(), Some("f1"));
    }
}

/// Uma sessão de `n` voltas com uma categoria de carro e um id de sessão.
fn drive_formula(p: &mut Pipeline, uid: u64, formula: u8, n: u8, t0: u64) -> u64 {
    let mut now = t0;
    let mut last = 0u32;
    p.on_datagram(&with_uid(with_formula(session(0, 30), formula), uid), now);
    for number in 1..=n {
        let (packets, t) = lap(number, &TRACK, last, now);
        for (ts, b) in packets {
            p.on_datagram(&with_uid(b, uid), ts);
            now = ts;
        }
        last = t + u32::from(number);
    }
    p.on_datagram(&with_uid(lap_data(n + 1, 0.0, 0, last), uid), now + 20);
    now + 40
}

#[test]
fn f2_and_f1_laps_never_share_the_car() {
    // O teste real de 24/12: uma sessão com F2 e a seguir uma com F1, na mesma pista.
    let mut p = Pipeline::new(LiveHub::new(), DriverPrefs::default(), 25);
    let t = drive_formula(&mut p, 42, 2, 3, 0);
    assert_eq!(p.car_key().as_deref(), Some("f2"));
    let t = drive_formula(&mut p, 43, 13, 3, t);
    // O carro de 2025 e uma categoria sem nome nosso: cada um com a sua chave.
    let t = drive_formula(&mut p, 44, 0, 2, t);
    drive_formula(&mut p, 45, 8, 2, t);
    p.flush_closed_laps();
    let mut por_carro: Vec<(u32, String, u16)> = p
        .take_closed_laps()
        .iter()
        .map(|c| {
            let f = c.formula.expect("categoria");
            (c.generation, c.car_key.clone().unwrap(), f.rules_year())
        })
        .collect();
    por_carro.dedup();
    assert_eq!(
        por_carro
            .iter()
            .map(|(_, c, a)| (c.as_str(), *a))
            .collect::<Vec<_>>(),
        [
            ("f2", 2026),
            ("f1", 2026),
            ("f1-2025", 2025),
            ("formula-8", 2026)
        ]
    );
    let geracoes: std::collections::HashSet<u32> = por_carro.iter().map(|x| x.0).collect();
    assert_eq!(geracoes.len(), 4, "uma sessão por carro");
}

#[test]
fn another_category_starts_a_new_session_without_the_old_reference() {
    // A categoria muda sem mudar o id da sessão: a volta da F2 sai com "f2" e a referência
    // das curvas, a melhor volta e a volta-alvo recomeçam.
    let mut p = Pipeline::new(LiveHub::new(), DriverPrefs::default(), 25);
    let t = drive_formula(&mut p, 42, 2, 3, 0);
    let (g, _) = p.track_now().expect("pista");
    assert!(p.coach.reference().is_some());
    p.on_datagram(&with_formula(session(0, 30), 13), t);
    assert_ne!(p.generation, g);
    assert!(
        p.coach.reference().is_none(),
        "a volta da F2 não serve ao F1"
    );
    assert!(p.tracker.laps().best_lap().is_none());
    p.set_target(g, p.condition(), Some(100_000));
    assert!(p.alvo.is_none(), "a volta-alvo pedida para a F2 não entra");
    let fechadas = p.take_closed_laps();
    assert_eq!(fechadas.len(), 3);
    assert!(fechadas.iter().all(|c| c.car_key.as_deref() == Some("f2")));
}

#[test]
fn the_car_is_unknown_until_the_game_says_it() {
    let mut p = Pipeline::new(LiveHub::new(), DriverPrefs::default(), 25);
    p.on_datagram(&lap_data(1, 100.0, 1_000, 0), 0);
    assert_eq!(p.car_key(), None, "nunca «f1» à sorte");
    assert_eq!(p.take_category(), None);
    p.on_datagram(&with_formula(session(0, 30), 2), 10);
    assert_eq!(p.car_key().as_deref(), Some("f2"));
    // Para o registo da app: uma vez por sessão.
    assert_eq!(p.take_category(), Some((Formula::F2, 0)));
    p.on_datagram(&with_formula(session(0, 30), 2), 20);
    assert_eq!(p.take_category(), None);
    // Outra sessão: o carro volta a ser desconhecido até ao pacote de sessão dela.
    p.on_datagram(&with_uid(lap_data(1, 100.0, 1_000, 0), 43), 30);
    assert_eq!(p.car_key(), None);
    p.on_datagram(&with_uid(session(0, 30), 43), 40);
    p.on_datagram(&with_uid(session(0, 30), 43), 50);
    assert_eq!(p.take_category(), Some((Formula::F1_2026, 0)));
}

#[test]
fn other_games_use_the_ids_of_the_source() {
    let mut p = Pipeline::new(LiveHub::new(), DriverPrefs::default(), 25);
    p.set_source(Source {
        game: Game::IRacing,
        track: Some("pista:524".into()),
        car: Some("carro:132".into()),
    });
    // Os mesmos pacotes, já lidos (como o crate do iRacing os entrega).
    let mut t = 0;
    for lap in 1..=3u8 {
        for step in 0..=400 {
            let d = LEN * step as f32 / 400.0;
            let ms = (step * 200) as u32;
            let last = if lap > 1 { 80_000 } else { 0 };
            for bytes in [
                session(0, 25),
                telemetry(200.0, 1.0, 0.0, 6, 0.0),
                lap_data(lap, d, ms, last),
            ] {
                let packet = drivingai_telemetry_f1::parse(&bytes).unwrap();
                p.on_packet(&packet, t);
            }
            t += 200;
        }
    }
    p.flush_closed_laps();
    let closed = p.take_closed_laps();
    assert!(!closed.is_empty());
    for c in &closed {
        assert_eq!(c.game, Game::IRacing);
        assert_eq!(
            c.track_id, None,
            "o id de pista do F1 não vale para o iRacing"
        );
        assert_eq!(c.track_key.as_deref(), Some("pista:524"));
        assert_eq!(c.car_key.as_deref(), Some("carro:132"));
    }
    assert_eq!(p.track_now(), None, "desafios por pista: só no F1 25");
    // A licença conta também no iRacing (os incidentes chegam como eventos do F1, traduzidos
    // pelo crate do iRacing; aqui não houve nenhum).
    let fim = p.take_licence_summaries();
    let (_, r) = fim.last().expect("resumo da licença também no iRacing");
    assert_eq!((r.contactos, r.saidas_pista, r.penalizacoes), (0, 0, 0));
    assert_eq!(Game::IRacing.id(), "iracing");
    assert_eq!(
        Game::Acc.id(),
        "acc",
        "o mesmo id que a base de dados aceita"
    );
    assert_eq!(
        Game::Lmu.id(),
        "lmu",
        "o mesmo id que a base de dados aceita"
    );
}

/// Como [`run`], com a volta de um colega como referência do duelo (passo 3.12).
fn run_with_mate(laps: &[Corners], mate: Option<drivingai_core::Lap>) -> Vec<String> {
    let mut p = Pipeline::new(LiveHub::new(), DriverPrefs::default(), 25);
    let mut said = Vec::new();
    let mut now = 0u64;
    let mut last = 0u32;
    p.on_datagram(&session(0, 30), now);
    let mut set = false;
    for (i, c) in laps.iter().enumerate() {
        let (packets, t) = lap(i as u8 + 1, c, last, now);
        for (ts, b) in packets {
            for dec in p.on_datagram(&b, ts) {
                let (Decision::Say(m) | Decision::Interrupt(m)) = dec;
                said.push(m.text);
            }
            if !set && let Some((g, _)) = p.track_now() {
                p.set_duel_reference(g, p.condition(), mate.clone());
                assert!(mate.is_none() || p.has_duel_reference(g, p.condition()));
                set = true;
            }
            now = ts;
        }
        last = t + i as u32;
    }
    p.on_datagram(&lap_data(laps.len() as u8 + 1, 0.0, 0, last), now + 20);
    said
}

/// A volta (fechada) de um piloto que faz estas curvas.
fn closed_lap(c: Corners) -> drivingai_core::Lap {
    let (mut p, _) = run(&[c, c]);
    p.flush_closed_laps();
    p.take_closed_laps()
        .into_iter()
        .map(|l| l.lap)
        .find(|l| l.usable())
        .expect("volta do colega")
}

#[test]
fn the_duel_says_where_the_teammate_gains() {
    let mut quicker = TRACK;
    quicker[1].1 = 175.0; // o colega leva mais velocidade na curva 2
    let mate = closed_lap(quicker);
    let said = run_with_mate(&[TRACK, TRACK], Some(mate));
    let duel: Vec<_> = said
        .iter()
        .filter(|t| t.contains("o teu colega ganha-te"))
        .collect();
    assert_eq!(duel.len(), 1, "uma vez, não a cada volta: {said:?}");
    assert!(
        duel[0].starts_with("Curva 2: o teu colega ganha-te "),
        "{duel:?}"
    );
    assert!(
        drivingai_engineer::speech::pieces(duel[0]).is_some(),
        "só pedaços gravados"
    );
}

#[test]
fn no_duel_without_the_teammate_lap() {
    let said = run_with_mate(&[TRACK, TRACK], None);
    assert!(!said.iter().any(|t| t.contains("colega")), "{said:?}");
}
/// Pacotes de movimento e de voltas com o piloto (carro 0) a 50 m/s para +x e outro carro
/// (carro 1) em `(x, z)`, ativo e fora das boxes.
fn two_cars(x: f32, z: f32) -> (Packet, Packet) {
    let Ok(Packet::Motion(mut m)) = parse(&motion(0.0, 0.0)) else {
        panic!("movimento");
    };
    for c in m.cars.iter_mut().take(2) {
        c.world_velocity = [50.0, 0.0, 0.0];
        c.forward_dir = [1.0, 0.0, 0.0];
        c.right_dir = [0.0, 0.0, 1.0];
    }
    m.cars[1].world_position = [x, 0.0, z];
    let Ok(Packet::LapData(mut l)) = parse(&lap_data(1, 1000.0, 10_000, 0)) else {
        panic!("voltas");
    };
    for c in l.cars.iter_mut().take(2) {
        c.result_status = 2;
        c.pit_status = 0;
        c.driver_status = 4; // em pista
    }
    l.cars[1].lap_distance_m = 1000.0 + x;
    (Packet::Motion(m), Packet::LapData(l))
}

#[test]
fn the_spotter_calls_a_car_alongside_and_clear_through_the_whole_agent() {
    let mut p = Pipeline::new(LiveHub::new(), DriverPrefs::default(), 25);
    let mut said = Vec::new();
    let mut t = 0;
    // Uma luta de 4 s, e o carro fica para trás.
    for (x, z, until) in [(-30.0, 2.0, 500), (-1.0, 2.0, 4_500), (-40.0, 2.0, 5_500)] {
        let (m, l) = two_cars(x, z);
        while t <= until {
            for pk in [&l, &m] {
                for dec in p.on_packet(pk, t) {
                    let (Decision::Say(msg) | Decision::Interrupt(msg)) = dec;
                    said.push(msg.text);
                    p.set_speech_duration(t, Duration::from_millis(300));
                }
            }
            t += 20;
        }
    }
    assert_eq!(said, ["Carro do lado direito.", "Livre."], "{said:?}");
    let team = p.snapshot().team;
    let spot = team.iter().find(|l| l.id == "spotter").unwrap();
    assert_eq!(spot.text, "Livre.");
    // As frases do spotter são todas gravadas.
    for s in &said {
        assert!(drivingai_engineer::speech::pieces(s).is_some(), "{s}");
    }
}

#[test]
fn red_and_chequered_flags_are_called() {
    let mut p = Pipeline::new(LiveHub::new(), DriverPrefs::default(), 25);
    let mut said = Vec::new();
    for (code, t) in [(b"RDFL", 1_000), (b"CHQF", 10_000)] {
        let mut e = header(3);
        e.extend(code);
        e.resize(45, 0);
        for dec in p.on_datagram(&e, t) {
            let (Decision::Say(m) | Decision::Interrupt(m)) = dec;
            said.push(m.text);
            p.set_speech_duration(t, Duration::from_millis(500));
        }
    }
    assert_eq!(
        said,
        ["Bandeira vermelha, volta às boxes.", "Bandeira de xadrez."]
    );
}

/// O pacote das voltas do piloto com os contadores do diretor (avisos, segundos, passagens) e o
/// relógio da sessão.
fn com_contadores(volta: (u8, f32, u32), relogio_s: f32, (warn, pen, dt): (u8, u8, u8)) -> Packet {
    let Ok(Packet::LapData(mut l)) = parse(&lap_data(volta.0, volta.1, volta.2, 0)) else {
        panic!("voltas");
    };
    l.header.session_time = relogio_s;
    l.cars[0].corner_cutting_warnings = warn;
    l.cars[0].penalties_s = pen;
    l.cars[0].unserved_drive_through = dt;
    Packet::LapData(l)
}

/// O evento `PENA` do jogo, para o carro `carro`.
fn pena(tipo: u8, segundos: u8, carro: u8, relogio_s: f32) -> Packet {
    let Ok(Packet::LapData(l)) = parse(&lap_data(1, 500.0, 10_000, 0)) else {
        panic!("voltas");
    };
    let mut header = l.header;
    header.session_time = relogio_s;
    Packet::Event(drivingai_telemetry_f1::PacketEvent {
        header,
        event: Event::Penalty {
            penalty_type: tipo,
            infringement_type: 7,
            vehicle_idx: carro,
            other_vehicle_idx: 255,
            time: segundos,
            lap_num: 1,
            places_gained: 255,
        },
    })
}

/// Passa um pacote e devolve o que se disse (a voz acaba logo).
fn diz(p: &mut Pipeline, pacote: &Packet, t: u64) -> Vec<String> {
    let ditas = p.on_packet(pacote, t);
    if !ditas.is_empty() {
        p.set_speech_duration(t, Duration::from_millis(500));
    }
    ditas
        .into_iter()
        .map(|d| match d {
            Decision::Say(m) | Decision::Interrupt(m) => m.text,
        })
        .collect()
}

#[test]
fn blue_flag_and_safety_car_coming_in_are_called() {
    let mut p = Pipeline::new(LiveHub::new(), DriverPrefs::default(), 25);
    let mut said = Vec::new();
    let mut give = |p: &mut Pipeline, bytes: &[u8], t: u64| {
        for dec in p.on_datagram(bytes, t) {
            let (Decision::Say(m) | Decision::Interrupt(m)) = dec;
            said.push(m.text);
            p.set_speech_duration(t, Duration::from_millis(500));
        }
    };
    for (i, (kind, event)) in [(1u8, 0u8), (1, 1), (2, 1)].into_iter().enumerate() {
        let mut e = header(3);
        e.extend(b"SCAR");
        e.extend([kind, event]);
        e.resize(45, 0);
        give(&mut p, &e, 10_000 * i as u64);
    }
    // A bandeira do carro do piloto, no pacote do estado do carro.
    for (t, flag) in [(40_000, 0), (41_000, 2), (42_000, 2)] {
        let Ok(Packet::CarStatus(mut c)) = parse(&car_status_fuel(16, 1, 100.0, 0.0, 50.0)) else {
            panic!("estado do carro");
        };
        c.cars[0].vehicle_fia_flags = flag;
        for dec in p.on_packet(&Packet::CarStatus(c), t) {
            let (Decision::Say(m) | Decision::Interrupt(m)) = dec;
            said.push(m.text);
            p.set_speech_duration(t, Duration::from_millis(500));
        }
    }
    assert_eq!(
        said,
        [
            "Safety Car a recolher nesta volta.",
            "Virtual Safety Car a terminar.",
            "Bandeira azul, deixa passar."
        ]
    );
}

#[test]
fn the_steward_calls_track_limits_and_penalties() {
    let mut p = Pipeline::new(LiveHub::new(), DriverPrefs::default(), 25);
    let mut said = Vec::new();
    for (t, conta) in [
        (0u64, (0u8, 0u8, 0u8)),
        (1_000, (1, 0, 0)),
        (5_000, (1, 5, 1)),
        (15_000, (1, 5, 1)),
    ] {
        // Cada valor em dois pacotes seguidos, como no jogo.
        for t in [t, t + 16] {
            let l = com_contadores((1, 500.0, 10_000), t as f32 / 1_000.0, conta);
            said.extend(diz(&mut p, &l, t));
        }
    }
    assert_eq!(
        said,
        [
            "Primeiro aviso de limites de pista.",
            "Penalização de cinco segundos.",
            "Penalização de passagem pelas boxes."
        ],
        "duas penalizações no mesmo pacote: dizem-se as duas"
    );
    let team = p.snapshot().team;
    let d = team.iter().find(|l| l.id == "diretor").unwrap();
    assert_eq!(d.text, "Penalização de passagem pelas boxes.");
}

#[test]
fn the_penalty_event_and_its_counter_are_said_once_and_only_for_the_driver() {
    let mut p = Pipeline::new(LiveHub::new(), DriverPrefs::default(), 25);
    let mut said = Vec::new();
    let mut agora = 0u64;
    let mut passa = |p: &mut Pipeline, eventos: &[(u8, u8, u8)], conta, durante_ms: u64| {
        let s = agora as f32 / 1_000.0;
        for &(tipo, seg, carro) in eventos {
            said.extend(diz(p, &pena(tipo, seg, carro, s), agora));
        }
        for _ in 0..durante_ms / 50 {
            let s = agora as f32 / 1_000.0;
            said.extend(diz(p, &com_contadores((1, 500.0, 10_000), s, conta), agora));
            agora += 50;
        }
        std::mem::take(&mut said)
    };
    let nada = Vec::<String>::new();
    assert_eq!(passa(&mut p, &[], (0, 0, 0), 1_000), nada);
    // De outro carro: nada, nem depois.
    assert_eq!(
        passa(&mut p, &[(4, 5, 3), (0, 255, 7)], (0, 0, 0), 5_000),
        nada
    );
    // O evento e o contador da mesma.
    assert_eq!(
        passa(&mut p, &[(4, 5, 0)], (0, 5, 0), 10_000),
        ["Penalização de cinco segundos."]
    );
    // Só o evento (o contador não mexe).
    assert_eq!(
        passa(&mut p, &[(0, 255, 0)], (0, 5, 0), 10_000),
        ["Penalização de passagem pelas boxes."]
    );
}

#[test]
fn a_penalty_without_a_recording_is_only_shown_to_the_team() {
    let mut p = Pipeline::new(LiveHub::new(), DriverPrefs::default(), 25);
    // A voz de verdade só tem o que se desfaz em pedaços gravados.
    p.set_recorded(Recorded::new(|t| {
        drivingai_engineer::speech::pieces(t).is_some()
    }));
    p.set_language(
        drivingai_engineer::Lingua::EnGb,
        std::sync::Arc::new(|t: &str| {
            drivingai_engineer::speech::advice_in(
                t,
                drivingai_engineer::Lingua::EnGb,
                false,
                &|_| None,
            )
        }),
    );
    let mut agora = 0u64;
    let mut ve = |p: &mut Pipeline, evento: Option<(u8, u8)>, conta| {
        let mut ditas = Vec::new();
        if let Some((tipo, seg)) = evento {
            ditas.extend(diz(p, &pena(tipo, seg, 0, agora as f32 / 1e3), agora));
        }
        for _ in 0..100 {
            let l = com_contadores((1, 500.0, 10_000), agora as f32 / 1e3, conta);
            ditas.extend(diz(p, &l, agora));
            agora += 50;
        }
        assert_eq!(ditas, Vec::<String>::new());
        let equipa = p.snapshot().team;
        let d = equipa.into_iter().find(|l| l.id == "diretor").unwrap();
        (d.text, d.said)
    };
    ve(&mut p, None, (0, 0, 0));
    for (evento, conta, texto) in [
        ((4, 15), (0, 15, 0), "15-second penalty."),
        ((1, 255), (0, 15, 0), "Stop-go penalty: stop in your box."),
        ((2, 255), (0, 15, 0), "Grid penalty."),
        ((6, 255), (0, 15, 0), "You've been disqualified."),
    ] {
        assert_eq!(ve(&mut p, Some(evento), conta), (texto.to_string(), false));
    }
    assert!(p.transcript().is_empty(), "nada disto se disse");
}

/// Anda até aos 3300 m e faz um flashback para os 3000 m; devolve o que se disse a partir daí.
/// `dadas_aos`: onde o piloto apanha 5 s e uma passagem pelas boxes, com a voz a demorar tanto
/// na primeira que a segunda ainda está à espera de vez no flashback. Os contadores são
/// `no_flashback` no pacote em que se dá por ele e `depois` nos seguintes.
fn penalizacao_no_flashback(
    dadas_aos: Option<f32>,
    no_flashback: (u8, u8, u8),
    depois: (u8, u8, u8),
) -> Vec<String> {
    let mut p = Pipeline::new(LiveHub::new(), DriverPrefs::default(), 25);
    // Só as frases do diretor contam aqui.
    p.set_recorded(Recorded::new(|t| {
        drivingai_engineer::steward::PHRASES
            .iter()
            .any(|f| f.0 == t)
    }));
    p.on_datagram(&session(0, 30), 0);
    let (pacotes, _) = lap(1, &TRACK, 0, 0);
    let passa = |p: &mut Pipeline, b: &[u8], t: u64, salto: u64, conta: (u8, u8, u8)| {
        let mut pacote = parse(b).expect("pacote");
        let mut onde = None;
        if let Packet::LapData(l) = &mut pacote {
            l.header.session_time = t as f32 / 1e3;
            l.cars[0].penalties_s = conta.1;
            l.cars[0].unserved_drive_through = conta.2;
            onde = Some(l.cars[0].lap_distance_m);
        }
        (p.on_packet(&pacote, t + salto), onde)
    };
    let (mut fim, mut no_ponto, mut ditas) = (0, 0, 0);
    let mut conta = (0, 0, 0);
    for (t, b) in &pacotes {
        let (d, onde) = passa(&mut p, b, *t, 0, conta);
        // Ainda se está a dizer no flashback, e acaba antes de a outra caducar.
        if !d.is_empty() {
            p.set_speech_duration(*t, Duration::from_secs(14));
        }
        ditas += d.len();
        fim = *t;
        if let Some(m) = onde {
            if m <= 3_000.0 {
                no_ponto = *t;
            }
            if dadas_aos.is_some_and(|d| m >= d) {
                conta = (0, 5, 1);
            }
            if m > 3_300.0 {
                break;
            }
        }
    }
    assert_eq!(ditas, usize::from(dadas_aos.is_some()));
    // O menu do flashback demora um pouco.
    let salto = fim + 1_000 - no_ponto;
    let mut ditas = Vec::new();
    let mut conta = no_flashback;
    for (t, b) in pacotes.iter().filter(|(t, _)| *t >= no_ponto) {
        let (d, onde) = passa(&mut p, b, *t, salto, conta);
        for Decision::Say(m) | Decision::Interrupt(m) in d {
            ditas.push(m.text);
            p.set_speech_duration(t + salto, Duration::from_millis(500));
        }
        if onde.is_some() {
            conta = depois;
        }
    }
    ditas
}

#[test]
fn a_flashback_does_not_swallow_the_next_penalty() {
    // No pacote a seguir ao flashback, e no próprio pacote em que se dá por ele.
    for no_flashback in [(0, 0, 0), (0, 5, 0)] {
        assert_eq!(
            penalizacao_no_flashback(None, no_flashback, (0, 5, 0)),
            ["Penalização de cinco segundos."],
            "{no_flashback:?}"
        );
    }
    assert!(penalizacao_no_flashback(None, (0, 0, 0), (0, 0, 0)).is_empty());
}

#[test]
fn a_penalty_waiting_to_be_said_survives_only_a_flashback_that_keeps_it() {
    // Dadas antes do ponto para onde se voltou: o jogo mantém-nas. A que faltava diz-se, e a já
    // dita não se repete.
    assert_eq!(
        penalizacao_no_flashback(Some(2_800.0), (0, 5, 1), (0, 5, 1)),
        ["Penalização de passagem pelas boxes."]
    );
    // Dadas depois: não aconteceram.
    assert!(penalizacao_no_flashback(Some(3_100.0), (0, 0, 0), (0, 0, 0)).is_empty());
    // O piloto volta a fazer o mesmo: são outras.
    assert_eq!(
        penalizacao_no_flashback(Some(3_100.0), (0, 0, 0), (0, 5, 1)),
        [
            "Penalização de cinco segundos.",
            "Penalização de passagem pelas boxes."
        ]
    );
}

#[test]
fn an_advice_that_is_not_recorded_is_never_counted_as_said() {
    let mut slow = TRACK;
    slow[0].3 = 22.0; // trava cedo na curva 1 na volta 2
    let conduz = |gravadas: Option<Recorded>| {
        let mut p = Pipeline::new(LiveHub::new(), DriverPrefs::default(), 25);
        if let Some(g) = gravadas {
            p.set_recorded(g);
        }
        // A sessão começa depois de se saber o que está gravado: não se esquece.
        p.on_datagram(&session(0, 30), 0);
        let (mut now, mut last, mut ditas) = (0, 0, 0);
        for (i, c) in [TRACK, slow, TRACK].iter().enumerate() {
            let (packets, t) = lap(i as u8 + 1, c, last, now);
            for (ts, b) in packets {
                ditas += p.on_datagram(&b, ts).len();
                now = ts;
            }
            last = t + i as u32;
        }
        p.flush_closed_laps();
        let equipa = p.take_team_summaries();
        let equipa: u32 = equipa.iter().flat_map(|e| &e.1).map(|t| t.said).sum();
        let aprendeu = *p.usage() != UsageLog::new();
        (ditas, p.transcript().len(), equipa as usize, aprendeu)
    };
    let (ditas, transcricao, equipa, aprendeu) = conduz(None);
    assert!(ditas > 0 && aprendeu);
    assert_eq!((transcricao, equipa), (ditas, ditas));
    // Sem a frase gravada: nem dita, nem na transcrição, nem na equipa, nem no que se aprende.
    let nada = Recorded::new(|_| false);
    assert_eq!(conduz(Some(nada)), (0, 0, 0, false));
}

#[test]
fn the_team_summary_is_ready_when_the_session_closes() {
    let mut slow = TRACK;
    slow[0].3 = 22.0; // trava cedo na curva 1 na volta 2: o treinador vê-o
    let (mut p, said) = run(&[TRACK, slow]);
    assert!(!said.is_empty());
    p.flush_closed_laps();
    let r = p.take_team_summaries();
    assert_eq!(r.len(), 1, "{r:?}");
    let perf = r[0]
        .1
        .iter()
        .find(|t| t.who == drivingai_engineer::Specialist::Performance)
        .expect("treinador");
    assert!(perf.observed >= 1 && perf.said >= 1, "{perf:?}");
    assert!(p.take_team_summaries().is_empty(), "lido uma vez");
}

#[test]
fn keeps_the_player_car_status_and_damage() {
    let mut p = Pipeline::new(LiveHub::new(), DriverPrefs::default(), 25);
    assert!(p.car_status().is_none() && p.car_damage().is_none());
    // Só valem com o pacote das voltas da mesma sessão (aqui, a 42 do cabeçalho).
    p.on_datagram(&lap_data(1, 10.0, 100, 0), 0);
    // Car Status (7): 24 carros × 59 bytes; o piloto é o carro 0. Pneus com 3 voltas.
    let mut s = header(7);
    for _ in 0..24 {
        let mut c = vec![0u8; 59];
        c[25] = 18; // composto real (C3)
        c[27] = 3; // voltas do jogo de pneus
        s.extend(c);
    }
    assert_eq!(s.len(), 1445);
    p.on_datagram(&s, 0);
    let st = p.car_status().expect("estado do carro");
    assert_eq!((st.actual_tyre_compound, st.tyres_age_laps), (18, 3));
    // Car Damage (10): 24 carros × 46 bytes; asa da frente esquerda a 30 %.
    let mut d = header(10);
    for _ in 0..24 {
        let mut c = Vec::new();
        c.extend(42.0f32.to_le_bytes());
        c.extend([0u8; 12]);
        c.extend([0u8; 12]);
        c.push(30);
        c.extend([0u8; 17]);
        d.extend(c);
    }
    assert_eq!(d.len(), 1133);
    p.on_datagram(&d, 10);
    let dm = p.car_damage().expect("danos");
    assert_eq!((dm.tyres_wear[0], dm.front_left_wing_damage), (42.0, 30));
    // Espectador (índice 255): esquece.
    let mut e = d.clone();
    e[27] = 255;
    p.on_datagram(&e, 20);
    assert!(p.car_damage().is_none());
}

/// Car Status (7) com o carro do piloto (0): composto visual, voltas dos pneus, capacidade
/// do depósito e combustível em voltas do MFD.
pub(crate) fn car_status(visual: u8, age: u8, capacity: f32, margin_laps: f32) -> Vec<u8> {
    car_status_fuel(visual, age, capacity, margin_laps, capacity * 0.8)
}

/// O mesmo, com o combustível no depósito (kg).
fn car_status_fuel(visual: u8, age: u8, capacity: f32, margin_laps: f32, fuel: f32) -> Vec<u8> {
    let mut s = header(7);
    for _ in 0..24 {
        let mut c = vec![0u8; 59];
        c[5..9].copy_from_slice(&fuel.to_le_bytes());
        c[9..13].copy_from_slice(&capacity.to_le_bytes());
        c[13..17].copy_from_slice(&margin_laps.to_le_bytes());
        c[25] = 18;
        c[26] = visual;
        c[27] = age;
        s.extend(c);
    }
    assert_eq!(s.len(), 1445);
    s
}

/// Car Damage (10) com o mesmo desgaste nos 4 pneus de todos os carros.
pub(crate) fn car_damage(wear: f32) -> Vec<u8> {
    let mut d = header(10);
    for _ in 0..24 {
        for _ in 0..4 {
            d.extend(wear.to_le_bytes());
        }
        d.extend([0u8; 30]);
    }
    assert_eq!(d.len(), 1133);
    d
}

#[test]
fn race_plan_says_tyres_fuel_and_the_wear_measured_in_practice() {
    // Sem treinos: pneus e combustível da grelha, sem desgaste.
    let mut p = Pipeline::new(LiveHub::new(), DriverPrefs::default(), 25);
    p.on_datagram(&race_session(28, 12, 16), 0);
    on_grid_with(&mut p, 0.0, 100, &car_status(17, 0, 110.0, 1.26), 0.4);
    p.on_datagram(&race_session(28, 12, 16), 200);
    let plano = p.take_briefing();
    assert_eq!(
        plano,
        vec![
            // Sem treinos medidos: nada de combustível (o valor do MFD não se usa).
            "Plano de corrida: 28 voltas. Partimos com médios novos. Janela de paragem: o ideal é na volta 12, o mais tardar na volta 16."
                .to_string()
        ]
    );

    // Treino com médios: 2 % e 1,6 kg por volta em 4 voltas medidas; depois a corrida na
    // mesma pista com 44 kg: 27,5 voltas de combustível para 28.
    let mut p = Pipeline::new(LiveHub::new(), DriverPrefs::default(), 25);
    let mut now = 0u64;
    let mut last = 0u32;
    p.on_datagram(&session_of_type(1), now);
    for n in 1..=5u8 {
        // No início de cada volta: o jogo de pneus tem n − 1 voltas e 2 % por volta gasto.
        let k = f32::from(n - 1);
        p.on_datagram(
            &car_status_fuel(17, n - 1, 110.0, 0.0, 100.0 - 1.6 * k),
            now,
        );
        p.on_datagram(&car_damage(2.0 * f32::from(n - 1)), now);
        let (packets, t) = lap(n, &TRACK, last, now);
        for (ts, b) in packets {
            p.on_datagram(&b, ts);
            now = ts;
        }
        last = t + u32::from(n);
    }
    p.on_datagram(&race_session(28, 12, 16), now + 100);
    on_grid_with(
        &mut p,
        0.0,
        now + 200,
        &car_status_fuel(17, 0, 110.0, 9.0, 44.0),
        0.0,
    );
    p.on_datagram(&race_session(28, 12, 16), now + 300);
    let plano = p.take_briefing();
    assert_eq!(plano.len(), 1, "{plano:?}");
    assert!(
        plano[0].contains("Nos treinos, os médios gastaram 2,0 por cento por volta: na volta 12, a ideal da janela, devem estar perto de 24 por cento.")
            && plano[0].contains("Combustível: faltam 0,5 voltas para chegar ao fim"),
        "{plano:?}"
    );
}

#[test]
fn wear_and_fuel_measured_with_an_f2_do_not_go_into_the_f1_race_plan() {
    // Treino com um carro (4 voltas medidas) e corrida, na mesma pista e composto.
    let plano = |treino: u8, corrida: u8| {
        let mut p = Pipeline::new(LiveHub::new(), DriverPrefs::default(), 25);
        let (mut now, mut last) = (0u64, 0u32);
        p.on_datagram(&with_formula(session_of_type(1), treino), now);
        for n in 1..=5u8 {
            let k = f32::from(n - 1);
            let fuel = 100.0 - 1.6 * k;
            p.on_datagram(&car_status_fuel(17, n - 1, 110.0, 0.0, fuel), now);
            p.on_datagram(&car_damage(2.0 * k), now);
            let (packets, t) = lap(n, &TRACK, last, now);
            for (ts, b) in packets {
                p.on_datagram(&b, ts);
                now = ts;
            }
            last = t + u32::from(n);
        }
        let corrida = with_formula(race_session(28, 12, 16), corrida);
        p.on_datagram(&corrida, now + 100);
        p.on_datagram(&corrida, now + 150);
        let grelha = car_status_fuel(17, 0, 110.0, 9.0, 44.0);
        on_grid_with(&mut p, 0.0, now + 200, &grelha, 0.0);
        p.on_datagram(&corrida, now + 300);
        p.take_briefing().join(" ")
    };
    let mesmo = plano(13, 13);
    assert!(
        mesmo.contains("Nos treinos") && mesmo.contains("Combustível"),
        "{mesmo}"
    );
    let outro = plano(2, 13);
    assert!(outro.starts_with("Plano de corrida: 28 voltas."), "{outro}");
    assert!(
        !outro.contains("Nos treinos") && !outro.contains("Combustível"),
        "{outro}"
    );
}

#[test]
fn an_f2_never_hears_about_intermediates_or_f1_tyre_limits() {
    let said = |formula: u8| {
        let mut p = Pipeline::new(LiveHub::new(), DriverPrefs::default(), 25);
        let corrida = with_formula(race_session(28, 12, 16), formula);
        let mut chuva = corrida.clone();
        chuva[29] = 3;
        // Volta 3, numa reta: seco e depois 20 s de chuva fraca.
        let mut pacotes = vec![lap_data(3, 100.0, 0, 0), corrida.clone(), corrida];
        for _ in 0..40 {
            pacotes.push(chuva.clone());
            pacotes.push(lap_data(3, 100.0, 0, 0));
        }
        let mut out = said_with(&mut p, &pacotes, 1_000);
        // Saída das boxes com pneus a 50 °C, em seco.
        let mut p = Pipeline::new(LiveHub::new(), DriverPrefs::default(), 25);
        p.on_datagram(&with_formula(session(0, 30), formula), 0);
        for (t, pit) in [(0u64, 1u8), (500, 0), (4_000, 0), (5_000, 0)] {
            let Ok(Packet::LapData(mut l)) = parse(&lap_data(1, 100.0, 1_000, 0)) else {
                panic!("voltas");
            };
            l.cars[0].pit_status = pit;
            let Ok(Packet::CarTelemetry(mut c)) = parse(&telemetry(120.0, 1.0, 0.0, 3, 0.0)) else {
                panic!("telemetria");
            };
            c.cars[0].tyres_inner_temperature = [50; 4];
            for pk in [Packet::LapData(l), Packet::CarTelemetry(c)] {
                for dec in p.on_packet(&pk, t) {
                    let (Decision::Say(m) | Decision::Interrupt(m)) = dec;
                    out.push(m.text);
                }
            }
        }
        out
    };
    let diz = |v: &[String], t: &str| v.iter().any(|x| x.contains(t));
    let f1 = said(13);
    assert!(diz(&f1, "intermédios") && diz(&f1, "Pneus frios"), "{f1:?}");
    let f2 = said(2);
    assert!(diz(&f2, "Começa a chover."), "{f2:?}");
    assert!(
        !diz(&f2, "intermédios") && !diz(&f2, "Pneus frios"),
        "{f2:?}"
    );
}

#[test]
fn the_race_plan_waits_up_to_one_second_for_the_car_state() {
    let mut p = Pipeline::new(LiveHub::new(), DriverPrefs::default(), 25);
    p.on_datagram(&race_session(28, 12, 16), 0);
    p.on_datagram(&lap_data(1, -50.0, 0, 0), 100);
    p.on_datagram(&telemetry(0.0, 0.0, 0.0, 1, 0.0), 100);
    assert!(p.take_briefing().is_empty(), "à espera do estado do carro");
    // Chega o estado mas ainda não os danos: espera.
    p.on_datagram(&car_status(16, 2, 110.0, 0.1), 600);
    assert!(p.take_briefing().is_empty(), "à espera dos danos");
    // 1 s sem danos: diz-se com o que há (os pneus, sem desgaste).
    p.on_datagram(&telemetry(0.0, 0.0, 0.0, 1, 0.0), 1_100);
    assert_eq!(
        p.take_briefing(),
        vec![
            "Plano de corrida: 28 voltas. Partimos com macios com 2 voltas. Janela de paragem: o ideal é na volta 12, o mais tardar na volta 16."
                .to_string()
        ]
    );
}

#[test]
fn wear_and_fuel_are_learned_only_in_practice_and_qualifying() {
    // As mesmas voltas medidas, mas numa corrida: nada se aprende (o plano diz "nos treinos").
    let mut p = Pipeline::new(LiveHub::new(), DriverPrefs::default(), 25);
    let mut now = 0u64;
    let mut last = 0u32;
    p.on_datagram(&race_session(28, 12, 16), now);
    for n in 1..=5u8 {
        let k = f32::from(n - 1);
        p.on_datagram(
            &car_status_fuel(17, n - 1, 110.0, 0.0, 100.0 - 1.6 * k),
            now,
        );
        p.on_datagram(&car_damage(2.0 * k), now);
        let (packets, t) = lap(n, &TRACK, last, now);
        for (ts, b) in packets {
            p.on_datagram(&b, ts);
            now = ts;
        }
        last = t + u32::from(n);
    }
    let t = p.track_id.expect("pista");
    assert_eq!(p.desgaste.rate(13, t, 17), None);
    assert_eq!(p.desgaste.fuel_rate(13, t), None);
}

#[test]
fn closed_laps_carry_fuel_used_and_tyre_wear() {
    let mut p = Pipeline::new(LiveHub::new(), DriverPrefs::default(), 25);
    let mut now = 0u64;
    let mut last = 0u32;
    p.on_datagram(&session_of_type(1), now);
    for n in 1..=5u8 {
        // No início de cada volta (= fim da anterior): 1,5 kg e 2 % gastos por volta; no
        // início da volta 4 (fim da 3) pneus novos, que gastam 0,5 % por volta.
        let k = f32::from(n - 1);
        let (idade, desgaste) = if n >= 4 {
            (n - 4, 0.5 * f32::from(n - 4))
        } else {
            (n - 1, 2.0 * k)
        };
        p.on_datagram(
            &car_status_fuel(17, idade, 110.0, 0.0, 100.0 - 1.5 * k),
            now,
        );
        p.on_datagram(&car_damage(desgaste), now);
        let (packets, t) = lap(n, &TRACK, last, now);
        for (ts, b) in packets {
            p.on_datagram(&b, ts);
            now = ts;
        }
        last = t + u32::from(n);
    }
    p.flush_closed_laps();
    let fechadas = p.take_closed_laps();
    // O composto vai com o consumo (volta 1, sem medida: sem composto).
    assert_eq!(
        fechadas
            .iter()
            .map(|c| c.consumo.composto)
            .collect::<Vec<_>>(),
        vec![None, Some(17), Some(17), Some(17)]
    );
    let c: Vec<(u8, Option<f32>, Option<f32>)> = fechadas
        .iter()
        .map(|c| {
            (
                c.lap.number,
                c.consumo.combustivel_kg,
                c.consumo.desgaste_pct,
            )
        })
        .collect();
    // A volta 5 não fechou (o jogo não passou a meta). Volta 1: sem início medido. Volta 3:
    // acaba com pneus novos, por isso combustível sim e desgaste não.
    let perto = |x: Option<f32>, y: f32| x.is_some_and(|x| (x - y).abs() < 1e-4);
    assert_eq!(
        c.iter().map(|x| x.0).collect::<Vec<_>>(),
        vec![1, 2, 3, 4],
        "{c:?}"
    );
    assert_eq!((c[0].1, c[0].2), (None, None));
    assert!(perto(c[1].1, 1.5) && perto(c[1].2, 2.0), "{c:?}");
    assert!(perto(c[2].1, 1.5) && c[2].2.is_none(), "{c:?}");
    assert!(perto(c[3].1, 1.5) && perto(c[3].2, 0.5), "{c:?}");
}

#[test]
fn cold_tyres_after_leaving_the_pits_through_the_whole_agent() {
    let mut p = Pipeline::new(LiveHub::new(), DriverPrefs::default(), 25);
    p.on_datagram(&session(0, 30), 0);
    let mut said = Vec::new();
    for (t, pit) in [(0u64, 1u8), (500, 0), (1_000, 0), (4_000, 0), (5_000, 0)] {
        let Ok(Packet::LapData(mut l)) = parse(&lap_data(1, 100.0, 1_000, 0)) else {
            panic!("voltas");
        };
        l.cars[0].pit_status = pit;
        let Ok(Packet::CarTelemetry(mut c)) = parse(&telemetry(120.0, 1.0, 0.0, 3, 0.0)) else {
            panic!("telemetria");
        };
        c.cars[0].tyres_inner_temperature = [50; 4];
        for pk in [Packet::LapData(l), Packet::CarTelemetry(c)] {
            for dec in p.on_packet(&pk, t) {
                let (Decision::Say(m) | Decision::Interrupt(m)) = dec;
                said.push(m.text);
                p.set_speech_duration(t, Duration::from_millis(500));
            }
        }
    }
    assert_eq!(said, ["Pneus frios, primeira volta com cuidado."]);
    let team = p.snapshot().team;
    assert_eq!(team.iter().find(|l| l.id == "pneus").unwrap().text, said[0]);
    // Silenciado pelo piloto ("não me fales dos pneus"): não se diz.
    let mut prefs = DriverPrefs::default();
    prefs.mute(Topic::Tyres);
    let mut p = Pipeline::new(LiveHub::new(), prefs, 25);
    let mut n = 0;
    for (t, pit) in [(0u64, 1u8), (500, 0), (4_000, 0), (5_000, 0)] {
        let Ok(Packet::LapData(mut l)) = parse(&lap_data(1, 100.0, 1_000, 0)) else {
            panic!("voltas");
        };
        l.cars[0].pit_status = pit;
        let Ok(Packet::CarTelemetry(mut c)) = parse(&telemetry(120.0, 1.0, 0.0, 3, 0.0)) else {
            panic!("telemetria");
        };
        c.cars[0].tyres_inner_temperature = [50; 4];
        for pk in [Packet::LapData(l), Packet::CarTelemetry(c)] {
            n += p.on_packet(&pk, t).len();
        }
    }
    assert_eq!(n, 0);
}

/// Pacote de danos (10) com a asa da frente esquerda a `asa` % e os pneus a `desgaste` %.
fn damage(asa: u8, desgaste: f32) -> Vec<u8> {
    let mut d = header(10);
    for _ in 0..24 {
        for _ in 0..4 {
            d.extend(desgaste.to_le_bytes());
        }
        d.extend([0u8; 12]);
        d.push(asa);
        d.extend([0u8; 17]);
    }
    assert_eq!(d.len(), 1133);
    d
}

#[test]
fn front_wing_damage_and_worn_tyres_through_the_whole_agent() {
    let mut p = Pipeline::new(LiveHub::new(), DriverPrefs::default(), 25);
    let mut said = Vec::new();
    for (t, asa, desgaste) in [
        (0u64, 0u8, 20.0f32),
        (1_000, 30, 20.0),
        (2_000, 30, 20.0),
        (10_000, 30, 65.0),
    ] {
        for dec in p.on_datagram(&damage(asa, desgaste), t) {
            let (Decision::Say(m) | Decision::Interrupt(m)) = dec;
            said.push(m.text);
            p.set_speech_duration(t, Duration::from_millis(500));
        }
    }
    assert_eq!(
        said,
        [
            "Dano na asa da frente.",
            "Pneus gastos, estamos a perder aderência."
        ]
    );
    let team = p.snapshot().team;
    assert_eq!(
        team.iter().find(|l| l.id == "sistemas").unwrap().text,
        "Dano na asa da frente."
    );
    assert_eq!(
        team.iter().find(|l| l.id == "pneus").unwrap().text,
        "Pneus gastos, estamos a perder aderência."
    );
}

#[test]
fn cuts_and_repeats_are_learned_by_topic() {
    let mut p = Pipeline::new(LiveHub::new(), DriverPrefs::default(), 25);
    // "Começa a chover." (tema segurança): dito, e o piloto corta-o a meio.
    p.on_datagram(&session_with(1, 0, &[]), 0);
    let said = p.on_datagram(&session_with(3, 0, &[]), 1_000);
    assert!(!said.is_empty());
    p.set_speech_duration(1_000, Duration::from_secs(5));
    p.on_datagram(&buttons_event(ACTION1), 1_100);
    p.on_datagram(&buttons_event(ACTION1), 1_600);
    p.on_datagram(&buttons_event(0), 1_700);
    assert!(
        p.usage().to_text().contains("seguranca 1 1 0"),
        "{}",
        p.usage().to_text()
    );
    // Segurança nunca se propõe calar.
    assert!(p.suggestions().is_empty());
    // Toque curto: repete a última; conta como repetição do mesmo tema.
    p.on_datagram(&buttons_event(ACTION1), 10_000);
    p.on_datagram(&buttons_event(0), 10_100);
    p.on_datagram(&session_with(3, 0, &[]), 10_200);
    assert!(
        p.usage().to_text().contains("seguranca 1 1 1"),
        "{}",
        p.usage().to_text()
    );
    // Uma frase que já acabou não se corta: segurar o botão durante a voz da conversa
    // (resposta, plano) não conta.
    let cortes = |p: &Pipeline| {
        let t = p.usage().to_text();
        let l = t
            .lines()
            .find(|l| l.starts_with("seguranca "))
            .unwrap_or("")
            .to_string();
        l.split(' ')
            .nth(2)
            .and_then(|n| n.parse::<u32>().ok())
            .unwrap_or(0)
    };
    p.on_datagram(&session_with(1, 0, &[]), 100_000);
    assert!(
        !p.on_datagram(&session_with(1, 1, &[]), 101_000).is_empty(),
        "Safety Car."
    );
    p.set_speech_duration(101_000, Duration::from_secs(1));
    p.on_datagram(&session_with(1, 1, &[]), 104_000);
    let antes = cortes(&p);
    p.set_conversation_duration(105_000, Duration::from_secs(5));
    p.on_datagram(&buttons_event(ACTION1), 105_100);
    p.on_datagram(&buttons_event(ACTION1), 105_700);
    p.on_datagram(&buttons_event(0), 105_800);
    assert_eq!(cortes(&p), antes, "{}", p.usage().to_text());
    // Esquecer.
    p.forget_usage();
    assert_eq!(p.usage().to_text(), "v1\n");
}

/// Treino de `n` voltas iguais; `avisos(volta)` dá o total de avisos de limites do jogo nessa
/// volta (byte 69 do pacote das voltas, carro 0). Devolve tudo o que o engenheiro disse.
fn practice_with_warnings(n: u8, avisos: impl Fn(u8) -> u8) -> Vec<String> {
    session_with_warnings(1, n, avisos)
}

/// O mesmo numa sessão do tipo `tipo` do jogo (1 = treino, 15 = corrida).
fn session_with_warnings(tipo: u8, n: u8, avisos: impl Fn(u8) -> u8) -> Vec<String> {
    let mut p = Pipeline::new(LiveHub::new(), DriverPrefs::default(), 25);
    let mut said = Vec::new();
    let mut now = 0u64;
    let mut last = 0u32;
    p.on_datagram(&session_of_type(tipo), now);
    for k in 1..=n {
        let (packets, t) = lap(k, &TRACK, last, now);
        for (ts, mut b) in packets {
            if b[6] == 2 {
                b[69] = avisos(k);
            }
            for d in p.on_datagram(&b, ts) {
                let (Decision::Say(m) | Decision::Interrupt(m)) = d;
                said.push(m.text);
            }
            now = ts;
        }
        last = t + u32::from(k);
    }
    said
}

#[test]
fn more_track_limit_warnings_late_in_the_session_suggest_a_break() {
    // A volta N fecha no primeiro pacote da volta N+1: um total novo nos pacotes da volta 12
    // conta como aviso na volta 11. Voltas 1–10 limpas; avisos nas voltas 11, 13 e 15; a
    // frase sai a fechar a 15 (nos pacotes da 16).
    let said = practice_with_warnings(17, |k| match k {
        ..=11 => 0,
        12..=13 => 1,
        14..=15 => 2,
        _ => 3,
    });
    assert!(
        said.iter()
            .any(|t| t == drivingai_engineer::fatigue::OFF_TRACK),
        "{said:?}"
    );
    // Sem avisos: nada disso.
    let said = practice_with_warnings(17, |_| 0);
    assert!(
        !said
            .iter()
            .any(|t| t == drivingai_engineer::fatigue::OFF_TRACK),
        "{said:?}"
    );
}

#[test]
fn track_limit_fatigue_is_never_said_in_a_race() {
    let said = session_with_warnings(15, 17, |k| match k {
        ..=11 => 0,
        12..=13 => 1,
        14..=15 => 2,
        _ => 3,
    });
    assert!(
        !said
            .iter()
            .any(|t| t == drivingai_engineer::fatigue::OFF_TRACK),
        "{said:?}"
    );
}

#[test]
fn a_flashback_after_the_suggestion_does_not_repeat_it() {
    // Avisos nas voltas 11, 13 e 15 (a frase sai a fechar a 15); flashback na volta 16 dos
    // 2000 m para os 1000 m, sem apagar voltas: a pausa de 10 voltas continua.
    let avisos = |k: u8| match k {
        ..=11 => 0,
        12..=13 => 1,
        14..=15 => 2,
        _ => 3,
    };
    let mut p = Pipeline::new(LiveHub::new(), DriverPrefs::default(), 25);
    let mut said = Vec::new();
    let mut now = 0u64;
    let mut last = 0u32;
    let passa = |p: &mut Pipeline, ts: u64, mut b: Vec<u8>, k: u8, said: &mut Vec<String>| {
        if b[6] == 2 {
            b[69] = avisos(k);
        }
        for d in p.on_datagram(&b, ts) {
            let (Decision::Say(m) | Decision::Interrupt(m)) = d;
            said.push(m.text);
        }
    };
    p.on_datagram(&session_of_type(1), now);
    for k in 1..=17u8 {
        let (packets, t) = lap(k, &TRACK, last, now);
        if k == 16 {
            for (ts, b) in packets.iter().cloned() {
                if dist_of(&b).is_some_and(|d| d > 2000.0) {
                    break;
                }
                passa(&mut p, ts, b, k, &mut said);
                now = ts;
            }
            // Flashback: os mesmos pacotes outra vez a partir dos 1000 m.
            for (ts, b) in packets {
                if dist_of(&b).is_some_and(|d| d < 1000.0) {
                    continue;
                }
                now += 17;
                passa(&mut p, now, b, k, &mut said);
                let _ = ts;
            }
        } else {
            for (ts, b) in packets {
                passa(&mut p, ts, b, k, &mut said);
                now = ts;
            }
        }
        last = t + u32::from(k);
    }
    let n = said
        .iter()
        .filter(|t| *t == drivingai_engineer::fatigue::OFF_TRACK)
        .count();
    assert_eq!(n, 1, "{said:?}");
}

/// Volta-alvo (3.6 parte 2): sai das boxes com o alvo da sessão → diz-se uma vez; outra
/// saída na mesma sessão não repete. A janela mostra-o como "Alvo".
#[test]
fn the_target_lap_is_said_once_when_leaving_the_pits() {
    let mut p = Pipeline::new(LiveHub::new(), DriverPrefs::default(), 25);
    p.on_datagram(&session(0, 30), 0);
    let (g, _) = p.track_now().expect("pista");
    p.set_target(g, p.condition(), Some(83_456));
    // A janela continua a mostrar a volta de referência (o delta mede-se contra ela).
    assert_eq!(p.snapshot().target_ms, None);
    let mut said = Vec::new();
    for (t, pit) in [
        (100u64, 1u8),
        (500, 0),
        (1_000, 0),
        (30_000, 1),
        (31_000, 0),
    ] {
        let Ok(Packet::LapData(mut l)) = parse(&lap_data(1, 100.0, 1_000, 0)) else {
            panic!("voltas");
        };
        l.cars[0].pit_status = pit;
        for dec in p.on_packet(&Packet::LapData(l), t) {
            let (Decision::Say(m) | Decision::Interrupt(m)) = dec;
            said.push(m.text);
            p.set_speech_duration(t, Duration::from_millis(500));
        }
    }
    assert_eq!(said, ["Volta-alvo para hoje: 1:23,456."]);
    assert_eq!(
        drivingai_engineer::speech::pieces(&said[0]).unwrap()[..2],
        ["target.today", "time.min.1"]
    );
    // Sem alvo (ainda sem voltas nesta pista): nada; a janela volta à referência.
    let mut p = Pipeline::new(LiveHub::new(), DriverPrefs::default(), 25);
    p.on_datagram(&session(0, 30), 0);
    let (g, _) = p.track_now().expect("pista");
    p.set_target(g, p.condition(), None);
    let mut n = 0;
    for (t, pit) in [(100u64, 1u8), (500, 0)] {
        let Ok(Packet::LapData(mut l)) = parse(&lap_data(1, 100.0, 1_000, 0)) else {
            panic!("voltas");
        };
        l.cars[0].pit_status = pit;
        n += p.on_packet(&Packet::LapData(l), t).len();
    }
    assert_eq!(n, 0);
    // O alvo chega outra vez na mesma sessão e condição (seco → sem alvo → seco): não se repete.
    let mut p = Pipeline::new(LiveHub::new(), DriverPrefs::default(), 25);
    p.on_datagram(&session(0, 30), 0);
    let (g, _) = p.track_now().expect("pista");
    let mut said = Vec::new();
    for (t, pit, alvo) in [
        (100u64, 1u8, Some(83_456)),
        (500, 0, Some(83_456)),
        (900, 1, None),
        (30_000, 1, Some(83_456)),
        (31_000, 0, Some(83_456)),
    ] {
        p.set_target(g, p.condition(), alvo);
        let Ok(Packet::LapData(mut l)) = parse(&lap_data(1, 100.0, 1_000, 0)) else {
            panic!("voltas");
        };
        l.cars[0].pit_status = pit;
        for dec in p.on_packet(&Packet::LapData(l), t) {
            let (Decision::Say(m) | Decision::Interrupt(m)) = dec;
            said.push(m.text);
            p.set_speech_duration(t, Duration::from_millis(500));
        }
    }
    assert_eq!(said.len(), 1, "{said:?}");
}

fn run_with_target(laps: &[Corners], alvo: u32) -> Vec<String> {
    let mut p = Pipeline::new(LiveHub::new(), DriverPrefs::default(), 25);
    let mut said = Vec::new();
    let mut now = 0u64;
    let mut last = 0u32;
    p.on_datagram(&session(0, 30), now);
    let mut set = false;
    for (i, c) in laps.iter().enumerate() {
        let (packets, t) = lap(i as u8 + 1, c, last, now);
        for (ts, b) in packets {
            for dec in p.on_datagram(&b, ts) {
                let (Decision::Say(m) | Decision::Interrupt(m)) = dec;
                said.push(m.text);
            }
            if !set && let Some((g, _)) = p.track_now() {
                p.set_target(g, p.condition(), Some(alvo));
                set = true;
            }
            now = ts;
        }
        last = t + i as u32;
    }
    p.on_datagram(&lap_data(laps.len() as u8 + 1, 0.0, 0, last), now + 20);
    said
}

#[test]
fn beating_the_target_is_said_once() {
    let batido = |s: &Vec<String>| s.iter().filter(|t| *t == "Bateste a volta-alvo.").count();
    // Alvo lento (qualquer volta o bate): diz-se uma vez, mesmo com várias voltas mais rápidas.
    assert_eq!(
        batido(&run_with_target(&[TRACK, TRACK, TRACK], 3_599_999)),
        1
    );
    // Alvo impossível: nunca bate; como o alvo chegou com o carro já em pista (sem sair das
    // boxes), diz-se na passagem pela meta, uma vez.
    let s = run_with_target(&[TRACK, TRACK, TRACK], 1);
    assert_eq!(batido(&s), 0);
    assert_eq!(
        s.iter()
            .filter(|t| t.starts_with("Volta-alvo para hoje:"))
            .count(),
        1,
        "{s:?}"
    );
}

/// Botão do volante lido diretamente: segurar = falar, toque = repete, igual em todos os
/// jogos (F1 25 incluído).
#[test]
fn the_wheel_button_read_directly_works_in_every_game() {
    let tick = |p: &mut Pipeline, t: u64| {
        let packet = drivingai_telemetry_f1::parse(&lap_data(1, 100.0, 1_000, 0)).unwrap();
        p.on_packet(&packet, t);
    };
    for game in [Game::F1_25, Game::IRacing, Game::Acc] {
        let mut p = Pipeline::new(LiveHub::new(), DriverPrefs::default(), 25);
        p.set_talk_source(TalkSource::Wheel);
        p.set_source(Source {
            game,
            track: Some("pista:1".into()),
            car: Some("carro:1".into()),
        });
        tick(&mut p, 0);
        p.on_wheel_button(true, 100);
        for t in (200..3_000).step_by(100) {
            tick(&mut p, t);
        }
        p.on_wheel_button(false, 3_000);
        let evs = p.take_talk_events();
        assert_eq!(evs.first(), Some(&PttEvent::TalkStart), "{game:?}");
        assert!(
            matches!(evs.last(), Some(PttEvent::TalkEnd { held_ms }) if *held_ms >= 2_800),
            "{game:?}: {evs:?}"
        );
        // Sem pacotes do jogo (pausa): o tique do volante basta para começar a ouvir.
        p.on_wheel_button(true, 5_000);
        p.tick_wheel_button(5_200);
        assert!(
            p.take_talk_events().is_empty(),
            "{game:?}: ainda pode ser um toque"
        );
        p.tick_wheel_button(5_500);
        assert_eq!(p.take_talk_events(), vec![PttEvent::TalkStart], "{game:?}");
        p.on_wheel_button(false, 6_000);
        assert!(matches!(
            p.take_talk_events().as_slice(),
            [PttEvent::TalkEnd { .. }]
        ));
        // Toque curto: é um "repete", não uma pergunta (sem nada dito, não há o que repetir;
        // o "repete" é o mesmo caminho da UDP Action, testado em
        // `a_short_tap_repeats_the_last_message`).
        p.on_wheel_button(true, 10_000);
        p.on_wheel_button(false, 10_150);
        assert!(p.take_talk_events().is_empty(), "{game:?}");
    }
}

/// Sakhir como o jogo o mede: comprimento e id da pista.
const SAKHIR_LEN: f32 = 5412.0;
/// As oito travagens de uma volta de F1 25 em Sakhir, simuladas: ponto mais lento de cada
/// uma, com a travagem a começar onde o piloto travou mesmo (584, 1403, 1826, 2161, 2678,
/// 3346, 4001 e 4793 m, a menos de 40 m).
const SAKHIR: [(f32, f32, i8, f32); 8] = [
    (715.0, 80.0, 2, 24.0),
    (1510.0, 110.0, 3, 26.0),
    (1920.0, 190.0, 5, 24.0),
    (2262.0, 75.0, 2, 22.0),
    (2735.0, 70.0, 2, 42.0),
    (3450.0, 140.0, 4, 26.0),
    (4120.0, 125.0, 3, 24.0),
    (4915.0, 110.0, 3, 24.0),
];

fn session_at(track: i8, len: f32) -> Vec<u8> {
    let mut b = session(0, 30);
    b[33..35].copy_from_slice(&(len as u16).to_le_bytes());
    b[36] = track as u8;
    b
}

/// Corre voltas em Sakhir (ou noutra pista com o mesmo comprimento) e devolve-as fechadas.
fn run_sakhir(
    track: i8,
    laps: &[[(f32, f32, i8, f32); 8]],
) -> (Pipeline, std::sync::Arc<LiveHub>, Vec<ClosedLap>) {
    let hub = LiveHub::new();
    let mut p = Pipeline::new(hub.clone(), DriverPrefs::default(), 25);
    let (mut now, mut last) = (0u64, 0u32);
    p.on_datagram(&session_at(track, SAKHIR_LEN), now);
    for (i, c) in laps.iter().enumerate() {
        let (packets, t) = lap_of(SAKHIR_LEN, i as u8 + 1, c, last, now);
        for (ts, b) in packets {
            p.on_datagram(&b, ts);
            now = ts;
        }
        last = t + i as u32;
    }
    p.on_datagram(&lap_data(laps.len() as u8 + 1, 0.0, 0, last), now + 20);
    p.flush_closed_laps();
    let closed = p.take_closed_laps();
    (p, hub, closed)
}

#[test]
fn sakhir_has_the_official_numbers_in_the_table_the_map_and_the_voice() {
    // Na volta 2 trava muito cedo na terceira travagem da app (a curva 6) e, na 3, numa curva
    // que a app chamava 4 (a curva 8).
    let mut slow = SAKHIR;
    slow[2].3 = 10.0;
    let mut slow8 = SAKHIR;
    slow8[3].3 = 11.0;
    let (p, hub, closed) = run_sakhir(3, &[SAKHIR, slow, slow8, SAKHIR]);
    assert_eq!(closed.len(), 4);
    assert!(closed.iter().all(|l| l.official_corners));
    let oficiais = [1, 4, 6, 8, 10, 11, 13, 14];
    for l in &closed[1..] {
        let n: Vec<u8> = l.corners.iter().map(|m| m.corner).collect();
        assert_eq!(n, oficiais, "volta {}", l.lap.number);
    }
    // As travagens medidas são as da volta real.
    let reais = [
        584.0, 1403.0, 1826.0, 2161.0, 2678.0, 3346.0, 4001.0, 4793.0,
    ];
    for (m, r) in closed[3].corners.iter().zip(reais) {
        assert!((m.brake_m - r).abs() < 40.0, "{m:?} vs {r}");
    }
    // O mapa leva as 15 curvas, por ordem; as sem travagem no sítio da tabela.
    let mapa = closed[0].map.as_ref().expect("mapa");
    let n: Vec<u8> = mapa.corners.iter().map(|c| c.0).collect();
    assert_eq!(n, (1..=15).collect::<Vec<u8>>());
    for (n, m) in [(2, 829.0), (3, 940.0), (6, 1920.0), (15, 5006.0)] {
        let (x, z) = circle_of(SAKHIR_LEN, m);
        let c = mapa.corners[n - 1];
        assert!(
            (c.1 - x).hypot(c.2 - z) < 15.0,
            "curva {n}: {c:?} vs ({x}, {z})"
        );
    }
    assert!(hub.map_json().contains("[15,"), "também no ecrã ao vivo");
    // A voz diz os mesmos números, e nunca os da app (a 3 é quase a fundo).
    let dito = p.transcript();
    assert!(dito.iter().any(|t| t.contains("urva 6: ")), "{dito:?}");
    assert!(dito.iter().any(|t| t.contains("urva 8: ")), "{dito:?}");
    assert!(!dito.iter().any(|t| t.contains("urva 3: ")), "{dito:?}");
}

#[test]
fn a_track_without_a_table_keeps_the_app_numbers() {
    // Áustria invertida: sem numeração oficial, fica 1 a 8 como antes.
    let (_, _, closed) = run_sakhir(40, &[SAKHIR, SAKHIR]);
    assert!(closed.iter().all(|l| !l.official_corners));
    let n: Vec<u8> = closed[1].corners.iter().map(|m| m.corner).collect();
    assert_eq!(n, (1..=8).collect::<Vec<u8>>());
    let mapa = closed[0].map.as_ref().expect("mapa");
    assert_eq!(mapa.corners.len(), 8);
}

#[test]
fn a_faster_lap_does_not_change_the_numbers_of_the_session() {
    // A volta 2 é mais rápida (passa a referência), com o ponto mais lento da travagem 5-6-7
    // 40 m mais à frente: já mais perto da curva 7, mas na sessão continua a ser a 6.
    let mut mais = SAKHIR;
    mais[2].0 = 1960.0;
    mais[0].1 = 95.0;
    mais[1].1 = 125.0;
    let (_, _, closed) = run_sakhir(3, &[SAKHIR, mais, mais]);
    assert!(closed[1].lap.time_ms < closed[0].lap.time_ms);
    for l in &closed[1..] {
        let n: Vec<u8> = l.corners.iter().map(|m| m.corner).collect();
        assert_eq!(n, [1, 4, 6, 8, 10, 11, 13, 14], "volta {}", l.lap.number);
    }
}

#[test]
fn the_numbering_is_decided_before_the_first_lap_and_never_changes() {
    // O pacote da sessão (com a pista) só chega depois de a primeira volta fechar: a sessão
    // já foi guardada com a numeração da app e fica assim até ao fim.
    let mut p = Pipeline::new(LiveHub::new(), DriverPrefs::default(), 25);
    let (mut now, mut last) = (0u64, 0u32);
    p.on_datagram(&session_at(40, SAKHIR_LEN), now);
    for n in 1..=3u8 {
        let (packets, t) = lap_of(SAKHIR_LEN, n, &SAKHIR, last, now);
        for (ts, b) in packets {
            p.on_datagram(&b, ts);
            now = ts;
        }
        last = t + u32::from(n);
        if n == 1 {
            p.on_datagram(&lap_data(2, 0.0, 0, last), now + 5);
            p.on_datagram(&session_at(3, SAKHIR_LEN), now + 10);
        }
    }
    p.on_datagram(&lap_data(4, 0.0, 0, last), now + 20);
    p.flush_closed_laps();
    let closed = p.take_closed_laps();
    assert!(!closed.is_empty());
    assert!(closed.iter().all(|l| !l.official_corners));
}

/// Voltas em Sakhir com uma categoria de carro (o mesmo id de sessão); as `true` são anuladas.
/// Devolve a hora do último pacote.
fn sakhir_com(p: &mut Pipeline, formula: u8, laps: &[(Curvas8, bool)], mut now: u64) -> u64 {
    let sessao = with_formula(session_at(3, SAKHIR_LEN), formula);
    p.on_datagram(&sessao, now);
    p.on_datagram(&sessao, now + 500);
    now += 600;
    let mut last = 0u32;
    for (i, (c, falta)) in laps.iter().enumerate() {
        let (packets, t) = lap_of(SAKHIR_LEN, i as u8 + 1, c, last, now);
        for (ts, b) in packets {
            let falta = *falta && dist_of(&b).is_some_and(|d| d > 700.0);
            p.on_datagram(&if falta { anulada(b) } else { b }, ts);
            now = ts;
        }
        last = t + i as u32;
    }
    p.on_datagram(&lap_data(laps.len() as u8 + 1, 0.0, 0, last), now + 20);
    now + 20
}

type Curvas8 = [(f32, f32, i8, f32); 8];

#[test]
fn another_category_never_mixes_references_numbers_or_late_corners() {
    let oficiais = vec![1u8, 4, 6, 8, 10, 11, 13, 14];
    let mut lenta = SAKHIR;
    lenta[0].1 = 65.0;
    let mut mais_lenta = SAKHIR;
    mais_lenta[0].1 = 50.0;
    let mut p = Pipeline::new(LiveHub::new(), DriverPrefs::default(), 25);
    // F2: a volta 1 é anulada e fica por medir; a 2 é a referência.
    let now = sakhir_com(&mut p, 2, &[(lenta, true), (SAKHIR, false)], 0);
    assert!(p.take_late_corners().is_empty());
    // F1 com o mesmo id de sessão: a volta 1 (anulada) é bem mais lenta do que a 2.
    let now = sakhir_com(
        &mut p,
        13,
        &[(SAKHIR, true), (mais_lenta, false), (SAKHIR, true)],
        now + 60_000,
    );
    // Um recuo na sessão do F1 nunca desfaz a volta 2 da F2.
    p.on_datagram(&lap_data(2, 5300.0, 90_000, 0), now + 20);
    assert!(p.take_undone_laps().iter().all(|u| u.0 == p.generation()));
    p.flush_closed_laps();
    p.finish_corner_metrics();

    let voltas = p.take_closed_laps();
    let g = voltas[0].generation;
    assert_ne!(g, p.generation());
    for v in &voltas {
        let f2 = v.generation == g;
        assert_eq!(v.car_key.as_deref(), Some(if f2 { "f2" } else { "f1" }));
        assert!(v.official_corners, "a pista tem tabela nos dois carros");
        if !v.corners.is_empty() {
            assert_eq!(numeros(&v.corners), oficiais);
        }
    }
    assert_eq!(voltas.iter().filter(|v| v.generation == g).count(), 2);
    let tarde = p.take_late_corners();
    let da = |g: u32| {
        let v: Vec<_> = tarde
            .iter()
            .filter(|t| t.0 == g)
            .flat_map(|t| &t.1)
            .collect();
        assert_eq!(v.len(), 1, "a volta 1, uma só vez: {v:?}");
        assert_eq!((v[0].0, numeros(&v[0].1)), (1, oficiais.clone()));
        v[0].1[0].delta_ms.expect("há referência")
    };
    // Cada volta 1 com a referência do seu carro: a da F2 perde tempo na curva 1; a do F1
    // ganha-o (com a referência da F2 dava perto de zero).
    assert!(da(g) > 50, "{}", da(g));
    assert!(da(p.generation()) < -150, "{}", da(p.generation()));
    assert!(tarde.iter().all(|t| t.0 == g || t.0 == p.generation()));
}

#[test]
fn a_new_session_on_another_track_decides_its_own_numbering() {
    // Duas sessões seguidas com a app aberta: a numeração de uma não fica presa na outra, nem
    // de uma pista sem tabela (40) para Sakhir (3), nem ao contrário.
    let oficiais = vec![1u8, 4, 6, 8, 10, 11, 13, 14];
    let da_app: Vec<u8> = (1..=8).collect();
    for pistas in [[40i8, 3], [3, 40]] {
        let mut p = Pipeline::new(LiveHub::new(), DriverPrefs::default(), 25);
        let mut now = 0u64;
        for (uid, pista) in (42u64..).zip(pistas) {
            // O jogo repete o pacote da sessão várias vezes por segundo.
            for _ in 0..2 {
                p.on_datagram(&with_uid(session_at(pista, SAKHIR_LEN), uid), now);
                now += 20;
            }
            let mut last = 0u32;
            for n in 1..=2u8 {
                let (packets, t) = lap_of(SAKHIR_LEN, n, &SAKHIR, last, now);
                for (ts, b) in packets {
                    p.on_datagram(&with_uid(b, uid), ts);
                    now = ts;
                }
                last = t + u32::from(n);
            }
            p.on_datagram(&with_uid(lap_data(3, 0.0, 0, last), uid), now + 20);
            now += 40;
            p.flush_closed_laps();
            let closed = p.take_closed_laps();
            assert_eq!(closed.len(), 2, "pista {pista}");
            let tabela = pista == 3;
            assert!(
                closed.iter().all(|l| l.official_corners == tabela),
                "pista {pista}, em {pistas:?}"
            );
            let n: Vec<u8> = closed[1].corners.iter().map(|m| m.corner).collect();
            assert_eq!(&n, if tabela { &oficiais } else { &da_app }, "{pistas:?}");
        }
    }
}

/// F1 25 com o mesmo botão nas duas fontes (lido do volante e UDP Action 1 no jogo): uma
/// pressão conta uma vez.
#[test]
fn the_same_button_on_both_sources_counts_once() {
    let mut p = Pipeline::new(LiveHub::new(), DriverPrefs::default(), 25);
    p.on_datagram(&session(0, 30), 0);
    p.said.push(Said {
        key: String::new(),
        lap: 1,
        distance_m: 0.0,
        corner: None,
        text: "olá".into(),
        conversa: false,
        passou: false,
        topic: None,
        obrigatoria: false,
        later_m: None,
    });
    p.set_talk_source(TalkSource::Wheel);
    // Toque: o evento do jogo chega um pouco depois do volante.
    p.on_wheel_button(true, 1_000);
    p.on_datagram(&buttons_event(ACTION1), 1_020);
    p.on_wheel_button(false, 1_100);
    p.on_datagram(&buttons_event(0), 1_120);
    assert_eq!(p.take_talk_events(), vec![PttEvent::Repeat]);
    // Pergunta: o "largar" do jogo não a acaba a meio nem a abre outra vez.
    p.on_datagram(&buttons_event(ACTION1), 5_000);
    p.on_wheel_button(true, 5_010);
    p.tick_wheel_button(5_500);
    p.on_datagram(&buttons_event(0), 6_000);
    assert!(p.talk_pressed());
    p.on_wheel_button(false, 7_010);
    assert_eq!(
        p.take_talk_events(),
        vec![PttEvent::TalkStart, PttEvent::TalkEnd { held_ms: 2_000 }]
    );
    // Só a UDP Action (outro botão no jogo): não conta com o volante escolhido.
    p.on_datagram(&buttons_event(ACTION1), 9_000);
    assert!(!p.talk_pressed());
}

/// Sem botão do volante (ou com ele desligado) volta a contar a UDP Action, e nada fica
/// preso ao trocar de fonte; enquanto se escolhe o botão, nenhuma conta.
#[test]
fn changing_the_talk_source_never_leaves_the_driver_talking() {
    let mut p = Pipeline::new(LiveHub::new(), DriverPrefs::default(), 25);
    p.on_datagram(&session(0, 30), 0);
    // Sem botão escolhido: a UDP Action como sempre; o volante não conta.
    p.on_wheel_button(true, 100);
    assert!(!p.talk_pressed());
    p.on_datagram(&buttons_event(ACTION1), 200);
    assert!(p.talk_pressed());
    // O piloto vai escolher o botão com a UDP Action carregada.
    p.set_talk_source(TalkSource::Choosing);
    assert!(!p.talk_pressed() && !p.snapshot().listening);
    p.on_datagram(&buttons_event(ACTION1), 300);
    p.on_wheel_button(true, 300);
    p.on_datagram(&lap_data(1, 10.0, 100, 0), 1_000);
    assert!(!p.talk_pressed());
    // Escolhido; a falar, o volante desliga-se: larga-se e passa a contar a UDP Action.
    p.set_talk_source(TalkSource::Wheel);
    p.take_talk_events();
    p.on_wheel_button(true, 2_000);
    p.tick_wheel_button(2_500);
    assert!(p.snapshot().listening);
    p.on_wheel_button(false, 3_000);
    p.set_talk_source(TalkSource::UdpAction);
    assert!(!p.talk_pressed() && !p.snapshot().listening);
    assert_eq!(
        p.take_talk_events(),
        vec![PttEvent::TalkStart, PttEvent::TalkEnd { held_ms: 1_000 }]
    );
    p.on_datagram(&buttons_event(ACTION1), 4_000);
    assert!(p.talk_pressed());
    // Outro jogo com a UDP Action carregada: o "largar" já não chega.
    p.set_source(Source {
        game: Game::IRacing,
        track: None,
        car: None,
    });
    assert!(!p.talk_pressed());
    // Com o volante, mudar de jogo não corta a pergunta: o "largar" chega na mesma.
    p.set_talk_source(TalkSource::Wheel);
    p.on_wheel_button(true, 5_000);
    p.set_source(Source::default());
    assert!(p.talk_pressed());
    p.on_wheel_button(false, 7_000);
    assert!(!p.talk_pressed());
}
