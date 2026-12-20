//! A fonte iRacing para a app: liga-se à memória partilhada quando o simulador está aberto
//! e entrega os pacotes traduzidos. Fora do Windows nunca há iRacing (só os testes usam o
//! resto do crate).

use drivingai_telemetry_f1::Packet;

use std::time::{Duration, Instant};

use drivingai_shm::Mapping;

use crate::irsdk::{Error, HEADER_SIZE, Header, Snapshot};
use crate::session_info::SessionInfo;
use crate::translate::{Identity, Translator};

/// Estado da ligação ao iRacing (para a app e a verificação do PC).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SourceState {
    /// O iRacing não está aberto (ou não é Windows).
    Closed,
    /// O iRacing está aberto mas não há carro em pista nem dados (menu, a carregar).
    Waiting,
    /// A chegar dados.
    Live,
    /// A memória existe mas não se percebe (outra versão do SDK).
    Unsupported,
}

/// O que saiu de uma leitura.
#[derive(Debug, Default)]
pub struct Poll {
    pub packets: Vec<Packet>,
    /// Ids da pista e do carro (mudam quando muda a sessão).
    pub identity: Identity,
}

/// Lê a memória (no Windows) e traduz. Uma por app.
pub struct IracingSource {
    shm: Option<Mapping>,
    snapshot: Snapshot,
    info: SessionInfo,
    info_update: Option<i32>,
    translator: Translator,
    state: SourceState,
    /// Última amostra nova (o simulador pode ter fechado sem avisar).
    last_fresh: Instant,
}

impl Default for IracingSource {
    fn default() -> Self {
        Self::new()
    }
}

/// Sem amostra nova há este tempo: larga-se a memória e volta-se a procurar o iRacing.
const STALE_LIMIT: Duration = Duration::from_secs(2);

impl IracingSource {
    pub fn new() -> Self {
        Self {
            shm: None,
            snapshot: Snapshot::new(),
            info: SessionInfo::default(),
            info_update: None,
            translator: Translator::new(),
            state: SourceState::Closed,
            last_fresh: Instant::now(),
        }
    }

    pub fn state(&self) -> SourceState {
        self.state
    }

    /// Uma leitura: no Windows, abre a memória se o iRacing estiver aberto e traduz a amostra
    /// nova, se houver. Barato quando o iRacing está fechado (só tenta abrir o evento do SDK).
    /// Fora do Windows não há iRacing: nunca devolve pacotes.
    pub fn poll(&mut self) -> Poll {
        if self.shm.is_none() {
            self.shm = open_memory(HEADER_SIZE);
            if self.shm.is_none() {
                self.state = SourceState::Closed;
                return Poll::default();
            }
            // Memória acabada de abrir (o iRacing pode ter reiniciado): nada do que se leu
            // antes vale (o contador da sessão pode recomeçar no mesmo número).
            self.forget();
        }
        let Some(m) = self.shm.as_ref() else {
            return Poll::default();
        };
        // A memória cresceu (ou só se mapeou o cabeçalho): mapeia o tamanho todo.
        let need = Header::parse(m.bytes())
            .ok()
            .and_then(|h| h.size_needed())
            .filter(|&n| n > m.len());
        if let Some(n) = need {
            self.shm = open_memory(n);
        }
        let result = match self.shm.as_ref() {
            Some(m) => self.snapshot.update(m.bytes()),
            None => Err(Error::NotConnected),
        };
        self.after_update(result)
    }

    pub(crate) fn forget(&mut self) {
        self.snapshot = Snapshot::new();
        self.info = SessionInfo::default();
        self.info_update = None;
        self.translator = Translator::new();
        self.last_fresh = Instant::now();
    }

    /// Processa bytes da memória inteira (testes, e o caminho comum ao Windows).
    pub fn poll_bytes(&mut self, mem: &[u8]) -> Poll {
        let r = self.snapshot.update(mem);
        self.after_update(r)
    }

    fn after_update(&mut self, result: Result<bool, Error>) -> Poll {
        match result {
            Ok(true) => {
                self.last_fresh = Instant::now();
                if self.info_update != self.snapshot.session_info_update {
                    self.info = SessionInfo::parse(&self.snapshot.session_info);
                    self.info_update = self.snapshot.session_info_update;
                }
                let Some(frame) = self.snapshot.frame() else {
                    return Poll::default();
                };
                self.state = SourceState::Live;
                Poll {
                    packets: self.translator.frame(&frame, &self.info),
                    identity: Translator::identity(&self.info),
                }
            }
            Ok(false) | Err(Error::Torn) => {
                self.count_stale();
                Poll::default()
            }
            Err(Error::NotConnected) | Err(Error::Truncated) => {
                self.state = SourceState::Waiting;
                self.count_stale();
                Poll::default()
            }
            Err(Error::Version(_)) | Err(Error::Invalid) => {
                self.state = SourceState::Unsupported;
                self.count_stale();
                Poll::default()
            }
        }
    }

    fn count_stale(&mut self) {
        if self.last_fresh.elapsed() >= STALE_LIMIT {
            if self.state == SourceState::Live {
                self.state = SourceState::Waiting;
            }
            // Larga a memória: se o iRacing fechou, a próxima leitura vê-o fechado.
            self.shm = None;
            self.last_fresh = Instant::now();
        }
    }
}

/// Abre a memória do SDK com `len` bytes, só se o iRacing estiver aberto (o evento do SDK
/// existe): assim nunca se cria a memória com o jogo fechado.
fn open_memory(len: usize) -> Option<Mapping> {
    if !drivingai_shm::event_exists(crate::DATA_VALID_EVENT) {
        return None;
    }
    Mapping::open(crate::MEMMAP_NAME, len)
}
