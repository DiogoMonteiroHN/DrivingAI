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

/// Lembra o plano em pista; cada momento diz-se uma vez.
#[derive(Debug, Default)]
pub struct RaceFollow {
    open_said: bool,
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
        let janela = ideal > 0 && ideal < r.total_laps;
        if janela && por_parar && r.lap == ideal && !self.open_said {
            out.push(WINDOW_OPEN);
        }
        if janela && r.lap >= ideal {
            self.open_said = true;
        }
        if janela
            && por_parar
            && latest > ideal
            && latest < r.total_laps
            && r.lap == latest
            && !self.last_said
        {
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
