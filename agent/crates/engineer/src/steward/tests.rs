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
    Quando {
        sessao_s: s,
        pc_ms: (s * 1_000.0) as u64,
    }
}

fn textos(v: Vec<StewardCall>) -> Vec<String> {
    v.into_iter().map(|c| c.text.into_owned()).collect()
}

/// Um diretor já com a base (contadores a zero) aos 10 s.
fn em_pista() -> Steward {
    let mut s = Steward::new();
    assert!(s.on_lap_data(c(0, 0, 0), t(10.0)).is_empty());
    s
}

#[test]
fn each_increase_is_said_once() {
    let mut s = Steward::new();
    let nada = Vec::<String>::new();
    let mut agora = 0.0;
    let mut le = |x: Counters| {
        agora += 0.05;
        textos(s.on_lap_data(x, t(agora)))
    };
    assert_eq!(le(c(2, 5, 0)), nada, "o que vinha de trás não se diz");
    assert_eq!(le(c(2, 5, 0)), nada);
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
    assert_eq!(le(c(6, 0, 0)), nada);
    assert_eq!(le(c(6, 1, 0)), ["Penalização de 1 segundo."]);
    // Um salto impossível (pacote estragado) não rebenta nem se diz.
    assert_eq!(le(c(255, 255, 255)), nada);
    assert_eq!(le(c(6, 1, 0)), nada);
}

#[test]
fn a_new_session_starts_from_its_own_counters() {
    let mut s = em_pista();
    s.reset();
    assert!(s.on_lap_data(c(2, 10, 1), t(1.0)).is_empty());
    assert_eq!(textos(s.on_lap_data(c(3, 10, 1), t(1.1))), [LIMITS[2]]);
}

#[test]
fn the_event_and_the_counter_are_the_same_penalty_in_any_order() {
    // (tipo do evento, segundos do evento, contadores depois, frase)
    let casos: [(u8, u8, Counters, &str); 6] = [
        (4, 5, c(0, 5, 0), PENALTY_5S),
        (4, 10, c(0, 10, 0), PENALTY_10S),
        (4, 15, c(0, 15, 0), "Penalização de 15 segundos."),
        // O `time` do evento não é o valor da penalização: manda o contador.
        (4, 3, c(0, 5, 0), PENALTY_5S),
        (0, 255, c(0, 0, 1), DRIVE_THROUGH),
        (
            1,
            255,
            Counters {
                stop_gos: 1,
                ..c(0, 0, 0)
            },
            STOP_GO,
        ),
    ];
    for (tipo, seg, depois, frase) in casos {
        // Primeiro o evento.
        let mut s = em_pista();
        let mut ditas = textos(s.on_penalty(tipo, seg, t(20.0)).into_iter().collect());
        for i in 0..200 {
            ditas.extend(textos(s.on_lap_data(depois, t(20.0 + 0.05 * i as f32))));
        }
        assert_eq!(ditas, [frase], "evento primeiro, tipo {tipo}");
        // Primeiro o contador.
        let mut s = em_pista();
        let mut ditas = textos(s.on_lap_data(depois, t(20.0)));
        ditas.extend(textos(
            s.on_penalty(tipo, seg, t(20.1)).into_iter().collect(),
        ));
        for i in 0..200 {
            ditas.extend(textos(s.on_lap_data(depois, t(20.1 + 0.05 * i as f32))));
        }
        assert_eq!(ditas, [frase], "contador primeiro, tipo {tipo}");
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
        let mut s = em_pista();
        let mut ditas = textos(s.on_penalty(tipo, seg, t(20.0)).into_iter().collect());
        for i in 0..200 {
            ditas.extend(textos(s.on_lap_data(c(0, 0, 0), t(20.0 + 0.05 * i as f32))));
        }
        assert_eq!(ditas, [frase], "tipo {tipo}");
    }
    // Lembrete, avisos, voltas apagadas e retiradas não são penalizações novas.
    for tipo in [3, 5, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 255] {
        let mut s = em_pista();
        assert_eq!(s.on_penalty(tipo, 5, t(20.0)), None);
        assert!(s.on_lap_data(c(0, 0, 0), t(30.0)).is_empty(), "tipo {tipo}");
    }
}

#[test]
fn two_penalties_are_never_mistaken_for_one() {
    // Duas ao mesmo tempo: cada uma pelo seu nome.
    let mut s = em_pista();
    s.on_penalty(4, 5, t(20.0));
    s.on_penalty(4, 10, t(20.0));
    assert_eq!(
        textos(s.on_lap_data(c(0, 15, 0), t(20.0))),
        [PENALTY_5S, PENALTY_10S]
    );
    // Uma logo a seguir à outra, com o contador a chegar primeiro na primeira.
    let mut s = em_pista();
    assert_eq!(textos(s.on_lap_data(c(0, 5, 0), t(20.0))), [PENALTY_5S]);
    s.on_penalty(4, 5, t(20.0));
    s.on_penalty(4, 5, t(20.5));
    assert_eq!(textos(s.on_lap_data(c(0, 10, 0), t(20.6))), [PENALTY_5S]);
    assert!(s.on_lap_data(c(0, 10, 0), t(40.0)).is_empty());
    // O contador sobe em dois pacotes: o segundo evento fica à espera do seu.
    let mut s = em_pista();
    s.on_penalty(4, 5, t(20.0));
    s.on_penalty(4, 10, t(20.0));
    assert_eq!(textos(s.on_lap_data(c(0, 5, 0), t(20.0))), [PENALTY_5S]);
    assert_eq!(textos(s.on_lap_data(c(0, 15, 0), t(20.1))), [PENALTY_10S]);
    assert!(s.on_lap_data(c(0, 15, 0), t(40.0)).is_empty());
}

#[test]
fn a_flashback_neither_swallows_nor_repeats_a_penalty() {
    // Penalização aos 100 s, com evento e contador; flashback para os 95 s: o jogo tira-a.
    let mut s = em_pista();
    s.on_lap_data(c(1, 0, 0), t(90.0));
    s.on_penalty(4, 5, t(100.0));
    assert_eq!(textos(s.on_lap_data(c(1, 5, 0), t(100.0))), [PENALTY_5S]);
    let depois = |s: f32, pc: u64| Quando {
        sessao_s: s,
        pc_ms: pc,
    };
    assert!(s.on_lap_data(c(1, 0, 0), depois(95.0, 104_000)).is_empty());
    // Outra logo no pacote seguinte ao flashback: diz-se.
    assert_eq!(
        textos(s.on_lap_data(c(1, 5, 0), depois(95.05, 104_050))),
        [PENALTY_5S]
    );
    // Um evento à espera do contador que o flashback apagou não se diz depois.
    s.on_penalty(0, 255, depois(110.0, 120_000));
    assert!(s.on_lap_data(c(1, 5, 0), depois(105.0, 121_000)).is_empty());
    assert!(s.on_lap_data(c(1, 5, 0), depois(108.0, 124_000)).is_empty());
    // Mas um de antes desse momento continua a contar.
    s.on_penalty(0, 255, depois(110.0, 126_000));
    assert!(s.on_lap_data(c(1, 5, 0), depois(112.0, 127_000)).is_empty());
    assert_eq!(
        textos(s.on_lap_data(c(1, 5, 0), depois(111.0, 128_500))),
        [DRIVE_THROUGH]
    );
    // O que se entregou antes desse momento ainda vale; o de depois já não.
    assert!(s.ainda_vale(DRIVE_THROUGH, 111.0));
    assert!(!s.ainda_vale(DRIVE_THROUGH, 110.0));
}

#[test]
fn a_disqualification_sent_twice_is_told_once() {
    let mut s = em_pista();
    assert!(s.on_penalty(6, 255, t(20.0)).is_some());
    assert!(s.on_penalty(6, 255, t(20.1)).is_none());
    // Um relógio estragado não rebenta nem cala.
    let sem_relogio = Quando {
        sessao_s: f32::NAN,
        pc_ms: 1,
    };
    assert!(s.on_penalty(2, 255, sem_relogio).is_some());
    assert!(s.on_lap_data(c(0, 0, 0), sem_relogio).is_empty());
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
