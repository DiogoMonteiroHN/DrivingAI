//! O engenheiro chama o piloto às boxes por iniciativa própria (F1 25, em corrida): só com a janela de
//! paragem que o jogo publica, o desgaste dos pneus e as paragens feitas.
//!
//! - [`ANNOUNCE_LAPS`] voltas antes da volta ideal: "Paramos na volta doze." ([`StopOrders::announce`]);
//! - na volta ideal: "Box nesta volta." ([`StopOrders::box_this_lap`]);
//! - se não parou e os pneus já estão gastos, outra vez de [`REPEAT_EVERY_LAPS`] em [`REPEAT_EVERY_LAPS`]
//!   voltas, no máximo [`MAX_REPEATS`] vezes, e nunca nas últimas ([`NOT_IN_LAST_LAPS`]).
//!
//! Aqui só se decide em que volta: quem as diz é que vê se o tema está calado, se o piloto pediu outra
//! coisa, em que parte da volta vai, e se trocou de pneus sem o jogo contar uma paragem (aqui, uma paragem é
//! uma troca). Só conta o que ele ouviu ([`StopOrders::heard`]).
//!
//! **Depois de uma paragem** a janela que o jogo dá pode ainda ser a da paragem que já se fez. ⚠️ POR
//! CONFIRMAR no jogo o que ela passa a ser. Enquanto não se confirma só vale se não pode ser a antiga
//! ([`StopOrders::window`]); na dúvida não se diz nada.

use crate::race_follow::{NOT_IN_LAST_LAPS, RaceNow};

/// Quantas voltas antes da ideal se diz em que volta se para.
pub const ANNOUNCE_LAPS: u8 = 2;
/// Só se diz outra vez se a volta mudou pelo menos tanto, e ainda falta pelo menos isto para ela.
pub const CHANGE_LAPS: u8 = 2;
/// De quantas em quantas voltas se repete a ordem a quem não parou.
pub const REPEAT_EVERY_LAPS: u8 = 2;
/// Quantas vezes se repete, no máximo.
pub const MAX_REPEATS: usize = 3;
/// Depois de uma paragem, a volta ideal só é a da seguinte se vier pelo menos estas voltas depois dela, e da
/// volta ideal que valia antes. [nosso] É a distância com que se trata uma paragem como recente
/// ([`crate::race_follow::RAIN_RECENT_STOP_LAPS`]), e a que já se usa para estar "perto da janela": menos do
/// que isto é a mesma janela a andar um pouco, ou a de quem parou antes dela.
pub const NEXT_STOP_LAPS: u8 = 5;
/// O que se guarda do que ele ouviu, no máximo.
const MAX_HEARD: usize = 64;

/// O que o piloto ouviu sobre parar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StopHeard {
    /// "Paramos na volta N.", dito pelo engenheiro.
    Lap(u8),
    /// O mesmo, porque ele perguntou.
    Asked(u8),
    /// Que é para parar nesta volta, por iniciativa do engenheiro.
    Order,
    /// O mesmo, dito de outra maneira ("Última volta da janela") ou porque ele o pediu.
    Told,
}

impl StopHeard {
    /// A volta que se lhe disse. `None`: é uma ordem.
    fn lap(self) -> Option<u8> {
        match self {
            Self::Lap(n) | Self::Asked(n) => Some(n),
            Self::Order | Self::Told => None,
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct Heard {
    lap: u8,
    m: f32,
    /// Paragens que ele já tinha feito: é da paragem seguinte que se falava.
    stops: u8,
    what: StopHeard,
}

#[derive(Debug, Clone, Copy)]
struct Stop {
    /// Paragens feitas, com esta.
    count: u8,
    lap: u8,
    /// A volta dela ou, se era depois, a volta ideal que valia antes: a janela da seguinte tem de vir depois.
    after: u8,
}

/// Quando chamar o piloto às boxes.
#[derive(Debug, Default)]
pub struct StopOrders {
    heard: Vec<Heard>,
    stops: Vec<Stop>,
    /// A primeira volta em que se viu a corrida.
    since: Option<u8>,
    /// A volta ideal que o jogo dá, e desde que volta é a mesma.
    ideal: (u8, u8),
}

impl StopOrders {
    /// O que o jogo diz agora. Chama-se sempre que o carro anda.
    pub fn update(&mut self, r: &RaceNow) {
        // Sem o total ainda não se leu a janela.
        if r.lap == 0 || r.total_laps == 0 {
            return;
        }
        let first = self.since.is_none();
        self.since = Some(self.since.map_or(r.lap, |s| s.min(r.lap)));
        // Um flashback para antes da paragem.
        self.stops.retain(|s| s.count <= r.pit_stops);
        let game = r.window().map_or(0, |w| w.0);
        if self.stops.last().map_or(0, |s| s.count) < r.pit_stops {
            // Se a app só agora viu a corrida, não se sabe quando parou nem se a janela é a de antes.
            let before = if first { game } else { self.ideal.0 };
            self.stops.push(Stop {
                count: r.pit_stops,
                lap: r.lap,
                after: before.max(r.lap),
            });
        }
        // (Nas boxes ainda não se sabe de que paragem é.)
        if !r.in_pits && (first || game != self.ideal.0) {
            self.ideal = (game, r.lap);
        }
    }

    /// A janela da paragem que falta fazer: (volta ideal, última). Antes da primeira é a do jogo. Depois de
    /// uma paragem só vale se a volta ideal vem [`NEXT_STOP_LAPS`] ou mais depois, antes das últimas voltas, e
    /// se já era a mesma numa volta anterior (uma que ande com o piloto não é uma janela).
    pub fn window(&self, r: &RaceNow) -> Option<(u8, u8)> {
        let (ideal, latest) = r.window()?;
        if r.pit_stops > 0 {
            let last = self.stops.iter().find(|s| s.count == r.pit_stops)?;
            let next = ideal >= last.after.saturating_add(NEXT_STOP_LAPS) && worth_it(ideal, r);
            let steady = self.ideal.0 == ideal && self.ideal.1 < r.lap;
            if !next || !steady {
                return None;
            }
        }
        Some((ideal, latest))
    }

    /// A volta da última paragem que se viu.
    pub fn last_stop(&self) -> Option<u8> {
        self.stops.last().map(|s| s.lap)
    }

    /// O que ele já ouviu da paragem que falta.
    fn about(&self, r: &RaceNow) -> impl DoubleEndedIterator<Item = &Heard> {
        let stops = r.pit_stops;
        self.heard.iter().filter(move |h| h.stops == stops)
    }

    /// As voltas em que ouviu que era para parar.
    fn ordered(&self, r: &RaceNow) -> impl DoubleEndedIterator<Item = u8> {
        self.about(r)
            .filter(|h| h.what.lap().is_none())
            .map(|h| h.lap)
    }

    /// A última volta de que se lhe falou ("Paramos na volta N.").
    pub fn told_lap(&self, r: &RaceNow) -> Option<u8> {
        self.about(r).rev().find_map(|h| h.what.lap())
    }

    /// Já ouviu, nesta volta ou antes, que era para parar.
    pub fn was_ordered(&self, r: &RaceNow) -> bool {
        self.ordered(r).next().is_some()
    }

    /// A volta em que se para, se é altura de lha dizer: [`ANNOUNCE_LAPS`] voltas antes (ou uma, se não se
    /// pôde dizer) e, a quem já a sabe, logo que mude [`CHANGE_LAPS`] ou mais. Quem a perguntou antes disso
    /// ouve-a na mesma quando faltarem essas voltas.
    pub fn announce(&self, r: &RaceNow) -> Option<u8> {
        let (ideal, _) = self.window(r)?;
        let left = ideal.checked_sub(r.lap).filter(|n| *n > 0)?;
        let news = match self.about(r).next_back() {
            None => left <= ANNOUNCE_LAPS,
            Some(h) => {
                let far = |n: u8| ideal.abs_diff(n) >= CHANGE_LAPS;
                let known = h.what.lap().unwrap_or(h.lap);
                let changed = h.lap != r.lap && left >= CHANGE_LAPS && far(known);
                let early = matches!(h.what, StopHeard::Asked(_))
                    && h.lap.saturating_add(ANNOUNCE_LAPS) < ideal
                    && left <= ANNOUNCE_LAPS
                    && !self
                        .about(r)
                        .any(|h| matches!(h.what, StopHeard::Lap(n) if !far(n)));
                changed || early
            }
        };
        news.then_some(ideal)
    }

    /// "Paramos na volta `n`." ainda é verdade, para quem a ouviu ou para quem a vai ouvir.
    pub fn still_on(&self, r: &RaceNow, n: u8) -> bool {
        if self.told_lap(r) == Some(n) {
            let ideal = self.window(r).map(|w| w.0);
            return n > r.lap && ideal.is_some_and(|i| i.abs_diff(n) < CHANGE_LAPS);
        }
        self.announce(r) == Some(n)
    }

    /// É para parar nesta volta? `worn`: os pneus já passaram o limite de gastos. Continua a ser verdade
    /// depois de ele o ouvir.
    pub fn box_this_lap(&self, r: &RaceNow, worn: bool) -> bool {
        let lap = r.lap;
        if self.ordered(r).any(|n| n == lap) {
            return true;
        }
        let Some((ideal, latest)) = self.window(r) else {
            return false;
        };
        let told = self.told_lap(r);
        let Some(last) = self.ordered(r).filter(|n| *n < lap).max() else {
            // Ainda não ouviu nenhuma ordem. A volta ideal manda sempre: pode ser a paragem obrigatória.
            let missed = lap > ideal && self.since.is_some_and(|s| s <= ideal);
            // Já se lhe disse esta volta (ou uma antes), e o jogo empurrou a ideal para a seguinte: uma volta
            // de diferença não é outro plano, e um jogo que a empurre sempre nunca o chamava.
            let pushed = told.is_some_and(|n| n <= lap) && ideal == lap.saturating_add(1);
            return lap == ideal
                || worth_it(lap, r)
                    && (missed && lap <= latest.max(ideal.saturating_add(1))
                        || pushed
                        || worn && lap > ideal);
        };
        // Se a paragem ainda está para vir, espera-se por ela.
        let coming = ideal > lap.saturating_add(1) || told.is_some_and(|n| n > lap);
        let next = last.saturating_add(REPEAT_EVERY_LAPS);
        let again = worn || ideal >= next && lap >= ideal;
        again && !coming && lap >= next && worth_it(lap, r) && self.repeats(r) < MAX_REPEATS
    }

    /// Quantas vezes já se repetiu a ordem: a primeira que ele ouviu não conta.
    fn repeats(&self, r: &RaceNow) -> usize {
        let orders = self.about(r).filter(|h| h.what.lap().is_none());
        orders
            .skip(1)
            .filter(|h| h.what == StopHeard::Order)
            .count()
    }

    /// Ele ouviu isto, aos `m` metros da volta. Uma ordem conta uma vez por volta.
    pub fn heard(&mut self, r: &RaceNow, m: f32, what: StopHeard) {
        let order = what.lap().is_none();
        if order && self.ordered(r).any(|n| n == r.lap) {
            return;
        }
        if self.heard.len() >= MAX_HEARD {
            self.heard.remove(0);
        }
        self.heard.push(Heard {
            lap: r.lap,
            m,
            stops: r.pit_stops,
            what,
        });
    }

    /// Afinal não o ouviu: cortaram-na a meio, e já não se diz outra vez.
    pub fn unheard(&mut self, order: bool) {
        let same = |h: &Heard| match h.what {
            StopHeard::Lap(_) => !order,
            StopHeard::Asked(_) => false,
            StopHeard::Order | StopHeard::Told => order,
        };
        if let Some(i) = self.heard.iter().rposition(same) {
            self.heard.remove(i);
        }
    }

    /// Flashback para `m` metros da volta `lap`: o que veio depois não aconteceu.
    pub fn on_flashback(&mut self, lap: u8, m: f32) {
        self.heard.retain(|h| (h.lap, h.m) <= (lap, m));
        self.stops.retain(|s| s.lap <= lap);
        self.since = self.since.map(|s| s.min(lap));
        self.ideal.1 = self.ideal.1.min(lap);
    }
}

/// Parar na volta `lap` ainda compensa: não é das últimas.
fn worth_it(lap: u8, r: &RaceNow) -> bool {
    lap.saturating_add(NOT_IN_LAST_LAPS) < r.total_laps
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Uma corrida inventada de 22 voltas com esta janela.
    fn race(window: (u8, u8), lap: u8) -> RaceNow {
        RaceNow {
            total_laps: 22,
            pit_window: window,
            lap,
            ..RaceNow::default()
        }
    }

    /// Corre as voltas todas com quem ouve tudo à primeira. `worn`: desde que volta os pneus estão gastos.
    /// Devolve (volta, o que ouviu): uma volta é "Paramos na volta N", zero é "Box nesta volta.".
    fn run(now: impl Fn(u8) -> RaceNow, worn: u8) -> Vec<(u8, u8)> {
        let mut o = StopOrders::default();
        let mut out = Vec::new();
        for lap in 1..=22 {
            let r = now(lap);
            o.update(&r);
            if let Some(n) = o.announce(&r) {
                o.heard(&r, 100.0, StopHeard::Lap(n));
                assert!(o.announce(&r).is_none(), "uma vez por volta");
                out.push((lap, n));
            }
            let before = o.ordered(&r).count();
            if !r.in_pits && o.box_this_lap(&r, lap >= worn) {
                o.heard(&r, 3_000.0, StopHeard::Order);
                assert!(o.box_this_lap(&r, lap >= worn), "vale a volta toda");
                assert_eq!(o.ordered(&r).count(), before + 1);
                out.push((lap, 0));
            }
        }
        out
    }

    #[test]
    fn the_lap_is_told_two_laps_before_and_the_order_comes_on_it() {
        for window in [(12, 12), (12, 15), (12, 22), (12, 0)] {
            let ditas = run(|lap| race(window, lap), 99);
            assert_eq!(ditas, [(10, 12), (12, 0)], "{window:?}");
        }
        // Sem janela, ou com uma que não serve: nada, por muito gastos que estejam os pneus.
        for window in [(0, 0), (22, 22), (30, 31)] {
            assert!(run(|lap| race(window, lap), 1).is_empty(), "{window:?}");
        }
        // Uma janela no fim ainda é uma paragem por fazer: a ordem sai uma vez.
        assert_eq!(run(|lap| race((20, 21), lap), 1), [(18, 20), (20, 0)]);
        // A janela que só aparece na volta antes: diz-se uma volta antes.
        let tarde = |lap: u8| race(if lap < 11 { (0, 0) } else { (12, 15) }, lap);
        assert_eq!(run(tarde, 99), [(11, 12), (12, 0)]);
    }

    #[test]
    fn with_worn_tyres_the_order_is_repeated_every_two_laps_and_at_most_three_times() {
        assert_eq!(
            run(|lap| race((12, 12), lap), 1),
            [(10, 12), (12, 0), (14, 0), (16, 0), (18, 0)]
        );
        // Só depois de estarem gastos.
        assert_eq!(
            run(|lap| race((12, 12), lap), 15),
            [(10, 12), (12, 0), (15, 0), (17, 0)],
            "a 19 já é das últimas"
        );
        // Com mais voltas pela frente, são só três.
        let longa = |lap: u8| RaceNow {
            total_laps: 60,
            ..race((5, 5), lap)
        };
        let ditas = run(longa, 1);
        assert_eq!(ditas, [(3, 5), (5, 0), (7, 0), (9, 0), (11, 0)]);
    }

    /// Só conta o que ele ouviu: a ordem que não se pôde dizer na volta ideal dá-se na seguinte.
    #[test]
    fn an_order_nobody_heard_is_given_on_the_next_lap() {
        let mut o = StopOrders::default();
        let mut em = |window, lap, worn| {
            let r = race(window, lap);
            o.update(&r);
            o.box_this_lap(&r, worn)
        };
        assert!(!em((12, 12), 11, true), "ainda não é a volta");
        assert!(em((12, 12), 12, false));
        assert!(em((12, 12), 13, false), "a seguir à ideal");
        assert!(!em((12, 12), 14, false), "a janela já lá vai");
        assert!(em((12, 12), 14, true), "e os pneus estão gastos");
        assert!(em((12, 15), 15, false), "a janela ainda está aberta");
        assert!(!em((12, 22), 19, false), "das últimas voltas");
        // A app aberta a meio: não se sabe o que ele já ouviu, e só os pneus gastos o dizem.
        for worn in [false, true] {
            let mut o = StopOrders::default();
            let r = race((12, 15), 13);
            o.update(&r);
            assert_eq!(o.box_this_lap(&r, worn), worn);
        }
    }

    #[test]
    fn a_new_ideal_lap_is_told_only_if_it_moved_two_laps_and_is_still_two_away() {
        // Muda para `outra` na volta 11, depois de ele ouvir a doze.
        let muda = |outra: u8| {
            let ditas = run(
                |lap| race(if lap < 11 { (12, 12) } else { (outra, outra) }, lap),
                99,
            );
            assert_eq!(ditas[0], (10, 12));
            ditas[1..].to_vec()
        };
        assert_eq!(muda(16), [(11, 16), (16, 0)]);
        assert_eq!(muda(14), [(11, 14), (14, 0)]);
        // Uma volta de diferença não é outro plano: vale a que se lhe disse.
        assert_eq!(muda(13), [(12, 0)]);
        assert_eq!(muda(11), [(11, 0)], "é já esta");
        // Dá voltas de um lado para o outro: no máximo uma vez por volta, e a ordem sai uma vez.
        let ditas = run(
            |lap| race(if lap % 2 == 0 { (12, 12) } else { (15, 15) }, lap),
            99,
        );
        let ordens = ditas.iter().filter(|d| d.1 == 0).count();
        assert!(ditas.len() <= 6 && ordens <= 2, "{ditas:?}");
        // O jogo empurra a ideal para a volta seguinte enquanto ele não para: ouve a ordem na que se disse.
        let empurra = |lap: u8| race((lap.max(11) + 1, 22), lap);
        assert_eq!(run(empurra, 99), [(10, 12), (12, 0)]);
        assert_eq!(
            run(empurra, 1),
            [(10, 12), (12, 0), (14, 0), (16, 0), (18, 0)]
        );
        // Já ouviu a ordem, e o jogo passa a paragem para mais tarde: diz-se-lhe, e espera-se por ela.
        let depois = |lap: u8| race(if lap < 13 { (12, 12) } else { (17, 18) }, lap);
        assert_eq!(run(depois, 1), [(10, 12), (12, 0), (13, 17), (17, 0)]);
    }

    /// Perguntou em que volta se para. Cedo, não lhe tira o aviso; já nas duas voltas antes, é o mesmo aviso.
    #[test]
    fn asking_early_does_not_use_up_the_warning() {
        // Pergunta na volta `asked`. A janela é a (12, 15) e, desde a volta 5, esta.
        let ouve = |asked: u8, later: (u8, u8)| {
            let mut o = StopOrders::default();
            let mut out = Vec::new();
            for lap in 1..=12 {
                let r = race(if lap < 5 { (12, 15) } else { later }, lap);
                o.update(&r);
                if let Some(n) = o.announce(&r) {
                    o.heard(&r, 100.0, StopHeard::Lap(n));
                    out.push((lap, n));
                }
                if lap == asked {
                    o.heard(&r, 900.0, StopHeard::Asked(r.pit_window.0));
                    assert_eq!(o.told_lap(&r), Some(r.pit_window.0));
                }
                assert!(o.announce(&r).is_none(), "uma vez por volta");
            }
            out
        };
        for asked in [2, 9] {
            assert_eq!(ouve(asked, (12, 15)), [(10, 12)], "{asked}");
        }
        assert_eq!(ouve(11, (12, 15)), [(10, 12)]);
        // O que ele soube por perguntar já não é verdade: diz-se logo, e não se repete.
        assert_eq!(ouve(2, (9, 9)), [(5, 9)]);
        // O engenheiro já lhe disse esta volta por ter mudado: perguntar depois não a repete.
        let mut o = StopOrders::default();
        o.update(&race((12, 12), 10));
        o.heard(&race((12, 12), 10), 100.0, StopHeard::Lap(12));
        assert_eq!(o.announce(&race((17, 17), 11)), Some(17));
        o.heard(&race((17, 17), 11), 100.0, StopHeard::Lap(17));
        o.heard(&race((17, 17), 12), 100.0, StopHeard::Asked(17));
        assert_eq!(o.announce(&race((17, 17), 15)), None);
    }

    /// Uma corrida em que ele para na volta `stop`, e o jogo passa a dar a janela `after`.
    fn two(stop: u8, before: (u8, u8), after: impl Fn(u8) -> (u8, u8), lap: u8) -> RaceNow {
        let parou = lap > stop;
        RaceNow {
            pit_stops: u8::from(parou),
            ..race(if parou { after(lap) } else { before }, lap)
        }
    }

    /// ⚠️ Por confirmar no jogo: que janela dá depois da primeira paragem.
    #[test]
    fn after_a_stop_only_a_window_that_cannot_be_the_old_one_counts() {
        let corre =
            |stop: u8, before, after: (u8, u8)| run(|lap| two(stop, before, |_| after, lap), 1);
        // Para na volta 7 (a paragem conta-se na 8), e a seguinte é na 16.
        assert_eq!(
            corre(7, (7, 9), (16, 18)),
            [(5, 7), (7, 0), (14, 16), (16, 0), (18, 0)]
        );
        // A janela de antes, ou a mesma a andar um pouco: nada.
        for after in [(7, 9), (12, 14), (0, 0)] {
            assert_eq!(corre(7, (7, 9), after), [(5, 7), (7, 0)], "{after:?}");
        }
        assert_eq!(
            corre(7, (7, 9), (13, 14))[2],
            (11, 13),
            "cinco voltas depois"
        );
        // Das últimas voltas, já não compensa.
        assert_eq!(corre(7, (7, 9), (19, 21)), [(5, 7), (7, 0)]);
        // Parou muito antes da janela (um toque): a de 12 pode ser a de antes.
        assert!(corre(3, (12, 15), (12, 15)).is_empty());
        assert_eq!(corre(3, (12, 15), (17, 18))[0], (15, 17));
        // Uma volta ideal que anda sempre à frente dele não é uma janela.
        let anda = |lap: u8| (lap + 1, 22);
        assert_eq!(run(|lap| two(7, (7, 9), anda, lap), 1), [(5, 7), (7, 0)]);
        // A app aberta depois da paragem: a janela que lá está pode ser a antiga.
        let mut o = StopOrders::default();
        for lap in 14..=16 {
            let r = two(7, (7, 9), |_| (16, 18), lap);
            o.update(&r);
            assert_eq!((o.window(&r), o.box_this_lap(&r, true)), (None, false));
        }
    }

    #[test]
    fn a_flashback_puts_back_what_was_not_heard_yet() {
        let mut o = StopOrders::default();
        let r = |lap| race((12, 15), lap);
        o.update(&r(10));
        o.heard(&r(10), 400.0, StopHeard::Lap(12));
        o.update(&r(12));
        o.heard(&r(12), 3_000.0, StopHeard::Order);
        assert!(!o.box_this_lap(&r(13), false) && o.was_ordered(&r(12)));
        // Para depois da ordem: continua ouvida. Para antes: volta a dar-se.
        o.on_flashback(12, 3_100.0);
        assert!(o.was_ordered(&r(12)));
        o.on_flashback(12, 2_000.0);
        assert!(!o.was_ordered(&r(12)) && o.box_this_lap(&r(12), false));
        assert_eq!(o.told_lap(&r(12)), Some(12));
        o.on_flashback(10, 200.0);
        assert_eq!(o.announce(&r(10)), Some(12));
        // Para antes da paragem: a primeira volta a estar por fazer.
        let parou = RaceNow {
            pit_stops: 1,
            ..r(13)
        };
        o.heard(&r(12), 3_000.0, StopHeard::Order);
        o.update(&parou);
        assert_eq!(
            (o.last_stop(), o.box_this_lap(&parou, true)),
            (Some(13), false)
        );
        o.on_flashback(12, 3_500.0);
        o.update(&r(12));
        assert_eq!((o.last_stop(), o.window(&r(12))), (None, Some((12, 15))));
        assert!(
            o.box_this_lap(&r(12), false),
            "a ordem que ele ouviu ainda vale"
        );
    }

    /// Cortada a meio e já por dizer: é como se não a tivesse ouvido.
    #[test]
    fn an_order_cut_short_does_not_count() {
        let mut o = StopOrders::default();
        let r = |lap| race((12, 15), lap);
        o.update(&r(12));
        o.heard(&r(12), 100.0, StopHeard::Lap(14));
        o.heard(&r(12), 3_000.0, StopHeard::Order);
        o.unheard(true);
        assert_eq!(
            (o.was_ordered(&r(12)), o.told_lap(&r(12))),
            (false, Some(14))
        );
        o.unheard(false);
        assert_eq!(o.told_lap(&r(12)), None);
        // Volta 255, volta 0, sem total: nada rebenta.
        for lap in [0, 1, 254, 255] {
            for stops in [0, 1, 255] {
                let r = RaceNow {
                    pit_stops: stops,
                    total_laps: 255,
                    ..r(lap)
                };
                o.update(&r);
                let _ = (o.announce(&r), o.box_this_lap(&r, true), o.window(&r));
                o.heard(&r, f32::NAN, StopHeard::Order);
                o.on_flashback(lap, f32::NAN);
            }
        }
    }
}
