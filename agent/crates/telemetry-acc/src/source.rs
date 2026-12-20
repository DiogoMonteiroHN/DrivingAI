//! A fonte ACC para a app: liga-se às três páginas da memória partilhada quando o jogo está
//! aberto e entrega os pacotes traduzidos. Fora do Windows nunca há ACC.

use std::time::{Duration, Instant};

use drivingai_shm::{Mapping, SourceState};
use drivingai_telemetry_f1::Packet;

use crate::layout::{
    GRAPHICS_NAME, GRAPHICS_SIZE, Graphics, PHYSICS_NAME, PHYSICS_SIZE, Physics, STATIC_NAME,
    STATIC_SIZE, STATUS_LIVE, Static, packet_id,
};
use crate::translate::{Identity, Translator};

/// O que saiu de uma leitura.
#[derive(Debug, Default)]
pub struct Poll {
    pub packets: Vec<Packet>,
    pub identity: Identity,
}

struct Pages {
    physics: Mapping,
    graphics: Mapping,
    statics: Mapping,
}

/// Sem amostra nova há este tempo: larga-se a memória e volta-se a procurar o jogo (a
/// memória do ACC só desaparece quando ninguém a tem aberta).
const STALE_LIMIT: Duration = Duration::from_secs(2);

pub struct AccSource {
    pages: Option<Pages>,
    physics: Vec<u8>,
    graphics: Vec<u8>,
    last_graphics_id: Option<i32>,
    translator: Translator,
    state: SourceState,
    last_fresh: Instant,
}

impl Default for AccSource {
    fn default() -> Self {
        Self::new()
    }
}

/// Copia uma página e confirma que o jogo não a reescreveu durante a cópia (o número do
/// pacote, no início, é o mesmo antes e depois). `black_box`: ver `drivingai_shm::Mapping`.
fn copy_page(src: &[u8], dst: &mut Vec<u8>) -> bool {
    let before = packet_id(src);
    dst.clear();
    dst.extend_from_slice(src);
    before.is_some() && packet_id(std::hint::black_box(src)) == before && packet_id(dst) == before
}

impl AccSource {
    pub fn new() -> Self {
        Self {
            pages: None,
            physics: Vec::new(),
            graphics: Vec::new(),
            last_graphics_id: None,
            translator: Translator::new(),
            state: SourceState::Closed,
            last_fresh: Instant::now(),
        }
    }

    pub fn state(&self) -> SourceState {
        self.state
    }

    /// Memória reaberta: lê tudo como novo. O tradutor fica (uma pausa longa larga a
    /// memória; se é outra sessão, o UID dele já muda).
    fn forget(&mut self) {
        self.last_graphics_id = None;
        self.last_fresh = Instant::now();
    }

    /// Uma leitura: no Windows, abre as páginas se o ACC estiver aberto e traduz a amostra
    /// nova, se houver. Fora do Windows não há ACC: nunca devolve pacotes.
    pub fn poll(&mut self) -> Poll {
        if self.pages.is_none() {
            // A página estática primeiro: se não existe, o ACC está fechado.
            let Some(statics) = Mapping::open(STATIC_NAME, STATIC_SIZE) else {
                self.state = SourceState::Closed;
                return Poll::default();
            };
            let (Some(physics), Some(graphics)) = (
                Mapping::open(PHYSICS_NAME, PHYSICS_SIZE),
                Mapping::open(GRAPHICS_NAME, GRAPHICS_SIZE),
            ) else {
                // Páginas mais pequenas do que as do ACC: outro jogo com os mesmos nomes de
                // memória (ex.: o Assetto Corsa original). Para nós, o ACC está fechado.
                self.state = SourceState::Closed;
                return Poll::default();
            };
            self.pages = Some(Pages {
                physics,
                graphics,
                statics,
            });
            self.forget();
        }
        let Some(pages) = self.pages.as_ref() else {
            return Poll::default();
        };
        let mut physics = std::mem::take(&mut self.physics);
        let mut graphics = std::mem::take(&mut self.graphics);
        let whole = copy_page(pages.graphics.bytes(), &mut graphics)
            && copy_page(pages.physics.bytes(), &mut physics);
        let statics = Static::parse(pages.statics.bytes());
        let out = if whole {
            self.pages_read(&physics, &graphics, statics.as_ref())
        } else {
            self.stale();
            Poll::default()
        };
        self.physics = physics;
        self.graphics = graphics;
        out
    }

    /// Processa as três páginas já copiadas (testes, e o caminho comum ao Windows).
    pub fn poll_pages(&mut self, physics: &[u8], graphics: &[u8], statics: &[u8]) -> Poll {
        self.pages_read(physics, graphics, Static::parse(statics).as_ref())
    }

    fn pages_read(&mut self, physics: &[u8], graphics: &[u8], st: Option<&Static>) -> Poll {
        let (Some(p), Some(g), Some(st)) = (Physics::parse(physics), Graphics::parse(graphics), st)
        else {
            self.state = SourceState::Unsupported;
            self.stale();
            return Poll::default();
        };
        if !g.plausible() {
            // Valores fora da documentação: outro jogo ou outra versão da memória.
            self.state = SourceState::Unsupported;
            self.stale();
            return Poll::default();
        }
        if st.sm_version.is_empty() {
            // O jogo abriu a memória mas ainda não escreveu (a arrancar).
            self.state = SourceState::Waiting;
            self.stale();
            return Poll::default();
        }
        if self.last_graphics_id == Some(g.packet_id) {
            self.stale();
            return Poll::default();
        }
        self.last_graphics_id = Some(g.packet_id);
        self.last_fresh = Instant::now();
        self.state = if g.status == STATUS_LIVE {
            SourceState::Live
        } else {
            SourceState::Waiting
        };
        Poll {
            packets: self.translator.frame(&p, &g, st),
            identity: Identity::of(st),
        }
    }

    fn stale(&mut self) {
        if self.last_fresh.elapsed() >= STALE_LIMIT {
            if self.state == SourceState::Live {
                self.state = SourceState::Waiting;
            }
            // Larga as páginas: se o ACC fechou, a próxima leitura vê-o fechado.
            self.pages = None;
            self.last_fresh = Instant::now();
        }
    }
}
