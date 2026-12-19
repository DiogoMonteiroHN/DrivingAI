//! Contagem de pacotes por tipo e aviso se o formato do jogo não for o 2026.

use drivingai_telemetry_f1::{PACKET_FORMAT_2026, parse_header};
use std::collections::BTreeMap;

#[derive(Default)]
pub struct Summary {
    pub total: u64,
    pub invalid: u64,
    pub by_id: BTreeMap<u8, u64>,
    pub formats: BTreeMap<u16, u64>,
}

impl Summary {
    pub fn add(&mut self, datagram: &[u8]) {
        self.total += 1;
        match parse_header(datagram) {
            Ok(h) => {
                *self.by_id.entry(h.packet_id).or_default() += 1;
                *self.formats.entry(h.packet_format).or_default() += 1;
            }
            Err(_) => self.invalid += 1,
        }
    }

    pub fn wrong_format(&self) -> bool {
        self.formats.keys().any(|&f| f != PACKET_FORMAT_2026)
    }

    pub fn one_line(&self, bytes: u64) -> String {
        let mut s = format!("{} pacotes, {:.1} MB", self.total, bytes as f64 / 1e6);
        if self.total == 0 {
            s.push_str(" — ainda nada recebido: confirma a telemetria UDP no jogo (127.0.0.1, porta 20777).");
        } else if self.wrong_format() {
            s.push_str(" — ATENÇÃO: formato UDP diferente de 2026; muda nas definições do jogo.");
        }
        s
    }

    pub fn report(&self, duration_us: u64) -> String {
        let mut out = format!(
            "Duração: {:.1} s · pacotes: {} · inválidos: {}\nFormatos: {:?}\nPor tipo (ID: quantidade):",
            duration_us as f64 / 1e6,
            self.total,
            self.invalid,
            self.formats
        );
        for (id, n) in &self.by_id {
            out.push_str(&format!("\n  {id:>2}: {n}"));
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn header(format: u16, id: u8) -> Vec<u8> {
        let mut b = vec![0u8; 29];
        b[0..2].copy_from_slice(&format.to_le_bytes());
        b[6] = id;
        b
    }

    #[test]
    fn counts_and_flags_wrong_format() {
        let mut s = Summary::default();
        s.add(&header(2026, 6));
        s.add(&header(2026, 6));
        s.add(&[1, 2]);
        assert_eq!(s.total, 3);
        assert_eq!(s.invalid, 1);
        assert_eq!(s.by_id[&6], 2);
        assert!(!s.wrong_format());
        s.add(&header(2025, 2));
        assert!(s.wrong_format());
        assert!(s.one_line(100).contains("ATENÇÃO"));
    }
}
