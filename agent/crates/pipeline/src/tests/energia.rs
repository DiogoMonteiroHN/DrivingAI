//! A bateria em corrida, com o agente inteiro: Overtake, modo esquecido, a resposta a quem pergunta, os factos do
//! resumo e a ficha por reta igual à dos canais guardados. **Tudo sintético.**

use super::conselheiros::{CORRIDA, Cena, TREINO};
use super::*;
use crate::extras_tests::simulador::{Corrida, Opcoes, PerfilErs};
use drivingai_engineer::energy::{
    LOW_RULE, MODE_KEY, OVERTAKE_KEY, STRAIGHT_KEY, StraightSheet, battery_pct,
};
use drivingai_engineer::speech::corrida::{
    BATERIA_A_MEIO, BATERIA_CHEIA, BOX_NESTA_VOLTA, MAIS_DE_METADE, MODO_MEDIO, OVERTAKE,
    PARAGEM_NO_JOGO,
};
use drivingai_extras::formato::{Canais, Ficheiro};
use drivingai_telemetry_f1::{CarTelemetry2, MAX_CARS, PacketCarTelemetry2};
use std::path::Path;

#[path = "../../examples/bateria_nas_voltas/analise.rs"]
mod analise;
#[path = "../../examples/bateria_nas_voltas/leitura.rs"]
mod leitura;
#[path = "../../examples/bateria_nas_voltas/relatorio.rs"]
mod relatorio;
use leitura::Tipo;

/// O que o jogo diz da bateria e do Overtake em cada momento.
#[derive(Clone, Copy)]
struct Jogo {
    mj: f32,
    modo: u8,
    disponivel: bool,
    /// Quando o carro não segue as regras de 2026.
    de_2026: bool,
}

const NORMAL: Jogo = Jogo {
    mj: 2.4,
    modo: 1,
    disponivel: false,
    de_2026: true,
};

fn evento(p: &mut Pipeline, code: &[u8; 4], now: u64) {
    p.on_datagram(&lights(code), now);
}

/// O pacote 16, com o que o jogo diz do Overtake.
fn dezasseis(p: &mut Pipeline, header: drivingai_telemetry_f1::Header, j: Jogo, ts: u64) {
    let mut cars = [CarTelemetry2::default(); MAX_CARS];
    cars[0].regulations_2026 = j.de_2026;
    cars[0].overtake_available = j.disponivel;
    let pacote = PacketCarTelemetry2 { header, cars };
    p.on_packet(&Packet::CarTelemetry2(Box::new(pacote)), ts);
}

/// Dá a corrida `cena`; `diz` é o que o jogo diz na volta `n`, com o carro a estes metros. O pacote 16 vem com o
/// estado do carro, se `com_16`. Devolve o que se disse da bateria: a volta, a chave e o texto.
fn corre(
    cena: &Cena,
    com_16: bool,
    mut diz: impl FnMut(u8, f32) -> Jogo,
    mut muda: impl FnMut(&mut Pipeline, u8, u64, &mut Packet),
) -> (Pipeline, Vec<(u8, String, String)>) {
    let (p, _) = cena.corre(|p, n, ts, pk| {
        if let Packet::CarStatus(s) = pk {
            let j = diz(n, p.distancia_volta);
            for c in &mut s.cars {
                // Desce ao longo da volta: anda a gastar mais do que recupera.
                c.ers_store_energy = (j.mj * 1.0e6 - p.distancia_volta * 50.0).max(0.0);
                c.ers_deploy_mode = j.modo;
                c.engine_power_mguk = 200_000.0;
            }
            if com_16 {
                dezasseis(p, s.header, j, ts);
            }
        }
        muda(p, n, ts, pk);
    });
    let minhas = [OVERTAKE_KEY, STRAIGHT_KEY, MODE_KEY];
    let da_bateria = p.said.iter().filter(|s| minhas.contains(&s.key.as_str()));
    let ditas = da_bateria.map(|s| (s.lap, s.key.clone(), s.text.clone()));
    let ditas = ditas.collect();
    (p, ditas)
}

fn nada(_: &mut Pipeline, _: u8, _: u64, _: &mut Packet) {}

/// Overtake a partir dos 1000 m destas voltas.
fn aberto(voltas: &'static [u8]) -> impl FnMut(u8, f32) -> Jogo {
    move |n, d| Jogo {
        disponivel: voltas.contains(&n) && d > 1_000.0,
        ..NORMAL
    }
}

/// Modo forte desta volta em diante.
fn forte(desde: u8) -> impl FnMut(u8, f32) -> Jogo {
    move |n, _| Jogo {
        modo: if n >= desde { 3 } else { 1 },
        ..NORMAL
    }
}

fn corrida(voltas: usize) -> Cena {
    Cena::nova(CORRIDA, voltas)
}

#[test]
fn overtake_is_said_once_per_opening_every_other_lap() {
    let (_, ditas) = corre(&corrida(7), true, aberto(&[3, 4, 5, 6, 7]), nada);
    let voltas: Vec<u8> = ditas.iter().map(|d| d.0).collect();
    assert_eq!(voltas, [3, 5, 7], "{ditas:?}");
    // Esta pista não tem números oficiais: o piloto não sabia de que curva se fala.
    assert!(ditas.iter().all(|d| d.2 == OVERTAKE), "{ditas:?}");
}

/// Em cada um destes casos o Overtake está disponível nas voltas 3 e 4, e não se diz nada.
#[test]
fn overtake_stays_silent() {
    const V: &[u8] = &[3, 4];
    let calado = |nome: &str, ditas: Vec<(u8, String, String)>| {
        assert!(ditas.is_empty(), "{nome}: {ditas:?}");
    };
    let com = |cena: &Cena, muda: fn(&mut Pipeline, u8, u64, &mut Packet)| {
        corre(cena, true, aberto(V), muda).1
    };
    let sessao = |muda: fn(&mut drivingai_telemetry_f1::PacketSession)| {
        let (_, d) = corre(&corrida(4), true, aberto(V), move |_, _, _, pk| {
            if let Packet::Session(s) = pk {
                muda(s);
            }
        });
        d
    };
    // Sem isto, os casos seguintes não provavam nada.
    assert!(!com(&corrida(4), nada).is_empty());
    calado("F2", sessao(|s| s.formula = 2));
    calado("carro de 2025", sessao(|s| s.formula = 0));
    calado("a ver outro carro", sessao(|s| s.is_spectating = true));
    calado("Safety Car", sessao(|s| s.safety_car_status = 1));
    calado("Safety Car virtual", sessao(|s| s.safety_car_status = 2));
    calado("treino", com(&Cena::nova(TREINO, 4), nada));
    let quali = Cena {
        modo: Some(DrivingMode::Qualifying),
        ..corrida(4)
    };
    calado("modo qualificação", com(&quali, nada));
    let tema = |p: &mut Pipeline, _: u8, _: u64, _: &mut Packet| {
        p.prefs_mut().mute(Topic::Energy);
    };
    calado("tema calado", com(&corrida(4), tema));
    // O pacote 16 não vem, ou diz que o carro não segue as regras de 2026.
    calado(
        "sem pacote 16",
        corre(&corrida(4), false, aberto(V), nada).1,
    );
    let de_antes = |n: u8, d: f32| Jogo {
        de_2026: false,
        ..aberto(V)(n, d)
    };
    calado(
        "sem as regras de 2026",
        corre(&corrida(4), true, de_antes, nada).1,
    );
    // 5 % da bateria.
    let vazia = |n: u8, d: f32| Jogo {
        mj: 0.2,
        ..aberto(V)(n, d)
    };
    calado("bateria a 5 %", corre(&corrida(4), true, vazia, nada).1);
}

const VOLTAS_SAKHIR: u8 = 14;

/// Cinco voltas numa pista com números oficiais, com o Overtake a abrir na quinta. `mj`: a carga ao abrir; em cada
/// volta desce 1 MJ do princípio ao fim. `muda` mexe no agente antes de cada pacote, com os metros da quinta volta.
fn abre_em_sakhir(mj: f32, mut muda: impl FnMut(&mut Pipeline, f32, u64)) -> Pipeline {
    let mut p = Pipeline::new(LiveHub::new(), DriverPrefs::default(), 25);
    let mut sessao = session_at(3, SAKHIR_LEN);
    (sessao[32], sessao[35]) = (VOLTAS_SAKHIR, CORRIDA);
    p.on_datagram(&sessao, 0);
    evento(&mut p, b"LGOT", 0);
    let (mut now, mut last) = (10, 0);
    for n in 1..=5 {
        let (pacotes, t) = lap_of(SAKHIR_LEN, n, &SAKHIR, last, now);
        for (i, (ts, b)) in pacotes.into_iter().enumerate() {
            now = ts;
            let mut pk = parse(&b).unwrap();
            if let Packet::LapData(l) = &mut pk {
                (l.cars[0].result_status, l.cars[0].driver_status) = (2, 4);
            }
            if n == 5 {
                let d = p.distancia_volta;
                muda(&mut p, d, ts);
            }
            p.on_packet(&pk, ts);
            if i % 90 != 2 {
                continue;
            }
            p.on_datagram(&sessao, ts);
            let d = p.distancia_volta;
            let Ok(Packet::CarStatus(mut c)) = parse(&car_status_fuel(16, n, 100.0, 0.0, 80.0))
            else {
                unreachable!()
            };
            let cheia = if n == 5 { mj } else { 3.0 };
            c.cars[0].ers_store_energy = (cheia * 1.0e6 - d / SAKHIR_LEN * 1.0e6).max(0.0);
            c.cars[0].ers_deploy_mode = 1;
            c.cars[0].engine_power_mguk = 200_000.0;
            p.on_packet(&Packet::CarStatus(c), ts);
            let mut cars = [CarTelemetry2::default(); MAX_CARS];
            cars[0].regulations_2026 = true;
            cars[0].overtake_available = n == 5 && d > 700.0;
            let Packet::CarStatus(c) = parse(&car_status(16, 3, 100.0, 1.0)).unwrap() else {
                unreachable!()
            };
            let header = c.header;
            let dezasseis = PacketCarTelemetry2 { header, cars };
            p.on_packet(&Packet::CarTelemetry2(Box::new(dezasseis)), ts);
        }
        last = t + u32::from(n);
    }
    p
}

/// A frase do Overtake que se ouviu.
fn do_overtake(p: &Pipeline) -> Said {
    let mut s = p.said.iter().filter(|s| s.key == OVERTAKE_KEY);
    let uma = s.next().cloned().expect("disse que o tem");
    assert!(s.next().is_none());
    uma
}

/// Numa pista com números oficiais diz-se também o sítio: a saída da curva que abre a reta mais comprida das que
/// faltam, se a bateria lá chega, e antes de ele a passar.
#[test]
fn the_place_has_the_official_number() {
    let p = abre_em_sakhir(3.0, |_, _, _| ());
    let s = do_overtake(&p);
    let (_, n) = s.text.split_once("Usa-o à saída da curva ").expect(&s.text);
    let n: u8 = n.trim_end_matches('.').parse().unwrap();
    let curva = p.coach.corners().iter().find(|c| c.number == n).unwrap();
    assert!(
        (s.lap, s.distance_m < curva.brake_m) == (5, true),
        "{} {n}",
        s.distance_m
    );
    // Com menos de 1 MJ não chega lá: diz-se só que o tem.
    let p = abre_em_sakhir(0.9, |_, _, _| ());
    assert_eq!(do_overtake(&p).text, OVERTAKE);
}

/// Na última volta da janela, ou na ideal, o engenheiro manda-o parar: é o mesmo que ter pedido "box". Se já
/// parou, ou disse que fica fora, é uma volta como as outras.
#[test]
fn on_the_last_lap_of_the_window_overtake_has_no_place() {
    let com = |janela: (u8, u8), pede: Option<&'static str>| {
        let mut por_dizer = pede;
        let p = abre_em_sakhir(3.0, |p, d, ts| {
            p.corrida.pit_window = janela;
            if let Some(t) = por_dizer.take_if(|_| d > 200.0) {
                p.on_driver_said(t, ts);
            }
        });
        do_overtake(&p).text
    };
    assert_eq!(com((3, 5), None), OVERTAKE);
    assert_eq!(com((5, 8), None), OVERTAKE);
    assert_ne!(com((6, 8), None), OVERTAKE);
    for janela in [(3, 5), (5, 8)] {
        assert_ne!(com(janela, Some("Fico em pista.")), OVERTAKE);
    }
}

/// Pede "box" na volta em que o Overtake fica disponível: ouve a resposta, que o tem, e o lembrete. O sítio não se
/// diz, nem que já estivesse à espera de vez: a melhor saída podia ser a da reta das boxes.
#[test]
fn on_the_lap_he_stops_overtake_has_no_place() {
    for a_espera in [false, true] {
        let (mut pediu, mut com_sitio) = (false, false);
        let p = abre_em_sakhir(3.0, |p, d, ts| {
            let na_fila = |m: &&Message| m.key == OVERTAKE_KEY && m.text != OVERTAKE;
            com_sitio |= p.arbiter.pending().iter().any(|m| na_fila(&m));
            if a_espera && !pediu && d > 100.0 {
                p.speaking_until_ms = ts + 100;
            }
            let ja = if a_espera { com_sitio } else { d > 200.0 };
            if ja && !std::mem::replace(&mut pediu, true) {
                p.on_driver_said("Box nesta volta.", ts);
            }
        });
        assert_eq!((pediu, com_sitio), (true, a_espera));
        assert_eq!(do_overtake(&p).text, OVERTAKE);
        let ouviu = |t: &str| p.said.iter().position(|s| s.text == t).expect(t);
        assert!(ouviu(PARAGEM_NO_JOGO) < ouviu(OVERTAKE));
        assert!(ouviu(OVERTAKE) < ouviu(BOX_NESTA_VOLTA));
    }
}

/// A direção de prova desliga-o na volta 3 e volta a ligá-lo na 5.
#[test]
fn race_control_switches_overtake_off_and_on() {
    let mut antes = 0;
    let (_, ditas) = corre(&corrida(6), true, aberto(&[3, 4, 5, 6]), |p, n, ts, _| {
        if std::mem::replace(&mut antes, n) != n {
            match n {
                3 => evento(p, b"OVDI", ts),
                5 => evento(p, b"OVEN", ts),
                _ => {}
            }
        }
    });
    let voltas: Vec<u8> = ditas.iter().map(|d| d.0).collect();
    assert_eq!(voltas, [5], "{ditas:?}");
}

#[test]
fn the_strong_mode_left_on_is_said_and_repeated_three_laps_later() {
    let (mut p, ditas) = corre(&corrida(8), true, forte(3), nada);
    let voltas: Vec<u8> = ditas.iter().map(|d| d.0).collect();
    assert_eq!(voltas, [3, 6], "{ditas:?}");
    assert!(ditas.iter().all(|d| d.2 == MODO_MEDIO));
    assert!(p.take_shadow().iter().all(|l| l.would_say != MODO_MEDIO));
    // Com a ajuda de ERS o modo é do jogo.
    let (_, ditas) = corre(&corrida(8), true, forte(3), |_, _, _, pk| {
        if let Packet::Session(s) = pk {
            s.ers_assist = true;
        }
    });
    assert!(ditas.is_empty(), "{ditas:?}");
    // Com um carro 20 m à frente está a atacar.
    let (_, ditas) = corre(&corrida(8), true, forte(3), |_, _, _, pk| {
        if let Packet::LapData(l) = pk {
            l.cars[1] = l.cars[0];
            l.cars[1].lap_distance_m += 20.0;
        }
    });
    assert!(ditas.is_empty(), "{ditas:?}");
}

/// A voz esteve ocupada: a frase saiu da fila sem se ouvir, e diz-se quando voltar a ser altura.
#[test]
fn what_was_not_heard_is_said_later() {
    let (mut livre, mut esperou) = (0, false);
    let (_, ditas) = corre(&corrida(8), true, forte(3), |p, n, ts, _| {
        esperou |= p.arbiter.waiting(MODE_KEY);
        if n == 3 && livre == 0 {
            livre = ts + 90_000;
        }
        if ts < livre {
            p.speaking_until_ms = ts + 100;
        }
    });
    assert!(esperou && !ditas.is_empty() && ditas[0].0 >= 4, "{ditas:?}");
}

/// Onde a frase do modo se ouviu, e não só onde nasceu: em nenhum desses sítios o carro estava a travar ou ganhava
/// velocidade a sério no último segundo. Devolve as voltas.
fn sem_boost_a_render(p: &Pipeline, curvas: &Corners) -> Vec<u8> {
    let ditas = p.said.iter().filter(|s| s.key == MODE_KEY);
    let voltas = ditas.map(|s| {
        let (v, trava) = speed(curvas, s.distance_m);
        let (antes, travava) = speed(curvas, s.distance_m - v);
        let subiu = (v - antes) * 3.6;
        assert!(
            !trava && !travava && subiu < 5.5,
            "volta {}, {:.0} m: a {:.0} km/h, subiu {subiu:.0}",
            s.lap,
            s.distance_m,
            v * 3.6
        );
        s.lap
    });
    voltas.collect()
}

/// Curvas seguidas, com retas onde a frase já não cabe antes da travagem: não se guarda para a saída da curva,
/// espera pela reta em que caiba.
#[test]
fn the_mode_is_never_heard_while_the_boost_helps() {
    for entre in [500.0, 550.0, 600.0] {
        let curvas = [0.0, 1.0, 2.0].map(|k| (1_000.0 + k * entre, 160.0, 4, 40.0));
        let cena = Cena {
            curvas: vec![curvas; 5],
            ..corrida(0)
        };
        let (p, ditas) = corre(&cena, true, forte(3), nada);
        assert_eq!(sem_boost_a_render(&p, &curvas).len(), 1, "{ditas:?}");
    }
    // O jogo não dá a potência elétrica (vem sempre a zero): não é o mesmo que não a haver.
    let (p, ditas) = corre(&corrida(5), true, forte(3), |_, _, _, pk| {
        if let Packet::CarStatus(s) = pk {
            s.cars[0].engine_power_mguk = 0.0;
        }
    });
    assert_eq!(sem_boost_a_render(&p, &TRACK).len(), 1, "{ditas:?}");
}

/// O modo forte de quem está a lutar com um carro é de propósito.
#[test]
fn who_is_fighting_keeps_the_strong_mode() {
    let modo = |cena: &Cena, muda: fn(&mut Pipeline, u8, u64, &mut Packet)| {
        let (_, ditas) = corre(cena, true, forte(3), muda);
        ditas.iter().filter(|d| d.1 == MODE_KEY).count()
    };
    let com = |m: DrivingMode| Cena {
        modo: Some(m),
        ..corrida(4)
    };
    assert_eq!(modo(&com(DrivingMode::Race), nada), 1);
    for m in [DrivingMode::Attack, DrivingMode::Defend] {
        assert_eq!(modo(&com(m), nada), 0, "{m:?}");
    }
    // A 1,2 s do carro da frente persegue-o; a 2 s não.
    fn a_frente(pk: &mut Packet, ms: u32) {
        if let Packet::LapData(l) = pk {
            l.cars[1] = l.cars[0];
            (l.cars[1].car_position, l.cars[0].car_position) = (1, 2);
            l.cars[0].delta_to_car_in_front_ms = ms;
            l.cars[1].lap_distance_m += ms as f32 * 0.08;
        }
    }
    assert_eq!(modo(&corrida(4), |_, _, _, pk| a_frente(pk, 1_200)), 0);
    assert_eq!(modo(&corrida(4), |_, _, _, pk| a_frente(pk, 2_000)), 1);
}

/// Com o Overtake disponível e por usar, que o próprio engenheiro anunciou, não se manda para o modo médio. Desligado
/// pela direção de prova, sim.
#[test]
fn an_open_overtake_is_a_reason_for_the_strong_mode() {
    let sempre = |n: u8, d: f32| Jogo {
        disponivel: n >= 3,
        ..forte(3)(n, d)
    };
    let (_, ditas) = corre(&corrida(5), true, sempre, nada);
    let chaves: Vec<_> = ditas.iter().map(|d| (d.0, d.1.as_str())).collect();
    assert_eq!(chaves, [(3, OVERTAKE_KEY)]);
    let mut dado = false;
    let (_, ditas) = corre(&corrida(4), true, sempre, |p, n, ts, _| {
        if n == 2 && !std::mem::replace(&mut dado, true) {
            evento(p, b"OVDI", ts);
        }
    });
    let chaves: Vec<_> = ditas.iter().map(|d| (d.0, d.1.as_str())).collect();
    assert_eq!(chaves, [(3, MODE_KEY)]);
}

/// Com uma amarela na pista não se lhe fala do modo.
#[test]
fn a_yellow_flag_keeps_the_mode_quiet() {
    let (_, ditas) = corre(&corrida(4), true, forte(3), |p, _, _, pk| {
        let d = p.distancia_volta;
        match pk {
            // Uma amarela no setor três, longe de quase todos os sítios onde se podia dizer.
            Packet::Session(s) => {
                s.marshal_zones = vec![drivingai_telemetry_f1::MarshalZone {
                    start: 0.95,
                    flag: 3,
                }];
            }
            Packet::LapData(l) => {
                l.cars[0].sector = u8::from(d > 1_300.0) + u8::from(d > 3_600.0);
            }
            _ => {}
        }
    });
    assert!(ditas.is_empty(), "{ditas:?}");
}

/// O piloto passou para o modo qualificação com a frase à espera, e voltou logo: ela não se perde, nem cala as
/// seguintes.
#[test]
fn a_call_dropped_in_qualifying_mode_comes_back() {
    const ABERTO: fn(u8, f32) -> Jogo = |n, d| aberto(&[3, 4, 5])(n, d);
    const FORTE: fn(u8, f32) -> Jogo = |n, d| forte(3)(n, d);
    for (jogo, chave) in [(ABERTO, OVERTAKE_KEY), (FORTE, MODE_KEY)] {
        let mut quali = None;
        let (_, ditas) = corre(&corrida(5), true, jogo, |p, n, ts, _| match quali {
            None if n == 3 => {
                p.speaking_until_ms = ts + 100;
                if p.arbiter.waiting(chave) {
                    p.set_driving_mode(Some(DrivingMode::Qualifying));
                    quali = Some(ts);
                }
            }
            Some(t) if ts > t + 1_000 => p.set_driving_mode(None),
            _ => {}
        });
        assert!(quali.is_some());
        assert!(ditas.iter().any(|d| d.1 == chave), "{chave}: {ditas:?}");
    }
}

/// O pacote 16 deixou de chegar com a frase à espera: já não se sabe se o Overtake está disponível.
#[test]
fn overtake_is_forgotten_when_its_packet_stops() {
    let dita = |para: bool| {
        let (mut desde, mut esperava) = (None, false);
        let muda = |p: &mut Pipeline, n: u8, ts: u64, pk: &mut Packet| {
            let d = p.distancia_volta;
            // Abre à saída da curva 1, e a voz está ocupada nos três segundos seguintes.
            let na_reta = n == 3 && (720.0..1_700.0).contains(&d);
            if na_reta && ts < *desde.get_or_insert(ts) + 3_000 {
                p.speaking_until_ms = ts + 100;
            }
            esperava |= p.arbiter.waiting(OVERTAKE_KEY);
            let chega = !para || desde.is_none_or(|t| ts < t + 1_500);
            if let Packet::CarStatus(s) = pk
                && chega
            {
                let j = Jogo {
                    disponivel: na_reta,
                    ..NORMAL
                };
                dezasseis(p, s.header, j, ts);
            }
        };
        let (_, ditas) = corre(&corrida(3), false, |_, _| NORMAL, muda);
        assert!(esperava);
        ditas.len()
    };
    assert_eq!((dita(false), dita(true)), (1, 0));
}

/// Foi ver outro carro com a frase à espera, e voltou: nada do que se sabia era dele. Só volta a falar depois de uma
/// volta limpa.
#[test]
fn watching_another_car_starts_again() {
    let voltas = |ve: bool| {
        let (mut desde, mut esperava) = (None, false);
        let (_, ditas) = corre(&corrida(6), true, forte(3), |p, n, ts, pk| {
            if n == 3 && desde.is_none() {
                p.speaking_until_ms = ts + 100;
                if p.arbiter.waiting(MODE_KEY) {
                    (desde, esperava) = (Some(ts), true);
                }
            }
            if let (Packet::Session(s), Some(t)) = (pk, desde) {
                s.is_spectating = ve && ts < t + 3_000;
            }
        });
        assert!(esperava);
        ditas.iter().map(|d| d.0).collect::<Vec<_>>()
    };
    assert_eq!(voltas(false)[0], 3);
    // A volta 3 e a 4 têm bocados que não se viram.
    assert!(voltas(true)[0] >= 4, "{:?}", voltas(true));
}

/// O tempo oficial da volta pode chegar uns pacotes depois da meta: a reta que a passa mede-se na mesma.
#[test]
fn the_straight_over_the_line_does_not_wait_for_the_lap_time() {
    let fichas = |atraso: u32| {
        let (mut volta, mut pacotes, mut antes, mut agora) = (0, 0, 0, 0);
        let diz = |_: u8, _: f32| NORMAL;
        let (p, _) = corre(&corrida(5), true, diz, |_, n, _, pk| {
            if let Packet::LapData(l) = pk {
                let ultima = &mut l.cars[0].last_lap_time_ms;
                if volta != n {
                    (volta, pacotes, antes, agora) = (n, 0, agora, *ultima);
                }
                if pacotes < atraso {
                    *ultima = antes;
                }
                pacotes += 1;
            }
        });
        let da_meta = |f: &&StraightSheet| f.straight.to_m > LEN;
        let fichas = p.fichas_das_retas().iter().filter(da_meta);
        fichas.map(|f| (f.lap, f.time_ms)).collect::<Vec<_>>()
    };
    let certas = fichas(0);
    let voltas: Vec<u8> = certas.iter().map(|f| f.0).collect();
    assert_eq!(voltas, [2, 3, 4]);
    for atraso in [5, 60] {
        assert_eq!(fichas(atraso), certas, "{atraso} pacotes");
    }
}

/// Sem nunca se ver carga, o ecrã não mostra a bateria, e o resumo também não a conta. Um zero depois de a ver é
/// mesmo zero.
#[test]
fn a_battery_never_seen_is_not_an_empty_one() {
    let resumo = |vista: bool| {
        let diz = move |n: u8, _: f32| Jogo {
            mj: if vista && n == 1 { 0.7 } else { 0.0 },
            ..NORMAL
        };
        let (mut p, _) = corre(&corrida(4), true, diz, nada);
        assert_eq!(p.painel.painel().bateria.is_some(), vista);
        p.session_summary(true).join(" ")
    };
    assert!(!resumo(false).contains("bateria"), "{}", resumo(false));
    assert!(resumo(true).contains("Passaste 3 de 3 metas"));
}

/// "Na última volta gastaste…" é da que acabou agora, também quando a carga que o jogo deu na meta é impossível.
#[test]
fn the_last_lap_is_the_one_that_just_ended() {
    let mut vistas = Vec::new();
    corre(
        &corrida(5),
        true,
        |_, _| NORMAL,
        |p, n, _, pk| {
            if let Packet::CarStatus(s) = pk {
                let c = &mut s.cars[0];
                c.ers_deployed_this_lap = f32::from(n) * 1.0e6;
                c.ers_harvested_this_lap_mguk = f32::from(n) * 1.0e6;
                if n == 3 {
                    c.ers_store_energy = 4.4e6;
                }
                if n >= 3 && p.distancia_volta > 2_000.0 && vistas.len() < usize::from(n) - 2 {
                    vistas.push(p.bateria_da_volta());
                }
            }
        },
    );
    assert_eq!(vistas, [2.0, 3.0, 4.0].map(|x| Some((x, x))));
}

/// Um flashback desfaz o que a direção de prova disse depois desse ponto, e só isso.
#[test]
fn a_flashback_undoes_what_race_control_said() {
    // (o que se diz na volta 3, o que se diz na 4, e onde o flashback volta) e se o Overtake se ouve depois dele.
    let depois = |tres: &[u8; 4], quatro: &[u8; 4], volta: u8| {
        let (mut antes, mut feito) = (0, false);
        let (p, ditas) = corre(&corrida(6), true, aberto(&[6]), |p, n, ts, _| {
            if std::mem::replace(&mut antes, n) != n {
                match n {
                    3 => evento(p, tres, ts),
                    4 => evento(p, quatro, ts),
                    _ => {}
                }
            }
            let na_reta = n == 4 && (2_000.0..2_500.0).contains(&p.distancia_volta);
            if na_reta && !std::mem::replace(&mut feito, true) {
                p.conselheiros_flashback(volta, 1_000.0);
            }
        });
        assert!(feito && p.corrida.lap == 6);
        !ditas.is_empty()
    };
    assert!(depois(b"OVEN", b"OVDI", 3), "desfeito: continua ligado");
    assert!(!depois(b"OVDI", b"OVEN", 3), "desfeito: continua desligado");
    assert!(!depois(b"OVEN", b"OVDI", 4), "foi antes desse ponto");
    assert!(depois(b"OVDI", b"OVEN", 4), "foi antes desse ponto");
}

/// Acabou a corrida: já não se lhe fala da bateria, mesmo que o jogo continue a dar o sinal.
#[test]
fn nothing_is_said_after_the_finish() {
    let ditas = |estado: u8| {
        let mut jogo = aberto(&[4]);
        let diz = |n: u8, d: f32| jogo(n, d);
        let (_, d) = corre(&corrida(4), true, diz, move |_, n, _, pk| {
            if let Packet::LapData(l) = pk
                && n == 4
            {
                l.cars[0].result_status = estado;
            }
        });
        d.len()
    };
    assert_eq!((ditas(2), ditas(3)), (1, 0));
}

/// Uma só conta: o ecrã, a resposta por voz, o motor e o resumo.
#[test]
fn everyone_uses_the_same_percentage() {
    for mj in [0.0, 0.2, 0.59, 0.61, 1.9, 3.61, 4.0, 4.2] {
        let Ok(Packet::CarStatus(s)) = parse(&car_status(16, 3, 100.0, 1.0)) else {
            unreachable!()
        };
        let mut e = s.cars[0];
        e.ers_store_energy = mj * 1.0e6;
        assert_eq!(
            crate::painel::bateria_pct(&e),
            battery_pct(mj * 1.0e6),
            "{mj}"
        );
    }
    // 15 % é baixa para todos: a sombra na meta, e a resposta a quem pergunta.
    let (mut p, _) = corre(&corrida(4), true, |_, _| Jogo { mj: 0.75, ..NORMAL }, nada);
    let na_meta = p.car_status().unwrap().ers_store_energy;
    assert!(battery_pct(na_meta).unwrap() < 15.0);
    let baixas = p.take_shadow();
    let baixas: Vec<_> = baixas.iter().filter(|l| l.rule == LOW_RULE).collect();
    assert!(baixas.len() >= 3, "{baixas:?}");
    let now = p.clock_ms;
    p.on_driver_said("como está a bateria", now);
    let r = p.arbiter.pending().iter().find(|m| m.is_reply());
    assert_eq!(r.unwrap().text, baixas[0].would_say);
}

/// Nem baixa, nem a meio, nem cheia: com o modo forte esquecido, a resposta é o que há a fazer, e não se diz outra
/// vez logo a seguir. Sem ele, os detalhes estão no painel.
#[test]
fn asking_about_the_battery_uses_what_is_known() {
    let resposta = |modo: u8, mj: f32| {
        let mut dita = None;
        let jogo = move |n: u8, _: f32| Jogo {
            modo: if n >= 3 { modo } else { 1 },
            mj,
            ..NORMAL
        };
        // A voz está ocupada até ele perguntar, no fim da volta 3: ainda não ouviu nada.
        let (p, ditas) = corre(&corrida(5), true, jogo, |p, n, ts, _| {
            if dita.is_none() && n >= 3 {
                p.speaking_until_ms = ts + 100;
            }
            if n == 4 && p.distancia_volta > 2_000.0 && dita.is_none() {
                p.on_driver_said("como está a bateria", ts);
                let r = p.arbiter.pending().iter().find(|m| m.is_reply());
                dita = r.map(|m| m.text.clone());
                p.speaking_until_ms = 0;
            }
        });
        let ecra = p.bateria_da_volta();
        assert!(ecra.is_some());
        (dita.expect("responde sempre"), ditas)
    };
    assert_eq!(resposta(3, 3.4), (MODO_MEDIO.into(), Vec::new()));
    assert_eq!(resposta(1, 3.4).0, MAIS_DE_METADE);
    // O que já estava certo não muda.
    assert_eq!(resposta(3, 2.4).0, BATERIA_A_MEIO);
}

/// Cheia, pode gastar: quem o ouviu por perguntar não ouve logo a seguir para voltar ao modo médio, mesmo que ela
/// entretanto já não esteja cheia. Na volta seguinte, se continua no modo forte, ouve. Também quem pergunta se tem de
/// a poupar ouve o que a bateria tem.
#[test]
fn being_told_to_spend_is_not_followed_by_the_opposite() {
    let cheia_a_descer = |n: u8, d: f32| Jogo {
        // (Desce 50 J por metro: passa os 90 % aos 1400 m da volta 3, antes de se ver que o modo ficou ligado.)
        mj: if n == 3 { 3.67 } else { 2.4 },
        ..forte(3)(n, d)
    };
    let com = |pergunta: Option<&'static str>| {
        let mut por_dizer = pergunta;
        let mut minimo = 100.0_f32;
        let (p, ditas) = corre(&corrida(6), true, cheia_a_descer, |p, n, ts, _| {
            if (n, p.corrida.lap) == (3, 3) && p.distancia_volta > 850.0 {
                if let Some(t) = por_dizer.take() {
                    p.on_driver_said(t, ts);
                }
                let pct = p.car_status().and_then(|c| battery_pct(c.ers_store_energy));
                minimo = minimo.min(pct.unwrap_or(100.0));
            }
        });
        assert!(minimo < 90.0, "já não estava cheia: {minimo}");
        let r = p.said.iter().find(|s| s.key.starts_with("voice_reply"));
        let voltas: Vec<u8> = ditas.iter().map(|d| d.0).collect();
        (r.map(|s| s.text.clone()), voltas)
    };
    let (_, sem) = com(None);
    for t in ["Como está a bateria?", "Preciso de poupar a bateria?"] {
        let (r, voltas) = com(Some(t));
        assert_eq!(r.as_deref(), Some(BATERIA_CHEIA), "{t}");
        assert_eq!(voltas[0], 4, "{t}: {voltas:?}, sem perguntar {sem:?}");
    }
    assert_eq!(sem[0], 3, "sem perguntar ouve-se quando já não está cheia");
}

/// O mesmo a passar a meta: perguntou no fim da volta, e na seguinte ela já não está cheia. Conta uma volta
/// inteira a partir de onde o ouviu.
#[test]
fn the_opposite_waits_a_whole_lap_also_over_the_line() {
    // Descem 50 J por metro: passa a meta aos 90,5 %, e aos 210 m já tem menos de 90.
    let cheia_a_descer = |n: u8, d: f32| Jogo {
        mj: match n {
            3 => 3.82,
            4 => 3.61,
            _ => 2.4,
        },
        ..forte(3)(n, d)
    };
    let com = |onde: f32| {
        let (mut respondeu, mut contrario) = (None, None);
        let mut perguntou = false;
        let (p, _) = corre(&corrida(7), true, cheia_a_descer, |p, n, ts, _| {
            let aqui = (p.corrida.lap, p.distancia_volta);
            if (n, aqui.0) == (3, 3) && aqui.1 > onde && !std::mem::replace(&mut perguntou, true) {
                p.on_driver_said("Como está a bateria?", ts);
            }
            let disse = |t: &str| p.said.iter().any(|s| s.text == t);
            respondeu = respondeu.or_else(|| disse(BATERIA_CHEIA).then_some(aqui));
            contrario = contrario.or_else(|| disse(MODO_MEDIO).then_some(aqui));
        });
        assert!(perguntou && p.is_race());
        (
            respondeu.expect("respondeu"),
            contrario.expect("acaba por o ouvir"),
        )
    };
    for onde in [3_300.0, 3_600.0, 3_900.0] {
        let ((v, d), (n, m)) = com(onde);
        // (A reta da meta pode acabar a ouvir-se já na volta 4.)
        assert!(
            n > v + 1 || n == v + 1 && m >= d,
            "{onde}: {v} {d}, {n} {m}"
        );
    }
}

/// Com ela cheia pode gastar: enquanto passar dos 90 %, quem se esquece do modo forte ligado não ouve nada.
#[test]
fn a_full_battery_never_asks_for_the_medium_mode() {
    // Em cada volta desce 0,2 MJ, 5 % da bateria.
    let com = |mj: f32| {
        let mut entre = (100.0_f32, 0.0_f32);
        let sempre = move |n: u8, d: f32| Jogo {
            mj,
            ..forte(3)(n, d)
        };
        let (_, ditas) = corre(&corrida(7), true, sempre, |p, _, _, _| {
            let st = p.car_status().filter(|_| p.corrida.lap >= 2);
            if let Some(pct) = st.and_then(|c| battery_pct(c.ers_store_energy)) {
                entre = (entre.0.min(pct), entre.1.max(pct));
            }
        });
        (entre, ditas.into_iter().map(|d| d.2).collect::<Vec<_>>())
    };
    let ((minimo, _), ditas) = com(3.9);
    assert!(minimo > 90.0, "{minimo}");
    assert!(ditas.is_empty(), "{ditas:?}");
    let ((minimo, maximo), ditas) = com(3.5);
    assert!(minimo > 80.0 && maximo < 90.0, "{minimo} {maximo}");
    assert_eq!(ditas.first().map(String::as_str), Some(MODO_MEDIO));
}

/// Os factos só se dizem no fim, e só se se viu a corrida desde a primeira volta.
#[test]
fn the_facts_are_only_said_at_the_end() {
    let baixa = |_: u8, _: f32| Jogo { mj: 0.4, ..NORMAL };
    let (mut p, _) = corre(&corrida(6), true, baixa, nada);
    assert!(!p.session_summary(false).join(" ").contains("bateria"));
    p.summary_key = None;
    let r = p.session_summary(true).join(" ");
    let n = p.tracker.laps().laps().len();
    let certo = format!("Passaste {n} de {n} metas com menos de 15 % da bateria.");
    assert!(r.contains(&certo), "{certo}\n{r}");
    // Noutro carro não se sabe nada.
    let (mut p, _) = corre(&corrida(6), true, baixa, |_, _, _, pk| {
        if let Packet::Session(s) = pk {
            s.formula = 0;
        }
    });
    assert!(!p.session_summary(true).join(" ").contains("bateria"));
    assert!(
        p.take_shadow()
            .iter()
            .all(|l| !l.rule.starts_with("energia."))
    );
}

/// Um flashback desfaz a volta: as metas contam-se outra vez, e a frase espera por uma volta limpa.
#[test]
fn a_flashback_undoes_what_was_counted() {
    let (mut p, _) = corre(&corrida(5), true, |_, _| Jogo { mj: 0.4, ..NORMAL }, nada);
    let antes = p.factos_da_bateria().unwrap();
    p.conselheiros_flashback(3, 500.0);
    let depois = p.factos_da_bateria().unwrap();
    assert_eq!((antes.lines, depois.lines), (4, 2));
    assert!(!p.modo_esquecido());
}

// ---- A mesma ficha com o que chega do jogo e com o que fica guardado

/// Uma corrida do simulador, com as voltas que saem para o disco.
fn guardada(ers: PerfilErs, voltas: u8) -> (Pipeline, Vec<analise::Volta>, Vec<StraightSheet>) {
    let mut sim = Corrida::nova(Opcoes {
        pista_m: 3_000,
        voltas,
        em_pista: 1,
        humanos: Vec::new(),
        paragens: Vec::new(),
        desistencias: Vec::new(),
        ers,
        completo: true,
        combustivel_kg: 60.0,
        gasto_kg: 1.5,
        ..Opcoes::default()
    });
    let mut p = Pipeline::new(LiveHub::new(), DriverPrefs::default(), 25);
    let (mut saidas, mut fichas) = (Vec::new(), Vec::<StraightSheet>::new());
    let mut frame = Vec::new();
    while !sim.acabou() {
        frame.clear();
        sim.passo(&mut frame);
        let ms = (sim.t * 1_000.0) as u64;
        for d in &frame {
            p.on_datagram(d, ms);
        }
        saidas.extend(p.take_closed_laps());
        for f in p.fichas_das_retas() {
            let ja = |x: &StraightSheet| x.lap == f.lap && x.straight == f.straight;
            if !fichas.iter().any(ja) {
                fichas.push(f.clone());
            }
        }
    }
    p.on_datagram(&sim.evento(b"SEND"), (sim.t * 1_000.0) as u64);
    saidas.extend(p.take_closed_laps());
    let voltas = saidas.into_iter().filter_map(|v| {
        // Como ficam no disco: escritas e lidas outra vez.
        let lap = drivingai_lapfile::decode(&drivingai_lapfile::encode(&v.lap).unwrap()).unwrap();
        let x = v.extras?.ficheiro?;
        let x = drivingai_extras::formato::comprimir(&x).unwrap();
        analise::Volta::nova(lap, drivingai_extras::formato::ler(&x).unwrap())
    });
    let voltas = voltas.collect();
    (p, voltas, fichas)
}

#[test]
fn the_live_sheet_is_the_one_of_the_saved_channels() {
    for ers in [PerfilErs::Vazia, PerfilErs::Equilibrado] {
        let (_, voltas, fichas) = guardada(ers, 5);
        assert!(
            voltas.len() >= 4 && fichas.len() >= 6,
            "{} {}",
            voltas.len(),
            fichas.len()
        );
        let mut comparadas = 0;
        for f in &fichas {
            let Some(i) = voltas.iter().position(|v| v.lap.number == f.lap) else {
                continue;
            };
            let g = analise::fichas(&[f.straight], &voltas[i], voltas.get(i + 1));
            let Some(g) = g.first() else { continue };
            comparadas += 1;
            let perto = |nome: &str, a: f32, b: f32, max: f32| {
                assert!((a - b).abs() <= max, "{nome}: {a} e {b}\n{f:?}\n{g:?}");
            };
            // Os canais guardados são de 5 em 5 metros, e a energia em kJ. Em pista a velocidade e a carga podem
            // ser as do pacote de antes (e este carro inventado ganha 5 km/h em cada um).
            perto("saída", f.exit_kmh, g.exit_kmh, 6.0);
            perto("travou", f.end_m, g.end_m, 6.0);
            perto("tempo", f.time_ms, g.time_ms, 90.0);
            perto("entrou com", f.store_in_j, g.store_in_j, 60_000.0);
            perto("saiu com", f.store_out_j, g.store_out_j, 60_000.0);
            perto("gastou", f.spent_j, g.spent_j, 60_000.0);
            perto(
                "sem potência",
                f.without_power_m(),
                g.without_power_m(),
                12.0,
            );
            assert_eq!((f.mode, f.flat_out), (g.mode, g.flat_out), "{f:?}\n{g:?}");
            assert_eq!(f.ran_out(), g.ran_out(), "{f:?}\n{g:?}");
        }
        assert!(comparadas >= 6, "{ers:?}: {comparadas}");
        let vazias = fichas.iter().filter(|f| f.ran_out()).count();
        assert_eq!(vazias > 0, ers == PerfilErs::Vazia, "{ers:?}: {vazias}");
    }
}

/// A ferramenta que decide se a regra passa a falar, sobre voltas inventadas.
#[test]
fn the_tool_finds_the_straights_where_it_runs_out() {
    let (p, voltas, _) = guardada(PerfilErs::Vazia, 6);
    let a = analise::analisa(&voltas);
    assert_eq!((a.voltas, a.pista_m), (voltas.len(), 3_000.0));
    assert!(a.casos().any(|c| c.regra.is_some()), "{}", a.texto());
    let t = a.texto();
    for isto in [
        "por volta gasta",
        "por volta recupera",
        "bateria na meta (%)",
        "sem bateria em",
    ] {
        assert!(t.contains(isto), "{isto}\n{t}");
    }
    // Ficou sem bateria na reta que o resumo diz, e nas mesmas voltas.
    let (curva, vezes) = p.factos_da_bateria().unwrap().ran_out.unwrap();
    let casos = |to: Option<u8>| {
        let dela = a.casos().filter(|c| c.ficha.straight.to == to);
        dela.filter(|c| c.ficha.ran_out()).count()
    };
    assert_eq!(casos(Some(curva)), usize::from(vezes), "{t}");
    // Com bateria sempre, nenhum caso; sem voltas, nada.
    let (_, voltas, _) = guardada(PerfilErs::Equilibrado, 4);
    let a = analise::analisa(&voltas);
    assert!(a.casos().all(|c| c.regra.is_none()), "{}", a.texto());
    assert_eq!(analise::analisa(&[]).voltas, 0);
}

/// Uma volta em [`TRACK`] com os canais da bateria. Na reta depois da curva 2, a partir dos 2300 m não há potência
/// elétrica se `sem_potencia` (a carga em kJ que resta), e a velocidade desce 12 km/h em cada 100 m. A carga desce até
/// lá desde os 1800 m, e volta a subir até à meta.
fn inventada(numero: u8, sem_potencia: Option<u16>) -> analise::Volta {
    let vazia = |d: f32| sem_potencia.filter(|_| (2_300.0..2_950.0).contains(&d));
    let carga = |d: f32| {
        let resta = f32::from(sem_potencia.unwrap_or(2_000));
        let falta = ((2_300.0 - d) / 500.0).max((d - 2_950.0) / 1_050.0);
        (resta + (2_000.0 - resta) * falta.clamp(0.0, 1.0)) as u16
    };
    let (mut amostras, mut canais) = (Vec::new(), Canais::default());
    let (mut d, mut ms) = (0.0f32, 0.0f32);
    while d < LEN {
        let (v, trava) = speed(&TRACK, d);
        let mut kmh = v * 3.6;
        if vazia(d).is_some() && !trava {
            kmh = kmh.min(speed(&TRACK, 2_300.0).0 * 3.6 - (d - 2_300.0) * 0.12);
        }
        amostras.push(drivingai_core::Sample {
            distance_m: d,
            time_ms: ms as u32,
            speed_kmh: kmh,
            throttle: f32::from(u8::from(!trava)),
            brake: f32::from(u8::from(trava)),
            steer: 0.0,
            gear: 8,
        });
        canais.ers_kj.push(carga(d));
        canais.ers_modo.push(1);
        let kw = if vazia(d).is_some() { 0 } else { 3_000 };
        canais.mguk_kw.push(if trava { -2_000 } else { kw });
        ms += 5.0 * 3_600.0 / kmh;
        d += 5.0;
    }
    // Os ficheiros a sério têm também o ponto da meta.
    canais.ers_kj.push(carga(LEN));
    canais.ers_modo.push(1);
    canais.mguk_kw.push(3_000);
    let extras = Ficheiro {
        volta: numero,
        comprimento_m: LEN as u16,
        passo_rapido_m: 5,
        passo_lento_m: 20,
        canais,
        ..Ficheiro::default()
    };
    let lap = Lap::new(numero, ms as u32, true, LEN, amostras);
    analise::Volta::nova(lap, extras).expect("tem os canais todos")
}

/// Ficou sem bateria nas voltas 3 a 5, e na 6 e 7 só sem potência, com bateria: a regra falaria à segunda vez, e
/// nunca quando ainda há carga.
#[test]
fn the_tool_says_when_the_rule_would_speak() {
    let voltas = [None, Some(20), Some(20), Some(20), Some(1_500), Some(1_500)];
    let voltas: Vec<_> = (2u8..)
        .zip(voltas)
        .map(|(n, kj)| inventada(n, kj))
        .collect();
    let a = analise::analisa(&voltas);
    let casos: Vec<_> = a
        .casos()
        .map(|c| (c.ficha.lap, c.regra.is_some(), c.falaria()))
        .collect();
    let certo = [
        (3, true, false),
        (4, true, true),
        (5, true, true),
        (6, false, false),
        (7, false, false),
    ];
    assert_eq!(casos, certo, "{}", a.texto());
    let reta = a.casos().next().unwrap().ficha.straight;
    assert_eq!((reta.exit, reta.to), (Some(2), Some(3)));
    // A volta 2, em que chegou, é a parecida: o que perdeu contra ela é mais do que perdeu por si.
    let r = a.casos().nth(1).unwrap().regra.unwrap();
    assert!(r.lost_like_ms.unwrap() > r.lost_alone_ms, "{r:?}");
    let t = a.texto();
    assert_eq!(t.matches("FALARIA").count(), 2, "{t}");
    assert_eq!(
        t.matches("ainda tinha bateria, não conta").count(),
        2,
        "{t}"
    );
}

/// Um valor trocado num ficheiro lê-se como se fosse bom: a volta em que a carga salta mais do que um carro consegue
/// fica de fora, e diz-se.
#[test]
fn the_tool_leaves_out_an_impossible_charge() {
    let mut voltas: Vec<_> = (2..=5).map(|n| inventada(n, Some(20))).collect();
    let antes = analise::analisa(&voltas);
    assert!(antes.suspeitas.is_empty(), "{:?}", antes.suspeitas);
    // Como quando se troca um bit numa diferença: daí em diante está tudo 1024 kJ acima.
    for kj in &mut voltas[2].extras.canais.ers_kj[300..] {
        *kj += 1_024;
    }
    let a = analise::analisa(&voltas);
    assert_eq!((a.voltas, &a.suspeitas[..]), (3, &[4u8][..]));
    assert!(a.casos().all(|c| c.ficha.lap != 4), "{}", a.texto());
    assert!(a.texto().contains("SUSPEITAS, fora da conta: voltas 4 "));
}

/// A regra só vale em corrida e com os carros de 2026: o total é só dessas sessões. O que não se sabe o que foi só
/// conta se o piloto o confirmar.
#[test]
fn the_tool_only_counts_races_with_2026_cars() {
    let raiz = std::env::temp_dir().join(format!("lapsmate-sessoes-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&raiz);
    let voltas: Vec<_> = (2..=4).map(|n| inventada(n, Some(20))).collect();
    let ficha = |tipo: &str, carro: &str, ano: u16| {
        format!(
            r#"{{"sessao":{{"jogo":"f1-25","ano_regras":{ano},"pista":"pista:0","carro":"{carro}","tipo_sessao":"{tipo}","condicoes":{{}}}},"remota":null}}"#
        )
    };
    for (nome, json) in [
        ("a", Some(ficha("corrida", "f1", 2026))),
        ("b", Some(ficha("qualificacao", "f1", 2026))),
        ("c", Some(ficha("corrida", "f1-2025", 2025))),
        ("d", None),
        ("e", Some("[".repeat(70_000))),
    ] {
        let pasta = raiz.join(nome);
        std::fs::create_dir_all(&pasta).unwrap();
        for v in &voltas {
            let n = v.lap.number;
            let lap = drivingai_lapfile::encode(&v.lap).unwrap();
            let x = drivingai_extras::formato::comprimir(&v.extras).unwrap();
            std::fs::write(pasta.join(format!("volta-{n}.zst")), lap).unwrap();
            std::fs::write(pasta.join(format!("extras-{n}.zst")), x).unwrap();
        }
        if let Some(j) = json {
            std::fs::write(pasta.join("sessao.json"), j).unwrap();
        }
    }
    let l = leitura::le(&raiz);
    std::fs::remove_dir_all(&raiz).unwrap();
    let tipos: Vec<&Tipo> = l.sessoes.iter().map(|s| &s.tipo).collect();
    let outra = |t: &str| Tipo::Outra(t.into());
    assert_eq!(
        tipos,
        [
            &Tipo::Corrida2026,
            &outra("f1-25, qualificacao, carro f1"),
            &outra("f1-25, corrida, carro f1-2025"),
            &Tipo::Desconhecida,
            &Tipo::Desconhecida
        ]
    );
    let uma = analise::analisa(&l.sessoes[0].voltas);
    let falaria = uma.casos().filter(|c| c.falaria()).count();
    assert_eq!((uma.casos().count(), falaria), (3, 2));
    let total = |corridas: usize| {
        format!(
            "Ao todo, em {corridas} corridas com carros de 2026: ficou sem bateria {} vezes, e a regra falaria em {}.",
            3 * corridas,
            falaria * corridas
        )
    };
    let t = relatorio::relatorio(&l, &[]);
    assert!(t.contains(&total(1)), "{t}");
    assert!(t.contains("Por saber o que foram: 4 5."), "{t}");
    assert_eq!(t.matches("à parte, não conta para o total").count(), 2);
    // Confirmar uma que se sabe que foi qualificação não a faz contar.
    let t = relatorio::relatorio(&l, &[2, 4]);
    assert!(t.contains(&total(2)), "{t}");
    assert!(t.contains("Por saber o que foram: 5."), "{t}");
}

/// Os canais de outra volta, ou sem a energia, não se juntam a esta.
#[test]
fn the_tool_never_mixes_laps() {
    let (_, mut voltas, _) = guardada(PerfilErs::Equilibrado, 3);
    let (a, b) = (voltas.remove(0), voltas.remove(0));
    assert!(analise::Volta::nova(a.lap.clone(), b.extras).is_none());
    let mut sem = a.extras.clone();
    sem.canais.mguk_kw.clear();
    assert!(analise::Volta::nova(a.lap.clone(), sem).is_none());
    // O mesmo número e outro tempo: são de outra tentativa. Sem se saber um dos tempos, não se diz que não é.
    for (tempo_ms, serve) in [(Some(a.lap.time_ms + 1), false), (None, true)] {
        let x = Ficheiro {
            tempo_ms,
            ..a.extras.clone()
        };
        let v = analise::Volta::nova(a.lap.clone(), x);
        assert_eq!(v.is_some(), serve, "{tempo_ms:?}");
    }
    assert!(analise::Volta::nova(a.lap, a.extras).is_some());
}

/// Uma pasta como a da app e outra como a do servidor, com lixo pelo meio e um atalho para fora: lê as voltas, não
/// segue o atalho e não escreve nada.
#[test]
fn the_tool_only_reads_the_folder_it_is_given() {
    let raiz = std::env::temp_dir().join(format!("lapsmate-bateria-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&raiz);
    let (dentro, fora) = (raiz.join("dentro"), raiz.join("fora"));
    let (_, voltas, _) = guardada(PerfilErs::Vazia, 3);
    let escreve = |p: std::path::PathBuf, b: &[u8]| {
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, b).unwrap();
    };
    for v in &voltas {
        let n = v.lap.number;
        let lap = drivingai_lapfile::encode(&v.lap).unwrap();
        let x = drivingai_extras::formato::comprimir(&v.extras).unwrap();
        escreve(dentro.join(format!("fila/uma/volta-{n}.zst")), &lap);
        escreve(dentro.join(format!("fila/uma/extras-{n}.zst")), &x);
        escreve(dentro.join(format!("laps/piloto/outra/{n}.zst")), &lap);
        escreve(dentro.join(format!("telemetria/piloto/outra/{n}.zst")), &x);
        // Só a volta, sem os canais, e com os de outra tentativa.
        escreve(dentro.join(format!("fila/velha/volta-{n}.zst")), &lap);
        let outra = Ficheiro {
            tempo_ms: Some(1),
            ..v.extras.clone()
        };
        let x = drivingai_extras::formato::comprimir(&outra).unwrap();
        escreve(dentro.join(format!("fila/vezes/volta-{n}.zst")), &lap);
        escreve(dentro.join(format!("fila/vezes/extras-{n}.zst")), &x);
        escreve(fora.join(format!("volta-{n}.zst")), &lap);
    }
    escreve(
        dentro.join("fila/uma/volta-99.zst"),
        b"isto nao e uma volta",
    );
    escreve(dentro.join("fila/uma/sessao.json"), b"{}");
    #[cfg(unix)]
    std::os::unix::fs::symlink(&fora, dentro.join("atalho")).unwrap();
    let antes = conta(&dentro);
    let l = leitura::le(&dentro);
    let n = voltas.len();
    assert!(n >= 2);
    assert_eq!((l.ficheiros, l.estranhos), (7 * n + 1, 1));
    assert_eq!(l.trocados, n);
    let sessoes: Vec<_> = l
        .sessoes
        .iter()
        .map(|s| (s.guardadas, s.voltas.len()))
        .collect();
    assert_eq!(sessoes, [(n, n), (n, n), (n, 0), (n, 0)]);
    let textos = [0, 1].map(|i| analise::analisa(&l.sessoes[i].voltas).texto());
    assert_eq!(textos[0], textos[1]);
    assert_eq!(conta(&dentro), antes);
    std::fs::remove_dir_all(&raiz).unwrap();
}

/// Quantas coisas há numa pasta, até ao fundo.
fn conta(p: &Path) -> usize {
    let dentro = std::fs::read_dir(p).unwrap().flatten();
    dentro
        .map(|e| {
            let pasta = e.file_type().unwrap().is_dir();
            1 + if pasta { conta(&e.path()) } else { 0 }
        })
        .sum()
}
