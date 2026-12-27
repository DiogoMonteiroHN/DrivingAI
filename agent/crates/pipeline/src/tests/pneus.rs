//! Pneus e combustível em corrida, com o agente inteiro: a volta de saída, onde levantar o pé, quando já
//! chega, a janela da app e a sombra. **Tudo sintético.**

use super::conselheiros::{CORRIDA, Cena, TREINO, VOLTAS};
use super::*;
use crate::conselheiros::{CHEGA, LEVANTOU};
use drivingai_engineer::car_health::{FUEL_SPARE_LAPS, SAVE_FUEL, asks_to_save_fuel};
use drivingai_engineer::stint::{REAR_TYRES, SAVE_TYRES};
use drivingai_engineer::tyres::{COLD, OUT_LAP};
use drivingai_engineer::{Detail, ShadowLine};

/// O depósito no início de cada volta de uma corrida de [`VOLTAS`]: gasta 2 kg por volta, e daí em diante
/// `depois`, a partir da volta `desde`. `sobra`: voltas a mais à partida, a gastar 2 kg.
#[derive(Clone, Copy)]
pub(super) struct Deposito {
    pub(super) sobra: f32,
    pub(super) desde: u8,
    pub(super) depois: f32,
}

impl Deposito {
    pub(super) fn na_volta(self, n: u8) -> f32 {
        let gasto = |v: u8| if v < self.desde { 2.0 } else { self.depois };
        2.0 * (f32::from(VOLTAS) + self.sobra) - (1..n).map(gasto).sum::<f32>()
    }

    /// A corrida toda com este depósito. `muda` mexe no resto.
    fn corre(
        self,
        cena: &Cena,
        mut muda: impl FnMut(&mut Pipeline, u8, u64, &mut Packet),
    ) -> (Pipeline, Vec<(u8, String)>) {
        cena.corre(|p, n, ts, pk| {
            if let Packet::CarStatus(s) = pk {
                s.cars[0].fuel_in_tank = self.na_volta(n);
            }
            muda(p, n, ts, pk);
        })
    }
}

/// Falta meia volta, e o piloto não poupa nada.
pub(super) const FALTA: Deposito = Deposito {
    sobra: -0.5,
    desde: 99,
    depois: 2.0,
};

/// O mesmo, mas ouve o pedido na volta 4 e passa a gastar um oitavo a menos.
const POUPA: Deposito = Deposito {
    sobra: -0.5,
    desde: 5,
    depois: 1.75,
};

fn corrida() -> Cena {
    Cena::nova(CORRIDA, VOLTAS.into())
}

/// As frases sobre combustível, com a volta.
fn combustivel(ditas: &[(u8, String)]) -> Vec<(u8, &str)> {
    let e = |t: &str| t.contains("ombustível") || t.starts_with("Levanta o pé");
    ditas
        .iter()
        .filter(|d| e(&d.1))
        .map(|d| (d.0, d.1.as_str()))
        .collect()
}

const TENS: &str = "Tens combustível";

/// Uma frase sobre combustível no momento em que se ouviu.
#[derive(Debug)]
pub(super) struct Ouvida {
    pub(super) volta: u8,
    /// O que há no depósito (kg).
    pub(super) kg: f32,
    pub(super) texto: String,
}

impl Ouvida {
    fn faltam(&self) -> u8 {
        VOLTAS - self.volta + 1
    }

    /// As voltas de "Tens combustível para mais N voltas.".
    fn voltas(&self) -> Option<u8> {
        (1..=60).find(|&n| self.texto == drivingai_engineer::StintCall::FuelLaps(n).text())
    }

    /// Disse-lhe que chega ao fim.
    pub(super) fn chega(&self) -> bool {
        self.voltas().is_some_and(|n| n >= self.faltam())
    }
}

/// Um piloto que faz o que ouve: gasta 2 kg por volta, e `poupa` desde que lhe pedem até lhe dizerem que
/// tem para as voltas que faltam. Começa com `sobra` voltas a mais. Devolve com quanto acaba e o que ouviu.
pub(super) fn obedece(
    sobra: f32,
    poupa: f32,
    muda: impl FnMut(&mut Pipeline, u8, u64, &mut Packet),
) -> (f32, Vec<Ouvida>) {
    obedece_a_variar(sobra, poupa, |_| 1.0, muda)
}

/// O mesmo, a gastar em cada volta `vezes` isso: ninguém gasta sempre o mesmo.
fn obedece_a_variar(
    sobra: f32,
    poupa: f32,
    vezes: impl Fn(u8) -> f32,
    mut muda: impl FnMut(&mut Pipeline, u8, u64, &mut Packet),
) -> (f32, Vec<Ouvida>) {
    let mut kg = 2.0 * (f32::from(VOLTAS) + sobra);
    let (mut a_poupar, mut antes, mut lidas) = (false, 0.0, 0);
    let mut ouvidas: Vec<Ouvida> = Vec::new();
    corrida().corre(|p, n, ts, pk| {
        // (Um flashback tira o que se disse depois dele.)
        lidas = lidas.min(p.said.len());
        for s in &p.said[lidas..] {
            if s.text.contains("ombustível") {
                let o = Ouvida {
                    volta: n,
                    kg,
                    texto: s.text.clone(),
                };
                a_poupar = s.text == SAVE_FUEL || a_poupar && !o.chega();
                ouvidas.push(o);
            }
        }
        lidas = p.said.len();
        match pk {
            Packet::LapData(l) => {
                let d = l.cars[0].lap_distance_m;
                let andou = (d - antes).rem_euclid(LEN);
                antes = d;
                kg -= andou / LEN * vezes(n) * if a_poupar { poupa } else { 2.0 };
            }
            Packet::CarStatus(s) => s.cars[0].fuel_in_tank = kg.max(0.0),
            _ => {}
        }
        muda(p, n, ts, pk);
    });
    (kg, ouvidas)
}

/// Quem acredita em "Tens combustível para mais N voltas." e deixa de poupar chega ao fim, e o número é
/// verdade no momento em que se ouve.
#[test]
fn a_driver_who_stops_saving_when_told_reaches_the_end() {
    for (sobra, poupa) in [(-0.4, 1.8), (-0.4, 1.83), (-0.5, 1.8), (-0.6, 1.7)] {
        let (kg, ouvidas) = obedece(sobra, poupa, |_, _, _, _| ());
        assert!(kg >= 0.0, "{sobra} {poupa}: {kg}, {ouvidas:?}");
        let chega: Vec<_> = ouvidas.iter().filter(|o| o.chega()).collect();
        assert_eq!(chega.len(), 1, "{sobra} {poupa}: {ouvidas:?}");
        numeros_verdadeiros(&ouvidas);
        // E depois disso não se volta a pedir.
        assert!(ouvidas.last().unwrap().chega(), "{ouvidas:?}");
    }
    // Poupa tão pouco que a folga só aparece na última volta, ou nunca: chega na mesma, a poupar até lá.
    for (sobra, poupa) in [(-0.4, 1.88), (-0.4, 1.9), (-0.5, 1.86)] {
        let (kg, ouvidas) = obedece(sobra, poupa, |_, _, _, _| ());
        assert!(kg >= 0.0, "{sobra} {poupa}: {kg}, {ouvidas:?}");
        let cedo = ouvidas.iter().find(|o| o.chega() && o.volta < VOLTAS);
        assert!(cedo.is_none(), "{sobra} {poupa}: {ouvidas:?}");
    }
}

/// Ninguém gasta o mesmo em todas as voltas: com 3 % para cima e para baixo, quem deixa de poupar quando lho
/// dizem também acaba a corrida, e não lho voltam a pedir.
#[test]
fn enough_leaves_some_to_spare_for_laps_that_are_never_the_same() {
    let mut chegou = 0;
    for k in 0..12u8 {
        let vezes = |n: u8| 1.0 + 0.03 * (f32::from(n) * 2.3 + f32::from(k) * 0.9).sin();
        let (kg, ouvidas) = obedece_a_variar(-0.4, 1.78, vezes, |_, _, _, _| ());
        assert!(kg >= 0.0, "{k}: {kg}, {ouvidas:?}");
        if let Some(i) = ouvidas.iter().position(Ouvida::chega) {
            chegou += 1;
            assert_eq!(i + 1, ouvidas.len(), "{k}: {ouvidas:?}");
        }
    }
    assert!(chegou >= 9, "{chegou}");
}

/// O número dito nunca passa do que o depósito dá, a gastar 2 kg por volta, no momento em que se diz.
pub(super) fn numeros_verdadeiros(ouvidas: &[Ouvida]) {
    for o in ouvidas {
        if let Some(n) = o.voltas() {
            assert!(f32::from(n) <= o.kg / 2.0, "{ouvidas:?}");
        }
    }
}

/// A volta em que a conta fecha com este piloto, e já se lhe diz.
pub(super) fn volta_do_fecho(sobra: f32, poupa: f32) -> u8 {
    let (_, ouvidas) = obedece(sobra, poupa, |_, _, _, _| ());
    ouvidas.iter().find(|o| o.chega()).unwrap().volta
}

/// "Já chega" ficou à espera (a voz estava ocupada, ou os pneus gastaram a vez) e passou a meta: diz-se com
/// o número da volta nova.
#[test]
fn enough_that_waits_past_the_line_is_said_with_the_new_number() {
    let fecho = volta_do_fecho(-0.5, 1.8);
    // A voz fica livre a meio da volta (o número já não é o da meta), ou só na seguinte.
    for livre in [(fecho, 2_000.0), (fecho + 1, 100.0)] {
        let mut esperou = false;
        let (_, ouvidas) = obedece(-0.5, 1.8, |p, n, ts, _| {
            esperou |= n == fecho && p.arbiter.waiting(CHEGA);
            if n >= fecho && (p.corrida.lap, p.distancia_volta) < livre {
                p.speaking_until_ms = ts + 100;
            }
        });
        let chega = ouvidas.iter().find(|o| o.chega()).unwrap();
        assert!(esperou && chega.volta == fecho + 1, "{ouvidas:?}");
        numeros_verdadeiros(&ouvidas);
    }
    // O mesmo quando quem gasta a vez são os pneus, com o fecho da conta e "Poupa os pneus" na mesma volta.
    let mut pneus = None;
    let (_, ouvidas) = obedece(-0.5, 1.8, |p, n, _, pk| {
        if let Packet::CarDamage(d) = pk {
            // Pouco antes do fecho começam a gastar-se depressa.
            let depressa = f32::from(n.saturating_sub(fecho - 3)) * 12.0;
            d.cars[0].tyres_wear = [f32::from(n - 1) + depressa; 4];
        }
        if pneus.is_none() && p.said.iter().any(|s| s.text == SAVE_TYRES) {
            pneus = Some(n);
        }
    });
    assert_eq!(pneus, Some(fecho), "{ouvidas:?}");
    let chega = ouvidas.iter().find(|o| o.chega()).unwrap();
    assert!(chega.volta > fecho, "{ouvidas:?}");
    numeros_verdadeiros(&ouvidas);
}

/// Pedida outra vez, só se diz enquanto o número for o dessa volta.
#[test]
fn enough_is_only_repeated_while_the_number_is_true() {
    let fecho = volta_do_fecho(-0.5, 1.8);
    let vezes = |pede_na: u8| {
        let mut pedida = false;
        let (_, ouvidas) = obedece(-0.5, 1.8, |p, _, ts, _| {
            if pedida || p.said.last().is_none_or(|s| s.key != CHEGA) {
                return;
            }
            if p.corrida.lap < pede_na {
                // Até lá não se ouve mais nada.
                p.speaking_until_ms = ts + 100;
            } else if ts >= p.speaking_until_ms {
                pedida = true;
                p.on_driver_said("repete", ts);
            }
        });
        assert!(pedida, "{ouvidas:?}");
        let nestas = |o: &&Ouvida| (fecho..=fecho + 1).contains(&o.volta) && o.chega();
        ouvidas.iter().filter(nestas).count()
    };
    assert_eq!((vezes(fecho), vezes(fecho + 1)), (2, 1));
}

/// Um flashback enquanto "já chega" espera pela vez: diz-se depois, uma vez, e a ordem acaba aí.
#[test]
fn a_flashback_does_not_lose_that_it_is_enough() {
    let fecho = volta_do_fecho(-0.5, 1.8);
    let (mut voltou, mut ordem) = (false, Vec::new());
    let (_, ouvidas) = obedece(-0.5, 1.8, |p, n, ts, _| {
        if p.conselheiros.ordens.fuel && ordem.last() != Some(&n) {
            ordem.push(n);
        }
        if n == fecho && !voltou {
            p.speaking_until_ms = ts + 100;
            if p.corrida.lap == n && (200.0..400.0).contains(&p.distancia_volta) {
                voltou = true;
                assert!(p.arbiter.waiting(CHEGA));
                p.undo_until(n, 100.0, f32::NEG_INFINITY, ts);
                assert!(!p.arbiter.waiting(CHEGA));
            }
        }
    });
    let chega = ouvidas.iter().find(|o| o.chega()).unwrap();
    assert_eq!(chega.volta, fecho + 1, "{ouvidas:?}");
    numeros_verdadeiros(&ouvidas);
    assert_eq!(*ordem.last().unwrap(), fecho + 1, "{ordem:?}");
}

/// Começa a chover, ou trocam-se os pneus por outro tipo, com o piloto a poupar por lhe terem pedido: o que se
/// gasta daí em diante não diz o que ele gastava sem poupar. A ordem acaba quando acabava, e não duas voltas
/// depois; e se deixar de poupar nessa altura chega ao fim.
#[test]
fn rain_or_other_tyres_do_not_end_the_fuel_order_early() {
    let com = |muda: fn(&mut Packet)| {
        let mut ordem = 0;
        let (kg, ouvidas) = obedece(-0.5, 1.8, |p, n, _, pk| {
            if n >= 6 {
                muda(pk);
            }
            if p.conselheiros.ordens.fuel {
                ordem = n;
            }
        });
        assert!(kg >= 0.0, "{kg}, {ouvidas:?}");
        numeros_verdadeiros(&ouvidas);
        let chega = ouvidas.iter().find(|o| o.chega()).unwrap().volta;
        assert_eq!(chega, ordem);
        chega
    };
    let a_seco = com(|_| ());
    assert_eq!(a_seco, volta_do_fecho(-0.5, 1.8));
    let chove = com(|pk| {
        if let Packet::Session(s) = pk {
            s.weather = 3;
        }
    });
    let intermedios = com(|pk| {
        if let Packet::CarStatus(s) = pk {
            s.cars[0].visual_tyre_compound = 7;
        }
    });
    assert_eq!((chove, intermedios), (a_seco, a_seco));
}

/// Com o tema calado nada se diz, e cada paragem ou fecho conta uma observação no resumo da equipa, não uma
/// por pacote.
#[test]
fn a_muted_topic_is_not_handed_over_at_every_packet() {
    use Specialist::{Energy, Tyres};
    let observou = |p: &Pipeline, quem: Specialist| {
        let r = p.arbiter.team_summary();
        r.iter()
            .filter(|t| t.who == quem)
            .map(|t| t.observed)
            .sum::<u32>()
    };
    // Uma paragem.
    let paragem = |cala: bool| {
        let mut antes = None;
        let (p, _) = com_paragens_e(&corrida(), &[5], 60, |p, n| {
            if cala {
                p.prefs_mut().mute(Topic::Tyres);
            }
            if n == 6 && antes.is_none() {
                antes = Some(observou(p, Tyres));
            }
        });
        observou(&p, Tyres) - antes.unwrap()
    };
    assert!(paragem(true) <= paragem(false), "{}", paragem(true));
    // O piloto ouviu a ordem, e depois calou o combustível.
    let mut na_5 = None;
    let (p, ditas) = POUPA.corre(&corrida(), |p, n, _, _| {
        if n == 6 && na_5.is_none() {
            p.prefs_mut().mute(Topic::Fuel);
            na_5 = Some(observou(p, Energy));
        }
    });
    assert!(combustivel(&ditas).iter().all(|x| x.0 < 6), "{ditas:?}");
    let depois = observou(&p, Energy) - na_5.unwrap();
    // O fecho, e a leitura à justa das voltas a seguir a ele.
    assert!((1..=2).contains(&depois), "{depois}");
    assert!(!p.conselheiros.ordens.fuel, "a ordem não fica para sempre");
}

/// Em "só o essencial" não se ouve a leitura a meio do stint. Quando os pneus pioram e deixam de chegar ao
/// fim, o aviso sai na mesma.
#[test]
fn minimal_still_hears_that_the_tyres_will_not_last() {
    let quando = |detail: Detail| {
        let mut primeira = true;
        let (_, ditas) = corrida().corre(|p, n, _, pk| {
            if std::mem::take(&mut primeira) {
                p.prefs_mut().detail = detail;
            }
            if let Packet::CarDamage(d) = pk {
                // 3,7 % por volta até à 9, e 8 daí em diante.
                let gasto = 3.7 * f32::from(n.min(9) - 1) + 8.0 * f32::from(n.saturating_sub(9));
                d.cars[0].tyres_wear = [gasto; 4];
            }
        });
        let v = ditas.iter().filter(|d| d.1 == SAVE_TYRES);
        v.map(|d| d.0).collect::<Vec<_>>()
    };
    assert_eq!(quando(Detail::Normal), [9]);
    assert_eq!(quando(Detail::Minimal), [12]);
}

/// Bandeira vermelha na volta 7 e pneus novos na 8, sem o jogo contar uma paragem (⚠️ por confirmar no
/// jogo): a ordem de os poupar era para os outros. Um flashback não a perde.
#[test]
fn new_tyres_end_the_order_even_without_a_counted_stop() {
    let corre = |voltas: usize, volta_atras: Option<(u8, u8)>| {
        let mut ordem = Vec::new();
        let mut voltou = false;
        let (p, ditas) = Cena::nova(CORRIDA, voltas).corre(|p, n, ts, pk| {
            if let Packet::CarDamage(d) = pk {
                let gasto = if n < 8 {
                    5.2 * f32::from(n - 1)
                } else {
                    f32::from(n - 8)
                };
                d.cars[0].tyres_wear = [gasto; 4];
            }
            if let Some((em, para)) = volta_atras.filter(|v| v.0 == n)
                && !voltou
                && p.corrida.lap == n
                && p.distancia_volta > 1_000.0
            {
                voltou = true;
                p.undo_until(para, 900.0, f32::NEG_INFINITY, ts);
                // Lê-se logo a seguir, com menos uma volta de desgaste (do começo da de antes).
                p.on_datagram(&damage(0, 5.2 * f32::from(para - 1)), ts);
                p.rever_ordens();
                assert!(p.conselheiros.ordens.tyres, "volta {em}");
            }
            if p.conselheiros.ordens.tyres && ordem.last() != Some(&n) {
                ordem.push(n);
            }
        });
        assert!(ditas.iter().any(|d| d.1 == SAVE_TYRES), "{ditas:?}");
        (p, ordem)
    };
    let (_, ordem) = corre(11, None);
    let ultima = *ordem.last().unwrap();
    assert_eq!((ordem[0], ultima), (5, 8), "{ordem:?}");
    // Volta atrás com os mesmos pneus: menos gastos, mas são eles.
    let (_, ordem) = corre(7, Some((5, 4)));
    assert_eq!(*ordem.last().unwrap(), 7, "{ordem:?}");
    // Volta atrás para antes de os trocar.
    let (_, ordem) = corre(8, Some((8, 7)));
    assert!(ordem.contains(&8), "{ordem:?}");
}

#[test]
fn a_short_tank_is_said_every_three_laps_with_a_corner_in_between() {
    let (_, ditas) = FALTA.corre(&corrida(), |_, _, _, _| ());
    let v = combustivel(&ditas);
    let geral: Vec<u8> = v
        .iter()
        .filter(|x| asks_to_save_fuel(x.1))
        .map(|x| x.0)
        .collect();
    assert_eq!(geral, [4, 7, 10, 13], "{v:?}");
    let curvas: Vec<&(u8, &str)> = v.iter().filter(|x| x.1.starts_with("Levanta")).collect();
    assert_eq!(curvas.len(), 3, "{v:?}");
    // Quantas voltas tem não se diz a meio da corrida: o número quer dizer que chega, e não chega.
    assert_eq!(geral.len() + curvas.len(), v.len(), "{v:?}");
    // Uma por volta, nunca na da frase geral, e cada curva uma vez.
    for (i, c) in curvas.iter().enumerate() {
        assert!(v.iter().filter(|x| x.0 == c.0).count() == 1, "{v:?}");
        assert!(curvas[..i].iter().all(|x| x.1 != c.1), "{v:?}");
    }
    assert_eq!((curvas[0].0, curvas[1].0), (5, 6), "{v:?}");
}

#[test]
fn when_it_is_enough_it_is_said_once_and_then_nothing() {
    let (mut ordem, mut na_janela) = (Vec::new(), Vec::new());
    let (mut p, ditas) = POUPA.corre(&corrida(), |p, n, _, _| {
        if p.conselheiros.ordens.fuel && ordem.last() != Some(&n) {
            ordem.push(n);
        }
        let c = p.carro_na_janela();
        assert!(!(c.a_poupar && c.nao_chega), "volta {n}");
        if c.a_poupar && na_janela.last() != Some(&n) {
            na_janela.push(n);
        }
    });
    let v = combustivel(&ditas);
    // Pede-se na 4, reforça-se na 5, e daí em diante já chega ao que se gasta: calado, com a ordem em
    // vigor. (Nem se lhe dizem as voltas que tem a poupar.) Fecha quando chega sem poupar, e diz-se.
    assert_eq!(v[0], (4, SAVE_FUEL), "{v:?}");
    assert!(v[1].0 == 5 && v[1].1.starts_with("Levanta"), "{v:?}");
    let fecho = v.last().unwrap().0;
    // Com duas décimas de volta de sobra.
    let precisa = |n: u8| f32::from(VOLTAS - n + 1) + FUEL_SPARE_LAPS;
    let de_poupar = (6..=VOLTAS).find(|&n| POUPA.na_volta(n) / 2.0 >= precisa(n));
    assert_eq!(Some(fecho), de_poupar, "{v:?}");
    let chega: Vec<_> = v.iter().filter(|x| x.1.starts_with(TENS)).collect();
    assert_eq!(chega, [&(11, "Tens combustível para mais quatro voltas.")]);
    assert_eq!(ordem, (4..=fecho).collect::<Vec<_>>());
    // A janela mostra as voltas que tem a poupar: diz também que só chega assim, até lhe dizerem que já chega.
    assert_eq!(na_janela, (6..=fecho).collect::<Vec<_>>());
    assert!(p.conselheiros.ordens.lift.is_empty());
    // Na sombra, quanto se poupou em cada volta com a ordem em vigor: 2 menos 1,75 kg. A volta em que a ouviu
    // já ia começada, e não conta.
    let mut linhas = p.take_shadow();
    linhas.retain(|l| l.rule == LEVANTOU);
    assert!(linhas.len() >= 3, "{linhas:?}");
    assert!(linhas.iter().all(|l| l.lap >= 5), "{linhas:?}");
    let valor = |l: &ShadowLine, nome: &str| l.values.iter().find(|v| v.0 == nome).map(|v| v.1);
    for l in linhas.iter().filter(|l| l.lap > 5) {
        let g = valor(l, "poupou_g").unwrap();
        assert!((g - 250.0).abs() < 1.0, "{l:?}");
        assert!(l.would_say.is_empty());
    }
    let da_5 = linhas.iter().find(|l| l.lap == 5).unwrap();
    assert!(da_5.corner.is_some(), "{da_5:?}");
    // O piloto sintético nunca levanta antes de travar.
    assert_eq!(valor(da_5, "levantou_m"), Some(0.0));
    assert_eq!(valor(da_5, "asa_fechou"), None);
}

/// Com um carro perto não se manda levantar o pé. A frase geral, que se cumpre quando se puder, sai.
#[test]
fn nobody_is_asked_to_lift_with_a_car_around() {
    let perto = |a_m: f32| {
        let (_, ditas) = FALTA.corre(&corrida(), move |_, _, _, pk| {
            if let Packet::LapData(l) = pk {
                l.cars[1] = l.cars[0];
                let d = l.cars[0].lap_distance_m + a_m;
                l.cars[1].lap_distance_m = d.rem_euclid(LEN);
            }
        });
        let v = combustivel(&ditas);
        let geral = v.iter().filter(|x| asks_to_save_fuel(x.1)).count();
        let curvas = v.iter().filter(|x| x.1.starts_with("Levanta")).count();
        (geral, curvas)
    };
    assert_eq!(perto(1_000.0), (4, 3));
    assert_eq!(perto(40.0), (4, 0), "à frente");
    assert_eq!(perto(-40.0), (4, 0), "atrás");
}

#[test]
fn only_a_race_with_some_talk_is_told_where_to_lift() {
    let conta = |cena: Cena, detail: Detail| {
        let mut primeira = true;
        let (_, ditas) = FALTA.corre(&cena, |p, _, _, _| {
            if std::mem::take(&mut primeira) {
                p.prefs_mut().detail = detail;
            }
        });
        let v = combustivel(&ditas);
        let geral = v.iter().filter(|x| asks_to_save_fuel(x.1)).count();
        let curvas = v.iter().filter(|x| x.1.starts_with("Levanta")).count();
        (geral, curvas)
    };
    let mut quali = corrida();
    quali.modo = Some(DrivingMode::Qualifying);
    assert_eq!(conta(quali, Detail::Normal), (4, 0));
    assert_eq!(conta(Cena::nova(TREINO, 14), Detail::Normal), (0, 0));
    // "Só o essencial": a frase geral, sem o reforço.
    assert_eq!(conta(corrida(), Detail::Minimal), (4, 0));
}

/// Uma corrida com tudo o que os pneus e o combustível têm a dizer: a traseira gasta-se mais, `sobra` voltas
/// de combustível à partida, uma paragem no fim da volta 10 com os pneus novos frios, e um Safety Car que
/// sai com uma frase dos pneus à espera.
fn com_tudo(modo: Option<DrivingMode>, sobra: f32, tras: f32, frente: f32) -> Vec<(u8, String)> {
    let mut cena = Cena::nova(CORRIDA, VOLTAS.into());
    cena.modo = modo;
    let mut safety_car = 0;
    let (_, ditas) = cena.corre(|p, n, ts, pk| {
        // Na volta 9 a voz está ocupada, e o Safety Car sai com o que lá houver à espera.
        if n == 9 && p.distancia_volta < 700.0 {
            p.speaking_until_ms = ts + 100;
        }
        safety_car = u8::from(n == 9 && (300.0..1_500.0).contains(&p.distancia_volta));
        match pk {
            Packet::Session(s) => s.safety_car_status = safety_car,
            Packet::CarStatus(s) => {
                s.cars[0].fuel_in_tank = 2.0 * (f32::from(VOLTAS - n + 1) + sobra);
            }
            Packet::LapData(l) => {
                let eu = &mut l.cars[0];
                let onde = eu.lap_distance_m;
                eu.pit_status = u8::from(n == 10 && onde > LEN - 200.0 || n == 11 && onde < 300.0);
                eu.num_pit_stops = u8::from(n > 10);
            }
            Packet::CarTelemetry(t) => t.cars[0].tyres_inner_temperature = [60; 4],
            Packet::CarDamage(d) => {
                let feitas = f32::from(if n > 10 { n - 11 } else { n - 1 });
                let (t, f) = (feitas * tras, feitas * frente);
                d.cars[0].tyres_wear = [t, t, f, f];
            }
            _ => {}
        }
    });
    ditas
}

/// Uma corrida em modo de qualificação é como antes das regras de corrida: a lista de frases toda, tirada do
/// código de antes delas com estas mesmas corridas.
#[test]
fn a_race_in_qualifying_mode_says_what_it_always_said() {
    const POUPA: &str = SAVE_FUEL;
    const RITMO: &str = "Estás em ritmo, continua assim.";
    const SC: &str = "Safety Car.";
    const VERDE: &str = "Bandeira verde.";
    const SETE: &str = "Tens combustível para mais sete voltas.";
    let casos = [
        (
            (-0.5, 4.0, 2.6),
            vec![
                (4, POUPA),
                (5, RITMO),
                (5, "Tens combustível para mais nove voltas."),
                (7, POUPA),
                (9, SC),
                (9, "Tens combustível para mais cinco voltas."),
                (9, VERDE),
                (10, POUPA),
                (10, REAR_TYRES),
                (11, COLD),
                (13, POUPA),
            ],
        ),
        (
            (3.4, 4.0, 2.6),
            vec![
                (5, RITMO),
                (8, SETE),
                (9, SC),
                (9, REAR_TYRES),
                (9, VERDE),
                (11, COLD),
            ],
        ),
        (
            (-0.25, 2.0, 1.6),
            vec![(5, RITMO), (9, SC), (9, VERDE), (11, COLD)],
        ),
        (
            (3.4, 1.5, 1.5),
            vec![(5, RITMO), (8, SETE), (9, SC), (9, VERDE), (11, COLD)],
        ),
    ];
    for ((sobra, tras, frente), antes) in casos {
        let ditas = com_tudo(Some(DrivingMode::Qualifying), sobra, tras, frente);
        let ditas: Vec<_> = ditas.iter().map(|d| (d.0, d.1.as_str())).collect();
        assert_eq!(ditas, antes, "{sobra} {tras} {frente}");
    }
    // Com as regras de corrida, atrás do Safety Car não se fala dos pneus: a frase espera por ele.
    let ditas = com_tudo(None, 3.4, 4.0, 2.6);
    let onde = |t: &str| ditas.iter().position(|d| d.1 == t);
    let (sc, verde) = (onde(SC).unwrap(), onde(VERDE).unwrap());
    let atras = &ditas[sc..verde];
    assert!(!atras.iter().any(|d| d.1 == REAR_TYRES), "{ditas:?}");
    assert!(onde(REAR_TYRES).is_some_and(|i| i > verde), "{ditas:?}");
}

/// Doze voltas de combustível a dez do fim diz-se doze. E sem se saber quantas faltam, a conta sai na
/// mesma.
#[test]
fn the_number_of_laps_is_the_true_one() {
    let sobra = Deposito {
        sobra: 2.3,
        ..FALTA
    };
    let (p, ditas) = sobra.corre(&corrida(), |_, _, _, _| ());
    // Na 8 faltam sete.
    assert_eq!(
        combustivel(&ditas),
        [(8, "Tens combustível para mais nove voltas.")]
    );
    let (n, faltam) = p.carro_na_janela().combustivel.unwrap();
    assert!(
        (n - 3.3).abs() < 1e-3 && faltam == Some(1),
        "{n} {faltam:?}"
    );
    assert!(!p.carro_na_janela().nao_chega);
    let (p, ditas) = sobra.corre(&corrida(), |_, _, _, pk| {
        if let Packet::Session(s) = pk {
            s.total_laps = 0;
        }
    });
    assert_eq!(combustivel(&ditas), []);
    let (n, faltam) = p.carro_na_janela().combustivel.unwrap();
    assert!((n - 3.3).abs() < 1e-3 && faltam.is_none(), "{n} {faltam:?}");
}

/// Sobraram 2,4 voltas: diz-se no resumo de uma corrida normal vista inteira, e nunca em pista.
#[test]
fn fuel_to_spare_is_only_said_after_a_normal_race() {
    const SOBRA: Deposito = Deposito {
        sobra: 2.45,
        ..FALTA
    };
    let resumo = |voltas: usize, muda: fn(&mut Pipeline, u8, u64, &mut Packet)| {
        let cena = Cena::nova(CORRIDA, voltas);
        let mut agora = 0;
        let (mut p, ditas) = SOBRA.corre(&cena, |p, n, ts, pk| {
            agora = ts;
            // O depósito desce ao longo da volta.
            if let Packet::CarStatus(s) = pk {
                s.cars[0].fuel_in_tank -= 2.0 * p.distancia_volta / LEN;
            }
            muda(p, n, ts, pk);
        });
        assert!(!ditas.iter().any(|d| d.1.contains("Sobraram")), "{ditas:?}");
        // Cortou a meta.
        let meta = lap_data(voltas as u8 + 1, 5.0, 60, 50_000);
        p.on_datagram(&meta, agora + 20);
        p.on_datagram(&lights(b"SEND"), agora + 40);
        let r = p.take_end_summary();
        assert!(r[0].starts_with("Sessão terminada"), "{r:?}");
        r.into_iter().find(|t| t.contains("Sobraram"))
    };
    let normal = resumo(14, |_, _, _, _| ());
    let esperado =
        "Sobraram 2,4 voltas de combustível. Numa corrida igual podes levar menos 1 volta.";
    assert_eq!(normal.as_deref(), Some(esperado));
    // Choveu, houve Safety Car ou bandeira vermelha: não se compara com uma corrida normal.
    let chuva = resumo(14, |_, n, _, pk| {
        if let Packet::Session(s) = pk {
            s.weather = if n == 9 { 3 } else { 1 };
        }
    });
    assert_eq!(chuva, None);
    let safety_car = resumo(14, |_, n, _, pk| {
        if let Packet::Session(s) = pk {
            s.safety_car_status = u8::from(n == 9);
        }
    });
    assert_eq!(safety_car, None);
    let vermelha = resumo(14, |p, n, ts, pk| {
        if n == 9 && matches!(pk, Packet::CarDamage(_)) {
            p.on_datagram(&lights(b"RDFL"), ts);
        }
    });
    assert_eq!(vermelha, None);
    // Quase toda atrás de outro carro: gasta-se menos.
    assert_eq!(resumo(14, atras_ate::<12>), None);
    assert_eq!(resumo(14, atras_ate::<4>).as_deref(), Some(esperado));
    // O jogo fechou-se a meio.
    assert_eq!(resumo(9, |_, _, _, _| ()), None);
}

/// Até à volta `ATE`, o piloto vai a 0,4 s do carro da frente. Depois, a nove segundos.
fn atras_ate<const ATE: u8>(_: &mut Pipeline, n: u8, _: u64, pk: &mut Packet) {
    if let Packet::LapData(l) = pk {
        let (metros, ms) = if n <= ATE {
            (20.0, 400)
        } else {
            (900.0, 9_000)
        };
        l.cars[1] = l.cars[0];
        (l.cars[0].car_position, l.cars[1].car_position) = (2, 1);
        l.cars[1].lap_distance_m = (l.cars[0].lap_distance_m + metros).rem_euclid(LEN);
        l.cars[0].delta_to_car_in_front_ms = ms;
    }
}

/// Para no fim das voltas `paragens`: entra nas boxes a 200 m da meta e sai a 300 m da volta seguinte,
/// com outros pneus, a `graus`. Cada jogo gasta 2 % por volta.
fn com_paragens(cena: &Cena, paragens: &'static [u8], graus: u8) -> (Pipeline, Vec<(u8, String)>) {
    com_paragens_e(cena, paragens, graus, |_, _| ())
}

/// O mesmo; `muda` mexe no agente antes de cada pacote.
fn com_paragens_e(
    cena: &Cena,
    paragens: &'static [u8],
    graus: u8,
    mut muda: impl FnMut(&mut Pipeline, u8),
) -> (Pipeline, Vec<(u8, String)>) {
    cena.corre(move |p, n, _, pk| {
        muda(p, n);
        para_nas_boxes(paragens, graus, n, pk);
    })
}

pub(super) fn para_nas_boxes(paragens: &[u8], graus: u8, n: u8, pk: &mut Packet) {
    match pk {
        Packet::LapData(l) => {
            let eu = &mut l.cars[0];
            let onde = eu.lap_distance_m;
            let a_entrar = paragens.contains(&n) && onde > LEN - 200.0;
            let a_sair = paragens.contains(&(n - 1)) && onde < 300.0;
            eu.pit_status = u8::from(a_entrar || a_sair);
            eu.num_pit_stops = paragens.iter().filter(|p| **p < n).count() as u8;
        }
        Packet::CarTelemetry(t) => t.cars[0].tyres_inner_temperature = [graus; 4],
        Packet::CarDamage(d) => {
            let desde = paragens
                .iter()
                .rev()
                .find(|p| **p < n)
                .copied()
                .unwrap_or(0);
            d.cars[0].tyres_wear = [2.0 * f32::from(n - 1 - desde); 4];
        }
        _ => {}
    }
}

#[test]
fn at_every_stop_the_driver_is_told_to_warm_the_tyres() {
    let quando = |ditas: &[(u8, String)], t: &str| -> Vec<u8> {
        ditas.iter().filter(|d| d.1 == t).map(|d| d.0).collect()
    };
    let (_, ditas) = com_paragens(&corrida(), &[5, 10], 60);
    assert_eq!(quando(&ditas, OUT_LAP), [6, 11], "{ditas:?}");
    assert!(quando(&ditas, COLD).is_empty(), "{ditas:?}");
    // Já quentes, ou sem o jogo dizer a temperatura.
    for graus in [90, 0] {
        let (_, ditas) = com_paragens(&corrida(), &[5, 10], graus);
        assert!(quando(&ditas, OUT_LAP).is_empty(), "{graus}: {ditas:?}");
    }
    // Passou a meta nas boxes, e nela ouviu que o combustível já chega: ouvem-se as duas.
    let (_, ditas) = POUPA.corre(&corrida(), |_, n, _, pk| para_nas_boxes(&[10], 60, n, pk));
    assert!(
        ditas.iter().any(|d| d.0 == 11 && d.1.starts_with(TENS)),
        "{ditas:?}"
    );
    assert_eq!(quando(&ditas, OUT_LAP), [11], "{ditas:?}");
    // Num treino fica a frase de sempre.
    let (_, ditas) = com_paragens(&Cena::nova(TREINO, 8), &[5], 60);
    assert!(quando(&ditas, OUT_LAP).is_empty(), "{ditas:?}");
    assert_eq!(quando(&ditas, COLD), [6], "{ditas:?}");
    // Com pneus de chuva não se sabe a que temperatura trabalham.
    let mut onde = 0;
    let (_, ditas) = corrida().corre(|_, n, _, pk| match pk {
        Packet::LapData(l) => {
            onde = n;
            l.cars[0].pit_status = u8::from(n == 6 && l.cars[0].lap_distance_m < 300.0);
        }
        Packet::CarStatus(s) => s.cars[0].visual_tyre_compound = if onde > 5 { 7 } else { 16 },
        Packet::CarTelemetry(t) => t.cars[0].tyres_inner_temperature = [60; 4],
        _ => {}
    });
    assert!(quando(&ditas, OUT_LAP).is_empty(), "{ditas:?}");
}

/// Pneus que chegam bem ao fim: diz-se uma vez por jogo, e a janela mostra a conta.
#[test]
fn fine_tyres_are_said_once_per_set_and_shown_in_the_window() {
    let bem = "Os pneus estão bem.";
    let mut cena = corrida();
    cena.janela = (7, 9);
    let (p, ditas) = com_paragens(&cena, &[7], 90);
    let quando: Vec<u8> = ditas.iter().filter(|d| d.1 == bem).map(|d| d.0).collect();
    assert_eq!(quando.len(), 2, "{ditas:?}");
    assert!(quando[0] <= 6 && quando[1] >= 11, "{ditas:?}");
    assert!(!ditas.iter().any(|d| d.1 == SAVE_TYRES), "{ditas:?}");
    let v = p.carro_na_janela().pneus.unwrap();
    // Medido ao passar a meta: na última passagem, 10 %, e 2 % por volta.
    assert_eq!((v.worst_now, v.worst_at_end), (10.0, Some(12.0)));
    // Fora de uma corrida não há stint.
    let (p, _) = com_paragens(&Cena::nova(TREINO, 6), &[], 90);
    assert_eq!(p.carro_na_janela(), CarroNaJanela::default());
    // Com um furo não estão bem.
    let (_, ditas) = corrida().corre(|_, _, _, pk| {
        if let Packet::CarDamage(d) = pk {
            d.cars[0].tyres_damage = [0, 0, 30, 0];
        }
    });
    assert!(!ditas.iter().any(|d| d.1 == bem), "{ditas:?}");
}

/// O furo chega enquanto a frase espera pela vez: já não se diz.
#[test]
fn a_puncture_takes_back_fine_tyres() {
    const BEM: &str = "Os pneus estão bem.";
    // A voz está ocupada nos primeiros dois segundos de cada volta: a frase tem de esperar.
    let corre = |furo: bool| {
        let (mut volta, mut desde, mut esperou) = (0, 0, false);
        let (_, ditas) = corrida().corre(|p, n, ts, pk| {
            if volta != n {
                (volta, desde) = (n, ts);
            }
            if ts < desde + 2_000 {
                p.speaking_until_ms = ts + 100;
            }
            esperou |= p.arbiter.pending().iter().any(|m| m.text == BEM);
            if let Packet::CarDamage(d) = pk {
                d.cars[0].tyres_wear = [2.0 * f32::from(n - 1); 4];
                d.cars[0].tyres_damage = [if furo && esperou { 90 } else { 0 }; 4];
            }
        });
        assert!(esperou, "{ditas:?}");
        ditas.iter().filter(|d| d.1 == BEM).count()
    };
    assert_eq!((corre(false), corre(true)), (1, 0));
}

/// Enquanto faltar combustível, um flashback não perde a ordem nem as curvas que já se disseram. (Quando a
/// conta fecha: [`a_flashback_does_not_lose_that_it_is_enough`].)
#[test]
fn a_flashback_keeps_the_fuel_order_while_it_is_short() {
    let (mut p, _) = FALTA.corre(&Cena::nova(CORRIDA, 6), |_, _, _, _| ());
    assert!(p.conselheiros.ordens.fuel && p.carro_na_janela().nao_chega);
    let n = p.conselheiros.ordens.lift.len();
    assert!(n > 0);
    p.undo_until(5, 500.0, f32::NEG_INFINITY, 900_000);
    assert!(p.conselheiros.ordens.fuel, "continua a faltar");
    assert_eq!(p.conselheiros.ordens.lift.len(), n);
    // Sessão nova: nada fica.
    p.on_datagram(&with_uid(race_session(VOLTAS, 0, 0), 77), 950_000);
    assert!(!p.conselheiros.ordens.fuel && p.conselheiros.ordens.lift.is_empty());
    assert_eq!(p.carro_na_janela(), CarroNaJanela::default());
}
