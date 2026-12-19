//! Leitura da telemetria UDP dos jogos EA SPORTS F1.
//!
//! O parser dos pacotes do F1 25 entra no passo 2 (ver `docs/COMO-TRABALHAMOS.md`).

/// Porta UDP por defeito onde o jogo envia a telemetria.
pub const DEFAULT_UDP_PORT: u16 = 20777;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_port_matches_game_default() {
        assert_eq!(DEFAULT_UDP_PORT, 20777);
    }
}
