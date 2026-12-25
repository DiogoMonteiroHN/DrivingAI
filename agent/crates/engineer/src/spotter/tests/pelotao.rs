//! Simulador de pelotão: quantas frases diz o spotter por volta, porquê, e se avisa sempre a
//! tempo. **Tudo sintético**: carros inventados a andar numa pista inventada, com um gerador de
//! números fixo (dá sempre o mesmo); nenhum número vem de sessões reais.
//!
//! As mesmas cenas passam pelas regras da app 0.2.2 ([`Antes`], uma cópia para comparar) e
//! pelas de agora ([`Spotter`]). As duas falam por uma voz com as durações das frases
//! gravadas, porque um aviso só conta quando o piloto o ouve.

use super::super::*;
use crate::arbiter::{Arbiter, Decision, DrivingState, MIN_GAP_MS};
use crate::prefs::DriverPrefs;
use std::collections::BTreeMap;

const PISTA_M: f32 = 4_500.0;
const DT: f32 = 1.0 / 60.0;
/// Abaixo disto (m/s) a 0.2.2 calava-se.
const MIN_SPEED_022_MS: f32 = 11.0;

/// Gerador fixo (LCG): as cenas são sempre as mesmas.
pub(super) struct Sorte(pub u32);

impl Sorte {
    /// Entre `a` e `b`.
    pub fn entre(&mut self, a: f32, b: f32) -> f32 {
        self.0 = self.0.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        a + (b - a) * ((self.0 >> 8) as f32 / (1u32 << 24) as f32)
    }
}

/// Velocidade (m/s) da pista inventada: seis travagens por volta.
fn v_pista(s: f32) -> f32 {
    55.0 + 28.0 * (std::f32::consts::TAU * 6.0 * s / PISTA_M).cos()
}

#[derive(Clone, Copy)]
struct Carro {
    /// Distância feita (m, sem voltar a zero na meta) e posição ao lado da linha (m).
    s: f32,
    lat: f32,
    alvo: f32,
    base: f32,
    v: f32,
    ritmo: f32,
    /// O ritmo não é certinho: sobe e desce com esta amplitude, período e fase.
    onda: (f32, f32, f32),
    arranque: f32,
    /// Para que lado sai da próxima vez.
    lado: f32,
    /// Quantas ultrapassagens começou (o comboio troca de lado).
    saidas: u32,
}

struct Cena {
    nome: &'static str,
    voltas: f32,
    /// Distância ao lado (m) entre dois carros lado a lado.
    largura: f32,
    carros: Vec<Carro>,
    /// Os que passaram voltam para trás do pelotão (comboio sem fim), a esta distância (m).
    recicla: Option<f32>,
    parado: bool,
    /// Numa luta, até onde (m) os outros abrem a linha, e de quanto em quanto tempo (s).
    abre: Option<(f32, f32)>,
}

fn carro(s: f32, lat: f32, ritmo: f32, r: &mut Sorte, onda: f32) -> Carro {
    Carro {
        s,
        lat,
        alvo: lat,
        base: lat,
        v: 0.0,
        ritmo,
        onda: (onda, r.entre(4.0, 11.0), r.entre(0.0, 6.3)),
        arranque: r.entre(9.0, 11.0),
        lado: if r.entre(0.0, 1.0) < 0.5 { -1.0 } else { 1.0 },
        saidas: 0,
    }
}

/// O piloto é o carro 0. Primeira volta: grelha de 20, parado, o piloto a meio.
fn primeira_volta(semente: u32, largura: f32, agitacao: f32) -> Cena {
    let mut r = Sorte(semente);
    let mut carros = vec![carro(0.0, 2.0, 1.0, &mut r, 0.01)];
    for k in 1..20i32 {
        let lugar = if k <= 10 { k } else { 10 - k };
        let lat = if lugar % 2 == 0 { 2.0 } else { -2.0 };
        let ritmo = r.entre(0.985, 1.015);
        carros.push(carro(lugar as f32 * 8.0, lat, ritmo, &mut r, agitacao));
    }
    Cena {
        nome: "primeira volta",
        voltas: 1.0,
        largura,
        carros,
        recicla: None,
        parado: true,
        abre: None,
    }
}

/// Meio da corrida: doze carros juntos com ritmos quase iguais, a trocar de lugar.
fn meio_do_pelotao(semente: u32, largura: f32, agitacao: f32) -> Cena {
    let mut r = Sorte(semente);
    let mut carros = vec![carro(0.0, 0.0, 1.0, &mut r, 0.012)];
    for k in 1..12i32 {
        let lugar = if k <= 6 { k } else { 6 - k };
        let ritmo = 1.0 - lugar as f32 * 0.0015 + r.entre(-0.004, 0.004);
        carros.push(carro(lugar as f32 * 14.0, 0.0, ritmo, &mut r, agitacao));
    }
    Cena {
        nome: "meio do pelotão",
        voltas: 4.0,
        largura,
        carros,
        recicla: None,
        parado: false,
        abre: None,
    }
}

/// Comboio: carros mais rápidos passam um a um, ora por um lado ora pelo outro.
fn comboio(semente: u32, largura: f32) -> Cena {
    let mut r = Sorte(semente);
    let mut carros = vec![carro(0.0, 0.0, 1.0, &mut r, 0.004)];
    for k in 1..6i32 {
        let ritmo = r.entre(1.02, 1.1);
        let mut c = carro(-30.0 - 22.0 * k as f32, 0.0, ritmo, &mut r, 0.004);
        c.lado = if k % 2 == 0 { -1.0 } else { 1.0 };
        carros.push(c);
    }
    Cena {
        nome: "comboio a trocar de lado",
        voltas: 3.0,
        largura,
        carros,
        recicla: Some(45.0),
        parado: false,
        abre: None,
    }
}

/// Passagens rápidas: carros bem mais rápidos e bem mais lentos do que o piloto.
fn passagens(semente: u32, largura: f32) -> Cena {
    let mut r = Sorte(semente);
    let mut carros = vec![carro(0.0, 0.0, 1.0, &mut r, 0.004)];
    for k in 1..5i32 {
        let rapido = k % 2 == 0;
        let (s, ritmo) = if rapido {
            (-60.0 * k as f32, r.entre(1.08, 1.2))
        } else {
            (90.0 * k as f32, r.entre(0.82, 0.92))
        };
        carros.push(carro(s, 0.0, ritmo, &mut r, 0.004));
    }
    Cena {
        nome: "passagens rápidas",
        voltas: 3.0,
        largura,
        carros,
        recicla: Some(200.0),
        parado: false,
        abre: None,
    }
}

/// Luta longa: um carro ao lado que avança e recua (com o mesmo ritmo), e outro por perto.
fn luta_longa(semente: u32, largura: f32) -> Cena {
    let mut r = Sorte(semente);
    let mut carros = vec![carro(0.0, 0.0, 1.0, &mut r, 0.0)];
    for (s, lado) in [(-3.0, -1.0), (-24.0, 1.0)] {
        let mut c = carro(s, lado * largura, 1.0, &mut r, 0.035);
        c.lado = lado;
        carros.push(c);
    }
    Cena {
        nome: "luta longa",
        voltas: 3.0,
        largura,
        carros,
        recicla: None,
        parado: false,
        abre: None,
    }
}

/// A mesma luta com os outros a abrir a linha até 9 m e a fechar, sem nunca deixarem de ir roda com
/// roda ou quase.
fn luta_aberta(semente: u32, largura: f32) -> Cena {
    Cena {
        nome: "luta a abrir a linha",
        abre: Some((9.0, 4.0 + largura)),
        ..luta_longa(semente, largura)
    }
}

impl Cena {
    /// Um passo de simulação. `t`: segundos desde o início.
    fn anda(&mut self, t: f32) {
        let antes = self.carros.clone();
        let luta = self.nome.starts_with("luta");
        for i in 0..antes.len() {
            let c = &mut self.carros[i];
            let onda = c.onda.0 * (std::f32::consts::TAU * t / c.onda.1 + c.onda.2).sin();
            let mut quer = v_pista(c.s) * (c.ritmo + onda);
            if self.parado {
                quer = quer.min(c.arranque * t);
            }
            if !luta {
                let frente = antes
                    .iter()
                    .enumerate()
                    .filter(|&(j, o)| j != i && o.s > c.s && (o.lat - c.lat).abs() < 1.8)
                    .min_by(|a, b| a.1.s.total_cmp(&b.1.s))
                    .map(|(_, o)| *o);
                let perto = |lat: f32| {
                    antes.iter().enumerate().any(|(j, o)| {
                        j != i && (o.s - c.s).abs() < 8.0 && (o.lat - lat).abs() < 1.7
                    })
                };
                if let Some(o) = frente.filter(|o| o.s - c.s < 16.0) {
                    if quer > o.v && (c.alvo - c.lat).abs() < 0.2 {
                        // Sai para um dos lados, se houver lugar; da vez seguinte, para o outro.
                        let livre = [c.lado, -c.lado].into_iter().find(|l| {
                            (o.lat + l * self.largura).abs() < 6.0
                                && !perto(o.lat + l * self.largura)
                        });
                        if let Some(l) = livre {
                            c.alvo = o.lat + l * self.largura;
                            c.saidas += 1;
                            c.lado = -c.lado;
                        }
                    }
                    if o.s - c.s < 7.0 {
                        quer = quer.min(o.v);
                    }
                } else if c.alvo != c.base
                    && !antes.iter().enumerate().any(|(j, o)| {
                        j != i
                            && o.s - c.s > -9.0
                            && o.s - c.s < 20.0
                            && (o.lat - c.base).abs() < 1.8
                    })
                {
                    c.alvo = c.base;
                }
            }
            if let Some((ate, periodo)) = self.abre.filter(|_| i > 0) {
                let aberto = 0.5 - 0.5 * (std::f32::consts::TAU * t / periodo + c.onda.2).cos();
                c.alvo = c.base + c.base.signum() * (ate - self.largura) * aberto;
            }
            c.v = quer;
            c.s += quer * DT;
            c.lat += (c.alvo - c.lat).clamp(-2.5 * DT, 2.5 * DT);
        }
        if let Some(m) = self.recicla {
            let eu = self.carros[0].s;
            for i in 1..self.carros.len() {
                let longe = self.carros[i].s - eu;
                let atras = self.carros[i].ritmo > 1.0;
                if (atras && longe > m) || (!atras && longe < -m) {
                    let mut s = if atras { eu - m } else { eu + m };
                    while self.carros.iter().any(|c| (c.s - s).abs() < 12.0) {
                        s += if atras { -14.0 } else { 14.0 };
                    }
                    let c = &mut self.carros[i];
                    (c.s, c.lat, c.alvo) = (s, c.base, c.base);
                }
            }
        }
    }

    /// O que o jogo publica: posições e direções (pista circular) e o pacote das voltas.
    fn pacotes(&self) -> (Vec<CarPose>, Vec<CarLap>) {
        let raio = PISTA_M / std::f32::consts::TAU;
        self.carros
            .iter()
            .map(|c| {
                let a = c.s / raio;
                let frente = [-a.sin(), 0.0, a.cos()];
                let fora = [a.cos(), 0.0, a.sin()];
                (
                    CarPose {
                        pos: [(raio + c.lat) * a.cos(), 0.0, (raio + c.lat) * a.sin()],
                        vel: [frente[0] * c.v, 0.0, frente[2] * c.v],
                        forward: frente,
                        right: fora,
                    },
                    CarLap {
                        active: true,
                        in_pits: false,
                        lap_distance_m: c.s.rem_euclid(PISTA_M),
                        sector: 0,
                    },
                )
            })
            .unzip()
    }
}

/// Quem está ao lado do piloto (esquerda, direita), só pela posição dos carros.
type AoLado = [Vec<usize>; 2];

fn ao_lado(poses: &[CarPose]) -> AoLado {
    if speed(poses[0].vel) < MIN_SPEED_022_MS {
        return AoLado::default();
    }
    dos_lados(poses, CAR_LENGTH_M)
}

/// Quem vai de cada lado a menos de `comprimento` metros, para a frente ou para trás.
fn dos_lados(poses: &[CarPose], comprimento: f32) -> AoLado {
    let me = poses[0];
    let mut out = AoLado::default();
    for (i, c) in poses.iter().enumerate().skip(1) {
        let r = [0, 1, 2].map(|k| c.pos[k] - me.pos[k]);
        let (along, lat) = (dot(r, me.forward), dot(r, me.right));
        if along.abs() < comprimento && (SIDE_MIN_M..=SIDE_MAX_M).contains(&lat.abs()) {
            out[usize::from(lat > 0.0)].push(i);
        }
    }
    out
}

/// Alguém de cada lado a menos de 7 m para a frente ou para trás, por mais aberto que vá: nesta
/// pista não há outra ao lado. De propósito, sem os limites do spotter: com a mesma régua, um
/// "Livre." com um carro roda com roda a 5,1 m passava por verdade.
fn quase(poses: &[CarPose]) -> [bool; 2] {
    let me = poses[0];
    let mut out = [false; 2];
    for c in &poses[1..] {
        let r = [0, 1, 2].map(|k| c.pos[k] - me.pos[k]);
        if dot(r, me.forward).abs() < 7.0 {
            out[usize::from(dot(r, me.right) > 0.0)] = true;
        }
    }
    out
}

/// As regras da 0.2.2, para comparar: cada mudança de lado é uma frase crítica.
#[derive(Default)]
struct Antes {
    said: (bool, bool),
    seen: (bool, bool),
    seen_since: u64,
    alongside_since: Option<u64>,
    still_said: bool,
}

impl Antes {
    fn motion(&mut self, lados: &AoLado, now: u64) -> Vec<(&'static str, Priority)> {
        let sides = (!lados[0].is_empty(), !lados[1].is_empty());
        if sides != self.seen {
            (self.seen, self.seen_since) = (sides, now);
        }
        let mut out = Vec::new();
        let hold = if sides == (false, false) { 400 } else { 100 };
        if sides != self.said && now - self.seen_since >= hold {
            out.push((
                match (self.said, sides) {
                    (_, (true, true)) => THREE_WIDE,
                    ((true, true), (true, false)) => CLEAR_RIGHT,
                    ((true, true), (false, true)) => CLEAR_LEFT,
                    (_, (true, false)) => LEFT,
                    (_, (false, true)) => RIGHT,
                    (_, (false, false)) => CLEAR,
                },
                Priority::Critical,
            ));
            self.said = sides;
            self.alongside_since = (sides != (false, false)).then_some(now);
            self.still_said = false;
        }
        if let Some(t) = self.alongside_since
            && !self.still_said
            && self.said == sides
            && now - t >= 5_000
        {
            out.push((STILL_THERE, Priority::High));
            self.still_said = true;
        }
        out
    }
}

/// O árbitro da 0.2.2 só com frases de lado: uma de cada vez, a nova substitui a que espera,
/// uma crítica nunca corta outra, e caducam ao fim de 1,5 s.
#[derive(Default)]
struct VozAntes {
    fila: Option<(&'static str, Priority, u64)>,
    ate: u64,
    critica: bool,
}

impl VozAntes {
    fn passo(&mut self, novas: Vec<(&'static str, Priority)>, now: u64) -> Option<&'static str> {
        for (t, p) in novas {
            self.fila = Some((t, p, now));
        }
        let (texto, p, criada) = self.fila?;
        if now >= criada + 1_500 {
            self.fila = None;
            return None;
        }
        let a_falar = now < self.ate;
        let pode = match p {
            Priority::Critical => !(a_falar && self.critica),
            _ => !a_falar && (self.ate == 0 || now >= self.ate + MIN_GAP_MS),
        };
        if !pode {
            return None;
        }
        self.fila = None;
        self.ate = now + dura(texto);
        self.critica = p == Priority::Critical;
        Some(texto)
    }
}

/// Duração (ms) de cada frase gravada (a mais longa das 4 línguas, do manifesto da voz).
fn dura(texto: &str) -> u64 {
    match texto {
        LEFT => 1_083,
        RIGHT => 1_135,
        THREE_WIDE => 1_059,
        STILL_THERE => 681,
        CLEAR => 455,
        CLEAR_LEFT => 1_233,
        CLEAR_RIGHT => 1_179,
        CAR_STOPPED => 1_900,
        SAFETY_CAR_IN => 1_900,
        x if YELLOW.contains(&x) => 1_900,
        _ => unreachable!("{texto}"),
    }
}

/// Uma entrada: um carro que passou a estar de um lado que estava livre.
#[derive(Debug)]
struct Entrada {
    lado: usize,
    carro: usize,
    de: u64,
    ate: u64,
}

type Falas = Vec<(u64, &'static str)>;

struct Medida {
    voltas: f32,
    antes: Falas,
    agora: Falas,
    linha: Vec<(u64, AoLado)>,
    /// Há alguém ao lado ou quase, por mais aberto que vá ([`quase`]), em cada momento de `linha`.
    quase: Vec<[bool; 2]>,
    /// Outras frases de segurança: as que se entregaram e as que se ouviram.
    bandeiras: (Falas, Falas),
}

/// `incidentes`: de tantos em tantos ms, um acidente por perto (três frases de segurança de
/// seguida, como se dizem na app: carro parado, amarela, Safety Car).
fn corre(mut cena: Cena, incidentes: Option<u64>) -> Medida {
    let (mut velho, mut voz) = (Antes::default(), VozAntes::default());
    let (mut novo, mut arb, prefs) = (Spotter::new(), Arbiter::new(), DriverPrefs::default());
    let mut m = Medida {
        voltas: cena.voltas,
        antes: Vec::new(),
        agora: Vec::new(),
        linha: Vec::new(),
        quase: Vec::new(),
        bandeiras: Default::default(),
    };
    let (mut t, mut ate) = (0.0f32, 0u64);
    while cena.carros[0].s < cena.voltas * PISTA_M && t < 1_000.0 {
        cena.anda(t);
        let now = 1_000 + (t * 1_000.0) as u64;
        let (poses, laps) = cena.pacotes();
        let lados = ao_lado(&poses);
        if let Some(x) = voz.passo(velho.motion(&lados, now), now) {
            m.antes.push((now, x));
        }
        for c in novo.on_motion(0, &poses, &laps, Radio::of(&arb), now) {
            arb.push(c.message(now), &prefs);
        }
        if incidentes.is_some_and(|x| now / x > m.bandeiras.0.len() as u64 / 3) {
            let nova = |k, x, ttl| SpotCall::new(k, x, Priority::Critical, ttl);
            for c in [
                SpotCall {
                    urgent: true,
                    ..nova("spotter.parado", CAR_STOPPED, 4_000)
                },
                nova("spotter.amarela.1", YELLOW[0], YELLOW_TTL_MS),
                nova("corrida.safety_car", SAFETY_CAR_IN, 10_000),
            ] {
                arb.push(c.message(now), &prefs);
                m.bandeiras.0.push((now, c.text));
            }
        }
        if ate != 0 && now >= ate {
            arb.finished_speaking(ate);
            ate = 0;
        }
        let estado = DrivingState {
            now_ms: now,
            speaking: now < ate,
            ..Default::default()
        };
        if let Some(d) = arb.poll(estado, &prefs) {
            let corta = matches!(d, Decision::Interrupt(_));
            let (Decision::Say(x) | Decision::Interrupt(x)) = d;
            novo.on_air(&x, corta, now);
            let texto = PHRASES.iter().find(|p| p.0 == x.text).unwrap().0;
            ate = now + dura(texto);
            if x.key == SIDE_KEY {
                m.agora.push((now, texto));
            } else {
                m.bandeiras.1.push((now, texto));
            }
        }
        m.linha.push((now, lados));
        m.quase.push(quase(&poses));
        t += DT;
    }
    m
}

/// As vezes em que um lado livre passou a ocupado (com os tempos do spotter: 100 ms para
/// contar como lá, 400 ms para contar como livre).
fn entradas(linha: &[(u64, AoLado)]) -> Vec<Entrada> {
    let mut out: Vec<Entrada> = Vec::new();
    for lado in 0..2 {
        let (mut desde, mut ultimo): (Option<(u64, usize)>, Option<u64>) = (None, None);
        let mut aberta = false;
        for (t, l) in linha {
            if let Some(&c) = l[lado].first() {
                let (d, quem) = *desde.get_or_insert((*t, c));
                if !aberta && t - d >= SIDE_HOLD_MS {
                    aberta = true;
                    out.push(Entrada {
                        lado,
                        carro: quem,
                        de: d,
                        ate: *t,
                    });
                }
                ultimo = Some(*t);
                if aberta {
                    out.last_mut().unwrap().ate = *t;
                }
            } else {
                if !aberta {
                    desde = None;
                } else if ultimo.is_none_or(|u| t - u >= CLEAR_HOLD_MS) {
                    (aberta, desde) = (false, None);
                }
            }
        }
    }
    out.sort_by_key(|e| e.de);
    out
}

fn cobre(texto: &str, lado: usize) -> bool {
    texto == THREE_WIDE || texto == [LEFT, RIGHT][lado]
}

fn liberta(texto: &str, lado: usize) -> bool {
    texto == CLEAR || texto == [CLEAR_LEFT, CLEAR_RIGHT][lado]
}

/// Quando o piloto ouviu o aviso desta entrada (enquanto o carro lá estava).
fn ouviu(falas: &[(u64, &'static str)], e: &Entrada) -> Option<u64> {
    falas
        .iter()
        .find(|(t, x)| *t >= e.de && *t <= e.ate && cobre(x, e.lado))
        .map(|f| f.0)
}

/// Quando ele chegou já se estava a dizer isso mesmo (outro carro do mesmo lado, um instante
/// antes): o spotter não corta a frase para a dizer outra vez.
fn estava_a_ouvir(falas: &[(u64, &'static str)], e: &Entrada) -> bool {
    falas
        .iter()
        .any(|(t, x)| *t < e.de && *t + dura(x) > e.de + SIDE_HOLD_MS && cobre(x, e.lado))
}

/// De que carros o piloto sabe, em cada momento e de cada lado: só daqueles que lá estavam
/// (ou chegaram) enquanto ouvia dizer que o lado está ocupado. Esquece-os com "Livre." e depois
/// de [`SAME_CAR_BACK_MS`] sem os ver: aí, um que volta é um carro novo.
fn sabidos(m: &Medida) -> Vec<AoLado> {
    let todas = [&m.agora[..], &m.bandeiras.1].concat();
    let mut visto = [const { BTreeMap::<usize, u64>::new() }; 2];
    let mut sabe: AoLado = Default::default();
    // Até quando se ouve dizer que cada lado está ocupado.
    let mut no_ar = [0u64; 2];
    let mut falas = m.agora.iter().peekable();
    let mut out = Vec::with_capacity(m.linha.len());
    for (t, l) in &m.linha {
        for k in 0..2 {
            visto[k].extend(l[k].iter().map(|&c| (c, *t)));
            visto[k].retain(|_, v| t - *v <= SAME_CAR_BACK_MS);
            sabe[k].retain(|c| visto[k].contains_key(c));
        }
        while let Some((u, x)) = falas.next_if(|f| f.0 <= *t) {
            // Cortada por outra que não fala deste lado, não se ouviu.
            let corta = todas.iter().find(|o| o.0 > *u && o.0 < u + dura(x));
            for k in 0..2 {
                if corta.is_some_and(|o| !cobre(o.1, k)) {
                    continue;
                }
                if liberta(x, k) {
                    sabe[k].clear();
                } else if cobre(x, k) || *x == STILL_THERE {
                    let la = visto[k].iter().filter(|v| t - v.1 <= CLEAR_HOLD_MS + 20);
                    sabe[k].extend(la.map(|v| *v.0));
                    no_ar[k] = u + dura(x);
                }
            }
        }
        for k in (0..2).filter(|&k| *t < no_ar[k]) {
            sabe[k].extend(&l[k]);
        }
        out.push(sabe.clone());
    }
    out
}

/// O piloto já sabia deste carro (o silêncio quer dizer que continua lá).
fn ja_sabia(m: &Medida, sabidos: &[AoLado], e: &Entrada) -> bool {
    let i = m.linha.partition_point(|x| x.0 < e.de);
    sabidos[i][e.lado].contains(&e.carro)
}

/// O tempo máximo (ms) com alguém de um lado sem lá estar nenhum carro de que o piloto saiba:
/// dá para confirmar que lá está (ou que o anunciado se foi embora) e para uma frase cortada.
const DESCONHECIDO_MS: u64 = CLEAR_HOLD_MS + 1_000;

/// O pior desses tempos.
fn calado_com_um_desconhecido(m: &Medida, sabidos: &[AoLado]) -> u64 {
    let (mut desde, mut pior) = ([None::<u64>; 2], 0);
    for ((t, l), sabe) in m.linha.iter().zip(sabidos) {
        for k in 0..2 {
            if l[k].is_empty() || l[k].iter().any(|c| sabe[k].contains(c)) {
                desde[k] = None;
                continue;
            }
            let d = t - *desde[k].get_or_insert(*t);
            pior = pior.max(d);
        }
    }
    pior
}

/// O que se passou à volta de uma entrada (para perceber uma falha).
fn mostra(m: &Medida, e: &Entrada) {
    let perto = |f: &&(u64, &str)| f.0 + 6_000 >= e.de && f.0 <= e.ate + 2_000;
    println!("{e:?}");
    println!(
        "  0.2.2: {:?}",
        m.antes.iter().filter(perto).collect::<Vec<_>>()
    );
    println!(
        "  agora: {:?}",
        m.agora.iter().filter(perto).collect::<Vec<_>>()
    );
    let mut antes: Option<&AoLado> = None;
    for (t, l) in &m.linha {
        if t + 6_000 >= e.de && *t <= e.ate + 1_000 && antes != Some(l) {
            println!("  {t}: {l:?}");
            antes = Some(l);
        }
    }
}

fn cenas() -> Vec<Cena> {
    let mut out = Vec::new();
    for (k, largura) in [1.9f32, 2.4, 3.0, 3.8, 4.6].into_iter().enumerate() {
        let k = k as u32 * 7 + 3;
        // Pelotões calmos (os carros andam muito tempo lado a lado) e agitados.
        for (n, agitacao) in [0.02, 0.05].into_iter().enumerate() {
            let k = k + 100 * n as u32;
            out.push(primeira_volta(k, largura, agitacao));
            out.push(meio_do_pelotao(k + 1, largura, agitacao));
        }
        out.push(comboio(k + 2, largura));
        out.push(passagens(k + 3, largura));
        out.push(luta_longa(k + 4, largura));
        out.push(luta_aberta(k + 5, largura));
    }
    out
}

/// O que se conta em cada tipo de cena.
#[derive(Default, Debug)]
struct Conta {
    voltas: f32,
    antes: usize,
    agora: usize,
    /// Vezes em que um lado livre passou a ocupado.
    entradas: usize,
    /// Dessas, ouvidas tão cedo como com as regras da 0.2.2, ou mais cedo.
    a_tempo: usize,
    /// O mesmo carro já avisado que voltou (não se repete).
    ja_sabia: usize,
    /// Avisos que o piloto não ouviu enquanto o carro lá esteve.
    perdidos_antes: usize,
    perdidos: usize,
    /// Avisos ouvidos mais tarde do que com as regras da 0.2.2.
    atrasados: usize,
}

/// Porque é que a 0.2.2 dizia cada frase.
fn porque(m: &Medida, contas: &mut BTreeMap<&'static str, usize>) {
    let es = entradas(&m.linha);
    for &(t, x) in &m.antes {
        let motivo = if x == STILL_THERE {
            "ainda lá está"
        } else if x == CLEAR || x == CLEAR_LEFT || x == CLEAR_RIGHT {
            // A última entrada que acabou do lado que ficou livre.
            let e = es
                .iter()
                .filter(|e| liberta(x, e.lado) && e.ate < t)
                .max_by_key(|e| e.ate);
            match e {
                Some(e) if e.ate - e.de < CLEAR_AFTER_MS => "livre depois de uma passagem rápida",
                _ => "livre depois de uma luta",
            }
        } else {
            let voltou = es.iter().any(|e| {
                cobre(x, e.lado)
                    && (e.de..=e.de + 1_600).contains(&t)
                    && m.linha.iter().any(|(u, l)| {
                        *u + SAME_CAR_BACK_MS >= e.de
                            && *u + CLEAR_HOLD_MS <= e.de
                            && l[e.lado].contains(&e.carro)
                    })
            });
            if voltou {
                "o mesmo carro que voltou"
            } else {
                "carro novo ao lado"
            }
        };
        *contas.entry(motivo).or_default() += 1;
    }
}

fn mede() -> (BTreeMap<&'static str, Conta>, BTreeMap<&'static str, usize>) {
    let mut soma: BTreeMap<&'static str, Conta> = BTreeMap::new();
    let mut motivos = BTreeMap::new();
    for cena in cenas() {
        let c = soma.entry(cena.nome).or_default();
        let m = corre(cena, None);
        let sabe = verdade(&m, 0);
        c.voltas += m.voltas;
        c.antes += m.antes.len();
        c.agora += m.agora.len();
        porque(&m, &mut motivos);
        for e in entradas(&m.linha) {
            c.entradas += 1;
            let antes = ouviu(&m.antes, &e);
            let agora = if estava_a_ouvir(&m.agora, &e) {
                Some(e.de)
            } else {
                ouviu(&m.agora, &e)
            };
            c.perdidos_antes += usize::from(antes.is_none());
            if agora.is_some() && (antes.is_none() || agora <= antes) {
                c.a_tempo += 1;
            } else if ja_sabia(&m, &sabe, &e) {
                c.ja_sabia += 1;
            } else if agora.is_none() {
                c.perdidos += 1;
                mostra(&m, &e);
            } else {
                mostra(&m, &e);
                c.atrasados += 1;
            }
        }
    }
    (soma, motivos)
}

/// O máximo (ms) entre duas frases sobre um lado ocupado: o lembrete, e a vez dele de falar.
const SILENCIO_MS: u64 = STILL_THERE_MS + 4_000;

/// Tudo o que se disse era verdade quando se disse, e o piloto nunca fica muito tempo sem
/// ouvir falar de um carro que lá está ([`SILENCIO_MS`]), e menos ainda se nunca se falou dele
/// ([`DESCONHECIDO_MS`]). `espera`: quanto tempo (ms) um aviso pode ter de esperar por outras
/// frases de segurança. Devolve os [`sabidos`].
fn verdade(m: &Medida, espera: u64) -> Vec<AoLado> {
    let sabidos = sabidos(m);
    let calado = calado_com_um_desconhecido(m, &sabidos);
    assert!(
        calado <= DESCONHECIDO_MS + espera,
        "{calado} ms calado com um carro que nunca se anunciou"
    );
    // O que o piloto julga de cada lado, e quando ouviu falar dele pela última vez.
    let (mut julga, mut ouviu) = ([false; 2], [0u64; 2]);
    let mut visto = [0u64; 2];
    let mut desde = [None::<u64>; 2];
    // Quem calou uma frase a meio: essa não se ouviu.
    let todas = [&m.agora[..], &m.bandeiras.1].concat();
    let quem_cortou = |t: u64, x: &str| {
        let corta = |o: &&(u64, &str)| o.0 > t && o.0 < t + dura(x);
        todas.iter().find(corta).map(|o| o.1)
    };
    let mut falas = m.agora.iter().peekable();
    for ((t, l), quase) in m.linha.iter().zip(&m.quase) {
        for k in 0..2 {
            if l[k].is_empty() {
                desde[k] = None;
            } else {
                visto[k] = *t;
                desde[k].get_or_insert(*t);
            }
        }
        let ha_pouco = [0, 1].map(|k| visto[k] > 0 && t - visto[k] <= CLEAR_HOLD_MS + 20);
        while let Some((_, x)) = falas.next_if(|f| f.0 <= *t) {
            let cortou = quem_cortou(*t, x);
            let erro = |o: &str| panic!("{t}: {x} {o}: {l:?}, {quase:?}, {:?}", m.agora);
            if *x == THREE_WIDE && l[0].is_empty() != l[1].is_empty() {
                erro("só com um carro");
            }
            for k in 0..2 {
                if cobre(x, k) {
                    if !ha_pouco[k] {
                        erro("sem ninguém");
                    }
                    if cortou.is_none_or(|o| cobre(o, k)) {
                        (julga[k], ouviu[k]) = (true, *t);
                    }
                } else if liberta(x, k) {
                    if quase[k] {
                        erro("com um carro lá");
                    }
                    if *x != CLEAR && !julga[k] {
                        erro("de um carro que não se avisou");
                    }
                    julga[k] &= cortou.is_some();
                } else if cortou.is_none() && julga[k] && (*x == STILL_THERE || liberta(x, 1 - k)) {
                    ouviu[k] = *t;
                }
            }
            if *x == STILL_THERE && !(0..2).any(|k| julga[k] && ha_pouco[k]) {
                erro("sem ninguém");
            }
        }
        for k in 0..2 {
            // Meio segundo para reagir a um carro que acabou de chegar.
            let Some(d) = desde[k].filter(|d| t - d > 500 + espera) else {
                continue;
            };
            // Com esperas, uma visita nova do mesmo carro também conta como princípio.
            let ultima = if espera == 0 {
                ouviu[k]
            } else {
                ouviu[k].max(d)
            };
            if !julga[k] || t - ultima > SILENCIO_MS + espera {
                mostra(
                    m,
                    &Entrada {
                        lado: k,
                        carro: l[k][0],
                        de: *t,
                        ate: *t,
                    },
                );
                panic!("{t}: calado desde {} com um carro lá", ouviu[k]);
            }
        }
    }
    sabidos
}

/// Os números do simulador (com `--nocapture`) e o que não pode falhar: bem menos frases,
/// nenhum aviso de carro ao lado perdido ou atrasado, nada que não seja verdade, e nunca
/// calado muito tempo com um carro ao lado.
#[test]
fn fewer_calls_and_no_warning_lost_or_late() {
    let (soma, motivos) = mede();
    println!("Porque falava a 0.2.2: {motivos:#?}");
    let (mut antes, mut agora) = (0, 0);
    for (nome, c) in &soma {
        println!(
            "{nome}: {:.1} -> {:.1} frases por volta; {c:?}",
            c.antes as f32 / c.voltas,
            c.agora as f32 / c.voltas
        );
        antes += c.antes;
        agora += c.agora;
        assert!(c.entradas > 20, "{nome}: a cena não testa nada: {c:?}");
        assert_eq!((c.perdidos, c.atrasados), (0, 0), "{nome}: {c:?}");
    }
    println!("total: {antes} -> {agora}");
    // Um terço a menos, já com o lembrete de 10 em 10 s de um carro que lá continua.
    assert!(agora * 3 <= antes * 2, "{agora} de {antes}");
}

/// Com acidentes por perto, os avisos de lado passam à frente das bandeiras que esperam: não
/// se perde nenhum dos dois.
#[test]
fn accidents_do_not_hide_the_car_alongside() {
    // Um aviso espera no máximo pela frase que se está a dizer e pela do carro parado.
    const ESPERA: u64 = 4_000;
    let (mut lado, mut bandeiras) = (Vec::new(), Vec::new());
    for cena in cenas() {
        let m = corre(cena, Some(15_000));
        let sabe = verdade(&m, ESPERA);
        for e in entradas(&m.linha) {
            lado.extend(
                ouviu(&m.agora, &e)
                    .filter(|_| !ja_sabia(&m, &sabe, &e))
                    .map(|t| t - e.de),
            );
        }
        let fim = m.linha.last().unwrap().0;
        for (t, x) in &m.bandeiras.0 {
            match m.bandeiras.1.iter().find(|b| b.0 >= *t && b.1 == *x) {
                Some(b) => bandeiras.push(b.0 - t),
                // O último acidente pode não ter tido tempo.
                None => assert!(t + 12_000 > fim, "{x} de {t} não se disse"),
            }
        }
    }
    for (nome, v) in [("lado", &mut lado), ("bandeiras", &mut bandeiras)] {
        v.sort_unstable();
        let q = |p: usize| v[(v.len() - 1) * p / 100];
        println!(
            "espera, {nome}: mediana {} ms, 95 % {} ms, máxima {} ms ({})",
            q(50),
            q(95),
            q(100),
            v.len()
        );
    }
}
