//! O diretor desportivo no pipeline inteiro, a 60 Hz, com flashbacks, pacotes trocados e pacotes
//! estragados (tudo **sintético**): cada penalização diz-se uma vez, e só as que contam.

use super::*;

const NADA: (u8, u8, u8) = (0, 0, 0);
const CINCO: &str = "Penalização de cinco segundos.";
const PASSAGEM: &str = "Penalização de passagem pelas boxes.";

/// Um piloto numa volta comprida, a 20 m/s. O relógio da sessão volta atrás com os flashbacks; o
/// do PC e o contador de instantes do jogo, nunca.
struct Pista {
    p: Pipeline,
    pc_ms: u64,
    quadro: u32,
    /// Relógio da sessão (instantes de 1/60 s).
    instante: u32,
    /// Avisos, segundos e passagens por cumprir, como o jogo os mostra agora.
    conta: (u8, u8, u8),
    /// O que se disse, com o segundo da sessão em que foi.
    ditas: Vec<(f32, String)>,
}

impl Pista {
    fn nova() -> Self {
        let mut p = Pipeline::new(LiveHub::new(), DriverPrefs::default(), 25);
        // Só as frases do diretor contam aqui.
        p.set_recorded(Recorded::new(|t| {
            let mut frases = drivingai_engineer::steward::PHRASES.iter();
            frases.any(|f| f.0 == t)
        }));
        p.on_datagram(&session(0, 30), 0);
        Self {
            p,
            pc_ms: 0,
            quadro: 0,
            instante: 0,
            conta: NADA,
            ditas: Vec::new(),
        }
    }

    fn relogio(&self) -> f32 {
        self.instante as f32 / 60.0
    }

    /// O pacote das voltas deste instante, com estes contadores.
    fn pacote(&self, conta: (u8, u8, u8)) -> Packet {
        let s = self.relogio();
        let mut p = com_contadores((1, s * 20.0, (s * 1e3) as u32), s, conta);
        if let Packet::LapData(l) = &mut p {
            l.header.overall_frame_identifier = self.quadro;
        }
        p
    }

    fn dar(&mut self, p: &Packet) {
        let s = self.relogio();
        let ditas = diz(&mut self.p, p, self.pc_ms);
        self.ditas.extend(ditas.into_iter().map(|t| (s, t)));
    }

    fn passo(&mut self) {
        self.instante += 1;
        self.quadro += 1;
        self.pc_ms = u64::from(self.quadro) * 1_000 / 60;
        self.dar(&self.pacote(self.conta));
    }

    fn ate(&mut self, s: f32) {
        while self.relogio() < s {
            self.passo();
        }
    }

    fn pena(&mut self, tipo: u8, segundos: u8) {
        let mut p = pena(tipo, segundos, 0, self.relogio());
        if let Packet::Event(e) = &mut p {
            e.header.overall_frame_identifier = self.quadro;
        }
        self.dar(&p);
    }

    /// O menu do flashback demora 2 s, com o jogo parado.
    fn flashback(&mut self, para_s: f32, conta: (u8, u8, u8)) {
        self.quadro += 120;
        self.instante = (para_s * 60.0) as u32 - 1;
        self.conta = conta;
    }

    fn frases(&self) -> Vec<&str> {
        self.ditas.iter().map(|d| d.1.as_str()).collect()
    }
}

#[test]
fn a_penalty_erased_by_a_flashback_is_not_said_because_of_an_older_one_like_it() {
    // Já houve uma de 5 s nesta sessão, ou não.
    for antes in [true, false] {
        let mut b = Pista::nova();
        b.ate(60.0);
        if antes {
            b.conta = (0, 5, 0);
        }
        b.ate(100.0);
        b.ditas.clear();
        // Um aviso de limites e 5 s seguidos: carrega logo no flashback.
        let de = b.conta;
        b.conta = (1, de.1 + 5, 0);
        b.ate(100.5);
        assert_eq!(b.frases(), ["Primeiro aviso de limites de pista."]);
        b.flashback(90.0, de);
        b.ate(130.0);
        assert_eq!(b.ditas.len(), 1, "{antes}: {:?}", b.ditas);
    }
}

#[test]
fn a_flashback_to_before_a_penalty_was_served_does_not_repeat_it() {
    for (conta, frase) in [((0, 5, 0), CINCO), ((0, 0, 1), PASSAGEM)] {
        let mut b = Pista::nova();
        b.ate(60.0);
        b.conta = conta;
        b.ate(100.0);
        b.conta = NADA; // cumprida
        b.ate(105.0);
        b.flashback(95.0, conta); // está outra vez por cumprir
        b.ate(130.0);
        assert_eq!(b.frases(), [frase]);
        // Cumpre-a outra vez, e apanha outra igual: essa diz-se.
        b.conta = NADA;
        b.ate(140.0);
        b.conta = conta;
        b.ate(150.0);
        assert_eq!(b.frases(), [frase, frase]);
    }
}

#[test]
fn the_same_penalty_is_never_said_twice_whatever_the_order_of_its_packets() {
    type Guiao = fn(&mut Pista);
    let casos: [(&str, &str, Guiao); 6] = [
        ("contador e o evento duas vezes", CINCO, |b| {
            b.conta = (0, 5, 0);
            b.passo();
            b.pena(4, 5);
            b.pena(4, 5);
        }),
        ("o evento duas vezes e o contador", CINCO, |b| {
            b.pena(4, 5);
            b.pena(4, 5);
            b.conta = (0, 5, 0);
        }),
        ("o evento repetido meio segundo depois", CINCO, |b| {
            b.pena(4, 5);
            b.conta = (0, 5, 0);
            b.ate(60.5);
            b.pena(4, 5);
        }),
        ("a passagem duas vezes e o contador", PASSAGEM, |b| {
            b.pena(0, 255);
            b.pena(0, 255);
            b.conta = (0, 0, 1);
        }),
        ("o contador 3 s depois do evento", CINCO, |b| {
            b.pena(4, 5);
            b.ate(63.0);
            b.conta = (0, 5, 0);
        }),
        ("o evento 3 s depois do contador", PASSAGEM, |b| {
            b.conta = (0, 0, 1);
            b.ate(63.0);
            b.pena(0, 255);
        }),
    ];
    for (nome, frase, guiao) in casos {
        let mut b = Pista::nova();
        b.ate(60.0);
        guiao(&mut b);
        b.ate(90.0);
        assert_eq!(b.frases(), [frase], "{nome}: {:?}", b.ditas);
    }
}

#[test]
fn one_bad_packet_never_invents_a_penalty() {
    for mau in [
        (0, 5, 0),
        (3, 110, 0),
        (0, 0, 1),
        (5, 0, 5),
        (255, 255, 255),
    ] {
        let mut b = Pista::nova();
        b.ate(60.0);
        b.instante += 1;
        b.quadro += 1;
        b.dar(&b.pacote(mau));
        b.ate(90.0);
        assert!(b.ditas.is_empty(), "{mau:?}: {:?}", b.ditas);
        // Nem no painel da equipa.
        let equipa = b.p.snapshot().team;
        assert_eq!(equipa.iter().find(|l| l.id == "diretor").unwrap().text, "");
    }
}

#[test]
fn packets_without_a_session_do_not_repeat_what_was_said() {
    // Bug do F1 25: pacotes com o id da sessão e o resto a zero.
    let mut b = Pista::nova();
    b.ate(60.0);
    b.conta = (3, 5, 0);
    b.ate(100.0);
    assert_eq!(b.ditas.len(), 2, "{:?}", b.ditas);
    for _ in 0..3 {
        let Packet::LapData(mut l) = com_contadores((0, 0.0, 0), 0.0, NADA) else {
            unreachable!()
        };
        l.header.session_uid = 0;
        l.header.overall_frame_identifier = 0;
        b.dar(&Packet::LapData(l));
    }
    b.ate(130.0);
    assert_eq!(b.ditas.len(), 2, "{:?}", b.ditas);
}

#[test]
fn two_penalties_alike_are_said_twice_and_a_flashback_only_takes_the_one_it_erased() {
    // A voz está ocupada: as duas ficam à espera.
    let com_duas = |flashback: Option<f32>| {
        let mut b = Pista::nova();
        b.ate(60.0);
        let ate = b.pc_ms + 12_000;
        b.p.set_conversation_duration(b.pc_ms, Duration::from_millis(12_000));
        b.conta = (0, 5, 0);
        b.ate(62.0);
        b.conta = (0, 10, 0);
        b.ate(65.0);
        assert!(b.ditas.is_empty() && b.pc_ms < ate);
        if let Some(s) = flashback {
            b.flashback(s, (0, 5, 0));
        }
        b.ate(90.0);
        b.frases().len()
    };
    assert_eq!(com_duas(None), 2);
    assert_eq!(com_duas(Some(61.0)), 1);
}

/// O jogo desfaz os contadores com o flashback? Não está confirmado: se não desfizer, a penalização
/// já dita não se diz outra vez.
#[test]
fn if_the_game_keeps_the_counter_after_a_flashback_nothing_is_repeated() {
    let mut b = Pista::nova();
    b.ate(100.0);
    b.conta = (1, 5, 0);
    b.ate(110.0);
    assert_eq!(b.ditas.len(), 2);
    b.flashback(95.0, (1, 5, 0));
    b.ate(130.0);
    assert_eq!(b.ditas.len(), 2, "{:?}", b.ditas);
}
