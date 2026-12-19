//! Formato `.dai` para gravar sessões de telemetria e reproduzi-las nos testes.
//!
//! ```text
//! cabeçalho: "DAIREC" (6) | versão u16 = 1 | início em ms desde 1970 u64
//! registos:  tempo desde o início em µs u64 | tamanho u16 | bytes do datagrama
//! ```
//! Tudo em little-endian. O ficheiro pode acabar a meio de um registo (gravação
//! interrompida): a leitura pára aí sem erro grave e indica que estava truncado.

use std::io::{self, Read, Write};

pub const MAGIC: &[u8; 6] = b"DAIREC";
pub const VERSION: u16 = 1;
/// Maior datagrama aceite. Os pacotes do F1 25 têm no máximo ~1,5 KB.
pub const MAX_DATAGRAM: usize = 4096;
pub const HEADER_LEN: usize = 16;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Record {
    /// Microssegundos desde o início da gravação.
    pub offset_us: u64,
    pub data: Vec<u8>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum RecordingError {
    NotARecording,
    UnsupportedVersion(u16),
    DatagramTooLarge(usize),
    Io(io::ErrorKind),
}

impl std::fmt::Display for RecordingError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NotARecording => write!(f, "o ficheiro não é uma gravação DrivingAI (.dai)"),
            Self::UnsupportedVersion(v) => write!(f, "versão de gravação {v} não suportada"),
            Self::DatagramTooLarge(n) => {
                write!(f, "datagrama com {n} bytes (máximo {MAX_DATAGRAM})")
            }
            Self::Io(k) => write!(f, "erro de leitura/escrita: {k:?}"),
        }
    }
}

impl std::error::Error for RecordingError {}

impl From<io::Error> for RecordingError {
    fn from(e: io::Error) -> Self {
        Self::Io(e.kind())
    }
}

/// Escreve uma gravação.
pub struct Writer<W: Write> {
    out: W,
    count: u64,
    bytes: u64,
}

impl<W: Write> Writer<W> {
    pub fn new(mut out: W, started_unix_ms: u64) -> Result<Self, RecordingError> {
        out.write_all(MAGIC)?;
        out.write_all(&VERSION.to_le_bytes())?;
        out.write_all(&started_unix_ms.to_le_bytes())?;
        Ok(Self {
            out,
            count: 0,
            bytes: HEADER_LEN as u64,
        })
    }

    pub fn write(&mut self, offset_us: u64, datagram: &[u8]) -> Result<(), RecordingError> {
        if datagram.len() > MAX_DATAGRAM {
            return Err(RecordingError::DatagramTooLarge(datagram.len()));
        }
        // MAX_DATAGRAM < u16::MAX, por isso a conversão é segura.
        let len = datagram.len() as u16;
        self.out.write_all(&offset_us.to_le_bytes())?;
        self.out.write_all(&len.to_le_bytes())?;
        self.out.write_all(datagram)?;
        self.count += 1;
        self.bytes += 10 + datagram.len() as u64;
        Ok(())
    }

    pub fn flush(&mut self) -> Result<(), RecordingError> {
        Ok(self.out.flush()?)
    }

    pub fn records(&self) -> u64 {
        self.count
    }

    pub fn bytes_written(&self) -> u64 {
        self.bytes
    }

    pub fn into_inner(self) -> W {
        self.out
    }
}

/// Lê uma gravação registo a registo.
pub struct Reader<R: Read> {
    input: R,
    started_unix_ms: u64,
    truncated: bool,
    done: bool,
}

impl<R: Read> Reader<R> {
    pub fn new(mut input: R) -> Result<Self, RecordingError> {
        let mut head = [0u8; HEADER_LEN];
        input
            .read_exact(&mut head)
            .map_err(|_| RecordingError::NotARecording)?;
        if &head[0..6] != MAGIC {
            return Err(RecordingError::NotARecording);
        }
        let version = u16::from_le_bytes([head[6], head[7]]);
        if version != VERSION {
            return Err(RecordingError::UnsupportedVersion(version));
        }
        let mut ms = [0u8; 8];
        ms.copy_from_slice(&head[8..16]);
        Ok(Self {
            input,
            started_unix_ms: u64::from_le_bytes(ms),
            truncated: false,
            done: false,
        })
    }

    pub fn started_unix_ms(&self) -> u64 {
        self.started_unix_ms
    }

    /// `true` se o ficheiro acabava a meio de um registo.
    pub fn was_truncated(&self) -> bool {
        self.truncated
    }

    /// Lê exatamente `buf.len()` bytes. Devolve `Ok(false)` se o ficheiro acabou antes.
    fn fill(&mut self, buf: &mut [u8]) -> Result<bool, RecordingError> {
        let mut got = 0;
        while got < buf.len() {
            match self.input.read(&mut buf[got..]) {
                Ok(0) => return Ok(false),
                Ok(n) => got += n,
                Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
                Err(e) => return Err(e.into()),
            }
        }
        Ok(true)
    }
}

impl<R: Read> Iterator for Reader<R> {
    type Item = Result<Record, RecordingError>;

    fn next(&mut self) -> Option<Self::Item> {
        if self.done {
            return None;
        }
        let mut head = [0u8; 10];
        // Fim limpo: nenhum byte do próximo registo.
        loop {
            match self.input.read(&mut head[..1]) {
                Ok(0) => {
                    self.done = true;
                    return None;
                }
                Ok(_) => break,
                Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
                Err(e) => {
                    self.done = true;
                    return Some(Err(e.into()));
                }
            }
        }
        let result = (|| {
            if !self.fill(&mut head[1..])? {
                return Ok(None);
            }
            let mut t = [0u8; 8];
            t.copy_from_slice(&head[0..8]);
            let len = usize::from(u16::from_le_bytes([head[8], head[9]]));
            if len > MAX_DATAGRAM {
                return Err(RecordingError::DatagramTooLarge(len));
            }
            let mut data = vec![0u8; len];
            if !self.fill(&mut data)? {
                return Ok(None);
            }
            Ok(Some(Record {
                offset_us: u64::from_le_bytes(t),
                data,
            }))
        })();
        match result {
            Ok(Some(r)) => Some(Ok(r)),
            Ok(None) => {
                self.truncated = true;
                self.done = true;
                None
            }
            Err(e) => {
                self.done = true;
                Some(Err(e))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Vec<u8> {
        let mut w = Writer::new(Vec::new(), 1_700_000_000_000).unwrap();
        w.write(0, &[1, 2, 3]).unwrap();
        w.write(16_667, &[]).unwrap();
        w.write(33_334, &[9; 1448]).unwrap();
        assert_eq!(w.records(), 3);
        assert_eq!(w.bytes_written(), 16 + 13 + 10 + 1458);
        w.into_inner()
    }

    #[test]
    fn round_trip() {
        let bytes = sample();
        let r = Reader::new(bytes.as_slice()).unwrap();
        assert_eq!(r.started_unix_ms(), 1_700_000_000_000);
        let recs: Vec<Record> = r.map(Result::unwrap).collect();
        assert_eq!(recs.len(), 3);
        assert_eq!(recs[0].data, vec![1, 2, 3]);
        assert_eq!(recs[1].offset_us, 16_667);
        assert!(recs[1].data.is_empty());
        assert_eq!(recs[2].data.len(), 1448);
    }

    #[test]
    fn truncated_file_stops_cleanly_at_every_cut() {
        let bytes = sample();
        for cut in HEADER_LEN..bytes.len() {
            let mut r = Reader::new(&bytes[..cut]).unwrap();
            let n = r.by_ref().filter(Result::is_ok).count();
            let complete = [HEADER_LEN, HEADER_LEN + 13, HEADER_LEN + 23, bytes.len()]
                .iter()
                .filter(|&&end| end <= cut)
                .count()
                - 1;
            assert_eq!(n, complete, "corte em {cut}");
            let clean = [HEADER_LEN, HEADER_LEN + 13, HEADER_LEN + 23].contains(&cut);
            assert_eq!(r.was_truncated(), !clean, "corte em {cut}");
        }
    }

    #[test]
    fn rejects_other_files() {
        assert_eq!(
            Reader::new(&b"hello"[..]).err(),
            Some(RecordingError::NotARecording)
        );
        assert_eq!(
            Reader::new(&b"NOTDAI\x01\x00\0\0\0\0\0\0\0\0"[..]).err(),
            Some(RecordingError::NotARecording)
        );
        assert_eq!(
            Reader::new(&b"DAIREC\x02\x00\0\0\0\0\0\0\0\0"[..]).err(),
            Some(RecordingError::UnsupportedVersion(2))
        );
    }

    #[test]
    fn oversized_records_are_rejected() {
        let mut w = Writer::new(Vec::new(), 0).unwrap();
        assert_eq!(
            w.write(0, &[0; 5000]),
            Err(RecordingError::DatagramTooLarge(5000))
        );
        let mut bytes = w.into_inner();
        bytes.extend(0u64.to_le_bytes());
        bytes.extend(60_000u16.to_le_bytes());
        let mut r = Reader::new(bytes.as_slice()).unwrap();
        assert_eq!(
            r.next(),
            Some(Err(RecordingError::DatagramTooLarge(60_000)))
        );
        assert_eq!(r.next(), None);
    }
}
