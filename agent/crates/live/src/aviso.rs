//! O que o ecrã ao vivo avisa por cima do rádio: porque é que o engenheiro ainda não ouve o piloto, e
//! o jogo a enviar num formato que o LapsMate não lê.
//!
//! Vai à parte (evento `aviso`) e só quando muda. Não segue com os instantes do carro porque tem de
//! chegar mesmo sem pacotes do jogo. Só vão o id e os números: as frases estão em `textos.js`
//! (`aviso.*`), na língua do ecrã.

use std::sync::Arc;

use crate::snapshot::text;

/// Porque é que não há quem ouça o piloto.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SemOuvido {
    /// Fim da chave do texto (`aviso.ouvido.*`).
    pub id: &'static str,
    /// Quanto falta descarregar (%).
    pub falta: u64,
    /// Espaço que é preciso ter livre (MB).
    pub mb: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Aviso {
    /// O piloto falou, e ainda não há quem o ouça.
    pub sem_ouvido: Option<SemOuvido>,
    /// O jogo envia neste formato, que o LapsMate não lê.
    pub formato: Option<u16>,
}

impl Aviso {
    fn to_json(self) -> String {
        let mut o = String::from("{");
        if let Some(s) = self.sem_ouvido {
            o.push_str("\"ouvido\":{\"id\":");
            text(&mut o, s.id);
            o.push_str(&format!(",\"falta\":{},\"mb\":{}}}", s.falta, s.mb));
        }
        if let Some(f) = self.formato {
            if self.sem_ouvido.is_some() {
                o.push(',');
            }
            o.push_str(&format!("\"formato\":{f}"));
        }
        o.push('}');
        o
    }
}

/// O aviso publicado: a versão só muda quando ele muda.
#[derive(Debug)]
pub(crate) struct Avisado {
    versao: u64,
    aviso: Aviso,
    json: Arc<str>,
}

impl Default for Avisado {
    fn default() -> Self {
        Self {
            versao: 0,
            aviso: Aviso::default(),
            json: Arc::from("{}"),
        }
    }
}

impl Avisado {
    pub(crate) fn publicar(&mut self, a: Aviso) {
        if a != self.aviso {
            self.versao += 1;
            self.aviso = a;
            self.json = Arc::from(a.to_json());
        }
    }

    /// (versão, JSON) para mandar ao ecrã.
    pub(crate) fn ler(&self) -> (u64, Arc<str>) {
        (self.versao, self.json.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn so_muda_quando_muda() {
        let mut p = Avisado::default();
        assert_eq!((p.ler().0, &*p.ler().1), (0, "{}"));
        p.publicar(Aviso::default());
        assert_eq!(p.ler().0, 0);
        let falta = |falta| Aviso {
            sem_ouvido: Some(SemOuvido {
                id: "descarregar",
                falta,
                mb: 0,
            }),
            formato: None,
        };
        p.publicar(falta(60));
        p.publicar(falta(60));
        let (v, j) = p.ler();
        assert_eq!(v, 1);
        assert_eq!(&*j, r#"{"ouvido":{"id":"descarregar","falta":60,"mb":0}}"#);
        p.publicar(Aviso {
            formato: Some(2025),
            ..falta(59)
        });
        let (v, j) = p.ler();
        assert_eq!(v, 2);
        let j: serde_json::Value = serde_json::from_str(&j).unwrap();
        assert_eq!(
            (&j["ouvido"]["falta"], &j["formato"]),
            (&59.into(), &2025.into())
        );
        p.publicar(Aviso {
            sem_ouvido: None,
            formato: Some(2024),
        });
        assert_eq!(&*p.ler().1, r#"{"formato":2024}"#);
        p.publicar(Aviso::default());
        assert_eq!((p.ler().0, &*p.ler().1), (4, "{}"));
    }
}
