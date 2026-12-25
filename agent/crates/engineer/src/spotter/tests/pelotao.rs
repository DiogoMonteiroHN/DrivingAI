//! Simulador de pelotão: quantas frases diz o spotter por volta, porquê, e se avisa sempre a
//! tempo. **Tudo sintético**: carros inventados a andar numa pista inventada, com um gerador de
//! números fixo (dá sempre o mesmo); nenhum número vem de sessões reais.
//!
//! As mesmas cenas passam pelas regras da app 0.2.2 ([`Antes`], uma cópia para comparar) e
//! pelas de agora ([`Spotter`]). As duas falam por uma voz com as durações das frases
//! gravadas, porque um aviso só conta quando o piloto o ouve.

use super::super::*;
use crate::arbiter::{Arbiter, Decision, DrivingState, MIN_GAP_MS, Message};
use crate::prefs::{DriverPrefs, Topic};
use crate::team::Specialist;
use std::collections::BTreeMap;

const PISTA_M: f32 = 4_500.0;
const DT: f32 = 1.0 / 60.0;

/// Gerador fixo (LCG): as cenas são sempre as mesmas.
struct Sorte(u32);

impl Sorte {
    /// Entre `a` e `b`.
    fn entre(&mut self, a: f32, b: f32) -> f32 {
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
    }
}

impl Cena {
    /// Um passo de simulação. `t`: segundos desde o início.
    fn anda(&mut self, t: f32) {
        let antes = self.carros.clone();
        let luta = self.nome == "luta longa";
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
    let me = poses[0];
    let mut out = [Vec::new(), Vec::new()];
    if speed(me.vel) < MIN_SPEED_MS {
        return out;
    }
    for (i, c) in poses.iter().enumerate().skip(1) {
        let r = [0, 1, 2].map(|k| c.pos[k] - me.pos[k]);
        let (along, lat) = (dot(r, me.forward), dot(r, me.right));
        if along.abs() < CAR_LENGTH_M && (SIDE_MIN_M..=SIDE_MAX_M).contains(&lat.abs()) {
            out[usize::from(lat > 0.0)].push(i);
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

struct Medida {
    voltas: f32,
    antes: Vec<(u64, &'static str)>,
    agora: Vec<(u64, &'static str)>,
    linha: Vec<(u64, AoLado)>,
}

fn corre(mut cena: Cena) -> Medida {
    let (mut velho, mut voz) = (Antes::default(), VozAntes::default());
    let (mut novo, mut arb, prefs) = (Spotter::new(), Arbiter::new(), DriverPrefs::default());
    let mut m = Medida {
        voltas: cena.voltas,
        antes: Vec::new(),
        agora: Vec::new(),
        linha: Vec::new(),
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
        novo.set_waiting(arb.critical_waiting(SIDE_KEY));
        for c in novo.on_motion(0, &poses, &laps, now) {
            arb.push(mensagem(&c, now), &prefs);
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
        if let Some(Decision::Say(x) | Decision::Interrupt(x)) = arb.poll(estado, &prefs) {
            let texto = PHRASES.iter().find(|p| p.0 == x.text).unwrap().0;
            ate = now + dura(texto);
            m.agora.push((now, texto));
        }
        m.linha.push((now, lados));
        t += DT;
    }
    m
}

fn mensagem(c: &SpotCall, now: u64) -> Message {
    Message::new(c.key, Topic::Safety, c.priority, c.text, now, c.ttl_ms)
        .by(Specialist::Spotter)
        .yielding(c.yields)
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

/// O piloto já sabia: o mesmo carro, do mesmo lado, já avisado há pouco e sem "Livre." pelo
/// meio (o silêncio quer dizer que continua lá).
fn ja_sabia(m: &Medida, e: &Entrada) -> bool {
    let ultima = m
        .agora
        .iter()
        .rfind(|(t, x)| *t < e.de && (cobre(x, e.lado) || liberta(x, e.lado)));
    let visto = m
        .linha
        .iter()
        .rfind(|(t, l)| *t < e.de && l[e.lado].contains(&e.carro))
        .map(|x| x.0);
    ultima.is_some_and(|(_, x)| cobre(x, e.lado))
        && visto.is_some_and(|v| e.de - v <= SAME_CAR_BACK_MS)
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
        let m = corre(cena);
        c.voltas += m.voltas;
        c.antes += m.antes.len();
        c.agora += m.agora.len();
        porque(&m, &mut motivos);
        for e in entradas(&m.linha) {
            c.entradas += 1;
            let (antes, agora) = (ouviu(&m.antes, &e), ouviu(&m.agora, &e));
            c.perdidos_antes += usize::from(antes.is_none());
            if agora.is_some() && (antes.is_none() || agora <= antes) {
                c.a_tempo += 1;
            } else if ja_sabia(&m, &e) {
                c.ja_sabia += 1;
            } else if agora.is_none() {
                c.perdidos += 1;
            } else {
                c.atrasados += 1;
            }
        }
    }
    (soma, motivos)
}

/// Os números do simulador (com `--nocapture`) e o que não pode falhar: pelo menos metade das
/// frases a menos e nenhum aviso de carro ao lado perdido ou atrasado.
#[test]
fn half_the_calls_and_no_warning_lost_or_late() {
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
    assert!(agora * 2 <= antes, "{agora} de {antes}");
}
