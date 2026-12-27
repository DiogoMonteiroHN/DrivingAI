//! Regras em sombra: medem e guardam o que o engenheiro diria, sem o dizer. Uma regra só passa a
//! falar com um passo próprio, depois de o sinal estar visto numa gravação do jogo e de se conferir
//! em corridas reais que não diz coisas falsas.

/// Cada regra tem uma constante com isto: fala, ou só mede.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Voice {
    Speaks,
    Shadow,
}

impl Voice {
    pub fn speaks(self) -> bool {
        self == Voice::Speaks
    }
}

/// Uma coisa que o engenheiro diria. Vai para um ficheiro no PC, não para a voz.
#[derive(Debug, Clone, PartialEq)]
pub struct ShadowLine {
    pub lap: u8,
    /// Nome estável da regra.
    pub rule: &'static str,
    pub corner: Option<u8>,
    /// O que se mediu, só números finitos (o ficheiro é JSON, que não tem outros).
    pub values: Vec<(&'static str, f32)>,
    /// A frase, tal como o rádio a diria; vazia se a regra ainda não tem frase.
    pub would_say: String,
}

impl ShadowLine {
    pub fn new(lap: u8, rule: &'static str, would_say: impl Into<String>) -> Self {
        Self {
            lap,
            rule,
            corner: None,
            values: Vec::new(),
            would_say: would_say.into(),
        }
    }

    pub fn at_corner(mut self, corner: u8) -> Self {
        self.corner = Some(corner);
        self
    }

    /// Junta uma medida. O que não é um número finito não se guarda: não foi medido.
    pub fn value(mut self, name: &'static str, v: f32) -> Self {
        if v.is_finite() {
            self.values.push((name, v));
        }
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_only_keeps_what_was_measured() {
        let l = ShadowLine::new(7, "bateria.baixa", "Bateria baixa, recupera energia.")
            .at_corner(4)
            .value("pct", 12.5)
            .value("recuperado", f32::NAN)
            .value("limite", f32::INFINITY)
            .value("gasto", 0.0);
        assert_eq!((l.lap, l.corner), (7, Some(4)));
        assert_eq!(l.values, [("pct", 12.5), ("gasto", 0.0)]);
    }

    #[test]
    fn a_rule_in_shadow_does_not_speak() {
        assert!(Voice::Speaks.speaks() && !Voice::Shadow.speaks());
    }
}
