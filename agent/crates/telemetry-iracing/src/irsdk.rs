//! Formato da memória partilhada do iRacing SDK (`irsdk_defines.h`, versão 2).
//!
//! ```text
//! irsdk_header (112 bytes)
//!   ver, status, tickRate, sessionInfoUpdate, sessionInfoLen, sessionInfoOffset,
//!   numVars, varHeaderOffset, numBuf, bufLen, pad[2], varBuf[4] {tickCount, bufOffset, pad[2]}
//! irsdk_varHeader (144 bytes cada, `numVars` a partir de `varHeaderOffset`)
//!   type, offset, count, countAsTime (1 byte) + 3 de enchimento, name[32], desc[64], unit[32]
//! buffers rotativos (`numBuf`, cada um com `bufLen` bytes): os valores de uma amostra
//! ```
//! Tudo em little-endian, inteiros de 32 bits. Nada aqui confia nos números lidos: cada
//! deslocamento é verificado contra o tamanho da memória antes de se ler.

use std::collections::HashMap;

/// Versão do formato que conhecemos (`IRSDK_VER`).
pub const IRSDK_VER: i32 = 2;
/// Número máximo de buffers rotativos (`IRSDK_MAX_BUFS`).
pub const MAX_BUFS: usize = 4;
/// Tamanho do cabeçalho (bytes).
pub const HEADER_SIZE: usize = 112;
/// Tamanho de cada descrição de variável (bytes).
pub const VAR_HEADER_SIZE: usize = 144;
/// Bit de `status`: o simulador está ligado e a escrever dados.
pub const STATUS_CONNECTED: i32 = 1;
/// Limites de bom senso (protegem contra memória estragada).
pub const MAX_VARS: usize = 4096;
pub const MAX_SESSION_INFO: usize = 4 * 1024 * 1024;
pub const MAX_BUF_LEN: usize = 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Error {
    /// A memória é mais pequena do que o cabeçalho diz.
    Truncated,
    /// Versão do SDK que não conhecemos.
    Version(i32),
    /// Valores do cabeçalho fora do que faz sentido.
    Invalid,
    /// O simulador não está ligado (menu, a carregar, a fechar).
    NotConnected,
    /// O simulador mudou o buffer enquanto se lia: tentar outra vez.
    Torn,
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::Truncated => write!(f, "memória do iRacing incompleta"),
            Error::Version(v) => write!(f, "versão {v} do iRacing SDK não suportada"),
            Error::Invalid => write!(f, "cabeçalho do iRacing SDK inválido"),
            Error::NotConnected => write!(f, "o iRacing não está a enviar dados"),
            Error::Torn => write!(f, "leitura interrompida (o iRacing estava a escrever)"),
        }
    }
}

impl std::error::Error for Error {}

fn i32_at(buf: &[u8], at: usize) -> Result<i32, Error> {
    let end = at.checked_add(4).ok_or(Error::Truncated)?;
    let b = buf.get(at..end).ok_or(Error::Truncated)?;
    Ok(i32::from_le_bytes([b[0], b[1], b[2], b[3]]))
}

fn usize_at(buf: &[u8], at: usize) -> Result<usize, Error> {
    usize::try_from(i32_at(buf, at)?).map_err(|_| Error::Invalid)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct VarBuf {
    pub tick_count: i32,
    pub offset: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Header {
    pub ver: i32,
    pub status: i32,
    pub tick_rate: i32,
    pub session_info_update: i32,
    pub session_info_len: usize,
    pub session_info_offset: usize,
    pub num_vars: usize,
    pub var_header_offset: usize,
    pub num_buf: usize,
    pub buf_len: usize,
    pub bufs: [VarBuf; MAX_BUFS],
}

impl Header {
    /// Lê e valida o cabeçalho. Não exige `buf` com a memória toda: ver [`Header::size_needed`].
    pub fn parse(buf: &[u8]) -> Result<Self, Error> {
        if buf.len() < HEADER_SIZE {
            return Err(Error::Truncated);
        }
        let ver = i32_at(buf, 0)?;
        if ver != IRSDK_VER {
            return Err(Error::Version(ver));
        }
        let mut bufs = [VarBuf::default(); MAX_BUFS];
        for (i, b) in bufs.iter_mut().enumerate() {
            let at = 48 + i * 16;
            b.tick_count = i32_at(buf, at)?;
            b.offset = usize_at(buf, at + 4)?;
        }
        let h = Self {
            ver,
            status: i32_at(buf, 4)?,
            tick_rate: i32_at(buf, 8)?,
            session_info_update: i32_at(buf, 12)?,
            session_info_len: usize_at(buf, 16)?,
            session_info_offset: usize_at(buf, 20)?,
            num_vars: usize_at(buf, 24)?,
            var_header_offset: usize_at(buf, 28)?,
            num_buf: usize_at(buf, 32)?,
            buf_len: usize_at(buf, 36)?,
            bufs,
        };
        if !(1..=MAX_BUFS).contains(&h.num_buf)
            || h.num_vars > MAX_VARS
            || h.buf_len > MAX_BUF_LEN
            || h.session_info_len > MAX_SESSION_INFO
        {
            return Err(Error::Invalid);
        }
        Ok(h)
    }

    pub fn connected(&self) -> bool {
        self.status & STATUS_CONNECTED != 0
    }

    /// Bytes de memória que é preciso ler para ter tudo o que o cabeçalho descreve.
    pub fn size_needed(&self) -> Option<usize> {
        let vars = self
            .var_header_offset
            .checked_add(self.num_vars.checked_mul(VAR_HEADER_SIZE)?)?;
        let info = self
            .session_info_offset
            .checked_add(self.session_info_len)?;
        let mut end = HEADER_SIZE.max(vars).max(info);
        for b in &self.bufs[..self.num_buf] {
            end = end.max(b.offset.checked_add(self.buf_len)?);
        }
        Some(end)
    }

    /// O buffer com a amostra mais recente.
    pub fn latest(&self) -> VarBuf {
        *self.bufs[..self.num_buf]
            .iter()
            .max_by_key(|b| b.tick_count)
            .expect("num_buf >= 1")
    }
}

/// Tipo de uma variável (`irsdk_VarType`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VarType {
    Char,
    Bool,
    Int,
    BitField,
    Float,
    Double,
}

impl VarType {
    fn from_i32(v: i32) -> Option<Self> {
        Some(match v {
            0 => VarType::Char,
            1 => VarType::Bool,
            2 => VarType::Int,
            3 => VarType::BitField,
            4 => VarType::Float,
            5 => VarType::Double,
            _ => return None,
        })
    }

    pub fn size(self) -> usize {
        match self {
            VarType::Char | VarType::Bool => 1,
            VarType::Int | VarType::BitField | VarType::Float => 4,
            VarType::Double => 8,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Var {
    pub kind: VarType,
    /// Deslocamento dentro de cada buffer.
    pub offset: usize,
    pub count: usize,
}

/// As variáveis publicadas, por nome. Lê-se uma vez por ligação (os nomes e deslocamentos
/// não mudam enquanto o simulador está ligado) — nunca se fixam deslocamentos no código.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct VarTable {
    vars: HashMap<String, Var>,
}

impl VarTable {
    pub fn parse(mem: &[u8], h: &Header) -> Result<Self, Error> {
        let mut vars = HashMap::with_capacity(h.num_vars);
        for i in 0..h.num_vars {
            let at = h
                .var_header_offset
                .checked_add(i * VAR_HEADER_SIZE)
                .ok_or(Error::Invalid)?;
            let raw = mem.get(at..at + VAR_HEADER_SIZE).ok_or(Error::Truncated)?;
            let Some(kind) = VarType::from_i32(i32_at(raw, 0)?) else {
                continue;
            };
            let offset = usize_at(raw, 4)?;
            let count = usize_at(raw, 8)?;
            // Uma variável que sai do buffer não se usa (memória estragada).
            let fits = count
                .checked_mul(kind.size())
                .and_then(|n| n.checked_add(offset))
                .is_some_and(|end| end <= h.buf_len);
            if count == 0 || !fits {
                continue;
            }
            let name = c_string(&raw[16..48]);
            if !name.is_empty() {
                vars.insert(
                    name,
                    Var {
                        kind,
                        offset,
                        count,
                    },
                );
            }
        }
        Ok(Self { vars })
    }

    pub fn get(&self, name: &str) -> Option<Var> {
        self.vars.get(name).copied()
    }

    pub fn len(&self) -> usize {
        self.vars.len()
    }

    pub fn is_empty(&self) -> bool {
        self.vars.is_empty()
    }
}

/// Texto C terminado em zero (ISO-8859-1, como o iRacing escreve).
pub fn c_string(b: &[u8]) -> String {
    let end = b.iter().position(|&c| c == 0).unwrap_or(b.len());
    b[..end].iter().map(|&c| char::from(c)).collect()
}

/// Uma amostra (o conteúdo de um buffer), com as variáveis para a ler.
#[derive(Debug, Clone, Copy)]
pub struct Frame<'a> {
    pub tick: i32,
    data: &'a [u8],
    vars: &'a VarTable,
}

impl<'a> Frame<'a> {
    pub fn new(tick: i32, data: &'a [u8], vars: &'a VarTable) -> Self {
        Self { tick, data, vars }
    }

    fn raw(&self, name: &str, kind: &[VarType]) -> Option<(&'a [u8], VarType)> {
        let v = self.vars.get(name)?;
        if !kind.contains(&v.kind) {
            return None;
        }
        let bytes = self.data.get(v.offset..v.offset + v.kind.size())?;
        Some((bytes, v.kind))
    }

    /// Valor numérico (float, double ou inteiro). `None` se não existe ou não é finito.
    pub fn f32(&self, name: &str) -> Option<f32> {
        let (b, k) = self.raw(
            name,
            &[
                VarType::Float,
                VarType::Double,
                VarType::Int,
                VarType::BitField,
            ],
        )?;
        let v = match k {
            VarType::Float => f32::from_le_bytes(b.try_into().ok()?),
            VarType::Double => f64::from_le_bytes(b.try_into().ok()?) as f32,
            _ => i32::from_le_bytes(b.try_into().ok()?) as f32,
        };
        v.is_finite().then_some(v)
    }

    pub fn i32(&self, name: &str) -> Option<i32> {
        let (b, _) = self.raw(name, &[VarType::Int, VarType::BitField])?;
        Some(i32::from_le_bytes(b.try_into().ok()?))
    }

    pub fn u32_bits(&self, name: &str) -> Option<u32> {
        let (b, _) = self.raw(name, &[VarType::BitField, VarType::Int])?;
        Some(u32::from_le_bytes(b.try_into().ok()?))
    }

    /// Elemento `i` de uma variável em lista (ex.: `CarIdxTrackSurface`).
    pub fn i32_at(&self, name: &str, i: usize) -> Option<i32> {
        let v = self.vars.get(name)?;
        if !matches!(v.kind, VarType::Int | VarType::BitField) || i >= v.count {
            return None;
        }
        let at = v.offset + i * 4;
        let b = self.data.get(at..at + 4)?;
        Some(i32::from_le_bytes(b.try_into().ok()?))
    }

    /// Número de elementos de uma variável (0 se não existe).
    pub fn count(&self, name: &str) -> usize {
        self.vars.get(name).map_or(0, |v| v.count)
    }

    pub fn bool(&self, name: &str) -> Option<bool> {
        let (b, _) = self.raw(name, &[VarType::Bool, VarType::Char])?;
        Some(b[0] != 0)
    }
}

/// Cópia consistente da memória: o cabeçalho, as variáveis e a amostra mais recente.
///
/// `read` lê a memória (no Windows, a vista da memória partilhada; nos testes, bytes).
/// Segue a receita do SDK: escolhe o buffer com o `tickCount` mais alto, copia-o e confirma
/// que o `tickCount` não mudou durante a cópia (senão [`Error::Torn`]).
#[derive(Debug, Default)]
pub struct Snapshot {
    pub header: Option<Header>,
    pub vars: VarTable,
    /// (numVars, varHeaderOffset, bufLen) da tabela de variáveis lida: se mudar, lê-se outra
    /// vez. (Numa ligação nova, quem usa cria um `Snapshot` novo.)
    vars_key: Option<(usize, usize, usize)>,
    pub data: Vec<u8>,
    pub tick: i32,
    pub session_info: String,
    pub session_info_update: Option<i32>,
}

impl Snapshot {
    pub fn new() -> Self {
        Self::default()
    }

    /// Atualiza a cópia a partir da memória inteira. Devolve `true` se há uma amostra nova.
    pub fn update(&mut self, mem: &[u8]) -> Result<bool, Error> {
        let h = Header::parse(mem)?;
        if !h.connected() {
            self.header = Some(h);
            return Err(Error::NotConnected);
        }
        let need = h.size_needed().ok_or(Error::Invalid)?;
        if mem.len() < need {
            return Err(Error::Truncated);
        }
        let key = (h.num_vars, h.var_header_offset, h.buf_len);
        if self.vars_key != Some(key) {
            self.vars = VarTable::parse(mem, &h)?;
            self.vars_key = Some(key);
        }
        if self.session_info_update != Some(h.session_info_update) {
            let s = h.session_info_offset;
            let raw = &mem[s..s + h.session_info_len];
            let text = c_string(raw);
            // O texto pode ter mudado durante a leitura: só fica se o contador não mexeu.
            let again = Header::parse(std::hint::black_box(mem))?;
            if again.session_info_update == h.session_info_update {
                self.session_info = text;
                self.session_info_update = Some(h.session_info_update);
            }
        }
        let latest = h.latest();
        let fresh = latest.tick_count != self.tick || self.data.is_empty();
        if fresh {
            let src = &mem[latest.offset..latest.offset + h.buf_len];
            self.data.clear();
            self.data.extend_from_slice(src);
            // O simulador pode ter reescrito o buffer durante a cópia. `black_box` impede o
            // compilador de reaproveitar a primeira leitura do cabeçalho (a memória é escrita
            // por outro processo, coisa que o modelo de memória do Rust não prevê).
            let again = Header::parse(std::hint::black_box(mem))?;
            let same = again
                .bufs
                .iter()
                .any(|b| b.offset == latest.offset && b.tick_count == latest.tick_count);
            if !same {
                self.data.clear();
                return Err(Error::Torn);
            }
            self.tick = latest.tick_count;
        }
        self.header = Some(h);
        Ok(fresh)
    }

    pub fn frame(&self) -> Option<Frame<'_>> {
        (!self.data.is_empty()).then(|| Frame::new(self.tick, &self.data, &self.vars))
    }
}
