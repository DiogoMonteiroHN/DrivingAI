use super::*;

fn msg(key: &str, topic: Topic, p: Priority, now: u64) -> Message {
    Message::new(key, topic, p, format!("texto {key}"), now, 10_000)
}

fn st(now: u64) -> DrivingState {
    DrivingState {
        now_ms: now,
        ..Default::default()
    }
}

fn said(d: Option<Decision>) -> Option<String> {
    match d {
        Some(Decision::Say(m)) => Some(m.key),
        Some(Decision::Interrupt(m)) => Some(format!("!{}", m.key)),
        None => None,
    }
}

#[test]
fn safety_goes_first() {
    let p = DriverPrefs::default();
    let mut a = Arbiter::new();
    a.push(msg("tip", Topic::Braking, Priority::Normal, 0), &p);
    a.push(msg("praise", Topic::CornerSpeed, Priority::Low, 0), &p);
    a.push(msg("car_left", Topic::Safety, Priority::Critical, 10), &p);
    assert_eq!(said(a.poll(st(100), &p)).as_deref(), Some("car_left"));
    assert_eq!(said(a.poll(st(5_000), &p)).as_deref(), Some("tip"));
    assert_eq!(said(a.poll(st(10_000 - 1), &p)).as_deref(), Some("praise"));
}

#[test]
fn critical_interrupts_and_ignores_corners_and_gaps() {
    let p = DriverPrefs::default();
    let mut a = Arbiter::new();
    a.push(msg("yellow", Topic::Safety, Priority::Critical, 0), &p);
    let s = DrivingState {
        now_ms: 10,
        in_corner: true,
        speaking: true,
        ..Default::default()
    };
    assert_eq!(said(a.poll(s, &p)).as_deref(), Some("!yellow"));
}

#[test]
fn waits_for_straights_unless_driver_wants_corners() {
    let mut p = DriverPrefs::default();
    let mut a = Arbiter::new();
    a.push(msg("tip", Topic::Braking, Priority::Normal, 0), &p);
    let corner = DrivingState {
        now_ms: 100,
        in_corner: true,
        ..Default::default()
    };
    assert_eq!(a.poll(corner, &p), None);
    // Também espera com mensagens importantes (penalização): só a segurança fura a regra.
    a.push(msg("pen", Topic::TrackLimits, Priority::High, 50), &p);
    assert_eq!(a.poll(corner, &p), None);
    p.apply_command("podes falar nas curvas");
    assert_eq!(said(a.poll(corner, &p)).as_deref(), Some("pen"));
}

#[test]
fn never_two_messages_on_top_of_each_other() {
    let p = DriverPrefs::default();
    let mut a = Arbiter::new();
    a.push(msg("a", Topic::Braking, Priority::Normal, 0), &p);
    a.push(msg("b", Topic::Throttle, Priority::Normal, 0), &p);
    assert!(a.poll(st(0), &p).is_some());
    let speaking = DrivingState {
        now_ms: 500,
        speaking: true,
        ..Default::default()
    };
    assert_eq!(a.poll(speaking, &p), None);
    a.finished_speaking(2_000);
    assert_eq!(a.poll(st(3_000), &p), None, "intervalo mínimo");
    assert_eq!(said(a.poll(st(4_600), &p)).as_deref(), Some("b"));
}

#[test]
fn old_messages_expire() {
    let p = DriverPrefs::default();
    let mut a = Arbiter::new();
    a.push(
        Message::new("c3", Topic::Braking, Priority::Normal, "curva 3", 0, 3_000),
        &p,
    );
    assert_eq!(a.poll(st(3_000), &p), None);
    assert!(a.pending().is_empty());
    assert_eq!(a.dropped(), 1);
}

#[test]
fn same_key_replaces_and_muted_topics_never_enter() {
    let mut p = DriverPrefs::default();
    p.apply_command("não me fales dos pneus");
    let mut a = Arbiter::new();
    a.push(msg("tyres", Topic::Tyres, Priority::Normal, 0), &p);
    assert!(a.pending().is_empty());
    a.push(
        Message::new("c1", Topic::Braking, Priority::Normal, "velha", 0, 9_000),
        &p,
    );
    a.push(
        Message::new("c1", Topic::Braking, Priority::Normal, "nova", 10, 9_000),
        &p,
    );
    assert_eq!(a.pending().len(), 1);
    assert_eq!(a.pending()[0].text, "nova");
    // Limites de pista e segurança passam sempre.
    p.mute(Topic::TrackLimits);
    a.push(msg("lim", Topic::TrackLimits, Priority::High, 0), &p);
    assert_eq!(a.pending().len(), 2);
}

#[test]
fn full_queue_keeps_the_important_ones() {
    let p = DriverPrefs::default();
    let mut a = Arbiter::new();
    for i in 0..MAX_QUEUE {
        a.push(
            msg(&format!("low{i}"), Topic::Gaps, Priority::Low, i as u64),
            &p,
        );
    }
    a.push(msg("crit", Topic::Safety, Priority::Critical, 100), &p);
    assert_eq!(a.pending().len(), MAX_QUEUE);
    assert!(a.pending().iter().any(|m| m.key == "crit"));
    assert!(
        !a.pending().iter().any(|m| m.key == "low0"),
        "sai a mais antiga das menos importantes"
    );
    a.push(msg("low_new", Topic::Gaps, Priority::Low, 200), &p);
    assert!(
        !a.pending().iter().any(|m| m.key == "low_new"),
        "não entra uma igual com a fila cheia"
    );
}

#[test]
fn corner_zones() {
    let c = Corner {
        number: 1,
        apex_m: 500.0,
        min_speed_kmh: 90.0,
        apex_gear: 2,
        brake_m: 420.0,
        braked: true,
        throttle_m: 560.0,
        window_m: (370.0, 660.0),
    };
    assert!(in_corner(&[c], 500.0));
    assert!(!in_corner(&[c], 300.0));
    assert!(!in_corner(&[c], f32::NAN));
    assert!(!in_corner(&[], 500.0));
}

#[test]
fn coach_calls_become_messages() {
    let call = crate::live::Call {
        corner: 4,
        topic: Topic::Braking,
        loss_ms: 300.0,
        text: "Curva 4: trava nos 100.".into(),
        before_m: Some(1_600.0),
        later_m: Some(40.0),
    };
    let m = Message::from_call(call, 1_000);
    assert_eq!(m.before_m, Some(1_600.0));
    assert_eq!(m.later_m, Some(40.0));
    assert_eq!(m.key, "corner.4");
    assert_eq!(m.priority, Priority::Normal);
    assert_eq!(m.expires_ms, 1_000 + CORNER_TIP_TTL_MS);
}

// ---- Testes do revisor ----

#[test]
fn rev_critical_does_not_cut_another_critical() {
    let p = DriverPrefs::default();
    let mut a = Arbiter::new();
    a.push(msg("car_left", Topic::Safety, Priority::Critical, 0), &p);
    a.push(msg("yellow", Topic::Safety, Priority::Critical, 0), &p);
    assert_eq!(said(a.poll(st(10), &p)).as_deref(), Some("car_left"));
    let speaking = DrivingState {
        now_ms: 30,
        speaking: true,
        ..Default::default()
    };
    // A voz ainda está a dizer "car_left" (crítica): a seguinte deve esperar, não cortar.
    assert_eq!(
        said(a.poll(speaking, &p)),
        None,
        "crítica cortou outra crítica"
    );
}

#[test]
fn rev_clear_after_flashback_does_not_mute_the_radio() {
    let p = DriverPrefs::default();
    let mut a = Arbiter::new();
    a.push(msg("a", Topic::Braking, Priority::Normal, 600_000), &p);
    assert!(a.poll(st(600_000), &p).is_some());
    // Nova sessão / flashback: o tempo volta a 0 e o chamador limpa a fila.
    a.clear();
    a.push(msg("b", Topic::Braking, Priority::Normal, 1_000), &p);
    assert_eq!(
        said(a.poll(st(5_000), &p)).as_deref(),
        Some("b"),
        "rádio mudo durante 10 min"
    );
}

#[test]
fn rev_time_going_backwards_without_clear() {
    let p = DriverPrefs::default();
    let mut a = Arbiter::new();
    a.push(msg("a", Topic::Braking, Priority::Normal, 100_000), &p);
    assert!(a.poll(st(100_000), &p).is_some());
    a.push(msg("b", Topic::Braking, Priority::Normal, 20_000), &p);
    assert_eq!(said(a.poll(st(25_000), &p)).as_deref(), Some("b"));
}

#[test]
fn rev_eviction_is_counted_as_dropped() {
    let p = DriverPrefs::default();
    let mut a = Arbiter::new();
    for i in 0..MAX_QUEUE {
        a.push(
            msg(&format!("low{i}"), Topic::Gaps, Priority::Low, i as u64),
            &p,
        );
    }
    a.push(msg("crit", Topic::Safety, Priority::Critical, 100), &p);
    assert_eq!(a.dropped(), 1, "a mensagem expulsa não foi contada");
}

#[test]
fn waits_while_the_driver_is_talking_except_for_danger() {
    let p = DriverPrefs::default();
    let mut a = Arbiter::new();
    a.push(msg("tip", Topic::Braking, Priority::Normal, 0), &p);
    let talking = DrivingState {
        now_ms: 100,
        driver_talking: true,
        ..Default::default()
    };
    assert_eq!(a.poll(talking, &p), None, "não fala por cima do piloto");
    a.push(msg("yellow", Topic::Safety, Priority::Critical, 100), &p);
    assert_eq!(said(a.poll(talking, &p)).as_deref(), Some("yellow"));
    // Quando o piloto larga o botão, a dica que esperava é dita.
    a.finished_speaking(200);
    assert_eq!(said(a.poll(st(5_000), &p)).as_deref(), Some("tip"));
}

#[test]
fn a_phrase_that_is_not_recorded_is_not_said_and_does_not_take_the_turn() {
    let p = DriverPrefs::default();
    let mut a = Arbiter::new();
    a.set_recorded(Recorded::new(|t| t != "texto sem"));
    a.push(msg("sem", Topic::Braking, Priority::High, 0), &p);
    a.push(msg("com", Topic::Braking, Priority::Normal, 0), &p);
    // A de prioridade mais alta não se diz: a outra não espera por ela.
    assert_eq!(said(a.poll(st(100), &p)).as_deref(), Some("com"));
    assert_eq!(a.poll(st(5_000), &p), None);
    assert_eq!(a.dropped(), 1);
    // A equipa observou as duas; só uma foi dita.
    let s = a.team_summary();
    assert_eq!((s[0].observed, s[0].said), (2, 1), "{s:?}");
    // Nem um aviso crítico por gravar interrompe a voz, e não deixa ficar o que substituía.
    a.push(msg("aviso", Topic::Safety, Priority::High, 5_000), &p);
    let novo = Message::new(
        "aviso",
        Topic::Safety,
        Priority::Critical,
        "texto sem",
        5_100,
        9_000,
    );
    a.push(novo, &p);
    assert!(a.pending().is_empty());
    assert_eq!(a.poll(st(5_200), &p), None);
}

#[test]
fn a_critical_waits_for_another_unless_it_yields_or_is_replaced() {
    let p = DriverPrefs::default();
    let speaking = |now| DrivingState {
        speaking: true,
        ..st(now)
    };
    let diz = |livre: bool, chave: &str| {
        let mut a = Arbiter::new();
        a.push(
            msg("lado", Topic::Safety, Priority::Critical, 0).yielding(livre),
            &p,
        );
        assert!(a.poll(st(0), &p).is_some());
        a.push(msg(chave, Topic::Safety, Priority::Critical, 100), &p);
        said(a.poll(speaking(100), &p))
    };
    assert_eq!(
        diz(false, "bandeira"),
        None,
        "uma crítica espera pela outra"
    );
    assert_eq!(diz(true, "bandeira").as_deref(), Some("!bandeira"));
    assert_eq!(diz(false, "lado").as_deref(), Some("!lado"));
}

#[test]
fn an_urgent_critical_goes_ahead_of_the_ones_waiting() {
    let p = DriverPrefs::default();
    let speaking = |now| DrivingState {
        speaking: true,
        ..st(now)
    };
    let mut a = Arbiter::new();
    a.push(msg("vermelha", Topic::Safety, Priority::Critical, 0), &p);
    assert!(a.poll(st(0), &p).is_some());
    a.push(msg("amarela", Topic::Safety, Priority::Critical, 100), &p);
    let lado = msg("lado", Topic::Safety, Priority::Critical, 200).urgent(true);
    a.push(lado, &p);
    assert_eq!(a.poll(speaking(300), &p), None, "não corta a que se diz");
    assert_eq!(said(a.poll(st(2_000), &p)).as_deref(), Some("lado"));
    assert_eq!(said(a.poll(st(3_000), &p)).as_deref(), Some("amarela"));
}

#[test]
fn an_empty_message_takes_the_waiting_one_away() {
    let p = DriverPrefs::default();
    let mut a = Arbiter::new();
    a.push(msg("lado", Topic::Safety, Priority::Critical, 0), &p);
    assert!(a.waiting("lado") && !a.waiting("outra"));
    let vazia = Message::new("lado", Topic::Safety, Priority::Critical, "", 10, 1_000);
    a.push(vazia, &p);
    assert!(a.pending().is_empty() && a.poll(st(20), &p).is_none());
    // Ou por outra razão qualquer, contada como as que caducam.
    a.push(msg("curva", Topic::Braking, Priority::Normal, 30), &p);
    assert!(!a.withdraw(|m| m.topic == Topic::Tyres));
    assert!(a.waiting("curva"));
    assert!(a.withdraw(|m| m.topic == Topic::Braking));
    assert!(!a.waiting("curva"));
    assert_eq!(a.dropped(), 2);
}

#[test]
fn it_tells_what_is_being_said() {
    let p = DriverPrefs::default();
    let mut a = Arbiter::new();
    a.push(msg("lado", Topic::Safety, Priority::Critical, 0), &p);
    assert!(!a.saying("lado"));
    assert!(a.poll(st(0), &p).is_some());
    assert!(a.saying("lado") && !a.waiting("lado") && !a.saying("outra"));
    a.finished_speaking(1_000);
    assert!(!a.saying("lado"));
}

/// O que se vê ao lado muda enquanto o aviso espera: o texto é o novo, a vez é a mesma.
#[test]
fn a_critical_that_changes_while_waiting_keeps_its_turn() {
    let p = DriverPrefs::default();
    let mut a = Arbiter::new();
    a.push(msg("lado", Topic::Safety, Priority::Critical, 0), &p);
    a.push(msg("amarela", Topic::Safety, Priority::Critical, 100), &p);
    let mut novo = msg("lado", Topic::Safety, Priority::Critical, 200);
    novo.text = "texto novo".into();
    a.push(novo, &p);
    let Some(Decision::Say(m)) = a.poll(st(300), &p) else {
        panic!("nada");
    };
    assert_eq!((m.key.as_str(), m.text.as_str()), ("lado", "texto novo"));
}

#[test]
fn what_safety_cut_is_said_again_once_from_the_start() {
    let p = DriverPrefs::default();
    let mut a = Arbiter::new();
    let falar = |now| DrivingState {
        speaking: true,
        ..st(now)
    };
    a.push(msg("pneus", Topic::Tyres, Priority::Normal, 0), &p);
    assert_eq!(said(a.poll(st(0), &p)).as_deref(), Some("pneus"));
    a.push(msg("lado", Topic::Safety, Priority::Critical, 500), &p);
    assert_eq!(said(a.poll(falar(500), &p)).as_deref(), Some("!lado"));
    a.finished_speaking(1_500);
    assert_eq!(a.poll(st(3_900), &p), None, "respeita o intervalo");
    let outra_vez = a.poll(st(4_000), &p);
    assert!(matches!(&outra_vez, Some(Decision::Say(m)) if m.is_repeat()));
    assert_eq!(said(outra_vez).as_deref(), Some("pneus"));
    // Cortada outra vez: já chega.
    a.push(msg("lado", Topic::Safety, Priority::Critical, 4_500), &p);
    assert_eq!(said(a.poll(falar(4_500), &p)).as_deref(), Some("!lado"));
    a.finished_speaking(5_500);
    assert_eq!(a.poll(st(9_000), &p), None);
    // Dita até ao fim: não volta.
    let mut a = Arbiter::new();
    a.push(msg("pneus", Topic::Tyres, Priority::Normal, 0), &p);
    assert!(a.poll(st(0), &p).is_some());
    a.finished_speaking(2_000);
    a.push(msg("lado", Topic::Safety, Priority::Critical, 2_500), &p);
    assert_eq!(said(a.poll(st(2_500), &p)).as_deref(), Some("lado"));
    assert_eq!(a.poll(st(9_000), &p), None);
    // O que só valia naquele instante (uma distância) também não.
    let mut a = Arbiter::new();
    let dist = msg("distancia", Topic::Gaps, Priority::Low, 0).only_now();
    a.push(dist, &p);
    assert!(a.poll(st(0), &p).is_some());
    a.push(msg("lado", Topic::Safety, Priority::Critical, 500), &p);
    assert_eq!(said(a.poll(falar(500), &p)).as_deref(), Some("!lado"));
    a.finished_speaking(1_500);
    assert_eq!(a.poll(st(9_000), &p), None);
}

/// O piloto carrega no botão a meio de uma frase: volta à fila a que quem chama disser, também à segunda vez,
/// para se dizer do princípio. O que só valia naquele instante, e o que é crítico, não.
#[test]
fn what_the_driver_cut_comes_back_if_it_matters() {
    let p = DriverPrefs::default();
    let com = |m: Message, volta: bool| {
        let mut a = Arbiter::new();
        a.push(m, &p);
        let mut ditas = 0;
        for now in [0, 4_000, 8_000] {
            ditas += u8::from(a.poll(st(now), &p).is_some());
            a.driver_cuts(now + 500, |_| volta);
            assert_eq!(a.poll(st(now + 600), &p), None, "respeita o intervalo");
        }
        ditas
    };
    let pen = || msg("pen", Topic::TrackLimits, Priority::High, 0);
    assert_eq!((com(pen(), true), com(pen(), false)), (3, 1));
    assert_eq!(com(pen().only_now(), true), 1);
    assert_eq!(
        com(msg("sc", Topic::Safety, Priority::Critical, 0), true),
        1
    );
}

/// Enquanto o piloto falava por cima da penalização antiga, chegou outra: é essa que se ouve.
#[test]
fn what_the_driver_cut_does_not_replace_the_new_one() {
    let p = DriverPrefs::default();
    let com = |texto: &str, now| {
        let (tema, alta) = (Topic::TrackLimits, Priority::High);
        Message::new("pen", tema, alta, texto, now, 20_000)
    };
    let mut a = Arbiter::new();
    a.push(com("cinco", 0), &p);
    assert!(a.poll(st(0), &p).is_some());
    a.push(com("dez", 400), &p);
    a.driver_cuts(500, |_| true);
    let fila: Vec<&str> = a.pending().iter().map(|m| m.text.as_str()).collect();
    assert_eq!(fila, ["dez"]);
    assert!(!a.pending()[0].is_repeat());
}

/// O que ele cortou espera por se saber o que disse: pode ter respondido. As outras não esperam por isso, e a
/// que ia caducar também não.
#[test]
fn what_the_driver_cut_waits_for_what_he_said() {
    let p = DriverPrefs::default();
    let pen = |ttl| {
        let (tema, alta) = (Topic::TrackLimits, Priority::High);
        Message::new("pen", tema, alta, "pen", 0, ttl)
    };
    let cortada = |ttl| {
        let mut a = Arbiter::new();
        a.push(pen(ttl), &p);
        assert!(a.poll(st(0), &p).is_some());
        a.driver_cuts(500, |_| true);
        a.finished_speaking(2_000);
        a.driver_done(2_000);
        a
    };
    let quando = |mut a: Arbiter, ouviu: Option<u64>| {
        (20..=200u64).map(|k| k * 100).find(|&t| {
            if ouviu == Some(t) {
                a.driver_heard();
            }
            a.poll(st(t), &p).is_some()
        })
    };
    // Sem se saber o que ele disse, ao fim de um prazo curto; sabendo-se, já (passado o intervalo).
    assert_eq!(quando(cortada(20_000), None), Some(2_000 + HEAR_OUT_MS));
    assert_eq!(quando(cortada(20_000), Some(5_000)), Some(5_000));
    assert_eq!(
        quando(cortada(20_000), Some(2_300)),
        Some(2_000 + MIN_GAP_MS)
    );
    // Caducava à espera: não espera.
    assert_eq!(quando(cortada(5_000), None), Some(2_000 + MIN_GAP_MS));
    // Outra que chegue entretanto sai à hora dela.
    let mut a = cortada(20_000);
    a.push(msg("asa", Topic::Safety, Priority::High, 3_000), &p);
    let ditas = (30..=60u64).filter_map(|k| said(a.poll(st(k * 100), &p)));
    assert_eq!(ditas.collect::<Vec<_>>(), ["asa"]);
    // O relógio voltou atrás: não fica presa.
    let mut a = cortada(200_000);
    a.driver_done(90_000);
    assert_eq!(quando(a, None), Some(2_000 + MIN_GAP_MS));
}

/// Um flashback esvazia a fila, mas a bandeira que se está a dizer acaba de se dizer, se ainda for
/// verdade: um carro ao lado espera por ela, como sempre. O aviso de lado não: esse carro já lá não
/// está. Nem a bandeira que o flashback desfez.
#[test]
fn a_flag_being_said_when_a_flashback_comes_is_still_said_whole() {
    let p = DriverPrefs::default();
    let falar = |now| DrivingState {
        speaking: true,
        ..st(now)
    };
    let diz = |antes: Message, vale: bool| {
        let mut a = Arbiter::new();
        a.push(antes, &p);
        assert!(a.poll(st(0), &p).is_some());
        a.push(msg("dica", Topic::Braking, Priority::Normal, 100), &p);
        assert_eq!(a.clear_except(|_| false, |_| vale).len(), 1);
        a.push(msg("lado", Topic::Safety, Priority::Critical, 200), &p);
        let corta = said(a.poll(falar(200), &p));
        a.finished_speaking(1_500);
        (corta, said(a.poll(st(1_500), &p)))
    };
    let bandeira = msg("bandeira", Topic::Safety, Priority::Critical, 0);
    let (corta, depois) = diz(bandeira.clone(), true);
    assert_eq!(corta, None, "a bandeira ouve-se inteira");
    assert_eq!(depois.as_deref(), Some("lado"));
    // Dita até ao fim, não volta.
    for (m, vale) in [(bandeira.clone(), false), (bandeira.only_now(), true)] {
        let (corta, depois) = diz(m, vale);
        assert_eq!((corta.as_deref(), depois), (Some("!lado"), None));
    }
}

/// Com um carro ao lado, os conselhos de curva esperam; o resto não espera por eles.
#[test]
fn corner_advice_waits_for_the_car_alongside_to_leave() {
    let p = DriverPrefs::default();
    let mut a = Arbiter::new();
    let ao_lado = |now| DrivingState {
        alongside: true,
        ..st(now)
    };
    a.push(msg("corner.5", Topic::Braking, Priority::Normal, 0), &p);
    a.push(msg("combustivel", Topic::Fuel, Priority::Normal, 10), &p);
    assert_eq!(said(a.poll(ao_lado(0), &p)).as_deref(), Some("combustivel"));
    assert_eq!(a.poll(ao_lado(5_000), &p), None);
    assert_eq!(said(a.poll(st(5_020), &p)).as_deref(), Some("corner.5"));
    assert_eq!(a.poll(ao_lado(9_000), &p), None);
    // Ninguém saiu a tempo: já não serve.
    assert_eq!(a.poll(st(10_000), &p), None);
    assert!(a.pending().is_empty());
}

#[test]
fn information_that_can_wait_stays_out_of_the_traffic() {
    let p = DriverPrefs::default();
    let mut a = Arbiter::new();
    a.push(msg("lado", Topic::Safety, Priority::Critical, 0), &p);
    assert!(a.poll(st(0), &p).is_some());
    a.push(msg("distancia", Topic::Gaps, Priority::Low, 100), &p);
    a.push(msg("conselho", Topic::Braking, Priority::Normal, 200), &p);
    assert_eq!(said(a.poll(st(3_000), &p)).as_deref(), Some("conselho"));
    assert_eq!(a.poll(st(CALM_MS - 1), &p), None);
    assert_eq!(said(a.poll(st(CALM_MS), &p)).as_deref(), Some("distancia"));
}

/// Com um carro logo à frente, travar mais tarde era bater-lhe: espera. O resto diz-se.
#[test]
fn braking_later_waits_while_there_is_a_car_close_ahead() {
    let p = DriverPrefs::default();
    let atras = |now_ms| DrivingState {
        close_ahead: true,
        ..st(now_ms)
    };
    let tarde = |key: &str| Message {
        later_m: Some(40.0),
        ..msg(key, Topic::Braking, Priority::Normal, 0)
    };
    let mut a = Arbiter::new();
    a.push(tarde("corner.1"), &p);
    a.push(msg("corner.2", Topic::Braking, Priority::Normal, 1), &p);
    assert_eq!(said(a.poll(atras(100), &p)).as_deref(), Some("corner.2"));
    a.finished_speaking(1_000);
    assert_eq!(a.poll(atras(4_000), &p), None);
    assert_eq!(said(a.poll(st(4_100), &p)).as_deref(), Some("corner.1"));
}

// ---- Em corrida: voz a tempo ----

mod corrida;
