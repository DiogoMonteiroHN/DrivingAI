//! O que é justo pedir ao piloto numa curva: a volta de referência fez-se com outro carro, ou sem
//! ninguém à frente? Com a asa partida, pneus gastos, intermédios ou colado a outro carro trava-se
//! mais cedo de propósito, e "trava mais tarde" mandava-o em frente. **Tudo sintético.**
//!
//! Aqui é o treinador, que só fala fora de corrida: um treino em modo corrida. Em corrida falam as
//! prioridades do stint, com os mesmos cenários em [`super::prioridades`].

use super::cruzamentos::Luta;
use super::radio::dura;
use super::*;

const MAIS_TARDE: &str = "Curva 1: trava 15 metros mais tarde.";

/// Trava para a curva 1 65 m antes da referência.
fn cedo() -> Corners {
    let mut c = TRACK;
    c[0].3 = 22.0;
    c
}

/// Uma volta e o carro com que se faz.
#[derive(Clone, Copy)]
struct Volta {
    curvas: Corners,
    tempo: u8,
    composto: u8,
    desgaste: f32,
    /// Dano (%) na asa da frente, e a partir de onde (m) nesta volta.
    asa: (u8, f32),
    /// Um carro a tantos metros à frente.
    frente: Option<f32>,
}

const BOA: Volta = Volta {
    curvas: TRACK,
    tempo: 0,
    composto: 16,
    desgaste: 5.0,
    asa: (0, 0.0),
    frente: None,
};

/// Corre estas voltas numa sessão deste tipo (15: corrida); devolve os conselhos de curva que se
/// ouviram, com a volta. `muda` mexe no agente e no pacote das voltas do piloto a cada imagem.
fn corre_em(
    tipo: u8,
    voltas: &[Volta],
    mut muda: impl FnMut(&mut Pipeline, u8, f32, u64, &mut drivingai_telemetry_f1::LapData),
) -> Vec<(u8, String)> {
    let mut p = Pipeline::new(LiveHub::new(), DriverPrefs::default(), 25);
    let (mut now, mut last) = (0u64, 0u32);
    let mut conselhos = Vec::new();
    let mut ouvir = |p: &mut Pipeline, n: u8, ts: u64, dec: Vec<Decision>| {
        for x in dec {
            let (Decision::Say(m) | Decision::Interrupt(m)) = x;
            p.set_speech_duration(ts, Duration::from_millis(dura(&m.text)));
            if m.key.starts_with(CORNER_KEY) {
                conselhos.push((n, m.text));
            }
        }
    };
    for (n, v) in (1u8..).zip(voltas) {
        let mut s = session_of_type(tipo);
        (s[29], s[30], s[32]) = (v.tempo, 25, 20);
        p.on_datagram(&s, now);
        if n == 1 {
            p.on_datagram(&lights(b"LGOT"), now);
        }
        let (pacotes, t) = lap(n, &v.curvas, last, now);
        for (i, (ts, b)) in pacotes.into_iter().enumerate() {
            let mut pk = parse(&b).unwrap();
            if let Packet::LapData(l) = &mut pk {
                let d = l.cars[0].lap_distance_m;
                (l.cars[0].result_status, l.cars[0].driver_status) = (2, 4);
                if let Some(m) = v.frente {
                    l.cars[1] = l.cars[0];
                    l.cars[1].lap_distance_m = (d + m) % LEN;
                }
                muda(&mut p, n, d, ts, &mut l.cars[0]);
            }
            let dec = p.on_packet(&pk, ts);
            ouvir(&mut p, n, ts, dec);
            if i % 30 == 2 {
                let d = dist_of(&b).expect("pacote das voltas");
                let asa = if d >= v.asa.1 { v.asa.0 } else { 0 };
                let estado = car_status(v.composto, n, 100.0, 1.0);
                for b in [estado, damage(asa, v.desgaste)] {
                    let dec = p.on_datagram(&b, ts);
                    ouvir(&mut p, n, ts, dec);
                }
            }
            now = ts;
        }
        last = t + u32::from(n);
    }
    conselhos
}

/// Um treino em modo corrida.
fn corre(voltas: &[Volta]) -> Vec<(u8, String)> {
    corre_em(1, voltas, |p, _, _, _, _| modo_corrida(p))
}

fn modo_corrida(p: &mut Pipeline) {
    p.set_driving_mode(Some(DrivingMode::Race));
}

/// Três voltas a travar cedo com este carro, depois de uma boa com o carro inteiro.
fn depois_de_uma_boa(v: Volta) -> Vec<(u8, String)> {
    corre(&[BOA, v, v, v])
}

fn mais_tarde(voltas: &[u8]) -> Vec<(u8, String)> {
    voltas.iter().map(|&n| (n, MAIS_TARDE.into())).collect()
}

/// O carro já não trava como na volta de referência: não se manda travar mais tarde.
#[test]
fn a_worse_car_than_the_reference_is_never_told_to_brake_later() {
    let mau = Volta {
        curvas: cedo(),
        ..BOA
    };
    assert_eq!(
        depois_de_uma_boa(mau)[..],
        mais_tarde(&[2, 3]),
        "o mesmo carro"
    );
    let quase = Volta {
        asa: (8, 0.0),
        desgaste: 20.0,
        ..mau
    };
    assert_eq!(depois_de_uma_boa(quase).len(), 2, "pouco diferente");
    let asa = Volta {
        asa: (80, 0.0),
        ..mau
    };
    let gastos = Volta {
        desgaste: 75.0,
        ..mau
    };
    let duros = Volta {
        composto: 18,
        ..mau
    };
    // Parou de chover, a pista ainda está molhada: o jogo diz tempo seco.
    let intermedios = Volta {
        tempo: 2,
        composto: 7,
        ..mau
    };
    // 65 m é mais do que uns duros explicam (até 30 m, cala-se: ver `mudancas`).
    assert_eq!(depois_de_uma_boa(duros)[..], mais_tarde(&[2, 3]), "duros");
    for (nome, v) in [
        ("asa", asa),
        ("gastos", gastos),
        ("intermédios", intermedios),
    ] {
        assert_eq!(depois_de_uma_boa(v), [], "{nome}");
        // Também a passar mais devagar: a este carro nem a velocidade se pede.
        let mut devagar = v;
        devagar.curvas[0].1 = 70.0;
        assert_eq!(corre(&[BOA, devagar]), [], "{nome}");
    }
    // Uma volta de referência já com a asa assim serve.
    let boa_com_asa = Volta {
        asa: (80, 0.0),
        ..BOA
    };
    assert_eq!(corre(&[boa_com_asa, asa])[..], mais_tarde(&[2]));
    // Partiu-a só na última curva dela: o resto foi com a asa inteira.
    let mut lenta = BOA;
    lenta.curvas[2].1 = 100.0;
    let partiu_no_fim = Volta {
        asa: (80, 3_500.0),
        ..BOA
    };
    assert_eq!(corre(&[lenta, partiu_no_fim, asa, asa]), []);
}

/// O conselho estava à espera de vez e a asa partiu-se entretanto: já não é para este carro.
#[test]
fn advice_waiting_when_the_wing_breaks_is_dropped() {
    let ouve = |asa: (u8, f32)| {
        let v = Volta {
            curvas: cedo(),
            asa,
            ..BOA
        };
        corre_em(1, &[BOA, v], |p, n, d, ts, _| {
            modo_corrida(p);
            // A voz está ocupada até uns segundos depois da curva 1.
            if n == 2 && (600.0..1_000.0).contains(&d) {
                p.set_conversation_duration(ts, Duration::from_secs(3));
            }
        })
    };
    assert_eq!(ouve((0, 0.0))[..], mais_tarde(&[2]));
    // Pouco dano para se avisar, muito para lhe pedir o que a asa inteira dava.
    assert_eq!(ouve((15, 1_050.0)), []);
}

/// A menos de um segundo do carro da frente trava-se mais cedo para não lhe bater: diz-se o
/// problema seguinte da curva, se o houver.
#[test]
fn braking_early_behind_another_car_is_not_a_mistake() {
    let atras = |curvas: Corners, frente: f32| Volta {
        curvas,
        frente: Some(frente),
        ..BOA
    };
    assert_eq!(depois_de_uma_boa(atras(cedo(), 12.0)), []);
    assert_eq!(
        depois_de_uma_boa(atras(cedo(), 400.0))[..],
        mais_tarde(&[2, 3]),
        "longe"
    );
    let mut devagar = cedo();
    devagar[0].1 = 70.0;
    let c = corre(&[BOA, atras(devagar, 12.0)]);
    assert_eq!(c.len(), 1, "{c:?}");
    assert!(c[0].1.starts_with("Curva 1: leva mais velocidade"), "{c:?}");
    // No contrarrelógio o carro à frente é um fantasma.
    let contrarrelogio = corre_em(18, &[BOA, atras(cedo(), 12.0)], |_, _, _, _, _| ());
    assert_eq!(contrarrelogio[..], mais_tarde(&[2]));
}

/// Na hora de falar há um carro logo à frente: "trava mais tarde" espera que ele se vá, ou caduca.
/// Os outros conselhos de curva dizem-se.
#[test]
fn braking_later_is_never_said_with_a_car_close_ahead() {
    let com = |later_m: Option<f32>, sai: f32| {
        let mut b = Luta::nova();
        b.ate(10.0);
        // A 30 m/s, 15 m são meio segundo.
        b.dar(&parse(&telemetry(108.0, 1.0, 0.0, 4, 0.0)).unwrap());
        b.outro = (15.0, 0.0);
        b.ate(12.0);
        let mut m = Message::new(
            "corner.1",
            Topic::Braking,
            Priority::Normal,
            MAIS_TARDE,
            b.pc_ms,
            12_000,
        );
        m.later_m = later_m;
        b.p.arbiter.push(m, &DriverPrefs::default());
        b.ate(sai);
        let antes = b.vezes(MAIS_TARDE).0;
        b.outro = (90.0, 0.0);
        b.ate(40.0);
        (antes, b.vezes(MAIS_TARDE).0)
    };
    assert_eq!(com(Some(40.0), 18.0), (0, 1));
    assert_eq!(com(Some(40.0), 26.0), (0, 0));
    assert_eq!(com(None, 18.0), (1, 1));
}

/// Quem não pode, ou não quer, travar mais tarde ouve-o duas vezes; depois a vez é de outra curva.
/// Depois das boxes, volta a poder ouvir (não na volta de saída, com os pneus frios).
#[test]
fn braking_later_is_said_twice_and_then_gives_its_turn_away() {
    let mut curvas = cedo();
    curvas[2].1 = 100.0; // e passa devagar na curva 3
    let v = Volta { curvas, ..BOA };
    let voltas = [BOA, v, v, v, v, v, v];
    // As voltas em que se falou da curva 1, e as em que se falou da curva 3.
    let voltas_de = |c: &[(u8, String)]| {
        ["Curva 1: trava", "Curva 3: leva"].map(|inicio| {
            let mut n: Vec<u8> = c
                .iter()
                .filter(|(_, t)| t.starts_with(inicio))
                .map(|(n, _)| *n)
                .collect();
            n.dedup();
            n
        })
    };
    // Em modo corrida há um por volta: a curva 3 só fala quando a 1 lhe dá a vez.
    let c = corre(&voltas);
    assert_eq!(voltas_de(&c), [vec![2, 3], vec![4, 5, 6, 7]], "{c:?}");
    // Em modo qualificação cabem os dois.
    let c = corre_em(1, &voltas, |_, _, _, _, _| ());
    assert_eq!(voltas_de(&c), [vec![2, 3], vec![2, 3, 4, 5, 6, 7]], "{c:?}");
    let c = corre_em(1, &voltas, |p, n, d, _, eu| {
        modo_corrida(p);
        eu.pit_status = u8::from(n == 4 && d > 3_600.0 || n == 5 && d < 200.0);
    });
    assert_eq!(voltas_de(&c), [vec![2, 3, 6, 7], vec![4]], "{c:?}");
}
