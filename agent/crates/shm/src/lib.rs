//! Memória partilhada publicada pelos simuladores (iRacing SDK, Assetto Corsa Competizione),
//! aberta **só para leitura**.
//!
//! Regra do projeto: isto é a interface oficial que o jogo cria para apps de telemetria.
//! Nunca se abre o processo do jogo nem se lê a memória dele.
//!
//! Só existe no Windows; noutros sistemas [`Mapping::open`] devolve sempre `None` (o resto
//! do agente continua a compilar e a testar com bytes de exemplo).

/// Estado da ligação a um jogo de memória partilhada (para a app e a verificação do PC).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SourceState {
    /// O jogo não está aberto (ou não é Windows).
    Closed,
    /// O jogo está aberto mas não há carro em pista nem dados (menu, a carregar).
    Waiting,
    /// A chegar dados.
    Live,
    /// A memória existe mas não se percebe (outra versão).
    Unsupported,
}

/// Uma vista só de leitura de uma memória partilhada com nome (ex.: `Local\acpmf_physics`).
pub struct Mapping {
    #[cfg(windows)]
    _map: winsafe::guard::CloseHandleGuard<winsafe::HFILEMAP>,
    #[cfg(windows)]
    view: winsafe::guard::UnmapViewOfFileGuard,
    len: usize,
}

impl Mapping {
    /// Abre a memória `name` e mapeia os primeiros `len` bytes. `None` se não existe (o jogo
    /// está fechado), se é mais pequena do que `len`, ou fora do Windows.
    ///
    /// Quem chama deve primeiro confirmar que o jogo está aberto (ex.: o evento do iRacing
    /// SDK, ver [`event_exists`]): o Win32 abre um objeto existente com `CreateFileMapping`,
    /// mas criá-lo-ia se não existisse. Se o criarmos nós, larga-se logo (nunca fica aberto).
    #[cfg(windows)]
    pub fn open(name: &str, len: usize) -> Option<Self> {
        use winsafe::{self as w, co, prelude::*};
        if len == 0 {
            return None;
        }
        let size = u64::try_from(len).ok()?;
        let map = w::HFILE::INVALID
            .CreateFileMapping(None, co::PAGE::READWRITE, None, Some(size), Some(name))
            .ok()?;
        // Risco conhecido e aceite: se o jogo criar a memória exatamente entre esta chamada e
        // o drop abaixo (microssegundos), fica com a nossa. Por isso é criada como o jogo a
        // cria (leitura e escrita, com o tamanho da página do jogo), para lhe servir; a nossa
        // vista é sempre só de leitura. Quem chama reduz a janela confirmando antes que o
        // jogo está aberto, quando pode. O `winsafe` 0.0.29 não tem `OpenFileMapping`, que
        // evitaria isto.
        if w::GetLastError() != co::ERROR::ALREADY_EXISTS {
            // Não existia: criámo-lo nós. O jogo está fechado; larga (o drop fecha-o).
            return None;
        }
        // Se a memória do jogo for mais pequena do que `len`, o Windows recusa a vista.
        let view = map.MapViewOfFile(co::FILE_MAP::READ, 0, Some(len)).ok()?;
        Some(Self {
            _map: map,
            view,
            len,
        })
    }

    #[cfg(not(windows))]
    pub fn open(_name: &str, _len: usize) -> Option<Self> {
        None
    }

    /// Os bytes mapeados (o jogo pode estar a escrevê-los: quem lê copia e confirma).
    ///
    /// Nota: uma referência `&[u8]` sobre memória que outro processo escreve não está prevista
    /// no modelo de memória do Rust (é o mesmo em todas as bibliotecas de telemetria). Nunca
    /// causa pânico; o pior caso é uma amostra com valores de dois instantes, que o leitor do
    /// iRacing tenta detetar relendo o cabeçalho (com `black_box`).
    #[cfg(windows)]
    pub fn bytes(&self) -> &[u8] {
        self.view.as_slice(self.len)
    }

    #[cfg(not(windows))]
    pub fn bytes(&self) -> &[u8] {
        &[]
    }

    pub fn len(&self) -> usize {
        self.len
    }

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }
}

/// `true` se o evento com este nome existe (abri-lo não cria nada). O iRacing cria o
/// `Local\IRSDKDataValidEvent` quando abre: serve para saber se está aberto.
#[cfg(windows)]
pub fn event_exists(name: &str) -> bool {
    use winsafe::{self as w, co, prelude::*};
    w::HEVENT::NULL
        .OpenEvent(co::EVENT_RIGHTS::SYNCHRONIZE, false, name)
        .is_ok()
}

#[cfg(not(windows))]
pub fn event_exists(_name: &str) -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(not(windows))]
    #[test]
    fn nothing_outside_windows() {
        assert!(Mapping::open("Local\\IRSDKMemMapFileName", 112).is_none());
        assert!(!event_exists("Local\\IRSDKDataValidEvent"));
    }

    #[cfg(windows)]
    #[test]
    fn missing_mapping_is_none_and_not_left_created() {
        let name = "Local\\LapsMateTesteNaoExiste";
        assert!(Mapping::open(name, 4096).is_none());
        // Uma segunda tentativa continua a não encontrar nada (a primeira não o deixou criado).
        assert!(Mapping::open(name, 4096).is_none());
        assert!(!event_exists("Local\\LapsMateEventoNaoExiste"));
    }
}
