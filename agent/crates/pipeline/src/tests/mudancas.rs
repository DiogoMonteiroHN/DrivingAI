//! A corrida muda entre a volta de referência e a de agora: começa ou para de chover, um toque, uma
//! bandeira, uma paragem. O que se media antes já não se pede ao piloto. **Tudo sintético.**
//!
//! O treinador só fala fora de corrida: aqui é um treino em modo corrida. Em corrida falam as
//! prioridades do stint, com os mesmos cenários em [`super::prioridades`].

use super::cruzamentos::ESQUERDA;
use super::radio::{com_safety_car, dura, vermelha};
use super::*;
use drivingai_telemetry_f1::{CarTelemetry2, MAX_CARS, PacketCarTelemetry2};

const MAIS_TARDE: &str = "Curva 1: trava 15 metros mais tarde.";

/// O que se passa à volta do piloto; cada volta parte do que ficou da anterior.
pub(super) struct Cena {
    /// Tempo do jogo (0: limpo, 2: nublado, 3: chuva fraca, 4: chuva forte) e pista (°C).
    pub(super) tempo: u8,
    pub(super) pista_c: u8,
    /// Amarela numa zona, que começa a esta parte da volta (a do costume é no primeiro setor, o da curva
    /// 1).
    pub(super) amarela: bool,
    pub(super) zona: f32,
    /// O jogo manda o estado e os danos do carro (os outros jogos não os têm).
    pub(super) estado: bool,
    pub(super) composto: u8,
    pub(super) desgaste: f32,
    /// O combustível no depósito (kg; `None`: chega e sobra).
    pub(super) kg: Option<f32>,
    /// A bateria (MJ e modo) e se tem o Overtake (`None`: não vem o pacote 16).
    pub(super) bateria: Option<(f32, u8, bool)>,
    /// Danos (%): asa da frente, travões, e o de um pneu.
    pub(super) asa: u8,
    pub(super) travoes: u8,
    pub(super) pneu: u8,
    /// Outro carro: metros à frente e para a direita, e a que velocidade vai (m/s).
    pub(super) outro: Option<(f32, f32)>,
    pub(super) outro_ms: f32,
    /// Vai a ser dobrado: leva duas voltas a menos.
    pub(super) dobrado: bool,
    /// Voltas da corrida que o jogo anuncia (0: não diz).
    pub(super) total: u8,
    /// Janela de paragem que o jogo dá: a volta ideal e a última (0: não dá).
    pub(super) janela: (u8, u8),
    /// Safety Car (0: não, 1: em pista).
    pub(super) sc: u8,
    pub(super) boxes: bool,
    /// `m_resultStatus` do piloto (2: em pista), e se está a ver outro carro.
    pub(super) estado_dele: u8,
    pub(super) a_assistir: bool,
    /// Paragens que o jogo já contou.
    pub(super) paragens: u8,
    /// O jogo anulou a volta em curso.
    pub(super) anulada: bool,
    /// Os primeiros pacotes de cada volta ainda trazem a distância do fim da anterior.
    pub(super) meta_atrasada: bool,
    /// Pacotes a mandar já.
    pub(super) ja: Vec<Vec<u8>>,
    /// O piloto pede "repete".
    pub(super) repete: bool,
    /// O que se ouviu por último.
    pub(super) ouviu: Option<String>,
}

pub(super) struct Ensaio {
    pub(super) p: Pipeline,
    tipo: u8,
    pub(super) now: u64,
    pub(super) last: u32,
    /// Relógio da sessão no início da volta (s).
    pub(super) volta_s: f32,
    quadro: u32,
    pub(super) cena: Cena,
    /// O que se começou a dizer: (volta, metros, frase).
    pub(super) falas: Vec<(u8, f32, String)>,
}

impl Ensaio {
    pub(super) fn novo(tipo: u8) -> Self {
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
                zona: 0.05,
                estado: true,
                composto: 16,
                desgaste: 5.0,
                kg: None,
                bateria: None,
                asa: 0,
                travoes: 0,
                pneu: 0,
                outro: None,
                outro_ms: 50.0,
                dobrado: false,
                total: 20,
                janela: (0, 0),
                sc: 0,
                boxes: false,
                estado_dele: 2,
                a_assistir: false,
                paragens: 0,
                anulada: false,
                meta_atrasada: false,
                ja: Vec::new(),
                repete: false,
                ouviu: None,
            },
            falas: Vec::new(),
        }
    }

    /// Uma corrida já a andar.
    pub(super) fn corrida() -> Self {
        let mut e = Self::novo(15);
        e.p.on_datagram(&lights(b"LGOT"), 0);
        e
    }

    /// Um treino em modo corrida: fala o treinador, com os limites de uma corrida.
    fn treino() -> Self {
        let mut e = Self::novo(1);
        e.p.set_driving_mode(Some(DrivingMode::Race));
        e
    }

    pub(super) fn dar(
        &mut self,
        n: u8,
        d: f32,
        s: f32,
        mut b: Vec<u8>,
        muda: impl FnOnce(&mut Packet),
    ) {
        b[15..19].copy_from_slice(&s.to_le_bytes());
        let mut pk = parse(&b).expect("pacote");
        muda(&mut pk);
        self.entrega(n, d, &pk);
    }

    fn entrega(&mut self, n: u8, d: f32, pk: &Packet) {
        for x in self.p.on_packet(pk, self.now) {
            let (Decision::Say(m) | Decision::Interrupt(m)) = x;
            self.p
                .set_speech_duration(self.now, Duration::from_millis(dura(&m.text)));
            self.cena.ouviu = Some(m.text.clone());
            self.falas.push((n, d, m.text));
        }
    }

    fn sessao(&self) -> Vec<u8> {
        let mut b = com_safety_car(session_of_type(self.tipo), self.cena.sc);
        (b[29], b[30], b[32]) = (self.cena.tempo, self.cena.pista_c, self.cena.total);
        b[47] = 1; // uma zona de comissários
        b[48..52].copy_from_slice(&self.cena.zona.to_le_bytes());
        b[52] = if self.cena.amarela { 3 } else { 1 };
        b
    }

    /// Dá a volta `n` entre estes metros. `muda` mexe na cena em cada imagem.
    pub(super) fn troco(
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
                let (janela, a_assistir) = (self.cena.janela, self.cena.a_assistir);
                self.dar(n, d, s, self.sessao(), |pk| {
                    if let Packet::Session(s) = pk {
                        (s.pit_stop_window_ideal_lap, s.pit_stop_window_latest_lap) = janela;
                        s.is_spectating = a_assistir;
                    }
                });
            }
            self.dar(n, d, s, tres[0].1.clone(), |_| ());
            let (outro, outro_ms) = (self.cena.outro, self.cena.outro_ms);
            match outro {
                Some((x, z)) => self.dar(n, d, s, motion(0.0, 0.0), |pk| {
                    if let (Packet::Motion(m), Packet::Motion(dois)) = (pk, two_cars(x, z).0) {
                        m.cars = dois.cars;
                        m.cars[1].world_velocity[0] = outro_ms;
                    }
                }),
                None => self.dar(n, d, s, tres[1].1.clone(), |_| ()),
            }
            let (boxes, paragens) = (self.cena.boxes, self.cena.paragens);
            let estado_dele = self.cena.estado_dele;
            let (dobrado, anulada) = (self.cena.dobrado, self.cena.anulada);
            let atrasada = self.cena.meta_atrasada && d < 25.0;
            self.dar(n, d, s, tres[2].1.clone(), |pk| {
                let Packet::LapData(l) = pk else {
                    unreachable!()
                };
                let eu = &mut l.cars[0];
                (eu.result_status, eu.driver_status) = (estado_dele, 4);
                eu.pit_status = boxes.into();
                eu.num_pit_stops = paragens;
                eu.current_lap_invalid = anulada;
                if atrasada {
                    eu.lap_distance_m = LEN - 1.0;
                }
                eu.sector = u8::from(d > 1_300.0) + u8::from(d > 2_600.0);
                if let Some((x, _)) = outro {
                    l.cars[1] = l.cars[0];
                    l.cars[1].lap_distance_m = d + x;
                    if dobrado {
                        l.cars[1].current_lap_num = n.saturating_sub(2);
                    }
                }
            });
            if self.quadro % 10 == 1 && self.cena.estado {
                let (kg, bateria) = (self.cena.kg, self.cena.bateria);
                let mut o_16 = None;
                let b = car_status(self.cena.composto, n, 100.0, 1.0);
                self.dar(n, d, s, b, |pk| {
                    let Packet::CarStatus(c) = pk else {
                        unreachable!()
                    };
                    let eu = &mut c.cars[0];
                    eu.fuel_in_tank = kg.unwrap_or(eu.fuel_in_tank);
                    if let Some((mj, modo, overtake)) = bateria {
                        (eu.ers_store_energy, eu.ers_deploy_mode) = (mj * 1.0e6, modo);
                        eu.engine_power_mguk = 200_000.0;
                        let mut cars = [CarTelemetry2::default(); MAX_CARS];
                        (cars[0].regulations_2026, cars[0].overtake_available) = (true, overtake);
                        let header = c.header;
                        o_16 = Some(PacketCarTelemetry2 { header, cars });
                    }
                });
                if let Some(t) = o_16 {
                    self.entrega(n, d, &Packet::CarTelemetry2(Box::new(t)));
                }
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

    pub(super) fn volta(&mut self, n: u8, c: &Corners, muda: impl FnMut(f32, &mut Cena)) {
        self.troco(n, c, 0.0..LEN + 1.0, muda);
    }

    /// Dá as voltas `voltas` assim.
    pub(super) fn voltas(&mut self, voltas: std::ops::RangeInclusive<u8>, c: &Corners) {
        for n in voltas {
            self.volta(n, c, |_, _| ());
        }
    }

    /// As voltas em que se começou a dizer isto.
    pub(super) fn quando(&self, texto: &str) -> Vec<u8> {
        let ditas = self.falas.iter().filter(|f| f.2 == texto);
        ditas.map(|f| f.0).collect()
    }
}

/// Trava para a curva 1 65 m antes da volta boa.
pub(super) fn cedo() -> Corners {
    let mut c = TRACK;
    c[0].3 = 22.0;
    c
}

/// A volta em que começou a chover é quase toda a seco: não mede as da chuva. Uma volta inteira à
/// chuva já mede as seguintes, quando a pista deixar de mudar.
#[test]
fn a_lap_that_was_half_dry_does_not_measure_the_ones_in_the_rain() {
    let mut e = Ensaio::treino();
    e.voltas(1..=1, &TRACK);
    e.volta(2, &TRACK, |d, c| c.tempo = if d < 3_300.0 { 0 } else { 3 });
    assert_eq!(e.p.condition(), Condition::LightRain);
    e.voltas(3..=4, &cedo());
    assert_eq!(e.quando(MAIS_TARDE), [0u8; 0], "{:?}", e.falas);

    let mut e = Ensaio::treino();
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
    let mut e = Ensaio::treino();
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
        let mut e = Ensaio::treino();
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
        let mut e = Ensaio::treino();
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
        let mut e = Ensaio::treino();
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
        let mut e = Ensaio::treino();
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
    let mut e = Ensaio::treino();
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
    let mut e = Ensaio::treino();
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
        let mut e = Ensaio::treino();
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
    // O resto, em corrida, está em [`super::prioridades`].
    let e = corre(15);
    let curvas = e.falas.iter().filter(|f| f.2.contains("urva "));
    assert_eq!(curvas.count(), 0, "{:?}", e.falas);
}

/// O que mais também trava pior: travões estragados, um furo, e o que não se sabia da volta de
/// referência.
#[test]
fn brakes_a_puncture_and_an_unknown_reference_count_too() {
    let corre = |antes: fn(&mut Cena), depois: fn(&mut Cena)| {
        let mut e = Ensaio::treino();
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
    let mut e = Ensaio::treino();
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
        let mut e = Ensaio::treino();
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
    let mut e = Ensaio::treino();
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
    let mut e = Ensaio::treino();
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
        let mut e = Ensaio::treino();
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

/// Depois de "Poupa os pneus" não se pede o que os gasta, até haver outros. (Passar nas boxes sem parar,
/// numa corrida, não os troca: ver [`super::prioridades`].)
#[test]
fn after_saving_the_tyres_nothing_that_wears_them_is_asked() {
    let mut e = Ensaio::treino();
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
    e.volta(7, &TRACK, |d, c| {
        (c.boxes, c.paragens) = (d < 200.0, 1);
    });
    e.voltas(8..=8, &cedo());
    assert_eq!(e.quando(MAIS_TARDE), [8], "{:?}", e.falas);
}

/// O aviso de um carro lento precisa de saber a que velocidade se passa ali. Enquanto não há volta de
/// referência para o tempo de agora, serve outra volta da sessão: um carro normal à chuva não conta
/// como lento.
#[test]
fn a_slow_car_is_announced_while_the_weather_has_no_reference_yet() {
    const LENTO: &str = "Carro lento à frente.";
    // Trava-se muito antes e passa-se mais devagar.
    let chuva: Corners = [
        (700.0, 65.0, 2, 24.0),
        (1800.0, 115.0, 4, 24.0),
        (3000.0, 85.0, 3, 24.0),
    ];
    for comeca in [1, 2] {
        let mut e = Ensaio::corrida();
        for n in 1..=5 {
            let curvas = if n > comeca { chuva } else { TRACK };
            e.volta(n, &curvas, |d, c| {
                if n >= comeca && d > 1_000.0 {
                    c.tempo = 3;
                }
                // Primeiro um carro ao ritmo da chuva; na reta para a curva 3, um a arrastar-se.
                let lento = d > 2_100.0;
                let ha = if lento { 150.0 } else { 60.0 };
                c.outro = (d < 2_300.0).then_some((ha, 0.0));
                c.outro_ms = if lento { 15.0 } else { speed(&chuva, d + ha).0 };
            });
        }
        assert_eq!(e.p.condition(), Condition::LightRain);
        let avisos = e.falas.iter().filter(|f| f.2 == LENTO);
        let avisos: Vec<_> = avisos.map(|f| (f.0, f.1 > 2_100.0)).collect();
        // Na volta 1 ainda não há nenhuma volta com que comparar.
        let todas = [2, 3, 4, 5].map(|n| (n, true));
        assert_eq!(avisos, todas, "começa na {comeca}: {:?}", e.falas);
    }
}

/// À chuva, uma volta feita ainda com pneus de seco não mede as que se fazem depois com intermédios,
/// mesmo que tenha sido mais rápida: a primeira volta limpa com eles toma o lugar dela.
#[test]
fn a_rain_lap_on_dry_tyres_does_not_silence_the_laps_on_intermediates() {
    let mut devagar = TRACK;
    devagar[1].1 = 145.0; // com a pista mais molhada
    let mut perde = devagar;
    perde[0].1 = 70.0; // e perde na curva 1
    let mut e = Ensaio::treino();
    e.volta(1, &TRACK, |d, c| c.tempo = if d < 3_300.0 { 0 } else { 3 });
    e.voltas(2..=2, &TRACK);
    e.volta(3, &TRACK, |d, c| c.boxes = d > 3_800.0);
    let quem = |e: &Ensaio| e.p.coach.reference().map(|r| r.number);
    e.volta(4, &devagar, |d, c| {
        c.boxes = d < 200.0;
        c.composto = 7;
    });
    // Cada volta fecha com a seguinte a andar.
    let mut medem = Vec::new();
    for (n, curvas) in [(5, &devagar), (6, &perde), (7, &perde)] {
        e.voltas(n..=n, curvas);
        medem.push(quem(&e));
    }
    let curvas = e.falas.iter().filter(|f| f.2.starts_with("Curva 1: leva"));
    let curvas: Vec<u8> = curvas.map(|f| f.0).collect();
    assert_eq!(curvas, [6, 7], "{:?}", e.falas);
    // Não servem a volta de saída, nem uma pior com os mesmos pneus.
    assert_eq!(medem, [Some(2), Some(5), Some(5)]);
    // Para o site, a 5 não tem com que se comparar (é uma referência nova); a 6 mede-se com ela.
    let fechadas = e.p.take_closed_laps();
    let medida = |n: u8| {
        let c = fechadas.iter().find(|c| c.lap.number == n).expect("volta");
        c.corners[0].delta_ms
    };
    assert_eq!(medida(5), None);
    assert!(medida(6).is_some_and(|ms| ms > 200), "{:?}", medida(6));
}

/// Parou de chover há voltas, mas só agora se trocou para pneus de seco: a pista ainda está húmida, e
/// não se manda travar como a seco. Volta a poder dizer-se depois de umas voltas, ou de uma perto da
/// referência.
#[test]
fn the_first_laps_on_dry_tyres_after_the_rain_are_not_compared_with_a_dry_lap() {
    let mut humida = cedo();
    humida[1].1 = 120.0; // e passa a curva 2 mais devagar
    let corre = |antes: u8, primeira: &Corners| {
        let mut e = Ensaio::treino();
        e.voltas(1..=2, &TRACK);
        e.volta(3, &humida, |d, c| {
            c.tempo = if (500.0..3_700.0).contains(&d) { 3 } else { 2 };
            c.composto = antes;
        });
        e.voltas(4..=7, &humida);
        e.volta(8, &humida, |d, c| c.boxes = d > 3_800.0);
        e.volta(9, &humida, |d, c| {
            c.boxes = d < 200.0;
            c.composto = 16;
        });
        e.voltas(10..=10, primeira);
        e.voltas(11..=12, &humida);
        let ditas = e.quando(MAIS_TARDE);
        ditas.into_iter().filter(|n| *n > 8).collect::<Vec<_>>()
    };
    assert_eq!(corre(7, &humida), [12]);
    assert_eq!(corre(7, &TRACK), [11, 12], "a pista já está seca");
    // De pneus de seco para pneus de seco, nada muda.
    assert_eq!(corre(18, &humida), [10, 11]);
}

/// Colado a outro carro ainda se diz onde falta velocidade, sem ser preciso faltarem 10 km/h.
#[test]
fn a_corner_a_little_slow_behind_another_car_is_still_told() {
    let corre = |vmin: f32| {
        let mut e = Ensaio::novo(1); // treinos: diz-se também o que custa pouco
        e.voltas(1..=1, &TRACK);
        let mut c = cedo();
        c[0].1 = vmin;
        e.volta(2, &c, |_, cena| cena.outro = Some((12.0, 0.0)));
        assert_eq!(e.quando(MAIS_TARDE), [0u8; 0], "{:?}", e.falas);
        let c1 = e.falas.iter().filter(|f| f.2.starts_with("Curva 1: leva"));
        c1.count()
    };
    assert_eq!([corre(82.0), corre(84.0)], [1, 0]);
}
