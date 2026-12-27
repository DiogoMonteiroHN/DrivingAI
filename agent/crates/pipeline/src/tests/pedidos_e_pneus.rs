//! Onde os pedidos do piloto se cruzam com as leituras dos pneus e do combustível, com o agente todo: a
//! pergunta e a leitura dizem a mesma verdade e não a dizem duas vezes, e a volta em que ele disse que para
//! manda no que se diz até lá. **Tudo sintético.**

use super::conselheiros::{CORRIDA, Cena, VOLTAS};
use super::mudancas::{Ensaio, cedo};
use super::pneus::{Deposito, FALTA, numeros_verdadeiros, obedece, para_nas_boxes, volta_do_fecho};
use super::*;
use crate::conselheiros::{CHEGA, LEVANTAR, SAIDA};
use crate::especialistas::{DESGASTE, STINT};
use crate::pedidos::e_resposta;
use drivingai_engineer::Detail;
use drivingai_engineer::car_health::{SAVE_FUEL, WORN};
use drivingai_engineer::speech::corrida::{BOX_NESTA_VOLTA, PNEUS_BEM, VER_PAINEL};
use drivingai_engineer::stint::{REAR_TYRES, SAVE_TYRES};

const PNEUS: &str = "Como estão os pneus?";
const COMB: &str = "Quanto combustível tenho?";

/// Uma frase que se ouviu: a volta, a chave e o texto.
type Dita = (u8, String, String);

/// Uma corrida de [`VOLTAS`] em que o piloto fala ao rádio.
#[derive(Clone)]
struct Conversa {
    /// O que os pneus de trás e os da frente gastam por volta (%).
    gasta: (f32, f32),
    janela: (u8, u8),
    deposito: Option<Deposito>,
    /// O que ele diz, e onde: a volta e os metros.
    diz: Vec<(u8, f32, &'static str)>,
    /// Até estes metros desta volta a voz está ocupada.
    ocupada: Option<(u8, f32)>,
    /// Entra nas boxes no fim destas voltas.
    paragens: &'static [u8],
    calado: Option<Topic>,
    detail: Detail,
}

impl Conversa {
    fn nova(tras: f32, frente: f32) -> Self {
        Self {
            gasta: (tras, frente),
            janela: (0, 0),
            deposito: None,
            diz: Vec::new(),
            ocupada: None,
            paragens: &[],
            calado: None,
            detail: Detail::Normal,
        }
    }

    fn diz(mut self, isto: &[(u8, f32, &'static str)]) -> Self {
        self.diz = isto.to_vec();
        self
    }

    fn corre(&self) -> (Pipeline, Vec<Dita>) {
        self.corre_e(|_, _, _, _| ())
    }

    fn corre_e(
        &self,
        mut muda: impl FnMut(&mut Pipeline, u8, u64, &mut Packet),
    ) -> (Pipeline, Vec<Dita>) {
        let mut cena = Cena::nova(CORRIDA, VOLTAS.into());
        cena.janela = self.janela;
        let mut diz = self.diz.clone();
        let (mut ditas, mut lidas) = (Vec::new(), 0);
        let mut le = |p: &Pipeline| {
            lidas = lidas.min(p.said.len());
            let novas = p.said[lidas..].iter();
            ditas.extend(novas.map(|s| (s.lap, s.key.clone(), s.text.clone())));
            lidas = p.said.len();
        };
        let (p, _) = cena.corre(|p, n, ts, pk| {
            le(p);
            p.prefs_mut().detail = self.detail;
            if let Some(t) = self.calado {
                p.prefs_mut().mute(t);
            }
            // Os pneus novos saem frios.
            let graus = if self.paragens.contains(&(n - 1)) {
                60
            } else {
                90
            };
            para_nas_boxes(self.paragens, graus, n, pk);
            match pk {
                Packet::CarDamage(d) => {
                    let paradas = self.paragens.iter().rev();
                    let desde = paradas.copied().find(|&v| v < n).unwrap_or(0);
                    let voltas = f32::from(n - 1 - desde);
                    let (t, f) = (self.gasta.0 * voltas, self.gasta.1 * voltas);
                    d.cars[0].tyres_wear = [t, t, f, f];
                }
                Packet::CarStatus(s) => {
                    if let Some(d) = self.deposito {
                        s.cars[0].fuel_in_tank = d.na_volta(n);
                    }
                }
                _ => {}
            }
            muda(p, n, ts, pk);
            let aqui = (p.corrida.lap, p.distancia_volta);
            if self.ocupada.is_some_and(|(v, m)| aqui.0 == v && aqui.1 < m) {
                p.speaking_until_ms = ts + 100;
            }
            if let Some(&(v, m, t)) = diz.first()
                && aqui >= (v, m)
            {
                diz.remove(0);
                assert!(p.on_driver_said(t, ts).is_some(), "{t}");
            }
        });
        le(&p);
        (p, ditas)
    }
}

/// As voltas em que se ouviu isto.
fn quando(ditas: &[Dita], texto: &str) -> Vec<u8> {
    let v = ditas.iter().filter(|d| d.2 == texto);
    v.map(|d| d.0).collect()
}

/// O que se ouviu por ele ter pedido.
fn respostas(ditas: &[Dita]) -> Vec<&str> {
    let r = ditas.iter().filter(|d| e_resposta(&d.1));
    r.map(|d| d.2.as_str()).collect()
}

/// A leitura a meio do stint cai na volta 9. Quem pergunta ouve sempre a resposta; a leitura que esperava pela
/// vez, ou que ia dizer o mesmo pouco depois, já não se diz.
#[test]
fn fine_tyres_are_not_said_twice_to_who_asks() {
    let bem = |diz: &[(u8, f32, &'static str)]| {
        let c = Conversa {
            ocupada: Some((9, 300.0)),
            ..Conversa::nova(2.0, 2.0).diz(diz)
        };
        let (_, ditas) = c.corre();
        assert_eq!(respostas(&ditas).len(), diz.len(), "{ditas:?}");
        quando(&ditas, PNEUS_BEM)
    };
    assert_eq!(bem(&[]), [9]);
    // As duas à espera ao mesmo tempo.
    assert_eq!(bem(&[(9, 50.0, PNEUS)]), [9]);
    assert_eq!(bem(&[(7, 500.0, PNEUS)]), [7]);
    // Já lá vão umas voltas: a leitura faz falta.
    assert_eq!(bem(&[(5, 500.0, PNEUS)]), [5, 9]);
    // Já a ouviu, e pergunta.
    assert_eq!(bem(&[(10, 500.0, PNEUS)]), [9, 10]);
}

/// Pneus bons agora que a este ritmo acabam gastos: a leitura vai pedir para os poupar, e a resposta de antes
/// não diz que estão bem.
#[test]
fn the_answer_does_not_say_the_opposite_of_the_reading() {
    let (_, ditas) = Conversa::nova(3.7, 3.7).diz(&[(6, 500.0, PNEUS)]).corre();
    assert_eq!(respostas(&ditas), [VER_PAINEL]);
    assert_eq!(quando(&ditas, SAVE_TYRES), [9], "{ditas:?}");
    assert!(quando(&ditas, PNEUS_BEM).is_empty());
}

/// Perguntou quando o engenheiro lhe ia mandar poupar os pneus: ouve-o uma vez, e a ordem fica em vigor. Com o
/// tema calado, ou em "só o essencial" (onde a leitura a meio não se diz), só respondeu.
#[test]
fn the_answer_takes_the_place_of_the_order_that_was_due() {
    let com = |gasta: (f32, f32), volta: u8, muda: fn(&mut Conversa)| {
        let mut c = Conversa::nova(gasta.0, gasta.1).diz(&[(volta, 50.0, PNEUS)]);
        c.ocupada = Some((volta, 300.0));
        muda(&mut c);
        let (p, ditas) = c.corre();
        (p, ditas)
    };
    for (gasta, volta, ordem) in [
        ((5.2, 5.2), 5, SAVE_TYRES),
        ((3.7, 3.7), 9, SAVE_TYRES),
        ((4.0, 2.6), 9, REAR_TYRES),
    ] {
        let (p, ditas) = com(gasta, volta, |_| ());
        assert_eq!(quando(&ditas, ordem), [volta], "{ditas:?}");
        assert_eq!(respostas(&ditas), [ordem]);
        assert!(!ditas.iter().any(|d| d.1 == STINT), "{ditas:?}");
        assert!(p.conselheiros.ordens.tyres, "{ordem}");
    }
    for (gasta, volta, muda) in [
        (
            (5.2, 5.2),
            5,
            (|c| c.calado = Some(Topic::Tyres)) as fn(&mut Conversa),
        ),
        ((3.7, 3.7), 9, |c| c.detail = Detail::Minimal),
    ] {
        let (p, ditas) = com(gasta, volta, muda);
        assert_eq!(respostas(&ditas), [SAVE_TYRES], "{ditas:?}");
        assert!(!p.conselheiros.ordens.tyres, "{ditas:?}");
    }
    // "Pneus gastos" também se ouve uma vez.
    let (_, ditas) = com((6.0, 6.0), 10, |_| ());
    assert_eq!(respostas(&ditas), [WORN]);
    assert_eq!(quando(&ditas, WORN), [10], "{ditas:?}");
    assert!(!ditas.iter().any(|d| d.1 == DESGASTE), "{ditas:?}");
}

/// Ouvida como resposta ou por si, a ordem de poupar os pneus cala os conselhos que os gastam.
#[test]
fn an_order_heard_as_an_answer_silences_what_wears_the_tyres() {
    let com = |diz: &str| {
        let mut e = Ensaio::corrida();
        for v in 1..=9u8 {
            e.cena.desgaste = 3.0 + 3.5 * f32::from(v - 1);
            let c = if v < 5 { TRACK } else { cedo() };
            let mut disse = false;
            for (de, ate) in [(0.0, 60.0), (60.0, LEN + 1.0)] {
                if v == 5 && !disse {
                    // A voz fica ocupada: a ordem e a resposta esperam as duas.
                    e.p.speaking_until_ms = e.now + 3_000;
                }
                e.troco(v, &c, de..ate, |_, _| ());
                if v == 5 && !disse {
                    disse = true;
                    e.p.on_driver_said(diz, e.now);
                }
            }
        }
        let mais_tarde = e.falas.iter().filter(|f| f.2.contains("mais tarde"));
        (e.quando(SAVE_TYRES), mais_tarde.count())
    };
    assert_eq!(com(PNEUS), (vec![5], 0));
    assert_eq!(com("Qual é a minha melhor volta?"), (vec![5], 0));
}

/// A resposta diz a ordem que está em vigor, e não outra; atrás do Safety Car não há nenhuma para cumprir.
#[test]
fn the_answer_is_the_order_in_force() {
    let com = |gasta: (f32, f32), sc: bool| {
        let c = Conversa::nova(gasta.0, gasta.1).diz(&[(10, 1_500.0, PNEUS)]);
        let (_, ditas) = c.corre_e(|p, n, _, pk| {
            let aqui = n == 10 && (1_000.0..3_000.0).contains(&p.distancia_volta);
            if let Packet::Session(s) = pk {
                s.safety_car_status = u8::from(sc && aqui);
            }
        });
        let r = respostas(&ditas);
        assert_eq!(r.len(), 1, "{ditas:?}");
        r[0].to_string()
    };
    for (gasta, ordem) in [((4.0, 2.6), REAR_TYRES), ((4.6, 4.6), SAVE_TYRES)] {
        assert_eq!(com(gasta, false), ordem);
        assert_eq!(com(gasta, true), VER_PAINEL);
    }
}

/// Um furo enquanto a leitura e a resposta esperavam: a leitura sai da fila, e a resposta diz o que há agora.
#[test]
fn a_puncture_changes_the_answer_and_takes_back_the_reading() {
    let mut c = Conversa::nova(2.0, 2.0).diz(&[(9, 50.0, PNEUS)]);
    c.ocupada = Some((9, 700.0));
    let (mut leitura, mut resposta) = (false, false);
    let (_, ditas) = c.corre_e(|p, n, _, pk| {
        let espera = |k: &str| {
            p.arbiter
                .pending()
                .iter()
                .any(|m| m.key == k && m.text == PNEUS_BEM)
        };
        leitura |= espera(STINT);
        resposta |= espera("voice_reply.tyres");
        if let Packet::CarDamage(d) = pk
            && (n, p.distancia_volta) >= (9, 200.0)
        {
            d.cars[0].tyres_damage = [0, 0, 90, 0];
        }
    });
    assert!(leitura && resposta, "{ditas:?}");
    assert_eq!(respostas(&ditas), [VER_PAINEL]);
    assert!(quando(&ditas, PNEUS_BEM).is_empty(), "{ditas:?}");
}

/// Quem pergunta pelo combustível em todas as voltas não deixa de poupar antes de tempo: chega ao fim, e
/// enquanto só chega por estar a poupar a resposta é a ordem.
#[test]
fn asking_about_the_fuel_does_not_make_him_stop_saving() {
    for (sobra, poupa) in [(-0.4, 1.9), (-0.5, 1.86), (-0.6, 1.8)] {
        let (mut perguntou, mut so_a_poupar, mut ordem) = (4, 0, 0);
        let (kg, ouvidas) = obedece(sobra, poupa, |p, n, ts, _| {
            if n > perguntou && p.corrida.lap == n && p.distancia_volta > 500.0 {
                perguntou = n;
                let r = p.on_driver_said(COMB, ts).unwrap();
                let a_poupar = p.so_chega_a_poupar();
                assert_eq!(r == SAVE_FUEL, a_poupar, "volta {n}: {r}");
                so_a_poupar += u8::from(a_poupar);
            }
            if p.conselheiros.ordens.fuel {
                ordem = n;
            }
        });
        assert!(kg >= 0.0, "{sobra} {poupa}: {kg}, {ouvidas:?}");
        assert!(so_a_poupar >= 3, "{so_a_poupar}: {ouvidas:?}");
        numeros_verdadeiros(&ouvidas);
        // Até lhe dizerem que chega, a ordem está em vigor.
        let chega = ouvidas.iter().find(|o| o.chega()).unwrap();
        assert_eq!(ordem, chega.volta, "{ouvidas:?}");
    }
}

/// Já chega, e ele pergunta enquanto a frase espera pela vez: ouve-o uma vez, com o mesmo número.
#[test]
fn enough_fuel_is_not_said_twice_to_who_asks() {
    let fecho = volta_do_fecho(-0.5, 1.8);
    let com = |pergunta: bool| {
        let (mut disse, mut esperou) = (false, false);
        let (kg, ouvidas) = obedece(-0.5, 1.8, |p, n, ts, _| {
            if (p.corrida.lap, n) == (fecho, fecho) && p.distancia_volta < 60.0 {
                p.speaking_until_ms = ts + 100;
                if p.arbiter.waiting(CHEGA) {
                    esperou = true;
                    if pergunta && !disse {
                        disse = true;
                        p.on_driver_said(COMB, ts);
                    }
                }
            }
        });
        assert!(esperou && kg >= 0.0, "{ouvidas:?}");
        let chega = ouvidas.iter().filter(|o| o.chega());
        chega
            .map(|o| (o.volta, o.texto.clone()))
            .collect::<Vec<_>>()
    };
    let sem = com(false);
    let no_fecho = sem.iter().filter(|c| c.0 == fecho).count();
    assert_eq!(no_fecho, 1, "{sem:?}");
    assert_eq!(com(true), sem);
}

/// Na volta em que ele disse que para calam-se os pneus e o "levanta o pé". Depois da paragem, com pneus novos
/// frios, ouve-se "Volta de saída".
#[test]
fn on_the_lap_he_stops_tyres_and_lifting_wait_for_the_out_lap() {
    let com = |gasta: f32, pede: bool| {
        let mut c = Conversa::nova(gasta, gasta);
        c.deposito = Some(FALTA);
        if pede {
            c = c.diz(&[(4, 3_600.0, "Box na próxima volta.")]);
            c.paragens = &[5];
        }
        let (_, ditas) = c.corre();
        let na_5 = |k: &str| ditas.iter().filter(|d| d.0 == 5 && d.1 == k).count();
        ((na_5(STINT), na_5(LEVANTAR)), ditas)
    };
    // Sem a paragem, na 5 manda-se levantar o pé; ou, se os pneus não chegam ao fim, poupá-los.
    for (gasta, sem) in [(2.0, (0, 1)), (5.2, (1, 0))] {
        let (r, ditas) = com(gasta, false);
        assert_eq!(r, sem, "{ditas:?}");
        let (r, ditas) = com(gasta, true);
        assert_eq!(r, (0, 0), "{ditas:?}");
        assert_eq!(quando(&ditas, BOX_NESTA_VOLTA), [5], "{ditas:?}");
        let saida = ditas.iter().filter(|d| d.1 == SAIDA);
        assert_eq!(saida.map(|d| d.0).collect::<Vec<_>>(), [6], "{ditas:?}");
    }
}

/// Uma paragem pedida para daqui a uma ou duas voltas: já não se diz que os pneus aguentam, nem se manda
/// poupá-los. Se afinal não para, volta-se a dizer o que for verdade.
#[test]
fn a_stop_in_a_couple_of_laps_silences_the_readings() {
    let com = |gasta: f32, paragens: &'static [u8], diz: &[(u8, f32, &'static str)]| {
        let mut c = Conversa::nova(gasta, gasta).diz(diz);
        c.paragens = paragens;
        c.corre().1
    };
    // Sem o pedido a leitura é na 9.
    let ditas = com(2.0, &[10], &[(8, 500.0, "Vou parar na volta dez.")]);
    assert!(quando(&ditas, PNEUS_BEM).is_empty(), "{ditas:?}");
    let ditas = com(
        2.0,
        &[],
        &[
            (8, 500.0, "Vou parar na volta dez."),
            (10, 500.0, "Afinal não."),
        ],
    );
    assert_eq!(quando(&ditas, PNEUS_BEM), [11], "{ditas:?}");
    // Sem o pedido a ordem é na 5.
    let vai_parar = (4, 500.0, "Vou parar na volta seis.");
    let ditas = com(5.2, &[6], &[vai_parar, (5, 500.0, PNEUS)]);
    assert!(quando(&ditas, SAVE_TYRES).is_empty(), "{ditas:?}");
    // Para a volta que falta estão bem, e é o que ouve quem pergunta.
    assert_eq!(respostas(&ditas)[1..], [PNEUS_BEM]);
    // Mais longe, os pneus têm de lá chegar: conta-se até essa volta.
    let ditas = com(5.2, &[13], &[(4, 500.0, "Vou parar na volta treze.")]);
    assert_eq!(quando(&ditas, SAVE_TYRES), [5], "{ditas:?}");
    let ditas = com(5.2, &[9], &[(4, 500.0, "Vou parar na volta nove.")]);
    assert!(quando(&ditas, SAVE_TYRES).is_empty(), "{ditas:?}");
}

/// A leitura já esperava pela vez quando ele pediu para parar na volta seguinte: sai da fila.
#[test]
fn a_reading_that_was_waiting_leaves_when_he_asks_to_stop() {
    let com = |diz: &[(u8, f32, &'static str)]| {
        let mut c = Conversa::nova(2.0, 2.0).diz(diz);
        c.ocupada = Some((9, 700.0));
        let mut esperou = false;
        let (_, ditas) = c.corre_e(|p, _, _, _| esperou |= p.arbiter.waiting(STINT));
        assert!(esperou);
        quando(&ditas, PNEUS_BEM)
    };
    let pede = (9, 300.0, "Box na próxima volta.");
    assert_eq!(com(&[]), [9]);
    assert_eq!(com(&[pede, (9, 2_500.0, "Afinal não.")]), [10]);
}

/// Pediu para parar na 12, e a leitura a meio do stint passou da 8 para a 7. Um flashback com ela à espera: se
/// volta para antes do pedido, desfaz os dois; se não, só a leitura. Diz-se uma vez, na volta certa.
#[test]
fn a_flashback_undoes_the_request_and_the_reading_together() {
    let com = |pede: bool, volta_a: Option<(u8, f32)>| {
        let mut e = Ensaio::corrida();
        e.cena.total = VOLTAS;
        let anda = |e: &mut Ensaio, v: u8, de: f32, ate: f32| {
            e.cena.desgaste = 2.0 * f32::from(v);
            e.troco(v, &TRACK, de..ate, |_, _| ());
        };
        for v in 1..=4 {
            anda(&mut e, v, 0.0, LEN + 1.0);
        }
        anda(&mut e, 5, 0.0, 500.0);
        if pede {
            e.p.on_driver_said("Vou parar na volta doze.", e.now);
        }
        anda(&mut e, 5, 500.0, LEN + 1.0);
        anda(&mut e, 6, 0.0, LEN + 1.0);
        let (mut v, mut de) = (7, 0.0);
        if let Some((volta, d)) = volta_a {
            e.p.speaking_until_ms = e.now + 60_000;
            anda(&mut e, 7, 0.0, 200.0);
            assert_eq!(e.p.arbiter.waiting(STINT), pede);
            // A voz fica livre já depois do flashback.
            e.p.speaking_until_ms = e.now + 500;
            (v, de) = (volta, d);
        }
        anda(&mut e, v, de, LEN + 1.0);
        let pedida = e.p.paragem().and_then(|p| p.pedida);
        for v in v + 1..=11 {
            anda(&mut e, v, 0.0, LEN + 1.0);
        }
        (pedida, e.quando(PNEUS_BEM))
    };
    assert_eq!(com(false, None), (None, vec![8]));
    assert_eq!(com(true, None), (Some(12), vec![7]));
    assert_eq!(com(true, Some((5, 100.0))), (None, vec![8]));
    assert_eq!(com(true, Some((5, 1_500.0))), (Some(12), vec![7]));
    assert_eq!(com(true, Some((6, 1_500.0))), (Some(12), vec![7]));
}
