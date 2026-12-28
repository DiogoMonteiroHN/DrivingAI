//! Onde o diretor de corrida, o observador e o árbitro se cruzam: o que acontece a cada tipo de
//! frase quando é cortada, num flashback, com o botão de falar carregado, nas boxes e com Safety
//! Car. Tudo **sintético**.
//!
//! | Frase | Cortada | Flashback | Botão carregado | Boxes | Safety Car |
//! |---|---|---|---|---|---|
//! | Carro ao lado, carro parado, amarelas | só pela que a substitui | fora; o que ainda for verdade avisa-se de novo | diz-se | não se fala de carros | diz-se |
//! | Vermelha, xadrez | só pela que a substitui | fica a de antes desse momento | diz-se | diz-se | diz-se |
//! | "Ainda lá está." e carro lento | não volta | fora | espera | não se diz | diz-se / não |
//! | Safety Car, bandeira verde | não se corta | fora; se ficou por ouvir, avisa-se de novo se ainda for verdade | diz-se | diz-se | diz-se |
//! | Penalização, aviso de limites | volta até caducar (20 s) | fica a de antes desse momento | espera | diz-se | diz-se |
//! | Chuva, asa partida | volta até caducar | fora; se ficou por ouvir, avisa-se de novo se ainda for verdade | espera | diz-se | diz-se |
//! | Bandeira azul, pista livre | volta se ainda for verdade | fora | espera | diz-se | a azul não |
//! | Pneus gastos, poupar combustível | volta uma vez | como a chuva | espera | diz-se | diz-se |
//! | Conselho de uma curva | volta uma vez, se ainda for a tempo | fora | espera | não se diz | não se diz, nem sobre essa volta |
//! | Parar nas boxes (o plano) | volta até caducar | fora | espera | não se diz | só enquanto ele estiver em pista |
//! | Distância | não volta | fora | espera | não se diz | não se diz |
//! | Poupar pneus, voltas de combustível, elogio | volta uma vez | fora | espera | os pneus não | diz-se, depois da calma; não se elogia essa volta |
//! | "Repete" pedido | volta até caducar | fora | espera | diz-se se ainda for verdade | diz-se se ainda for verdade |
//!
//! Uma bandeira ou Safety Car que se está a dizer quando chega o flashback acaba de se dizer, se é
//! de antes do momento para onde se voltou; até ao pacote das voltas, que diz qual é, não se começa
//! a dizer nada. Um "repete" sobre os carros ao lado responde com o que há agora. Com um carro ao
//! lado, os conselhos de curva ficam à espera; com um logo à frente, só o de travar mais tarde (ver
//! `justo`). Um pacote fora de ordem não é um flashback (ver `cenas`).

use super::radio::{com_safety_car, dura, vermelha};
use super::*;
use drivingai_engineer::speech::corrida::{BOX_NESTA_VOLTA, VER_PAINEL};
use drivingai_engineer::voice_request::NOT_UNDERSTOOD;

pub(super) const CINCO: &str = "Penalização de cinco segundos.";
const DEZ: &str = "Penalização de dez segundos.";
pub(super) const ESQUERDA: &str = "Carro do lado esquerdo.";
const NADA: (u8, u8, u8) = (0, 0, 0);

/// Longe, atrás.
pub(super) const LONGE: (f32, f32) = (-60.0, -2.0);
pub(super) const AO_LADO: (f32, f32) = (0.0, -2.0);
const MS: f32 = 30.0;

/// O que se começou a dizer.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Fala {
    /// Relógio do PC (ms).
    pub ms: u64,
    pub texto: String,
    /// Calou a que se estava a dizer (mesmo que a app já a desse por acabada).
    pub corta: bool,
}

/// O piloto a 30 m/s com outro carro por perto, a 60 Hz, com as durações das frases gravadas. O
/// relógio da sessão volta atrás com os flashbacks; o do PC, nunca.
pub(super) struct Luta {
    pub p: Pipeline,
    pub pc_ms: u64,
    pub quadro: u32,
    pub instante: u32,
    /// Avisos de limites, segundos e passagens por cumprir, como o jogo os mostra agora.
    pub conta: (u8, u8, u8),
    /// O outro carro: metros à frente e para a direita.
    pub outro: (f32, f32),
    pub safety_car: u8,
    /// Os pacotes da sessão são os de uma corrida, com esta janela de paragem (0: não há).
    pub corrida: bool,
    pub janela: (u8, u8),
    pub volta: u8,
    pub nas_boxes: bool,
    /// Velocidade do piloto e do outro carro (m/s).
    pub v: (f32, f32),
    /// O pacote das voltas da imagem anterior.
    pub voltas_antes: Option<Packet>,
    /// Dano da asa da frente (%).
    pub asa: u8,
    /// Mete pacotes a zeros e sem o id da sessão no meio dos outros.
    pub com_vazios: bool,
    /// Em cada imagem, o pacote do movimento chega antes do das voltas.
    pub movimento_antes: bool,
    pub falas: Vec<Fala>,
}

impl Luta {
    pub fn nova() -> Self {
        let mut p = Pipeline::new(LiveHub::new(), DriverPrefs::default(), 25);
        p.on_datagram(&session(0, 30), 0);
        p.set_talk_source(TalkSource::Wheel);
        Self {
            p,
            pc_ms: 0,
            quadro: 0,
            instante: 0,
            conta: NADA,
            outro: LONGE,
            safety_car: 0,
            corrida: false,
            janela: (0, 0),
            volta: 1,
            nas_boxes: false,
            v: (MS, MS),
            voltas_antes: None,
            asa: 0,
            com_vazios: false,
            movimento_antes: false,
            falas: Vec::new(),
        }
    }

    pub fn relogio(&self) -> f32 {
        self.instante as f32 / 60.0
    }

    pub fn dar(&mut self, p: &Packet) {
        for d in self.p.on_packet(p, self.pc_ms) {
            let interrompe = matches!(d, Decision::Interrupt(_));
            let (Decision::Say(m) | Decision::Interrupt(m)) = d;
            let duracao = Duration::from_millis(dura(&m.text));
            self.p.set_speech_duration(self.pc_ms, duracao);
            let ultima = self.falas.last();
            let corta = interrompe || ultima.is_some_and(|u| self.pc_ms < u.ms + dura(&u.texto));
            self.falas.push(Fala {
                ms: self.pc_ms,
                texto: m.text,
                corta,
            });
        }
    }

    pub fn passo(&mut self) {
        self.instante += 1;
        self.quadro += 1;
        self.pc_ms = u64::from(self.quadro) * 1_000 / 60;
        let s = self.relogio();
        let (Packet::Motion(mut m), Packet::LapData(mut l)) = (
            two_cars(self.outro.0, self.outro.1).0,
            com_contadores((self.volta, s * self.v.0, (s * 1e3) as u32), s, self.conta),
        ) else {
            unreachable!()
        };
        (m.cars[0].world_velocity[0], m.cars[1].world_velocity[0]) = self.v;
        for (k, c) in l.cars.iter_mut().take(2).enumerate() {
            (c.result_status, c.driver_status) = (2, 4);
            c.lap_distance_m = s * self.v.0 + if k == 1 { self.outro.0 } else { 0.0 };
        }
        l.cars[0].pit_status = self.nas_boxes.into();
        l.header.overall_frame_identifier = self.quadro;
        m.header.overall_frame_identifier = self.quadro;
        m.header.session_time = s;
        let (voltas, movimento) = (Packet::LapData(l), Packet::Motion(m));
        if self.movimento_antes {
            self.dar(&movimento);
            self.dar(&voltas);
        } else {
            self.dar(&voltas);
            self.dar(&movimento);
        }
        self.voltas_antes = Some(voltas);
        if self.quadro.is_multiple_of(6) {
            let mut d = parse(&car_damage(5.0)).unwrap();
            if let Packet::CarDamage(d) = &mut d {
                d.header.session_time = s;
                d.cars[0].front_left_wing_damage = self.asa;
            }
            self.dar(&d);
        }
        if self.quadro.is_multiple_of(30) {
            let sessao = if self.corrida {
                race_session(20, self.janela.0, self.janela.1)
            } else {
                session(0, 30)
            };
            let b = com_safety_car(sessao, self.safety_car);
            let Ok(Packet::Session(mut p)) = parse(&b) else {
                unreachable!()
            };
            p.header.session_time = s;
            self.dar(&Packet::Session(p));
        }
        if self.com_vazios && self.quadro % 7 < 2 {
            for b in [
                lap_data(0, 0.0, 0, 0),
                motion(0.0, 0.0),
                session(0, 0),
                car_damage(0.0),
                car_status_fuel(0, 0, 0.0, 0.0, 0.0),
                telemetry(0.0, 0.0, 0.0, 0, 0.0),
            ] {
                self.dar(&parse(&with_uid(b, 0)).unwrap());
            }
        }
    }

    pub fn ate(&mut self, s: f32) {
        while self.relogio() < s {
            self.passo();
        }
    }

    /// Anda até se começar a dizer isto (no máximo 10 s); devolve o segundo da sessão.
    pub fn ate_dizer(&mut self, texto: &str) -> f32 {
        let n = self.falas.len();
        for _ in 0..600 {
            self.passo();
            if self.falas[n..].iter().any(|f| f.texto == texto) {
                return self.relogio();
            }
        }
        panic!("não se disse {texto:?}: {:?}", self.falas);
    }

    /// Um evento do jogo, com o relógio da sessão.
    pub fn evento(&mut self, codigo: &[u8; 4]) {
        let mut b = header(3);
        b.extend(codigo);
        b.resize(45, 0);
        let Ok(Packet::Event(mut e)) = parse(&b) else {
            unreachable!()
        };
        e.header.session_time = self.relogio();
        self.dar(&Packet::Event(e));
    }

    /// Mais uma imagem, com o pacote das voltas da anterior a chegar depois do dela.
    pub fn trocados(&mut self) {
        let velho = self.voltas_antes.clone().expect("já andou");
        self.passo();
        self.dar(&velho);
    }

    /// O menu do flashback demora 2 s, com o jogo parado.
    pub fn flashback(&mut self, para_s: f32) {
        self.pausa(120);
        self.instante = (para_s * 60.0) as u32 - 1;
    }

    /// Tantas imagens sem o jogo enviar nada.
    pub fn pausa(&mut self, imagens: u32) {
        self.quadro += imagens;
        self.pc_ms = u64::from(self.quadro) * 1_000 / 60;
    }

    pub fn textos(&self) -> Vec<&str> {
        self.falas.iter().map(|f| f.texto.as_str()).collect()
    }

    /// Quantas vezes se começou a dizer isto, e quantas se ouviu até ao fim.
    pub fn vezes(&self, texto: &str) -> (usize, usize) {
        let comecou = self.falas.iter().filter(|f| f.texto == texto).count();
        let cortadas = self
            .falas
            .windows(2)
            .filter(|w| w[0].texto == texto && w[1].corta)
            .count();
        (comecou, comecou - cortadas)
    }
}

/// Uma penalização cortada por um carro ao lado, com um flashback logo a seguir: a que é de antes
/// desse momento ouve-se inteira, uma vez; a que ficou desfeita não se diz, e se se repetir a
/// asneira é outra.
#[test]
fn a_penalty_cut_by_a_car_alongside_survives_only_the_flashbacks_it_should() {
    let cortada = || {
        let mut b = Luta::nova();
        b.ate(60.0);
        b.conta = (0, 5, 0);
        let dada = b.ate_dizer(CINCO);
        b.ate(dada + 0.3);
        b.outro = AO_LADO;
        b.ate_dizer(ESQUERDA);
        assert!(b.falas.last().unwrap().corta, "{:?}", b.falas);
        assert_eq!(b.vezes(CINCO), (1, 0));
        b
    };
    // Sem flashback.
    let mut b = cortada();
    b.outro = LONGE;
    b.ate(80.0);
    assert_eq!(b.vezes(CINCO), (2, 1), "{:?}", b.falas);
    // Para depois da penalização: conta na mesma.
    let mut b = cortada();
    b.outro = LONGE;
    b.flashback(60.2);
    b.ate(80.0);
    assert_eq!(b.vezes(CINCO), (2, 1), "{:?}", b.falas);
    // Para antes: não aconteceu.
    let mut b = cortada();
    b.outro = LONGE;
    b.flashback(50.0);
    b.conta = NADA;
    b.ate(70.0);
    assert_eq!(b.vezes(CINCO), (1, 0), "{:?}", b.falas);
    // E outra vez a mesma asneira.
    b.conta = (0, 5, 0);
    b.ate(90.0);
    assert_eq!(b.vezes(CINCO), (2, 1), "{:?}", b.falas);
}

/// Na transcrição e nas contas do uso, a que foi cortada (mesmo com um flashback pelo meio, que
/// apaga da transcrição o que se disse depois dele) conta uma vez.
#[test]
fn a_penalty_cut_and_said_again_after_a_flashback_counts_once() {
    let mut b = Luta::nova();
    b.ate(60.0);
    b.conta = (0, 5, 0);
    let dada = b.ate_dizer(CINCO);
    b.ate(dada + 0.3);
    b.outro = AO_LADO;
    b.ate_dizer(ESQUERDA);
    b.outro = LONGE;
    b.flashback(60.02);
    b.ate(80.0);
    assert_eq!(b.vezes(CINCO), (2, 1), "{:?}", b.falas);
    assert_eq!(b.p.usage().said_count(Topic::TrackLimits), 1);
    let na_transcricao = b.p.transcript().iter().filter(|t| **t == CINCO).count();
    assert_eq!(na_transcricao, 1);
}

/// O flashback chega com a penalização a ser dita. A que conta continua a sair (se um carro a
/// cortar, volta); a desfeita não volta.
#[test]
fn a_flashback_while_the_penalty_is_being_said() {
    for (para_s, conta, vezes) in [(60.1, (0, 5, 0), (2, 1)), (50.0, NADA, (1, 0))] {
        let mut b = Luta::nova();
        b.ate(60.0);
        b.conta = (0, 5, 0);
        let dada = b.ate_dizer(CINCO);
        b.ate(dada + 0.2);
        // O menu do flashback é curto e a frase ainda vai a meio.
        b.quadro += 10;
        b.instante = (para_s * 60.0) as u32 - 1;
        b.conta = conta;
        b.outro = AO_LADO;
        b.ate_dizer(ESQUERDA);
        assert!(b.falas.last().unwrap().corta, "{para_s}");
        b.outro = LONGE;
        b.ate(80.0);
        assert_eq!(b.vezes(CINCO).0, vezes.0, "{para_s}: {:?}", b.falas);
    }
}

/// Um carro ao lado durante "Penalização de dez segundos.": o aviso sai logo, e a penalização
/// ouve-se depois, do princípio. Mesmo que a luta a corte duas vezes.
#[test]
fn a_car_alongside_never_waits_for_a_penalty_and_never_loses_it() {
    let mut b = Luta::nova();
    b.ate(60.0);
    b.conta = (0, 10, 0);
    let mut cortes = 0;
    let mut t = b.ate_dizer(DEZ);
    while cortes < 2 {
        b.ate(t + 0.4);
        // Um carro novo: 4 s longe chegam para não ser o mesmo a entrar e a sair.
        b.outro = AO_LADO;
        let aviso = b.ate_dizer(ESQUERDA);
        assert!(aviso - (t + 0.4) < 0.4, "atrasado: {aviso} {:?}", b.falas);
        assert!(b.falas.last().unwrap().corta, "{:?}", b.falas);
        cortes += 1;
        b.outro = LONGE;
        t = b.ate_dizer(DEZ);
    }
    b.ate(100.0);
    assert_eq!(b.vezes(DEZ), (3, 1), "{:?}", b.falas);
}

/// O piloto pediu "repete" e a frase está à espera quando há um flashback: não se repete o que
/// ficou desfeito.
#[test]
fn a_repeat_waiting_for_its_turn_does_not_survive_a_flashback() {
    let mut b = Luta::nova();
    b.ate(60.0);
    b.conta = (0, 5, 0);
    b.ate_dizer(CINCO);
    b.ate(63.0);
    let toque = |b: &mut Luta| {
        b.p.on_wheel_button(true, b.pc_ms);
        b.passo();
        b.p.on_wheel_button(false, b.pc_ms);
    };
    // Sem flashback, repete-se.
    toque(&mut b);
    b.ate(68.0);
    assert_eq!(b.vezes(CINCO), (2, 2), "{:?}", b.falas);
    // Com a voz ocupada fica à espera, e o flashback desfaz a penalização.
    toque(&mut b);
    b.p.set_conversation_duration(b.pc_ms, Duration::from_secs(3));
    b.ate(69.0);
    b.flashback(50.0);
    b.conta = NADA;
    b.ate(80.0);
    assert_eq!(b.vezes(CINCO).0, 2, "{:?}", b.falas);
}

/// Pacotes a zeros e sem o id da sessão no meio de uma luta: ouve-se o mesmo que sem eles, à
/// mesma hora, e nenhuma volta se desfaz.
#[test]
fn packets_without_a_session_change_nothing_in_the_middle_of_a_fight() {
    let corre = |com_vazios: bool| {
        let mut b = Luta::nova();
        b.com_vazios = com_vazios;
        b.asa = 40;
        b.ate(20.0);
        b.outro = AO_LADO;
        b.ate(21.0);
        // Uma penalização e uma bandeira à espera, com o carro ao lado.
        b.conta = (1, 5, 0);
        b.dar(&parse(&vermelha()).unwrap());
        b.ate(45.0);
        b.outro = LONGE;
        b.ate(60.0);
        let volta = b.p.tracker.current_lap();
        let amostras = b.p.tracker.current_samples().len();
        (b.falas, volta, amostras)
    };
    let (falas, volta, amostras) = corre(false);
    let textos: Vec<&str> = falas.iter().map(|f| f.texto.as_str()).collect();
    for t in [ESQUERDA, CINCO, "Ainda lá está.", "Livre."] {
        assert!(textos.contains(&t), "{t}: {textos:?}");
    }
    assert_eq!(corre(true), (falas, volta, amostras));
}

/// Se o jogo nunca der o id, os pacotes leem-se como sempre.
#[test]
fn a_whole_session_without_an_id_still_has_a_voice() {
    let mut p = Pipeline::new(LiveHub::new(), DriverPrefs::default(), 25);
    p.on_datagram(&with_uid(session(0, 30), 0), 0);
    let mut ditas = Vec::new();
    for n in 0..120u64 {
        let (Packet::Motion(mut m), Packet::LapData(mut l)) = two_cars(0.0, -2.0) else {
            unreachable!()
        };
        (m.header.session_uid, l.header.session_uid) = (0, 0);
        for pk in [Packet::LapData(l), Packet::Motion(m)] {
            ditas.extend(diz(&mut p, &pk, n * 1_000 / 60));
        }
    }
    assert_eq!(ditas, [ESQUERDA]);
}

/// O Safety Car saiu, mas o aviso ainda esperava por outra bandeira quando houve um flashback. Se
/// continua em pista, avisa-se; se ainda não tinha saído, não se fala dele (nem de "Bandeira
/// verde.").
#[test]
fn a_safety_car_call_lost_in_a_flashback_is_made_again_if_it_is_still_out() {
    for (para_s, estado, vezes) in [(30.6, 1, 1), (20.0, 0, 0)] {
        let mut b = Luta::nova();
        b.ate(30.0);
        b.safety_car = 1;
        b.dar(&parse(&vermelha()).unwrap());
        b.ate(30.8);
        assert_eq!(b.textos(), ["Bandeira vermelha, volta às boxes."]);
        b.quadro += 10;
        b.instante = (para_s * 60.0) as u32 - 1;
        b.safety_car = estado;
        b.ate(para_s + 6.0);
        assert_eq!(b.vezes("Safety Car.").0, vezes, "{:?}", b.falas);
        assert_eq!(b.vezes("Bandeira verde.").0, 0, "{:?}", b.falas);
    }
}

/// O mesmo com a asa partida.
#[test]
fn a_broken_wing_call_lost_in_a_flashback_is_made_again_if_it_is_still_broken() {
    use drivingai_engineer::car_health::FRONT_WING;
    for (para_s, asa, vezes) in [(30.6, 40, 1), (20.0, 0, 0)] {
        let mut b = Luta::nova();
        b.ate(29.0);
        b.p.set_conversation_duration(b.pc_ms, Duration::from_secs(5));
        b.ate(30.0);
        b.asa = 40;
        b.ate(31.0);
        b.flashback(para_s);
        b.asa = asa;
        b.ate(para_s + 10.0);
        assert_eq!(b.vezes(FRONT_WING).0, vezes, "{asa}: {:?}", b.falas);
    }
}

/// Com o botão de falar carregado só passa o perigo; a penalização espera que o piloto acabe,
/// também com um flashback pelo meio.
#[test]
fn with_the_talk_button_down_only_danger_gets_through() {
    for flashback in [false, true] {
        let mut b = Luta::nova();
        b.ate(60.0);
        b.p.on_wheel_button(true, b.pc_ms);
        b.ate(61.0);
        b.conta = (0, 5, 0);
        b.ate(62.0);
        b.outro = AO_LADO;
        b.ate_dizer(ESQUERDA);
        b.outro = LONGE;
        if flashback {
            b.flashback(61.5);
        }
        b.ate(66.0);
        assert_eq!(b.vezes(CINCO).0, 0, "{:?}", b.falas);
        b.p.on_wheel_button(false, b.pc_ms);
        b.ate(80.0);
        assert_eq!(b.vezes(CINCO), (1, 1), "{:?}", b.falas);
    }
}

/// O piloto carrega no botão com um aviso a meio: não o ouviu todo, e em corrida volta a dizer-se do princípio
/// quando ele acaba. O que pode esperar conta como ouvido; e fora de corrida é como sempre.
#[test]
fn a_warning_cut_by_the_talk_button_is_said_again_after_it() {
    let com = |corrida: bool, aviso: bool| {
        let mut b = Luta::nova();
        b.corrida = corrida;
        b.ate(60.0);
        let texto = if aviso {
            b.conta = (0, 5, 0);
            CINCO
        } else {
            let texto = "Poupa os pneus, saídas suaves.";
            let m = Message::new("x", Topic::Tyres, Priority::Normal, texto, b.pc_ms, 30_000);
            b.p.arbiter.push(m, &DriverPrefs::default());
            texto
        };
        let s = b.ate_dizer(texto);
        b.p.on_wheel_button(true, b.pc_ms);
        b.ate(s + 3.0);
        assert_eq!(b.vezes(texto).0, 1, "com o botão carregado: {:?}", b.falas);
        b.p.on_wheel_button(false, b.pc_ms);
        b.ate(s + 20.0);
        b.vezes(texto).0
    };
    assert_eq!((com(true, true), com(true, false)), (2, 1));
    assert_eq!((com(false, true), com(false, false)), (1, 1));
}

/// Carrega no botão a meio de uma frase: a voz cala-se nesse instante, antes de se saber se é um toque. O
/// microfone já está a ouvir, e pelas colunas a voz do engenheiro parecia a dele.
#[test]
fn the_voice_stops_the_moment_the_button_is_pressed() {
    const SC: &str = "Safety Car: boa altura para parar.";
    let calou = |b: &mut Luta| {
        b.p.on_wheel_button(true, b.pc_ms);
        b.p.take_hush()
    };
    let a_dizer_sc = || {
        let mut b = com_janela();
        b.safety_car = 1;
        let s = b.ate_dizer(SC);
        (b, s)
    };
    // Um toque a meio de um aviso: passado o intervalo de sempre diz-se do princípio, e uma vez só.
    let (mut b, s) = a_dizer_sc();
    b.ate(s + 0.5);
    assert!(calou(&mut b));
    assert!(!b.p.take_hush(), "diz-se uma vez");
    b.ate(s + 0.6);
    b.p.on_wheel_button(false, b.pc_ms);
    let outra = b.ate_dizer(SC) - s;
    assert!(outra < 3.5, "{outra}");
    b.ate(s + 30.0);
    assert_eq!(b.vezes(SC).0, 2, "{:?}", b.falas);
    // A meio de um conselho: diz-se logo, sem esperar pelo tempo que faltava ao que se calou.
    let mut b = com_janela();
    let texto = "Poupa os pneus, saídas suaves.";
    let m = Message::new("x", Topic::Tyres, Priority::Normal, texto, b.pc_ms, 30_000);
    b.p.arbiter.push(m, &DriverPrefs::default());
    let s = b.ate_dizer(texto);
    b.ate(s + 0.5);
    assert!(calou(&mut b));
    b.ate(s + 0.6);
    b.p.on_wheel_button(false, b.pc_ms);
    let outra = b.ate_dizer(texto) - s;
    assert!(outra < 1.0, "{outra}");
    b.ate(s + 30.0);
    assert_eq!(b.vezes(texto).0, 2, "{:?}", b.falas);
    // Faltava-lhe só o fim: não o ouviu, e volta a dizer-se.
    let (mut b, s) = a_dizer_sc();
    b.ate(s + dura(SC) as f32 / 1e3 - 0.1);
    assert!(calou(&mut b));
    b.ate(s + 5.0);
    b.p.on_wheel_button(false, b.pc_ms);
    b.p.on_driver_not_heard(b.pc_ms);
    b.ate(s + 30.0);
    assert_eq!(b.vezes(SC).0, 2, "{:?}", b.falas);
    // O mesmo se só se soube dele ao largar o botão.
    let (mut b, s) = a_dizer_sc();
    b.ate(s + 0.5);
    assert!(calou(&mut b));
    b.p.on_wheel_button(false, b.pc_ms + 900);
    b.p.on_driver_not_heard(b.pc_ms);
    b.ate(s + 30.0);
    assert_eq!(b.vezes(SC).0, 2, "{:?}", b.falas);
    // Calado não há nada para calar, e um aviso de perigo diz-se até ao fim.
    let mut b = com_janela();
    assert!(!calou(&mut b));
    let mut b = com_janela();
    b.outro = AO_LADO;
    b.ate_dizer(ESQUERDA);
    assert!(!calou(&mut b) && b.p.saying_critical());
}

/// Uma corrida com janela de paragem, já a andar.
fn com_janela() -> Luta {
    let mut b = Luta::nova();
    (b.corrida, b.janela, b.volta) = (true, (4, 8), 2);
    b.dar(&parse(&lights(b"LGOT")).unwrap());
    b.ate(60.0);
    b
}

/// O piloto fala um segundo por cima da frase que se está a dizer, e só `espera` segundos depois se sabe o que
/// disse. Devolve o que se vai ouvir.
fn corta_e_diz(b: &mut Luta, espera: f32, diz: &str) -> Option<String> {
    let s = b.relogio();
    b.ate(s + 0.8);
    b.p.on_wheel_button(true, b.pc_ms);
    b.ate(s + 1.8);
    b.p.on_wheel_button(false, b.pc_ms);
    b.ate(s + 1.8 + espera);
    b.p.on_driver_said(diz, b.pc_ms)
}

/// Quanto pode demorar o reconhecimento (s).
const ESPERAS: [f32; 2] = [0.3, 3.0];

/// Ouviu que é boa altura para parar, e respondeu por cima: o aviso não se diz outra vez, nem antes de se
/// perceber o que ele disse, nem depois; a seguir vem a resposta. (O mesmo com a chuva e com a última volta da
/// janela.)
#[test]
fn what_he_answered_about_the_stop_is_not_said_again() {
    const SC: &str = "Safety Car: boa altura para parar.";
    const CHUVA: &str = "Está a chover: paramos para intermédios.";
    const ULTIMA: &str = "Última volta da janela: para nesta volta.";
    for (chave, texto) in [
        (crate::PLANO_SC, SC),
        (crate::PLANO_CHUVA, CHUVA),
        (crate::PLANO_ULTIMA, ULTIMA),
    ] {
        for diz in ["Box.", "Fico em pista.", "Mais uma volta."] {
            for espera in ESPERAS {
                let mut b = com_janela();
                match chave {
                    crate::PLANO_SC => b.safety_car = 1,
                    // É esta.
                    crate::PLANO_ULTIMA => b.janela = (1, 2),
                    _ => {
                        let (tema, alta) = (Topic::Tyres, Priority::High);
                        let ttl = crate::PLAN_TTL_MS;
                        let m = Message::new(chave, tema, alta, texto, b.pc_ms, ttl);
                        b.p.arbiter.push(m, &DriverPrefs::default());
                    }
                }
                let s = b.ate_dizer(texto);
                let r = corta_e_diz(&mut b, espera, diz).unwrap();
                b.ate(s + 25.0);
                assert_eq!(b.vezes(texto).0, 1, "{diz} {espera}: {:?}", b.falas);
                let i = b.falas.iter().position(|f| f.texto == texto).unwrap();
                assert_eq!(b.falas[i + 1].texto, r, "{diz} {espera}: {:?}", b.falas);
            }
        }
    }
}

/// O mesmo com o lembrete da paragem que ele pediu: corta-o para dizer que afinal fica, ou para confirmar.
#[test]
fn the_reminder_he_answers_is_not_said_again() {
    for diz in ["Afinal não, fico em pista.", "Box."] {
        for espera in ESPERAS {
            let mut b = com_janela();
            b.p.on_driver_said("Box.", b.pc_ms);
            b.ate(75.0);
            let s = b.ate_dizer(BOX_NESTA_VOLTA);
            corta_e_diz(&mut b, espera, diz).unwrap();
            b.ate(s + 30.0);
            let vezes = b.vezes(BOX_NESTA_VOLTA).0;
            assert_eq!(vezes, 1, "{diz} {espera}: {:?}", b.falas);
        }
    }
}

/// O que começou enquanto ele falava ainda não o ouviu: "box" não o cala, se lhe diz o que ele não sabe.
#[test]
fn what_he_has_not_heard_about_the_stop_is_still_said() {
    const SC: &str = "Safety Car: boa altura para parar.";
    const CHUVA: &str = "Está a chover: paramos para intermédios.";
    for (chave, texto, diz, vezes) in [
        // Pediu a paragem sem saber para que pneus.
        (crate::PLANO_CHUVA, CHUVA, "Box.", 1),
        (crate::PLANO_CHUVA, CHUVA, "Mais uma volta.", 1),
        // Fica, sem saber que há um Safety Car.
        (crate::PLANO_SC, SC, "Mais uma volta.", 1),
        (crate::PLANO_SC, SC, "Fico em pista.", 1),
        // Já vai parar.
        (crate::PLANO_SC, SC, "Box.", 0),
    ] {
        let mut b = com_janela();
        let s = b.relogio();
        b.p.on_wheel_button(true, b.pc_ms);
        b.ate(s + 0.7);
        if chave == crate::PLANO_SC {
            b.safety_car = 1;
        } else {
            let ttl = crate::PLAN_TTL_MS;
            let m = Message::new(chave, Topic::Tyres, Priority::High, texto, b.pc_ms, ttl);
            b.p.arbiter.push(m, &DriverPrefs::default());
        }
        b.ate(s + 1.8);
        b.p.on_wheel_button(false, b.pc_ms);
        b.ate(s + 2.3);
        assert!(b.p.arbiter.waiting(chave), "{diz} {texto}");
        b.p.on_driver_said(diz, b.pc_ms).unwrap();
        b.ate(s + 40.0);
        assert_eq!(b.vezes(texto).0, vezes, "{diz} {texto}: {:?}", b.falas);
    }
}

/// Falou de outra coisa, ou não se percebeu nada: o aviso cortado volta, ao fim de pouco tempo e uma vez.
#[test]
fn a_cut_warning_still_comes_back_when_he_said_something_else() {
    const SC: &str = "Safety Car: boa altura para parar.";
    let volta = |fala: &dyn Fn(&mut Luta)| {
        let mut b = com_janela();
        b.safety_car = 1;
        let s = b.ate_dizer(SC);
        b.ate(s + 0.8);
        b.p.on_wheel_button(true, b.pc_ms);
        b.ate(s + 1.8);
        b.p.on_wheel_button(false, b.pc_ms);
        b.ate(s + 2.3);
        fala(&mut b);
        let outra = b.ate_dizer(SC) - (s + 1.8);
        b.ate(s + 40.0);
        assert_eq!(b.vezes(SC).0, 2, "{:?}", b.falas);
        outra
    };
    let pergunta = volta(&|b| {
        b.p.on_driver_said("Em que volta estamos?", b.pc_ms);
    });
    let nada = volta(&|b| {
        b.p.on_driver_not_heard(b.pc_ms);
    });
    let sem_ouvinte = volta(&|b| {
        // Com e sem a frase do painel: o que ele cortou volta logo na mesma.
        b.p.on_driver_with_no_listener(true, b.pc_ms);
        assert_eq!(b.p.ultima_resposta(), None);
    });
    let sem_saber = volta(&|_| ());
    assert!(pergunta < 3.0 && nada < 3.0, "{pergunta} {nada}");
    assert!(sem_ouvinte < 3.0, "{sem_ouvinte}");
    assert!((3.9..4.5).contains(&sem_saber), "{sem_saber}");
    // Quer parar noutra volta: o que ainda não ouviu diz-se.
    let mut b = com_janela();
    b.p.set_conversation_duration(b.pc_ms, Duration::from_secs(5));
    b.safety_car = 1;
    b.ate(62.0);
    assert!(b.p.arbiter.waiting(crate::PLANO_SC));
    b.p.on_driver_said("Vou parar na volta doze.", b.pc_ms);
    assert!(b.p.arbiter.waiting(crate::PLANO_SC));
}

/// Cortou a frase e pediu "repete": ouve-a mais uma vez, e não duas. Depois de ela ter voltado, "repete" é outra
/// vez.
#[test]
fn repeat_after_a_cut_is_heard_once() {
    for espera in ESPERAS {
        let mut b = Luta::nova();
        b.corrida = true;
        b.ate(60.0);
        b.conta = (0, 5, 0);
        let s = b.ate_dizer(CINCO);
        assert_eq!(corta_e_diz(&mut b, espera, "Repete."), None);
        b.ate(s + 20.0);
        assert_eq!(b.vezes(CINCO).0, 2, "{espera}: {:?}", b.falas);
        // Já se ouviu inteira.
        assert_eq!(b.p.on_driver_said("Repete.", b.pc_ms), None);
        b.ate(s + 40.0);
        assert_eq!(b.vezes(CINCO).0, 3, "{espera}: {:?}", b.falas);
    }
    // O aviso já tinha esperado muito pela vez: não se perde por isso.
    let mut b = Luta::nova();
    b.corrida = true;
    b.ate(60.0);
    b.p.set_conversation_duration(b.pc_ms, Duration::from_secs(15));
    b.conta = (0, 5, 0);
    b.ate(73.0);
    let s = b.ate_dizer(CINCO);
    assert_eq!(corta_e_diz(&mut b, 0.5, "Repete."), None);
    b.ate(s + 20.0);
    assert_eq!(b.vezes(CINCO).0, 2, "{:?}", b.falas);
    // Também com um toque no botão.
    let mut b = Luta::nova();
    b.corrida = true;
    b.ate(60.0);
    b.conta = (0, 5, 0);
    let s = b.ate_dizer(CINCO);
    b.ate(s + 0.8);
    b.p.on_wheel_button(true, b.pc_ms);
    b.ate(s + 1.8);
    b.p.on_wheel_button(false, b.pc_ms);
    b.ate(s + 2.0);
    b.p.on_wheel_button(true, b.pc_ms);
    b.ate(s + 2.1);
    b.p.on_wheel_button(false, b.pc_ms);
    b.ate(s + 20.0);
    assert_eq!(b.vezes(CINCO).0, 2, "{:?}", b.falas);
}

/// Carregou no botão a meio de um aviso, a voz calou-se, e o volante desligou-se (ou ele mudou o botão nas
/// definições) antes de se saber se era um toque: o aviso volta a dizer-se, e uma vez só.
#[test]
fn a_hushed_warning_is_not_lost_with_the_button() {
    for some in [
        (|p| p.set_talk_source(TalkSource::UdpAction)) as fn(&mut Pipeline),
        |p| assert!(p.set_talk_action(3)),
    ] {
        let mut b = Luta::nova();
        b.corrida = true;
        b.ate(60.0);
        b.conta = (0, 5, 0);
        let s = b.ate_dizer(CINCO);
        b.ate(s + 0.5);
        b.p.on_wheel_button(true, b.pc_ms);
        assert!(b.p.take_hush());
        b.ate(s + 0.6);
        some(&mut b.p);
        let outra = b.ate_dizer(CINCO) - s;
        assert!(outra < 3.5, "{outra}");
        b.ate(s + 30.0);
        assert_eq!(b.vezes(CINCO).0, 2, "{:?}", b.falas);
    }
    // Numa sessão nova não sobra nada para calar.
    let mut b = com_janela();
    b.safety_car = 1;
    b.ate_dizer("Safety Car: boa altura para parar.");
    b.p.on_wheel_button(true, b.pc_ms);
    b.p.new_session();
    assert!(!b.p.take_hush() && !b.p.calada);
}

/// As duas maneiras de não se perceber: não veio fala, ou veio e não diz nada que se conheça.
const NAO_PERCEBE: [fn(&mut Luta); 2] = [
    |b| {
        b.p.on_driver_not_heard(b.pc_ms);
    },
    |b| {
        b.p.on_driver_said("blá blá blá", b.pc_ms);
    },
];

/// "Não percebi, podes repetir?" não diz nada da corrida: um aviso do diretor de corrida sai por cima dela, ou
/// logo a seguir, como se ela não se tivesse dito. Ela diz-se depois: ele tem de saber que não foi ouvido.
#[test]
fn asking_him_to_repeat_never_delays_a_warning() {
    for falha in NAO_PERCEBE {
        for depois in [0.1, 1.1, 2.1, 3.5] {
            let mut b = Luta::nova();
            b.corrida = true;
            b.ate(60.0);
            falha(&mut b);
            b.ate(60.0 + depois);
            assert_eq!(b.vezes(NOT_UNDERSTOOD).0, 1, "{:?}", b.falas);
            b.conta = (0, 5, 0);
            let espera = b.ate_dizer(CINCO) - (60.0 + depois);
            assert!(espera < 0.1, "{depois}: {espera} {:?}", b.falas);
            b.ate(80.0);
            assert_eq!(b.vezes(NOT_UNDERSTOOD).1, 1, "{depois}: {:?}", b.falas);
            assert_eq!(b.vezes(CINCO), (1, 1), "{depois}: {:?}", b.falas);
        }
    }
}

/// Fala sem haver quem o ouça (o modelo ainda a descarregar), e o ecrã diz porquê: ouve "Tens os detalhes no
/// painel.", uma vez por sessão, e nunca "podes repetir?". Também fora da corrida.
#[test]
fn without_a_listener_he_is_sent_to_the_screen_once_a_session() {
    for corrida in [true, false] {
        let mut b = Luta::nova();
        b.corrida = corrida;
        b.p.set_listener(false);
        b.ate(60.0);
        // Carrega no botão e fala; ninguém o ouve, e o ecrã não diz o contrário.
        b.p.on_wheel_button(true, b.pc_ms);
        b.ate(61.0);
        assert!(b.p.ptt.talking() && !b.p.snapshot().listening);
        b.p.on_wheel_button(false, b.pc_ms);
        b.ate(61.1);
        assert!(b.p.on_driver_with_no_listener(true, b.pc_ms));
        // Insiste antes de a ouvir: não fica lá duas vezes.
        assert!(!b.p.on_driver_with_no_listener(true, b.pc_ms));
        b.ate(80.0);
        assert_eq!(b.vezes(VER_PAINEL).0, 1, "{corrida}: {:?}", b.falas);
        // Já sabe: não se repete a cada vez que ele fala.
        assert!(!b.p.on_driver_with_no_listener(true, b.pc_ms));
        b.ate(100.0);
        assert_eq!(b.vezes(VER_PAINEL).0, 1, "{corrida}: {:?}", b.falas);
        assert_eq!(b.vezes(NOT_UNDERSTOOD).0, 0, "{:?}", b.falas);
        // Outra sessão: diz-se outra vez.
        b.p.on_datagram(&with_uid(session(0, 30), 77), b.pc_ms);
        assert!(b.p.on_driver_with_no_listener(true, b.pc_ms));
    }
}

/// Só conta a que ele ouviu até ao fim. Insiste no botão mal ela começa (ou dá um toque) e a voz cala-se: diz-se
/// outra vez quando ele voltar a falar. Senão ouvia "Tens os…" e mais nada até ao fim da corrida.
#[test]
fn being_sent_to_the_screen_only_counts_if_he_heard_it_to_the_end() {
    for corrida in [true, false] {
        for larga in [0.1, 1.2] {
            let mut b = Luta::nova();
            b.corrida = corrida;
            b.ate(60.0);
            assert!(b.p.on_driver_with_no_listener(true, b.pc_ms));
            let s = b.ate_dizer(VER_PAINEL);
            b.ate(s + 0.3);
            b.p.on_wheel_button(true, b.pc_ms);
            assert!(b.p.take_hush());
            b.ate(s + 0.3 + larga);
            b.p.on_wheel_button(false, b.pc_ms);
            b.ate(s + 3.0);
            let caso = format!("{corrida} {larga}");
            assert_eq!(b.vezes(VER_PAINEL).0, 1, "{caso}: {:?}", b.falas);
            assert!(b.p.on_driver_with_no_listener(true, b.pc_ms), "{caso}");
            let s = b.ate_dizer(VER_PAINEL);
            // A meio dela não vai outra para a fila. Ouvida inteira, não se diz mais.
            assert!(!b.p.on_driver_with_no_listener(true, b.pc_ms), "{caso}");
            for mais in [6.0, 20.0, 40.0] {
                b.ate(s + mais);
                assert!(!b.p.on_driver_with_no_listener(true, b.pc_ms), "{caso}");
            }
            b.ate(s + 60.0);
            assert_eq!(b.vezes(VER_PAINEL).0, 2, "{caso}: {:?}", b.falas);
        }
    }
    // Acabou de se dizer com o jogo em pausa, e só depois é que ele carregou no botão: ouviu-a.
    let mut b = Luta::nova();
    b.ate(60.0);
    b.p.on_driver_with_no_listener(true, b.pc_ms);
    b.ate_dizer(VER_PAINEL);
    b.pausa(300);
    b.p.on_wheel_button(true, b.pc_ms);
    assert!(!b.p.take_hush());
    b.pausa(60);
    b.p.on_wheel_button(false, b.pc_ms);
    assert!(!b.p.on_driver_with_no_listener(true, b.pc_ms));
}

/// A frase e o porquê no ecrã vão juntos, ou não vai nenhum. Passando a haver quem o ouça antes de ela sair, já
/// não se diz: o ecrã deixou de ter o porquê.
#[test]
fn he_is_never_sent_to_a_screen_that_says_nothing() {
    let mut b = Luta::nova();
    b.corrida = true;
    b.p.set_listener(false);
    b.ate(60.0);
    assert!(!b.p.on_driver_with_no_listener(false, b.pc_ms));
    b.ate(80.0);
    assert_eq!(b.vezes(VER_PAINEL).0, 0, "{:?}", b.falas);
    // Com o engenheiro a falar, a frase espera, e entretanto a descarga acaba.
    b.p.set_conversation_duration(b.pc_ms, Duration::from_secs(5));
    assert!(b.p.on_driver_with_no_listener(true, b.pc_ms));
    b.ate(82.0);
    b.p.set_listener(true);
    b.ate(100.0);
    assert_eq!(b.vezes(VER_PAINEL).0, 0, "{:?}", b.falas);
    b.p.on_wheel_button(true, b.pc_ms);
    b.ate(101.0);
    assert!(b.p.snapshot().listening);
}

/// "Tens os detalhes no painel." não diz nada da corrida: um aviso do diretor de corrida sai por cima dela, ou
/// logo a seguir. Ela diz-se depois.
#[test]
fn sending_him_to_the_screen_never_delays_a_warning() {
    for depois in [0.1, 0.6, 1.1, 2.1] {
        let mut b = Luta::nova();
        b.corrida = true;
        b.ate(60.0);
        b.p.on_driver_with_no_listener(true, b.pc_ms);
        b.ate(60.0 + depois);
        assert_eq!(b.vezes(VER_PAINEL).0, 1, "{:?}", b.falas);
        b.conta = (0, 5, 0);
        let espera = b.ate_dizer(CINCO) - (60.0 + depois);
        assert!(espera < 0.1, "{depois}: {espera} {:?}", b.falas);
        b.ate(80.0);
        assert_eq!(b.vezes(CINCO), (1, 1), "{depois}: {:?}", b.falas);
        assert_eq!(b.vezes(VER_PAINEL).1, 1, "{depois}: {:?}", b.falas);
    }
}

/// Um toque no botão depois dela repete o aviso de antes, e não "Tens os detalhes no painel."; só com ela, não há
/// nada para repetir.
#[test]
fn repeat_after_being_sent_to_the_screen_is_the_warning_before_it() {
    let toque = |b: &mut Luta| {
        let s = b.relogio();
        b.p.on_wheel_button(true, b.pc_ms);
        b.ate(s + 0.1);
        b.p.on_wheel_button(false, b.pc_ms);
        b.ate(s + 15.0);
    };
    let mut b = Luta::nova();
    b.corrida = true;
    b.ate(60.0);
    b.p.on_driver_with_no_listener(true, b.pc_ms);
    b.ate(68.0);
    toque(&mut b);
    assert_eq!(b.vezes(VER_PAINEL).0, 1, "{:?}", b.falas);
    let mut b = Luta::nova();
    b.corrida = true;
    b.ate(60.0);
    b.conta = (0, 5, 0);
    let s = b.ate_dizer(CINCO);
    b.ate(s + 6.0);
    b.p.on_driver_with_no_listener(true, b.pc_ms);
    b.ate(s + 14.0);
    toque(&mut b);
    let ouviu = (b.vezes(CINCO).0, b.vezes(VER_PAINEL).0);
    assert_eq!(ouviu, (2, 1), "{:?}", b.falas);
}

/// Ouviu "Não percebi, podes repetir?" e disse "repete" (ou deu um toque): quer o aviso de antes, e não essa.
#[test]
fn repeat_after_not_being_understood_is_the_warning_before_it() {
    for falha in NAO_PERCEBE {
        for toque in [false, true] {
            let mut b = Luta::nova();
            b.corrida = true;
            b.ate(60.0);
            b.conta = (0, 5, 0);
            let s = b.ate_dizer(CINCO);
            b.ate(s + 6.0);
            falha(&mut b);
            b.ate(s + 14.0);
            if toque {
                b.p.on_wheel_button(true, b.pc_ms);
                b.ate(s + 14.1);
                b.p.on_wheel_button(false, b.pc_ms);
            } else {
                assert_eq!(b.p.on_driver_said("Repete.", b.pc_ms), None);
            }
            b.ate(s + 30.0);
            let ouviu = (b.vezes(CINCO).0, b.vezes(NOT_UNDERSTOOD).0);
            assert_eq!(ouviu, (2, 1), "{toque}: {:?}", b.falas);
        }
    }
    // Só ouviu essa: não há nada para repetir.
    let mut b = Luta::nova();
    b.corrida = true;
    b.ate(60.0);
    b.p.on_driver_not_heard(b.pc_ms);
    b.ate(68.0);
    let diz = b.p.on_driver_said("Repete.", b.pc_ms);
    assert_ne!(diz.as_deref(), Some(NOT_UNDERSTOOD));
    b.ate(80.0);
    assert_eq!(b.vezes(NOT_UNDERSTOOD).0, 1, "{:?}", b.falas);
}

/// O que esperava quando o piloto entrou nas boxes: as distâncias e "poupa os pneus" já não
/// servem; uma penalização continua a dizer-se, e o carro ao lado nas boxes não é assunto.
#[test]
fn in_the_pits_only_what_still_makes_sense_is_said() {
    let mut b = Luta::nova();
    b.ate(60.0);
    b.p.set_conversation_duration(b.pc_ms, Duration::from_secs(2));
    for (chave, tema, texto) in [
        (
            "estratega.distancia",
            Topic::Gaps,
            "Estás a oito décimas do carro de trás.",
        ),
        ("pneus.stint", Topic::Tyres, "Poupa os pneus."),
    ] {
        let m = Message::new(chave, tema, Priority::Low, texto, b.pc_ms, 30_000);
        b.p.arbiter.push(m, &DriverPrefs::default());
    }
    b.nas_boxes = true;
    b.outro = AO_LADO;
    b.conta = (0, 5, 0);
    b.ate(85.0);
    assert_eq!(b.textos(), [CINCO]);
}

/// "Safety Car: boa altura para parar." à espera de vez, e ele recolhe: já não é.
#[test]
fn the_safety_car_pit_call_is_dropped_when_the_safety_car_goes_in() {
    const PARAR: &str = "Safety Car: boa altura para parar.";
    for recolhe in [false, true] {
        let mut b = Luta::nova();
        b.ate(60.0);
        b.p.set_conversation_duration(b.pc_ms, Duration::from_secs(5));
        // Volta 1 de 20, com a janela do jogo na volta 5.
        b.dar(&parse(&lights(b"LGOT")).unwrap());
        for (s, estado) in [(60.5, 0), (61.0, 1), (62.0, 1 - u8::from(recolhe))] {
            b.ate(s);
            b.safety_car = estado;
            let corrida = com_safety_car(race_session(20, 5, 8), estado);
            b.dar(&parse(&corrida).unwrap());
        }
        b.ate(80.0);
        assert_eq!(b.vezes(PARAR).0, usize::from(!recolhe), "{:?}", b.falas);
    }
}
