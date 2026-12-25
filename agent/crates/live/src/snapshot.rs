//! O que o ecrã ao vivo mostra em cada instante, e a sua conversão para JSON.
//!
//! JSON escrito à mão (sem dependências): só números e textos curtos, com os textos
//! escapados. Números não finitos (NaN, infinito) vão como `null`.

use std::fmt::Write;

/// Cor de um microsetor, como na cronometragem.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SectorColor {
    #[default]
    None,
    /// Melhor absoluto da sessão.
    Purple,
    /// Melhor pessoal.
    Green,
    /// Mais lento.
    Yellow,
}

impl SectorColor {
    fn code(self) -> &'static str {
        match self {
            SectorColor::None => "n",
            SectorColor::Purple => "p",
            SectorColor::Green => "g",
            SectorColor::Yellow => "y",
        }
    }
}

/// Uma linha do painel "Ver equipa" (passo 3.5): um especialista da equipa virtual.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct TeamEntry {
    /// Identificador estável do especialista ("spotter", "pneus"…); a página põe o nome.
    pub id: &'static str,
    /// "i" sem observações, "o" a trabalhar (verde), "a" atenção (amarelo).
    pub status: &'static str,
    /// Última observação.
    pub text: String,
    /// O engenheiro já a disse ao piloto.
    pub said: bool,
}

/// Máximo de linhas do painel da equipa enviadas.
pub const MAX_TEAM: usize = 12;

/// Um instante do ecrã ao vivo.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct LiveSnapshot {
    pub lap: u8,
    pub lap_time_ms: u32,
    /// Diferença para o alvo (ms; negativo = mais rápido).
    pub delta_ms: i32,
    pub target_ms: Option<u32>,
    pub ideal_ms: Option<u32>,
    pub distance_m: f32,
    pub track_length_m: f32,
    pub speed_kmh: f32,
    pub gear: i8,
    pub throttle: f32,
    pub brake: f32,
    pub microsectors: Vec<SectorColor>,
    /// Última mensagem do rádio.
    pub radio: String,
    /// Posição do carro no mapa (x, z do jogo, em metros).
    pub pos: Option<(f32, f32)>,
    /// Versão do mapa da pista (muda quando há um mapa novo em `/map`).
    pub map_version: u32,
    /// O piloto está a falar com o engenheiro (botão do volante carregado).
    pub listening: bool,
    /// Modo de condução ("Corrida", "Poupar pneus"…); vazio se não houver.
    pub mode: String,
    /// Painel da equipa: só os especialistas que já observaram alguma coisa vão no JSON.
    pub team: Vec<TeamEntry>,
}

/// Máximo de caracteres do texto do rádio enviado ao ecrã.
pub const MAX_RADIO_CHARS: usize = 240;
/// Máximo de microsetores enviados.
pub const MAX_MICROSECTORS: usize = 100;

pub(crate) fn num(out: &mut String, v: f32) {
    // Arredonda primeiro: com valores enormes (pacote estragado) `v * 10` dá infinito,
    // e `inf` não é JSON.
    let r = (v * 10.0).round() / 10.0;
    if r.is_finite() {
        let _ = write!(out, "{r}");
    } else {
        out.push_str("null");
    }
}

fn opt(out: &mut String, v: Option<u32>) {
    match v {
        Some(v) => {
            let _ = write!(out, "{v}");
        }
        None => out.push_str("null"),
    }
}

/// Texto em JSON, com escape de tudo o que é perigoso (aspas, barras, controlo, `<`).
pub(crate) fn text(out: &mut String, s: &str) {
    out.push('"');
    for c in s.chars().take(MAX_RADIO_CHARS) {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '<' => out.push_str("\\u003c"),
            '>' => out.push_str("\\u003e"),
            '&' => out.push_str("\\u0026"),
            c if (c as u32) < 0x20 || c == '\u{2028}' || c == '\u{2029}' => {
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out.push('"');
}

impl LiveSnapshot {
    pub fn to_json(&self) -> String {
        let mut o = String::with_capacity(256);
        let _ = write!(
            o,
            "{{\"lap\":{},\"t\":{},\"d\":{},\"target\":",
            self.lap, self.lap_time_ms, self.delta_ms
        );
        opt(&mut o, self.target_ms);
        o.push_str(",\"ideal\":");
        opt(&mut o, self.ideal_ms);
        o.push_str(",\"dist\":");
        num(&mut o, self.distance_m);
        o.push_str(",\"len\":");
        num(&mut o, self.track_length_m);
        o.push_str(",\"v\":");
        num(&mut o, self.speed_kmh);
        let _ = write!(o, ",\"g\":{}", self.gear);
        o.push_str(",\"thr\":");
        num(&mut o, self.throttle.clamp(0.0, 1.0));
        o.push_str(",\"brk\":");
        num(&mut o, self.brake.clamp(0.0, 1.0));
        o.push_str(",\"ms\":\"");
        for c in self.microsectors.iter().take(MAX_MICROSECTORS) {
            o.push_str(c.code());
        }
        o.push_str("\",\"radio\":");
        text(&mut o, &self.radio);
        match self.pos {
            Some((x, z)) => {
                o.push_str(",\"x\":");
                num(&mut o, x);
                o.push_str(",\"z\":");
                num(&mut o, z);
            }
            None => o.push_str(",\"x\":null,\"z\":null"),
        }
        let _ = write!(o, ",\"mapv\":{}", self.map_version);
        if self.listening {
            o.push_str(",\"ptt\":1");
        }
        if !self.mode.is_empty() {
            o.push_str(",\"mode\":");
            text(&mut o, &self.mode);
        }
        let mut first = true;
        for t in self
            .team
            .iter()
            .filter(|t| t.status != "i" && !t.text.is_empty())
            .take(MAX_TEAM)
        {
            o.push_str(if first { ",\"team\":[[" } else { ",[" });
            first = false;
            text(&mut o, t.id);
            o.push(',');
            text(&mut o, t.status);
            o.push(',');
            text(&mut o, &t.text);
            o.push_str(if t.said { ",1]" } else { ",0]" });
        }
        if !first {
            o.push(']');
        }
        o.push('}');
        o
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn json_has_all_fields() {
        let s = LiveSnapshot {
            lap: 6,
            lap_time_ms: 92_517,
            delta_ms: -227,
            target_ms: Some(104_000),
            ideal_ms: None,
            distance_m: 1234.56,
            track_length_m: 5000.0,
            speed_kmh: 294.0,
            gear: 8,
            throttle: 1.0,
            brake: 0.0,
            microsectors: vec![SectorColor::Purple, SectorColor::Green, SectorColor::None],
            radio: "Curva 4: trava nos 100.".into(),
            ..Default::default()
        };
        assert_eq!(
            s.to_json(),
            "{\"lap\":6,\"t\":92517,\"d\":-227,\"target\":104000,\"ideal\":null,\"dist\":1234.6,\"len\":5000,\"v\":294,\"g\":8,\"thr\":1,\"brk\":0,\"ms\":\"pgn\",\"radio\":\"Curva 4: trava nos 100.\",\"x\":null,\"z\":null,\"mapv\":0}"
        );
    }

    #[test]
    fn team_panel_lists_only_specialists_with_observations() {
        let s = LiveSnapshot {
            team: vec![
                TeamEntry {
                    id: "performance",
                    status: "o",
                    text: "Curva 1: trava nos 50.".into(),
                    said: true,
                },
                TeamEntry {
                    id: "spotter",
                    status: "a",
                    text: "Safety Car<script>".into(),
                    said: false,
                },
                TeamEntry {
                    id: "pneus",
                    status: "i",
                    text: String::new(),
                    said: false,
                },
            ],
            ..Default::default()
        };
        let j = s.to_json();
        assert!(j.ends_with(
            ",\"team\":[[\"performance\",\"o\",\"Curva 1: trava nos 50.\",1],[\"spotter\",\"a\",\"Safety Car\\u003cscript\\u003e\",0]]}"
        ), "{j}");
        assert!(!j.contains("pneus"));
    }

    #[test]
    fn hostile_text_and_numbers_are_safe() {
        let s = LiveSnapshot {
            speed_kmh: f32::NAN,
            throttle: 7.0,
            radio: "</script><img src=x onerror=alert(1)>\"\\\n\u{2028}".into(),
            ..Default::default()
        };
        let j = s.to_json();
        assert!(!j.contains('<') && !j.contains('>'));
        assert!(j.contains("\"v\":null"));
        assert!(j.contains("\"thr\":1"));
        assert!(j.contains("\\\"\\\\\\u000a\\u2028"));
        assert!(!j.contains("\"mode\""), "sem modo, sem campo");
        assert!(!j.contains("\"team\""), "sem observações, sem campo");
        let m = LiveSnapshot {
            mode: "Poupar pneus<b>".into(),
            ..Default::default()
        };
        assert!(
            m.to_json()
                .contains("\"mode\":\"Poupar pneus\\u003cb\\u003e\"")
        );
        let long = LiveSnapshot {
            radio: "a".repeat(10_000),
            microsectors: vec![SectorColor::Green; 10_000],
            ..Default::default()
        };
        assert!(long.to_json().len() < MAX_RADIO_CHARS + MAX_MICROSECTORS + 300);
        let pos = LiveSnapshot {
            pos: Some((f32::INFINITY, -12.34)),
            map_version: 3,
            ..Default::default()
        };
        assert!(
            pos.to_json()
                .ends_with(",\"x\":null,\"z\":-12.3,\"mapv\":3}")
        );
        // Finitos mas enormes (pacote estragado): nada de `inf` no JSON.
        let huge = LiveSnapshot {
            speed_kmh: f32::MAX,
            pos: Some((3.4e38, -3.4e38)),
            ..Default::default()
        };
        let j = huge.to_json();
        assert!(!j.contains("inf"), "{j}");
        assert!(j.contains("\"v\":null") && j.contains("\"x\":null,\"z\":null"));
        let map = TrackMap {
            points: vec![(f32::MAX, 1.0)],
            corners: vec![(1, f32::MAX, 0.0)],
            real: vec![(f32::NAN, 0.0)],
        };
        assert_eq!(map.to_json(), "{\"pts\":[],\"corners\":[]}");
        let com_real = TrackMap {
            real: vec![(1.5, -2.0), (3.0, 4.0)],
            ..TrackMap::default()
        };
        assert_eq!(
            com_real.to_json(),
            "{\"pts\":[],\"corners\":[],\"real\":[[1.5,-2],[3,4]]}"
        );
    }
}

/// Mapa da pista para o ecrã: contorno (pontos x, z) e curvas numeradas.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct TrackMap {
    pub points: Vec<(f32, f32)>,
    pub corners: Vec<(u8, f32, f32)>,
    /// Traçado real (OpenStreetMap) já nas coordenadas do jogo (ver [`crate::osm`]); vazio
    /// se não houver ou não encaixar.
    pub real: Vec<(f32, f32)>,
}

/// Coordenada aceitável no mapa (nenhuma pista mede mais de 1000 km).
fn coord_ok(v: f32) -> bool {
    v.is_finite() && v.abs() < 1.0e6
}

/// Máximo de pontos do contorno enviados ao ecrã.
pub const MAX_MAP_POINTS: usize = 2_000;

impl TrackMap {
    pub fn to_json(&self) -> String {
        let mut o = String::with_capacity(self.points.len() * 16 + 64);
        o.push_str("{\"pts\":[");
        let mut first = true;
        for &(x, z) in self.points.iter().take(MAX_MAP_POINTS) {
            if !(coord_ok(x) && coord_ok(z)) {
                continue;
            }
            if !first {
                o.push(',');
            }
            first = false;
            o.push('[');
            num(&mut o, x);
            o.push(',');
            num(&mut o, z);
            o.push(']');
        }
        o.push_str("],\"corners\":[");
        let mut first = true;
        for &(n, x, z) in self.corners.iter().take(60) {
            if !(coord_ok(x) && coord_ok(z)) {
                continue;
            }
            if !first {
                o.push(',');
            }
            first = false;
            let _ = write!(o, "[{n},");
            num(&mut o, x);
            o.push(',');
            num(&mut o, z);
            o.push(']');
        }
        o.push(']');
        let mut first = true;
        for &(x, z) in self.real.iter().take(MAX_MAP_POINTS) {
            if !(coord_ok(x) && coord_ok(z)) {
                continue;
            }
            o.push_str(if first { ",\"real\":[" } else { "," });
            first = false;
            o.push('[');
            num(&mut o, x);
            o.push(',');
            num(&mut o, z);
            o.push(']');
        }
        if !first {
            o.push(']');
        }
        o.push('}');
        o
    }
}
