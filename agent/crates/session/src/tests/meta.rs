//! A passagem na meta no F1 25: o tempo oficial de cada volta, venha ele de onde vier, e o que
//! fica apontado nos registos quando falta.

use super::*;
use drivingai_telemetry_f1::{
    LapHistory, MAX_HISTORY_LAPS, MAX_HISTORY_STINTS, PacketSessionHistory, TyreStint,
};

/// O F1 25 na volta 1 (1000 m a 16 ms/m, 16 000 ms), com um último pacote ainda com o número
/// dela: `(distância, relógio)`.
fn volta_1_com_um_pacote_a_mais(d: f32, relogio_ms: u32) -> F1SessionTracker {
    let mut tr = F1SessionTracker::new();
    tr.set_prompt_lap_times(true);
    tr.push(&session(1000, UID));
    full_lap(&mut tr, 1, 1000.0, 16.0, 0, None);
    tr.push(&lap_data(1, d, relogio_ms, false, 0));
    tr
}

#[test]
fn a_packet_past_the_line_does_not_lose_the_official_time() {
    // Lido já depois da meta (para lá dos 1000 m), ou com o relógio uns ms adiantado.
    for (d, relogio) in [(1000.7, 16_011), (999.9, 16_006), (1001.5, 16_024)] {
        let mut tr = volta_1_com_um_pacote_a_mais(d, relogio);
        let lap = tr
            .push(&lap_data(2, 1.5, 20, false, 16_000))
            .unwrap_or_else(|| panic!("{d} m, {relogio} ms: a volta fecha logo"))
            .clone();
        assert_eq!((lap.time_ms, lap.time_estimated), (16_000, false));
        assert!(lap.is_complete());
        assert!(lap.samples().iter().all(|s| s.time_ms <= 16_000));
        assert!(lap.measured_microsectors_ms(24).is_some());
    }
}

#[test]
fn a_last_lap_time_far_below_the_clock_is_never_the_official_one() {
    // 300 ms abaixo do relógio da última amostra: não é desta volta, fica a estimativa.
    let mut tr = volta_1_com_um_pacote_a_mais(1000.7, 16_011);
    let mut closed = None;
    for i in 0..400u32 {
        if let Some(l) = tr.push(&lap_data(2, i as f32, i * 16, false, 15_711)) {
            closed = Some(l.clone());
            break;
        }
    }
    let lap = closed.expect("fecha na mesma, sem tempo oficial");
    assert!(lap.time_estimated);
    assert_ne!(lap.time_ms, 15_711);
}

/// A volta 1 (1000 m) com o estado do piloto e das boxes a meio, numa sessão do tipo dado.
fn volta_com_estado(session_type: u8, driver_status: u8, pit_status: u8) -> Lap {
    let mut tr = F1SessionTracker::new();
    let Packet::Session(mut s) = session(1000, UID) else {
        unreachable!()
    };
    s.session_type = session_type;
    tr.push(&Packet::Session(s));
    for mut p in stretch(1, 0, 1000, 0, |_| false) {
        if let Packet::LapData(l) = &mut p
            && (400.0..600.0).contains(&l.cars[0].lap_distance_m)
        {
            l.cars[0].driver_status = driver_status;
            l.cars[0].pit_status = pit_status;
        }
        tr.push(&p);
    }
    tr.push(&lap_data(2, 0.0, 0, false, 16_001))
        .expect("fecha")
        .clone()
}

#[test]
fn in_a_race_only_the_pit_lane_or_the_garage_make_a_pit_lap() {
    // Corrida: "volta de entrada" (2) ou "de saída" (3) sem passar pelo pit lane é uma volta
    // normal (o jogo pode dizê-lo com a paragem pedida).
    for status in [2, 3] {
        let l = volta_com_estado(15, status, 0);
        assert!(!l.pit && l.usable(), "estado {status} em corrida");
    }
    assert!(volta_com_estado(15, 2, 1).pit, "no pit lane");
    assert!(volta_com_estado(15, 0, 0).pit, "na garagem");
    // Treinos e qualificação: as voltas de entrada e de saída não contam.
    for (tipo, status) in [(1, 2), (1, 3), (5, 2), (5, 3)] {
        assert!(volta_com_estado(tipo, status, 0).pit, "{tipo} {status}");
    }
}

#[test]
fn after_a_flashback_no_sample_carries_the_telemetry_of_before() {
    // O jogo manda o Lap Data antes do Car Telemetry do mesmo quadro.
    let mut tr = F1SessionTracker::new();
    tr.push(&session(1000, UID));
    let quadro = |tr: &mut F1SessionTracker, d: u32, kmh: u16| {
        tr.push(&lap_data(1, d as f32, d * 16, false, 0));
        tr.push(&telemetry(kmh, 5));
    };
    for d in 0..600 {
        quadro(&mut tr, d, 250);
    }
    // Batida: quase parado aos 600 m; flashback para os 500.
    for d in 600..605 {
        quadro(&mut tr, d, 35);
    }
    for d in 500..1000 {
        quadro(&mut tr, d, 250);
    }
    let lap = tr.push(&lap_data(2, 0.0, 0, false, 16_000)).unwrap();
    assert_eq!(lap.flashbacks, 1);
    let lento: Vec<f32> = lap
        .samples()
        .iter()
        .skip(1)
        .filter(|s| s.speed_kmh < 200.0)
        .map(|s| s.distance_m)
        .collect();
    assert_eq!(lento, Vec::<f32>::new(), "velocidade da batida na volta");
    // O mesmo ao voltar para a volta anterior.
    let mut tr = F1SessionTracker::new();
    tr.push(&session(1000, UID));
    for d in 0..1000 {
        quadro(&mut tr, d, 250);
    }
    tr.push(&lap_data(2, 0.0, 0, false, 16_000));
    tr.push(&telemetry(35, 1));
    for d in 900..1000 {
        quadro(&mut tr, d, 250);
    }
    let lap = tr.push(&lap_data(2, 0.0, 0, false, 16_010)).unwrap();
    assert!(lap.samples().iter().skip(1).all(|s| s.speed_kmh > 200.0));
}

/// O histórico do carro `car`: as voltas com tempo `times` e, se `running`, mais uma a decorrer
/// (com um tempo já a contar, para se ver que nunca é usado).
pub(super) fn history(car: u8, times: &[u32], running: bool) -> Packet {
    let mut laps = [LapHistory::default(); MAX_HISTORY_LAPS];
    for (l, &t) in laps.iter_mut().zip(times) {
        *l = LapHistory {
            time_ms: t,
            sector1_ms: t / 3,
            sector2_ms: t / 3,
            sector3_ms: t - 2 * (t / 3),
            valid_flags: 0x0F,
        };
    }
    if running {
        laps[times.len()].time_ms = 16_500;
        laps[times.len()].sector1_ms = 5_000;
    }
    Packet::SessionHistory(Box::new(PacketSessionHistory {
        header: header(11, UID),
        car_idx: car,
        num_laps: times.len() as u8 + u8::from(running),
        num_tyre_stints: 0,
        laps,
        stints: [TyreStint::default(); MAX_HISTORY_STINTS],
    }))
}

/// Duas voltas a 16 ms/m (16 000 ms); na segunda o jogo não muda a "última volta". Devolve o
/// tracker com a volta 2 à espera do tempo, `n` pacotes (16 ms cada) depois da meta.
fn volta_2_sem_tempo(prompt: bool, n: u32) -> F1SessionTracker {
    let mut tr = F1SessionTracker::new();
    tr.set_prompt_lap_times(prompt);
    // A sessão que começa não esquece o que se sabe do jogo.
    tr.push(&session(1000, UID + 1));
    tr.push(&session(1000, UID));
    tr.push(&telemetry(225, 6));
    full_lap(&mut tr, 1, 1000.0, 16.0, 0, None);
    tr.push(&lap_data(2, 0.0, 0, false, 16_000));
    full_lap(&mut tr, 2, 1000.0, 16.0, 16_000, None);
    espera(&mut tr, 0..n);
    tr
}

/// Pacotes da volta 3 com a "última volta" ainda a da volta 1.
fn espera(tr: &mut F1SessionTracker, pacotes: std::ops::Range<u32>) {
    for i in pacotes {
        tr.push(&lap_data(3, i as f32, i * 16, false, 16_000));
    }
}

pub(super) fn ultima(tr: &F1SessionTracker) -> (u8, u32, bool) {
    let l = tr.laps().laps().last().expect("volta");
    (l.number, l.time_ms, l.time_estimated)
}

fn notas(tr: &mut F1SessionTracker) -> Vec<String> {
    std::iter::from_fn(|| tr.take_note()).collect()
}

#[test]
fn a_lap_with_the_previous_time_is_official_only_if_the_history_says_so() {
    // O mesmo tempo ao milésimo: a "última volta" não muda, mas o histórico diz qual foi.
    let mut tr = volta_2_sem_tempo(true, 30);
    assert_eq!(ultima(&tr).0, 1, "à espera");
    let l = tr
        .push(&history(0, &[16_000, 16_000], true))
        .expect("fecha com o tempo do histórico");
    assert_eq!((l.number, l.time_ms, l.time_estimated), (2, 16_000, false));
    // Sem histórico não se sabe se é o tempo dela ou o antigo: fica a estimativa, marcada.
    for prompt in [true, false] {
        let tr = volta_2_sem_tempo(prompt, LAP_TIME_MAX_WAIT_PACKETS);
        assert_eq!((ultima(&tr).0, ultima(&tr).2), (2, true), "{prompt}");
    }
}

#[test]
fn the_history_is_only_read_for_the_lap_that_waits_for_its_time() {
    let mut tr = volta_2_sem_tempo(true, 30);
    // De outro carro; sem a volta 2 acabada; com um tempo impossível para ela.
    for h in [
        history(1, &[15_990, 15_991], true),
        history(0, &[16_000], true),
        history(0, &[16_000, 15_000], true),
    ] {
        assert!(tr.push(&h).is_none());
        assert_eq!(ultima(&tr).0, 1, "a volta 2 continua à espera");
    }
    // Sem a volta seguinte no histórico, o tempo só vale quando se repete.
    assert!(tr.push(&history(0, &[16_000, 15_990], false)).is_none());
    assert!(tr.push(&history(0, &[16_000, 15_998], false)).is_none());
    let l = tr.push(&history(0, &[16_000, 15_998], false)).unwrap();
    assert_eq!((l.number, l.time_ms, l.time_estimated), (2, 15_998, false));
    // Já tem o tempo: o histórico não mexe em mais nada.
    assert!(tr.push(&history(0, &[15_000, 15_500], true)).is_none());
    assert_eq!(ultima(&tr), (2, 15_998, false));
    assert_eq!(tr.take_completed(), None);
    // Nos outros jogos não há histórico.
    let mut tr = volta_2_sem_tempo(false, 30);
    assert!(tr.push(&history(0, &[16_000, 15_998], true)).is_none());
}

#[test]
fn the_official_time_is_waited_for_and_can_still_come_later() {
    // 1,6 s depois da meta (100 pacotes): ainda a tempo.
    let mut tr = volta_2_sem_tempo(true, 100);
    assert_eq!(ultima(&tr).0, 1, "à espera");
    let l = tr.push(&lap_data(3, 101.0, 1_616, false, 16_005)).unwrap();
    assert_eq!((l.number, l.time_ms, l.time_estimated), (2, 16_005, false));
    // Aos 3 s fecha com uma estimativa; o tempo oficial que chegue depois completa-a.
    let tarde: [Packet; 2] = [
        lap_data(3, 260.0, 4_160, false, 16_005),
        history(0, &[16_000, 16_005], true),
    ];
    for p in tarde {
        let mut tr = volta_2_sem_tempo(true, 200);
        assert_eq!((ultima(&tr).0, ultima(&tr).2), (2, true));
        assert_eq!(tr.take_completed(), None);
        assert!(tr.push(&p).is_none(), "não fecha outra vez");
        assert_eq!(tr.take_completed(), Some(2));
        assert_eq!(tr.take_completed(), None, "uma só vez");
        assert_eq!(ultima(&tr), (2, 16_005, false));
        assert_eq!(tr.laps().laps().len(), 2);
    }
    // Já na segunda metade da volta 3, a "última volta" podia ser a dela.
    let mut tr = volta_2_sem_tempo(true, 200);
    tr.push(&lap_data(3, 700.0, 11_200, false, 16_005));
    assert_eq!(tr.take_completed(), None);
    assert!(ultima(&tr).2);
}

#[test]
fn in_the_other_games_a_late_official_time_also_completes_the_lap() {
    // iRacing, ACC e LMU: espera-se o mesmo de sempre (cerca de 1 s) e fecha com a estimativa,
    // que não é a melhor volta de ninguém.
    let mut tr = volta_2_sem_tempo(false, LAP_TIME_WAIT_PACKETS - 1);
    assert_eq!(ultima(&tr).0, 1, "à espera");
    espera(&mut tr, 59..90);
    assert_eq!((ultima(&tr).0, ultima(&tr).2), (2, true));
    // O tempo que chega 1,5 s depois da meta é o dela.
    assert!(
        tr.push(&lap_data(3, 90.0, 1_440, false, 15_990)).is_none(),
        "não fecha outra vez"
    );
    assert_eq!(tr.take_completed(), Some(2));
    assert_eq!(ultima(&tr), (2, 15_990, false));
    assert_eq!(tr.laps().best_lap().map(|l| l.number), Some(2));
    // Um tempo que não pode ser o desta volta, ou já na segunda metade da seguinte, não serve.
    for (d, ms) in [(90.0, 15_900), (90.0, 0), (700.0, 15_990)] {
        let mut tr = volta_2_sem_tempo(false, 90);
        tr.push(&lap_data(3, d, 11_200, false, ms));
        assert_eq!((tr.take_completed(), ultima(&tr).2), (None, true));
    }
}

/// A volta 3 desde os `de` metros até à meta, com a "última volta" ainda a da volta 1.
fn acaba_volta_3(tr: &mut F1SessionTracker, de: u32) {
    for d in de..1000 {
        tr.push(&lap_data(3, d as f32, d * 16, false, 16_000));
    }
}

#[test]
fn the_time_of_the_next_lap_never_completes_the_one_that_stayed_estimated() {
    // A volta 2 ficou sem tempo. No fim da 3, a distância passa a zero (ou a "não se sabe") e a
    // "última volta" já é a da 3, mas o número ainda não mudou.
    for prompt in [true, false] {
        for (d, relogio) in [(0.0, 0), (0.3, 16_005), (-1.0, 0), (-1.0, 16_005)] {
            for pacotes in 1..=3 {
                // Com a volta 3 toda, e com pacotes perdidos dos 400 m até à meta.
                for vista in [1000, 400] {
                    let mut tr = volta_2_sem_tempo(prompt, 300);
                    for m in 300..vista {
                        tr.push(&lap_data(3, m as f32, m * 16, false, 16_000));
                    }
                    for i in 0..pacotes {
                        let m = if d < 0.0 { d } else { d + i as f32 };
                        tr.push(&lap_data(3, m, relogio + i * 16, false, 15_990));
                    }
                    for i in 0..400 {
                        tr.push(&lap_data(4, i as f32, i * 16, false, 15_990));
                    }
                    let caso = format!("{prompt}: {pacotes} pacotes aos {d} m, vista até {vista}");
                    let volta_2 = &tr.laps().laps()[1];
                    assert_eq!((volta_2.number, volta_2.time_ms), (2, 16_000), "{caso}");
                    assert!(volta_2.time_estimated, "{caso}");
                    assert_eq!(tr.take_completed(), None, "{caso}");
                }
            }
        }
    }
    // Um pacote sem distância logo a seguir à meta não impede o tempo de a completar depois.
    let mut tr = volta_2_sem_tempo(false, 90);
    tr.push(&lap_data(3, -1.0, 1_440, false, 15_990));
    assert_eq!(tr.take_completed(), None);
    tr.push(&lap_data(3, 91.0, 1_456, false, 15_990));
    assert_eq!(tr.take_completed(), Some(2));
}

#[test]
fn a_lap_cut_short_never_gets_the_time_of_the_lap_before() {
    // A volta 2 à espera do tempo e a 3 com poucos metros (reboque para as boxes, reinício): o
    // tempo da 2 só aparece já na volta 4.
    for prompt in [true, false] {
        for (metros, atraso) in [(6, 1), (6, 30), (6, 90), (6, 250), (200, 1), (200, 90)] {
            let mut tr = volta_2_sem_tempo(prompt, 5);
            espera(&mut tr, 5..metros);
            for i in 0..400 {
                let ultima_volta = if i < atraso { 16_000 } else { 16_004 };
                tr.push(&lap_data(4, i as f32, i * 16, false, ultima_volta));
            }
            let caso = format!("{prompt}: {metros} m, tempo {atraso} pacotes depois");
            assert_eq!(ultima(&tr).0, 3, "{caso}");
            assert!(ultima(&tr).2, "{caso}: {:?}", ultima(&tr));
            assert_eq!(tr.take_completed(), None, "{caso}");
        }
    }
    // F1 25: o histórico já deu o tempo da 2, mas a "última volta" só o mostra na volta 4.
    let mut tr = volta_2_sem_tempo(true, 5);
    tr.push(&history(0, &[16_000, 16_004], true));
    assert_eq!(ultima(&tr), (2, 16_004, false));
    tr.push(&lap_data(4, 0.0, 0, false, 16_000));
    for i in 1..400 {
        tr.push(&lap_data(4, i as f32, i * 16, false, 16_004));
    }
    assert_eq!((ultima(&tr).0, ultima(&tr).2), (3, true));
    // Duas voltas curtas seguidas: o tempo da 3 (1,4 s) só aparece na 5, depois de a 4 acabar.
    let mut tr = volta_2_sem_tempo(false, 85);
    for i in 0..10 {
        tr.push(&lap_data(4, i as f32, i * 16, false, 16_000));
    }
    for i in 0..200 {
        tr.push(&lap_data(5, i as f32, i * 16, false, 1_376));
    }
    assert_eq!((ultima(&tr).0, ultima(&tr).2), (4, true));
    // Uma volta inteira a seguir a uma sem tempo recebe o dela, como sempre.
    for prompt in [true, false] {
        let mut tr = volta_2_sem_tempo(prompt, 300);
        acaba_volta_3(&mut tr, 300);
        let l = tr.push(&lap_data(4, 0.0, 0, false, 15_990)).unwrap();
        assert_eq!((l.number, l.time_ms, l.time_estimated), (3, 15_990, false));
    }
}

#[test]
fn a_lap_that_starts_in_the_second_half_keeps_the_games_flag() {
    // Da volta 2 para o fim da 3 (reboque para as boxes): a volta acaba em poucos pacotes.
    for (anulada, onde) in [(true, Some(0.0)), (false, None)] {
        let mut tr = F1SessionTracker::new();
        tr.push(&session(1000, UID));
        full_lap(&mut tr, 1, 1000.0, 16.0, 0, None);
        for d in 0..100 {
            tr.push(&lap_data(2, d as f32, d * 16, false, 16_000));
        }
        for i in 0..30 {
            tr.push(&lap_data(3, 970.0 + i as f32, i * 16, anulada, 16_000));
        }
        for i in 0..200 {
            tr.push(&lap_data(4, i as f32, i * 16, false, 16_000));
        }
        let l = tr.laps().laps().last().unwrap();
        assert_eq!((l.number, l.valid), (3, !anulada));
        assert_eq!(l.invalidated_m, onde);
        assert!(l.time_estimated);
    }
}

#[test]
fn a_last_lap_of_zero_is_never_an_official_time() {
    // Uma volta sem nenhuma amostra, com a "última volta" a zero ("não há tempo").
    let mut tr = F1SessionTracker::new();
    tr.push(&session(1000, UID));
    full_lap(&mut tr, 1, 1000.0, 16.0, 0, None);
    tr.push(&lap_data(2, 0.0, 0, false, 16_000));
    for i in 0..10 {
        tr.push(&lap_data(3, 990.0, i * 16, false, 16_000));
    }
    for i in 0..200 {
        tr.push(&lap_data(4, i as f32, i * 16, false, 0));
    }
    let l = tr.laps().laps().last().unwrap();
    assert_eq!((l.number, l.time_estimated), (3, true));
}

#[test]
fn a_last_lap_time_that_changes_just_before_the_line_is_this_lap() {
    let mut tr = F1SessionTracker::new();
    tr.set_prompt_lap_times(true);
    tr.push(&session(1000, UID));
    full_lap(&mut tr, 1, 1000.0, 16.0, 0, None);
    // O tempo novo vem um pacote antes do número da volta.
    tr.push(&lap_data(1, 999.5, 15_992, false, 16_000));
    let l = tr.push(&lap_data(2, 0.0, 0, false, 16_000)).unwrap();
    assert_eq!((l.number, l.time_ms, l.time_estimated), (1, 16_000, false));
}

#[test]
fn a_flashback_across_the_line_never_closes_the_lap_it_erases() {
    // 100 pacotes depois da meta, com a volta 2 ainda à espera do tempo, volta-se atrás dela.
    let mut tr = volta_2_sem_tempo(true, 100);
    assert!(
        tr.push(&lap_data(2, 900.0, 14_400, false, 16_000))
            .is_none()
    );
    assert_eq!(ultima(&tr), (1, 16_000, false));
    assert!(tr.push(&history(0, &[16_000, 16_003], true)).is_none());
    full_lap_from(&mut tr, 2, 901.0, 16_000);
    let l = tr.push(&lap_data(3, 0.0, 0, false, 16_020)).unwrap();
    assert_eq!((l.number, l.time_ms, l.flashbacks), (2, 16_020, 1));
}

/// O resto da volta `lap` desde os `from` metros.
fn full_lap_from(tr: &mut F1SessionTracker, lap: u8, from: f32, last: u32) {
    let mut d = from;
    while d < 1000.0 {
        tr.push(&lap_data(lap, d, (d * 16.0) as u32, false, last));
        d += 1.0;
    }
}

#[test]
fn a_whole_lap_lost_in_the_network_never_gives_its_time_to_the_one_before() {
    let mut tr = volta_2_sem_tempo(true, 30);
    // Falta a volta 3 inteira: a "última volta" já é a dela.
    tr.push(&lap_data(4, 10.0, 160, false, 16_700));
    let v: Vec<_> = tr
        .laps()
        .laps()
        .iter()
        .map(|l| (l.number, l.time_estimated))
        .collect();
    assert_eq!(v[1], (2, true), "{v:?}");
    assert!(
        tr.laps()
            .laps()
            .iter()
            .all(|l| l.number != 2 || l.time_ms != 16_700)
    );
}

#[test]
fn the_waiting_lap_closes_when_the_session_ends() {
    let mut tr = volta_2_sem_tempo(true, 5);
    let l = tr.close_pending().expect("a volta 2 fecha");
    assert_eq!((l.number, l.time_estimated), (2, true));
    assert!(tr.close_pending().is_none());
    // O jogo ainda manda os históricos todos a seguir à classificação.
    tr.push(&history(0, &[16_000, 16_002], false));
    tr.push(&history(0, &[16_000, 16_002], false));
    assert_eq!(tr.take_completed(), Some(2));
    assert_eq!(ultima(&tr), (2, 16_002, false));
    // Nos outros jogos o tempo ainda chega depois do fim da sessão: continua à espera.
    let mut tr = volta_2_sem_tempo(false, 5);
    assert!(tr.close_pending().is_none());
    let l = tr.push(&lap_data(3, 6.0, 96, false, 16_003)).unwrap();
    assert_eq!((l.number, l.time_ms, l.time_estimated), (2, 16_003, false));
}

#[test]
fn a_jump_in_the_lap_number_never_loses_the_lap_that_waits_for_its_time() {
    // O número salta da volta 3 para a 5 logo a seguir à meta (o jogo voltou às boxes, ou
    // perderam-se pacotes): a volta 2 sai nesse pacote, marcada como estimada.
    let salta = |prompt: bool, ultima_volta: u32| {
        let mut tr = volta_2_sem_tempo(prompt, 5);
        let l = tr
            .push(&lap_data(5, 6.0, 96, false, ultima_volta))
            .expect("a volta 2 fecha já");
        assert_eq!((l.number, l.time_estimated), (2, true));
        tr
    };
    for prompt in [true, false] {
        // O tempo dela chega depois do salto.
        let mut tr = salta(prompt, 16_000);
        assert!(tr.push(&lap_data(5, 20.0, 320, false, 16_004)).is_none());
        assert_eq!(tr.take_completed(), Some(2));
        assert_eq!(ultima(&tr), (2, 16_004, false));
        // Com a "última volta" já outra no próprio salto, pode ser a de uma volta que não se viu.
        let mut tr = salta(prompt, 16_700);
        tr.push(&lap_data(5, 20.0, 320, false, 16_700));
        tr.push(&lap_data(5, 21.0, 336, false, 16_800));
        assert_eq!((tr.take_completed(), ultima(&tr).2), (None, true));
        // A volta seguinte fecha sozinha, no pacote dela.
        for d in 22..1000 {
            assert!(
                tr.push(&lap_data(5, d as f32, d * 16, false, 16_700))
                    .is_none()
            );
        }
        let l = tr.push(&lap_data(6, 0.0, 0, false, 16_005)).unwrap();
        assert_eq!((l.number, l.time_ms, l.time_estimated), (5, 16_005, false));
    }
    // Salto já a meio da volta 3, com a 2 fechada há muito: o tempo que aparecer a seguir pode ser
    // o da 3 (rebocada para as boxes), nunca o da 2.
    for prompt in [true, false] {
        let mut tr = volta_2_sem_tempo(prompt, 900);
        assert_eq!(ultima(&tr), (2, 16_000, true));
        tr.push(&lap_data(5, 6.0, 96, false, 16_000));
        tr.push(&lap_data(5, 20.0, 320, false, 95_000));
        assert_eq!(
            (tr.take_completed(), ultima(&tr)),
            (None, (2, 16_000, true))
        );
    }
    // No F1 25, o histórico diz o tempo de cada volta pelo número: serve mesmo depois do salto.
    let mut tr = salta(true, 16_700);
    tr.push(&history(0, &[16_000, 16_004, 16_500, 16_700], true));
    assert_eq!(tr.take_completed(), Some(2));
    assert_eq!(ultima(&tr), (2, 16_004, false));
}

#[test]
fn two_laps_never_close_in_the_same_packet() {
    // Da volta 3 só chegaram os primeiros pacotes e o último (o resto perdeu-se), com a 2 ainda à
    // espera do tempo: só se devolve uma volta por pacote, e nenhuma se perde.
    for prompt in [true, false] {
        let mut tr = volta_2_sem_tempo(prompt, 5);
        tr.push(&lap_data(3, 999.0, 15_984, false, 16_000));
        let mut saem = Vec::new();
        for (n, d) in [(4, 1), (4, 2), (4, 3)] {
            let l = tr.push(&lap_data(n, d as f32, d * 16, false, 16_300));
            saem.extend(l.map(|l| (l.number, l.time_estimated)));
        }
        assert_eq!(saem, [(2, true), (3, false)], "{prompt}");
    }
}

#[test]
fn the_first_packet_of_a_lap_with_the_old_distance_does_not_cost_the_samples() {
    // O número da volta muda, mas a distância (e às vezes o relógio) ainda é a do fim da volta.
    for (n, d, relogio) in [
        (1, 999.5, 0),
        (3, 999.9, 20),
        (1, 999.5, 15_995),
        (1, 0.5, 15_995),
    ] {
        for prompt in [true, false] {
            let mut tr = F1SessionTracker::new();
            tr.set_prompt_lap_times(prompt);
            tr.push(&session(1000, UID));
            full_lap(&mut tr, 1, 1000.0, 16.0, 0, None);
            for _ in 0..n {
                tr.push(&lap_data(2, d, relogio, false, 16_000));
            }
            for i in 1..1000 {
                tr.push(&lap_data(2, i as f32, i * 16, false, 16_000));
            }
            assert_eq!(tr.take_flashback(), None, "não houve flashback nenhum");
            let l = tr.push(&lap_data(3, 0.0, 0, false, 16_002)).unwrap();
            let caso = format!("{n} pacotes aos {d} m e {relogio} ms");
            assert_eq!((l.time_ms, l.time_estimated), (16_002, false), "{caso}");
            assert!(l.samples().len() >= 999, "{caso}: {}", l.samples().len());
            assert!(l.measured_microsectors_ms(24).is_some(), "{caso}");
            assert!(l.valid && l.flashbacks == 0);
        }
    }
    // Uma volta anulada na última curva já começa anulada, mesmo com esse pacote.
    let mut tr = F1SessionTracker::new();
    tr.push(&session(1000, UID));
    full_lap(&mut tr, 1, 1000.0, 16.0, 0, Some(900.0));
    tr.push(&lap_data(2, 999.5, 0, true, 16_000));
    for i in 1..1000 {
        tr.push(&lap_data(2, i as f32, i * 16, true, 16_000));
    }
    let l = tr.push(&lap_data(3, 0.0, 0, false, 16_002)).unwrap();
    assert_eq!((l.valid, l.invalidated_m), (false, Some(0.0)));
}

#[test]
fn the_notes_say_how_many_samples_a_lap_without_microsectors_had() {
    let mut tr = F1SessionTracker::new();
    tr.set_prompt_lap_times(true);
    tr.push(&session(1000, UID));
    full_lap(&mut tr, 1, 1000.0, 16.0, 0, None);
    tr.push(&lap_data(2, 0.0, 0, false, 16_000));
    assert_eq!(notas(&mut tr), Vec::<String>::new(), "com microssetores");
    // Pacotes perdidos dos 300 aos 700 m.
    for d in (1..300).chain(700..1000) {
        tr.push(&lap_data(2, d as f32, d * 16, false, 16_000));
    }
    tr.push(&lap_data(3, 0.0, 0, false, 16_002));
    assert_eq!(
        notas(&mut tr),
        [
            "volta 2 sem microssetores: 600 amostras aproveitadas de 600, dos 0.0 aos 999.0 m de \
             1000, a maior falha com 401 m; boxes: não"
        ]
    );
}

#[test]
fn the_notes_say_what_was_missing_in_each_lap_without_a_time() {
    let mut tr = volta_2_sem_tempo(true, 100);
    assert_eq!(notas(&mut tr), Vec::<String>::new(), "tudo certo até aqui");
    tr.push(&history(0, &[16_000], true));
    espera(&mut tr, 100..200);
    let n = notas(&mut tr);
    assert_eq!(n.len(), 1, "{n:?}");
    for parte in [
        "volta 2 sem tempo oficial",
        "era 16000 ms e ficou 16000 ms",
        "1000 amostras, a última aos 15984 ms e 999.0 m de 1000",
        "histórico: 2 voltas, sem o tempo desta",
    ] {
        assert!(n[0].contains(parte), "falta \"{parte}\": {}", n[0]);
    }
    assert!(n[0].chars().count() < 400, "cabe numa linha dos registos");
    // O tempo que chega tarde, o relógio à frente e o estado do piloto também ficam.
    tr.push(&history(0, &[16_000, 16_005], true));
    assert!(notas(&mut tr)[0].contains("16005 ms do histórico da sessão, já depois de fechada"));
    let mut tr = volta_1_com_um_pacote_a_mais(1000.7, 16_011);
    tr.push(&lap_data(2, 1.5, 20, false, 16_000));
    assert!(
        notas(&mut tr)[0]
            .contains("16000 ms da última volta do jogo (última amostra aos 16011 ms e 1000.7 m")
    );
    for i in 0..20u8 {
        let mut p = lap_data(2, 2.0 + f32::from(i), 40, false, 16_000);
        if let Packet::LapData(l) = &mut p {
            l.cars[0].driver_status = 2 + (i % 2) * 2;
        }
        tr.push(&p);
    }
    let n = notas(&mut tr);
    assert_eq!(n.len(), usize::from(MAX_STATUS_NOTES), "poucas por volta");
    assert_eq!(
        n[0],
        "volta 2 aos 2 m: estado do piloto 4 para 2, boxes 0 para 0"
    );
    // Nos outros jogos não há notas.
    let mut tr = volta_2_sem_tempo(false, 200);
    assert_eq!(notas(&mut tr), Vec::<String>::new());
}
