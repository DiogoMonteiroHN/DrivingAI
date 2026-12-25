//! O quadro dos concorrentes (secção 3 do contrato): todos os carros, com tempos, setores,
//! posição, pneus, paragens e penalizações por volta.
//!
//! Ocupa sempre o mesmo ([`MAX_VOLTAS`] voltas por carro) e não tem texto nenhum: de uma pessoa
//! só fica o índice do carro e a equipa.

use drivingai_telemetry_f1::{
    MAX_CARS, PacketFinalClassification, PacketLapData, PacketLapPositions, PacketParticipants,
    PacketSessionHistory,
};
use serde_json::{Map, Value, json};

use crate::formato::MAX_TEMPO_MS;
use crate::gravador::nas_boxes;

pub const MAX_VOLTAS: usize = 100;
/// Tamanho máximo do JSON (o servidor recusa mais do que isto).
pub const MAX_JSON: usize = 262_144;
/// Uma sessão de mais de um dia não existe.
const MAX_META_MS: f64 = 86_400_000.0;
/// "Não se sabe" nos bytes que podem mesmo ser 0.
const SEM: u8 = u8::MAX;
/// Maior id de equipa e de piloto que o servidor aceita.
const MAX_ID: u16 = 999;

/// Uma volta acabada de um carro. Tempos e posição a 0 = não se sabe.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Volta {
    t: u32,
    s: [u32; 3],
    /// Instante da sessão (ms) em que acabou.
    meta: Option<u32>,
    pen: Option<u8>,
    ok: u8,
    pos: u8,
    comp: u8,
    idade: u8,
    boxes: u8,
}

const VAZIA: Volta = Volta {
    t: 0,
    s: [0; 3],
    meta: None,
    pen: None,
    ok: SEM,
    pos: 0,
    comp: 0,
    idade: SEM,
    boxes: SEM,
};

#[derive(Debug, Clone, PartialEq, Eq)]
struct Carro {
    /// O jogo já o deu como carro em pista (`m_resultStatus` de 2 a 7).
    visto: bool,
    /// Id e número do piloto da IA.
    ia: Option<(u16, u8)>,
    /// Já foi conduzido por uma pessoa nesta sessão: fica assim até ao fim dela.
    humano: bool,
    equipa: Option<u16>,
    grelha: Option<u8>,
    pos: Option<u8>,
    estado: Option<u8>,
    paragens: Option<u8>,
    pen_s: Option<u8>,
    avisos: Option<u8>,
    /// Volta em curso.
    atual: Option<u8>,
    /// A volta que já acabou e de que ainda não se sabe quando.
    sem_meta: Option<u8>,
    /// Idade dos pneus na última amostra fora das boxes, e a volta em que se leu.
    idade: Option<(u8, u8)>,
    /// Está na via das boxes ou na garagem.
    nas_boxes: bool,
}

const LUGAR: Carro = Carro {
    visto: false,
    ia: None,
    humano: false,
    equipa: None,
    grelha: None,
    pos: None,
    estado: None,
    paragens: None,
    pen_s: None,
    avisos: None,
    atual: None,
    sem_meta: None,
    idade: None,
    nas_boxes: false,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Quadro {
    corrida: bool,
    final_: bool,
    eu: Option<usize>,
    carros: Vec<Carro>,
    /// [`MAX_VOLTAS`] por carro, seguidas.
    voltas: Vec<Volta>,
}

fn posicao(p: u8) -> Option<u8> {
    (1..=MAX_CARS as u8).contains(&p).then_some(p)
}

fn tempo(ms: u32) -> u32 {
    if ms <= MAX_TEMPO_MS { ms } else { 0 }
}

fn em_pista(estado: u8) -> bool {
    (2..=7).contains(&estado)
}

/// Põe `novo` em `velho` e diz se mudou.
fn mudar<T: PartialEq>(velho: &mut T, novo: T) -> bool {
    let mudou = *velho != novo;
    if mudou {
        *velho = novo;
    }
    mudou
}

impl Quadro {
    /// `corrida`: há grelha de partida (nos treinos e na qualificação não há).
    pub(crate) fn novo(corrida: bool) -> Self {
        Self {
            corrida,
            final_: false,
            eu: None,
            carros: vec![LUGAR; MAX_CARS],
            voltas: vec![VAZIA; MAX_CARS * MAX_VOLTAS],
        }
    }

    pub(crate) fn bytes(&self) -> usize {
        std::mem::size_of_val(self.carros.as_slice())
            + std::mem::size_of_val(self.voltas.as_slice())
    }

    /// Já veio a classificação final.
    pub fn acabou(&self) -> bool {
        self.final_
    }

    pub(crate) fn piloto(&mut self, eu: usize) -> bool {
        mudar(&mut self.eu, Some(eu))
    }

    fn da(&mut self, carro: usize) -> &mut [Volta] {
        &mut self.voltas[carro * MAX_VOLTAS..(carro + 1) * MAX_VOLTAS]
    }

    fn do_carro(&self, carro: usize) -> &[Volta] {
        &self.voltas[carro * MAX_VOLTAS..(carro + 1) * MAX_VOLTAS]
    }

    /// Quem conduz cada carro. Devolve se mudou alguma coisa.
    pub(crate) fn participantes(&mut self, p: &PacketParticipants) -> bool {
        let mut mudou = false;
        for (c, x) in self.carros.iter_mut().zip(&p.cars) {
            // Um lugar vazio não tem equipa nem IA: não é uma pessoa.
            if x.ai.is_none() && (x.team_id.is_some() || c.visto) {
                mudou |= mudar(&mut c.humano, true);
            }
            if let Some(a) = x.ai {
                mudou |= mudar(&mut c.ia, Some((a.driver_id, a.race_number)));
            }
            if let Some(e) = x.team_id.filter(|&e| e <= MAX_ID) {
                mudou |= mudar(&mut c.equipa, Some(e));
            }
        }
        mudou
    }

    /// Idade dos pneus do carro (CarStatus). Nas boxes não conta: se o lugar dele for antes da meta,
    /// os pneus novos não são os da volta que está a acabar.
    pub(crate) fn idade(&mut self, carro: usize, idade: u8) {
        let c = &mut self.carros[carro];
        if c.nas_boxes {
            return;
        }
        c.idade = c.atual.filter(|_| idade <= 200).map(|n| (n, idade));
    }

    /// Um pacote LapData. `relogios`: o da volta de cada carro, se já for mesmo o dela. Devolve se
    /// mudou alguma coisa que se guarde.
    pub(crate) fn passagem(
        &mut self,
        p: &PacketLapData,
        relogios: &[Option<u32>; MAX_CARS],
    ) -> bool {
        let mut mudou = false;
        let agora_ms = f64::from(p.header.session_time) * 1_000.0;
        for (i, l) in p.cars.iter().enumerate() {
            if !em_pista(l.result_status) {
                continue;
            }
            let (corrida, acabou) = (self.corrida, self.final_);
            let c = &mut self.carros[i];
            mudou |= mudar(&mut c.visto, true);
            // Depois da classificação final, é ela que vale.
            if !acabou {
                if corrida && let Some(g) = posicao(l.grid_position) {
                    mudou |= mudar(&mut c.grelha, Some(g));
                }
                if let Some(x) = posicao(l.car_position) {
                    mudou |= mudar(&mut c.pos, Some(x));
                }
                mudou |= mudar(&mut c.estado, Some(l.result_status));
                if l.num_pit_stops <= 99 {
                    mudou |= mudar(&mut c.paragens, Some(l.num_pit_stops));
                }
                mudou |= mudar(&mut c.pen_s, Some(l.penalties_s));
            }
            mudou |= mudar(&mut c.avisos, Some(l.total_warnings));
            c.nas_boxes = nas_boxes(l);
            let antes = c.atual.replace(l.current_lap_num);
            let idade = c.idade;
            // A volta acabou à nossa frente: é o único momento em que se sabe a meta.
            let acabada = antes.filter(|&n| {
                n.checked_add(1) == Some(l.current_lap_num)
                    && (1..=MAX_VOLTAS).contains(&usize::from(n))
            });
            if antes != Some(l.current_lap_num) {
                c.sem_meta = acabada;
            }
            // Só com o relógio da volta nova se sabe quando a outra acabou: pode vir uns pacotes
            // depois do número.
            let meta = relogios[i].and_then(|t| Some((c.sem_meta.take()?, t)));
            if let Some(n) = acabada {
                let v = &mut self.da(i)[usize::from(n) - 1];
                v.meta = None;
                v.pos = posicao(l.car_position).unwrap_or(0);
                v.idade = idade.filter(|&(volta, _)| volta == n).map_or(SEM, |x| x.1);
                v.boxes = if l.num_pit_stops <= 99 {
                    l.num_pit_stops
                } else {
                    SEM
                };
                v.pen = Some(l.penalties_s);
                mudou = true;
            }
            if let Some((n, t)) = meta {
                let ms = agora_ms - f64::from(t);
                let ms = (0.0..=MAX_META_MS)
                    .contains(&ms)
                    .then_some(ms.round() as u32);
                mudou |= mudar(&mut self.da(i)[usize::from(n) - 1].meta, ms);
            }
        }
        mudou
    }

    /// Os tempos e os pneus de um carro (pacote 11). Devolve se mudou alguma coisa.
    pub(crate) fn historia(&mut self, h: &PacketSessionHistory) -> bool {
        let Some(i) = h.car() else { return false };
        let n = usize::from(h.num_laps);
        if n == 0 {
            return false;
        }
        let jogos = &h.stints[..usize::from(h.num_tyre_stints).min(h.stints.len())];
        let mut mudou = false;
        for (k, v) in self.da(i).iter_mut().enumerate() {
            let mut novo = *v;
            novo.t = 0;
            novo.s = [0; 3];
            novo.ok = SEM;
            novo.comp = 0;
            // O pacote conta também com a volta que vai a meio.
            if let Some(l) = h.laps.get(k).filter(|_| k < n)
                && (k + 1 < n || l.time_ms > 0)
            {
                novo.t = tempo(l.time_ms);
                novo.s = [l.sector1_ms, l.sector2_ms, l.sector3_ms].map(tempo);
                if novo.t > 0 {
                    novo.ok = l.valid_flags & 1;
                }
                novo.comp = jogos
                    .iter()
                    .find(|j| usize::from(j.end_lap) > k)
                    .map_or(0, |j| j.visual_compound);
            }
            mudou |= mudar(v, novo);
        }
        mudou
    }

    /// Posições por volta (pacote 15): só enchem o que não se viu acontecer.
    pub(crate) fn posicoes(&mut self, p: &PacketLapPositions) -> bool {
        let mut mudou = false;
        for i in 0..MAX_CARS {
            let acabadas = self.carros[i]
                .atual
                .map_or(0, |n| usize::from(n).saturating_sub(1));
            for (k, v) in self.da(i).iter_mut().enumerate().take(acabadas) {
                // A posição no fim de uma volta é a do início da seguinte.
                if v.pos == 0
                    && let Some(x) = p.at_start_of(k + 2, i).and_then(posicao)
                {
                    v.pos = x;
                    mudou = true;
                }
            }
        }
        mudou
    }

    /// A classificação final (pacote 8): pode vir mais do que uma vez.
    pub(crate) fn classificacao(&mut self, p: &PacketFinalClassification) -> bool {
        let mut mudou = mudar(&mut self.final_, true);
        let corrida = self.corrida;
        for (c, f) in self.carros.iter_mut().zip(&p.cars) {
            if !em_pista(f.result_status) {
                continue;
            }
            mudou |= mudar(&mut c.visto, true);
            if corrida && let Some(g) = posicao(f.grid_position) {
                mudou |= mudar(&mut c.grelha, Some(g));
            }
            if let Some(x) = posicao(f.position) {
                mudou |= mudar(&mut c.pos, Some(x));
            }
            mudou |= mudar(&mut c.estado, Some(f.result_status));
            if f.num_pit_stops <= 99 {
                mudou |= mudar(&mut c.paragens, Some(f.num_pit_stops));
            }
            mudou |= mudar(&mut c.pen_s, Some(f.penalties_s));
        }
        mudou
    }

    /// O jogo voltou ao instante `ms`, que é o do pacote `p`: apaga o que se desfez. O pacote 11
    /// volta a escrever o que ficou.
    pub(crate) fn recuar(&mut self, ms: f64, p: &PacketLapData) {
        self.final_ = false;
        for i in 0..MAX_CARS {
            let atual = em_pista(p.cars[i].result_status).then_some(p.cars[i].current_lap_num);
            for (k, v) in self.da(i).iter_mut().enumerate() {
                let desfeita = v.meta.is_some_and(|m| f64::from(m) > ms);
                if desfeita || atual.is_some_and(|n| k + 1 >= usize::from(n)) {
                    *v = VAZIA;
                }
            }
            let c = &mut self.carros[i];
            c.atual = None;
            c.sem_meta = None;
            c.idade = None;
            c.nas_boxes = false;
        }
    }

    /// Se a volta foi anulada e o tempo oficial dela.
    pub(crate) fn volta(&self, carro: usize, numero: u8) -> (bool, Option<u32>) {
        usize::from(numero)
            .checked_sub(1)
            .and_then(|k| self.do_carro(carro).get(k))
            .map_or((false, None), |v| (v.ok == 0, (v.t > 0).then_some(v.t)))
    }

    /// O carro e a volta válida mais rápida da sessão (empate: a primeira a ser feita).
    pub(crate) fn mais_rapida(&self) -> Option<(usize, u8)> {
        (0..MAX_CARS)
            .filter(|&i| self.carros[i].visto)
            .flat_map(|i| {
                self.do_carro(i)
                    .iter()
                    .enumerate()
                    .map(move |(k, v)| (i, k, v))
            })
            .filter(|(_, _, v)| v.t > 0 && v.ok == 1)
            .min_by_key(|(_, k, v)| (v.t, *k))
            .map(|(i, k, _)| (i, k as u8 + 1))
    }

    /// O corpo de `sessao_concorrentes.dados`. `None` se ainda não se viu nenhum carro.
    pub fn json(&self) -> Option<Value> {
        let carros: Vec<Value> = (0..MAX_CARS)
            .filter(|&i| self.carros[i].visto)
            .map(|i| self.carro_json(i))
            .collect();
        (!carros.is_empty()).then(|| json!({ "v": 1, "final": self.final_, "carros": carros }))
    }

    fn carro_json(&self, i: usize) -> Value {
        let c = &self.carros[i];
        let mut o = Map::new();
        let ia = c.ia.filter(|_| !c.humano);
        o.insert("carro".into(), json!(i));
        o.insert("ia".into(), json!(ia.is_some()));
        if self.eu == Some(i) {
            o.insert("eu".into(), json!(true));
        }
        let mut por = |chave: &str, v: Option<u16>| {
            if let Some(v) = v {
                o.insert(chave.into(), json!(v));
            }
        };
        por("equipa", c.equipa);
        por("piloto", ia.map(|x| x.0).filter(|&p| p <= MAX_ID));
        por("numero", ia.map(|x| u16::from(x.1)).filter(|&n| n > 0));
        por("grelha", c.grelha.map(u16::from));
        por("pos", c.pos.map(u16::from));
        por("estado", c.estado.map(u16::from));
        por("paragens", c.paragens.map(u16::from));
        por("pen_s", c.pen_s.map(u16::from));
        por("avisos", c.avisos.map(u16::from));
        let voltas = self.do_carro(i);
        let n = voltas
            .iter()
            .rposition(|v| *v != VAZIA)
            .map_or(0, |k| k + 1);
        let voltas = &voltas[..n];
        let mut listas = Map::new();
        let mut lista = |chave: &str, valor: &dyn Fn(&Volta) -> Option<u32>| {
            if voltas.iter().any(|v| valor(v).is_some()) {
                let v = voltas
                    .iter()
                    .map(|v| valor(v).map_or(Value::Null, Value::from));
                listas.insert(chave.into(), Value::Array(v.collect()));
            }
        };
        let nao_zero = |v: u32| (v > 0).then_some(v);
        let byte = |v: u8| (v != SEM).then_some(u32::from(v));
        lista("t", &|v| nao_zero(v.t));
        lista("s1", &|v| nao_zero(v.s[0]));
        lista("s2", &|v| nao_zero(v.s[1]));
        lista("s3", &|v| nao_zero(v.s[2]));
        lista("ok", &|v| byte(v.ok));
        lista("meta", &|v| v.meta);
        lista("pos", &|v| nao_zero(u32::from(v.pos)));
        lista("comp", &|v| nao_zero(u32::from(v.comp)));
        lista("idade", &|v| byte(v.idade));
        lista("box", &|v| byte(v.boxes));
        lista("pen", &|v| v.pen.map(u32::from));
        if !listas.is_empty() {
            o.insert("voltas".into(), Value::Object(listas));
        }
        Value::Object(o)
    }
}
