//! A corrida inteira, com o agente todo e as frases com a duração das gravações: quantas se ouvem de
//! cada especialista, e as regras que valem em todas as corridas (`docs/ENGENHEIRO-EM-CORRIDA.md`,
//! secção 11). **Tudo inventado:** a pista, os carros, os tempos, os consumos e os erros do piloto são os
//! do simulador do exemplo `corrida_24`; nada disto vem de uma corrida verdadeira.
//!
//! Os intervalos são os do desenho. Onde o código de hoje ainda não os cumpre, está o que ele dá, com o
//! do desenho ao lado e o passo que o traz: esse passo aperta-o.

use super::radio::dura;
use super::*;
use crate::conselheiros::{CHEGA, LEVANTAR, PLANO_VOLTA, SAIDA};
use crate::especialistas::{COMBUSTIVEL, DESGASTE, DISTANCIA, ELOGIO, STINT, TEMPERATURA};
use crate::extras_tests::simulador::{Corrida, Opcoes, PerfilErs, Vicio};
use drivingai_engineer::arbiter::REPLY_WAIT_MS;
use drivingai_engineer::car_health::{FUEL_REPEAT_LAPS, SAVE_FUEL};
use drivingai_engineer::energy::{MODE_EVERY, MODE_KEY, OVERTAKE_EVERY, OVERTAKE_KEY};
use drivingai_engineer::praise;
use drivingai_engineer::priorities::{
    ANNOUNCE_KEY, CONFIRM_KEY, MAX_PER_STINT, MAX_TOLD, SLIP_KEY,
};
use drivingai_engineer::race_follow::SC_PIT;
use drivingai_engineer::speech::corrida::{
    BOX_NESTA_VOLTA, PARAGEM_NO_JOGO, SEM_VOLTA_VALIDA, VER_PAINEL,
};
use drivingai_engineer::stint::{FUEL_EVERY_LAPS, GAP_EVERY_LAPS, REAR_TYRES};
use drivingai_engineer::voice_request::NOT_UNDERSTOOD;
use drivingai_engineer::{Detail, Lingua, speech};
use drivingai_telemetry_f1::{CarMotion, CarTelemetry, LapData, WeatherForecast};
use drivingai_voice::Library;
use std::collections::{BTreeSet, HashMap};
use std::ops::RangeInclusive;
use std::path::Path;

mod estragada;
mod paragens;

/// Soma de controlo (FNV-1a) de todos os datagramas de uma corrida, e quantos foram.
fn soma(o: Opcoes) -> (usize, u64) {
    let mut sim = Corrida::nova(o);
    let (mut n, mut h) = (0, 0xcbf2_9ce4_8422_2325_u64);
    let mut frame = Vec::new();
    while !sim.acabou() {
        frame.clear();
        sim.passo(&mut frame);
        if sim.acabou() {
            frame.push(sim.classificacao());
        }
        n += frame.len();
        for b in frame.iter().flatten() {
            h = (h ^ u64::from(*b)).wrapping_mul(0x0000_0100_0000_01b3);
        }
    }
    (n, h)
}

/// As duas somas foram feitas com o simulador como estava antes de ter as opções deste teste.
#[test]
fn without_the_new_options_the_simulator_sends_the_same_bytes() {
    let o = |pista_m, voltas, hz| Opcoes {
        pista_m,
        voltas,
        hz,
        ..Opcoes::default()
    };
    assert_eq!(
        soma(o(2_000, 4, 60.0)),
        (52_580, 15_209_898_664_892_020_724)
    );
    assert_eq!(
        soma(o(5_000, 2, 20.0)),
        (19_574, 16_941_233_774_015_635_151)
    );
}

/// Com [`Opcoes::completo`] e [`Opcoes::transito`]: o da frente anda sempre ao mesmo tempo do piloto, cada
/// carro olha para onde anda, o volante segue as curvas, e o Overtake e a janela são os que se pediram.
#[test]
fn the_new_options_do_what_they_say() {
    let mut sim = Corrida::nova(Opcoes {
        voltas: 4,
        transito: 0.7,
        janela: (4, 6),
        overtake_nas_voltas: vec![2],
        ..corrida()
    });
    // Quem acaba a corrida para, e o da frente acaba-a primeiro: a última volta não conta.
    while sim.onde(0).0 < 4 {
        sim.avancar(0.05);
        let (volta, d) = sim.onde(0);
        if volta < 2 {
            continue;
        }
        let falta = sim.ate_a_curva(0);
        for b in [
            sim.sessao(),
            sim.voltas(),
            sim.movimento(),
            sim.telemetria(),
            sim.telemetria_2(),
        ] {
            match parse(&b).unwrap() {
                Packet::Session(s) => assert_eq!(
                    (s.pit_stop_window_ideal_lap, s.pit_stop_window_latest_lap),
                    (4, 6)
                ),
                Packet::LapData(l) => {
                    let ms = l.cars[0].delta_to_car_in_front_ms;
                    assert!((680..=720).contains(&ms), "{ms} ms aos {d} m");
                    assert_eq!(l.cars[2].car_position, l.cars[0].car_position + 1);
                }
                Packet::Motion(m) => {
                    let c = &m.cars[0];
                    let [x, _, z] = c.world_velocity;
                    let v = x.hypot(z);
                    let em_frente = (x * c.forward_dir[0] + z * c.forward_dir[2]) / v;
                    let ao_lado = (x * c.right_dir[0] + z * c.right_dir[2]) / v;
                    assert!(em_frente > 0.999 && ao_lado.abs() < 0.001, "aos {d} m");
                }
                Packet::CarTelemetry(t) if falta < 5.0 => assert!(t.cars[0].steer > 0.2),
                Packet::CarTelemetry(t) if (70.0..200.0).contains(&falta) => {
                    assert!(t.cars[0].steer.abs() < 0.05, "{falta} m antes da curva");
                }
                Packet::CarTelemetry2(t) => {
                    let tem = volta == 2 && d > 1_500.0;
                    assert_eq!(t.cars[0].overtake_available, tem, "volta {volta}, {d} m");
                }
                _ => {}
            }
        }
    }
}

/// Pacotes por segundo com o relógio e com os pedais. Os outros vêm mais espaçados: chega para o que o
/// agente lê deles, e o teste é mais rápido.
const HZ: u32 = 15;
const VOLTAS: u8 = 22;

const LINGUAS: [(Lingua, &str); 4] = [
    (Lingua::PtPt, "pt-PT"),
    (Lingua::PtBr, "pt-BR"),
    (Lingua::EsEs, "es-ES"),
    (Lingua::EnGb, "en-GB"),
];

/// Os quatro fins de "Curva 8: mais três décimas. Travaste tarde.": sem o fim de uma causa, a frase dela não sai.
const CAUSAS: [&str; 4] = ["pass.late", "pass.early", "pass.slow", "pass.throttle"];

/// As gravações de uma língua, com o tempo que cada frase demora, como na app.
fn voz(id: &str) -> Recorded {
    voz_sem(id, &[])
}

/// O mesmo, como se os pedaços `faltam` ainda não estivessem gravados.
fn voz_sem(id: &str, faltam: &[&str]) -> Recorded {
    let pasta = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../voice");
    let lib = Library::load(&pasta.join(id)).unwrap();
    let ms = |d: Duration| d.as_millis() as u32;
    let mut pedacos: HashMap<String, (u32, u32)> = lib
        .durations()
        .map(|(i, dura, pausa)| (i.into(), (ms(dura), ms(pausa))))
        .collect();
    for i in faltam {
        assert!(pedacos.remove(*i).is_some(), "{id}: falta gravar {i}");
    }
    let pedacos = Arc::new(pedacos);
    let tem = pedacos.clone();
    Recorded::new(move |t| {
        speech::pieces(t).is_some_and(|ids| ids.iter().all(|i| tem.contains_key(i)))
    })
    .with_ms(move |t| {
        let ids = speech::pieces(t)?;
        let mut total = 0;
        for (k, i) in ids.iter().enumerate() {
            let (dura, pausa) = pedacos.get(i)?;
            total += dura + if k + 1 < ids.len() { *pausa } else { 0 };
        }
        Some(total)
    })
}

/// Uma frase que se ouviu.
struct Dita {
    volta: u8,
    de_ms: u64,
    ate_ms: u64,
    paragens: u8,
    m: Message,
}

impl Dita {
    /// Segurança e regras: carros ao lado, bandeiras, penalizações e chuva.
    fn aviso(&self) -> bool {
        self.m.priority <= Priority::High && self.m.topic.mandatory() && !self.m.is_reply()
    }

    fn pode_esperar(&self) -> bool {
        self.m.priority > Priority::High && !self.m.topic.mandatory() && !self.m.is_reply()
    }

    /// Um aviso cortou-a a meio: ainda não se ouviu.
    fn cortada(&self) -> bool {
        self.ate_ms < self.de_ms + u64::from(self.m.ms)
    }

    /// Foi cortada por um aviso e diz-se do princípio: é a mesma frase.
    fn outra_vez(&self) -> bool {
        self.m.is_repeat()
    }

    /// Conta para as frases da volta. "Janela de paragem aberta." diz-se uma vez por corrida, "Paramos na volta
    /// N." e "Volta de saída" uma vez por paragem, e não contam.
    fn gasta_a_volta(&self) -> bool {
        self.pode_esperar()
            && !self.outra_vez()
            && ![PLANO_JANELA, PLANO_VOLTA, SAIDA].contains(&self.m.key.as_str())
    }
}

/// Um engenheiro a ouvir a corrida, numa língua e com um nível de conversa.
struct Ouvinte {
    nome: &'static str,
    lingua: usize,
    p: Pipeline,
    /// O que este jogo não diz. `false`: o pacote não vem.
    jogo: fn(&mut Packet) -> bool,
    ditas: Vec<Dita>,
    /// O que se diz depois da corrida.
    resumo: Vec<String>,
}

impl Ouvinte {
    fn novo(nome: &'static str, lingua: usize, detail: Detail) -> Self {
        let mut p = Pipeline::new(LiveHub::new(), DriverPrefs::default(), 1);
        p.prefs_mut().detail = detail;
        p.set_language(LINGUAS[lingua].0, Arc::new(|_| None));
        p.set_recorded(voz(LINGUAS[lingua].1));
        Self {
            nome,
            lingua,
            p,
            jogo: |_| true,
            ditas: Vec::new(),
            resumo: Vec::new(),
        }
    }

    /// Sem conselheiros: o piloto calou todos os temas que se podem calar.
    fn so_avisos(lingua: usize) -> Self {
        let mut o = Self::novo("só avisos", lingua, Detail::Normal);
        for t in Topic::ALL {
            o.p.prefs_mut().mute(t);
        }
        o
    }

    fn ouve(&mut self, pk: &Packet, now_ms: u64) {
        for x in self.p.on_packet(pk, now_ms) {
            let (m, corta) = match x {
                Decision::Say(m) => (m, false),
                Decision::Interrupt(m) => (m, true),
            };
            if let Some(antes) = self.ditas.last_mut().filter(|_| corta) {
                antes.ate_ms = antes.ate_ms.min(now_ms);
            }
            self.ditas.push(Dita {
                volta: self.p.corrida.lap,
                de_ms: now_ms,
                ate_ms: now_ms + u64::from(m.ms),
                paragens: self.p.corrida.pit_stops,
                m,
            });
        }
    }

    /// Frases ouvidas deste especialista, pelo painel da equipa.
    fn de(&self, quem: Specialist) -> u32 {
        let r = self.p.arbiter.team_summary();
        r.iter().filter(|t| t.who == quem).map(|t| t.said).sum()
    }

    fn disse(&self, isto: &str) -> bool {
        self.ditas.iter().any(|d| d.m.text.contains(isto))
    }

    /// Quantas vezes se ouviu até ao fim uma frase com esta chave.
    fn vezes(&self, chave: &str) -> usize {
        let ditas = self.ditas.iter().filter(|d| !d.cortada());
        ditas.filter(|d| d.m.key == chave).count()
    }

    /// Quantas vezes se disse onde levantar o pé.
    fn levantar(&self) -> usize {
        self.ditas.iter().filter(|d| d.m.key == LEVANTAR).count()
    }

    /// O resumo diz que se levou combustível a mais?
    fn sobrou(&self) -> bool {
        let isto = ["Sobraram", "Sobraram", "Han sobrado", "fuel left"][self.lingua];
        self.resumo.iter().any(|t| t.contains(isto))
    }

    /// O que ele ouviu por ter pedido, com o lembrete da paragem.
    fn respostas(&self) -> Vec<&str> {
        let r = self.ditas.iter().filter(|d| d.m.is_reply());
        r.map(|d| d.m.text.as_str()).collect()
    }

    /// O que se ouviu, para as mensagens de erro.
    fn guiao(&self) -> String {
        let mut s = format!("{} ({}):\n", self.nome, LINGUAS[self.lingua].1);
        for d in &self.ditas {
            let (de, ate) = (d.de_ms as f64 / 1e3, d.ate_ms as f64 / 1e3);
            let (p, t, k) = (d.m.priority, &d.m.text, &d.m.key);
            s += &format!("volta {:2} {de:8.2}-{ate:.2} s {p:?} {t} [{k}]\n", d.volta);
        }
        s
    }
}

/// O que o piloto diz ao rádio, pela ordem de [`LINGUAS`].
type Fala = [&'static str; 4];
const BOX: Fala = ["box", "box", "box", "box"];
const Q_MELHOR: Fala = ["melhor volta", "melhor volta", "mejor vuelta", "best lap"];
const Q_ULTIMA: Fala = ["última volta", "última volta", "última vuelta", "last lap"];
const Q_COMBUSTIVEL: Fala = [
    "quanto combustível tenho",
    "quanto combustível tenho",
    "cuánto combustible tengo",
    "how much fuel do I have",
];
const Q_PNEUS: Fala = [
    "como estão os pneus",
    "como estão os pneus",
    "cómo están los neumáticos",
    "how are the tyres",
];
const Q_BATERIA: Fala = [
    "como está a bateria",
    "como está a bateria",
    "cómo está la batería",
    "how is the battery",
];
const Q_PARAGEM: Fala = [
    "quando paramos",
    "quando paramos",
    "cuándo paramos",
    "when do we stop",
];
const Q_FRENTE: Fala = [
    "a quanto está o carro da frente",
    "a quanto está o carro da frente",
    "a cuánto está el coche de delante",
    "how far is the car ahead",
];
const Q_TRAS: Fala = [
    "a quanto está o carro de trás",
    "a quanto está o carro de trás",
    "a cuánto está el coche de detrás",
    "how far is the car behind",
];

/// Uma corrida inventada.
struct Cena {
    o: Opcoes,
    /// O que o piloto diz ao rádio, e onde: a volta e os metros.
    diz: Vec<(u8, f64, Fala)>,
    /// Começa a chover nesta volta (0: não chove).
    chove: u8,
    /// O jogo muda a janela de paragem no princípio destas voltas.
    janelas: Vec<(u8, (u8, u8))>,
}

/// O que se passou em pista, igual para todos os ouvintes.
#[derive(Default)]
struct Pista {
    /// Quando o piloto começou a travar para uma curva (ms).
    travagens: Vec<u64>,
    /// Do princípio ao fim do Safety Car (ms).
    neutra: Option<(u64, u64)>,
}

impl Cena {
    fn corre(&self, ouvintes: &mut [Ouvinte]) -> Pista {
        let mut sim = Corrida::nova(self.o.clone());
        let mut pista = Pista::default();
        let (mut k, mut luzes, mut a_travar) = (0u32, false, false);
        let mut diz = self.diz.clone();
        while !sim.acabou() {
            sim.avancar(1.0 / f64::from(HZ));
            k += 1;
            let now = (sim.t * 1_000.0) as u64;
            let (volta, d) = sim.onde(0);
            if let Some(&(_, j)) = self.janelas.iter().rfind(|(v, _)| *v <= volta) {
                sim.o.janela = j;
            }
            let mut frame = Vec::with_capacity(9);
            if !luzes && sim.t >= 5.0 {
                luzes = true;
                frame.push(sim.evento(b"LGOT"));
            }
            if k.is_multiple_of(2) {
                frame.push(sim.movimento());
            }
            if k % 8 == 1 {
                frame.push(sim.sessao());
            }
            frame.push(sim.voltas());
            if k % 100 == 1 {
                frame.push(sim.participantes());
            }
            frame.push(sim.telemetria());
            if k % 3 == 1 {
                frame.push(sim.estado());
                frame.push(sim.telemetria_2());
            }
            if k % 10 == 1 {
                frame.push(sim.danos());
            }
            for b in frame {
                let mut pk = parse(&b).unwrap();
                if let Packet::CarTelemetry(t) = &pk {
                    let antes = std::mem::replace(&mut a_travar, t.cars[0].brake > 0.1);
                    if a_travar && !antes && sim.ate_a_curva(0) < 150.0 {
                        pista.travagens.push(now);
                    }
                }
                avisos(volta, d, &mut pk);
                if let Packet::Session(s) = &mut pk
                    && (1..=volta).contains(&self.chove)
                {
                    s.weather = 3;
                }
                for o in ouvintes.iter_mut() {
                    let mut dele = pk.clone();
                    if (o.jogo)(&mut dele) {
                        o.ouve(&dele, now);
                    }
                }
            }
            if sim.neutralizada() {
                pista.neutra.get_or_insert((now, now)).1 = now;
            }
            if let Some(&(v, m, fala)) = diz.first()
                && (volta, d) >= (v, m)
            {
                diz.remove(0);
                for o in ouvintes.iter_mut() {
                    let r = o.p.on_driver_said(fala[o.lingua], now);
                    let r = r.filter(|r| r != NOT_UNDERSTOOD);
                    assert!(r.is_some(), "{fala:?} sem resposta\n{}", o.guiao());
                }
            }
        }
        assert!(diz.is_empty() && !pista.travagens.is_empty());
        let fim = parse(&sim.evento(b"SEND")).unwrap();
        for o in ouvintes {
            o.ouve(&fim, (sim.t * 1_000.0) as u64);
            o.resumo = o.p.take_end_summary();
        }
        pista
    }
}

/// O que há em todas as corridas: dois avisos de limites de pista, uma penalização, a previsão de
/// chuva e, por uns segundos, um carro ao lado do piloto. Uns calham quando a equipa está a falar (logo
/// a seguir à meta), outros não. Depois da paragem, os pneus novos saem frios.
fn avisos(volta: u8, d: f64, pk: &mut Packet) {
    let ja = |v: u8, m: f64| (volta, d) >= (v, m);
    match pk {
        Packet::LapData(l) => {
            l.cars[0].corner_cutting_warnings = u8::from(ja(4, 60.0)) + u8::from(ja(9, 2_800.0));
            l.cars[0].penalties_s = if ja(7, 60.0) { 5 } else { 0 };
        }
        Packet::CarTelemetry(t) => {
            let frios = volta == PARA + 1 && d < 1_500.0;
            t.cars[0].tyres_inner_temperature = [if frios { 60 } else { 90 }; 4];
        }
        Packet::Session(s) if ja(15, 60.0) => s.weather_forecast.push(WeatherForecast {
            session_type: s.session_type,
            time_offset_min: 10,
            weather: 3,
            track_temperature: 30,
            track_temperature_change: 2,
            air_temperature: 22,
            air_temperature_change: 2,
            rain_percentage: 80,
        }),
        Packet::Motion(m) if ja(10, 2_650.0) && !ja(10, 2_950.0) => {
            let eu = m.cars[0];
            let ao_lado = |k: usize| eu.world_position[k] + 3.0 * eu.right_dir[k];
            m.cars[3] = CarMotion {
                world_position: [ao_lado(0), ao_lado(1), ao_lado(2)],
                ..eu
            };
        }
        _ => {}
    }
}

/// O número da curva de que uma frase fala.
fn curva(texto: &str) -> Option<u8> {
    let (_, resto) = texto.split_once("urva ")?;
    let n: String = resto.chars().take_while(char::is_ascii_digit).collect();
    n.parse().ok()
}

/// A curva de que uma frase fala, e o que manda fazer lá: (curva, coisa, mais ou menos). A mesma coisa
/// com sinais diferentes são ordens opostas.
fn ordem(texto: &str) -> Option<(u8, &'static str, bool)> {
    let tem = |x: &str| texto.contains(x);
    let (coisa, mais) = if tem("acelera ") {
        ("acelerador", !tem("mais tarde") && !tem("suavidade"))
    } else if tem("trava ") {
        ("entrada", tem("mais tarde"))
    } else if tem("mais velocidade") || tem("evanta o pé") {
        ("entrada", tem("mais velocidade"))
    } else {
        return None;
    };
    Some((curva(texto)?, coisa, mais))
}

#[test]
fn opposite_orders_are_recognised() {
    let o = |t: &str| ordem(t);
    assert_eq!(
        o("Curva 5: acelera a fundo 35 metros mais cedo."),
        Some((5, "acelerador", true))
    );
    for t in [
        "A seguir, curva 5: acelera um pouco mais tarde.",
        "A seguir, curva 5: acelera com suavidade à saída.",
    ] {
        assert_eq!(o(t), Some((5, "acelerador", false)), "{t}");
    }
    for (t, mais) in [
        ("Curva 12: trava 15 metros mais tarde.", true),
        ("Curva 12: leva mais velocidade.", true),
        ("Curva 12: trava 10 metros mais cedo.", false),
        ("Levanta o pé antes da curva 12.", false),
    ] {
        assert_eq!(o(t), Some((12, "entrada", mais)), "{t}");
    }
    assert_eq!(o(SAVE_FUEL), None);
    assert_eq!(o("Onde perdeste mais tempo foi na curva 3."), None);
}

/// De quantas em quantas voltas, no mínimo, se pode ouvir outra vez a mesma coisa; `None`: uma vez por
/// jogo de pneus. As frases que só mudam no número são a mesma coisa.
fn intervalo(m: &Message) -> (String, Option<u8>) {
    const NUNCA_MAIS: Option<u8> = Some(u8::MAX);
    match m.key.as_str() {
        k if m.text == SAVE_FUEL => (k.to_string() + ".poupa", Some(FUEL_REPEAT_LAPS)),
        k @ COMBUSTIVEL => (k.into(), Some(FUEL_EVERY_LAPS)),
        k @ DISTANCIA => (k.into(), Some(GAP_EVERY_LAPS)),
        k @ ELOGIO => (k.into(), Some(praise::EVERY_LAPS)),
        k @ OVERTAKE_KEY => (k.into(), Some(OVERTAKE_EVERY)),
        k @ MODE_KEY => (k.into(), Some(MODE_EVERY)),
        // Quantas voltas o depósito dá, quando passa a chegar: as leituras contam a partir daí.
        CHEGA => (COMBUSTIVEL.into(), Some(1)),
        // Cada curva uma vez, enquanto faltar combustível: nestas corridas falta sempre ou nunca.
        LEVANTAR => (m.text.clone(), NUNCA_MAIS),
        STINT | DESGASTE | SAIDA => (m.text.clone(), None),
        // Uma prioridade é do stint: depois da paragem os pneus são outros e pode voltar a ser a mesma.
        ANNOUNCE_KEY | CONFIRM_KEY => (m.text.clone(), None),
        // O que uma curva acabou de custar: a mesma curva só passadas cinco voltas.
        SLIP_KEY => (m.text.split(':').next().unwrap_or_default().into(), Some(5)),
        // O conselho diz-se outra vez na volta seguinte se não melhorou. Quantas ao todo, vê-se na 8.
        k if k.starts_with(CORNER_KEY) => (k.into(), Some(1)),
        _ => (m.text.clone(), NUNCA_MAIS),
    }
}

/// As nove regras de todas as corridas, em todas as línguas. `sem`: a mesma corrida, sem conselheiros.
fn regras(o: &mut Ouvinte, sem: &Ouvinte, pista: &Pista) {
    let guiao = o.guiao();
    // 1. Tantas frases por volta, no máximo, como o piloto pediu.
    let max = match o.p.prefs().detail {
        Detail::Minimal => 1,
        Detail::Normal => 3,
        Detail::Full => 5,
    };
    for v in 1..=VOLTAS {
        let n = o.ditas.iter().filter(|d| d.volta == v && d.gasta_a_volta());
        assert!(n.count() <= max, "volta {v}\n{guiao}");
    }
    // 2. Nada que possa esperar está a tocar quando começa uma travagem. Exceção: a resposta que já
    //    esperou 20 s por uma reta onde coubesse. ⚠️ O que é de um tema obrigatório sai logo, mesmo em
    //    cima da travagem e mesmo que seja só um conselho ("Com esta chuva, trava mais cedo.").
    for d in &o.ditas {
        let esperou = d.de_ms - d.m.created_ms >= REPLY_WAIT_MS;
        // A ordem de parar, por iniciativa do engenheiro, espera até 10 s por um sítio onde caiba.
        let ordem = d.m.key == crate::pedidos::BOX && !d.m.is_reply();
        let ordem = ordem && d.de_ms - d.m.created_ms < 10_000;
        if d.pode_esperar() || ordem || d.m.is_reply() && !esperou {
            let a_tocar = |t: &&u64| d.de_ms < **t && **t < d.ate_ms;
            let mau = pista.travagens.iter().find(a_tocar);
            assert!(mau.is_none(), "{} a travar aos {mau:?}\n{guiao}", d.m.text);
        }
    }
    // 3. Os avisos de segurança, a penalização, os limites e a chuva são os mesmos, no mesmo instante:
    //    cortam a frase que estiver a tocar. Nunca esperam pela travagem nem pela vez.
    let avisos = |x: &Ouvinte| -> Vec<(Priority, String, u64)> {
        let a = x.ditas.iter().filter(|d| d.aviso());
        a.map(|d| (d.m.priority, d.m.text.clone(), d.de_ms))
            .collect()
    };
    assert_eq!(avisos(o), avisos(sem), "{guiao}");
    // 4. O que está em sombra mede-se e não se diz.
    for l in o.p.take_shadow() {
        let ditas = o.ditas.iter().filter(|d| d.volta == l.lap);
        let mut iguais = ditas.filter(|d| d.m.text == l.would_say);
        assert!(iguais.next().is_none(), "{l:?}\n{guiao}");
    }
    // 5. Tudo o que se disse está gravado, nas quatro línguas.
    for (_, id) in LINGUAS {
        let v = voz(id);
        for d in &o.ditas {
            assert!(v.can_say(&d.m.text), "{id}: {}", d.m.text);
        }
    }
    // 6. O que se repete respeita o seu intervalo.
    let mut ultima: HashMap<String, (u8, u8)> = HashMap::new();
    let primeiras = || o.ditas.iter().filter(|d| !d.outra_vez());
    let ouvidas = o.ditas.iter().filter(|d| !d.cortada());
    for d in ouvidas.filter(|d| d.pode_esperar()) {
        let (que, voltas) = intervalo(&d.m);
        if let Some((v, paragens)) = ultima.insert(que, (d.volta, d.paragens)) {
            let pode = match voltas {
                Some(n) => d.volta >= v.saturating_add(n),
                None => d.paragens > paragens,
            };
            assert!(pode, "volta {}: {}\n{guiao}", d.volta, d.m.text);
        }
    }
    // 7. Nunca duas ordens opostas na mesma curva em duas voltas seguidas.
    let ordens = o
        .ditas
        .iter()
        .filter_map(|d| Some((d.volta, ordem(&d.m.text)?)));
    let ordens: Vec<_> = ordens.collect();
    for (i, (v, a)) in ordens.iter().enumerate() {
        let opostas =
            |(w, b): &&(u8, (u8, &str, bool))| w - v <= 1 && (a.0, a.1) == (b.0, b.1) && a.2 != b.2;
        let mau = ordens[i..].iter().find(opostas);
        assert!(mau.is_none(), "curva {} na volta {v}\n{guiao}", a.0);
    }
    // 8. Em cada jogo de pneus fala-se de duas curvas, no máximo, e duas vezes de cada uma. Só na reta
    //    antes dela, ou na anterior; nunca nas duas últimas voltas.
    let mut faladas: HashMap<u8, HashMap<&str, u8>> = HashMap::new();
    let fim = o.p.corrida.total_laps;
    for d in primeiras().filter(|d| d.m.key.starts_with(CORNER_KEY)) {
        *faladas
            .entry(d.paragens)
            .or_default()
            .entry(&d.m.key)
            .or_default() += 1;
        assert!(fim == 0 || d.volta + 2 <= fim, "volta {}\n{guiao}", d.volta);
    }
    for curvas in faladas.values() {
        assert!(curvas.len() <= usize::from(MAX_PER_STINT), "{guiao}");
        assert!(curvas.values().all(|n| *n <= MAX_TOLD), "{guiao}");
    }
    // 9. O que uma curva acabou de custar: no máximo oito vezes por corrida e uma por volta, e nunca com o
    //    último lugar das frases da volta. Nada nas duas últimas voltas.
    let passagens = || primeiras().filter(|d| d.m.key == SLIP_KEY);
    assert!(passagens().count() <= 8, "{guiao}");
    let voltas: BTreeSet<u8> = passagens().map(|d| d.volta).collect();
    assert_eq!(voltas.len(), passagens().count(), "{guiao}");
    for d in passagens() {
        let antes = o.ditas.iter().take_while(|x| x.de_ms < d.de_ms);
        let antes = antes.filter(|x| x.volta == d.volta && x.gasta_a_volta());
        assert!(antes.count() + 1 < max, "volta {}\n{guiao}", d.volta);
        assert_eq!(d.m.priority, Priority::Low);
        assert!(fim == 0 || d.volta + 2 <= fim, "volta {}\n{guiao}", d.volta);
        // Onde se mandou levantar o pé (nestas corridas a ordem fica até ao fim), quem fez perder tempo foi a
        // ordem.
        let aqui = |x: &&Dita| x.m.key == LEVANTAR && curva(&x.m.text) == curva(&d.m.text);
        let mandou = o.ditas.iter().take_while(|x| x.de_ms < d.de_ms).find(aqui);
        assert!(mandou.is_none(), "volta {}\n{guiao}", d.volta);
    }
}

/// Quantas frases se ouviram de cada um, na corrida toda. O combustível é da voz da Energia.
struct Colunas {
    performance: RangeInclusive<u32>,
    energia: RangeInclusive<u32>,
    pneus: RangeInclusive<u32>,
    estratega: RangeInclusive<u32>,
    total: RangeInclusive<u32>,
}

impl Colunas {
    fn confere(&self, o: &Ouvinte) {
        use Specialist::{Energy, Performance, Strategist, Tyres};
        let ditas = [Performance, Energy, Tyres, Strategist].map(|q| o.de(q));
        let total = ditas.iter().sum();
        let cabe = self.performance.contains(&ditas[0])
            && self.energia.contains(&ditas[1])
            && self.pneus.contains(&ditas[2])
            && self.estratega.contains(&ditas[3])
            && self.total.contains(&total);
        assert!(cabe, "{ditas:?}, {total} ao todo\n{}", o.guiao());
    }
}

/// O piloto e três carros: um foge, os outros dois ficam para trás. Tudo em ordem no carro.
fn corrida() -> Opcoes {
    let mut ritmo = [0.94; 24];
    (ritmo[0], ritmo[1]) = (0.98, 1.0);
    Opcoes {
        voltas: VOLTAS,
        em_pista: 4,
        humanos: Vec::new(),
        paragens: vec![(0, 13), (1, 12), (2, 14), (3, 13)],
        desistencias: Vec::new(),
        ritmo,
        janela: (12, 15),
        ers: PerfilErs::Equilibrado,
        combustivel_kg: 1.6 * 23.5,
        gasto_kg: 1.6,
        desgaste: [1.5; 4],
        completo: true,
        ..Opcoes::default()
    }
}

/// Trava longe na curva 1 e acelera tarde na 7. (Na reta antes da 5 a frase do acelerador não
/// cabe: essa diz-se à saída.)
fn com_vicios() -> Vec<(u8, Vicio)> {
    vec![(1, Vicio::TravaAntes(30)), (7, Vicio::AceleraTarde)]
}

/// A volta em que o piloto para, em [`corrida`]: pede-o logo no princípio dela.
const PARA: u8 = 13;

/// Dá esta corrida a todos e confere as regras. Pelo meio o piloto faz três perguntas e pede para parar:
/// ouve as quatro respostas, e o lembrete. O último ouvinte é quem a segue sem conselheiros.
fn corre(o: Opcoes, ouvintes: Vec<Ouvinte>) -> (Vec<Ouvinte>, Pista) {
    corre_com_chuva(o, 0, ouvintes)
}

fn corre_com_chuva(o: Opcoes, chove: u8, mut ouvintes: Vec<Ouvinte>) -> (Vec<Ouvinte>, Pista) {
    // Um número de voltas quer dizer que chega ao fim: se não chega ouve a ordem ou, por pouco, vai ver ao ecrã.
    let chega = o.combustivel_kg >= o.gasto_kg * f32::from(o.voltas);
    let cena = Cena {
        o,
        diz: vec![
            (6, 2_100.0, Q_COMBUSTIVEL),
            (9, 330.0, Q_PARAGEM),
            (PARA, 330.0, BOX),
            (17, 330.0, Q_MELHOR),
        ],
        chove,
        janelas: Vec::new(),
    };
    let pista = cena.corre(&mut ouvintes);
    let sem = ouvintes.pop().unwrap();
    for o in &mut ouvintes {
        regras(o, &sem, &pista);
        na_volta_da_paragem(o);
        let guiao = o.guiao();
        let r = o.respostas();
        let [combustivel, paragem, pedido, lembrete, melhor] = r[..] else {
            panic!("{r:?}\n{guiao}");
        };
        let numero = combustivel.starts_with("Tens combustível para mais ");
        assert!(
            numero == chega && (chega || [SAVE_FUEL, VER_PAINEL].contains(&combustivel)),
            "{guiao}"
        );
        assert_eq!(paragem, "Paramos na volta 12.", "{guiao}");
        assert_eq!(
            (pedido, lembrete),
            (PARAGEM_NO_JOGO, BOX_NESTA_VOLTA),
            "{guiao}"
        );
        assert!(
            melhor.starts_with("A tua melhor volta foi a volta "),
            "{guiao}"
        );
    }
    (ouvintes, pista)
}

/// O engenheiro chama-o na volta ideal, e o piloto só para na seguinte. O lembrete do que ele pediu sai uma vez,
/// na volta certa e uns segundos depois do pedido. Na volta ideal, e do pedido até às boxes, não há conselhos de
/// ritmo nem de pneus, nem onde levantar o pé. Depois delas, "Volta de saída".
fn na_volta_da_paragem(o: &Ouvinte) {
    let guiao = o.guiao();
    let dita = |t: &str| {
        let mut d = o.ditas.iter().filter(|d| d.m.text == t);
        let uma = d
            .next()
            .unwrap_or_else(|| panic!("{t} não se ouviu\n{guiao}"));
        assert!(d.next().is_none(), "{t} duas vezes\n{guiao}");
        uma
    };
    let pedido = dita(PARAGEM_NO_JOGO);
    let box_: Vec<&Dita> = o
        .ditas
        .iter()
        .filter(|d| d.m.text == BOX_NESTA_VOLTA)
        .collect();
    let [ordem, lembrete] = box_[..] else {
        panic!("{} vezes\n{guiao}", box_.len());
    };
    assert_eq!((ordem.volta, ordem.m.is_reply()), (PARA - 1, false));
    assert_eq!((pedido.volta, lembrete.volta), (PARA, PARA), "{guiao}");
    assert!(
        lembrete.m.created_ms >= pedido.m.created_ms + 20_000,
        "{guiao}"
    );
    let calados = [
        ANNOUNCE_KEY,
        SLIP_KEY,
        STINT,
        DESGASTE,
        TEMPERATURA,
        LEVANTAR,
    ];
    let mau = o.ditas.iter().find(|d| {
        let conselho = d.m.key.starts_with(CORNER_KEY) || calados.contains(&d.m.key.as_str());
        let na_volta = d.volta == PARA && d.paragens == 0 && d.de_ms > pedido.m.created_ms;
        conselho && (na_volta || d.volta == PARA - 1)
    });
    assert!(mau.is_none(), "{}\n{guiao}", mau.unwrap().m.text);
    let saida = o.ditas.iter().filter(|d| d.m.key == SAIDA);
    let saida: Vec<u8> = saida.map(|d| d.volta).collect();
    assert_eq!(saida, [PARA + 1], "{guiao}");
}

/// Dois erros, falta de combustível, a traseira a gastar mais, Overtake em quatro voltas e o modo de
/// ataque esquecido de uma volta para a outra. Nas quatro línguas e nos três níveis de conversa.
#[test]
fn a_race_with_everything_to_say() {
    let o = Opcoes {
        vicios: com_vicios(),
        ers: PerfilErs::ModoEsquecido(8),
        overtake_nas_voltas: vec![4, 9, 14, 18],
        combustivel_kg: 1.6 * 21.5,
        desgaste: [4.0, 4.0, 2.6, 2.6],
        ..corrida()
    };
    let (o, _) = corre(
        o,
        vec![
            Ouvinte::novo("normal", 0, Detail::Normal),
            Ouvinte::novo("normal", 3, Detail::Normal),
            Ouvinte::novo("só o essencial", 1, Detail::Minimal),
            Ouvinte::novo("mais detalhe", 2, Detail::Full),
            Ouvinte::so_avisos(0),
        ],
    );
    let c = Colunas {
        performance: 2..=10,
        // Combustível: a frase geral de três em três voltas são 6; onde levantar o pé, mais três. O resto é a
        // bateria: o Overtake em três ou quatro das voltas em que abre, e o modo.
        energia: 10..=17,
        // A traseira, poupar, a volta de saída e a traseira outra vez.
        pneus: 2..=5,
        estratega: 2..=6,
        total: 14..=28,
    };
    // A tabela do desenho é a da conversa normal.
    for o in &o[..2] {
        c.confere(o);
        assert_eq!(o.levantar(), 3, "{}", o.guiao());
        // Abre em quatro voltas, uma delas a de saída das boxes.
        assert!((3..=4).contains(&o.vezes(OVERTAKE_KEY)), "{}", o.guiao());
        assert_eq!(o.vezes(MODE_KEY), 1, "{}", o.guiao());
        let modo = o.ditas.iter().find(|d| d.m.key == MODE_KEY).unwrap();
        assert!((8..=9).contains(&modo.volta), "{}", o.guiao());
    }
    // "Só o essencial" não é ensinado curva a curva.
    assert_eq!(o[2].levantar(), 0, "{}", o[2].guiao());
    assert!(o.iter().all(|o| !o.sobrou()), "{:?}", o[0].resumo);
}

/// Passa a curva 3 devagar e falta-lhe pouco combustível. Quem ouviu "leva mais velocidade" na 3 não ouve
/// "levanta o pé" antes dela nem nessa volta nem na seguinte (é a regra 7): levanta-se noutra curva.
#[test]
fn a_slow_corner_is_never_asked_both_ways() {
    let o = Opcoes {
        vicios: vec![(3, Vicio::Devagar)],
        combustivel_kg: 1.6 * 21.8,
        ..corrida()
    };
    let (o, _) = corre(
        o,
        vec![
            Ouvinte::novo("normal", 0, Detail::Normal),
            Ouvinte::so_avisos(0),
        ],
    );
    let guiao = o[0].guiao();
    assert!(o[0].disse("curva 3: leva mais velocidade"), "{guiao}");
    assert!(o[0].levantar() > 0, "{guiao}");
}

/// Sem erros e com tudo em ordem no carro.
#[test]
fn a_clean_race() {
    let (o, _) = corre(
        corrida(),
        vec![
            Ouvinte::novo("normal", 1, Detail::Normal),
            Ouvinte::so_avisos(1),
        ],
    );
    let c = Colunas {
        performance: 0..=3,
        energia: 1..=3,
        // Estão bem, uma vez em cada jogo, e a volta de saída.
        pneus: 2..=4,
        estratega: 2..=6,
        total: 6..=14,
    };
    c.confere(&o[0]);
    // Pneus que chegam ao fim: diz-se, uma vez por jogo. O combustível chega: leitura a meio e no fim.
    let bem = o[0].ditas.iter().filter(|d| d.m.key == STINT).count();
    assert!((1..=2).contains(&bem), "{}", o[0].guiao());
    assert_eq!(o[0].levantar(), 0, "{}", o[0].guiao());
    assert!(
        !o[0].sobrou(),
        "volta e meia não é a mais: {:?}",
        o[0].resumo
    );
}

/// Os mesmos erros, sempre com um carro 0,7 s à frente e outro atrás.
#[test]
fn a_race_in_traffic() {
    let o = Opcoes {
        vicios: com_vicios(),
        overtake_nas_voltas: vec![4, 9, 14, 18],
        combustivel_kg: 1.6 * 21.5,
        transito: 0.7,
        ..corrida()
    };
    let (o, _) = corre(
        o,
        vec![
            Ouvinte::novo("normal", 2, Detail::Normal),
            Ouvinte::so_avisos(2),
        ],
    );
    let c = Colunas {
        performance: 0..=0,
        // A frase geral do combustível, de três em três voltas, e o Overtake: nunca onde levantar o pé, nem
        // quantas voltas tem.
        energia: 7..=12,
        pneus: 2..=4,
        // As distâncias, a janela e o lembrete da paragem que ele pediu.
        estratega: 3..=7,
        total: 14..=22,
    };
    c.confere(&o[0]);
    assert_eq!(o[0].levantar(), 0, "{}", o[0].guiao());
    assert!(
        (3..=4).contains(&o[0].vezes(OVERTAKE_KEY)),
        "{}",
        o[0].guiao()
    );
    assert_eq!(o[0].vezes(MODE_KEY), 0, "{}", o[0].guiao());
    assert!(!o[0].disse("trava "), "{}", o[0].guiao());
}

/// A bateria nunca chega ao fim da reta, e sobram quatro voltas de combustível.
#[test]
fn a_race_with_an_empty_battery_and_fuel_to_spare() {
    let o = Opcoes {
        ers: PerfilErs::Vazia,
        overtake_nas_voltas: vec![4, 9, 14, 18],
        combustivel_kg: 1.6 * 26.0,
        ..corrida()
    };
    let (o, _) = corre(
        o,
        vec![
            Ouvinte::novo("normal", 3, Detail::Normal),
            Ouvinte::so_avisos(3),
        ],
    );
    let c = Colunas {
        performance: 0..=3,
        energia: 1..=3,
        pneus: 2..=4,
        estratega: 2..=6,
        total: 6..=14,
    };
    c.confere(&o[0]);
    assert!(!o[0].disse("Overtake"), "{}", o[0].guiao());
    // "Bateria baixa" fica em sombra: nem uma vez, com a meta sempre passada quase sem ela.
    assert!(!o[0].disse("Bateria"), "{}", o[0].guiao());
    // O combustível que sobrou diz-se depois da corrida, e nunca em pista. A bateria também, só o que se mediu.
    let r = &o[0].resumo;
    let metas = "You crossed the line with less than 15% battery on 22 of 22 laps.";
    assert!(r.iter().any(|t| t == metas), "{r:?}");
    let reta = "You ran out of battery at the end of the straight into Turn ";
    assert_eq!(r.iter().filter(|t| t.starts_with(reta)).count(), 1, "{r:?}");
    let sobrou =
        "You finished with 4.0 laps of fuel left. For a race like this you can carry 3 laps less.";
    assert!(r.iter().any(|t| t == sobrou), "{r:?}");
    assert!(!o[0].disse("fuel left"), "{}", o[0].guiao());
}

/// Os outros testes não dão a estas frases menos tempo do que elas demoram.
#[test]
fn the_short_tests_give_these_phrases_their_real_time() {
    for (_, id) in LINGUAS {
        let voz = voz(id);
        for curva in 1..=3 {
            for decimas in [
                "uma décima",
                "duas décimas",
                "três décimas",
                "quatro décimas",
            ] {
                for causa in [
                    "",
                    " Travaste tarde.",
                    " Travaste cedo.",
                    " Passaste devagar.",
                    " Aceleraste tarde.",
                ] {
                    let t = format!("Curva {curva}: mais {decimas}.{causa}");
                    let ms = u64::from(voz.ms(&t));
                    assert!(ms > 1_000 && ms <= dura(&t), "{id} {t} {ms}");
                }
            }
        }
    }
}

/// Um erro em cada volta, da 5 à 19, cada vez noutra curva.
fn soltos() -> Vec<(u8, u8, Vicio)> {
    let erros = [Vicio::TravaAntes(40), Vicio::AceleraTarde];
    let curvas = [5, 1, 3, 7].into_iter().cycle();
    let erros = erros.into_iter().cycle().skip(1).step_by(3);
    let todos = (5..20).zip(curvas).zip(erros);
    todos.map(|((v, curva), erro)| (v, curva, erro)).collect()
}

/// O mesmo piloto, com falta de combustível, a traseira a gastar mais, Overtake em quatro voltas e o modo de ataque
/// esquecido: tudo o que há para dizer, menos as prioridades.
#[test]
fn a_race_where_loose_mistakes_meet_the_battery_and_the_fuel() {
    let o = Opcoes {
        soltos: soltos(),
        ers: PerfilErs::ModoEsquecido(8),
        overtake_nas_voltas: vec![4, 9, 14, 18],
        combustivel_kg: 1.6 * 21.5,
        desgaste: [4.0, 4.0, 2.6, 2.6],
        ..corrida()
    };
    let (o, _) = corre(
        o,
        vec![
            Ouvinte::novo("normal", 0, Detail::Normal),
            Ouvinte::novo("normal", 3, Detail::Normal),
            Ouvinte::novo("mais detalhe", 2, Detail::Full),
            Ouvinte::novo("só o essencial", 1, Detail::Minimal),
            Ouvinte::so_avisos(0),
        ],
    );
    let c = Colunas {
        // O que uma curva custou, até as ordens de poupar explicarem o que ele perde; e o ritmo.
        performance: 1..=6,
        energia: 10..=17,
        pneus: 2..=5,
        estratega: 2..=6,
        total: 14..=28,
    };
    for o in &o[..3] {
        c.confere(o);
        assert!((1..=4).contains(&o.vezes(SLIP_KEY)), "{}", o.guiao());
        assert!((3..=4).contains(&o.vezes(OVERTAKE_KEY)), "{}", o.guiao());
        assert_eq!(o.vezes(MODE_KEY), 1, "{}", o.guiao());
        assert_eq!(o.levantar(), 3, "{}", o.guiao());
        assert!(!o.disse("Travaste cedo"), "{}", o.guiao());
    }
    assert_eq!(o[3].vezes(SLIP_KEY), 0);
}

/// Um piloto que quase não repete os erros: um em cada volta, cada vez noutra curva. As prioridades não têm
/// nada para dizer; ouve o que cada um lhe custou, a seguir à curva. A quem faltassem os quatro pedaços
/// gravados não ouvia nada disso, nem metade, e o resto é igual.
#[test]
fn a_race_with_mistakes_that_never_come_back() {
    let o = Opcoes {
        soltos: soltos(),
        ..corrida()
    };
    let mut por_gravar = Ouvinte::novo("por gravar", 0, Detail::Normal);
    por_gravar.p.set_recorded(voz_sem("pt-PT", &CAUSAS));
    let (o, _) = corre(
        o,
        vec![
            Ouvinte::novo("normal", 0, Detail::Normal),
            por_gravar,
            Ouvinte::novo("mais detalhe", 3, Detail::Full),
            Ouvinte::novo("só o essencial", 1, Detail::Minimal),
            Ouvinte::so_avisos(0),
        ],
    );
    let passagens = |o: &Ouvinte| o.ditas.iter().filter(|d| d.m.key == SLIP_KEY).count();
    let [normal, por_gravar, detalhe, essencial] = &o[..] else {
        unreachable!()
    };
    let c = Colunas {
        performance: 4..=10,
        energia: 1..=3,
        pneus: 2..=4,
        estratega: 2..=6,
        total: 9..=20,
    };
    c.confere(normal);
    c.confere(detalhe);
    assert!((4..=8).contains(&passagens(normal)), "{}", normal.guiao());
    assert!((4..=8).contains(&passagens(detalhe)), "{}", detalhe.guiao());
    assert_eq!(passagens(essencial), 0);
    assert_eq!(passagens(por_gravar), 0, "{}", por_gravar.guiao());
}

/// O Safety Car sai a meio da volta 9 e recolhe a meio da 11, com a paragem por fazer: ainda há uma volta
/// para falar de curvas antes daquela em que ele para. Na 19 começa a chover.
#[test]
fn a_race_with_a_safety_car() {
    let o = Opcoes {
        vicios: com_vicios(),
        safety_car: (9, 11),
        ..corrida()
    };
    let (o, pista) = corre_com_chuva(
        o,
        19,
        vec![
            Ouvinte::novo("normal", 0, Detail::Normal),
            Ouvinte::so_avisos(0),
        ],
    );
    let (de, ate) = pista.neutra.unwrap();
    let guiao = o[0].guiao();
    let dito = |t: &str| o[0].ditas.iter().find(|d| d.m.text == t);
    let avisado = dito("Safety Car.").unwrap().de_ms;
    // O pacote da sessão, que o diz, vem de meio em meio segundo.
    assert!((de..=de + 600).contains(&avisado), "{guiao}");
    // Atrás dele só fala o estratega (e a segurança).
    for d in &o[0].ditas {
        let outro = d.m.from != Specialist::Strategist && d.pode_esperar();
        assert!(!(outro && (avisado..=ate).contains(&d.de_ms)), "{guiao}");
    }
    let parar = dito(SC_PIT).unwrap().de_ms;
    assert!((avisado..=ate).contains(&parar), "{guiao}");
    assert!(o[0].disse("Começa a chover."), "{guiao}");
    // Depois dele volta-se a falar das curvas.
    assert!(
        o[0].ditas
            .iter()
            .any(|d| d.de_ms > ate && d.m.key.starts_with(CORNER_KEY)),
        "{guiao}"
    );
    assert!(
        (2..=10).contains(&o[0].de(Specialist::Performance)),
        "{guiao}"
    );
}

/// O que o tradutor do iRacing entrega: o carro do piloto (pedais, volante, relógio, metros e lugar) e a
/// sessão. Nem onde está na pista, nem o estado do carro, nem os outros, nem a distância para eles.
fn iracing(pk: &mut Packet) -> bool {
    match pk {
        Packet::Session(s) => {
            (s.track_id, s.formula) = (-1, 0);
            (s.pit_stop_window_ideal_lap, s.pit_stop_window_latest_lap) = (0, 0);
            s.weather_forecast.clear();
        }
        Packet::LapData(l) => {
            // Dos outros só se sabe que estão em pista.
            l.cars[1..].fill(LapData {
                result_status: 2,
                ..LapData::default()
            });
            let eu = &mut l.cars[0];
            eu.delta_to_car_in_front_ms = 0;
            (eu.sector1_time_ms, eu.sector2_time_ms) = (0, 0);
        }
        Packet::CarTelemetry(t) => t.cars[1..].fill(CarTelemetry::default()),
        Packet::Event(_) => {}
        _ => return false,
    }
    true
}

/// O ACC também diz onde está o carro do piloto, e só ele.
fn acc(pk: &mut Packet) -> bool {
    let Packet::Motion(m) = pk else {
        return iracing(pk);
    };
    let world_position = m.cars[0].world_position;
    m.cars.fill(CarMotion::default());
    m.cars[0].world_position = world_position;
    true
}

/// O mesmo no LMU, onde os outros carros vêm todos a zeros.
fn lmu(pk: &mut Packet) -> bool {
    let vem = acc(pk);
    if let Packet::LapData(l) = pk {
        l.cars[1..].fill(LapData::default());
    }
    vem
}

/// Um carro do F1 25 sem o pacote dos carros de 2026, e com a distância para o da frente sempre a zero.
fn de_antes(pk: &mut Packet, formula: u8) -> bool {
    match pk {
        Packet::Session(s) => s.formula = formula,
        Packet::LapData(l) => l.cars[0].delta_to_car_in_front_ms = 0,
        Packet::CarTelemetry2(_) => return false,
        _ => {}
    }
    true
}

/// Doze voltas em cada jogo e em cada carro, com os mesmos erros e a mesma falta de combustível. O piloto
/// faz todas as perguntas, e a primeira antes de haver uma volta.
#[test]
fn a_short_race_in_each_game() {
    type Jogo = fn(&mut Packet) -> bool;
    let jogos: [(&str, usize, Game, Jogo); 5] = [
        ("iRacing", 3, Game::IRacing, iracing),
        ("ACC", 1, Game::Acc, acc),
        ("LMU", 2, Game::Lmu, lmu),
        ("F2", 0, Game::F1_25, |pk| de_antes(pk, 2)),
        ("F1 de 2025", 0, Game::F1_25, |pk| de_antes(pk, 0)),
    ];
    let mut ouvintes = Vec::new();
    for (nome, lingua, game, jogo) in jogos {
        let com = Ouvinte::novo(nome, lingua, Detail::Normal);
        for mut o in [com, Ouvinte::so_avisos(lingua)] {
            o.jogo = jogo;
            o.p.set_source(Source {
                game,
                ..Source::default()
            });
            ouvintes.push(o);
        }
    }
    let cena = Cena {
        o: Opcoes {
            voltas: 12,
            paragens: Vec::new(),
            janela: (4, 6),
            vicios: vec![(1, Vicio::TravaAntes(40)), (7, Vicio::AceleraTarde)],
            overtake_nas_voltas: vec![3, 4, 5],
            combustivel_kg: 1.6 * 11.0,
            desgaste: [3.5, 3.5, 1.75, 1.75],
            ..corrida()
        },
        diz: vec![
            (1, 1_000.0, Q_MELHOR),
            (3, 330.0, Q_PARAGEM),
            (4, 2_100.0, Q_COMBUSTIVEL),
            (6, 330.0, Q_MELHOR),
            (7, 330.0, Q_ULTIMA),
            (8, 330.0, Q_FRENTE),
            (9, 330.0, Q_TRAS),
            (10, 330.0, Q_PNEUS),
            (11, 330.0, Q_BATERIA),
        ],
        chove: 0,
        janelas: Vec::new(),
    };
    let pista = cena.corre(&mut ouvintes);
    for par in ouvintes.chunks_exact_mut(2) {
        let [o, sem] = par else { unreachable!() };
        regras(o, sem, &pista);
        let guiao = o.guiao();
        let r = o.respostas();
        let [
            antes,
            paragem,
            combustivel,
            melhor,
            ultima,
            frente,
            resto @ ..,
        ] = &r[..]
        else {
            panic!("{r:?}\n{guiao}");
        };
        assert_eq!(
            (*antes, resto.len()),
            (SEM_VOLTA_VALIDA, 3),
            "{r:?}\n{guiao}"
        );
        assert!(
            melhor.starts_with("A tua melhor volta foi a volta "),
            "{guiao}"
        );
        assert!(ultima.starts_with("A tua última volta foi de "), "{guiao}");
        assert_eq!(*frente, VER_PAINEL, "{guiao}");
        assert!(!o.disse("Overtake"), "{guiao}");
        // Zero metros ou zero segundos para o da frente é não se saber, não é estar colado a ele.
        assert!(!o.disse("carro da frente"), "{guiao}");
        if o.p.source().game != Game::F1_25 {
            // Destes jogos não chega a bateria, nem o combustível, nem os pneus, nem onde vão os outros:
            // não se diz nada sobre isso, nem se manda travar mais tarde. A quem pergunta, responde-se com o
            // painel.
            assert!(
                [paragem, combustivel]
                    .into_iter()
                    .chain(resto)
                    .all(|t| *t == VER_PAINEL),
                "{r:?}\n{guiao}"
            );
            for q in [
                Specialist::Energy,
                Specialist::Tyres,
                Specialist::Strategist,
            ] {
                assert_eq!(o.de(q), 0, "{guiao}");
            }
            assert!(!o.disse("trava "), "{guiao}");
            assert!(o.disse("urva 7: acelera "), "{guiao}");
        } else {
            assert_eq!(*paragem, "Paramos na volta 4.", "{guiao}");
            // Falta uma volta.
            assert_eq!(*combustivel, SAVE_FUEL, "{guiao}");
            // "Cuidado com a traseira na saída" ouve-se antes: já não se pede para acelerar mais cedo.
            assert!(o.disse(REAR_TYRES), "{guiao}");
            assert!(!o.disse("urva 7: acelera "), "{guiao}");
        }
    }
}
