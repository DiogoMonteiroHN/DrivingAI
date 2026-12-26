//! A corrida muda entre a volta de referência e a de agora: começa ou para de chover, um toque, uma
//! bandeira, uma paragem. O que se media antes já não se pede ao piloto. **Tudo sintético.**

use super::cruzamentos::ESQUERDA;
use super::radio::{com_safety_car, dura, vermelha};
use super::*;

const MAIS_TARDE: &str = "Curva 1: trava 15 metros mais tarde.";

/// O que se passa à volta do piloto; cada volta parte do que ficou da anterior.
struct Cena {
    /// Tempo do jogo (0: limpo, 2: nublado, 3: chuva fraca, 4: chuva forte) e pista (°C).
    tempo: u8,
    pista_c: u8,
    /// Amarela numa zona do primeiro setor (o da curva 1).
    amarela: bool,
    /// O jogo manda o estado e os danos do carro (os outros jogos não os têm).
    estado: bool,
    composto: u8,
    desgaste: f32,
    /// Danos (%): asa da frente, travões, e o de um pneu.
    asa: u8,
    travoes: u8,
    pneu: u8,
    /// Outro carro: metros à frente e para a direita.
    outro: Option<(f32, f32)>,
    boxes: bool,
    /// Pacotes a mandar já.
    ja: Vec<Vec<u8>>,
    /// O piloto pede "repete".
    repete: bool,
    /// O que se ouviu por último.
    ouviu: Option<String>,
}

struct Ensaio {
    p: Pipeline,
    tipo: u8,
    now: u64,
    last: u32,
    /// Relógio da sessão no início da volta (s).
    volta_s: f32,
    quadro: u32,
    cena: Cena,
    /// O que se começou a dizer: (volta, metros, frase).
    falas: Vec<(u8, f32, String)>,
}

impl Ensaio {
    fn novo(tipo: u8) -> Self {
        let mut p = Pipeline::new(LiveHub::new(), DriverPrefs::default(), 25);
        p.on_datagram(&session_of_type(tipo), 0);
        Self {
            p,
            tipo,
            now: 0,
            last: 0,
            volta_s: 1.0,
            quadro: 0,
            cena: Cena {
                tempo: 0,
                pista_c: 25,
                amarela: false,
                estado: true,
                composto: 16,
                desgaste: 5.0,
                asa: 0,
                travoes: 0,
                pneu: 0,
                outro: None,
                boxes: false,
                ja: Vec::new(),
                repete: false,
                ouviu: None,
            },
            falas: Vec::new(),
        }
    }

    /// Uma corrida já a andar.
    fn corrida() -> Self {
        let mut e = Self::novo(15);
        e.p.on_datagram(&lights(b"LGOT"), 0);
        e
    }

    fn dar(&mut self, n: u8, d: f32, s: f32, mut b: Vec<u8>, muda: impl FnOnce(&mut Packet)) {
        b[15..19].copy_from_slice(&s.to_le_bytes());
        let mut pk = parse(&b).expect("pacote");
        muda(&mut pk);
        for x in self.p.on_packet(&pk, self.now) {
            let (Decision::Say(m) | Decision::Interrupt(m)) = x;
            self.p
                .set_speech_duration(self.now, Duration::from_millis(dura(&m.text)));
            self.cena.ouviu = Some(m.text.clone());
            self.falas.push((n, d, m.text));
        }
    }

    fn sessao(&self) -> Vec<u8> {
        let mut b = com_safety_car(session_of_type(self.tipo), 0);
        (b[29], b[30], b[32]) = (self.cena.tempo, self.cena.pista_c, 20);
        b[47] = 1; // uma zona de comissários, no início da volta
        b[48..52].copy_from_slice(&0.05f32.to_le_bytes());
        b[52] = if self.cena.amarela { 3 } else { 1 };
        b
    }

    /// Dá a volta `n` entre estes metros. `muda` mexe na cena em cada imagem.
    fn troco(
        &mut self,
        n: u8,
        c: &Corners,
        metros: std::ops::Range<f32>,
        mut muda: impl FnMut(f32, &mut Cena),
    ) {
        let (pacotes, t) = lap(n, c, self.last, 0);
        let base = self.now + 20;
        let mut inicio = None;
        for tres in pacotes.chunks(3) {
            let (ts, d) = (tres[2].0, dist_of(&tres[2].1).expect("voltas"));
            if !metros.contains(&d) {
                continue;
            }
            self.now = base + ts - *inicio.get_or_insert(ts);
            let s = self.volta_s + ts as f32 / 1_000.0;
            self.quadro += 1;
            muda(d, &mut self.cena);
            for b in std::mem::take(&mut self.cena.ja) {
                self.dar(n, d, s, b, |_| ());
            }
            if std::mem::take(&mut self.cena.repete) {
                self.p.on_driver_said("repete", self.now);
            }
            if self.quadro.is_multiple_of(30) {
                self.dar(n, d, s, self.sessao(), |_| ());
            }
            self.dar(n, d, s, tres[0].1.clone(), |_| ());
            let outro = self.cena.outro;
            match outro {
                Some((x, z)) => self.dar(n, d, s, motion(0.0, 0.0), |pk| {
                    if let (Packet::Motion(m), Packet::Motion(dois)) = (pk, two_cars(x, z).0) {
                        m.cars = dois.cars;
                    }
                }),
                None => self.dar(n, d, s, tres[1].1.clone(), |_| ()),
            }
            let boxes = self.cena.boxes;
            self.dar(n, d, s, tres[2].1.clone(), |pk| {
                let Packet::LapData(l) = pk else {
                    unreachable!()
                };
                let eu = &mut l.cars[0];
                (eu.result_status, eu.driver_status) = (2, 4);
                eu.pit_status = boxes.into();
                eu.sector = u8::from(d > 1_300.0) + u8::from(d > 2_600.0);
                if let Some((x, _)) = outro {
                    l.cars[1] = l.cars[0];
                    l.cars[1].lap_distance_m = d + x;
                }
            });
            if self.quadro % 10 == 1 && self.cena.estado {
                self.dar(
                    n,
                    d,
                    s,
                    car_status(self.cena.composto, n, 100.0, 1.0),
                    |_| (),
                );
                let (travoes, pneu) = (self.cena.travoes, self.cena.pneu);
                let b = damage(self.cena.asa, self.cena.desgaste);
                self.dar(n, d, s, b, |pk| {
                    if let Packet::CarDamage(c) = pk {
                        c.cars[0].brakes_damage = [travoes; 4];
                        c.cars[0].tyres_damage[1] = pneu;
                    }
                });
            }
        }
        if metros.end >= LEN {
            self.last = t + u32::from(n);
            self.volta_s += t as f32 / 1_000.0;
        }
    }

    fn volta(&mut self, n: u8, c: &Corners, muda: impl FnMut(f32, &mut Cena)) {
        self.troco(n, c, 0.0..LEN + 1.0, muda);
    }

    /// Dá as voltas `voltas` assim.
    fn voltas(&mut self, voltas: std::ops::RangeInclusive<u8>, c: &Corners) {
        for n in voltas {
            self.volta(n, c, |_, _| ());
        }
    }

    /// As voltas em que se começou a dizer isto.
    fn quando(&self, texto: &str) -> Vec<u8> {
        let ditas = self.falas.iter().filter(|f| f.2 == texto);
        ditas.map(|f| f.0).collect()
    }
}

/// Trava para a curva 1 65 m antes da volta boa.
fn cedo() -> Corners {
    let mut c = TRACK;
    c[0].3 = 22.0;
    c
}

/// A volta em que começou a chover é quase toda a seco: não mede as da chuva. Uma volta inteira à
/// chuva já mede as seguintes, quando a pista deixar de mudar.
#[test]
fn a_lap_that_was_half_dry_does_not_measure_the_ones_in_the_rain() {
    let mut e = Ensaio::corrida();
    e.voltas(1..=1, &TRACK);
    e.volta(2, &TRACK, |d, c| c.tempo = if d < 3_300.0 { 0 } else { 3 });
    assert_eq!(e.p.condition(), Condition::LightRain);
    e.voltas(3..=4, &cedo());
    assert_eq!(e.quando(MAIS_TARDE), [0u8; 0], "{:?}", e.falas);

    let mut e = Ensaio::corrida();
    e.voltas(1..=1, &TRACK);
    e.volta(2, &TRACK, |d, c| c.tempo = if d < 3_300.0 { 0 } else { 3 });
    e.voltas(3..=4, &TRACK);
    e.voltas(5..=5, &cedo());
    assert_eq!(e.quando(MAIS_TARDE), [5], "{:?}", e.falas);
}

/// Parou de chover e a pista ainda está molhada, com os mesmos pneus de seco: a volta a seco não é
/// medida para já. Volta a sê-lo quando houver outra perto dela.
#[test]
fn a_track_still_wet_after_the_rain_is_not_compared_with_a_dry_lap() {
    let mut e = Ensaio::corrida();
    e.voltas(1..=2, &TRACK);
    e.volta(3, &cedo(), |d, c| {
        c.tempo = if (500.0..3_700.0).contains(&d) { 3 } else { 2 };
    });
    let mut devagar = cedo();
    devagar[1].1 = 120.0; // e passa a curva 2 mais devagar
    e.voltas(4..=5, &devagar);
    let curvas = e.falas.iter().filter(|f| f.2.starts_with("Curva "));
    assert_eq!(curvas.count(), 0, "{:?}", e.falas);
    e.voltas(6..=6, &TRACK);
    e.voltas(7..=7, &cedo());
    assert_eq!(e.quando(MAIS_TARDE), [7], "{:?}", e.falas);
}

/// O conselho está à espera de vez e começa a chover: já não é para esta pista.
#[test]
fn advice_waiting_when_the_rain_starts_is_dropped() {
    // Com a voz ocupada até depois de começar a chover.
    let espera = |tempo: u8| {
        let mut e = Ensaio::corrida();
        e.voltas(1..=1, &TRACK);
        e.troco(2, &cedo(), 0.0..800.0, |_, _| ());
        let ocupada = e.now;
        e.p.set_conversation_duration(ocupada, Duration::from_secs(4));
        e.troco(2, &cedo(), 800.0..LEN + 1.0, |d, c| {
            if d >= 900.0 {
                c.tempo = tempo;
            }
        });
        e
    };
    assert_eq!(espera(0).quando(MAIS_TARDE), [2]);
    let e = espera(4);
    assert_eq!(e.quando(MAIS_TARDE), [0u8; 0], "{:?}", e.falas);
}

/// A frase está a ser dita, a asa parte-se e um aviso corta-a: não volta a dizer-se. Nem quando o
/// piloto pede para repetir.
#[test]
fn advice_being_said_when_the_wing_breaks_is_not_said_again() {
    let corre = |asa: u8| {
        let mut e = Ensaio::corrida();
        e.voltas(1..=1, &TRACK);
        let mut dita = None;
        e.volta(2, &cedo(), |d, c| {
            if c.ouviu.as_deref() == Some(MAIS_TARDE) {
                dita = dita.or(Some(d));
            }
            if let Some(ha) = dita.map(|onde| d - onde) {
                if ha > 5.0 {
                    c.asa = asa;
                }
                c.outro = (30.0..80.0).contains(&ha).then_some((0.0, -2.0));
            }
        });
        e
    };
    let e = corre(0);
    assert_eq!(
        e.quando(MAIS_TARDE).len(),
        2,
        "volta inteira: {:?}",
        e.falas
    );
    assert_eq!(e.quando(ESQUERDA).len(), 1);
    for asa in [12, 30, 80] {
        let e = corre(asa);
        assert_eq!(e.quando(ESQUERDA).len(), 1, "{asa}");
        assert_eq!(e.quando(MAIS_TARDE).len(), 1, "{asa}: {:?}", e.falas);
    }
    let repete = |asa: u8| {
        let mut e = Ensaio::corrida();
        e.voltas(1..=1, &TRACK);
        let mut pediu = false;
        e.volta(2, &cedo(), |d, c| {
            if d >= 1_300.0 {
                c.asa = asa;
            }
            c.repete = d >= 2_100.0 && !std::mem::replace(&mut pediu, d >= 2_100.0);
        });
        e.quando(MAIS_TARDE).len()
    };
    assert_eq!([repete(0), repete(15)], [2, 1]);
}

/// Um toque na própria volta de referência, sem se ter visto nenhuma antes dela: o resto da volta
/// foi com o carro inteiro.
#[test]
fn a_hit_during_the_first_lap_is_not_the_car_it_was_driven_with() {
    for onde in [1_050.0, 3_500.0] {
        let mut e = Ensaio::corrida();
        e.volta(1, &TRACK, |d, c| {
            if d >= onde {
                c.asa = 80;
            }
        });
        e.voltas(2..=3, &cedo());
        assert_eq!(e.quando(MAIS_TARDE), [0u8; 0], "{onde}: {:?}", e.falas);
    }
}

/// A volta de referência travou antes do sítio do costume e ainda nenhuma o confirmou: não se manda
/// travar depois do que ela fez.
#[test]
fn braking_later_never_goes_past_the_reference_lap_itself() {
    let mut e = Ensaio::corrida();
    let mut lenta = TRACK;
    lenta[2].1 = 90.0; // perde na curva 3
    e.voltas(1..=4, &lenta);
    e.volta(5, &lenta, |d, c| c.boxes = d > 3_800.0);
    e.volta(6, &cedo(), |d, c| {
        c.boxes = d < 200.0;
        c.composto = 18;
    });
    e.voltas(7..=7, &cedo());
    let mut mais = cedo();
    mais[0].1 = 84.0; // passa mais devagar, a travar quase no mesmo sítio
    e.voltas(8..=8, &mais);
    // A 7 é a melhor e passa a ser a referência; a 8 trava onde ela travou.
    assert_eq!(e.p.coach.reference().map(|r| r.number), Some(7));
    let oito: Vec<&str> = e
        .falas
        .iter()
        .filter(|f| f.0 == 8)
        .map(|f| f.2.as_str())
        .collect();
    assert_eq!(
        oito,
        ["Curva 1: leva mais velocidade, 90 km/h no meio em vez de 85."]
    );
}

/// Com bandeira vermelha volta-se devagar às boxes: nada sobre curvas até recomeçar.
#[test]
fn no_corner_advice_after_a_red_flag() {
    let mut e = Ensaio::corrida();
    e.voltas(1..=1, &TRACK);
    let mut mostrada = false;
    e.volta(2, &cedo(), |d, c| {
        if d >= 600.0 && !std::mem::replace(&mut mostrada, true) {
            c.ja.push(vermelha());
        }
    });
    e.voltas(3..=3, &cedo());
    assert_eq!(e.quando("Bandeira vermelha, volta às boxes."), [2]);
    let curvas = e.falas.iter().filter(|f| f.2.starts_with("Curva "));
    assert_eq!(curvas.count(), 0, "{:?}", e.falas);
    // As luzes apagam-se outra vez: é corrida.
    e.cena.ja.push(lights(b"LGOT"));
    e.voltas(4..=5, &cedo());
    assert_eq!(e.quando(MAIS_TARDE).first(), Some(&4), "{:?}", e.falas);
}

/// Com amarela no setor da curva abranda-se por obrigação: essa curva não se julga, nem na meta.
#[test]
fn no_advice_about_a_corner_under_a_yellow_flag() {
    let corre = |de: f32, ate: f32| {
        let mut e = Ensaio::corrida();
        e.voltas(1..=1, &TRACK);
        e.volta(2, &cedo(), |d, c| c.amarela = (de..ate).contains(&d));
        e
    };
    assert_eq!(corre(0.0, 0.0).quando(MAIS_TARDE), [2]);
    for (de, ate) in [(200.0, 1_200.0), (200.0, 5_000.0)] {
        let mut e = corre(de, ate);
        let amarelas = e.quando("Bandeira amarela no setor um.");
        assert_eq!(amarelas, [2], "{:?}", e.falas);
        assert_eq!(e.quando(MAIS_TARDE), [0u8; 0], "{ate}: {:?}", e.falas);
        // Sem ela, na volta seguinte, diz-se.
        e.volta(3, &cedo(), |_, c| c.amarela = false);
        assert_eq!(e.quando(MAIS_TARDE), [3], "{ate}: {:?}", e.falas);
    }
}

/// O resumo do fim da sessão também não pede a quem andou com o carro partido, ou atrás de outro, o
/// que a volta boa fez.
#[test]
fn the_summary_only_asks_for_what_that_car_could_do() {
    let resumo = |muda: fn(&mut Cena)| {
        let mut e = Ensaio::corrida();
        e.voltas(1..=1, &TRACK);
        for n in 2..=4 {
            e.volta(n, &cedo(), |_, c| muda(c));
        }
        let mut fim = header(3);
        fim.extend(b"SEND");
        fim.resize(45, 0);
        e.troco(5, &TRACK, 0.0..100.0, |d, c| {
            if d > 50.0 && !fim.is_empty() {
                c.ja.push(std::mem::take(&mut fim));
            }
        });
        let r = e.p.take_end_summary();
        assert!(r[0].starts_with("Sessão terminada: 4 voltas"), "{r:?}");
        r.iter().any(|t| t == MAIS_TARDE)
    };
    assert!(resumo(|_| ()));
    assert!(!resumo(|c| c.asa = 80));
    assert!(!resumo(|c| c.outro = Some((12.0, 0.0))));
}

/// Os outros jogos não dizem como está o carro nem onde andam os outros: em corrida não se manda
/// travar mais tarde; sozinho em pista, sim.
#[test]
fn without_the_car_state_braking_later_is_not_said_in_a_race() {
    let corre = |tipo: u8| {
        let mut e = Ensaio::novo(tipo);
        e.p.set_source(Source {
            game: Game::Acc,
            ..Source::default()
        });
        e.cena.estado = false;
        if tipo == 15 {
            e.cena.ja.push(lights(b"LGOT"));
        }
        e.voltas(1..=1, &TRACK);
        let mut devagar = cedo();
        devagar[2].1 = 100.0;
        e.voltas(2..=3, &devagar);
        e
    };
    assert_eq!(corre(1).quando(MAIS_TARDE), [2, 3]);
    let e = corre(15);
    assert_eq!(e.quando(MAIS_TARDE), [0u8; 0], "{:?}", e.falas);
    // O resto diz-se.
    assert!(e.falas.iter().any(|f| f.2.starts_with("Curva 3: leva")));
}

/// O que mais também trava pior: travões estragados, um furo, e o que não se sabia da volta de
/// referência.
#[test]
fn brakes_a_puncture_and_an_unknown_reference_count_too() {
    let corre = |antes: fn(&mut Cena), depois: fn(&mut Cena)| {
        let mut e = Ensaio::corrida();
        e.volta(1, &TRACK, |_, c| antes(c));
        for n in 2..=3 {
            e.volta(n, &cedo(), |_, c| depois(c));
        }
        e.quando(MAIS_TARDE)
    };
    assert_eq!(corre(|_| (), |_| ()), [2, 3]);
    assert_eq!(corre(|_| (), |c| c.travoes = 90), [0u8; 0], "travões");
    assert_eq!(corre(|_| (), |c| c.pneu = 100), [0u8; 0], "furo");
    // O dano de um pneu que só acompanha o desgaste não é um furo.
    let gasto: fn(&mut Cena) = |c| (c.desgaste, c.pneu) = (24.0, 24);
    assert_eq!(corre(|_| (), gasto), [2, 3], "desgaste");
    assert_eq!(
        corre(|c| c.desgaste = f32::NAN, |c| c.desgaste = 75.0),
        [0u8; 0],
        "desgaste por saber"
    );
    let sem_estado: fn(&mut Cena) = |c| c.estado = false;
    let asa: fn(&mut Cena) = |c| (c.estado, c.asa) = (true, 80);
    assert_eq!(corre(sem_estado, asa), [0u8; 0], "referência sem estado");
}

/// Lado a lado na travagem também se trava mais cedo, mesmo com o outro um pouco atrás.
#[test]
fn braking_early_side_by_side_is_not_a_mistake() {
    let mut e = Ensaio::corrida();
    e.voltas(1..=1, &TRACK);
    e.volta(2, &cedo(), |d, c| {
        c.outro = (300.0..720.0).contains(&d).then_some((-2.0, -2.0));
    });
    assert_eq!(e.quando(ESQUERDA), [2], "{:?}", e.falas);
    assert_eq!(e.quando(MAIS_TARDE), [0u8; 0], "{:?}", e.falas);
}

/// Um flashback para a volta anterior não esquece que a curva se fez atrás de outro carro.
#[test]
fn a_flashback_into_the_previous_lap_remembers_who_was_ahead() {
    for atras in [false, true] {
        let mut e = Ensaio::corrida();
        e.voltas(1..=1, &TRACK);
        let (antes_s, antes_last) = (e.volta_s, e.last);
        // De propósito sem voz: só interessa o que se diz ao fechar a volta.
        e.p.set_conversation_duration(e.now, Duration::from_secs(55));
        e.volta(2, &cedo(), |d, c| {
            c.outro = (atras && d < 1_000.0).then_some((12.0, 0.0));
        });
        e.troco(3, &TRACK, 0.0..150.0, |_, _| ());
        (e.volta_s, e.last) = (antes_s, antes_last);
        e.falas.clear();
        e.troco(2, &cedo(), 3_900.0..LEN + 1.0, |_, _| ());
        e.p.set_conversation_duration(e.now, Duration::from_millis(100));
        e.troco(3, &TRACK, 0.0..500.0, |_, _| ());
        assert_eq!(
            e.quando(MAIS_TARDE).len(),
            usize::from(!atras),
            "{:?}",
            e.falas
        );
    }
}

/// A pista a andar à volta dos 35 °C não faz recomeçar a conta das duas vezes.
#[test]
fn a_track_around_35_degrees_does_not_restart_the_count() {
    let mut e = Ensaio::corrida();
    let quente = |d: f32, c: &mut Cena| c.pista_c = if d > 2_000.0 { 35 } else { 34 };
    for n in 1..=2 {
        e.volta(n, &TRACK, quente);
    }
    for n in 3..=8 {
        e.volta(n, &cedo(), quente);
    }
    assert_eq!(e.quando(MAIS_TARDE).len(), 2, "{:?}", e.falas);
}

/// À saída das boxes os pneus estão frios: nessa volta não se fala de curvas. Na seguinte, sim.
#[test]
fn no_corner_advice_on_the_lap_out_of_the_pits() {
    let mut e = Ensaio::corrida();
    e.voltas(1..=2, &TRACK);
    e.volta(3, &TRACK, |d, c| c.boxes = d > 3_800.0);
    let mut devagar = cedo();
    devagar[0].1 = 70.0;
    e.volta(4, &devagar, |d, c| c.boxes = d < 200.0);
    let curvas = |e: &Ensaio| {
        let c = e.falas.iter().filter(|f| f.2.starts_with("Curva "));
        c.map(|f| f.0).collect::<Vec<_>>()
    };
    assert_eq!(curvas(&e), [0u8; 0], "{:?}", e.falas);
    e.voltas(5..=5, &devagar);
    assert_eq!(curvas(&e), [5], "{:?}", e.falas);
}

/// Um toque pequeno só cala "trava mais tarde": o resto continua a dizer-se. Com o dano que se
/// avisa (20 %), cala-se também o que esse carro já não faz.
#[test]
fn a_small_dent_does_not_silence_the_engineer() {
    let corre = |asa: u8| {
        let mut e = Ensaio::corrida();
        e.voltas(1..=1, &TRACK);
        let mut devagar = cedo();
        devagar[0].1 = 70.0;
        for n in 2..=3 {
            e.volta(n, &devagar, |_, c| c.asa = asa);
        }
        let de_curva = e.falas.iter().filter(|f| f.2.starts_with("Curva 1: "));
        de_curva.map(|f| f.2[9..14].to_string()).collect::<Vec<_>>()
    };
    assert_eq!(corre(0), ["trava", "trava"]);
    assert_eq!(corre(12), ["leva ", "leva "]);
    assert_eq!(corre(30), [""; 0]);
}

/// Com outros pneus, só uma travagem bem mais cedo do que eles explicam merece "trava mais tarde".
#[test]
fn with_other_tyres_only_a_big_gap_is_told() {
    let corre = |composto: u8, trava: f32| {
        let mut e = Ensaio::novo(1); // treinos: diz-se também o que custa pouco
        e.voltas(1..=1, &TRACK);
        let mut c = TRACK;
        c[0].3 = trava;
        e.volta(2, &c, |_, cena| cena.composto = composto);
        e.quando(MAIS_TARDE).len()
    };
    // 25 m mais cedo, e 65 m.
    assert_eq!([corre(16, 30.3), corre(16, 22.0)], [1, 1]);
    assert_eq!([corre(18, 30.3), corre(18, 22.0)], [0, 1]);
    // Intermédios: nunca.
    assert_eq!(corre(7, 22.0), 0);
}

/// Depois de "Poupa os pneus" não se pede o que os gasta, até haver outros.
#[test]
fn after_saving_the_tyres_nothing_that_wears_them_is_asked() {
    let mut e = Ensaio::corrida();
    e.voltas(1..=2, &TRACK);
    let m = Message::new(
        "pneus.stint",
        Topic::Tyres,
        Priority::Low,
        drivingai_engineer::stint::SAVE_TYRES,
        e.now,
        60_000,
    );
    e.p.arbiter.push(m, &DriverPrefs::default());
    e.voltas(3..=3, &TRACK);
    assert_eq!(e.quando(drivingai_engineer::stint::SAVE_TYRES), [3]);
    e.voltas(4..=5, &cedo());
    assert_eq!(e.quando(MAIS_TARDE), [0u8; 0], "{:?}", e.falas);
    e.volta(6, &TRACK, |d, c| c.boxes = d > 3_800.0);
    e.volta(7, &TRACK, |d, c| c.boxes = d < 200.0);
    e.voltas(8..=8, &cedo());
    assert_eq!(e.quando(MAIS_TARDE), [8], "{:?}", e.falas);
}
