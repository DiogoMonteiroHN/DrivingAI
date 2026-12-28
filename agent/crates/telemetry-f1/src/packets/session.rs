//! Pacote 1 — Session (pista, tempo, regras, assistências, zonas de aero/DRS, previsão).

use crate::{Header, ParseError, reader::Reader};

/// Tipo de sessão, a partir de `session_type` do pacote Session.
///
/// Números confirmados na especificação oficial da EA (*Data Output from F1 25: 2026 Season
/// Pack* v1.2, apêndice "Session types"): 0 desconhecida, 1–4 treinos, 5–9 qualificação,
/// 10–14 sprint shootout, 15–17 corrida, 18 contra-relógio.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionKind {
    Unknown,
    Practice,
    Qualifying,
    SprintShootout,
    Race,
    TimeTrial,
}

impl SessionKind {
    pub fn from_f1(session_type: u8) -> Self {
        match session_type {
            1..=4 => SessionKind::Practice,
            5..=9 => SessionKind::Qualifying,
            10..=14 => SessionKind::SprintShootout,
            15..=17 => SessionKind::Race,
            18 => SessionKind::TimeTrial,
            _ => SessionKind::Unknown,
        }
    }
}

/// Categoria do carro, a partir de `formula` (`m_formula`) do pacote Session.
///
/// Números confirmados na especificação oficial da EA (*Data Output from F1 25: 2026 Season
/// Pack* v1.2): 0 F1 Modern, 1 F1 Classic, 2 F2, 3 F1 Generic, 4 Beta, 6 Esports, 8 F1 World,
/// 9 F1 Elimination, 13 F1 26.
///
/// ⚠️ POR CONFIRMAR no jogo: que o 0 seja sempre o carro de 2025 (com o Season Pack, o de 2026
/// é o 13) e que carros usam as categorias 3, 4, 6, 8 e 9. Por isso cada uma tem a sua chave.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Formula(pub u8);

impl Formula {
    pub const F1_2025: Formula = Formula(0);
    pub const F2: Formula = Formula(2);
    pub const F1_2026: Formula = Formula(13);

    /// Chave do carro na cloud: carros com ritmos diferentes nunca têm a mesma. Uma categoria
    /// sem nome nosso fica com o número do jogo (`formula-8`), nunca com `f1`. Com hífen e não
    /// com dois pontos: a biblioteca de setups só aceita letras, números e `.'()-`.
    pub fn car_key(self) -> String {
        match self {
            Formula::F1_2026 => "f1".into(),
            Formula::F1_2025 => "f1-2025".into(),
            Formula::F2 => "f2".into(),
            Formula(n) => format!("formula-{n}"),
        }
    }

    /// Ano das regras do carro: 2025 só no F1 de 2025; o resto é o do jogo (Season Pack 2026).
    pub fn rules_year(self) -> u16 {
        match self {
            Formula::F1_2025 => 2025,
            _ => 2026,
        }
    }

    /// Os pneus são os do F1 atual (a especificação separa-os dos do F1 Classic e dos da F2):
    /// é para esses que há intermédios e limites de temperatura no engenheiro. Beta e números
    /// desconhecidos não contam.
    pub fn f1_tyres(self) -> bool {
        matches!(self.0, 0 | 3 | 6 | 8 | 9 | 13)
    }

    /// Nome na especificação, para o registo da app.
    pub fn spec_name(self) -> &'static str {
        match self.0 {
            0 => "F1 Modern",
            1 => "F1 Classic",
            2 => "F2",
            3 => "F1 Generic",
            4 => "Beta",
            6 => "Esports",
            8 => "F1 World",
            9 => "F1 Elimination",
            13 => "F1 26",
            _ => "fora da especificação",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MarshalZone {
    /// Fração da volta (0..1) onde a zona começa.
    pub start: f32,
    /// -1 desconhecido, 0 nenhuma, 1 verde, 2 azul, 3 amarela
    pub flag: i8,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AeroZone {
    /// Frações da volta (0..1).
    pub start: f32,
    pub end: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WeatherForecast {
    pub session_type: u8,
    pub time_offset_min: u8,
    /// 0 limpo … 3 chuva fraca, 4 chuva forte, 5 tempestade
    pub weather: u8,
    pub track_temperature: i8,
    pub track_temperature_change: i8,
    pub air_temperature: i8,
    pub air_temperature_change: i8,
    pub rain_percentage: u8,
}

/// Campos da sessão que o engenheiro usa. Os restantes são lidos e ignorados.
#[derive(Debug, Clone, PartialEq)]
pub struct PacketSession {
    pub header: Header,
    pub weather: u8,
    pub track_temperature: i8,
    pub air_temperature: i8,
    pub total_laps: u8,
    pub track_length_m: u16,
    pub session_type: u8,
    /// -1 = desconhecida
    pub track_id: i8,
    /// Categoria do carro: ver [`Formula`].
    pub formula: u8,
    pub session_time_left_s: u16,
    pub session_duration_s: u16,
    pub pit_speed_limit_kmh: u8,
    pub game_paused: bool,
    pub is_spectating: bool,
    pub marshal_zones: Vec<MarshalZone>,
    /// 0 nenhum, 1 Safety Car, 2 virtual, 3 volta de formação
    pub safety_car_status: u8,
    pub network_game: bool,
    pub weather_forecast: Vec<WeatherForecast>,
    pub ai_difficulty: u8,
    /// Volta ideal para parar na estratégia atual do piloto (0 = sem janela).
    pub pit_stop_window_ideal_lap: u8,
    /// Última volta para parar na estratégia atual do piloto (0 = sem janela).
    pub pit_stop_window_latest_lap: u8,
    /// Em que lugar o jogo prevê que o piloto volte à pista depois de parar (0: não o diz). ⚠️ POR CONFIRMAR no jogo se é
    /// para quem pare já, ou na volta ideal.
    pub pit_stop_rejoin_position: u8,
    pub steering_assist: u8,
    pub braking_assist: u8,
    pub gearbox_assist: u8,
    /// O jogo gere a bateria por ele: o piloto não escolhe quando a gasta.
    pub ers_assist: bool,
    pub dynamic_racing_line: u8,
    pub game_mode: u8,
    pub rule_set: u8,
    /// 0 = Regular, 1 = Strict
    pub corner_cutting_stringency: u8,
    pub parc_ferme_rules: bool,
    pub sector2_start_m: f32,
    pub sector3_start_m: f32,
    /// 0 = Full, 1 = Partial
    pub active_aero_track_status: u8,
    pub active_aero_zones_full: Vec<AeroZone>,
    pub active_aero_zones_partial: Vec<AeroZone>,
    pub drs_zones: Vec<AeroZone>,
    pub anti_lock_brakes_assist: bool,
    /// 0 off, 1 médio, 2 total
    pub traction_control_assist: u8,
}

fn zones(r: &mut Reader<'_>, max: usize) -> Result<Vec<AeroZone>, ParseError> {
    let n = usize::from(r.u8()?).min(max);
    let mut out = Vec::with_capacity(n);
    for i in 0..max {
        let z = AeroZone {
            start: r.f32()?,
            end: r.f32()?,
        };
        if i < n {
            out.push(z);
        }
    }
    Ok(out)
}

pub(crate) fn read(header: Header, r: &mut Reader<'_>) -> Result<PacketSession, ParseError> {
    let weather = r.u8()?;
    let track_temperature = r.i8()?;
    let air_temperature = r.i8()?;
    let total_laps = r.u8()?;
    let track_length_m = r.u16()?;
    let session_type = r.u8()?;
    let track_id = r.i8()?;
    let formula = r.u8()?;
    let session_time_left_s = r.u16()?;
    let session_duration_s = r.u16()?;
    let pit_speed_limit_kmh = r.u8()?;
    let game_paused = r.u8()? != 0;
    let is_spectating = r.u8()? != 0;
    let _spectator_car_index = r.u8()?;
    let _sli_pro = r.u8()?;
    let n_marshal = usize::from(r.u8()?).min(21);
    let mut marshal_zones = Vec::with_capacity(n_marshal);
    for i in 0..21 {
        let z = MarshalZone {
            start: r.f32()?,
            flag: r.i8()?,
        };
        if i < n_marshal {
            marshal_zones.push(z);
        }
    }
    let safety_car_status = r.u8()?;
    let network_game = r.u8()? != 0;
    let n_forecast = usize::from(r.u8()?).min(64);
    let mut weather_forecast = Vec::with_capacity(n_forecast);
    for i in 0..64 {
        let f = WeatherForecast {
            session_type: r.u8()?,
            time_offset_min: r.u8()?,
            weather: r.u8()?,
            track_temperature: r.i8()?,
            track_temperature_change: r.i8()?,
            air_temperature: r.i8()?,
            air_temperature_change: r.i8()?,
            rain_percentage: r.u8()?,
        };
        if i < n_forecast {
            weather_forecast.push(f);
        }
    }
    let _forecast_accuracy = r.u8()?;
    let ai_difficulty = r.u8()?;
    r.skip(3 * 4)?; // season/weekend/session link identifiers
    let pit_stop_window_ideal_lap = r.u8()?;
    let pit_stop_window_latest_lap = r.u8()?;
    let pit_stop_rejoin_position = r.u8()?;
    let steering_assist = r.u8()?;
    let braking_assist = r.u8()?;
    let gearbox_assist = r.u8()?;
    let _pit_assist = r.u8()?;
    let _pit_release_assist = r.u8()?;
    let ers_assist = r.u8()? != 0;
    let _drs_assist = r.u8()?;
    let dynamic_racing_line = r.u8()?;
    let _dynamic_racing_line_type = r.u8()?;
    let game_mode = r.u8()?;
    let rule_set = r.u8()?;
    let _time_of_day = r.u32()?;
    let _session_length = r.u8()?;
    r.skip(4)?; // unidades de velocidade/temperatura dos dois jogadores
    r.skip(3)?; // n.º de SC, VSC e bandeiras vermelhas
    // equalCarPerformance … mpOffForGriefing (14 campos u8)
    r.skip(14)?;
    let corner_cutting_stringency = r.u8()?;
    let parc_ferme_rules = r.u8()? != 0;
    // pitStopExperience … affectsLicenceLevelMP (8 campos u8)
    r.skip(8)?;
    let _num_sessions_in_weekend = r.u8()?;
    r.skip(12)?; // weekendStructure
    let sector2_start_m = r.f32()?;
    let sector3_start_m = r.f32()?;
    let active_aero_track_status = r.u8()?;
    let active_aero_zones_full = zones(r, 8)?;
    let active_aero_zones_partial = zones(r, 8)?;
    let drs_zones = zones(r, 4)?;
    let _start_reaction_time = r.f32()?;
    let anti_lock_brakes_assist = r.u8()? != 0;
    let traction_control_assist = r.u8()?;
    r.skip(3)?; // dynamicRacingLineHiVis, ColourBlind, recurringRewindPrompt
    Ok(PacketSession {
        header,
        weather,
        track_temperature,
        air_temperature,
        total_laps,
        track_length_m,
        session_type,
        track_id,
        formula,
        session_time_left_s,
        session_duration_s,
        pit_speed_limit_kmh,
        game_paused,
        is_spectating,
        marshal_zones,
        safety_car_status,
        network_game,
        weather_forecast,
        ai_difficulty,
        pit_stop_window_ideal_lap,
        pit_stop_window_latest_lap,
        pit_stop_rejoin_position,
        steering_assist,
        braking_assist,
        gearbox_assist,
        ers_assist,
        dynamic_racing_line,
        game_mode,
        rule_set,
        corner_cutting_stringency,
        parc_ferme_rules,
        sector2_start_m,
        sector3_start_m,
        active_aero_track_status,
        active_aero_zones_full,
        active_aero_zones_partial,
        drs_zones,
        anti_lock_brakes_assist,
        traction_control_assist,
    })
}

#[cfg(test)]
mod tests {
    use crate::{Formula, Packet, PacketId, parse, testutil::Writer};

    /// Escreve um pacote Session completo, campo a campo, na ordem da especificação.
    fn session_packet() -> Vec<u8> {
        let mut w = Writer::default();
        w.header(PacketId::Session as u8, 0);
        w.u8(3).i8(31).i8(24).u8(44).u16(5281).u8(10).i8(14).u8(13);
        w.u16(3600).u16(3600).u8(80).u8(0).u8(0).u8(255).u8(0);
        w.u8(2); // marshal zones
        for i in 0..21 {
            w.f32(i as f32 / 21.0).i8(if i == 1 { 3 } else { 0 });
        }
        w.u8(0).u8(1); // safety car, network game
        w.u8(1); // forecast samples
        for _ in 0..64 {
            w.u8(10).u8(15).u8(3).i8(30).i8(1).i8(23).i8(2).u8(60);
        }
        w.u8(0).u8(95); // forecast accuracy, ai difficulty
        w.u32(1).u32(2).u32(3).u8(22).u8(26).u8(5);
        w.u8(0)
            .u8(2)
            .u8(1)
            .u8(0)
            .u8(0)
            .u8(1)
            .u8(0)
            .u8(1)
            .u8(0)
            .u8(5)
            .u8(1);
        w.u32(840).u8(7).u8(1).u8(0).u8(1).u8(0).u8(0).u8(0).u8(0);
        w.zeros(14);
        w.u8(1).u8(1); // corner cutting strict, parc fermé on
        w.zeros(8);
        w.u8(3).zeros(12);
        w.f32(1800.0).f32(3600.0);
        w.u8(1); // active aero partial
        w.u8(2);
        for i in 0..8 {
            w.f32(0.1 * i as f32).f32(0.1 * i as f32 + 0.05);
        }
        w.u8(1);
        for _ in 0..8 {
            w.f32(0.5).f32(0.6);
        }
        w.u8(1);
        for _ in 0..4 {
            w.f32(0.02).f32(0.12);
        }
        w.f32(0.0).u8(1).u8(2).u8(0).u8(0).u8(0);
        w.into_bytes()
    }

    #[test]
    fn each_formula_has_its_own_car_key() {
        assert_eq!(Formula::F1_2026.car_key(), "f1");
        assert_eq!(Formula::F1_2025.car_key(), "f1-2025");
        assert_eq!(Formula::F2.car_key(), "f2");
        assert_eq!(Formula(8).car_key(), "formula-8");
        // Todos os valores possíveis: chaves diferentes e aceites pela base de dados
        // (`sessions.carro` até 60 caracteres; `public_setups.carro` sem dois pontos).
        let chaves: std::collections::HashSet<String> =
            (0..=u8::MAX).map(|n| Formula(n).car_key()).collect();
        assert_eq!(chaves.len(), 256);
        assert!(chaves.iter().all(|k| {
            (1..=60).contains(&k.len()) && k.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
        }));
        assert_eq!(Formula::F1_2025.rules_year(), 2025);
        assert_eq!(Formula::F2.rules_year(), 2026);
        assert_eq!(Formula::F1_2026.rules_year(), 2026);
        assert!(Formula::F1_2026.f1_tyres() && Formula::F1_2025.f1_tyres());
        assert!(!Formula::F2.f1_tyres() && !Formula(1).f1_tyres() && !Formula(99).f1_tyres());
    }

    #[test]
    fn layout_matches_spec_size() {
        assert_eq!(session_packet().len(), 926);
    }

    #[test]
    fn parses_fields_used_by_the_engineer() {
        let Packet::Session(s) = parse(&session_packet()).unwrap() else {
            panic!()
        };
        assert_eq!(s.track_length_m, 5281);
        assert_eq!(s.total_laps, 44);
        assert_eq!(s.track_id, 14);
        assert_eq!(s.formula, 13);
        assert_eq!(s.pit_speed_limit_kmh, 80);
        assert_eq!(s.marshal_zones.len(), 2);
        assert_eq!(s.marshal_zones[1].flag, 3);
        assert!(s.network_game);
        assert_eq!(s.weather_forecast.len(), 1);
        assert_eq!(s.weather_forecast[0].rain_percentage, 60);
        assert_eq!(s.ai_difficulty, 95);
        assert_eq!(
            (s.pit_stop_window_ideal_lap, s.pit_stop_window_latest_lap),
            (22, 26)
        );
        assert_eq!(s.pit_stop_rejoin_position, 5);
        assert_eq!(s.braking_assist, 2);
        assert_eq!(s.gearbox_assist, 1);
        assert!(s.ers_assist);
        assert_eq!(s.dynamic_racing_line, 1);
        assert_eq!(s.game_mode, 5);
        assert_eq!(s.rule_set, 1);
        assert_eq!(s.corner_cutting_stringency, 1);
        assert!(s.parc_ferme_rules);
        assert_eq!(s.sector2_start_m, 1800.0);
        assert_eq!(s.sector3_start_m, 3600.0);
        assert_eq!(s.active_aero_track_status, 1);
        assert_eq!(s.active_aero_zones_full.len(), 2);
        assert_eq!(s.active_aero_zones_partial.len(), 1);
        assert_eq!(s.drs_zones.len(), 1);
        assert!(s.anti_lock_brakes_assist);
        assert_eq!(s.traction_control_assist, 2);
    }

    #[test]
    fn zone_counts_above_max_are_clamped() {
        let mut b = session_packet();
        // m_numMarshalZones vem depois de 18 bytes do corpo.
        b[29 + 18] = 200;
        let Packet::Session(s) = parse(&b).unwrap() else {
            panic!()
        };
        assert_eq!(s.marshal_zones.len(), 21);
    }

    #[test]
    fn forecast_and_aero_counts_are_clamped() {
        let mut b = session_packet();
        // Depois de 21 zonas (5 bytes cada) vêm SC, jogo em rede e o n.º de previsões.
        let n_forecast = 29 + 18 + 1 + 21 * 5 + 2;
        b[n_forecast] = 255;
        // Contadores das zonas de asa ativa/DRS: a partir do fim do pacote.
        let end = b.len();
        let drs = end - 3 - 1 - 1 - 4 - 4 * 8 - 1;
        let partial = drs - 8 * 8 - 1;
        let full = partial - 8 * 8 - 1;
        b[full] = 200;
        b[partial] = 9;
        b[drs] = 5;
        let Packet::Session(s) = parse(&b).unwrap() else {
            panic!()
        };
        assert_eq!(s.weather_forecast.len(), 64);
        assert_eq!(s.active_aero_zones_full.len(), 8);
        assert_eq!(s.active_aero_zones_partial.len(), 8);
        assert_eq!(s.drs_zones.len(), 4);
    }
}

#[cfg(test)]
mod kind_tests {
    use super::SessionKind;

    #[test]
    fn session_types_map_to_kinds() {
        assert_eq!(SessionKind::from_f1(0), SessionKind::Unknown);
        assert_eq!(SessionKind::from_f1(1), SessionKind::Practice);
        assert_eq!(SessionKind::from_f1(7), SessionKind::Qualifying);
        assert_eq!(SessionKind::from_f1(12), SessionKind::SprintShootout);
        assert_eq!(SessionKind::from_f1(15), SessionKind::Race);
        assert_eq!(SessionKind::from_f1(18), SessionKind::TimeTrial);
        assert_eq!(SessionKind::from_f1(200), SessionKind::Unknown);
    }
}
