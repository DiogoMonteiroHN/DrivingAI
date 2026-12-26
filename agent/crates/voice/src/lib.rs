//! Voz do engenheiro (passo 7): da lista de pedaços (ids) ao que se toca.
//!
//! A biblioteca de cada língua (`agent/voice/<língua>/manifest.json` + ficheiros `.ogg`) é
//! gravada uma vez (Gemini TTS via MuAPI, `scripts/voz/`). Aqui:
//! - [`Library`] lê o manifesto: id → ficheiro, texto e duração;
//! - [`Library::plan`] junta os pedaços com as pausas da pontuação (como
//!   `scripts/voz/montar.py`), à velocidade e volume do piloto;
//! - se faltar algum pedaço, a frase **inteira** vai para a voz gerada na hora
//!   ([`Speech::Generated`]) e os ids em falta ficam registados ([`Library::missing`]) para
//!   a tarefa semanal os gravar — nunca meia frase gravada e meia gerada.
//!
//! Tocar o som (Windows, WASAPI) vem a seguir e só se testa no PC; aqui fica tudo o que
//! se decide antes de tocar, testado sem placa de som.

use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::Deserialize;

pub mod stretch;

/// Pausa depois de cada pedaço, conforme a pontuação com que acaba (ms).
fn pause_after_ms(text: &str) -> u32 {
    match text.trim_end().chars().last() {
        Some(',') => 90,
        Some(':') => 160,
        Some('.' | '!' | '?') => 260,
        _ => 40,
    }
}

/// Velocidade da fala (fração): 0,8× a 1,5×, como no PLANO ("fala mais depressa").
pub const MIN_SPEED: f32 = 0.8;
pub const MAX_SPEED: f32 = 1.5;
/// Manifesto maior do que isto não é lido (proteção contra ficheiros estragados).
const MAX_MANIFEST_BYTES: u64 = 8 * 1024 * 1024;
/// Ids em falta guardados por sessão.
const MAX_MISSING: usize = 1_000;

#[derive(Debug, Clone, PartialEq)]
pub struct Clip {
    pub id: String,
    pub path: PathBuf,
    pub text: String,
    pub duration: Duration,
}

/// O que tocar para uma mensagem.
#[derive(Debug, Clone, PartialEq)]
pub enum Speech {
    /// Pedaços gravados, cada um com a pausa (já ajustada à velocidade) a seguir.
    Recorded {
        clips: Vec<(Clip, Duration)>,
        speed: f32,
        volume: f32,
    },
    /// Sem pedaços para toda a frase: voz gerada na hora com este texto.
    Generated {
        text: String,
        speed: f32,
        volume: f32,
        /// `true` só para o que não é tempo real (conversa, resumo do fim da sessão): pode
        /// ir à voz da cloud. `false` (carro em pista): só a voz local, sem esperar pela
        /// rede (PLANO §6, regra da voz).
        conversation: bool,
    },
}

impl Speech {
    /// Quanto tempo demora a dizer (para o árbitro saber quando a voz acaba). Na voz
    /// gerada é uma estimativa (65 ms por carácter a 1×).
    pub fn duration(&self) -> Duration {
        let speed = |s: f32| {
            if s.is_finite() {
                s.clamp(MIN_SPEED, MAX_SPEED)
            } else {
                1.0
            }
        };
        match self {
            Speech::Recorded {
                clips, speed: s, ..
            } => clips
                .iter()
                .map(|(c, pause)| c.duration.div_f32(speed(*s)) + *pause)
                .sum(),
            Speech::Generated { text, speed: s, .. } => {
                Duration::from_millis(65 * text.chars().count() as u64).div_f32(speed(*s))
            }
        }
    }
}

#[derive(Debug, Deserialize)]
struct Manifest {
    lingua: String,
    frases: HashMap<String, Entry>,
}

#[derive(Debug, Deserialize)]
struct Entry {
    texto: String,
    ficheiro: String,
    duracao_s: f64,
}

#[derive(Debug)]
pub enum LoadError {
    Io(std::io::Error),
    TooBig(u64),
    Json(serde_json::Error),
    /// O ficheiro de um pedaço não é `<id>.ogg` com um id simples (`[a-z0-9._]`): evita
    /// trocas de pedaços, caminhos para fora da pasta e nomes reservados do Windows.
    BadPath(String),
}

impl std::fmt::Display for LoadError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            LoadError::Io(e) => write!(f, "não consegui ler o manifesto: {e}"),
            LoadError::TooBig(n) => write!(f, "manifesto grande demais ({n} bytes)"),
            LoadError::Json(e) => write!(f, "manifesto inválido: {e}"),
            LoadError::BadPath(p) => write!(f, "ficheiro fora da pasta da voz: {p}"),
        }
    }
}

impl std::error::Error for LoadError {}

/// A voz desta língua pode ler o texto que o engenheiro escreve (em português)? As frases
/// do motor são escritas em PT: uma voz espanhola ou inglesa só diz pedaços gravados na sua
/// língua; o que não estiver gravado não se diz (nunca uma voz estrangeira a ler português).
pub fn reads_portuguese_text(language: &str) -> bool {
    let l = language.to_ascii_lowercase();
    l == "pt" || l.starts_with("pt-")
}

#[derive(Debug, Default)]
pub struct Library {
    language: String,
    clips: HashMap<String, Clip>,
    missing: BTreeSet<String>,
    /// Pedaços no manifesto cujo ficheiro não está no disco (ficam de fora).
    missing_files: Vec<String>,
    /// Mensagens sem pedaços definidos (frase que o catálogo ainda não cobre).
    no_pattern: u64,
}

/// Id de pedaço válido: letras minúsculas, algarismos, `.` e `_`, sem começar por `.`.
fn valid_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 80
        && !id.starts_with('.')
        && id
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'.' || b == b'_')
}

impl Library {
    /// Lê `<pasta>/manifest.json` (a pasta de uma língua, ex.: `agent/voice/pt-PT`).
    pub fn load(dir: &Path) -> Result<Self, LoadError> {
        use std::io::Read;
        let path = dir.join("manifest.json");
        // Lê no máximo o limite (+1 para saber se passou), mesmo de um ficheiro especial.
        let mut text = String::new();
        std::fs::File::open(&path)
            .map_err(LoadError::Io)?
            .take(MAX_MANIFEST_BYTES + 1)
            .read_to_string(&mut text)
            .map_err(LoadError::Io)?;
        if text.len() as u64 > MAX_MANIFEST_BYTES {
            return Err(LoadError::TooBig(text.len() as u64));
        }
        let mut lib = Self::from_json(dir, &text)?;
        // Nunca meia frase: um pedaço sem ficheiro no disco não conta como gravado.
        let gone: Vec<String> = lib
            .clips
            .values()
            .filter(|c| !c.path.is_file())
            .map(|c| c.id.clone())
            .collect();
        for id in &gone {
            lib.clips.remove(id);
        }
        lib.missing_files = gone;
        lib.missing_files.sort();
        Ok(lib)
    }

    /// Pedaços do manifesto sem ficheiro no disco (deixados de fora ao carregar).
    pub fn missing_files(&self) -> &[String] {
        &self.missing_files
    }

    /// Mensagens ditas com a voz gerada por não terem pedaços definidos.
    pub fn without_pieces(&self) -> u64 {
        self.no_pattern
    }

    /// Como [`Library::load`], a partir do texto do manifesto.
    pub fn from_json(dir: &Path, json: &str) -> Result<Self, LoadError> {
        let m: Manifest = serde_json::from_str(json).map_err(LoadError::Json)?;
        let mut clips = HashMap::with_capacity(m.frases.len());
        for (id, e) in m.frases {
            // O ficheiro é sempre `<id>.ogg`: sem trocas, sem caminhos, sem nomes reservados
            // do Windows (CON, NUL…), porque o id só tem minúsculas, algarismos, `.` e `_`.
            if !valid_id(&id) || e.ficheiro != format!("{id}.ogg") {
                return Err(LoadError::BadPath(e.ficheiro));
            }
            let secs = if e.duracao_s.is_finite() {
                e.duracao_s.clamp(0.0, 30.0)
            } else {
                0.0
            };
            clips.insert(
                id.clone(),
                Clip {
                    id,
                    path: dir.join(&e.ficheiro),
                    text: e.texto,
                    duration: Duration::from_secs_f64(secs),
                },
            );
        }
        Ok(Self {
            language: m.lingua,
            clips,
            ..Self::default()
        })
    }

    pub fn language(&self) -> &str {
        &self.language
    }

    pub fn len(&self) -> usize {
        self.clips.len()
    }

    pub fn is_empty(&self) -> bool {
        self.clips.is_empty()
    }

    pub fn get(&self, id: &str) -> Option<&Clip> {
        self.clips.get(id)
    }

    /// O texto de cada pedaço carregado (id, texto), na língua desta biblioteca. Os pedaços
    /// cujo `.ogg` falta não estão aqui (o `load` deixa-os de fora).
    pub fn texts(&self) -> impl Iterator<Item = (&str, &str)> {
        self.clips
            .iter()
            .map(|(id, c)| (id.as_str(), c.text.as_str()))
    }

    /// Quanto dura cada pedaço carregado à velocidade normal, e a pausa que leva a seguir quando não
    /// é o último da frase (id, duração, pausa). As mesmas contas de [`Self::plan`].
    pub fn durations(&self) -> impl Iterator<Item = (&str, Duration, Duration)> {
        self.clips.iter().map(|(id, c)| {
            let pause = Duration::from_millis(u64::from(pause_after_ms(&c.text)));
            (id.as_str(), c.duration, pause)
        })
    }

    /// O que tocar para uma mensagem: os `pieces` (de
    /// `drivingai_engineer::speech::pieces`) se houver todos, senão o `text` em voz gerada.
    /// `speed_pct` e `volume_pct` vêm das preferências do piloto.
    pub fn plan(
        &mut self,
        pieces: Option<&[String]>,
        text: &str,
        speed_pct: u16,
        volume_pct: u8,
    ) -> Speech {
        let speed = (f32::from(speed_pct) / 100.0).clamp(MIN_SPEED, MAX_SPEED);
        let volume = f32::from(volume_pct.min(100)) / 100.0;
        let generated = || Speech::Generated {
            text: text.to_string(),
            speed,
            volume,
            conversation: false,
        };
        let Some(pieces) = pieces.filter(|p| !p.is_empty()) else {
            self.no_pattern = self.no_pattern.saturating_add(1);
            return generated();
        };
        let mut clips = Vec::with_capacity(pieces.len());
        let mut lacking = Vec::new();
        for (i, id) in pieces.iter().enumerate() {
            match self.clips.get(id) {
                Some(c) => {
                    let last = i + 1 == pieces.len();
                    let pause = if last { 0 } else { pause_after_ms(&c.text) };
                    let pause = Duration::from_millis(u64::from(pause)).div_f32(speed);
                    clips.push((c.clone(), pause));
                }
                None => lacking.push(id.clone()),
            }
        }
        if lacking.is_empty() {
            return Speech::Recorded {
                clips,
                speed,
                volume,
            };
        }
        for id in lacking {
            if self.missing.len() < MAX_MISSING {
                self.missing.insert(id);
            }
        }
        generated()
    }

    /// Pedaços pedidos que não estão gravados nesta língua (para a tarefa semanal).
    pub fn missing(&self) -> impl Iterator<Item = &str> {
        self.missing.iter().map(String::as_str)
    }
}

#[cfg(test)]
mod tests;
