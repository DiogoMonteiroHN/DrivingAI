//! Leitor de bytes little-endian com verificação de limites.
//!
//! Nunca entra em pânico: qualquer leitura fora do buffer devolve [`ParseError::Truncated`].

use crate::ParseError;

pub(crate) struct Reader<'a> {
    buf: &'a [u8],
    pos: usize,
}

impl<'a> Reader<'a> {
    pub(crate) fn new(buf: &'a [u8]) -> Self {
        Self { buf, pos: 0 }
    }

    #[cfg(test)]
    pub(crate) fn position(&self) -> usize {
        self.pos
    }

    fn take<const N: usize>(&mut self) -> Result<[u8; N], ParseError> {
        let end = self.pos.checked_add(N).ok_or(ParseError::Truncated)?;
        let slice = self.buf.get(self.pos..end).ok_or(ParseError::Truncated)?;
        self.pos = end;
        let mut out = [0u8; N];
        out.copy_from_slice(slice);
        Ok(out)
    }

    pub(crate) fn skip(&mut self, n: usize) -> Result<(), ParseError> {
        let end = self.pos.checked_add(n).ok_or(ParseError::Truncated)?;
        if end > self.buf.len() {
            return Err(ParseError::Truncated);
        }
        self.pos = end;
        Ok(())
    }

    pub(crate) fn u8(&mut self) -> Result<u8, ParseError> {
        Ok(self.take::<1>()?[0])
    }
    pub(crate) fn i8(&mut self) -> Result<i8, ParseError> {
        Ok(i8::from_le_bytes(self.take::<1>()?))
    }
    pub(crate) fn u16(&mut self) -> Result<u16, ParseError> {
        Ok(u16::from_le_bytes(self.take::<2>()?))
    }
    pub(crate) fn i16(&mut self) -> Result<i16, ParseError> {
        Ok(i16::from_le_bytes(self.take::<2>()?))
    }
    pub(crate) fn u32(&mut self) -> Result<u32, ParseError> {
        Ok(u32::from_le_bytes(self.take::<4>()?))
    }
    pub(crate) fn u64(&mut self) -> Result<u64, ParseError> {
        Ok(u64::from_le_bytes(self.take::<8>()?))
    }
    pub(crate) fn f32(&mut self) -> Result<f32, ParseError> {
        Ok(f32::from_le_bytes(self.take::<4>()?))
    }
    /// Um tempo em ms partido como o jogo o manda: `u16` com os ms e `u8` com os minutos.
    pub(crate) fn min_ms(&mut self) -> Result<u32, ParseError> {
        let ms = u32::from(self.u16()?);
        let min = u32::from(self.u8()?);
        Ok(min * 60_000 + ms)
    }

    pub(crate) fn bytes4(&mut self) -> Result<[u8; 4], ParseError> {
        self.take::<4>()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_little_endian_and_stops_at_end() {
        let mut r = Reader::new(&[0x34, 0x12, 0xff]);
        assert_eq!(r.u16().unwrap(), 0x1234);
        assert_eq!(r.i8().unwrap(), -1);
        assert_eq!(r.u8(), Err(ParseError::Truncated));
        assert_eq!(r.position(), 3);
    }

    #[test]
    fn skip_past_end_fails_without_moving() {
        let mut r = Reader::new(&[0, 0]);
        assert_eq!(r.skip(3), Err(ParseError::Truncated));
        assert_eq!(r.position(), 0);
        assert!(r.skip(usize::MAX).is_err());
    }
}
