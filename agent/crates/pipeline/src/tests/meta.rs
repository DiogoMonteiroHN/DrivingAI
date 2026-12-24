//! A passagem na meta com os pacotes pela ordem do jogo (o Lap Data antes do Car Telemetry, do
//! Car Status e do Car Damage do mesmo quadro): o tempo oficial de cada volta, o consumo e a
//! última volta da sessão. Caso real: uma corrida de 18 voltas em que 6 ficaram sem tempo.

use super::*;

/// O que o jogo faz ao passar a meta.
#[derive(Clone, Copy, PartialEq)]
enum Meta {
    /// O número da volta e a "última volta" mudam no mesmo pacote.
    Certa,
    /// Mais um pacote com o número antigo, já depois da meta e com o relógio a contar.
    PacoteAMais,
    /// O mesmo, com o setor já a ser o primeiro.
    PacoteAMaisNoSetor1,
    /// A "última volta" não muda: só o histórico da sessão diz o tempo.
    SoNoHistorico,
}

/// Session History (11) do carro `carro`: as voltas acabadas (tempo) e a volta em curso, com os
/// dois primeiros setores feitos e a meio do terceiro.
pub(super) fn historico(carro: u8, tempos: &[u32]) -> Vec<u8> {
    let mut b = header(11);
    b.extend([carro, tempos.len() as u8 + 1, 1, 0, 0, 0, 0]);
    let curso = [0, 20_000, 21_000, 0];
    let voltas = tempos
        .iter()
        .map(|&t| [t, 20_000, 21_000, t - 41_000])
        .chain([curso]);
    for v in voltas {
        b.extend(v[0].to_le_bytes());
        for s in &v[1..] {
            b.extend(((s % 60_000) as u16).to_le_bytes());
            b.push((s / 60_000) as u8);
        }
        b.push(0x0F);
    }
    b.resize(1460, 0);
    b
}

/// O jogo a correr: guarda o que o pipeline entrega.
struct Jogo {
    p: Pipeline,
    agora: f64,
    /// A "última volta" que o jogo diz.
    ultima: u32,
    /// Os tempos oficiais das voltas acabadas.
    tempos: Vec<u32>,
    /// Onde (m) e quando (ms) continua a volta em curso.
    inicio: (f32, f32),
    kg: f32,
    desgaste: f32,
    idade: u8,
    voltas: Vec<ClosedLap>,
    desfeitas: Vec<u8>,
}

impl Jogo {
    fn novo(tipo: u8) -> Self {
        let mut p = Pipeline::new(LiveHub::new(), DriverPrefs::default(), 25);
        p.on_datagram(&session_of_type(tipo), 0);
        Self {
            p,
            agora: 0.0,
            ultima: 0,
            tempos: Vec::new(),
            inicio: (0.0, 0.0),
            kg: 60.0,
            desgaste: 0.0,
            idade: 0,
            voltas: Vec::new(),
            desfeitas: Vec::new(),
        }
    }

    fn manda(&mut self, b: &[u8]) {
        self.p.on_datagram(b, self.agora as u64);
        self.desfeitas
            .extend(self.p.take_undone_laps().iter().map(|d| d.1));
        self.voltas.extend(self.p.take_closed_laps());
    }

    fn quadro(&mut self, volta: u8, d: f32, t: f32, setor_1: bool) {
        let (v, trava) = speed(&TRACK, d);
        let (x, z) = circle(d);
        self.manda(&motion(x, z));
        let ld = lap_data(volta, d, t as u32, self.ultima);
        let mut ld = com_setores(ld, 20_000, 21_000);
        if setor_1 {
            ld[header(2).len() + 8..header(2).len() + 14].fill(0);
            ld[header(2).len() + 36] = 0;
        }
        self.manda(&ld);
        let (acel, trav) = if trava { (0.0, 1.0) } else { (1.0, 0.0) };
        self.manda(&telemetry(v * 3.6, acel, trav, 6, 0.0));
        self.manda(&car_status_fuel(17, self.idade, 110.0, 0.0, self.kg));
        self.manda(&car_damage(self.desgaste));
        self.kg -= 0.001;
        self.desgaste += 0.001;
        self.agora += 1000.0 / 60.0;
    }

    /// Faz a volta `n` (com `mais_ms` de atraso no relógio, para os tempos não serem iguais) e
    /// passa a meta.
    fn volta(&mut self, n: u8, mais_ms: f32, meta: Meta) {
        let (mut d, mut t) = self.inicio;
        t += mais_ms;
        while d < LEN {
            self.quadro(n, d, t, false);
            d += speed(&TRACK, d).0 / 60.0;
            t += 1000.0 / 60.0;
        }
        let oficial = (t - (d - LEN) / speed(&TRACK, d).0 * 1000.0) as u32;
        self.idade += 1;
        if matches!(meta, Meta::PacoteAMais | Meta::PacoteAMaisNoSetor1) {
            self.quadro(n, d, t, meta == Meta::PacoteAMaisNoSetor1);
            d += speed(&TRACK, d).0 / 60.0;
            t += 1000.0 / 60.0;
        }
        self.tempos.push(oficial);
        if meta != Meta::SoNoHistorico {
            self.ultima = oficial;
        }
        self.inicio = (d - LEN, t - oficial as f32);
    }

    /// A volta `n` até aos `metros`.
    fn segue(&mut self, n: u8, metros: f32) {
        let (mut d, mut t) = self.inicio;
        while d < metros {
            self.quadro(n, d, t, false);
            d += speed(&TRACK, d).0 / 60.0;
            t += 1000.0 / 60.0;
        }
        self.inicio = (d, t);
    }

    fn historico(&mut self) {
        let b = historico(0, &self.tempos);
        self.manda(&b);
    }

    fn acaba(&mut self) {
        let mut b = header(3);
        b.extend(b"SEND");
        b.resize(45, 0);
        self.manda(&b);
    }

    fn numeros(&self) -> Vec<u8> {
        self.voltas.iter().map(|c| c.lap.number).collect()
    }
}

/// A volta seguiu inteira, com o tempo oficial `ms`.
#[track_caller]
fn com_tempo(c: &ClosedLap, ms: u32) {
    let n = c.lap.number;
    assert_eq!((c.lap.time_ms, c.lap.time_estimated), (ms, false), "{n}");
    assert_eq!(
        c.setores_ms,
        Some([20_000, 21_000, ms - 41_000]),
        "setores da volta {n}"
    );
    let micro = c.lap.measured_microsectors_ms(24);
    assert_eq!(
        micro.map(|m| m.iter().sum::<u32>()),
        Some(ms),
        "micro da {n}"
    );
}

#[test]
fn a_packet_after_the_line_does_not_cost_the_time_the_sectors_or_the_wear() {
    let mut j = Jogo::novo(15);
    for n in 1..=6u8 {
        let meta = match n {
            2 => Meta::PacoteAMais,
            5 => Meta::PacoteAMaisNoSetor1,
            _ => Meta::Certa,
        };
        j.volta(n, f32::from(n) * 7.0, meta);
    }
    j.segue(7, 900.0);
    assert_eq!(j.numeros(), vec![1, 2, 3, 4, 5, 6]);
    assert!(j.desfeitas.is_empty());
    for (c, &ms) in j.voltas.iter().zip(&j.tempos) {
        com_tempo(c, ms);
        assert_eq!(c.consumo.combustivel_kg.is_some(), c.lap.number > 1);
        assert_eq!(c.consumo.desgaste_pct.is_some(), c.lap.number > 1);
    }
}

#[test]
fn the_session_history_gives_the_time_the_last_lap_field_did_not() {
    let mut j = Jogo::novo(15);
    j.volta(1, 0.0, Meta::Certa);
    j.volta(2, 9.0, Meta::SoNoHistorico);
    j.segue(3, 90.0);
    // O histórico de outro carro e o que ainda não tem a volta 2 não servem.
    let outro = historico(3, &[70_000, 70_001]);
    j.manda(&outro);
    let antes = historico(0, &j.tempos[..1]);
    j.manda(&antes);
    assert_eq!(j.p.tracker.laps().laps().len(), 1, "ainda à espera");
    j.historico();
    assert_eq!(j.p.tracker.laps().laps().len(), 2);
    j.volta(3, 20.0, Meta::Certa);
    j.volta(4, 30.0, Meta::Certa);
    j.segue(5, 900.0);
    assert_eq!(j.numeros(), vec![1, 2, 3, 4]);
    assert!(j.desfeitas.is_empty());
    for (c, &ms) in j.voltas.iter().zip(&j.tempos) {
        com_tempo(c, ms);
        // O consumo mede-se na meta, demore o tempo oficial o que demorar.
        assert_eq!(c.consumo.desgaste_pct.is_some(), c.lap.number > 1);
    }
    let kg: Vec<f32> = j.voltas[1..]
        .iter()
        .map(|c| c.consumo.combustivel_kg.expect("medido"))
        .collect();
    assert!(
        kg.iter().all(|k| (k - kg[0]).abs() < 0.005),
        "cada volta gasta o mesmo: {kg:?}"
    );
}

#[test]
fn a_lap_that_left_without_its_time_is_completed_once_never_doubled() {
    // O histórico só chega com a volta 2 já fechada: ainda à espera (aos 500 m) ou já entregue.
    for (metros, entregues) in [(500.0, vec![1]), (900.0, vec![1, 2])] {
        let mut j = Jogo::novo(15);
        j.volta(1, 0.0, Meta::Certa);
        j.volta(2, 9.0, Meta::SoNoHistorico);
        j.segue(3, metros);
        assert_eq!(j.numeros(), entregues);
        if metros > 800.0 {
            assert!(j.voltas[1].lap.time_estimated, "nunca como oficial");
            assert_eq!(j.voltas[1].setores_ms, None);
        }
        j.historico();
        j.historico();
        j.segue(3, 1_000.0);
        let desfeitas = if metros > 800.0 { vec![2] } else { vec![] };
        assert_eq!(j.desfeitas, desfeitas, "a de antes sai da cloud");
        let ultima = j.voltas.last().expect("volta 2");
        assert_eq!(ultima.lap.number, 2);
        com_tempo(ultima, j.tempos[1]);
        assert!(ultima.consumo.desgaste_pct.is_some());
        assert_eq!(ultima.corners.len(), 3);
        assert_eq!(j.voltas.len(), entregues.len() + 1);
        // Os registos da app dizem o que faltou e quando chegou.
        let notas: Vec<String> = std::iter::from_fn(|| j.p.take_lap_note()).collect();
        assert_eq!(notas.len(), 2, "{notas:?}");
        assert!(
            notas[0].starts_with("volta 2 sem tempo oficial"),
            "{notas:?}"
        );
        assert!(notas[1].contains("já depois de fechada"), "{notas:?}");
        assert!(notas.iter().all(|n| n.chars().count() < 400), "{notas:?}");
    }
}

#[test]
fn the_last_lap_is_not_lost_when_the_session_ends_right_after_the_line() {
    let mut j = Jogo::novo(15);
    j.volta(1, 0.0, Meta::Certa);
    j.volta(2, 9.0, Meta::SoNoHistorico);
    j.segue(3, 10.0);
    j.acaba();
    assert_eq!(j.numeros(), vec![1, 2]);
    assert!(j.voltas[1].lap.time_estimated, "sem tempo, mas entregue");
    // A seguir à classificação o jogo manda todos os históricos: a volta fica completa.
    j.historico();
    assert_eq!(j.desfeitas, vec![2]);
    assert_eq!(j.numeros(), vec![1, 2, 2]);
    com_tempo(&j.voltas[2], j.tempos[1]);
}

#[test]
fn an_estimated_time_is_never_the_best_lap_the_target_or_the_ideal() {
    let mut j = Jogo::novo(15);
    // A volta 1 é a mais rápida, mas o jogo nunca disse o tempo dela.
    j.volta(1, 0.0, Meta::SoNoHistorico);
    j.segue(2, 1_000.0);
    assert!(j.voltas[0].lap.time_estimated);
    let ecra = j.p.snapshot();
    assert_eq!((ecra.target_ms, ecra.ideal_ms), (None, None));
    assert_eq!(j.p.on_driver_said("qual é a minha melhor volta", 0), None);
    // Uma volta com tempo oficial, mesmo mais lenta, passa a ser a melhor e a referência.
    j.volta(2, 400.0, Meta::Certa);
    j.segue(3, 1_000.0);
    com_tempo(&j.voltas[1], j.tempos[1]);
    let dito = j.p.on_driver_said("qual é a minha melhor volta", 0);
    assert!(
        dito.as_ref().is_some_and(|t| t.contains("volta 2")),
        "{dito:?}"
    );
    assert_eq!(j.p.snapshot().target_ms, Some(j.tempos[1]));
}
