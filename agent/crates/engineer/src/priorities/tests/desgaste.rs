//! O que os pneus a gastar-se fazem às prioridades. **Tudo inventado**, na pista dos outros testes.

use super::*;

/// Um sorteio que dá sempre o mesmo, entre 0 e 1.
fn sorte(a: u64, b: u64) -> f32 {
    let mut x = a.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ b.wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x ^= x >> 31;
    x = x.wrapping_mul(0x94D0_49BB_1331_11EB);
    x ^= x >> 29;
    (x % 10_000) as f32 / 10_000.0
}

impl Corrida {
    /// Uma volta em que o pneu mais gasto sobe `gasta` pontos, aos poucos.
    fn gasta(&mut self, erros: &[(u8, Erro, f32)], gasta: f32) {
        let carro = self.carro.expect("o carro");
        let antes = carro.wear_pct.unwrap_or(0.0);
        let com = |parte: f32| {
            let wear_pct = Some(antes + gasta * parte);
            Some(CarForm { wear_pct, ..carro })
        };
        let l = volta(self.n, erros);
        for k in 0..10u8 {
            let de = |k: u8| f32::from(k) / 10.0;
            self.carro = com(de(k));
            self.troco(&l, LEN * de(k)..LEN * de(k + 1));
        }
        self.carro = com(1.0);
        self.fecha(&l);
    }

    /// O que um piloto ouviu a dizer que está bem, com a volta.
    fn elogios(&self) -> Vec<u8> {
        let bom = |c: &PriorityCall| {
            matches!(c, PriorityCall::Equal { .. } | PriorityCall::Better { .. })
        };
        let ditas = self.ditas.iter().filter(|d| bom(&d.2));
        ditas.map(|d| d.0).collect()
    }
}

const ERROS: [Erro; 3] = [Acelera(40.0), Cedo(40.0), Devagar(9.0)];

/// Doze voltas de uma corrida inventada: duas boas, e depois o mesmo erro numa curva em `falha` de cada uma. O
/// pneu mais gasto sobe cerca de `gasta` pontos por volta. Diz também em que voltas errou.
fn stint(semente: u64, gasta: f32, falha: f32) -> (Corrida, Vec<u8>) {
    let numero = NUMEROS[1 + (sorte(semente, 1) * 5.0) as usize];
    let erro = (numero, ERROS[(semente % 3) as usize], 220.0);
    let mut c = Corrida::nova();
    let mut errou = Vec::new();
    for v in 1..=12u8 {
        let mal = v > 2 && sorte(semente, 100 + u64::from(v)) < falha;
        errou.extend(mal.then_some(v));
        let varia = 0.9 + 0.2 * sorte(semente, 200 + u64::from(v));
        c.gasta(&[erro][..usize::from(mal)], gasta * varia);
    }
    (c, errou)
}

/// Anunciar uma curva e nunca dizer o que fazer lá não ajuda: só se anuncia se o alvo ainda servir quando se for
/// dizer o conselho. Dantes, com 4 a 6 pontos de desgaste por volta, a prioridade fechava a meio da volta do anúncio.
#[test]
fn an_announced_corner_always_gets_its_tip() {
    for (gasta, ouvem) in [
        (1.0, 60),
        (3.0, 60),
        (4.0, 60),
        (4.5, 60),
        (5.0, 50),
        (5.5, 30),
    ] {
        let mut com = 0;
        for semente in 0..60 {
            let (c, _) = stint(semente, gasta, 1.0);
            let ditas = c.frases();
            let anuncio = ditas
                .iter()
                .find(|f| f.1.starts_with("anúncio") && f.0 < 12);
            let conselho = ditas.iter().find(|f| f.1.contains("curva"));
            com += usize::from(conselho.is_some());
            if let Some(a) = anuncio {
                assert_eq!(
                    conselho.map(|f| f.0),
                    Some(a.0),
                    "{gasta} {semente}: {ditas:?}"
                );
            }
        }
        // E continua a ouvir-se o que fazer.
        assert!(com >= ouvem, "{gasta}: {com}");
    }
}

/// Com os pneus gastos o alvo passava a ser uma passagem que já tinha o erro, e quem o repetia ouvia "muito bem,
/// igual à referência".
#[test]
fn who_still_makes_the_mistake_is_never_praised() {
    for gasta in [3.5, 4.0, 4.4, 4.8, 5.0, 5.5, 6.0, 7.0] {
        for semente in 0..30 {
            for falha in [1.0, 0.8] {
                let (c, errou) = stint(semente, gasta, falha);
                let falsos = c.elogios().into_iter().filter(|n| errou.contains(n));
                let falsos: Vec<u8> = falsos.collect();
                assert!(
                    falsos.is_empty(),
                    "{gasta} {semente} {falha}: {:?}",
                    c.frases()
                );
            }
        }
    }
}

/// Os pneus gastaram-se, mas entretanto ele voltou a fazer bem a curva: o alvo passa a ser essa passagem, e a
/// prioridade continua até ao elogio.
#[test]
fn a_good_pass_on_worn_tyres_is_the_new_target() {
    for erro in ERROS {
        let na_8 = [(8, erro, 220.0)];
        let mut c = Corrida::nova();
        // As voltas 3, 4 e 6 com o erro. O alvo é a volta 5.
        for mal in [false, false, true, true, false, true] {
            c.gasta(&na_8[..usize::from(mal)], 6.0);
        }
        c.gasta(&na_8, 6.0);
        assert_eq!(c.ditas.len(), 2, "o anúncio e o conselho: {:?}", c.ditas);
        let alvo = |c: &Corrida| c.p.open.as_ref().map(|o| o.c.target.lap);
        assert_eq!(alvo(&c), Some(5));
        // Fez bem a 8 e a 9: antes da curva, na 9, os pneus já têm mais 20 pontos do que na 5.
        c.gasta(&[], 6.0);
        c.gasta(&[], 6.0);
        assert_eq!(c.elogios(), [9], "{:?}", c.frases());
        // Se a 8 também for com o erro, não há outro alvo: larga-se calado.
        c.p.on_flashback(8, 1.0);
        c.n = 8;
        c.ditas.clear();
        c.carro = c.carro.map(|x| CarForm {
            wear_pct: Some(47.0),
            ..x
        });
        for _ in 0..3 {
            c.gasta(&na_8, 6.0);
        }
        assert_eq!(alvo(&c), None);
        assert!(c.elogios().is_empty(), "{:?}", c.frases());
    }
}

/// O desgaste também pode vir todo de uma vez, a seguir à meta: o alvo escolhido deixa de servir antes do primeiro
/// conselho. Havendo outra passagem boa com pneus como os de agora, é essa que conta, e o conselho sai na mesma.
#[test]
fn the_tip_comes_even_if_the_wear_only_shows_after_the_line() {
    for erro in ERROS {
        let mut c = Corrida::nova();
        // Bem na 2 e, por pouco mais tempo, na 4: o alvo começa por ser a 2.
        let na_4 = [(8, Acelera(0.0), 30.0)];
        for n in 1..=7u8 {
            let erros = match n {
                2 => vec![],
                4 => na_4.to_vec(),
                _ => vec![(8, erro, 220.0)],
            };
            let l = volta(n, &erros);
            c.troco(&l, 0.0..LEN);
            c.fecha(&l);
            // 4 pontos por volta: na 7 já tem mais 20 do que na 2.
            c.carro = c.carro.map(|x| CarForm {
                wear_pct: x.wear_pct.map(|w| w + 4.0),
                ..x
            });
        }
        let ditas = c.frases();
        assert_eq!(ditas.len(), 2, "{ditas:?}");
        assert!(ditas.iter().all(|d| d.0 == 7), "{ditas:?}");
        assert!(ditas[0].1.starts_with("anúncio") && ditas[1].1.contains("curva 8"));
    }
}
