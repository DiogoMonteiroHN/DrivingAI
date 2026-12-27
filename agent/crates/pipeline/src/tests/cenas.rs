//! As cenas mais curtas em que a voz da 0.2.3 falhou. Encontrou-as, na revisão, um simulador de
//! corridas inteiras (60 corridas inventadas de 20 voltas, com a verdade de cada instante ao lado
//! do que se ouviu); aqui fica a versão mais pequena de cada uma. **Tudo sintético.**

use super::cruzamentos::{AO_LADO, CINCO, ESQUERDA, LONGE, Luta};
use super::radio::{self, com_safety_car, dura};
use super::*;

const DIREITA: &str = "Carro do lado direito.";
const LIVRE: &str = "Livre.";
const PARADO: &str = "Carro parado na pista, cuidado.";
const LENTO: &str = "Carro lento à frente.";
const VERMELHA: &str = "Bandeira vermelha, volta às boxes.";
const SC: &str = "Safety Car.";

/// Num comboio, o segundo carro encosta com o primeiro ainda ao lado: o aviso que se deu era do
/// primeiro, que já seguiu em frente. O piloto tem de ouvir falar do segundo.
#[test]
fn the_second_car_of_a_train_is_announced() {
    let falas = radio::ouve(
        14_000,
        |_| 60.0,
        |t| {
            let s = t as f32 / 1_000.0;
            let primeiro = if (3.0..9.0).contains(&s) {
                (-8.0 + 8.0 * (s - 3.0), 2.5, 68.0)
            } else {
                radio::LONGE
            };
            let x = match t {
                3_500..4_400 => -7.5,
                4_400..5_600 => -2.0,
                5_600..6_600 => -8.5,
                6_600..12_600 => -1.0,
                12_600..13_500 => -9.0,
                _ => -500.0,
            };
            vec![primeiro, (x, 2.5, 60.0)]
        },
        &[],
    );
    let do_segundo = falas
        .iter()
        .find(|f| f.1 == DIREITA && f.0 > 4_400)
        .map(|f| f.0);
    assert!(do_segundo.is_some_and(|t| t <= 7_000), "{falas:?}");
    let livre: Vec<u64> = falas.iter().filter(|f| f.1 == LIVRE).map(|f| f.0).collect();
    assert!(livre.len() == 1 && livre[0] > 12_600, "{falas:?}");
}

/// "Repete" depois de "Livre.": se entretanto encostou alguém, nunca se repete "Livre.".
#[test]
fn a_repeat_never_says_clear_with_a_car_alongside() {
    let depois_de_livre = || {
        let mut b = Luta::nova();
        b.ate(10.0);
        b.outro = AO_LADO;
        b.ate(14.5);
        b.outro = LONGE;
        b.ate_dizer(LIVRE);
        b.ate(15.9);
        b.falas.clear();
        b.p.on_driver_said("repete", b.pc_ms);
        b
    };
    // O carro volta antes de haver vez para repetir.
    let mut b = depois_de_livre();
    b.ate(16.2);
    b.outro = AO_LADO;
    b.ate(24.0);
    assert_eq!(b.textos(), [ESQUERDA]);
    // Sem ninguém, repete-se.
    let mut b = depois_de_livre();
    b.ate(24.0);
    assert_eq!(b.textos(), [LIVRE]);
    // O aviso era de um carro que já lá não está; e do que lá está.
    for (outro, resposta) in [(LONGE, LIVRE), (AO_LADO, ESQUERDA)] {
        let mut b = Luta::nova();
        b.ate(10.0);
        b.outro = AO_LADO;
        b.ate(11.5);
        b.outro = outro;
        b.ate(13.0);
        b.falas.clear();
        b.p.on_driver_said("repete", b.pc_ms);
        b.ate(17.0);
        assert_eq!(b.textos(), [resposta]);
    }
}

/// O mesmo com as bandeiras: "Bandeira verde." pedida outra vez e o Safety Car a sair antes de se
/// repetir; "Pista livre." e a amarela a voltar.
#[test]
fn a_repeat_never_says_the_track_is_green_when_it_is_not() {
    const VERDE: &str = "Bandeira verde.";
    for sai_outra_vez in [false, true] {
        let mut b = Luta::nova();
        b.ate(10.0);
        b.safety_car = 1;
        b.ate(20.0);
        b.safety_car = 0;
        b.ate_dizer(VERDE);
        b.ate(23.0);
        b.falas.clear();
        b.p.on_driver_said("repete", b.pc_ms);
        // A voz está ocupada: espera.
        b.p.set_conversation_duration(b.pc_ms, Duration::from_secs(3));
        b.safety_car = sai_outra_vez.into();
        b.ate(35.0);
        assert_eq!(b.textos(), [if sai_outra_vez { SC } else { VERDE }]);
    }
}

/// A bandeira azul apagou-se: pedida outra vez, já não há ninguém para deixar passar. Enquanto
/// estiver acesa, repete-se.
#[test]
fn a_repeat_never_says_a_blue_flag_that_is_gone() {
    const AZUL: &str = "Bandeira azul, deixa passar.";
    let azul = |acesa: bool, relogio_s: f32| {
        let status = car_status_fuel(16, 1, 100.0, 0.0, 50.0);
        let Ok(Packet::CarStatus(mut c)) = parse(&status) else {
            unreachable!();
        };
        c.header.session_time = relogio_s;
        c.cars[0].vehicle_fia_flags = if acesa { 2 } else { 0 };
        Packet::CarStatus(c)
    };
    for acesa in [true, false] {
        let mut b = Luta::nova();
        b.ate(10.0);
        b.dar(&azul(true, b.relogio()));
        assert_eq!(b.textos(), [AZUL]);
        b.ate(13.0);
        b.dar(&azul(acesa, b.relogio()));
        b.falas.clear();
        b.p.on_driver_said("repete", b.pc_ms);
        b.ate(20.0);
        assert_eq!(b.vezes(AZUL).0, usize::from(acesa), "{:?}", b.falas);
    }
}

/// O que se pede outra vez e já não é verdade, frase a frase.
#[test]
fn what_is_no_longer_true_is_not_repeated() {
    let nada = Agora {
        neutra: false,
        safety_car: false,
        boxes: false,
        distancia_mudou: false,
        azul: false,
        amarela: false,
        janela_aberta: false,
        janela_acaba: false,
    };
    let sc = Agora {
        neutra: true,
        safety_car: true,
        ..nada
    };
    let boxes = Agora {
        boxes: true,
        ..nada
    };
    let amarela = Agora {
        amarela: true,
        ..nada
    };
    let aberta = Agora {
        janela_aberta: true,
        ..nada
    };
    let acaba = Agora {
        janela_acaba: true,
        ..nada
    };
    for (chave, agora, mente) in [
        (TRACK_CLEAR_KEY, nada, false),
        (TRACK_CLEAR_KEY, amarela, true),
        (YELLOW_KEYS[1], nada, true),
        (YELLOW_KEYS[1], amarela, false),
        (PLANO_SC, sc, false),
        (PLANO_SC, nada, true),
        (PLANO_SC, Agora { boxes: true, ..sc }, true),
        (PLANO_JANELA, aberta, false),
        (PLANO_JANELA, acaba, true),
        (PLANO_JANELA, nada, true),
        (
            PLANO_JANELA,
            Agora {
                boxes: true,
                ..aberta
            },
            true,
        ),
        (PLANO_ULTIMA, acaba, false),
        (PLANO_ULTIMA, nada, true),
        (crate::especialistas::DISTANCIA, nada, false),
        (crate::especialistas::DISTANCIA, sc, true),
        // Um conselho de curva pedido outra vez não é sobre agora.
        ("corner.3", boxes, false),
        ("corner.3", sc, false),
        ("diretor.segundos", sc, false),
    ] {
        assert_eq!(agora.repetida_mentia(chave), mente, "{chave}: {agora:?}");
    }
}

/// Uma distância que esperou pela vez só se diz se ainda for essa.
#[test]
fn a_gap_that_changed_while_it_waited_is_not_said() {
    for (agora, vezes) in [(800, 1), (1_000, 1), (1_200, 0), (400, 0), (0, 0)] {
        let falas = radio::com_carro_atras_a(
            |_| (-40.0, false),
            |t| if t < 3_000 { 800 } else { agora },
            &[(0, radio::vermelha())],
        );
        let ditas = falas.iter().filter(|f| f.1 == radio::OITO).count();
        assert_eq!(ditas, vezes, "{agora}: {falas:?}");
    }
}

/// Um pacote das voltas que chega depois do seguinte não é um flashback: não corta o Safety Car a
/// meio, nem apaga a bandeira vermelha que espera (o jogo só a dá uma vez).
#[test]
fn a_late_packet_is_not_a_flashback() {
    let mut b = Luta::nova();
    b.ate(10.0);
    b.outro = AO_LADO;
    b.ate(12.0);
    b.safety_car = 1;
    let dada = b.ate_dizer(SC);
    b.ate(dada + 0.3);
    b.trocados();
    b.ate(20.0);
    assert_eq!(b.vezes(SC), (1, 1), "{:?}", b.falas);
    assert_eq!(b.vezes(ESQUERDA), (1, 1), "{:?}", b.falas);

    let mut b = Luta::nova();
    b.ate(10.0);
    b.outro = AO_LADO;
    b.ate_dizer(ESQUERDA);
    b.evento(b"RDFL");
    b.ate(10.5);
    b.trocados();
    b.ate(20.0);
    assert_eq!(b.vezes(VERMELHA), (1, 1), "{:?}", b.falas);
}

/// Num flashback a sério, a vermelha e a de xadrez que esperavam continuam à espera se já tinham
/// sido dadas nesse momento: o jogo não as volta a dar. As de depois não aconteceram.
#[test]
fn a_flag_waiting_to_be_said_survives_the_flashbacks_it_should() {
    for (codigo, frase) in [(b"RDFL", VERMELHA), (b"CHQF", "Bandeira de xadrez.")] {
        for (para_s, vezes) in [(30.2, 1), (20.0, 0)] {
            let mut b = Luta::nova();
            b.ate(29.0);
            b.outro = AO_LADO;
            b.ate_dizer(ESQUERDA);
            b.ate(30.0);
            // Uma frase comprida de outra bandeira: a que chega tem de esperar.
            b.safety_car = 1;
            b.ate_dizer(SC);
            b.instante = 30 * 60;
            b.evento(codigo);
            b.ate(30.6);
            b.quadro += 10;
            b.instante = (para_s * 60.0) as u32 - 1;
            b.ate(para_s + 9.0);
            assert_eq!(b.vezes(frase).0, vezes, "{para_s}: {:?}", b.falas);
        }
    }
}

/// O flashback chega com uma bandeira a ser dita: acaba de se dizer, e o carro que lá está avisa-se
/// a seguir.
#[test]
fn a_flag_being_said_is_heard_whole_through_a_flashback() {
    let mut b = Luta::nova();
    b.ate(30.0);
    b.safety_car = 1;
    let dada = b.ate_dizer(SC);
    b.ate(dada + 0.4);
    b.quadro += 10;
    b.instante = ((dada + 0.1) * 60.0) as u32;
    b.outro = AO_LADO;
    b.ate_dizer(ESQUERDA);
    assert_eq!(b.vezes(SC), (1, 1), "{:?}", b.falas);
    assert!(!b.falas.last().unwrap().corta, "{:?}", b.falas);
}

/// Uma bandeira esperava pela vez quando o piloto pediu um flashback para antes dela, e a voz
/// calou-se durante o menu. O pacote do evento, e os que chegam antes do das voltas, ainda não dizem
/// para onde se voltou: não se começa a dizer nada, e o carro que lá está avisa-se logo.
#[test]
fn a_flag_undone_by_the_flashback_is_not_started_by_it() {
    for (evento, movimento_antes) in [(true, false), (true, true), (false, true)] {
        let mut b = Luta::nova();
        b.ate(30.0);
        b.outro = AO_LADO;
        b.ate_dizer(ESQUERDA);
        b.evento(b"RDFL");
        b.ate(b.relogio() + 0.5);
        b.falas.clear();
        b.pausa(150);
        if evento {
            b.evento(b"FLBK");
        }
        b.instante = 28 * 60;
        b.movimento_antes = movimento_antes;
        let voltou = b.pc_ms;
        b.ate(38.0);
        assert_eq!(b.vezes(VERMELHA).0, 0, "{:?}", b.falas);
        let aviso = &b.falas[0];
        assert!(
            aviso.texto == ESQUERDA && aviso.ms <= voltou + 200,
            "{evento} {movimento_antes}, de volta aos {voltou}: {:?}",
            b.falas
        );
    }
    // Se é de antes desse momento, continua a contar: diz-se depois do aviso de lado.
    let mut b = Luta::nova();
    b.ate(30.0);
    b.outro = AO_LADO;
    b.ate_dizer(ESQUERDA);
    b.evento(b"RDFL");
    let dada = b.relogio();
    b.ate(dada + 0.5);
    b.pausa(150);
    b.evento(b"FLBK");
    b.instante = ((dada + 0.2) * 60.0) as u32;
    b.ate(38.0);
    assert_eq!(b.vezes(VERMELHA), (1, 1), "{:?}", b.falas);
}

/// O flashback chega com uma frase de segurança a ser dita e desfá-la: já não é verdade, e um carro
/// ao lado não espera que ela acabe.
#[test]
fn a_flag_being_said_that_was_undone_does_not_hold_back_a_warning() {
    for frase in [VERMELHA, PARADO, SC] {
        let mut b = Luta::nova();
        b.ate(30.0);
        match frase {
            VERMELHA => b.evento(b"RDFL"),
            PARADO => (b.outro, b.v.1) = ((200.0, 0.0), 0.0),
            _ => b.safety_car = 1,
        }
        if frase != VERMELHA {
            b.ate_dizer(frase);
        }
        assert_eq!(b.textos(), [frase]);
        b.ate(b.relogio() + 0.2);
        b.pausa(10);
        b.instante = 28 * 60;
        (b.outro, b.v.1, b.safety_car) = (AO_LADO, b.v.0, 0);
        let aviso = b.ate_dizer(ESQUERDA);
        assert!(aviso <= 28.3, "{frase}: {aviso}: {:?}", b.falas);
    }
}

/// Um carro da grelha que só arranca 0,9 s depois das luzes não está parado, nem quando um flashback
/// volta à partida. Se não arrancar mesmo, avisa-se das duas vezes.
#[test]
fn a_late_start_is_not_a_stopped_car_even_after_a_flashback() {
    for arranca in [true, false] {
        let mut b = Luta::nova();
        b.corrida = true;
        b.ate(9.0);
        b.outro = (120.0, 0.0);
        b.v.1 = 0.0;
        let partida = |b: &mut Luta, de: f32| {
            b.falas.clear();
            b.ate(de);
            while b.relogio() < 14.0 {
                if arranca {
                    b.v.1 = (10.0 * (b.relogio() - 10.9)).max(0.0);
                }
                b.passo();
            }
            assert_eq!(b.vezes(PARADO).0, usize::from(!arranca), "{:?}", b.falas);
        };
        b.ate(10.0);
        b.evento(b"LGOT");
        partida(&mut b, 10.0);
        b.v.1 = 0.0;
        b.flashback(10.2);
        partida(&mut b, 10.2);
    }
}

/// O mesmo quando a grelha se forma outra vez depois de uma bandeira vermelha, e num flashback para
/// antes das luzes, quer o jogo volte a mandar o evento delas quer não. O piloto só anda com elas
/// apagadas.
#[test]
fn a_late_start_is_not_a_stopped_car_on_a_restart_nor_before_the_lights() {
    // Parados na grelha até às luzes; o da frente arranca 0,9 s depois delas, ou não arranca.
    let partida = |b: &mut Luta, luzes: f32, evento: bool, arranca: bool| {
        (b.outro, b.v) = ((120.0, 0.0), (0.0, 0.0));
        b.ate(luzes);
        assert_eq!(b.vezes(PARADO).0, 0, "{:?}", b.falas);
        if evento {
            b.evento(b"LGOT");
        }
        let dadas = b.pc_ms;
        b.v.0 = 30.0;
        while b.relogio() < luzes + 4.0 {
            if arranca {
                b.v.1 = (10.0 * (b.relogio() - luzes - 0.9)).max(0.0);
            }
            b.passo();
        }
        assert_eq!(b.vezes(PARADO).0, usize::from(!arranca), "{:?}", b.falas);
        if let Some(f) = b.falas.iter().find(|f| f.texto == PARADO) {
            assert!((1_200..1_400).contains(&(f.ms - dadas)), "{:?}", b.falas);
        }
        b.falas.clear();
    };
    for arranca in [true, false] {
        for evento in [true, false] {
            let mut b = Luta::nova();
            b.corrida = true;
            partida(&mut b, 10.0, true, arranca);
            b.flashback(7.0);
            partida(&mut b, 10.0, evento, arranca);
        }
        let mut b = Luta::nova();
        b.corrida = true;
        partida(&mut b, 10.0, true, arranca);
        (b.outro, b.v.1) = (LONGE, 30.0);
        b.ate(50.0);
        b.falas.clear();
        partida(&mut b, 60.0, true, arranca);
        // De volta à corrida de antes dessa segunda partida: quem lá está parado avisa-se logo.
        (b.outro, b.v) = ((120.0, 0.0), (30.0, 0.0));
        b.flashback(48.0);
        let aviso = b.ate_dizer(PARADO);
        assert!(aviso <= 48.3, "{aviso}: {:?}", b.falas);
    }
}

/// Com um carro ao lado, não se diz como fazer a curva ("trava 15 metros mais tarde."), mesmo que
/// ele já lá estivesse quando o conselho chegou. Se ele se for embora a tempo, diz-se; senão,
/// caduca.
#[test]
fn corner_advice_waits_while_a_car_is_alongside() {
    const CONSELHO: &str = "Curva 5: trava 15 metros mais tarde.";
    let com_carro_ate = |sai: f32| {
        let mut b = Luta::nova();
        b.ate(10.0);
        b.outro = AO_LADO;
        b.ate_dizer(ESQUERDA);
        b.ate(16.0);
        b.falas.clear();
        let m = Message::new(
            "corner.5",
            Topic::Braking,
            Priority::Normal,
            CONSELHO,
            b.pc_ms,
            drivingai_engineer::arbiter::CORNER_TIP_TTL_MS,
        );
        b.p.arbiter.push(m, &DriverPrefs::default());
        b.ate(sai);
        assert_eq!(b.vezes(CONSELHO).0, 0, "{sai}: {:?}", b.falas);
        b.outro = LONGE;
        b.ate(40.0);
        b.vezes(CONSELHO)
    };
    assert_eq!(com_carro_ate(21.0), (1, 1));
    assert_eq!(com_carro_ate(30.0), (0, 0));
    // Uma penalização não é um conselho: diz-se com o carro lá.
    let mut b = Luta::nova();
    b.ate(10.0);
    b.outro = AO_LADO;
    b.ate_dizer(ESQUERDA);
    b.conta = (0, 5, 0);
    b.ate(17.0);
    assert_eq!(b.vezes(CINCO), (1, 1), "{:?}", b.falas);
}

/// Um carro abranda à frente e fica parado: ouve-se que vai lento e, mal para, que está parado.
#[test]
fn a_car_that_slows_down_and_stops_ahead_is_called_twice() {
    let mut b = Luta::nova();
    b.p.set_recorded(Recorded::new(|t| !t.starts_with("Curva")));
    let referencia = closed_lap(TRACK);
    b.v = (60.0, 60.0);
    b.outro = (330.0, 0.0);
    b.ate(31.0);
    let c = b.p.condition();
    assert!(b.p.coach.set_reference_for(c, referencia));
    // A 1860 m, na reta grande, começa a travar a 25 m/s².
    let mut parou = 0.0;
    while b.outro.0 > 0.0 {
        let t = b.relogio() - 31.0;
        b.v.1 = (60.0 - 25.0 * t).max(0.0);
        b.outro.0 += (b.v.1 - 60.0) / 60.0;
        if b.v.1 == 0.0 && parou == 0.0 {
            parou = b.relogio();
        }
        b.passo();
    }
    assert_eq!(b.textos(), [LENTO, PARADO]);
    let quando = b.falas[1].ms as f32 / 1_000.0;
    assert!((parou - 0.3..=parou + 0.1).contains(&quando), "{quando}");
}

/// Dá estas voltas (a primeira é a referência) numa corrida em modo qualificação, onde fala o
/// treinador (no modo corrida falam as prioridades: ver [`super::prioridades`]); devolve o que se disse:
/// (volta, metros, frase). `muda` mexe em cada pacote das voltas; `sc`: os metros da volta 2 com Safety
/// Car.
fn da_voltas(
    curvas: &[Corners],
    sc: std::ops::Range<f32>,
    muda: impl Fn(u8, f32, &mut drivingai_telemetry_f1::LapData),
) -> (Pipeline, Vec<(u8, f32, String)>) {
    let mut p = Pipeline::new(LiveHub::new(), DriverPrefs::default(), 25);
    p.on_datagram(&race_session(20, 0, 0), 0);
    p.on_datagram(&lights(b"LGOT"), 0);
    p.set_driving_mode(Some(DrivingMode::Qualifying));
    let (mut now, mut last, mut antes) = (0u64, 0u32, 0u8);
    let mut falas = Vec::new();
    for (n, c) in (1u8..).zip(curvas) {
        let (pacotes, t) = lap(n, c, last, now);
        for (ts, b) in pacotes {
            let mut dec = Vec::new();
            let mut pk = parse(&b).unwrap();
            if let Packet::LapData(l) = &mut pk {
                let d = l.cars[0].lap_distance_m;
                (l.cars[0].result_status, l.cars[0].driver_status) = (2, 4);
                muda(n, d, &mut l.cars[0]);
                let agora = u8::from(n == 2 && sc.contains(&d));
                if agora != antes {
                    antes = agora;
                    let s = com_safety_car(race_session(20, 0, 0), agora);
                    dec.extend(p.on_datagram(&s, ts));
                }
            }
            let d = dist_of(&b);
            dec.extend(p.on_packet(&pk, ts));
            for x in dec {
                let (Decision::Say(m) | Decision::Interrupt(m)) = x;
                p.set_speech_duration(ts, Duration::from_millis(dura(&m.text)));
                falas.push((n, d.unwrap_or(f32::NAN), m.text));
            }
            now = ts;
        }
        last = t + u32::from(n);
    }
    (p, falas)
}

fn conselhos(falas: &[(u8, f32, String)]) -> Vec<&str> {
    let de_curva = falas.iter().filter(|f| f.2.starts_with("Curva "));
    de_curva.map(|f| f.2.as_str()).collect()
}

/// Atrás do Safety Car anda-se devagar de propósito: nem durante a volta nem ao passar na meta se
/// diz como fazer as curvas, mesmo que ele tenha recolhido antes dela.
#[test]
fn no_corner_advice_about_a_lap_behind_the_safety_car() {
    let mut devagar = TRACK;
    devagar[2] = (3000.0, 70.0, 2, 15.0);
    let voltas = [TRACK, devagar, TRACK];
    let (_, falas) = da_voltas(&voltas, 0.0..0.0, |_, _, _| ());
    assert_eq!(conselhos(&falas).len(), 1, "sem ele, diz-se: {falas:?}");
    // Até à meta; recolhe antes dela; e recolhe com o carro ainda na curva.
    for fim in [LEN + 1.0, 3_800.0, 3_030.0] {
        let (p, falas) = da_voltas(&voltas, 2_300.0..fim, |_, _, _| ());
        assert_eq!(conselhos(&falas), [""; 0], "{fim}: {falas:?}");
        // Nem conta para o ritmo e os elogios.
        let contam: Vec<u8> = p.laps_que_contam().iter().map(|l| l.number).collect();
        assert_eq!(contam, [1], "{fim}");
    }
}

/// Nas boxes há limitador: não se dão conselhos das curvas que lá se fazem, nem à saída delas.
#[test]
fn no_corner_advice_about_the_pit_lane() {
    let mut boxes = TRACK;
    boxes[2] = (3000.0, 80.0, 2, 40.0);
    let voltas = [TRACK, boxes, TRACK];
    assert_eq!(
        conselhos(&da_voltas(&voltas, 0.0..0.0, |_, _, _| ()).1).len(),
        1
    );
    for saida in [3_050.0, 3_900.0, LEN + 1.0] {
        let (_, falas) = da_voltas(&voltas, 0.0..0.0, |n, d, eu| {
            eu.pit_status = u8::from(n == 2 && (2_700.0..saida).contains(&d));
        });
        assert_eq!(conselhos(&falas), [""; 0], "{saida}: {falas:?}");
    }
    // Entra nas boxes com um conselho à espera de vez.
    let mut b = Luta::nova();
    b.ate(30.0);
    b.p.set_conversation_duration(b.pc_ms, Duration::from_secs(2));
    let m = Message::new(
        "corner.3",
        Topic::Braking,
        Priority::Normal,
        "Curva 3: estás a travar demasiado cedo.",
        b.pc_ms,
        12_000,
    );
    b.p.arbiter.push(m, &DriverPrefs::default());
    b.nas_boxes = true;
    b.ate(50.0);
    assert_eq!(b.textos(), [""; 0]);
}

/// Uma penalização pedida outra vez continua a repetir-se (não muda com o que se passa à volta).
#[test]
fn a_repeat_of_anything_else_is_still_the_same_phrase() {
    let mut b = Luta::nova();
    b.ate(60.0);
    b.conta = (0, 5, 0);
    b.ate_dizer(CINCO);
    b.ate(63.0);
    b.falas.clear();
    b.p.on_driver_said("repete", b.pc_ms);
    b.ate(70.0);
    assert_eq!(b.textos(), [CINCO]);
}
