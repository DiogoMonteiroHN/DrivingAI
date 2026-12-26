//! A mesma travagem tem um só número em toda a sessão, na voz, no mapa e nas medidas que seguem
//! para a cloud. **Tudo inventado:** numa pista com tabela (a de Sakhir), a terceira travagem apanha
//! duas curvas oficiais seguidas, a 6 (1892 m) e a 7 (2014 m), com o ponto mais lento ora perto de
//! uma, ora perto da outra.

use super::*;

/// As curvas de [`SAKHIR`] com o ponto mais lento da terceira travagem em `m` metros.
fn lento_em(m: f32) -> Curvas8 {
    let mut c = SAKHIR;
    c[2].0 = m;
    c
}
const NA_6: f32 = 1880.0;
const NA_7: f32 = 2000.0;

/// O mesmo com mais velocidade no meio das duas primeiras: uma volta mais rápida.
fn rapida(mut c: Curvas8, mais: f32) -> Curvas8 {
    c[0].1 += mais;
    c[1].1 += mais;
    c
}

/// Os números de uma volta medida, com `n` na terceira travagem.
fn com(n: u8) -> Vec<u8> {
    vec![1, 4, n, 8, 10, 11, 13, 14]
}

/// Voltas nesta pista (o comprimento é sempre o mesmo) com este tempo do jogo; a que leva `true`
/// é anulada. Devolve a hora e o tempo da última volta.
fn anda(
    p: &mut Pipeline,
    pista: i8,
    tempo: u8,
    primeira: u8,
    voltas: &[(Curvas8, bool)],
    (mut now, mut last): (u64, u32),
) -> (u64, u32) {
    let mut s = session_at(pista, SAKHIR_LEN);
    s[29] = tempo;
    p.on_datagram(&s, now + 5);
    now += 10;
    for (i, (c, falta)) in voltas.iter().enumerate() {
        let (packets, t) = lap_of(SAKHIR_LEN, primeira + i as u8, c, last, now);
        for (ts, b) in packets {
            let falta = *falta && dist_of(&b).is_some_and(|d| d > 700.0);
            p.on_datagram(&if falta { anulada(b) } else { b }, ts);
            now = ts;
        }
        last = t + i as u32;
    }
    let seguinte = primeira + voltas.len() as u8;
    p.on_datagram(&lap_data(seguinte, 0.0, 0, last), now + 20);
    (now + 20, last)
}

fn novo() -> Pipeline {
    Pipeline::new(LiveHub::new(), DriverPrefs::default(), 25)
}

#[test]
fn the_same_braking_has_one_number_in_the_measures_the_map_and_the_voice() {
    for (antes, depois, n) in [(NA_7, NA_6, 7), (NA_6, NA_7, 6)] {
        let nova = rapida(lento_em(depois), 15.0);
        let mut perde = nova;
        perde[2].3 = 14.0;
        let (p, hub, closed) = run_sakhir(3, &[lento_em(antes), nova, perde, nova]);
        assert!(closed[1].lap.time_ms < closed[0].lap.time_ms);
        for v in [&closed[0], &closed[2], &closed[3]] {
            assert_eq!(numeros(&v.corners), com(n), "volta {}", v.lap.number);
        }
        // A volta 2 ainda se compara com a referência de antes.
        assert!(closed[1].corners.iter().all(|m| com(n).contains(&m.corner)));
        // A voz: a travagem em que perde é a mesma, com o mesmo número.
        let outro = if n == 6 { "urva 7: " } else { "urva 6: " };
        let dito = p.transcript();
        assert!(
            dito.iter().any(|t| t.contains(&format!("urva {n}: "))),
            "{dito:?}"
        );
        assert!(!dito.iter().any(|t| t.contains(outro)), "{dito:?}");
        // O mapa da volta que mudou a referência: as 15 curvas, por ordem na pista.
        let mapa = closed[1].map.as_ref().expect("mapa");
        assert_eq!(mapa.corners.len(), 15);
        let metros: Vec<f32> = mapa
            .corners
            .iter()
            .map(|&(_, x, z)| {
                let passo = |i: &i32| {
                    let (a, b) = circle_of(SAKHIR_LEN, *i as f32);
                    (a - x).hypot(b - z)
                };
                let i = (0..SAKHIR_LEN as i32).min_by(|a, b| passo(a).total_cmp(&passo(b)));
                i.unwrap() as f32
            })
            .collect();
        assert!(metros.windows(2).all(|w| w[0] < w[1]), "{metros:?}");
        assert!(hub.map_json().contains("[15,"));
    }
}

#[test]
fn without_a_table_a_new_corner_does_not_push_the_numbers_of_the_voice() {
    // Na volta 1 a segunda travagem ainda não existe (passa a fundo); a 2, mais rápida, já a faz.
    let mut sem = SAKHIR;
    sem[1].1 = 320.0;
    let mut nova = SAKHIR;
    for c in &mut nova {
        c.1 += 25.0;
    }
    let mut perde = nova;
    perde[2].3 = 10.0;
    let (p, _, closed) = run_sakhir(40, &[sem, nova, perde]);
    assert!(closed[1].lap.time_ms < closed[0].lap.time_ms);
    for v in &closed {
        assert_eq!(numeros(&v.corners), (1..=7).collect::<Vec<u8>>());
    }
    // A travagem dos 1920 m é a curva 2 nas medidas e também na voz.
    let dito = p.transcript();
    assert!(dito.iter().any(|t| t.contains("urva 2: ")), "{dito:?}");
    assert!(!dito.iter().any(|t| t.contains("urva 3: ")), "{dito:?}");
}

#[test]
fn rain_a_flashback_and_late_measures_keep_the_number() {
    let mut p = novo();
    // Seco: a referência tem o ponto mais lento junto da 7.
    let t = anda(&mut p, 3, 0, 1, &[(lento_em(NA_7), false)], (0, 0));
    // Chuva: a volta 2 é anulada (mede-se mais tarde) e a 3, a referência, tem-no junto da 6.
    let molhada = |m| rapida(lento_em(m), -10.0);
    let voltas = [(molhada(NA_6), true), (molhada(NA_6), false)];
    let t = anda(&mut p, 3, 3, 2, &voltas, t);
    // Seco outra vez: a volta 4 apanha a mudança do tempo e não conta; a 5 é mais rápida do que a
    // 1, com ele junto da 6, e a 6 ainda mais, com ele junto da 7.
    let seca = rapida(lento_em(NA_6), 15.0);
    let voltas = [seca, seca, rapida(lento_em(NA_7), 25.0)].map(|c| (c, false));
    let (now, last) = anda(&mut p, 3, 0, 4, &voltas, t);
    let referencia = |p: &Pipeline| p.coach.reference().map(|r| r.number);
    assert_eq!(referencia(&p), Some(6));
    p.flush_closed_laps();
    let mut closed = p.take_closed_laps();
    // Um flashback para o fim da volta 6 apaga-a: a referência volta a ser a 5.
    p.on_datagram(&lap_data(6, 5300.0, 70_000, last), now + 15_000);
    assert_eq!(referencia(&p), Some(5));
    let n: Vec<u8> = p.coach.corners().iter().map(|c| c.number).collect();
    assert_eq!(n, com(7));
    let (packets, t6) = lap_of(SAKHIR_LEN, 6, &voltas[2].0, last, now + 15_020);
    let mut fim = now + 15_000;
    for (ts, b) in packets {
        if dist_of(&b).is_some_and(|d| d >= 5300.0) {
            p.on_datagram(&b, ts);
            fim = ts;
        }
    }
    p.on_datagram(&lap_data(7, 0.0, 0, t6), fim + 20);
    p.flush_closed_laps();
    closed.extend(p.take_closed_laps());
    p.finish_corner_metrics();
    // Todas as medidas, também as que chegam mais tarde, dizem a mesma curva.
    let tarde = p.take_late_corners();
    let medidas: Vec<(u8, Vec<u8>)> = closed
        .iter()
        .map(|v| (v.lap.number, &v.corners))
        .chain(tarde.iter().flat_map(|t| &t.1).map(|(n, c)| (*n, c)))
        .filter(|(_, c)| !c.is_empty())
        .map(|(volta, c)| (volta, numeros(c)))
        .collect();
    let voltas: Vec<u8> = medidas.iter().map(|m| m.0).collect();
    assert_eq!(voltas, [1, 3, 4, 5, 6, 6, 2]);
    for (volta, mut n) in medidas {
        if volta == 6 && n.len() == 7 {
            // Comparada com a 5, que acelera antes: esta curva não deu para medir (já era assim).
            n.insert(2, 7);
        }
        assert_eq!(n, com(7), "volta {volta}");
    }
}

#[test]
fn a_session_measured_with_no_reference_goes_on_with_the_same_numbers() {
    // Só voltas anuladas, e o jogo parado: a sessão mede-se e segue para a cloud. O piloto volta,
    // e a primeira volta que conta tem o ponto mais lento do outro lado.
    let mut p = novo();
    let t = anda(&mut p, 3, 0, 1, &[(lento_em(NA_7), true)], (0, 0));
    p.flush_closed_laps();
    p.finish_corner_metrics();
    let tarde = p.take_late_corners();
    assert_eq!(numeros(&tarde[0].1[0].1), com(7));
    let voltas = [(lento_em(NA_6), false), (lento_em(NA_6), false)];
    anda(&mut p, 3, 0, 2, &voltas, (t.0 + 2_000_000, t.1));
    p.flush_closed_laps();
    for v in &p.take_closed_laps()[1..] {
        assert_eq!(numeros(&v.corners), com(7), "volta {}", v.lap.number);
    }
}

#[test]
fn a_cut_lap_measured_in_a_pause_does_not_silence_the_corner_it_missed() {
    // Uma volta anulada que passa a fundo na segunda travagem, e o jogo parado: a sessão mede-se
    // com ela. O piloto volta, e as voltas que contam fazem as 8 travagens.
    let mut cortada = SAKHIR;
    cortada[1].1 = 320.0;
    let mut perde = SAKHIR;
    perde[1].3 = 18.0;
    let casos: [(i8, Vec<u8>, Vec<u8>); 2] = [
        // Sem tabela, a ordem das travagens da volta cortada só serve para a medir a ela.
        (40, (1..=7).collect(), (1..=8).collect()),
        // Com tabela, os números são os oficiais em todas.
        (3, vec![1, 6, 8, 10, 11, 13, 14], com(6)),
    ];
    for (pista, da_cortada, das_outras) in casos {
        let mut p = novo();
        let t = anda(&mut p, pista, 0, 1, &[(cortada, true)], (0, 0));
        p.flush_closed_laps();
        p.finish_corner_metrics();
        let tarde = p.take_late_corners();
        assert_eq!(numeros(&tarde[0].1[0].1), da_cortada, "pista {pista}");
        let voltas = [SAKHIR, perde, SAKHIR].map(|c| (c, false));
        anda(&mut p, pista, 0, 2, &voltas, (t.0 + 2_000_000, t.1));
        p.flush_closed_laps();
        let closed = p.take_closed_laps();
        assert_eq!(closed.len(), 4);
        for v in &closed[1..] {
            assert_eq!(numeros(&v.corners), das_outras, "volta {}", v.lap.number);
        }
        // O mapa da primeira referência também as tem todas (com tabela, as 15 da pista).
        let mapa = closed[1].map.as_ref().expect("mapa");
        assert_eq!(mapa.corners.len(), if pista == 3 { 15 } else { 8 });
        // E a voz fala da curva que a volta cortada não tinha.
        let curva = format!("urva {}: ", das_outras[1]);
        let dito = p.transcript();
        assert!(dito.iter().any(|t| t.contains(&curva)), "{dito:?}");
    }
}

#[test]
fn the_duel_says_the_number_of_the_session() {
    // A volta 2 não passa a referência, mas tem o ponto mais lento do outro lado; o colega ganha
    // aí.
    let mut lenta = lento_em(NA_7);
    lenta[2].1 = 150.0;
    let mut p = novo();
    let t = anda(&mut p, 3, 0, 1, &[(lento_em(NA_6), false)], (0, 0));
    p.flush_closed_laps();
    let mut colega = p.take_closed_laps().remove(0).lap;
    colega.number = 1;
    p.set_duel_reference(p.generation(), p.condition(), Some(colega));
    anda(&mut p, 3, 0, 2, &[(lenta, false)], t);
    let dito = p.transcript();
    let duelo: Vec<_> = dito.iter().filter(|t| t.contains("colega")).collect();
    assert_eq!(duelo.len(), 1, "{dito:?}");
    assert!(duelo[0].starts_with("Curva 6: "), "{duelo:?}");
}
