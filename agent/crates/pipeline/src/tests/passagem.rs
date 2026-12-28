//! O que uma curva acabou de custar, com o agente todo: "Curva 1: mais três décimas. Travaste cedo." As
//! regras puras estão nos testes de `priorities/slip.rs`. **Tudo sintético.**

use super::mudancas::{Cena, Ensaio};
use super::radio::dura;
use super::*;
use drivingai_engineer::priorities::SLIP_KEY;

/// A última curva da volta mais perto da meta: acaba nos últimos 800 metros.
pub(super) const FUNDO: Corners = [TRACK[0], TRACK[1], (3_300.0, 120.0, 3, 40.0)];

/// Trava cedo na curva 1, uns 40 metros.
pub(super) fn cedo() -> Corners {
    let mut c = TRACK;
    c[0].3 = 26.0;
    c
}

/// O mesmo na última curva.
pub(super) fn cedo_no_fim() -> Corners {
    let mut c = FUNDO;
    c[2].3 = 25.0;
    c
}

/// Passa devagar na curva 1.
pub(super) fn devagar() -> Corners {
    let mut c = TRACK;
    c[0].1 = 72.0;
    c
}

/// E na curva 2.
fn devagar_na_2() -> Corners {
    let mut c = TRACK;
    c[1].1 = 128.0;
    c
}

/// Quatro voltas boas (a primeira não conta).
fn quatro(c: &Corners) -> Ensaio {
    let mut e = Ensaio::corrida();
    e.voltas(1..=4, c);
    assert_eq!(passagens(&e), [], "{:?}", e.falas);
    e
}

/// As frases destas que se ouviram: a volta, onde (m) e o texto.
fn passagens(e: &Ensaio) -> Vec<(u8, f32, &str)> {
    let mais = e.falas.iter().filter(|f| f.2.contains(": mais "));
    mais.map(|f| (f.0, f.1, f.2.as_str())).collect()
}

/// Está uma destas à espera da vez?
fn a_espera(e: &Ensaio) -> bool {
    e.p.arbiter.waiting(SLIP_KEY)
}

/// A voz fica ocupada tantos segundos, a partir de agora.
fn ocupa(e: &mut Ensaio, s: u64) {
    let agora = e.now;
    e.p.set_conversation_duration(agora, Duration::from_secs(s));
}

/// Um erro só, numa volta: ouve-se uma vez, logo à saída da curva, e acaba antes da travagem seguinte.
#[test]
fn a_single_mistake_is_heard_once_before_the_next_braking() {
    for (erro, causa) in [(cedo(), "Travaste cedo."), (devagar(), "Passaste devagar.")] {
        let mut e = quatro(&TRACK);
        e.voltas(5..=5, &erro);
        e.voltas(6..=9, &TRACK);
        let ditas = passagens(&e);
        let [(5, d, texto)] = ditas[..] else {
            panic!("{:?}", e.falas)
        };
        assert!(texto.starts_with("Curva 1: mais ") && texto.ends_with(causa));
        assert!((700.0..1_100.0).contains(&d), "{d}");
        // A travagem da curva 2 começa mais de 60 m antes dela, e o carro nunca passa dos 300 km/h.
        let fim = d + VMAX * dura(texto) as f32 / 1_000.0;
        assert!(fim < TRACK[1].0 - 60.0, "acaba aos {fim}");
        // Não é uma prioridade: não se pede nada.
        let pede = e.falas.iter().any(|f| f.2.contains("trava "));
        assert!(!pede, "{:?}", e.falas);
    }
}

/// Uma das últimas curvas espera pela meta: antes dela ainda se pode ir às boxes. Se ele for, não se diz. Nem
/// com uma amarela à meta.
#[test]
fn the_last_corners_wait_for_the_line() {
    let com = |boxes: bool, amarela: bool| {
        let mut e = quatro(&FUNDO);
        e.volta(5, &cedo_no_fim(), |d, c| {
            (c.boxes, c.amarela) = (boxes && d > 3_800.0, amarela && d > 3_800.0);
        });
        assert_eq!(passagens(&e), [], "{:?}", e.falas);
        e.volta(6, &FUNDO, |d, c| {
            (c.boxes, c.paragens) = (boxes && d < 200.0, boxes.into());
            c.amarela = amarela && d < 200.0;
        });
        e.voltas(7..=7, &FUNDO);
        let ditas = passagens(&e).into_iter().map(|p| (p.0, p.1 < 600.0));
        ditas.collect::<Vec<_>>()
    };
    assert_eq!(com(false, false), [(6, true)]);
    assert_eq!(com(true, false), []);
    assert_eq!(com(false, true), []);
}

/// O jogo ainda não deu os metros da volta nova: não se sabe quanto falta para travar, e espera-se por eles.
/// Com a primeira curva logo a seguir à meta, a frase não cabe antes dela, e sai depois.
#[test]
fn on_the_line_it_waits_for_the_first_metres() {
    let mut boa = FUNDO;
    boa[0].0 = 300.0;
    let mut ma = boa;
    ma[2].3 = 25.0;
    let onde = |atrasada: bool| {
        let mut e = Ensaio::corrida();
        let r = Recorded::new(|_| true).with_ms(|t| Some(dura(t) as u32));
        e.p.set_recorded(r);
        e.cena.meta_atrasada = atrasada;
        e.voltas(1..=4, &boa);
        e.voltas(5..=5, &ma);
        e.voltas(6..=6, &boa);
        let ditas = passagens(&e);
        let [(6, d, _)] = ditas[..] else {
            panic!("{:?}", e.falas)
        };
        d
    };
    let d = onde(false);
    assert!((300.0..700.0).contains(&d), "{d}");
    assert_eq!(onde(true), d);
}

/// Uma por volta, também para quem ouve: a de uma das últimas curvas diz-se já na volta seguinte, e nessa não
/// se diz outra.
#[test]
fn never_two_in_the_same_lap() {
    let mut e = quatro(&FUNDO);
    e.voltas(5..=5, &cedo_no_fim());
    let mut outra = FUNDO;
    outra[1] = devagar_na_2()[1];
    e.voltas(6..=7, &outra);
    let ditas = passagens(&e);
    let ditas: Vec<_> = ditas.iter().map(|f| (f.0, &f.2[..8])).collect();
    assert_eq!(ditas, [(6, "Curva 3:"), (7, "Curva 2:")]);
}

/// Um carro parado ou lento mais à frente: abrandou por ele, e o engenheiro até o avisou. A curva não se lhe
/// cobra, se o viu ao fazê-la ou nos 400 metros antes. Se só o viu depois dela, ou muito antes, cobra-se.
#[test]
fn a_stopped_car_ahead_is_not_his_mistake() {
    // O carro está neste sítio (m), 9 m ao lado, na primeira destas voltas; o erro é na última.
    let fala = |boa: &Corners, voltas: &[&Corners], sitio: f32, ms: f32| {
        let mut e = quatro(boa);
        for (n, c) in (5..).zip(voltas) {
            e.volta(n, c, |d, c| {
                let la = n == 5 && (sitio - 390.0..sitio + 20.0).contains(&d);
                (c.outro, c.outro_ms) = (la.then_some((sitio - d, 9.0)), ms);
            });
        }
        !passagens(&e).is_empty()
    };
    for erro in [cedo(), devagar()] {
        for (sitio, ms) in [(1_000.0, 0.0), (1_100.0, 20.0)] {
            assert!(!fala(&TRACK, &[&erro], sitio, ms), "{sitio} {ms}");
        }
    }
    // Parado antes da curva: passou por ele e ainda vinha a recuperar.
    assert!(!fala(&TRACK, &[&cedo()], 400.0, 0.0));
    for sitio in [100.0, 1_350.0] {
        assert!(fala(&TRACK, &[&cedo()], sitio, 0.0), "{sitio}");
    }
    // Na volta anterior: já lá vai. Mas com a primeira curva logo a seguir à meta, ainda não.
    assert!(fala(&TRACK, &[&TRACK, &cedo()], 1_000.0, 0.0));
    let mut boa = TRACK;
    boa[0].0 = 350.0;
    let mut erro = boa;
    erro[0].1 = 72.0;
    assert!(!fala(&boa, &[&boa, &erro], 3_970.0, 0.0));
    assert!(fala(&boa, &[&boa, &erro], 3_600.0, 0.0));
}

/// Um flashback para antes de ele aparecer: já não estava lá.
#[test]
fn a_flashback_forgets_the_stopped_car() {
    let com = |ha: bool| {
        let mut e = quatro(&TRACK);
        e.troco(5, &TRACK, 0.0..1_000.0, |d, c| {
            (c.outro, c.outro_ms) = (ha.then_some((1_050.0 - d, 9.0)), 0.0);
        });
        e.cena.outro = None;
        e.troco(5, &cedo(), 250.0..LEN + 1.0, |_, _| ());
        passagens(&e).len()
    };
    assert_eq!([com(false), com(true)], [1, 1]);
}

/// O Safety Car, ou o virtual, recolheu a meio desta volta, ou é a volta em que se saiu das boxes: os pneus e
/// os travões estão frios. Só na seguinte é que o erro é dele.
#[test]
fn nothing_in_a_lap_that_started_slow() {
    let com = |lento: fn(f32, &mut Cena)| {
        let mut e = quatro(&TRACK);
        e.volta(5, &TRACK, |d, c| {
            if d > 3_800.0 {
                lento(0.0, c);
            }
        });
        e.volta(6, &devagar_na_2(), &lento);
        e.voltas(7..=7, &devagar_na_2());
        passagens(&e).iter().map(|p| p.0).collect::<Vec<_>>()
    };
    assert_eq!(com(|_, _| ()), [6]);
    assert_eq!(com(|d, c| c.sc = u8::from(d < 1_200.0)), [7]);
    assert_eq!(com(|d, c| c.sc = 2 * u8::from(d < 900.0)), [7]);
    let boxes = |d: f32, c: &mut Cena| (c.boxes, c.paragens) = (d < 200.0, 1);
    assert_eq!(com(boxes), [7]);
}

/// Está à espera da vez, e entretanto sai uma amarela ou o Safety Car: já não é altura. O mesmo se a volta
/// for anulada, se a asa se partir ou se começar a chover.
#[test]
fn it_is_dropped_when_something_happens_on_track() {
    let com = |muda: fn(&mut Cena)| {
        let mut e = quatro(&TRACK);
        e.troco(5, &cedo(), 0.0..800.0, |_, _| ());
        ocupa(&mut e, 5);
        e.troco(5, &cedo(), 800.0..1_000.0, |_, _| ());
        assert!(a_espera(&e), "{:?}", e.falas);
        e.troco(5, &cedo(), 1_000.0..LEN + 1.0, |_, c| muda(c));
        assert!(!a_espera(&e));
        passagens(&e).len()
    };
    assert_eq!(com(|_| ()), 1);
    let calam: [fn(&mut Cena); 5] = [
        |c| c.amarela = true,
        |c| c.sc = 1,
        |c| c.anulada = true,
        |c| c.asa = 80,
        |c| c.tempo = 3,
    ];
    for (i, muda) in calam.into_iter().enumerate() {
        assert_eq!(com(muda), 0, "{i}");
    }
}

/// Mais de 15 segundos sem poder falar: já ninguém sabia de que curva era. Não se ouve, e não gasta a vez
/// dessa curva.
#[test]
fn after_fifteen_seconds_it_is_too_late() {
    let com = |ocupada_s: u64| {
        let mut e = quatro(&TRACK);
        e.troco(5, &cedo(), 0.0..800.0, |_, _| ());
        ocupa(&mut e, ocupada_s);
        e.troco(5, &cedo(), 800.0..LEN + 1.0, |_, _| ());
        e.voltas(6..=6, &TRACK);
        e.voltas(7..=7, &cedo());
        passagens(&e).iter().map(|p| p.0).collect::<Vec<_>>()
    };
    // A da volta 7 só se cala quando a da 5 se ouviu.
    assert_eq!(com(5), [5]);
    assert_eq!(com(20), [7]);
}

/// Um flashback com a frase à espera: a passagem já não aconteceu, e não se fala dela. Se a curva sai bem à
/// segunda não há nada a dizer; se sai mal outra vez, é dessa que se fala.
#[test]
fn a_flashback_takes_it_out_of_the_queue() {
    let com = |outra: &Corners| {
        let mut e = quatro(&TRACK);
        e.troco(5, &cedo(), 0.0..800.0, |_, _| ());
        ocupa(&mut e, 5);
        e.troco(5, &cedo(), 800.0..1_000.0, |_, _| ());
        assert!(a_espera(&e));
        e.troco(5, outra, 250.0..500.0, |_, _| ());
        assert!(!a_espera(&e), "{:?}", e.falas);
        e.troco(5, outra, 500.0..LEN + 1.0, |_, _| ());
        e.voltas(6..=6, &TRACK);
        passagens(&e).iter().map(|p| p.0).collect::<Vec<_>>()
    };
    assert!(com(&TRACK).is_empty());
    assert_eq!(com(&cedo()), [5]);
}

/// Um aviso que calha em cima dela sai no mesmo sítio com e sem ela: corta-a. Se era um carro lento, ela
/// ainda se diz outra vez, do princípio, como as outras; com chuva, amarela ou Safety Car já não.
#[test]
fn it_never_delays_a_warning() {
    type Aviso = (&'static str, fn(&mut Cena));
    let casos: [Aviso; 4] = [
        ("Carro lento à frente.", |c| {
            (c.outro, c.outro_ms) = (Some((330.0, 0.0)), 25.0);
        }),
        ("Começa a chover.", |c| c.tempo = 3),
        ("Bandeira amarela no setor um.", |c| c.amarela = true),
        ("Safety Car.", |c| c.sc = 1),
    ];
    let corre = |fala: bool, onde: f32, muda: fn(&mut Cena)| {
        let mut e = Ensaio::corrida();
        let grava = move |t: &str| fala || !t.contains(": mais ");
        e.p.set_recorded(Recorded::new(grava).with_ms(|t| Some(dura(t) as u32)));
        e.voltas(1..=4, &TRACK);
        e.troco(5, &cedo(), 0.0..1_600.0, |d, c| {
            if d >= onde {
                muda(c);
            }
        });
        e
    };
    let mut cortadas = 0;
    for (texto, muda) in casos {
        for onde in [860.0, 960.0] {
            let sitio = |fala: bool| {
                let e = corre(fala, onde, muda);
                cortadas += passagens(&e).len();
                let aviso = e.falas.iter().find(|f| f.2 == texto);
                aviso.unwrap_or_else(|| panic!("{:?}", e.falas)).1
            };
            let (com, sem) = [true, false].map(sitio).into();
            assert_eq!(com, sem, "{texto} aos {onde}");
        }
    }
    // Quatro avisos em dois sítios, e as duas vezes que se disse outra vez.
    assert_eq!(cortadas, 8 + 2);
}

/// À espera da vez, e ele passa ao modo Qualificação: já não valem as regras de corrida, e não se diz.
#[test]
fn it_is_dropped_when_he_switches_to_qualifying_mode() {
    let com = |quali: bool| {
        let mut e = quatro(&TRACK);
        e.troco(5, &cedo(), 0.0..800.0, |_, _| ());
        ocupa(&mut e, 5);
        e.troco(5, &cedo(), 800.0..1_000.0, |_, _| ());
        assert!(a_espera(&e), "{:?}", e.falas);
        if quali {
            e.p.set_driving_mode(Some(DrivingMode::Qualifying));
        }
        e.troco(5, &cedo(), 1_000.0..LEN + 1.0, |_, _| ());
        passagens(&e).len()
    };
    assert_eq!(com(false), 1);
    assert_eq!(com(true), 0);
}

/// Cortada a meio, e a volta foi anulada antes de se poder dizer outra vez: não se repete, nem conta como
/// dita.
#[test]
fn cut_short_and_no_longer_true_it_does_not_count() {
    let com = |anulada: bool| {
        let mut e = quatro(&TRACK);
        e.volta(5, &cedo(), |d, c| {
            c.outro = (860.0..1_100.0).contains(&d).then_some((330.0, 0.0));
            c.outro_ms = 25.0;
            c.anulada = anulada && d >= 900.0;
        });
        e.volta(6, &cedo(), |_, c| c.anulada = false);
        passagens(&e).iter().map(|p| p.0).collect::<Vec<_>>()
    };
    assert_eq!(com(false), [5, 5]);
    assert_eq!(com(true), [5, 6]);
}

/// Nunca gasta o último lugar das três frases da volta: já se ouviu "Estás em ritmo", e só cabe se não houver
/// outra.
#[test]
fn it_never_takes_the_last_place_in_the_lap() {
    let com = |outra: bool| {
        let mut e = quatro(&TRACK);
        e.troco(5, &cedo(), 0.0..250.0, |_, _| ());
        if outra {
            let texto = "Uma frase inventada.";
            let m = Message::new(texto, Topic::Fuel, Priority::Normal, texto, e.now, 60_000);
            e.p.arbiter.push(m, &DriverPrefs::default());
        }
        e.troco(5, &cedo(), 250.0..LEN + 1.0, |_, _| ());
        let na_volta = e.falas.iter().filter(|f| f.0 == 5).count();
        (passagens(&e).len(), na_volta)
    };
    assert_eq!(com(false), (1, 2));
    assert_eq!(com(true), (0, 2));
}

/// Um tema que o piloto calou não se ouve aqui também. Os outros sim.
#[test]
fn a_topic_the_driver_muted_stays_quiet() {
    let com = |erro: &Corners, tema: Topic| {
        let mut e = Ensaio::corrida();
        assert!(e.p.prefs_mut().mute(tema));
        e.voltas(1..=4, &TRACK);
        e.voltas(5..=5, erro);
        passagens(&e).len()
    };
    assert_eq!(com(&cedo(), Topic::Braking), 0);
    assert_eq!(com(&cedo(), Topic::CornerSpeed), 1);
    assert_eq!(com(&devagar(), Topic::CornerSpeed), 0);
    assert_eq!(com(&devagar(), Topic::Braking), 1);
}

/// Sem o fim gravado não se diz nada, nem se dá a frase por dita no painel da equipa.
#[test]
fn without_the_audio_nothing_is_said_or_shown() {
    let com = |fala: bool| {
        let mut e = Ensaio::corrida();
        let grava = move |t: &str| fala || !t.contains("Travaste");
        e.p.set_recorded(Recorded::new(grava));
        e.voltas(1..=4, &TRACK);
        e.voltas(5..=5, &cedo());
        let painel = e.p.arbiter.team(e.now);
        let no_painel = painel.iter().any(|l| l.text.contains(": mais "));
        (passagens(&e).len(), no_painel)
    };
    assert_eq!(com(true), (1, true));
    assert_eq!(com(false), (0, false));
}
