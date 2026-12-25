//! Condições da pista nos outros jogos (iRacing, ACC, LMU), para o painel do ecrã ao vivo.
//!
//! **Não é um pacote da EA** e o F1 25 nunca o manda: é o que os tradutores dos outros jogos
//! leem da telemetria oficial de cada um e que não tem lugar nos pacotes do F1 (o vento), ou
//! que lá se mistura (o `weather` traduzido junta a chuva e a água na pista, porque serve ao
//! engenheiro para saber a aderência). O que o jogo não diz é `None`.

/// Estado do piso.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Piso {
    Seco,
    Humido,
    Molhado,
    MuitoMolhado,
}

impl Piso {
    /// Id estável, para a página pôr o nome na língua do piloto.
    pub fn id(self) -> &'static str {
        match self {
            Piso::Seco => "seca",
            Piso::Humido => "humida",
            Piso::Molhado => "molhada",
            Piso::MuitoMolhado => "muitoMolhada",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Ambiente {
    /// O mesmo `m_sessionUID` dos outros pacotes traduzidos.
    pub session_uid: u64,
    pub piso: Option<Piso>,
    /// Está a chover agora.
    pub chuva: Option<bool>,
    /// Temperatura da pista e do ar (°C).
    pub pista_c: Option<f32>,
    pub ar_c: Option<f32>,
    /// Velocidade do vento (m/s). A direção não vai: nenhum dos jogos documenta se é de onde
    /// vem ou para onde sopra.
    pub vento_ms: Option<f32>,
}
