//! A língua da voz para as frases que não são de tempo real (resumo, desafio, plano de
//! corrida). Os textos vêm de `docs/localizacao/textos-motor.md` (Conta B, 20/12/2026).

/// Línguas em que o engenheiro fala (as das bibliotecas de voz gravadas).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Lingua {
    #[default]
    PtPt,
    PtBr,
    EsEs,
    EnGb,
}

impl Lingua {
    /// Pelo código da voz ("pt-PT", "pt-BR", "es-ES", "en-GB"; maiúsculas indiferentes).
    /// Desconhecido: PT-PT (a língua da app quando a escolhida não está instalada).
    pub fn from_code(code: &str) -> Self {
        let c = code.to_ascii_lowercase();
        if c == "pt-br" {
            Self::PtBr
        } else if c == "es" || c.starts_with("es-") {
            Self::EsEs
        } else if c == "en" || c.starts_with("en-") {
            Self::EnGb
        } else {
            Self::PtPt
        }
    }

    pub fn code(self) -> &'static str {
        match self {
            Self::PtPt => "pt-PT",
            Self::PtBr => "pt-BR",
            Self::EsEs => "es-ES",
            Self::EnGb => "en-GB",
        }
    }

    /// Separador decimal dito: vírgula em PT/BR/ES, ponto em EN.
    pub fn decimal(self) -> char {
        match self {
            Self::EnGb => '.',
            _ => ',',
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Lingua;

    #[test]
    fn codes() {
        for l in [Lingua::PtPt, Lingua::PtBr, Lingua::EsEs, Lingua::EnGb] {
            assert_eq!(Lingua::from_code(l.code()), l);
        }
        assert_eq!(Lingua::from_code("PT-br"), Lingua::PtBr);
        assert_eq!(Lingua::from_code("pt"), Lingua::PtPt);
        assert_eq!(Lingua::from_code("fr-FR"), Lingua::PtPt);
        assert_eq!(Lingua::EnGb.decimal(), '.');
        assert_eq!(Lingua::EsEs.decimal(), ',');
    }
}
