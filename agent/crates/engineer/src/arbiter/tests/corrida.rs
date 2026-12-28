//! As regras que só valem em corrida: o que não é urgente acaba antes da travagem, a resposta a um
//! pedido sai logo, e o que manda conduzir cala-se com carros à volta. **Tudo sintético.**

use super::*;
use crate::prefs::Detail;

/// Uma pista de 5 000 m a 50 m/s constantes (20 ms por metro), que se trava nestes sítios.
const LEN: f32 = 5_000.0;
const TRAVAGENS: [f32; 2] = [1_600.0, 3_000.0];

fn ate(d: f32) -> impl Fn(Option<f32>) -> Option<u32> {
    let ms = move |m: f32| ((m - d).rem_euclid(LEN) * 20.0).round() as u32;
    move |m| match m {
        Some(m) => Some(ms(m)),
        None => TRAVAGENS.map(ms).into_iter().min(),
    }
}

/// Faltam `ms` para a próxima travagem.
fn faltam(ms: u32) -> impl Fn(Option<f32>) -> Option<u32> {
    move |m| m.is_none().then_some(ms)
}

fn em_corrida(now_ms: u64) -> DrivingState {
    DrivingState {
        now_ms,
        racing: true,
        close_behind: Some(false),
        ..Default::default()
    }
}

/// As frases duram o que o texto diz ("3400 …").
fn arbitro() -> Arbiter {
    let mut a = Arbiter::new();
    a.set_recorded(
        Recorded::default().with_ms(|t| t.split(' ').next().and_then(|n| n.parse().ok())),
    );
    a
}

fn dura(key: &str, ms: u32, p: Priority, now: u64) -> Message {
    let mut m = msg(key, Topic::Energy, p, now);
    m.text = format!("{ms} {key}");
    m
}

#[test]
fn a_phrase_only_starts_if_it_ends_before_the_braking() {
    let p = DriverPrefs::default();
    let mut a = arbitro();
    a.push(dura("comprida", 3_400, Priority::Normal, 0), &p);
    assert_eq!(a.poll_at(em_corrida(10), &faltam(3_000), &p), None);
    // A primeira não cabe: não tapa a que está atrás dela.
    a.push(dura("curta", 1_200, Priority::Normal, 20), &p);
    let d = a.poll_at(em_corrida(30), &faltam(3_000), &p);
    assert_eq!(said(d).as_deref(), Some("curta"));
    a.finished_speaking(1_300);
    // Tem de acabar 300 ms antes, à justa não chega.
    assert_eq!(a.poll_at(em_corrida(4_000), &faltam(3_700), &p), None);
    let d = a.poll_at(em_corrida(4_100), &faltam(3_701), &p);
    assert_eq!(said(d).as_deref(), Some("comprida"));
}

/// "Box nesta volta.", por iniciativa do engenheiro: espera um pouco por um sítio onde caiba, e depois sai como
/// as outras frases importantes. Fora de corrida não espera.
#[test]
fn an_order_that_is_not_safety_waits_a_little_for_a_place_where_it_fits() {
    let p = DriverPrefs::default();
    let ordem = |ms| {
        let mut m = dura("ordem", 1_000, Priority::High, 0).when_it_fits(ms);
        m.expires_ms = 90_000;
        m
    };
    let quando = |ms, s: DrivingState, falta| {
        let mut a = arbitro();
        a.push(ordem(ms), &p);
        a.poll_at(s, &faltam(falta), &p).is_some()
    };
    assert!(!quando(10_000, em_corrida(9_999), 1_300));
    assert!(quando(10_000, em_corrida(10), 1_301), "cabe");
    assert!(quando(10_000, em_corrida(10_000), 1_300), "já esperou");
    assert!(quando(10_000, st(10), 1_300), "treino");
    assert!(quando(0, em_corrida(10), 1_300), "as outras importantes");
    let na_curva = DrivingState {
        in_corner: true,
        ..em_corrida(20_000)
    };
    assert!(
        !quando(10_000, na_curva, 1_300),
        "nem então dentro de uma curva"
    );
}

#[test]
fn it_leaves_more_room_when_the_car_gets_there_sooner() {
    let p = DriverPrefs::default();
    let mut a = arbitro();
    a.push(dura("x", 1_000, Priority::Normal, 0), &p);
    let depressa = DrivingState {
        hurried: true,
        ..em_corrida(10)
    };
    assert_eq!(a.poll_at(depressa, &faltam(1_700), &p), None);
    assert!(a.poll_at(depressa, &faltam(1_701), &p).is_some());
}

/// Fora de corrida, sem medida, ou com a preferência de falar nas curvas: como sempre foi.
#[test]
fn the_rule_is_only_for_races_with_a_reference() {
    let p = DriverPrefs::default();
    let mut nas_curvas = DriverPrefs::default();
    nas_curvas.speak_in_corners = true;
    let diz = |s: DrivingState, falta: Option<u32>, p: &DriverPrefs| {
        let mut a = arbitro();
        a.push(dura("x", 3_400, Priority::Normal, 0), p);
        a.poll_at(s, &|_| falta, p).is_some()
    };
    assert!(!diz(em_corrida(10), Some(500), &p));
    assert!(diz(st(10), Some(500), &p), "treino ou qualificação");
    assert!(diz(em_corrida(10), None, &p), "sem referência");
    assert!(diz(em_corrida(10), Some(500), &nas_curvas));
    // Sem ligar nada disto (o `poll` de sempre), também em corrida.
    let mut a = arbitro();
    a.push(dura("x", 3_400, Priority::Normal, 0), &p);
    assert!(a.poll(em_corrida(10), &p).is_some());
}

/// Perigo, penalização, chuva, dano e qualquer tema obrigatório saem no mesmo instante que num
/// treino, por mais perto que esteja a travagem e com carros dos dois lados.
#[test]
fn safety_and_rules_go_out_exactly_as_before() {
    let p = DriverPrefs::default();
    for (topic, prioridade, texto) in [
        (
            Topic::Safety,
            Priority::Critical,
            "Carro parado na pista, cuidado.",
        ),
        (
            Topic::TrackLimits,
            Priority::High,
            "Curva 3: trava 15 metros mais cedo.",
        ),
        (Topic::Safety, Priority::High, "Chuva dentro de 5 minutos."),
        (
            Topic::Safety,
            Priority::Normal,
            "Com esta chuva, trava mais cedo.",
        ),
        (
            Topic::TrackLimits,
            Priority::Normal,
            "Curva 3: trava 15 metros mais cedo.",
        ),
        (Topic::Fuel, Priority::High, "Uma frase importante."),
    ] {
        let instante = |racing: bool| {
            let mut a = Arbiter::new();
            a.on_lap(1);
            // O orçamento já está gasto.
            for i in 0..5 {
                a.push(dura(&format!("g{i}"), 100, Priority::Normal, 0), &p);
                a.poll_at(em_corrida(i * 3_000), &faltam(90_000), &p);
            }
            a.finished_speaking(15_000);
            a.push(
                Message::new("k", topic, prioridade, texto, 15_100, 60_000),
                &p,
            );
            (15_100..40_000).step_by(50).find(|&t| {
                let s = DrivingState {
                    now_ms: t,
                    in_corner: t < 16_000,
                    alongside: true,
                    close_behind: Some(true),
                    close_ahead: true,
                    hurried: true,
                    racing,
                    ..Default::default()
                };
                matches!(a.poll_at(s, &faltam(1), &p), Some(Decision::Say(m) | Decision::Interrupt(m)) if m.key == "k")
            })
        };
        assert!(instante(false).is_some(), "{texto}");
        assert_eq!(instante(true), instante(false), "{texto}");
    }
}

/// Um conselho criado a 600 m da travagem, ou na reta de antes, ouve-se a tempo de o usar.
#[test]
fn advice_with_a_window_is_said_there_and_only_there() {
    let p = DriverPrefs::default();
    let janela = SayWindow::before(3_000.0, LEN);
    assert_eq!((janela.from_m, janela.brake_m), (2_400.0, 3_000.0));
    // De onde se diz um conselho criado em `criado` m, com a voz livre a partir de `livre` m.
    let onde = |criado: f32, livre: f32, racing: bool, ms: u32| {
        let mut a = arbitro();
        let agora = |d: f32| ((d - criado) * 20.0) as u64;
        let mut m = dura("corner.4", ms, Priority::Normal, 0).within(janela);
        m.expires_ms = 90_000;
        a.push(m, &p);
        let mut d = criado;
        while d < criado + LEN {
            let s = DrivingState {
                now_ms: agora(d),
                speaking: d < livre,
                racing,
                ..Default::default()
            };
            if a.poll_at(s, &ate(d), &p).is_some() {
                return Some(d);
            }
            d += 10.0;
        }
        assert!(a.pending().is_empty(), "saiu da fila");
        assert_eq!(
            a.take_unheard().len(),
            1,
            "quem o criou sabe que não se ouviu"
        );
        None
    };
    for racing in [true, false] {
        assert_eq!(onde(2_400.0, 0.0, racing, 3_800), Some(2_400.0));
        assert_eq!(
            onde(1_700.0, 0.0, racing, 3_800),
            Some(2_400.0),
            "reta de antes"
        );
        // 3,8 s e 1,5 s de margem são 265 m: aos 2 730 ainda acaba a tempo.
        assert_eq!(onde(2_400.0, 2_730.0, racing, 3_800), Some(2_730.0));
        assert_eq!(onde(2_400.0, 2_750.0, racing, 3_800), None, "já não cabe");
    }
}

#[test]
fn a_window_can_cross_the_line() {
    let p = DriverPrefs::default();
    let janela = SayWindow::before(200.0, LEN);
    assert_eq!(janela.from_m, 4_600.0);
    let diz = |d: f32| {
        let mut a = arbitro();
        a.push(
            dura("corner.1", 1_000, Priority::Normal, 0).within(janela),
            &p,
        );
        let dito = a.poll_at(em_corrida(10), &ate(d), &p).is_some();
        (dito, a.pending().len())
    };
    assert_eq!(diz(4_500.0), (false, 1), "ainda não");
    assert_eq!(diz(4_700.0), (true, 0));
    assert_eq!(diz(10.0), (true, 0), "já depois da meta");
    assert_eq!(diz(100.0), (false, 0), "tarde demais");
    // Sem saber onde está, espera: não se diz num sítio qualquer.
    let mut a = arbitro();
    a.push(
        dura("corner.1", 1_000, Priority::Normal, 0).within(janela),
        &p,
    );
    assert_eq!(a.poll(em_corrida(10), &p), None);
    assert_eq!(a.pending().len(), 1);
}

/// "Levanta o pé" entrou na fila sem ninguém atrás; chegou um carro: não se diz. Se o jogo não diz onde
/// andam os outros, também não. O resto depende do que manda fazer.
#[test]
fn what_he_is_told_to_do_depends_on_the_cars_around() {
    let p = DriverPrefs::default();
    let diz = |texto: &str, alongside: bool, atras: Option<bool>, racing: bool| {
        let mut a = Arbiter::new();
        a.push(
            Message::new("k", Topic::Energy, Priority::Normal, texto, 0, 10_000),
            &p,
        );
        let s = DrivingState {
            alongside,
            close_behind: atras,
            racing,
            ..st(10)
        };
        a.poll_at(s, &faltam(20_000), &p).is_some()
    };
    let levanta = "Levanta o pé antes da curva 8.";
    let guarda = "Guarda energia na reta para a saída da curva 8.";
    let bateria = "Bateria cheia, podes gastar.";
    for (texto, sozinho, ao_lado, atras) in [
        (levanta, true, false, false),
        (guarda, true, false, true),
        (bateria, true, true, true),
    ] {
        assert_eq!(diz(texto, false, Some(false), true), sozinho, "{texto}");
        assert_eq!(diz(texto, true, Some(false), true), ao_lado, "{texto}");
        assert_eq!(diz(texto, false, Some(true), true), atras, "{texto}");
        assert_eq!(diz(texto, false, None, true), atras, "{texto}");
        assert!(diz(texto, false, None, false), "fora de corrida: {texto}");
        assert!(
            diz(texto, true, Some(true), false),
            "fora de corrida: {texto}"
        );
    }
    // Espera que ele se vá embora.
    let mut a = Arbiter::new();
    a.push(
        Message::new("k", Topic::Energy, Priority::Normal, levanta, 0, 10_000),
        &p,
    );
    let mut s = em_corrida(10);
    s.close_behind = Some(true);
    assert_eq!(a.poll_at(s, &faltam(20_000), &p), None);
    assert!(a.poll_at(em_corrida(2_000), &faltam(20_000), &p).is_some());
}

fn resposta(ms: u32, now: u64) -> Message {
    let mut m = dura("voice_reply", ms, Priority::High, now);
    m.topic = Topic::Safety;
    m.reply()
}

#[test]
fn a_reply_does_not_wait_for_the_gap_between_phrases() {
    let p = DriverPrefs::default();
    let instante = |racing: bool, in_corner: bool| {
        let mut a = arbitro();
        a.push(dura("x", 500, Priority::Normal, 0), &p);
        assert!(
            a.poll_at(DrivingState { racing, ..st(10) }, &faltam(20_000), &p)
                .is_some()
        );
        a.finished_speaking(1_000);
        a.push(resposta(700, 1_000), &p);
        (1_000..9_000).step_by(100).find(|&t| {
            let s = DrivingState {
                racing,
                in_corner: in_corner && t < 1_500,
                ..st(t)
            };
            a.poll_at(s, &faltam(20_000), &p).is_some()
        })
    };
    assert_eq!(instante(true, false), Some(1_000));
    assert_eq!(
        instante(true, true),
        Some(1_500),
        "no primeiro momento de reta"
    );
    assert_eq!(
        instante(false, false),
        Some(3_500),
        "num treino, como sempre"
    );
}

#[test]
fn danger_still_goes_ahead_of_a_reply_and_cuts_it() {
    let p = DriverPrefs::default();
    let mut a = arbitro();
    a.push(resposta(700, 0), &p);
    a.push(msg("lado", Topic::Safety, Priority::Critical, 0), &p);
    assert_eq!(
        said(a.poll_at(em_corrida(10), &faltam(20_000), &p)).as_deref(),
        Some("lado")
    );
    a.finished_speaking(800);
    assert_eq!(
        said(a.poll_at(em_corrida(900), &faltam(20_000), &p)).as_deref(),
        Some("voice_reply")
    );
    a.push(msg("lado", Topic::Safety, Priority::Critical, 1_000), &p);
    let s = DrivingState {
        speaking: true,
        ..em_corrida(1_000)
    };
    assert_eq!(
        said(a.poll_at(s, &faltam(20_000), &p)).as_deref(),
        Some("!lado")
    );
    // Cortada, volta a dizer-se do princípio.
    a.finished_speaking(2_000);
    assert_eq!(
        said(a.poll_at(em_corrida(2_100), &faltam(20_000), &p)).as_deref(),
        Some("voice_reply")
    );
}

/// Uma resposta comprida espera 20 s por uma reta onde caiba; depois sai na mais comprida da volta.
/// Ao fim de 90 s já não se diz.
#[test]
fn a_long_reply_goes_out_on_the_longest_straight_at_the_latest() {
    let p = DriverPrefs::default();
    let diz = |t: u64, falta: u32, longest_straight: bool| {
        let mut a = arbitro();
        a.push(resposta(6_000, 0), &p);
        assert_eq!(a.late_reply(t), t >= REPLY_WAIT_MS);
        let s = DrivingState {
            longest_straight,
            ..em_corrida(t)
        };
        a.poll_at(s, &faltam(falta), &p).is_some()
    };
    assert!(diz(100, 6_301, false), "cabe");
    assert!(!diz(100, 5_000, true), "ainda pode aparecer uma onde caiba");
    assert!(!diz(20_000, 5_000, false) && diz(20_000, 5_000, true));
    assert!(diz(89_999, 5_000, true) && !diz(90_000, 5_000, true));
    // Uma frase qualquer não tem esse direito.
    let mut a = arbitro();
    let mut m = dura("x", 6_000, Priority::Normal, 0);
    m.expires_ms = 90_000;
    a.push(m, &p);
    assert!(!a.late_reply(30_000));
    let s = DrivingState {
        longest_straight: true,
        ..em_corrida(30_000)
    };
    assert_eq!(a.poll_at(s, &faltam(5_000), &p), None);
}

/// O piloto muda a velocidade da voz com frases à espera: voltam a medir-se.
#[test]
fn the_queue_is_measured_again_when_the_voice_speed_changes() {
    let mut p = DriverPrefs::default();
    let mut a = arbitro();
    a.push(dura("x", 3_000, Priority::Normal, 0), &p);
    assert_eq!(a.pending()[0].ms, 3_000);
    assert_eq!(a.poll_at(em_corrida(10), &faltam(2_500), &p), None);
    p.voice_rate_pct = 150;
    assert!(a.poll_at(em_corrida(20), &faltam(2_500), &p).is_some());
    // E também quando a voz muda de língua.
    a.push(dura("y", 3_000, Priority::Normal, 0), &p);
    a.set_recorded(Recorded::default().with_ms(|_| Some(900)));
    assert_eq!(a.pending()[0].ms, 600);
}

#[test]
fn what_nobody_heard_goes_back_to_who_made_it() {
    let mut p = DriverPrefs::default();
    let mut a = Arbiter::new();
    let chaves =
        |a: &mut Arbiter| -> Vec<String> { a.take_unheard().into_iter().map(|m| m.key).collect() };
    a.push(msg("caduca", Topic::Fuel, Priority::Normal, 0), &p);
    a.push(msg("trocada", Topic::Fuel, Priority::Normal, 5_000), &p);
    a.push(msg("trocada", Topic::Fuel, Priority::Normal, 6_000), &p);
    a.push(msg("dita", Topic::Fuel, Priority::High, 6_000), &p);
    assert_eq!(said(a.poll(st(10_000), &p)).as_deref(), Some("dita"));
    assert_eq!(chaves(&mut a), ["caduca"]);
    assert_eq!(chaves(&mut a), [""; 0], "uma vez só");
    assert!(a.withdraw(|m| m.key == "trocada"));
    assert_eq!(chaves(&mut a), ["trocada"]);
    // Quem a fez é que a retira (sem texto): não a quer de volta.
    a.push(msg("retirada", Topic::Fuel, Priority::Normal, 10_000), &p);
    let mut vazia = msg("retirada", Topic::Fuel, Priority::Normal, 10_000);
    vazia.text.clear();
    a.push(vazia, &p);
    assert_eq!(chaves(&mut a), [""; 0]);
    // Tema silenciado: a que já esperava saiu; a que nem entrou não conta.
    a.push(msg("calada", Topic::Tyres, Priority::Normal, 10_000), &p);
    p.mute(Topic::Tyres);
    a.push(msg("nem_entra", Topic::Tyres, Priority::Normal, 10_000), &p);
    a.poll(st(10_100), &p);
    assert_eq!(chaves(&mut a), ["calada"]);
}

#[test]
fn what_had_no_room_is_unheard_and_the_list_has_a_limit() {
    let p = DriverPrefs::default();
    let mut a = Arbiter::new();
    for i in 0..MAX_QUEUE {
        a.push(
            msg(&format!("n{i}"), Topic::Fuel, Priority::Normal, i as u64),
            &p,
        );
    }
    a.push(msg("elogio", Topic::Fuel, Priority::Low, 20), &p);
    a.push(msg("alta", Topic::Fuel, Priority::High, 20), &p);
    let fora: Vec<String> = a.take_unheard().into_iter().map(|m| m.key).collect();
    assert_eq!(
        fora,
        ["elogio", "n0"],
        "a que não entrou e a que deu o lugar"
    );
    for i in 0..100 {
        a.push(msg("elogio", Topic::Fuel, Priority::Low, 21 + i), &p);
    }
    assert_eq!(a.take_unheard().len(), MAX_UNHEARD);
    // Sessão nova: já não interessam a ninguém.
    a.push(msg("elogio", Topic::Fuel, Priority::Low, 200), &p);
    a.clear();
    assert!(a.take_unheard().is_empty());
}

/// Corre uma volta: entrega estas mensagens e devolve as que se ouvem.
fn volta(a: &mut Arbiter, n: u8, msgs: Vec<Message>, p: &DriverPrefs) -> Vec<String> {
    let t0 = u64::from(n) * 100_000;
    a.on_lap(n);
    for mut m in msgs {
        (m.created_ms, m.expires_ms) = (t0, t0 + 90_000);
        a.push(m, p);
    }
    let mut ditas = Vec::new();
    for t in (t0..t0 + 90_000).step_by(1_000) {
        ditas.extend(said(a.poll_at(em_corrida(t), &faltam(20_000), p)));
    }
    ditas
}

#[test]
fn a_lap_has_a_budget_of_phrases() {
    let mut p = DriverPrefs::default();
    let conselhos = || {
        let temas = [
            Topic::Braking,
            Topic::Throttle,
            Topic::CornerSpeed,
            Topic::Energy,
            Topic::Energy,
            Topic::Fuel,
            Topic::Tyres,
        ];
        let mut v: Vec<Message> = (0..7)
            .map(|i| msg(&format!("c{i}"), temas[i], Priority::Normal, 0))
            .collect();
        v.push(msg("pen", Topic::TrackLimits, Priority::High, 0));
        v.push(msg("lado", Topic::Safety, Priority::Critical, 0));
        v.push(msg("amarela", Topic::Safety, Priority::Critical, 0));
        v
    };
    let mut a = Arbiter::new();
    let ditas = volta(&mut a, 1, conselhos(), &p);
    assert_eq!(ditas[..3], ["lado", "amarela", "pen"]);
    // O combustível primeiro, depois duas de curva: a volta está cheia.
    assert_eq!(ditas[3..], ["c5", "c0", "c1"]);
    // Volta nova: recomeça.
    assert_eq!(volta(&mut a, 2, conselhos(), &p).len(), 6);
    p.detail = Detail::Minimal;
    assert_eq!(volta(&mut a, 3, conselhos(), &p).len(), 4);
    p.detail = Detail::Full;
    assert_eq!(volta(&mut a, 4, conselhos(), &p).len(), 8);
}

/// Sem ninguém a dizer em que volta vai, ou fora de corrida, não há orçamento.
#[test]
fn without_a_lap_or_a_race_there_is_no_budget() {
    let p = DriverPrefs::default();
    let ouve = |racing: bool, com_volta: bool| {
        let mut a = Arbiter::new();
        if com_volta {
            a.on_lap(1);
        }
        for i in 0..8 {
            a.push(
                msg(&format!("c{i}"), Topic::Energy, Priority::Normal, 0),
                &p,
            );
        }
        (0..10_000)
            .step_by(100)
            .filter(|&t| {
                let s = DrivingState { racing, ..st(t) };
                a.poll_at(s, &faltam(20_000), &p).is_some()
            })
            .count()
    };
    assert_eq!(ouve(true, true), 1);
    assert_eq!((ouve(false, true), ouve(true, false)), (4, 4));
    // O que se ouviu antes de as regras de corrida se ligarem não gasta a volta.
    let mut a = Arbiter::new();
    a.on_lap(1);
    for (t, racing) in [(0, false), (5_000, true)] {
        a.push(msg("c", Topic::Energy, Priority::Normal, t), &p);
        let s = DrivingState { racing, ..st(t) };
        assert!(a.poll_at(s, &faltam(20_000), &p).is_some());
    }
}

/// Uma frase cortada por um aviso e dita outra vez conta uma vez.
#[test]
fn a_phrase_cut_and_said_again_counts_once() {
    let mut p = DriverPrefs::default();
    p.detail = Detail::Minimal;
    let mut a = Arbiter::new();
    a.on_lap(1);
    a.push(msg("a", Topic::Energy, Priority::Normal, 0), &p);
    assert!(a.poll_at(em_corrida(0), &faltam(20_000), &p).is_some());
    a.push(msg("lado", Topic::Safety, Priority::Critical, 500), &p);
    let s = DrivingState {
        speaking: true,
        ..em_corrida(500)
    };
    assert_eq!(
        said(a.poll_at(s, &faltam(20_000), &p)).as_deref(),
        Some("!lado")
    );
    a.finished_speaking(1_500);
    // A volta só tinha uma frase, e já se contou: repete-se na mesma.
    let d = a.poll_at(em_corrida(4_100), &faltam(20_000), &p);
    assert!(matches!(d, Some(Decision::Say(m)) if m.key == "a" && m.is_repeat()));
}

/// Uma resposta pode esperar muito por uma reta onde caiba. O que é de segurança ou de regras e chegou
/// entretanto passa-lhe à frente, e a resposta não aproveita o intervalo entre frases para sair antes.
#[test]
fn safety_and_rules_go_ahead_of_an_older_reply() {
    let p = DriverPrefs::default();
    for (topic, prioridade) in [
        (Topic::TrackLimits, Priority::High),
        (Topic::Safety, Priority::High),
        (Topic::Tyres, Priority::High),
        // O conselho de chuva: não é urgente, mas é segurança.
        (Topic::Safety, Priority::Normal),
    ] {
        // As frases que saem, com a voz calada desde os 40 000 ms.
        let ordem = |com_resposta: bool| {
            let mut a = arbitro();
            if com_resposta {
                a.push(resposta(3_000, 0), &p);
                assert_eq!(a.poll_at(em_corrida(30_000), &faltam(2_000), &p), None);
            }
            a.finished_speaking(40_000);
            let mut m = dura("aviso", 1_000, prioridade, 40_100);
            (m.topic, m.expires_ms) = (topic, 60_000);
            a.push(m, &p);
            let mut ditas = Vec::new();
            for t in (40_100..60_000).step_by(100) {
                let d = a.poll_at(em_corrida(t), &faltam(20_000), &p);
                ditas.extend(said(d).map(|k| (t, k)));
            }
            ditas
        };
        let com = ordem(true);
        assert_eq!(com[0], ordem(false)[0], "{topic:?}");
        assert_eq!(com[0], (42_500, "aviso".into()));
        assert_eq!(com[1].1, "voice_reply");
    }
}

/// Começa a chover: o aviso, a ordem de parar e só depois o conselho de conduzir. Com um conselho a meio, o
/// aviso corta-o na mesma e o resto sai pela mesma ordem.
#[test]
fn the_call_to_stop_goes_before_the_rain_tip() {
    let p = DriverPrefs::default();
    for a_falar in [false, true] {
        let mut a = arbitro();
        if a_falar {
            a.push(dura("dica", 3_000, Priority::Normal, 0), &p);
            let d = a.poll_at(em_corrida(0), &faltam(20_000), &p);
            assert_eq!(said(d).as_deref(), Some("dica"));
        }
        for (key, topic, prioridade) in [
            ("chuva", Topic::Safety, Priority::High),
            ("trava-mais-cedo", Topic::Safety, Priority::Normal),
            ("parar", Topic::Tyres, Priority::High),
        ] {
            let mut m = dura(key, 2_000, prioridade, 1_000);
            m.topic = topic;
            a.push(m, &p);
        }
        let (mut ditas, mut ate) = (Vec::new(), if a_falar { 3_000 } else { 0 });
        for t in (1_000..20_000).step_by(100) {
            let s = DrivingState {
                speaking: t < ate,
                ..em_corrida(t)
            };
            if t == ate {
                a.finished_speaking(t);
            }
            if let Some(k) = said(a.poll_at(s, &faltam(20_000), &p)) {
                ate = t + 2_000;
                ditas.push((t, k));
            }
        }
        let corta = if a_falar { "!chuva" } else { "chuva" };
        let certo = [
            (1_000, corta),
            (5_500, "parar"),
            (10_000, "trava-mais-cedo"),
        ];
        assert_eq!(ditas, certo.map(|(t, k)| (t, k.to_string())));
    }
}

/// Com a voz livre, uma ordem de parar que chegou primeiro não passa à frente de um aviso de segurança ou de
/// regras: ele saía segundos depois, ou caducava e ninguém o ouvia.
#[test]
fn a_warning_does_not_wait_for_an_older_call_to_stop() {
    let p = DriverPrefs::default();
    for (topic, vale) in [(Topic::Safety, 5_000), (Topic::TrackLimits, 20_000)] {
        let mut a = arbitro();
        // Ouve uma resposta até aos 2 s. Entretanto chegam a ordem e, logo a seguir, o aviso.
        a.push(resposta(2_000, 0), &p);
        assert!(a.poll_at(em_corrida(0), &faltam(20_000), &p).is_some());
        let mut parar = dura("parar", 2_000, Priority::High, 1_000);
        (parar.topic, parar.expires_ms) = (Topic::Tyres, 21_000);
        let mut aviso = dura("aviso", 2_000, Priority::High, 1_200);
        (aviso.topic, aviso.expires_ms) = (topic, 1_200 + vale);
        a.push(parar, &p);
        a.push(aviso, &p);
        a.finished_speaking(2_000);
        let (mut ditas, mut ate) = (Vec::new(), 0);
        for t in (2_000..20_000).step_by(100) {
            let s = DrivingState {
                speaking: t < ate,
                ..em_corrida(t)
            };
            if t == ate {
                a.finished_speaking(t);
            }
            if let Some(k) = said(a.poll_at(s, &faltam(20_000), &p)) {
                ate = t + 2_000;
                ditas.push((t, k));
            }
        }
        let certo = [(4_500, "aviso"), (9_000, "parar")];
        assert_eq!(ditas, certo.map(|(t, k)| (t, k.to_string())), "{topic:?}");
    }
}

/// Entre conselhos, os da paragem, dos pneus e do combustível saem antes das dicas de curva.
#[test]
fn stopping_and_saving_go_ahead_of_a_corner_tip() {
    let p = DriverPrefs::default();
    let primeira = |racing: bool| {
        let mut a = arbitro();
        for (key, topic, criada) in [("corner.3", Topic::Braking, 0), ("fuel", Topic::Fuel, 10)] {
            let mut m = dura(key, 1_000, Priority::Normal, criada);
            m.topic = topic;
            a.push(m, &p);
        }
        said(a.poll_at(DrivingState { racing, ..st(20) }, &faltam(20_000), &p))
    };
    assert_eq!(primeira(true).as_deref(), Some("fuel"));
    assert_eq!(primeira(false).as_deref(), Some("corner.3"), "como sempre");
}

/// Uma frase cortada que não se volta a dizer (já tinha sido cortada antes, ou só valia naquele
/// instante) volta a quem a criou, que ainda a pode dizer.
#[test]
fn a_phrase_cut_and_not_said_again_goes_back_to_who_made_it() {
    let p = DriverPrefs::default();
    let corta = |a: &mut Arbiter, t: u64| {
        a.push(msg("lado", Topic::Safety, Priority::Critical, t), &p);
        let s = DrivingState {
            speaking: true,
            ..em_corrida(t)
        };
        assert_eq!(
            said(a.poll_at(s, &faltam(20_000), &p)).as_deref(),
            Some("!lado")
        );
        a.finished_speaking(t + 1_000);
    };
    let comeca = |a: &mut Arbiter, t: u64| said(a.poll_at(em_corrida(t), &faltam(20_000), &p));
    let gastos = |t: u64| {
        let mut m = msg("gastos", Topic::Tyres, Priority::Normal, t);
        m.expires_ms = 60_000;
        m
    };
    let mut a = Arbiter::new();
    a.push(gastos(0), &p);
    assert_eq!(comeca(&mut a, 0).as_deref(), Some("gastos"));
    corta(&mut a, 300);
    assert!(a.take_unheard().is_empty(), "volta a dizer-se");
    assert_eq!(comeca(&mut a, 4_000).as_deref(), Some("gastos"));
    corta(&mut a, 4_300);
    let volta = a.take_unheard();
    assert_eq!(volta.len(), 1);
    assert!(volta[0].key == "gastos" && volta[0].is_repeat());
    assert!(a.pending().is_empty());
    // Já há outra com a mesma chave à espera: é essa que se diz.
    let mut a = Arbiter::new();
    a.push(gastos(0), &p);
    comeca(&mut a, 0);
    a.push(gastos(200), &p);
    corta(&mut a, 300);
    assert!(a.take_unheard().is_empty());
    // Uma distância só valia naquele instante.
    let mut a = Arbiter::new();
    a.push(
        msg("distancia", Topic::Gaps, Priority::Low, 0).only_now(),
        &p,
    );
    comeca(&mut a, 0);
    corta(&mut a, 300);
    assert!(a.pending().is_empty());
    let volta = a.take_unheard();
    assert!(volta.len() == 1 && volta[0].is_repeat(), "{volta:?}");
}

/// O tempo até à travagem mede-se uma vez por decisão, com muitas ou poucas mensagens à espera.
#[test]
fn the_time_to_the_braking_is_measured_once_per_decision() {
    let p = DriverPrefs::default();
    let mut a = arbitro();
    let vezes = std::cell::Cell::new(0);
    let ate = |_: Option<f32>| {
        vezes.set(vezes.get() + 1);
        Some(1_000)
    };
    assert_eq!(a.poll_at(em_corrida(0), &ate, &p), None);
    assert_eq!(vezes.get(), 0, "sem nada à espera não se mede");
    for i in 0..10 {
        a.push(dura(&format!("m{i}"), 3_000, Priority::Normal, 0), &p);
    }
    assert_eq!(a.poll_at(em_corrida(10), &ate, &p), None);
    assert_eq!(vezes.get(), 1);
}

/// Quando sai o aviso, entregue aos 500 ms com `antes` a tocar desde o princípio e até aos 3 s, e como.
fn aviso_com(antes: Message, aviso: &Message, muda: fn(&mut DrivingState)) -> (u64, bool) {
    let p = DriverPrefs::default();
    let mut a = arbitro();
    a.push(antes, &p);
    assert!(a.poll_at(em_corrida(0), &faltam(20_000), &p).is_some());
    let mut entregue = false;
    for t in (0..12_000).step_by(100) {
        if t == 3_000 {
            a.finished_speaking(t);
        }
        if t >= 500 && !std::mem::replace(&mut entregue, t >= 500) {
            a.push(aviso.clone(), &p);
        }
        let mut s = DrivingState {
            speaking: t < 3_000,
            ..em_corrida(t)
        };
        muda(&mut s);
        match a.poll_at(s, &faltam(20_000), &p) {
            Some(Decision::Interrupt(m)) if m.key == aviso.key => return (t, true),
            Some(Decision::Say(m)) if m.key == aviso.key => return (t, false),
            _ => {}
        }
    }
    panic!("não saiu");
}

fn seguranca(p: Priority) -> Message {
    let mut m = msg("aviso", Topic::Safety, p, 500);
    m.expires_ms = 60_000;
    m
}

/// Uma penalização, a chuva ou um carro lento cortam um conselho que esteja a tocar, e não esperam pelo
/// intervalo depois dele.
#[test]
fn safety_and_rules_do_not_wait_for_a_phrase_that_can() {
    let conselho = || dura("corner.1", 3_000, Priority::Normal, 0);
    let info = || dura("info", 3_000, Priority::Low, 0);
    for p in [Priority::High, Priority::Normal] {
        for antes in [conselho(), info()] {
            assert_eq!(aviso_com(antes, &seguranca(p), |_| ()), (500, true));
        }
    }
    let limites = msg("aviso", Topic::TrackLimits, Priority::High, 500);
    assert_eq!(aviso_com(conselho(), &limites, |_| ()), (500, true));
    // Acabada de dizer, também não.
    let depois = |s: &mut DrivingState| s.driver_talking = s.now_ms < 3_100;
    let r = aviso_com(conselho(), &seguranca(Priority::High), depois);
    assert_eq!(r, (3_100, false));
    // Numa curva, ou com o piloto a falar, espera como sempre.
    let curva = |s: &mut DrivingState| s.in_corner = s.now_ms < 1_200;
    let r = aviso_com(conselho(), &seguranca(Priority::High), curva);
    assert_eq!(r, (1_200, true));

    // Com o que não pode esperar a tocar, e o intervalo depois dele, é como dantes. E fora de corrida.
    let mut importante = dura("x", 3_000, Priority::High, 0);
    importante.topic = Topic::Fuel;
    let mut penal = importante.clone();
    penal.topic = Topic::TrackLimits;
    for antes in [importante, penal, resposta(3_000, 0)] {
        let r = aviso_com(antes, &seguranca(Priority::High), |_| ());
        assert_eq!(r, (5_500, false));
    }
    let r = aviso_com(conselho(), &seguranca(Priority::High), |s| s.racing = false);
    assert_eq!(r, (5_500, false));
    // O que não é de segurança nem de regras também não corta.
    let mut asa = seguranca(Priority::High);
    asa.topic = Topic::Tyres;
    assert_eq!(aviso_com(conselho(), &asa, |_| ()), (5_500, false));
}

/// O conselho cortado diz-se outra vez do princípio, uma vez só, e passa atrás do que chegou primeiro.
#[test]
fn a_reply_that_yields_does_not_delay_a_warning() {
    let p = DriverPrefs::default();
    let speaking = |now, on| DrivingState {
        speaking: on,
        ..em_corrida(now)
    };
    let regra = |now| msg("limites", Topic::TrackLimits, Priority::High, now);
    for (cede, logo) in [(true, true), (false, false)] {
        // A meio dela, e no intervalo a seguir.
        for acabou in [false, true] {
            let mut a = Arbiter::new();
            let r = msg("resposta", Topic::Safety, Priority::High, 0);
            a.push(r.yielding(cede).reply(), &p);
            assert!(a.poll(em_corrida(0), &p).is_some());
            if acabou {
                a.finished_speaking(900);
            }
            a.push(regra(1_000), &p);
            let diz = a.poll(speaking(1_000, !acabou), &p);
            assert_eq!(diz.is_some(), logo, "{cede} {acabou}");
            // A que se cortou volta: quem a pediu ainda não a ouviu.
            assert_eq!(a.waiting("resposta"), logo && !acabou, "{cede} {acabou}");
        }
    }
}

#[test]
fn advice_cut_by_a_penalty_is_said_again_once() {
    let p = DriverPrefs::default();
    let mut a = arbitro();
    let mut conselho = dura("corner.1", 3_000, Priority::Normal, 0);
    conselho.expires_ms = 60_000;
    a.push(conselho, &p);
    let mut ditas = Vec::new();
    let mut ate = 0;
    for t in (0..30_000).step_by(100) {
        if t == 1_000 || t == 6_000 {
            let mut m = dura("aviso", 1_000, Priority::High, t);
            m.topic = Topic::TrackLimits;
            // Uma importante que já lá estava não passa à frente da de regras.
            let mut asa = dura("asa", 1_000, Priority::High, t - 1);
            asa.expires_ms = 60_000;
            if t == 1_000 {
                a.push(asa, &p);
            }
            a.push(m, &p);
        }
        let speaking = t < ate;
        if !speaking && ate != 0 {
            a.finished_speaking(ate);
            ate = 0;
        }
        let s = DrivingState {
            speaking,
            ..em_corrida(t)
        };
        if let Some(d) = a.poll_at(s, &faltam(20_000), &p) {
            let (Decision::Say(m) | Decision::Interrupt(m)) = &d;
            ate = t + u64::from(m.ms);
            ditas.push((t, said(Some(d)).unwrap()));
        }
    }
    let ditas: Vec<_> = ditas.iter().map(|(t, k)| (*t, k.as_str())).collect();
    assert_eq!(
        ditas,
        [
            (0, "corner.1"),
            (1_000, "!aviso"),
            (4_500, "asa"),
            (8_000, "aviso"),
            (11_500, "corner.1"),
        ]
    );
    assert!(a.take_unheard().is_empty());
}
