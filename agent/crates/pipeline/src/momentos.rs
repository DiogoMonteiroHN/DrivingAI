//! As ultrapassagens e a chegada à meta de uma corrida, para os clips (PLANO §4.27). Só com o
//! que o jogo publica no pacote das voltas (posição, boxes, estado e distância de cada carro) e
//! a velocidade de cada um.
//!
//! - **Ultrapassagem:** um carro que ia à frente na classificação fica atrás do piloto, em
//!   pista e perto dele, e [`CONFIRMA_S`] depois o piloto continua à frente. O momento é o da
//!   passagem, não o da confirmação.
//! - **Não conta** com um dos dois nas boxes (ou acabado de sair de lá), com o outro fora de
//!   corrida ou parado (na passagem ou ao confirmar: quem bateu ainda rola uns metros), com Safety
//!   Car, bandeira vermelha ou na volta de formação, nem quando só se acertaram as posições: o
//!   outro está longe, ou continua à frente na pista. Dobrar um carro não muda a posição do piloto.
//! - **Chegada:** o jogo passa o piloto de "em pista" a "terminou".
//! - Um flashback para antes de uma ultrapassagem por confirmar desfá-la.
//!
//! O evento `OVTK` do F1 25 não se usa: também vem com paragens nas boxes e abandonos, e a
//! troca de lugares já se vê nas posições.
//!
//! ⚠️ Por confirmar no jogo: que a posição muda logo na passagem (se demorasse, o momento
//! ficava uns segundos tarde, mas a passagem continuava no "antes" do clip).

use drivingai_telemetry_f1::{CarTelemetry, LapData, MAX_CARS, PacketLapData};

/// Quanto tempo (s, no relógio do jogo) o piloto tem de ficar à frente.
pub const CONFIRMA_S: f32 = 5.0;
/// Mais longe do que isto (m), a troca de lugares não foi uma passagem em pista.
const PERTO_M: f32 = 100.0;
/// A esta distância (m) da meta, dois carros lado a lado podem ir em voltas diferentes.
const META_M: f32 = 300.0;
/// Abaixo disto (km/h) o outro carro está parado: um pião, uma avaria, um abandono.
const PARADO_KMH: u16 = 30;
/// Até tanto tempo (s) depois das boxes, a troca de lugares ainda é da paragem.
const SAIU_DAS_BOXES_S: f32 = 5.0;

/// `m_resultStatus` do jogo: em pista e terminou.
const EM_PISTA: u8 = 2;
const TERMINOU: u8 = 3;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TipoMomento {
    /// O piloto passou outro carro em pista e ficou à frente.
    Ultrapassagem,
    /// O piloto acabou a corrida.
    Chegada,
}

/// Um momento de uma corrida (ver [`crate::Pipeline::take_moments`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MomentoCorrida {
    /// A sessão (a mesma de [`crate::ClosedLap::generation`]).
    pub generation: u32,
    pub tipo: TipoMomento,
    /// Quando aconteceu (ms), no relógio que se deu ao pipeline com cada pacote.
    pub quando_ms: u64,
}

/// O que se sabe da corrida, além do pacote das voltas.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Prova {
    /// É uma corrida ou um sprint.
    pub corrida: bool,
    /// O jogo diz a posição e o estado dos outros carros ([`crate::Game::sees_overtakes`]).
    pub ve_os_outros: bool,
    /// Safety Car (também o virtual) ou volta de formação.
    pub neutra: bool,
    /// Bandeira vermelha: até à nova partida, nada conta.
    pub parada: bool,
    pub pista_m: f32,
}

/// Uma ultrapassagem por confirmar.
#[derive(Debug, Clone, Copy)]
struct Passagem {
    outro: usize,
    quando_ms: u64,
    sessao_s: f32,
}

#[derive(Debug)]
pub(crate) struct Momentos {
    eu: Option<usize>,
    /// Estado do piloto e posições no pacote anterior (`None`: não há com que comparar).
    estado: Option<u8>,
    posicoes: Option<[u8; MAX_CARS]>,
    relogio_s: f32,
    /// Quando (relógio do jogo) se viu cada carro nas boxes pela última vez.
    boxes_s: [f32; MAX_CARS],
    velocidade: [u16; MAX_CARS],
    por_confirmar: Vec<Passagem>,
}

impl Default for Momentos {
    fn default() -> Self {
        Self {
            eu: None,
            estado: None,
            posicoes: None,
            relogio_s: f32::NEG_INFINITY,
            boxes_s: [f32::NEG_INFINITY; MAX_CARS],
            velocidade: [0; MAX_CARS],
            por_confirmar: Vec::new(),
        }
    }
}

impl Momentos {
    pub(crate) fn velocidades(&mut self, carros: &[CarTelemetry; MAX_CARS]) {
        for (v, c) in self.velocidade.iter_mut().zip(carros) {
            *v = c.speed_kmh;
        }
    }

    /// O jogo voltou atrás para `sessao_s`: o que veio depois não aconteceu, e as posições de
    /// antes não se comparam com as de agora.
    pub(crate) fn voltou(&mut self, sessao_s: f32) {
        self.por_confirmar.retain(|p| p.sessao_s <= sessao_s);
        self.posicoes = None;
        self.relogio_s = sessao_s;
        for b in self.boxes_s.iter_mut().filter(|b| **b > sessao_s) {
            *b = f32::NEG_INFINITY;
        }
    }

    /// Um pacote das voltas. Junta a `out` os momentos que ficaram certos com ele, pela ordem
    /// em que aconteceram, e quando (ms).
    pub(crate) fn ler(
        &mut self,
        p: &PacketLapData,
        prova: Prova,
        agora_ms: u64,
        out: &mut Vec<(TipoMomento, u64)>,
    ) {
        let t = p.header.session_time;
        let Some(i) = p.header.player_index().filter(|_| t.is_finite()) else {
            return;
        };
        if self.eu != Some(i) {
            // Outro carro (ou o primeiro pacote): nada de antes serve.
            self.eu = Some(i);
            (self.estado, self.posicoes) = (None, None);
            self.por_confirmar.clear();
        }
        if t < self.relogio_s {
            self.voltou(t);
        }
        self.relogio_s = t;
        let eu = &p.cars[i];
        let estado = self.estado.replace(eu.result_status);
        if !prova.corrida {
            self.posicoes = None;
            self.por_confirmar.clear();
            return;
        }
        for (b, _) in self
            .boxes_s
            .iter_mut()
            .zip(&p.cars)
            .filter(|(_, c)| nas_boxes(c))
        {
            *b = t;
        }
        if prova.parada {
            self.por_confirmar.clear();
        }
        let chegou = estado == Some(EM_PISTA) && eu.result_status == TERMINOU;
        if prova.ve_os_outros {
            let posicoes = p.cars.map(|c| c.car_position);
            if let Some(antes) = self.posicoes.replace(posicoes)
                && !prova.neutra
                && !prova.parada
            {
                for j in (0..MAX_CARS).filter(|&j| j != i) {
                    // Ia à frente do piloto e agora vai atrás.
                    if antes[j] > 0
                        && antes[j] < antes[i]
                        && posicoes[i] > 0
                        && posicoes[i] < posicoes[j]
                        && self.em_pista(eu, i, &p.cars[j], j, prova.pista_m)
                    {
                        self.por_confirmar.retain(|x| x.outro != j);
                        self.por_confirmar.push(Passagem {
                            outro: j,
                            quando_ms: agora_ms,
                            sessao_s: t,
                        });
                    }
                }
            }
            // Vários carros de uma vez são um momento só.
            let mut ultima = None;
            self.por_confirmar.retain(|x| {
                let outro = &p.cars[x.outro];
                if !vale(eu, outro) {
                    return false;
                }
                // Quem cruza a meta à frente já não perde o lugar.
                if !chegou && t - x.sessao_s < CONFIRMA_S {
                    return true;
                }
                // Quem bateu pode ficar parado em pista sem o jogo o dar logo como fora.
                if avanco(eu, outro, prova.pista_m) > 0.0
                    && self.velocidade[x.outro] >= PARADO_KMH
                    && ultima != Some(x.quando_ms)
                {
                    ultima = Some(x.quando_ms);
                    out.push((TipoMomento::Ultrapassagem, x.quando_ms));
                }
                false
            });
        }
        if chegou {
            out.push((TipoMomento::Chegada, agora_ms));
        }
    }

    /// A troca de lugares entre o piloto (`eu`, carro `i`) e o outro (carro `j`) foi uma
    /// passagem em pista?
    fn em_pista(&self, eu: &LapData, i: usize, outro: &LapData, j: usize, pista_m: f32) -> bool {
        let ha_pouco = |c: usize| self.relogio_s - self.boxes_s[c] < SAIU_DAS_BOXES_S;
        [eu, outro].iter().all(|c| c.result_status == EM_PISTA)
            && !ha_pouco(i)
            && !ha_pouco(j)
            && self.velocidade[j] >= PARADO_KMH
            && avanco(eu, outro, pista_m).abs() <= PERTO_M
            && mesma_volta(eu, outro, pista_m)
    }
}

/// Nas boxes ou na garagem.
fn nas_boxes(c: &LapData) -> bool {
    c.pit_status != 0 || c.driver_status == 0
}

/// A ultrapassagem ainda conta: o piloto continua à frente na classificação e nenhum dos dois
/// foi às boxes ou saiu da corrida.
fn vale(eu: &LapData, outro: &LapData) -> bool {
    eu.car_position > 0
        && eu.car_position < outro.car_position
        && [eu, outro]
            .iter()
            .all(|c| matches!(c.result_status, EM_PISTA | TERMINOU) && !nas_boxes(c))
}

/// Quanto o piloto vai à frente do outro na pista (m; negativo: vai atrás), pelo caminho mais
/// curto. Sem o tamanho da pista não se sabe (`NAN`: nenhuma comparação dá certo).
fn avanco(eu: &LapData, outro: &LapData, pista_m: f32) -> f32 {
    if pista_m <= 0.0 {
        return f32::NAN;
    }
    let d = (eu.lap_distance_m - outro.lap_distance_m).rem_euclid(pista_m);
    if d > pista_m / 2.0 { d - pista_m } else { d }
}

/// Nenhum dos dois leva uma volta de avanço. Junto à meta, um já pode ir na volta seguinte.
fn mesma_volta(eu: &LapData, outro: &LapData, pista_m: f32) -> bool {
    let na_meta = |c: &LapData| avanco(c, &LapData::default(), pista_m).abs() <= META_M;
    match eu.current_lap_num.abs_diff(outro.current_lap_num) {
        0 => true,
        1 => na_meta(eu) && na_meta(outro),
        _ => false,
    }
}

#[cfg(test)]
mod tests;
