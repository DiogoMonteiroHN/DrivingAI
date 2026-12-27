//! Seguir o plano de corrida em pista (passo 3.13, PLANO §4.24). O plano diz-se antes da
//! partida (`summary::race_plan`); durante a corrida o engenheiro lembra os momentos dele,
//! só com frases gravadas nas 4 línguas e só com o que o jogo publica:
//!
//! - abre a janela de paragem do jogo (volta ideal) e ainda não parou → [`WINDOW_OPEN`];
//! - última volta da janela e ainda não parou → [`WINDOW_LAST`];
//! - Safety Car (não o virtual) perto da janela e ainda não parou → [`SC_PIT`];
//! - começa a chover fraco pela primeira vez na corrida → [`RAIN_INTERS`] (o plano B), uma
//!   vez. O jogo não diz aqui que pneus o carro tem, por isso não se diz se já choveu antes
//!   nesta corrida (pode já ter intermédios), se parou há pouco (pode ter ido já para
//!   intermédios, com o aviso de chuva prevista) nem nas últimas voltas. Com chuva forte
//!   não se diz (o plano B aí são pneus de chuva, e essa frase ainda não está gravada).
//!   ⚠️ Por confirmar no jogo: se `weather` 3 é o céu ou já a pista molhada.

/// "Janela de paragem aberta." (`plan.pit_window_open`).
pub const WINDOW_OPEN: &str = "Janela de paragem aberta.";
/// "Última volta da janela: para nesta volta." (`plan.pit_window_last`).
pub const WINDOW_LAST: &str = "Última volta da janela: para nesta volta.";
/// "Safety Car: boa altura para parar." (`plan.sc_pit`).
pub const SC_PIT: &str = "Safety Car: boa altura para parar.";
/// "Está a chover: paramos para intermédios." (`plan.rain_inters`).
pub const RAIN_INTERS: &str = "Está a chover: paramos para intermédios.";

/// Com Safety Car, "boa altura" desde estas voltas antes da volta ideal.
pub const SC_BEFORE_WINDOW_LAPS: u8 = 5;
/// Nem nas últimas voltas da corrida (já não compensa parar), com Safety Car ou chuva.
pub const NOT_IN_LAST_LAPS: u8 = 3;
/// Chuva: não se diz a quem parou nestas últimas voltas.
pub const RAIN_RECENT_STOP_LAPS: u8 = 5;

/// Tempo do jogo (F1 25): 0 limpo, 1 pouco nublado, 2 nublado, 3 chuva fraca, 4 chuva
/// forte, 5 tempestade.
const LIGHT_RAIN: u8 = 3;

/// O que o jogo diz agora da corrida do piloto.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct RaceNow {
    pub total_laps: u8,
    /// Janela de paragem do jogo: (volta ideal, última volta); 0 se não há.
    pub pit_window: (u8, u8),
    /// Volta em que o piloto vai (1 = a primeira).
    pub lap: u8,
    /// Paragens já feitas.
    pub pit_stops: u8,
    /// O carro está nas boxes (a entrar ou parado).
    pub in_pits: bool,
    /// 0 sem Safety Car, 1 Safety Car, 2 virtual, 3 volta de formação.
    pub safety_car: u8,
    pub weather: u8,
}

impl RaceNow {
    /// O jogo deu uma janela de paragem que serve nesta corrida.
    fn has_window(&self) -> bool {
        let ideal = self.pit_window.0;
        ideal > 0 && ideal < self.total_laps
    }

    /// A janela que o jogo deu, se serve nesta corrida.
    pub fn window(&self) -> Option<(u8, u8)> {
        self.has_window().then_some(self.pit_window)
    }

    /// É a última volta da janela: [`WINDOW_LAST`] só é verdade nesta volta. Não a há numa janela de uma
    /// volta só, nem na que acaba com a corrida.
    pub fn window_ends_this_lap(&self) -> bool {
        let (ideal, latest) = self.pit_window;
        self.has_window() && latest > ideal && latest < self.total_laps && self.lap == latest
    }

    /// [`WINDOW_OPEN`] ainda serve: a janela está aberta e não é altura de dizer que acaba.
    pub fn window_is_open(&self) -> bool {
        let (ideal, latest) = self.pit_window;
        self.has_window()
            && (ideal..=latest.max(ideal)).contains(&self.lap)
            && !self.window_ends_this_lap()
    }
}

/// Lembra o plano em pista; cada momento diz-se uma vez.
#[derive(Debug, Default)]
pub struct RaceFollow {
    open_said: bool,
    /// Ninguém ouviu [`WINDOW_OPEN`]: enquanto a janela não chega à última volta, ainda serve.
    open_missed: bool,
    last_said: bool,
    /// Já se disse neste Safety Car (volta a poder dizer-se no próximo).
    sc_said: bool,
    weather: Option<u8>,
    /// Já choveu nesta corrida (ou a frase já se disse): a da chuva não se diz mais.
    rain_seen: bool,
    /// Paragens vistas e a volta da última.
    stops_seen: u8,
    last_stop_lap: Option<u8>,
}

impl RaceFollow {
    pub fn new() -> Self {
        Self::default()
    }

    /// Esta frase saiu da fila sem se ouvir: não conta como dita, e volta a dizer-se se o momento
    /// dela ainda não tiver passado.
    pub fn unheard(&mut self, text: &str) {
        match text {
            WINDOW_OPEN => (self.open_said, self.open_missed) = (false, true),
            WINDOW_LAST => self.last_said = false,
            SC_PIT => self.sc_said = false,
            // Como se a chuva fraca começasse outra vez.
            RAIN_INTERS => (self.rain_seen, self.weather) = (false, Some(0)),
            _ => {}
        }
    }

    /// As frases a dizer com este estado (normalmente nenhuma).
    pub fn update(&mut self, r: &RaceNow) -> Vec<&'static str> {
        let mut out = Vec::new();
        if r.pit_stops > self.stops_seen {
            self.stops_seen = r.pit_stops;
            self.last_stop_lap = Some(r.lap);
        }
        let (ideal, latest) = r.pit_window;
        let ha_voltas = r.lap.saturating_add(NOT_IN_LAST_LAPS) < r.total_laps;
        let por_parar = r.pit_stops == 0 && !r.in_pits;
        let janela = r.has_window();
        let ainda = r.lap == ideal || self.open_missed && r.lap > ideal && r.lap < latest;
        if janela && por_parar && ainda && !self.open_said {
            out.push(WINDOW_OPEN);
        }
        if janela && r.lap >= ideal {
            self.open_said = true;
        }
        if por_parar && r.window_ends_this_lap() && !self.last_said {
            out.push(WINDOW_LAST);
        }
        if janela && r.lap >= latest {
            self.last_said = true;
        }
        if r.safety_car == 1 {
            let perto = r.lap.saturating_add(SC_BEFORE_WINDOW_LAPS) >= ideal;
            if !self.sc_said && janela && por_parar && perto && ha_voltas {
                out.push(SC_PIT);
            }
            self.sc_said = true;
        } else {
            self.sc_said = false;
        }
        let parou_ha_pouco = self
            .last_stop_lap
            .is_some_and(|v| r.lap.saturating_sub(v) < RAIN_RECENT_STOP_LAPS);
        if let Some(antes) = self.weather
            && antes < LIGHT_RAIN
            && r.weather == LIGHT_RAIN
            && !self.rain_seen
            && r.lap >= 1
            && ha_voltas
            && !r.in_pits
            && !parou_ha_pouco
        {
            out.push(RAIN_INTERS);
        }
        if r.weather >= LIGHT_RAIN {
            self.rain_seen = true;
        }
        self.weather = Some(r.weather);
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn race(lap: u8) -> RaceNow {
        RaceNow {
            total_laps: 28,
            pit_window: (12, 16),
            lap,
            ..RaceNow::default()
        }
    }

    #[test]
    fn window_open_and_last_lap_are_said_once_if_not_stopped() {
        let mut f = RaceFollow::new();
        let mut said = Vec::new();
        for lap in 1..=28 {
            for _ in 0..3 {
                said.extend(f.update(&race(lap)));
            }
        }
        assert_eq!(said, [WINDOW_OPEN, WINDOW_LAST]);
        // Já parou antes da última volta da janela: não se diz.
        let mut f = RaceFollow::new();
        let mut said = Vec::new();
        for lap in 1..=28 {
            let mut r = race(lap);
            r.pit_stops = u8::from(lap >= 14);
            said.extend(f.update(&r));
        }
        assert_eq!(said, [WINDOW_OPEN]);
        // Sem janela no jogo (0) ou fora da corrida: nada.
        let mut f = RaceFollow::new();
        let mut r = race(12);
        r.pit_window = (0, 0);
        assert!(f.update(&r).is_empty());
        // A app ligada a meio da janela: não se diz "aberta" atrasado.
        let mut f = RaceFollow::new();
        assert!(f.update(&race(13)).is_empty());
    }

    /// O que não se ouviu volta a dizer-se, enquanto servir.
    #[test]
    fn what_nobody_heard_is_said_again_while_it_is_useful() {
        // A janela aberta: em qualquer volta dela menos a última, que tem a sua frase.
        let depois = |lap: u8, muda: &dyn Fn(&mut RaceNow)| {
            let mut f = RaceFollow::new();
            assert_eq!(f.update(&race(12)), [WINDOW_OPEN]);
            f.unheard(WINDOW_OPEN);
            let mut r = race(lap);
            muda(&mut r);
            let ditas = f.update(&r);
            assert!(f.update(&r).is_empty(), "uma vez");
            ditas
        };
        for lap in 12..16 {
            assert_eq!(depois(lap, &|_| ()), [WINDOW_OPEN], "{lap}");
        }
        assert_eq!(depois(16, &|_| ()), [WINDOW_LAST]);
        assert!(depois(17, &|_| ()).is_empty());
        assert!(depois(13, &|r| r.pit_stops = 1).is_empty(), "já parou");
        // A última volta da janela, o Safety Car e a chuva: enquanto for essa volta, ele estiver em
        // pista e chover fraco.
        let outra = |primeira: RaceNow, texto: &str, segunda: RaceNow| {
            let mut f = RaceFollow::new();
            // Tempo seco antes, sem nada a dizer.
            f.update(&race(1));
            assert_eq!(f.update(&primeira), [texto]);
            assert!(f.update(&primeira).is_empty());
            f.unheard(texto);
            f.update(&segunda)
        };
        assert_eq!(outra(race(16), WINDOW_LAST, race(16)), [WINDOW_LAST]);
        assert!(outra(race(16), WINDOW_LAST, race(17)).is_empty());
        let sc = |lap: u8, safety_car: u8| RaceNow {
            safety_car,
            ..race(lap)
        };
        assert_eq!(outra(sc(9, 1), SC_PIT, sc(10, 1)), [SC_PIT]);
        assert!(outra(sc(9, 1), SC_PIT, sc(10, 0)).is_empty());
        let chuva = |weather: u8| RaceNow { weather, ..race(5) };
        assert_eq!(outra(chuva(3), RAIN_INTERS, chuva(3)), [RAIN_INTERS]);
        for w in [1, 4] {
            assert!(outra(chuva(3), RAIN_INTERS, chuva(w)).is_empty(), "{w}");
        }
    }

    #[test]
    fn safety_car_near_the_window_is_a_good_time_to_pit() {
        let mut f = RaceFollow::new();
        let mut r = race(9);
        r.safety_car = 1;
        assert_eq!(f.update(&r), [SC_PIT]);
        assert!(f.update(&r).is_empty(), "uma vez por Safety Car");
        r.safety_car = 0;
        assert!(f.update(&r).is_empty());
        r.safety_car = 1;
        assert_eq!(f.update(&r), [SC_PIT], "novo Safety Car");
        // Virtual, longe da janela, já parou, nas boxes ou nas últimas voltas: não.
        for (sc, lap, stops, pits) in [
            (2, 9, 0, false),
            (1, 3, 0, false),
            (1, 9, 1, false),
            (1, 9, 0, true),
            (1, 26, 0, false),
            // Um pacote estranho (volta 253) não faz o programa falhar.
            (1, 253, 0, false),
        ] {
            let mut f = RaceFollow::new();
            let mut r = race(lap);
            r.safety_car = sc;
            r.pit_stops = stops;
            r.in_pits = pits;
            assert!(f.update(&r).is_empty(), "{sc} {lap} {stops} {pits}");
        }
    }

    #[test]
    fn rain_starting_light_during_the_race_is_the_plan_b() {
        let mut f = RaceFollow::new();
        let mut r = race(5);
        r.weather = 2;
        assert!(f.update(&r).is_empty());
        r.weather = 3;
        assert_eq!(f.update(&r), [RAIN_INTERS]);
        assert!(f.update(&r).is_empty(), "uma vez");
        // A chuva vai e volta (o tempo oscila no limite): não se repete.
        r.weather = 2;
        assert!(f.update(&r).is_empty());
        r.weather = 3;
        assert!(f.update(&r).is_empty(), "uma vez por corrida");
        // Choveu forte, secou e voltou a chover fraco (pode já ter intermédios): não.
        let mut f = RaceFollow::new();
        for w in [4, 2, 3] {
            let mut r = race(5);
            r.weather = w;
            assert!(f.update(&r).is_empty(), "{w}");
        }
        // Parou há pouco (talvez já para intermédios, com a chuva prevista): não.
        let mut f = RaceFollow::new();
        for (lap, stops, w) in [(5, 0, 1), (6, 1, 1), (8, 1, 3)] {
            let mut r = race(lap);
            r.pit_stops = stops;
            r.weather = w;
            assert!(f.update(&r).is_empty(), "volta {lap}");
        }
        // Nas últimas voltas: não compensa parar.
        let mut f = RaceFollow::new();
        let mut r = race(26);
        r.weather = 2;
        f.update(&r);
        r.weather = 3;
        assert!(f.update(&r).is_empty());
        // Começou já com chuva (não se sabe que pneus tem), chuva forte, ou de forte para
        // fraca: não se diz.
        for (antes, agora) in [(3, 3), (2, 4), (4, 3)] {
            let mut f = RaceFollow::new();
            let mut r = race(5);
            r.weather = antes;
            f.update(&r);
            r.weather = agora;
            assert!(f.update(&r).is_empty(), "{antes} → {agora}");
        }
    }
}
