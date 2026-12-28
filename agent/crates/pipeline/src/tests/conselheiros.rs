//! O que é comum aos conselheiros de corrida, com o agente inteiro: o orçamento por volta, o que
//! volta a quem o criou por não se ter ouvido, as ordens em vigor e a sombra. **Tudo sintético.**

use super::*;
use drivingai_engineer::car_health::{HealthCall, WORN_PCT};
use drivingai_engineer::energy::LOW_RULE;
use drivingai_engineer::praise::GOOD_LAP;
use drivingai_engineer::priorities::PASSES_RULE;
use drivingai_engineer::race_follow::{WINDOW_LAST, WINDOW_OPEN};
use drivingai_engineer::speech::corrida::BOX_NESTA_VOLTA;
use drivingai_engineer::stint::{REAR_TYRES, SAVE_TYRES};
use drivingai_engineer::tyres::HOT;
use drivingai_engineer::{Detail, Orders, ShadowLine};

pub(super) const CORRIDA: u8 = 15;
pub(super) const TREINO: u8 = 1;
pub(super) const VOLTAS: u8 = 14;
const MAIS_TARDE: &str = "A seguir, curva 1: trava 15 metros mais tarde.";
const MAIS_VELOCIDADE: &str = "A seguir, curva 1: leva mais velocidade.";

/// Trava para a curva 1 65 m antes da referência.
fn cedo() -> Corners {
    let mut c = TRACK;
    c[0].3 = 22.0;
    c
}

/// Uma sessão deste tipo e com este modo (`None`: segue a sessão), com uma volta por cada `curvas`.
/// De meio em meio segundo chegam a sessão, o estado do carro (gasta 2 kg por volta) e o desgaste.
pub(super) struct Cena {
    pub(super) tipo: u8,
    pub(super) modo: Option<DrivingMode>,
    pub(super) curvas: Vec<Corners>,
    /// Janela de paragem do jogo.
    pub(super) janela: (u8, u8),
    /// Voltas de combustível a mais (ou a menos) à partida.
    pub(super) folga: f32,
    pub(super) desgaste: f32,
}

impl Cena {
    pub(super) fn nova(tipo: u8, voltas: usize) -> Self {
        Self {
            tipo,
            modo: None,
            curvas: vec![TRACK; voltas],
            janela: (0, 0),
            folga: 5.0,
            desgaste: 0.0,
        }
    }

    /// Dá as voltas; `muda` mexe no agente e em cada pacote antes de ele chegar. Devolve o que se
    /// ouviu, com a volta; cada frase demora o que o árbitro contou.
    pub(super) fn corre(
        &self,
        mut muda: impl FnMut(&mut Pipeline, u8, u64, &mut Packet),
    ) -> (Pipeline, Vec<(u8, String)>) {
        let mut p = Pipeline::new(LiveHub::new(), DriverPrefs::default(), 25);
        let (mut now, mut last, mut ouvidas) = (0u64, 0u32, Vec::new());
        let mut sessao = race_session(VOLTAS, self.janela.0, self.janela.1);
        sessao[35] = self.tipo;
        p.on_datagram(&sessao, now);
        p.set_driving_mode(self.modo);
        if self.tipo == CORRIDA {
            p.on_datagram(&lights(b"LGOT"), now);
        }
        for (n, curvas) in (1u8..).zip(&self.curvas) {
            let (pacotes, t) = lap(n, curvas, last, now);
            for (i, (ts, b)) in pacotes.into_iter().enumerate() {
                let mut todos = vec![b];
                if i % 90 == 2 {
                    let kg = 2.0 * (f32::from(VOLTAS - n + 1) + self.folga);
                    todos.push(car_status_fuel(16, n, 100.0, 0.0, kg));
                    todos.push(damage(0, self.desgaste));
                    todos.push(sessao.clone());
                }
                for b in todos {
                    let mut pk = parse(&b).unwrap();
                    if let Packet::LapData(l) = &mut pk {
                        (l.cars[0].result_status, l.cars[0].driver_status) = (2, 4);
                    }
                    muda(&mut p, n, ts, &mut pk);
                    for x in p.on_packet(&pk, ts) {
                        let (Decision::Say(m) | Decision::Interrupt(m)) = x;
                        ouvidas.push((n, m.text));
                    }
                }
                now = ts;
            }
            last = t + u32::from(n);
        }
        (p, ouvidas)
    }

    /// O mesmo, com a voz ocupada até 35 s depois de `texto` entrar na fila: caduca sem se ouvir.
    /// Devolve as voltas em que se ouviu depois disso, e a volta em que caducou.
    fn sem_se_ouvir(
        &self,
        texto: &str,
        mut muda: impl FnMut(u8, u64, &mut Packet),
    ) -> (Vec<u8>, u8) {
        let mut entrou = None;
        let (_, ouvidas) = self.corre(|p, n, ts, pk| {
            muda(n, ts, pk);
            if entrou.is_none() && p.arbiter.pending().iter().any(|m| m.text == texto) {
                entrou = Some((n, ts));
            }
            if entrou.is_none_or(|(_, t)| ts < t + 35_000) {
                p.speaking_until_ms = ts + 100;
            }
        });
        let (n, _) = entrou.unwrap_or_else(|| panic!("{texto} nunca entrou na fila"));
        let voltas = ouvidas.iter().filter(|o| o.1 == texto).map(|o| o.0);
        (voltas.collect(), n)
    }
}

fn frase(key: String, topic: Topic, p: Priority, now: u64) -> Message {
    let texto = format!("Frase {key}.");
    Message::new(key, topic, p, texto, now, 600_000)
}

/// Dez conselhos à espera na volta 2: em corrida dizem-se três em cada volta. As duas de perigo e a
/// penalização saem todas, e não gastam a vez de ninguém.
#[test]
fn in_a_race_the_whole_team_shares_three_phrases_a_lap() {
    let ditas = |tipo: u8, modo: Option<DrivingMode>| {
        let cena = Cena {
            modo,
            ..Cena::nova(tipo, 4)
        };
        let mut dadas = false;
        let (_, ouvidas) = cena.corre(|p, n, ts, _| {
            if n == 2 && !dadas {
                dadas = true;
                let temas = [Topic::Braking, Topic::Energy, Topic::Fuel, Topic::Gaps];
                for (i, t) in temas.into_iter().cycle().take(10).enumerate() {
                    let m = frase(format!("n{i}"), t, Priority::Normal, ts);
                    p.arbiter.push(m, &DriverPrefs::default());
                }
                for (k, t, pr) in [
                    ("x1", Topic::Safety, Priority::Critical),
                    ("x2", Topic::Safety, Priority::Critical),
                    ("x3", Topic::TrackLimits, Priority::High),
                ] {
                    let m = frase(k.into(), t, pr, ts);
                    p.arbiter.push(m, &DriverPrefs::default());
                }
            }
        });
        [2, 3, 4].map(|v| {
            let conta = |inicio: &str| {
                let da_volta = |o: &&(u8, String)| o.0 == v && o.1.starts_with(inicio);
                ouvidas.iter().filter(da_volta).count()
            };
            (conta("Frase n"), conta("Frase x"))
        })
    };
    assert_eq!(ditas(CORRIDA, None), [(3, 3), (3, 0), (3, 0)]);
    // Treino, treino em modo corrida e corrida em modo qualificação: como sempre.
    for (tipo, modo) in [
        (TREINO, None),
        (TREINO, Some(DrivingMode::Race)),
        (CORRIDA, Some(DrivingMode::Qualifying)),
    ] {
        assert_eq!(
            ditas(tipo, modo),
            [(10, 3), (0, 0), (0, 0)],
            "{tipo} {modo:?}"
        );
    }
}

/// Em corrida, quem conta os conselhos de curva é o orçamento: dois por volta. O treinador cala-se: as
/// três curvas pioram por igual, e isso é do carro. No treino em modo corrida e na corrida em modo
/// qualificação ele continua a falar, com o limite das preferências.
#[test]
fn corner_advice_in_a_race_follows_the_budget() {
    let mut curvas = TRACK;
    for c in &mut curvas {
        c.1 -= 20.0;
    }
    let por_volta = |tipo: u8, modo: Option<DrivingMode>| {
        let cena = Cena {
            modo,
            curvas: vec![TRACK, curvas, curvas, curvas],
            ..Cena::nova(tipo, 0)
        };
        let (_, ouvidas) = cena.corre(|_, _, _, _| ());
        [3, 4].map(|v| {
            let da_volta = |o: &&(u8, String)| o.0 == v && o.1.starts_with("Curva ");
            ouvidas.iter().filter(da_volta).count()
        })
    };
    assert_eq!(por_volta(CORRIDA, None), [0, 0]);
    assert_eq!(por_volta(TREINO, Some(DrivingMode::Race)), [1, 1]);
    // A terceira é do resumo da volta, que se diz na meta e não conta para esse limite.
    let quali = Some(DrivingMode::Qualifying);
    assert_eq!(por_volta(CORRIDA, quali), [3, 2]);
    assert_eq!(por_volta(TREINO, quali), [3, 2]);
    // Três conselhos de curva à espera na volta 2: em corrida, dois nessa volta e um na seguinte.
    let na_fila = |tipo: u8, modo: Option<DrivingMode>| {
        let cena = Cena {
            modo,
            ..Cena::nova(tipo, 3)
        };
        let mut dados = false;
        let (_, ouvidas) = cena.corre(|p, _, ts, _| {
            if p.corrida.lap == 2 && !std::mem::replace(&mut dados, true) {
                for i in 1..=3 {
                    let m = frase(format!("corner.{i}"), Topic::Gears, Priority::Normal, ts);
                    p.arbiter.push(m, &DriverPrefs::default());
                }
            }
        });
        [2, 3].map(|v| ouvidas.iter().filter(|o| o.0 == v).count())
    };
    assert_eq!(na_fila(CORRIDA, None), [2, 1]);
    assert_eq!(na_fila(TREINO, Some(DrivingMode::Race)), [3, 0]);
    assert_eq!(na_fila(CORRIDA, quali), [3, 0]);
}

/// O que caducou na fila sem se ouvir volta a quem o criou e diz-se outra vez, uma vez. Num treino
/// fica como sempre: perdeu-se.
#[test]
fn what_nobody_heard_is_said_again_by_whoever_made_it() {
    // Pneus gastos: enquanto estiverem.
    let gastos = |tipo: u8| {
        let cena = Cena {
            desgaste: WORN_PCT + 5.0,
            ..Cena::nova(tipo, 4)
        };
        cena.sem_se_ouvir(HealthCall::TyresWorn.text(), |_, _, _| ())
    };
    assert_eq!(gastos(CORRIDA).0.len(), 1);
    assert_eq!(gastos(TREINO).0, [0u8; 0]);
    // Combustível: na volta seguinte, e não três voltas depois.
    let cena = Cena {
        folga: -3.0,
        ..Cena::nova(CORRIDA, 6)
    };
    let (ouvidas, caducou) = cena.sem_se_ouvir(HealthCall::SaveFuel.text(), |_, _, _| ());
    assert_eq!(ouvidas, [caducou + 1]);
    // Pneus quentes: logo, sem esperar os minutos que vão de um aviso ao outro.
    let quentes = |tipo: u8| {
        let (ouvidas, caducou) = Cena::nova(tipo, 4).sem_se_ouvir(HOT, |_, _, pk| {
            if let Packet::CarTelemetry(t) = pk {
                t.cars[0].tyres_inner_temperature = [120; 4];
            }
        });
        ouvidas[0] - caducou
    };
    assert_eq!(quentes(CORRIDA), 0);
    assert!(quentes(TREINO) >= 1);
    // A volta em que se para: logo, ou na volta antes dela. (Mudou de propósito: "Janela de paragem aberta." só
    // se diz a quem não vai ouvir a ordem de parar, ver `who_already_asked_to_stop_is_not_told_the_window_is_open`.)
    let cena = Cena {
        janela: (4, 9),
        ..Cena::nova(CORRIDA, 5)
    };
    let (ouvidas, _) = cena.sem_se_ouvir("Paramos na volta 4.", |_, _, _| ());
    assert_eq!(ouvidas.len(), 1, "{ouvidas:?}");
    // Leitura do combustível: na volta seguinte, com os números dessa altura.
    let cena = Cena {
        folga: 0.6,
        ..Cena::nova(CORRIDA, 7)
    };
    let mut lidas = Vec::new();
    let mut entrou = None;
    let (_, ouvidas) = cena.corre(|p, n, ts, _| {
        let espera = p
            .arbiter
            .pending()
            .iter()
            .find(|m| m.key == "energia.combustivel");
        if let Some(m) = espera
            && entrou.is_none()
        {
            entrou = Some((n, ts));
            lidas.push(m.text.clone());
        }
        if entrou.is_none_or(|(_, t)| ts < t + 35_000) {
            p.speaking_until_ms = ts + 100;
        }
    });
    let combustivel: Vec<&(u8, String)> = ouvidas
        .iter()
        .filter(|o| o.1.starts_with("Tens combustível para mais"))
        .collect();
    assert_eq!(combustivel[0].0, entrou.unwrap().0 + 1, "{ouvidas:?}");
    assert_ne!(combustivel[0].1, lidas[0]);
}

/// As voltas em que se ouviu cada uma destas frases, por ordem.
fn quais<'a>(ouvidas: &'a [(u8, String)], textos: &[&str]) -> Vec<(u8, &'a str)> {
    let v = ouvidas.iter().filter(|o| textos.contains(&o.1.as_str()));
    v.map(|o| (o.0, o.1.as_str())).collect()
}

/// "Para nesta volta" só é verdade na última volta da janela: por ouvir ou pedida outra vez, nunca se
/// diz na volta seguinte.
#[test]
fn stop_this_lap_is_never_said_on_another_lap() {
    let cena = Cena {
        janela: (2, 3),
        ..Cena::nova(CORRIDA, 5)
    };
    let ditas = |v: &[(u8, String)]| quais(v, &[WINDOW_LAST]).len();
    // A voz esteve ocupada a volta 3 inteira.
    let (_, ouvidas) = cena.corre(|p, n, ts, _| {
        if n == 3 {
            p.speaking_until_ms = ts + 2_000;
        }
    });
    assert_eq!(ditas(&ouvidas), 0, "{ouvidas:?}");
    // "Repete" no fim da volta, com a voz ocupada até depois da meta.
    let mut pedida = false;
    let (_, ouvidas) = cena.corre(|p, n, ts, pk| {
        if let Packet::LapData(l) = pk
            && n == 3
            && l.cars[0].lap_distance_m >= 3_700.0
        {
            if !std::mem::replace(&mut pedida, true) {
                assert_eq!(p.said.last().unwrap().text, WINDOW_LAST);
                p.on_driver_said("repete", ts);
            }
            p.speaking_until_ms = ts + 1_000;
        }
    });
    assert!(pedida);
    assert_eq!(quais(&ouvidas, &[WINDOW_LAST]), [(3, WINDOW_LAST)]);
}

/// "Janela de paragem aberta." que ainda espera na última volta da janela já não se diz: vinha depois
/// de "para nesta volta". (Em modo de qualificação: em corrida ouve-se a ordem na volta ideal, em vez dela.)
#[test]
fn the_window_is_never_open_after_the_last_call_to_stop() {
    let cena = Cena {
        janela: (2, 3),
        modo: Some(DrivingMode::Qualifying),
        ..Cena::nova(CORRIDA, 4)
    };
    // O jogo só dá a janela já perto do fim da volta 2, com a voz ocupada até à meta.
    let mut perto = false;
    let (_, ouvidas) = cena.corre(|p, n, ts, pk| {
        match pk {
            Packet::LapData(l) => perto |= n == 2 && l.cars[0].lap_distance_m >= 3_000.0,
            Packet::Session(s) if !perto => s.pit_stop_window_ideal_lap = 0,
            _ => {}
        }
        if n == 2 {
            p.speaking_until_ms = ts + 1_000;
        }
    });
    assert_eq!(
        quais(&ouvidas, &[WINDOW_OPEN, WINDOW_LAST]),
        [(3, WINDOW_LAST)]
    );
    // Numa janela de uma volta só, ou que acaba com a corrida, não há outra frase: esta diz-se.
    for janela in [(2, 2), (13, VOLTAS)] {
        let cena = Cena {
            janela,
            modo: Some(DrivingMode::Qualifying),
            ..Cena::nova(CORRIDA, VOLTAS.into())
        };
        let (_, ouvidas) = cena.corre(|_, _, _, _| ());
        assert_eq!(
            quais(&ouvidas, &[WINDOW_OPEN, WINDOW_LAST]),
            [(janela.0, WINDOW_OPEN)]
        );
    }
}

/// A ordem de parar ouve-se na volta dela, mesmo que nessa volta também falte combustível. (Mudou de propósito:
/// na volta ideal dizia-se "Janela de paragem aberta.".)
#[test]
fn the_order_to_stop_and_the_fuel_are_both_said_on_the_same_lap() {
    let poupa = HealthCall::SaveFuel.text();
    let cena = Cena {
        folga: -3.0,
        janela: (4, 9),
        ..Cena::nova(CORRIDA, 5)
    };
    let (_, ouvidas) = cena.corre(|_, _, _, _| ());
    let mut v = quais(&ouvidas, &[WINDOW_OPEN, BOX_NESTA_VOLTA, poupa]);
    v.sort_unstable();
    assert_eq!(v, [(4, BOX_NESTA_VOLTA), (4, poupa)], "{ouvidas:?}");
}

/// Em "só o essencial" há uma frase por volta: a que falta é a do combustível, não o conselho da
/// prioridade, que chega ao mesmo tempo.
#[test]
fn a_corner_tip_does_not_take_the_only_place_from_the_fuel() {
    let poupa = HealthCall::SaveFuel.text();
    // Passa devagar na curva 1 a partir da volta 4: é a prioridade na 7.
    let mut curvas = TRACK;
    curvas[0].1 = 70.0;
    let mut voltas = vec![curvas; 10];
    voltas[..3].fill(TRACK);
    let cena = Cena {
        curvas: voltas,
        ..Cena::nova(CORRIDA, 0)
    };
    let corre = |falta: bool| {
        let (_, ouvidas) = cena.corre(|p, n, _, pk| {
            p.prefs.detail = Detail::Minimal;
            // O combustível que falta aparece nessa mesma volta.
            if let Packet::CarStatus(s) = pk
                && n >= 7
                && falta
            {
                s.cars[0].fuel_in_tank -= 16.0;
            }
        });
        ouvidas
    };
    let ditas = |v: [(u8, &str); 2]| v.map(|(n, t)| (n, t.to_string())).to_vec();
    assert_eq!(
        corre(false),
        ditas([(7, MAIS_VELOCIDADE), (8, MAIS_VELOCIDADE)])
    );
    // Com ele, o conselho não se perde: fica para a seguinte.
    let com = corre(true);
    assert_eq!(com[..2], ditas([(7, poupa), (8, MAIS_VELOCIDADE)]));
}

/// Uma frase cortada duas vezes por carros ao lado ainda não se ouviu: volta a dizer-se na volta
/// seguinte.
#[test]
fn a_warning_cut_twice_is_not_lost() {
    let gastos = HealthCall::TyresWorn.text();
    let cena = Cena {
        desgaste: WORN_PCT + 5.0,
        ..Cena::nova(CORRIDA, 4)
    };
    let mut cortes = 0;
    let (_, ouvidas) = cena.corre(|p, _, ts, _| {
        if cortes < 2 && p.arbiter.saying(crate::especialistas::DESGASTE) {
            cortes += 1;
            let m = frase("x".into(), Topic::Safety, Priority::Critical, ts);
            p.arbiter.push(m, &DriverPrefs::default());
        }
    });
    assert_eq!(cortes, 2);
    let v: Vec<u8> = quais(&ouvidas, &[gastos]).iter().map(|o| o.0).collect();
    assert_eq!(v, [v[0], v[0], v[0] + 1], "{ouvidas:?}");
}

/// Uma frase que não se ouviu e se entrega outra vez é a mesma observação do especialista.
#[test]
fn what_is_handed_in_again_is_not_a_new_observation() {
    let cena = Cena {
        desgaste: WORN_PCT + 5.0,
        ..Cena::nova(CORRIDA, 4)
    };
    let mut entrou = None;
    let (p, ouvidas) = cena.corre(|p, _, ts, _| {
        if entrou.is_none() && p.arbiter.waiting(crate::especialistas::DESGASTE) {
            entrou = Some(ts);
        }
        if entrou.is_none_or(|t| ts < t + 35_000) {
            p.speaking_until_ms = ts + 100;
        }
    });
    assert_eq!(quais(&ouvidas, &[HealthCall::TyresWorn.text()]).len(), 1);
    let equipa = p.arbiter.team_summary();
    let pneus = equipa.iter().find(|t| t.who == Specialist::Tyres).unwrap();
    assert_eq!((pneus.observed, pneus.said), (1, 1));
}

/// A mesma corrida com as regras de voz de corrida e sem elas: só mudam as dicas de curva, o combustível e a
/// chamada às boxes. (Mudou de propósito: na volta ideal ouvia-se "Janela de paragem aberta." das duas maneiras.)
#[test]
fn a_whole_race_changes_only_what_the_race_rules_ask_for() {
    let mut curvas = TRACK;
    for c in &mut curvas {
        c.1 -= 20.0;
    }
    let cena = Cena {
        curvas: vec![TRACK, TRACK, curvas, curvas, curvas, curvas, TRACK, TRACK],
        folga: -1.5,
        janela: (4, 6),
        desgaste: WORN_PCT + 5.0,
        ..Cena::nova(CORRIDA, 0)
    };
    let penalizacao = "Penalização de cinco segundos.";
    let ouve = |sem_regras: bool| {
        let mut dada = false;
        let (_, ouvidas) = cena.corre(|p, n, ts, pk| {
            p.conselheiros.sem_regras = sem_regras;
            if let Packet::LapData(l) = pk
                && n == 5
                && l.cars[0].lap_distance_m >= 500.0
                && !std::mem::replace(&mut dada, true)
            {
                let mut m = frase("pen".into(), Topic::TrackLimits, Priority::High, ts);
                m.text = penalizacao.into();
                p.arbiter.push(m, &DriverPrefs::default());
            }
        });
        let (dicas, resto): (Vec<_>, Vec<_>) =
            ouvidas.into_iter().partition(|o| o.1.starts_with("Curva "));
        let por_volta = [1, 2, 3, 4, 5, 6, 7, 8].map(|n| dicas.iter().filter(|o| o.0 == n).count());
        (por_volta, resto)
    };
    let (dicas_antes, antes) = ouve(true);
    let (dicas_agora, agora) = ouve(false);
    // Dicas de curva: nenhuma. O treinador cala-se, e as três curvas pioram por igual: não é do piloto.
    assert_eq!(dicas_antes, [0, 0, 1, 1, 1, 1, 0, 0]);
    assert_eq!(dicas_agora, [0; 8]);
    let resto = vec![
        (1, HealthCall::TyresWorn.text().to_string()),
        (4, HealthCall::SaveFuel.text().into()),
        (5, penalizacao.into()),
        (6, WINDOW_LAST.into()),
    ];
    // Combustível: em vez da leitura à justa, onde levantar o pé. Enquanto falta não se diz quantas voltas dá, e da
    // segunda vez que se pede diz-se que assim não chega.
    let com = |mais: &[(u8, &str)]| {
        let mut v = resto.clone();
        v.extend(mais.iter().map(|&(n, t)| (n, t.to_string())));
        v.sort();
        v
    };
    let por_ordem = |mut v: Vec<(u8, String)>| {
        v.sort();
        v
    };
    assert_eq!(
        por_ordem(antes),
        com(&[
            (4, WINDOW_OPEN),
            (5, "Tens combustível para mais oito voltas."),
            (7, HealthCall::SaveFuel.text()),
        ])
    );
    assert_eq!(
        por_ordem(agora),
        com(&[
            (2, "Paramos na volta 4."),
            (4, BOX_NESTA_VOLTA),
            (5, "Levanta o pé antes da curva 1."),
            // Na 6 (a última da janela) e na 8 é para parar: não se levanta o pé numa curva.
            (7, "Assim não chegas ao fim. Poupa mais combustível."),
            (8, BOX_NESTA_VOLTA),
        ])
    );
}

/// Um elogio que ninguém ouviu não atrasa o seguinte, nem se diz tarde.
#[test]
fn praise_nobody_heard_does_not_hold_back_the_next_one() {
    // Cada volta melhor do que a anterior, a partir da quarta.
    let volta = |kmh: f32| {
        let mut c = TRACK;
        c[1].1 = 150.0 + kmh;
        c
    };
    let cena = Cena {
        curvas: [0.0, 0.0, 0.0, 5.0, 10.0, 10.0].map(volta).to_vec(),
        ..Cena::nova(CORRIDA, 0)
    };
    let (ouvidas, caducou) = cena.sem_se_ouvir(GOOD_LAP, |_, _, _| ());
    assert_eq!(caducou, 5, "a volta 4 foi a melhor");
    assert_eq!(ouvidas, [6], "pela volta 5, que foi melhor ainda");
}

/// O flashback tira da fila o que ainda não se ouviu: em corrida, também isso se volta a dizer. (Quem disse que
/// fica em pista é que ainda ouve que a janela abriu.)
#[test]
fn a_flashback_gives_the_window_call_back() {
    let depois = |modo: Option<DrivingMode>| {
        let mut p = Pipeline::new(LiveHub::new(), DriverPrefs::default(), 25);
        let sessao = race_session(VOLTAS, 3, 9);
        p.on_datagram(&sessao, 0);
        p.set_driving_mode(modo);
        p.on_datagram(&lap_data(2, 500.0, 8_000, 0), 500);
        p.on_driver_said("Fico em pista.", 510);
        p.arbiter.withdraw(|_| true);
        p.speaking_until_ms = 600_000;
        p.on_datagram(&lap_data(3, 500.0, 8_000, 60_000), 1_000);
        p.on_datagram(&sessao, 1_020);
        assert!(p.arbiter.waiting(PLANO_JANELA));
        p.undo_until(3, 100.0, f32::NEG_INFINITY, 2_000);
        assert!(!p.arbiter.waiting(PLANO_JANELA));
        // Com o flashback a voz ficou livre.
        let ditas = p.on_datagram(&sessao, 3_000);
        ditas
            .iter()
            .any(|(Decision::Say(m) | Decision::Interrupt(m))| m.text == WINDOW_OPEN)
    };
    assert!(depois(None));
    assert!(!depois(Some(DrivingMode::Qualifying)), "como sempre");
}

/// Quando se ouve "poupa combustível", deixa de se pedir para travar mais tarde, até ele chegar.
#[test]
fn an_order_starts_when_it_is_heard_and_ends_when_there_is_enough() {
    let corre = |folga: f32, chega_na: u8| {
        let mut curvas = vec![cedo(); 13];
        curvas[..3].fill(TRACK);
        let cena = Cena {
            curvas,
            folga,
            ..Cena::nova(CORRIDA, 0)
        };
        let mut em_vigor = Vec::new();
        let (_, ouvidas) = cena.corre(|p, n, _, pk| {
            if let Packet::CarStatus(s) = pk
                && n >= chega_na
            {
                s.cars[0].fuel_in_tank += 30.0;
            }
            if p.conselheiros.ordens.fuel && em_vigor.last() != Some(&n) {
                em_vigor.push(n);
            }
        });
        let mais_tarde: Vec<u8> = ouvidas
            .iter()
            .filter(|o| o.1 == MAIS_TARDE)
            .map(|o| o.0)
            .collect();
        let poupa = ouvidas
            .iter()
            .find(|o| o.1 == HealthCall::SaveFuel.text())
            .map(|o| o.0);
        let chega = ouvidas.iter().filter(|o| o.1.starts_with("Tens combust"));
        let chega: Vec<u8> = chega.map(|o| o.0).collect();
        assert_eq!(chega, [if poupa.is_some() { 6 } else { 8 }], "{ouvidas:?}");
        (poupa, em_vigor, mais_tarde)
    };
    // Chega: nenhuma ordem, e ouve-se "trava mais tarde" (duas vezes, e a vez passa). A segunda já é
    // para a curva da volta 8: a reta começa antes da meta.
    assert_eq!(corre(5.0, 99), (None, vec![], vec![7, 7]));
    // Não chega até à volta 6: a ordem começa quando se ouve e acaba aí. Só depois se volta a pedir, e
    // diz-se quantas voltas dá. Pediu-se para levantar o pé na curva 2; na 1 as voltas contaram na mesma.
    let (poupa, em_vigor, mais_tarde) = corre(-3.0, 6);
    let poupa = poupa.expect("falta combustível");
    assert!(poupa < 7, "{poupa}");
    assert_eq!(em_vigor, (poupa..=6).collect::<Vec<_>>());
    assert_eq!(mais_tarde, [7, 7]);
}

/// "Poupa os pneus" e "Cuidado com a traseira" valem até à paragem. Um flashback para antes dela repõe a
/// ordem.
#[test]
fn saving_the_tyres_lasts_until_the_stop() {
    for frase in [SAVE_TYRES, REAR_TYRES] {
        let mut p = Pipeline::new(LiveHub::new(), DriverPrefs::default(), 25);
        p.on_datagram(&race_session(VOLTAS, 0, 0), 0);
        let mut ms = 0;
        let mut passa = |p: &mut Pipeline, paragens: u8| {
            ms += 5_000;
            let mut pk = parse(&lap_data(5, 900.0, 20_000, 60_000)).unwrap();
            if let Packet::LapData(l) = &mut pk {
                l.cars[0].num_pit_stops = paragens;
            }
            p.on_packet(&pk, ms);
            p.on_packet(&pk, ms + 20);
            p.conselheiros.ordens.clone()
        };
        let tyres = Orders {
            tyres: true,
            ..Orders::default()
        };
        assert_eq!(passa(&mut p, 1), Orders::default());
        let m = Message::new(
            crate::especialistas::STINT,
            Topic::Tyres,
            Priority::Low,
            frase,
            5_100,
            60_000,
        );
        p.arbiter.push(m, &DriverPrefs::default());
        assert_eq!(passa(&mut p, 1), tyres);
        assert_eq!(passa(&mut p, 1), tyres);
        assert_eq!(passa(&mut p, 2), Orders::default(), "já parou");
        assert_eq!(passa(&mut p, 1), tyres, "afinal não: houve um flashback");
        p.on_datagram(&with_uid(race_session(VOLTAS, 0, 0), 77), 900_000);
        assert_eq!(p.conselheiros.ordens, Orders::default(), "sessão nova");
    }
}

/// Cada momento chega aos conselheiros, e só ele: uma frase cortada e dita outra vez ouviu-se uma
/// vez.
#[test]
fn every_moment_reaches_the_advisors_once() {
    let cena = Cena {
        folga: -3.0,
        ..Cena::nova(CORRIDA, 5)
    };
    let (mut pacotes, mut de_voltas) = (0, 0);
    let (mut p, ouvidas) = cena.corre(|_, _, _, pk| {
        pacotes += 1;
        de_voltas += usize::from(matches!(pk, Packet::LapData(_)));
    });
    let vezes = |p: &Pipeline, q: &str| p.conselheiros.chamadas.get(q).copied().unwrap_or(0);
    // Mais o da sessão e o das luzes.
    assert_eq!(vezes(&p, "pacote"), pacotes + 2);
    assert_eq!(vezes(&p, "progresso"), de_voltas);
    assert_eq!(vezes(&p, "volta"), 4);
    assert_eq!(vezes(&p, "ouvida"), ouvidas.len());
    let sessoes = vezes(&p, "sessao_nova");
    assert_eq!(vezes(&p, "flashback"), 0);
    // Voltou à volta 3 (um flashback, que o agente deteta) e uma frase é cortada por um perigo.
    let agora = 3_600_000;
    straight_after(&mut p, agora - 10_000);
    assert_eq!(vezes(&p, "flashback"), 1);
    let antes = vezes(&p, "ouvida");
    let multa = frase("n".into(), Topic::TrackLimits, Priority::High, agora);
    p.arbiter.push(multa, &DriverPrefs::default());
    assert_eq!(p.on_datagram(&lap_data(3, 0.0, 0, 1), agora).len(), 1);
    let perigo = frase("x".into(), Topic::Safety, Priority::Critical, agora + 1_000);
    p.arbiter.push(perigo, &DriverPrefs::default());
    p.speaking_until_ms = agora + 5_000;
    let mut ditas = straight_after(&mut p, agora + 1_000);
    ditas.extend(straight_after(&mut p, agora + 20_000));
    assert_eq!(ditas, ["Frase x.", "Frase n."]);
    assert_eq!(vezes(&p, "ouvida"), antes + 2);
    // Uma que caducou, e uma sessão nova.
    let antes = vezes(&p, "por_ouvir");
    let mut velha = frase("v".into(), Topic::Energy, Priority::Normal, agora);
    velha.expires_ms = agora + 1;
    p.arbiter.push(velha, &DriverPrefs::default());
    straight_after(&mut p, agora + 30_000);
    assert_eq!(vezes(&p, "por_ouvir"), antes + 1);
    p.on_datagram(&with_uid(race_session(VOLTAS, 0, 0), 77), agora + 50_000);
    assert_eq!(vezes(&p, "sessao_nova"), sessoes + 1);
}

/// Quem cria uma frase diz se ela ainda é verdade: a que já não é sai da fila, e não se repete.
#[test]
fn an_advisor_answers_for_its_own_phrases() {
    let na_fila = |serve: Option<bool>| {
        let mut p = Pipeline::new(LiveHub::new(), DriverPrefs::default(), 25);
        p.on_datagram(&race_session(VOLTAS, 0, 0), 0);
        p.arbiter.push(
            frase("n".into(), Topic::Energy, Priority::Normal, 100),
            &DriverPrefs::default(),
        );
        if let Some(s) = serve {
            p.conselheiros.serve.insert("n", s);
        }
        straight_after(&mut p, 100).len()
    };
    assert_eq!([None, Some(true), Some(false)].map(na_fila), [1, 1, 0]);
    let repete = |serve: bool| {
        let mut p = Pipeline::new(LiveHub::new(), DriverPrefs::default(), 25);
        p.on_datagram(&race_session(VOLTAS, 0, 0), 0);
        p.arbiter.push(
            frase("n".into(), Topic::Energy, Priority::Normal, 100),
            &DriverPrefs::default(),
        );
        assert_eq!(straight_after(&mut p, 100), ["Frase n."]);
        p.conselheiros.serve.insert("n", serve);
        p.on_driver_said("repete", 10_000);
        straight_after(&mut p, 10_000)
    };
    assert_eq!(repete(true), ["Frase n."]);
    // Pediu-a por voz: responde-se-lhe, sem a dizer.
    assert_eq!(repete(false), ["Tens os detalhes no painel."]);
}

/// A asa escolhida para a próxima paragem, só com um valor que o jogo podia dar.
#[test]
fn the_next_front_wing_is_kept_when_it_makes_sense() {
    let com = |proxima: f32| {
        let mut b = car_setups(31);
        let n = b.len();
        b[n - 4..].copy_from_slice(&proxima.to_le_bytes());
        b
    };
    let mut p = Pipeline::new(LiveHub::new(), DriverPrefs::default(), 25);
    p.on_datagram(&race_session(VOLTAS, 0, 0), 0);
    assert_eq!(p.next_front_wing(), None);
    p.on_datagram(&com(27.0), 10);
    assert_eq!(p.next_front_wing(), Some(27.0));
    for fora in [0.0, -3.0, 51.0, 1e9, f32::INFINITY, f32::NAN] {
        p.on_datagram(&com(27.0), 20);
        p.on_datagram(&com(fora), 30);
        assert_eq!(p.next_front_wing(), None, "{fora}");
    }
    p.on_datagram(&com(29.0), 40);
    p.on_datagram(&with_uid(race_session(VOLTAS, 0, 0), 77), 50);
    assert_eq!(p.next_front_wing(), None, "sessão nova");
}

/// Num treino, uma frase que ainda se diz ao travar fica na sombra (e diz-se na mesma). Em corrida a
/// regra já não a deixa sair. As de regras não contam.
#[test]
fn a_phrase_that_runs_into_the_braking_is_measured_in_practice() {
    let mede = |tipo: u8, topic: Topic, p: Priority, em: f32| {
        let (mut dada, mut perto) = (false, false);
        let (mut a, ouvidas) = Cena::nova(tipo, 2).corre(|a, n, ts, pk| {
            if let Packet::LapData(l) = pk
                && n == 2
            {
                perto = l.cars[0].lap_distance_m >= em;
            }
            if perto && !dada {
                dada = true;
                let mut m = frase("n".into(), topic, p, ts);
                m.text = "Uma frase inventada, com quarenta letras".into();
                a.arbiter.push(m, &DriverPrefs::default());
            }
        });
        assert_eq!(ouvidas.len(), 1, "{ouvidas:?}");
        let mut linhas = a.take_shadow();
        assert!(a.take_shadow().is_empty(), "lê-se uma vez");
        // Em corrida as outras regras também medem: as passagens por curva, e a bateria (aqui vai a zero).
        linhas.retain(|l| l.rule != PASSES_RULE && l.rule != LOW_RULE);
        linhas
    };
    // A 121 m da travagem, com 2,6 s por dizer.
    let l = mede(TREINO, Topic::Energy, Priority::Normal, 500.0);
    assert_eq!(l.len(), 1);
    assert_eq!((l[0].lap, l[0].rule), (2, "voz.invade_travagem"));
    assert_eq!(l[0].would_say, "Uma frase inventada, com quarenta letras");
    assert_eq!(l[0].values[0], ("dura_ms", 2_600.0));
    let (nome, falta) = l[0].values[1];
    assert_eq!(nome, "ate_travar_ms");
    assert!((1_000.0..2_000.0).contains(&falta), "{falta}");
    assert_eq!(mede(TREINO, Topic::Energy, Priority::Normal, 100.0), []);
    assert_eq!(mede(TREINO, Topic::TrackLimits, Priority::High, 500.0), []);
    assert_eq!(mede(CORRIDA, Topic::Energy, Priority::Normal, 500.0), []);
}

/// O que ninguém lê não enche a memória, e uma sessão nova não o apaga.
#[test]
fn the_shadow_keeps_a_limited_number_of_lines() {
    let mut p = Pipeline::new(LiveHub::new(), DriverPrefs::default(), 25);
    p.on_datagram(&race_session(VOLTAS, 0, 0), 0);
    for n in 0..1_000u32 {
        p.para_sombra(ShadowLine::new(1, "teste", "").value("n", n as f32));
    }
    p.on_datagram(&with_uid(race_session(VOLTAS, 0, 0), 77), 50);
    let l = p.take_shadow();
    assert_eq!(l.len(), 256);
    assert_eq!(l[255].values, [("n", 255.0)]);
}
