//! Anel em memória com os últimos segundos de vídeo, em pedaços já codificados.

use std::collections::VecDeque;

/// Um pedaço de vídeo: um MP4 completo que começa numa imagem-chave.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Segment {
    /// Instante da primeira imagem (ms, relógio do gravador).
    pub start_ms: u64,
    /// Instante a seguir à última imagem (ms).
    pub end_ms: u64,
    pub mp4: Vec<u8>,
}

impl Segment {
    pub fn dur_ms(&self) -> u64 {
        self.end_ms.saturating_sub(self.start_ms)
    }
}

/// Os pedaços mais recentes, até `max_ms` de vídeo e `max_bytes` de memória.
#[derive(Debug)]
pub struct Ring {
    max_ms: u64,
    max_bytes: u64,
    segs: VecDeque<Segment>,
    bytes: u64,
}

impl Ring {
    pub fn new(max_ms: u64, max_bytes: u64) -> Self {
        Self {
            max_ms,
            max_bytes,
            segs: VecDeque::new(),
            bytes: 0,
        }
    }

    /// Junta um pedaço novo e larga os mais antigos que já não são precisos.
    ///
    /// Pedaços vazios ou com o tempo ao contrário são ignorados (devolve `false`), e também
    /// os que acabam antes do fim do anterior. Um pedaço que começa um pouco antes do fim
    /// do anterior (a cadência das imagens não é exata) passa a começar nesse fim.
    pub fn push(&mut self, mut seg: Segment) -> bool {
        if seg.mp4.is_empty() || seg.end_ms <= seg.start_ms {
            return false;
        }
        if let Some(fim) = self.segs.back().map(|last| last.end_ms) {
            if seg.end_ms <= fim {
                return false;
            }
            seg.start_ms = seg.start_ms.max(fim);
        }
        self.bytes += seg.mp4.len() as u64;
        self.segs.push_back(seg);
        // Duração: guarda o suficiente para cobrir `max_ms` (o mais antigo só sai se os
        // outros já chegam).
        while self.segs.len() > 1 {
            let total = self.duration_ms();
            let front = self.segs.front().map_or(0, Segment::dur_ms);
            if total - front >= self.max_ms {
                self.pop_front();
            } else {
                break;
            }
        }
        // Memória: o teto passa à frente da duração (fica sempre pelo menos o último).
        while self.segs.len() > 1 && self.bytes > self.max_bytes {
            self.pop_front();
        }
        true
    }

    fn pop_front(&mut self) {
        if let Some(s) = self.segs.pop_front() {
            self.bytes -= s.mp4.len() as u64;
        }
    }

    /// Soma das durações dos pedaços (ms).
    pub fn duration_ms(&self) -> u64 {
        self.segs.iter().map(Segment::dur_ms).sum()
    }

    /// Memória ocupada pelos pedaços (bytes).
    pub fn bytes(&self) -> u64 {
        self.bytes
    }

    pub fn len(&self) -> usize {
        self.segs.len()
    }

    pub fn is_empty(&self) -> bool {
        self.segs.is_empty()
    }

    /// Fim do pedaço mais recente (ms), se houver.
    pub fn end_ms(&self) -> Option<u64> {
        self.segs.back().map(|s| s.end_ms)
    }

    /// Os pedaços que tocam o intervalo `[de_ms, ate_ms]`, por ordem.
    pub fn window(&self, de_ms: u64, ate_ms: u64) -> Vec<&Segment> {
        self.segs
            .iter()
            .filter(|s| s.end_ms > de_ms && s.start_ms < ate_ms)
            .collect()
    }

    /// Esvazia o anel (ex.: os clips foram desligados, ou a sessão acabou).
    pub fn clear(&mut self) {
        self.segs.clear();
        self.bytes = 0;
    }
}
