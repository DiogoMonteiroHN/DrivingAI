//! A `SessionInfo` do iRacing: texto YAML que o simulador escreve na memória partilhada
//! (pista, sessões, carro do piloto). Muda pouco (o `sessionInfoUpdate` sobe quando muda).
//!
//! Lê-se com um leitor mínimo por indentação, só para as chaves de que precisamos: o YAML
//! do iRacing tem nomes de pilotos e equipas sem aspas (com `:` ou `#`), que partem leitores
//! estritos. Chaves que faltem ficam `None`: nada se inventa.

/// Uma sessão do fim de semana (treinos, qualificação, corrida…).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SessionEntry {
    pub num: i32,
    /// Texto do iRacing, ex.: "Practice", "Lone Qualify", "Race", "Offline Testing".
    pub kind: String,
    /// Voltas da sessão (`None`: "unlimited" ou desconhecido).
    pub laps: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct SessionInfo {
    /// Id da pista (cada configuração tem o seu).
    pub track_id: Option<i64>,
    /// Comprimento da pista (m), do texto "6.93 km".
    pub track_length_m: Option<f32>,
    pub session_id: Option<i64>,
    pub subsession_id: Option<i64>,
    pub sessions: Vec<SessionEntry>,
    /// Índice do carro do piloto (`DriverInfo: DriverCarIdx`).
    pub player_car_idx: Option<i64>,
    /// Id do carro do piloto (`CarID` do piloto em `Drivers`).
    pub player_car_id: Option<i64>,
    /// Índices dos carros de segurança (`CarIsPaceCar: 1`): não são adversários.
    pub pace_car_idx: Vec<i64>,
}

impl SessionInfo {
    pub fn parse(text: &str) -> Self {
        let doc = Doc::new(text);
        let weekend = doc.section("WeekendInfo");
        let driver = doc.section("DriverInfo");
        let player_car_idx = driver.as_ref().and_then(|d| d.int("DriverCarIdx"));
        let player_car_id = driver.as_ref().and_then(|d| {
            d.list("Drivers")
                .into_iter()
                .find(|c| c.int("CarIdx") == player_car_idx && player_car_idx.is_some())
                .and_then(|c| c.int("CarID"))
        });
        let pace_car_idx = driver
            .as_ref()
            .map(|d| {
                d.list("Drivers")
                    .into_iter()
                    .filter(|c| c.int("CarIsPaceCar") == Some(1))
                    .filter_map(|c| c.int("CarIdx"))
                    .collect()
            })
            .unwrap_or_default();
        let sessions = doc
            .section("SessionInfo")
            .map(|s| {
                s.list("Sessions")
                    .into_iter()
                    .filter_map(|e| {
                        Some(SessionEntry {
                            num: i32::try_from(e.int("SessionNum")?).ok()?,
                            kind: e.text("SessionType").unwrap_or_default().to_string(),
                            laps: e
                                .text("SessionLaps")
                                .and_then(|l| l.parse::<u32>().ok())
                                .filter(|&l| l > 0 && l < 32_767),
                        })
                    })
                    .collect()
            })
            .unwrap_or_default();
        Self {
            track_id: weekend.as_ref().and_then(|w| w.int("TrackID")),
            track_length_m: weekend
                .as_ref()
                .and_then(|w| w.text("TrackLength"))
                .and_then(length_m),
            session_id: weekend.as_ref().and_then(|w| w.int("SessionID")),
            subsession_id: weekend.as_ref().and_then(|w| w.int("SubSessionID")),
            sessions,
            player_car_idx,
            player_car_id,
            pace_car_idx,
        }
    }

    pub fn session(&self, num: i32) -> Option<&SessionEntry> {
        self.sessions.iter().find(|s| s.num == num)
    }
}

/// "6.93 km" → 6930 m (também aceita "mi" e "m"). Fora de 0,3–30 km: `None`.
fn length_m(t: &str) -> Option<f32> {
    let mut it = t.split_whitespace();
    let n: f32 = it.next()?.parse().ok()?;
    let m = match it.next().unwrap_or("km") {
        "km" => n * 1000.0,
        "mi" => n * 1609.344,
        "m" => n,
        _ => return None,
    };
    (300.0..=30_000.0).contains(&m).then_some(m)
}

/// Linhas com a indentação já medida (espaços), sem as vazias e sem `---`/`...`.
struct Doc<'a> {
    root: Block<'a>,
}

impl<'a> Doc<'a> {
    fn new(text: &'a str) -> Self {
        let lines = text
            .lines()
            .filter_map(|l| {
                let t = l.trim_end();
                let body = t.trim_start();
                if body.is_empty() || body == "---" || body == "..." {
                    return None;
                }
                Some((t.len() - body.len(), body))
            })
            .collect();
        Self {
            root: Block { lines },
        }
    }

    fn section(&self, key: &str) -> Option<Block<'a>> {
        self.root.child(key)
    }
}

/// Um bloco de linhas (o conteúdo de uma chave ou de um item de lista). As chaves diretas
/// do bloco são as linhas com a menor indentação.
#[derive(Debug, Clone)]
struct Block<'a> {
    lines: Vec<(usize, &'a str)>,
}

impl<'a> Block<'a> {
    fn base(&self) -> Option<usize> {
        self.lines.iter().map(|(i, _)| *i).min()
    }

    /// O valor de `key: valor` numa linha direta do bloco.
    fn text(&self, key: &str) -> Option<&'a str> {
        let base = self.base()?;
        self.lines.iter().find_map(|&(ind, body)| {
            if ind != base {
                return None;
            }
            let rest = body.strip_prefix(key)?.strip_prefix(':')?;
            Some(rest.trim())
        })
    }

    fn int(&self, key: &str) -> Option<i64> {
        self.text(key)?.parse().ok()
    }

    /// As linhas dentro de `key:` (mais indentadas, ou itens `- ` à mesma indentação, como o
    /// iRacing escreve as listas).
    fn child(&self, key: &str) -> Option<Block<'a>> {
        let base = self.base()?;
        let start = self.lines.iter().position(|&(ind, body)| {
            ind == base && body.strip_prefix(key).is_some_and(|r| r.trim() == ":")
        })?;
        let rest = &self.lines[start + 1..];
        let end = rest
            .iter()
            .position(|&(ind, body)| ind < base || (ind == base && !body.starts_with("- ")))
            .unwrap_or(rest.len());
        (end > 0).then(|| Block {
            lines: rest[..end].to_vec(),
        })
    }

    /// Os itens da lista em `key:`. Cada `- ` abre um item; a primeira chave do item (depois
    /// de `- `) passa a ter a mesma indentação das outras.
    fn list(&self, key: &str) -> Vec<Block<'a>> {
        let Some(b) = self.child(key) else {
            return Vec::new();
        };
        let Some(dash) = b
            .lines
            .iter()
            .filter(|(_, body)| body.starts_with("- "))
            .map(|(i, _)| *i)
            .min()
        else {
            return Vec::new();
        };
        let mut out: Vec<Block<'a>> = Vec::new();
        for &(ind, body) in &b.lines {
            if ind == dash
                && let Some(first) = body.strip_prefix("- ")
            {
                let first = first.trim_start();
                let extra = body.len() - first.len();
                out.push(Block {
                    lines: vec![(ind + extra, first)],
                });
            } else if let Some(item) = out.last_mut()
                && ind > dash
            {
                item.lines.push((ind, body));
            }
        }
        out
    }
}
