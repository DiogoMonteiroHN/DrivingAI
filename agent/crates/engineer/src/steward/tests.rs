use super::*;

fn c(track_limits: u8, penalties_s: u8, drive_throughs: u8) -> Counters {
    Counters {
        track_limits,
        penalties_s,
        drive_throughs,
        stop_gos: 0,
    }
}

/// O relógio da sessão e o do PC a par.
fn t(s: f32) -> Quando {
    em(s, (s * 1_000.0) as u64)
}

fn em(sessao_s: f32, pc_ms: u64) -> Quando {
    Quando { sessao_s, pc_ms }
}

fn textos(v: impl IntoIterator<Item = StewardCall>) -> Vec<String> {
    v.into_iter().map(|c| c.text.into_owned()).collect()
}

/// Dois pacotes seguidos com estes contadores (o jogo manda 60 por segundo): o que se disse.
fn le(s: &mut Steward, x: Counters, q: Quando) -> Vec<String> {
    let mut ditas = textos(s.on_lap_data(x, q));
    ditas.extend(textos(
        s.on_lap_data(x, em(q.sessao_s + 0.016, q.pc_ms + 16)),
    ));
    ditas
}

/// Os mesmos contadores durante 10 s.
fn segue(s: &mut Steward, x: Counters, desde: f32) -> Vec<String> {
    let v = (0..200).flat_map(|i| s.on_lap_data(x, t(desde + 0.05 * i as f32)));
    textos(v.collect::<Vec<_>>())
}

const NADA: [&str; 0] = [];

/// Um diretor já com a base (contadores a zero) aos 10 s.
fn em_pista() -> Steward {
    let mut s = Steward::new();
    assert_eq!(le(&mut s, c(0, 0, 0), t(10.0)), NADA);
    s
}

#[test]
fn each_increase_is_said_once() {
    let mut s = Steward::new();
    let mut agora = 0.0;
    let mut le = |x: Counters| {
        agora += 0.05;
        le(&mut s, x, t(agora))
    };
    assert_eq!(le(c(2, 5, 0)), NADA, "o que vinha de trás não se diz");
    assert_eq!(le(c(2, 5, 0)), NADA);
    assert_eq!(le(c(3, 5, 0)), [LIMITS[2]]);
    assert_eq!(le(c(3, 10, 1)), [PENALTY_5S, DRIVE_THROUGH]);
    assert_eq!(le(c(3, 20, 1)), [PENALTY_10S]);
    // Qualquer valor, e avisos além do quinto: entregam-se, mesmo sem gravação.
    assert_eq!(
        le(c(6, 23, 1)),
        [
            "Já tens 6 avisos de limites de pista.",
            "Penalização de 3 segundos."
        ]
    );
    // Contadores a descer (penalização cumprida): nada.
    assert_eq!(le(c(6, 0, 0)), NADA);
    assert_eq!(le(c(6, 1, 0)), ["Penalização de 1 segundo."]);
    // Um salto impossível não rebenta nem se diz.
    assert_eq!(le(c(255, 255, 255)), NADA);
    assert_eq!(le(c(6, 1, 0)), NADA);
}

#[test]
fn a_value_only_counts_when_two_packets_in_a_row_agree() {
    let mut s = em_pista();
    // Pacotes estragados, um a um: nem sobem, nem fazem repetir quando o valor volta.
    for (i, mau) in [c(0, 5, 0), c(5, 110, 4), c(1, 0, 0)]
        .into_iter()
        .enumerate()
    {
        let i = 20.0 + i as f32;
        assert_eq!(textos(s.on_lap_data(mau, t(i))), NADA);
        assert_eq!(textos(s.on_lap_data(c(0, 0, 0), t(i + 0.02))), NADA);
    }
    assert_eq!(le(&mut s, c(2, 5, 1), t(30.0)).len(), 3);
    assert_eq!(textos(s.on_lap_data(c(0, 0, 0), t(31.0))), NADA);
    assert_eq!(segue(&mut s, c(2, 5, 1), 31.1), NADA);
    // Um pacote atrasado (contadores de há bocado) também não.
    assert_eq!(textos(s.on_lap_data(c(1, 0, 0), t(40.8))), NADA);
    assert_eq!(segue(&mut s, c(2, 5, 1), 41.1), NADA);
}

#[test]
fn a_new_session_starts_from_its_own_counters() {
    let mut s = em_pista();
    s.reset();
    assert_eq!(le(&mut s, c(2, 10, 1), t(1.0)), NADA);
    assert_eq!(le(&mut s, c(3, 10, 1), t(1.1)), [LIMITS[2]]);
}

#[test]
fn the_event_and_the_counter_are_the_same_penalty_in_any_order() {
    let stop_go = Counters {
        stop_gos: 1,
        ..c(0, 0, 0)
    };
    // (tipo do evento, segundos do evento, contadores depois, frase)
    let casos: [(u8, u8, Counters, &str); 6] = [
        (4, 5, c(0, 5, 0), PENALTY_5S),
        (4, 10, c(0, 10, 0), PENALTY_10S),
        (4, 15, c(0, 15, 0), "Penalização de 15 segundos."),
        // O `time` do evento não é o valor da penalização: manda o contador.
        (4, 3, c(0, 5, 0), PENALTY_5S),
        (0, 255, c(0, 0, 1), DRIVE_THROUGH),
        (1, 255, stop_go, STOP_GO),
    ];
    for (tipo, seg, depois, frase) in casos {
        // Primeiro o evento, uma ou mais vezes, no mesmo instante ou pouco depois.
        for eventos in [&[20.0][..], &[20.0, 20.0], &[20.0, 20.5, 21.0]] {
            let mut s = em_pista();
            for &e in eventos {
                assert_eq!(s.on_penalty(tipo, seg, t(e)), None);
            }
            assert_eq!(segue(&mut s, depois, 21.0), [frase], "{tipo}: {eventos:?}");
        }
        // Primeiro o contador; o evento logo a seguir, repetido, ou só daí a 3 s.
        for eventos in [&[20.1][..], &[20.1, 20.1], &[20.1, 20.6], &[23.0, 23.0]] {
            let mut s = em_pista();
            let mut ditas = le(&mut s, depois, t(20.0));
            for &e in eventos {
                ditas.extend(textos(s.on_penalty(tipo, seg, t(e))));
            }
            ditas.extend(segue(&mut s, depois, 23.1));
            assert_eq!(ditas, [frase], "{tipo}: contador e {eventos:?}");
        }
    }
}

#[test]
fn an_event_whose_counter_never_moves_is_still_told_once() {
    for (tipo, seg, frase) in [
        (4, 5, PENALTY_5S),
        (4, 20, "Penalização de 20 segundos."),
        (4, 255, TEMPO),
        (4, 0, TEMPO),
        (0, 255, DRIVE_THROUGH),
        (1, 10, STOP_GO),
        (2, 255, GRELHA),
        (6, 255, DESCLASSIFICADO),
    ] {
        for vezes in 1..4 {
            let mut s = em_pista();
            let mut ditas = Vec::new();
            for i in 0..vezes {
                let e = s.on_penalty(tipo, seg, t(20.0 + 0.4 * i as f32));
                ditas.extend(textos(e));
            }
            ditas.extend(segue(&mut s, c(0, 0, 0), 21.0));
            assert_eq!(ditas, [frase], "tipo {tipo}, {vezes} vezes");
        }
    }
    // Lembrete, avisos, voltas apagadas e retiradas não são penalizações novas.
    for tipo in [3, 5, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 255] {
        let mut s = em_pista();
        assert_eq!(s.on_penalty(tipo, 5, t(20.0)), None);
        assert_eq!(segue(&mut s, c(0, 0, 0), 30.0), NADA, "tipo {tipo}");
    }
}

/// O contador que só mexe muito depois do evento (não se sabe se o jogo o faz).
#[test]
fn a_counter_that_moves_after_its_event_was_told_says_nothing_new() {
    for (tipo, seg, depois, dita, no_contador) in [
        (4, 5, c(0, 5, 0), PENALTY_5S, None),
        (0, 255, c(0, 0, 1), DRIVE_THROUGH, None),
        // O evento não trazia o valor, ou trazia outro: só o contador o sabe.
        (4, 255, c(0, 5, 0), TEMPO, Some(PENALTY_5S)),
        (4, 10, c(0, 5, 0), PENALTY_10S, Some(PENALTY_5S)),
    ] {
        let mut s = em_pista();
        s.on_penalty(tipo, seg, t(20.0));
        assert_eq!(segue(&mut s, c(0, 0, 0), 20.0), [dita]);
        let v: Vec<&str> = no_contador.into_iter().collect();
        assert_eq!(segue(&mut s, depois, 60.0), v, "{dita}");
        // Outra igual, com o evento e o contador: diz-se.
        let mais = Counters {
            penalties_s: depois.penalties_s * 2,
            drive_throughs: depois.drive_throughs * 2,
            ..depois
        };
        s.on_penalty(tipo, seg, t(80.0));
        assert_eq!(segue(&mut s, mais, 80.0).len(), 1, "{dita}");
    }
}

#[test]
fn two_penalties_are_never_mistaken_for_one() {
    // Duas ao mesmo tempo: cada uma pelo seu nome.
    let mut s = em_pista();
    s.on_penalty(4, 5, t(20.0));
    s.on_penalty(4, 10, t(20.0));
    assert_eq!(le(&mut s, c(0, 15, 0), t(20.0)), [PENALTY_5S, PENALTY_10S]);
    // Duas iguais ao mesmo tempo: o total.
    let mut s = em_pista();
    s.on_penalty(4, 5, t(20.0));
    s.on_penalty(4, 5, t(20.0));
    assert_eq!(segue(&mut s, c(0, 10, 0), 20.0), [PENALTY_10S]);
    // Uma logo a seguir à outra, com o contador a chegar primeiro na primeira.
    let mut s = em_pista();
    assert_eq!(le(&mut s, c(0, 5, 0), t(20.0)), [PENALTY_5S]);
    s.on_penalty(4, 5, t(20.0));
    s.on_penalty(4, 5, t(20.5));
    assert_eq!(le(&mut s, c(0, 10, 0), t(20.6)), [PENALTY_5S]);
    assert_eq!(segue(&mut s, c(0, 10, 0), 20.7), NADA);
    // O contador sobe em dois pacotes: o segundo evento fica à espera do seu.
    let mut s = em_pista();
    s.on_penalty(4, 5, t(20.0));
    s.on_penalty(4, 10, t(20.0));
    assert_eq!(le(&mut s, c(0, 5, 0), t(20.0)), [PENALTY_5S]);
    assert_eq!(le(&mut s, c(0, 15, 0), t(20.1)), [PENALTY_10S]);
    assert_eq!(segue(&mut s, c(0, 15, 0), 20.2), NADA);
}

#[test]
fn a_flashback_neither_swallows_nor_repeats_a_penalty() {
    // Penalização aos 100 s, com evento e contador; flashback para os 95 s: o jogo tira-a.
    let mut s = em_pista();
    le(&mut s, c(1, 0, 0), t(90.0));
    s.on_penalty(4, 5, t(100.0));
    assert_eq!(le(&mut s, c(1, 5, 0), t(100.0)), [PENALTY_5S]);
    assert_eq!(textos(s.on_lap_data(c(1, 0, 0), em(95.0, 104_000))), NADA);
    // Outra logo no pacote seguinte ao flashback: diz-se.
    assert_eq!(le(&mut s, c(1, 5, 0), em(95.05, 104_050)), [PENALTY_5S]);
    // Um evento à espera do contador que o flashback apagou não se diz depois.
    s.on_penalty(0, 255, em(110.0, 120_000));
    assert_eq!(le(&mut s, c(1, 5, 0), em(110.1, 120_100)), NADA);
    assert_eq!(le(&mut s, c(1, 5, 0), em(105.0, 121_000)), NADA);
    assert_eq!(le(&mut s, c(1, 5, 0), em(108.0, 124_000)), NADA);
    // Mas um de antes desse momento continua a contar.
    s.on_penalty(0, 255, em(110.0, 126_000));
    assert_eq!(le(&mut s, c(1, 5, 0), em(112.0, 127_000)), NADA);
    let v = s.on_lap_data(c(1, 5, 0), em(111.0, 128_500));
    assert_eq!(textos(v), [DRIVE_THROUGH]);
    // Foi dada aos 110 s: um flashback para antes disso apaga-a, para depois não.
    assert!(s.ainda_vale(128_500, DRIVE_THROUGH, 110.5));
    assert!(!s.ainda_vale(128_500, DRIVE_THROUGH, 109.9));
}

/// Há uma igual de antes do flashback: a mensagem que ele apagou não vale por ela.
#[test]
fn a_message_only_survives_a_flashback_if_its_own_penalty_does() {
    let mut s = Steward::new();
    le(&mut s, c(0, 0, 0), em(59.0, 59_000));
    let mut da = |x, q| {
        s.on_lap_data(x, q);
        s.on_lap_data(x, em(q.sessao_s + 0.016, q.pc_ms + 16))
            .remove(0)
    };
    let primeira = da(c(0, 5, 0), em(60.0, 60_000));
    let segunda = da(c(0, 10, 0), em(100.0, 100_000));
    assert_eq!((&*primeira.text, &*segunda.text), (PENALTY_5S, PENALTY_5S));
    assert_ne!(primeira.key, segunda.key, "à espera, cada uma por si");
    assert!(s.ainda_vale(60_016, PENALTY_5S, 90.0));
    assert!(!s.ainda_vale(100_016, PENALTY_5S, 90.0));
    assert!(s.ainda_vale(100_016, PENALTY_5S, 100.0));
}

#[test]
fn a_flashback_to_before_it_was_served_does_not_repeat_it() {
    for (uma, duas, frase) in [
        (c(0, 5, 0), c(0, 10, 0), PENALTY_5S),
        (c(0, 0, 1), c(0, 0, 2), DRIVE_THROUGH),
    ] {
        let mut s = em_pista();
        assert_eq!(le(&mut s, uma, t(60.0)), [frase]);
        assert_eq!(le(&mut s, c(0, 0, 0), t(100.0)), NADA, "cumprida");
        // Para antes de a cumprir, e outra vez para mais atrás ainda.
        assert_eq!(le(&mut s, uma, em(95.0, 106_000)), NADA);
        assert_eq!(le(&mut s, uma, em(80.0, 110_000)), NADA);
        // Outra logo a seguir: diz-se.
        assert_eq!(le(&mut s, duas, em(80.1, 110_100)), [frase]);
        // Para antes de a apanhar, e apanha-a de novo.
        assert_eq!(le(&mut s, c(0, 0, 0), em(50.0, 120_000)), NADA);
        assert_eq!(le(&mut s, uma, em(60.0, 130_000)), [frase]);
    }
}

/// Não está confirmado que o jogo desfaça os contadores num flashback: se não desfizer, não se
/// repete o que já se disse, e a seguinte diz-se.
#[test]
fn counters_the_game_does_not_undo_are_not_said_again() {
    let mut s = em_pista();
    assert_eq!(le(&mut s, c(1, 5, 0), t(100.0)).len(), 2);
    assert_eq!(le(&mut s, c(1, 5, 0), em(90.0, 106_000)), NADA);
    assert_eq!(le(&mut s, c(1, 10, 0), em(95.0, 111_000)), [PENALTY_5S]);
}

#[test]
fn a_broken_clock_neither_panics_nor_mutes_the_steward() {
    // Relógio sempre a zero (ACC) ou que não é um número.
    for relogio in [0.0, f32::NAN] {
        let mut s = Steward::new();
        let mut le = |x, pc| {
            let ditas = [(); 2].map(|()| textos(s.on_lap_data(x, em(relogio, pc))));
            ditas.concat()
        };
        assert_eq!(le(c(0, 0, 0), 1), NADA);
        assert_eq!(le(c(1, 0, 0), 5_000), [LIMITS[0]]);
        assert_eq!(le(c(2, 0, 0), 9_000), [LIMITS[1]]);
        assert!(s.on_penalty(2, 255, em(relogio, 9_001)).is_some());
    }
    // Um instante com um relógio impossível: segue-se em frente sem repetir nada.
    let mut s = em_pista();
    assert_eq!(le(&mut s, c(1, 0, 0), t(20.0)), [LIMITS[0]]);
    s.on_lap_data(c(1, 0, 0), em(1e9, 20_100));
    assert_eq!(le(&mut s, c(1, 0, 0), t(20.2)), NADA);
    assert_eq!(le(&mut s, c(2, 0, 0), t(20.3)), [LIMITS[1]]);
}

#[test]
fn a_disqualification_sent_twice_is_told_once() {
    let mut s = em_pista();
    assert!(s.on_penalty(6, 255, t(20.0)).is_some());
    assert!(s.on_penalty(6, 255, t(20.1)).is_none());
}

#[test]
fn every_steward_phrase_is_in_the_pt_pt_catalog() {
    let cat = include_str!("../../../../voice/catalog/pt-PT.yaml");
    for (text, id) in PHRASES {
        let line = format!("{{id: {id}, tipo: fim, texto: \"{text}\"}}");
        assert!(cat.contains(&line), "{line}");
        assert_eq!(crate::speech::pieces(text).unwrap(), [id]);
        assert_eq!(noutra_lingua(text, Lingua::EnGb), None, "já é gravada");
    }
}

/// O que não está gravado nunca é dito (não tem pedaços) e aparece no ecrã nas 4 línguas.
#[test]
fn what_is_not_recorded_is_only_text_in_the_four_languages() {
    let sem_gravacao = |_: &str| None;
    for linha in SO_TEXTO {
        let frases = linha.map(|f| f.replace("{}", "15"));
        assert_eq!(crate::speech::pieces(&frases[0]), None, "{}", frases[0]);
        for (l, texto) in [Lingua::PtPt, Lingua::PtBr, Lingua::EsEs, Lingua::EnGb]
            .into_iter()
            .zip(&frases)
        {
            assert_eq!(noutra_lingua(&frases[0], l).as_ref(), Some(texto));
            assert_eq!(
                crate::speech::advice_in(&frases[0], l, false, &sem_gravacao).as_ref(),
                Some(texto),
                "{l:?}"
            );
        }
        assert_eq!(linha[0].contains("{}"), linha[3].contains("{}"));
    }
    assert_eq!(
        noutra_lingua("Penalização de muitos segundos.", Lingua::EnGb),
        None
    );
}
