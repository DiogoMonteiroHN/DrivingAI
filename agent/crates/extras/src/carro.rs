//! A linha do carro (secção 4 do contrato): pneus, danos, componentes, combustível e bateria no
//! início e no fim da volta, e os máximos dela.
//!
//! Um valor que não se sabe fica sem a chave (ou `null` na roda dele): nunca 0.

use drivingai_telemetry_f1::{CarDamage, CarStatus};
use serde_json::{Map, Value, json};

/// Tamanho máximo do JSON (o servidor recusa mais do que isto).
pub const MAX_JSON: usize = 4_096;

/// O que o CarStatus diz do carro num instante, já filtrado.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Estado {
    pub composto: Option<u8>,
    pub composto_real: Option<u8>,
    pub idade: Option<u8>,
    pub combustivel_kg: Option<f32>,
    pub ers_mj: Option<f32>,
}

/// O que o CarDamage diz do carro num instante, já filtrado.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Danos {
    /// Desgaste dos pneus (%).
    pub desgaste: [Option<f32>; 4],
    pub bolhas: [Option<u8>; 4],
    pub travoes: [Option<u8>; 4],
    pub asa_fe: Option<u8>,
    pub asa_fd: Option<u8>,
    pub asa_t: Option<u8>,
    pub fundo: Option<u8>,
    pub difusor: Option<u8>,
    pub lateral: Option<u8>,
    pub caixa: Option<u8>,
    pub motor: Option<u8>,
    pub ice: Option<u8>,
    pub mguh: Option<u8>,
    pub mguk: Option<u8>,
    pub es: Option<u8>,
    pub ce: Option<u8>,
    pub tc: Option<u8>,
    /// 1 DRS, 2 ERS, 4 motor rebentado, 8 motor gripado.
    pub avarias: Option<u8>,
}

/// Energia do ERS nesta volta (MJ): gasta, recuperada no MGU-K e no MGU-H.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct EnergiaVolta {
    pub gasto: Option<f32>,
    pub mguk: Option<f32>,
    pub mguh: Option<f32>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Momento {
    pub estado: Estado,
    pub danos: Danos,
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct LinhaCarro {
    /// Esteve na via das boxes nesta volta.
    pub boxes: bool,
    pub ini: Momento,
    pub fim: Momento,
    pub energia: EnergiaVolta,
    pub rpm_max: Option<u16>,
    pub motor_max_c: Option<u8>,
    pub pneu_max_c: [Option<u8>; 4],
    pub travao_max_c: [Option<u16>; 4],
}

fn no_limite(v: f32, min: f32, max: f32) -> Option<f32> {
    (v.is_finite() && (min..=max).contains(&v)).then_some(v)
}

fn pct(v: u8) -> Option<u8> {
    (v <= 100).then_some(v)
}

impl Estado {
    /// `combustivel`: o jogo conta combustível nesta sessão (não é contrarrelógio). `ers`: o
    /// carro tem ERS e já se viu energia nele.
    pub fn ler(s: &CarStatus, combustivel: bool, ers: bool) -> Self {
        Self {
            composto: (s.visual_tyre_compound > 0).then_some(s.visual_tyre_compound),
            composto_real: (s.actual_tyre_compound > 0).then_some(s.actual_tyre_compound),
            idade: (s.tyres_age_laps <= 200).then_some(s.tyres_age_laps),
            combustivel_kg: no_limite(s.fuel_in_tank, 0.0, 500.0)
                .filter(|&kg| combustivel && kg > 0.0),
            ers_mj: no_limite(s.ers_store_energy / 1.0e6, 0.0, 10.0).filter(|_| ers),
        }
    }
}

impl EnergiaVolta {
    pub fn ler(s: &CarStatus) -> Self {
        let mj = |j: f32| no_limite(j / 1.0e6, 0.0, 40.0);
        Self {
            gasto: mj(s.ers_deployed_this_lap),
            mguk: mj(s.ers_harvested_this_lap_mguk),
            mguh: mj(s.ers_harvested_this_lap_mguh),
        }
    }
}

impl Danos {
    /// `desgaste_visto`: já se viu desgaste dos pneus acima de 0 nesta sessão. Sem isso não se
    /// sabe se o jogo os conta, e um dano a 0 podia não querer dizer nada.
    pub fn ler(d: &CarDamage, desgaste_visto: bool) -> Self {
        // Os quatro a 0: ou o jogo não conta o desgaste, ou ainda não o contou.
        let contou = d.tyres_wear.iter().any(|w| w.is_finite() && *w > 0.0);
        let mut r = Self {
            desgaste: d
                .tyres_wear
                .map(|w| no_limite(w, 0.0, 100.0).filter(|_| contou)),
            bolhas: d.tyre_blisters.map(|b| pct(b).filter(|_| contou)),
            ..Self::default()
        };
        if !desgaste_visto {
            return r;
        }
        r.travoes = d.brakes_damage.map(pct);
        r.asa_fe = pct(d.front_left_wing_damage);
        r.asa_fd = pct(d.front_right_wing_damage);
        r.asa_t = pct(d.rear_wing_damage);
        r.fundo = pct(d.floor_damage);
        r.difusor = pct(d.diffuser_damage);
        r.lateral = pct(d.sidepod_damage);
        r.caixa = pct(d.gearbox_damage);
        r.motor = pct(d.engine_damage);
        r.ice = pct(d.engine_ice_wear);
        r.mguh = pct(d.engine_mguh_wear);
        r.mguk = pct(d.engine_mguk_wear);
        r.es = pct(d.engine_es_wear);
        r.ce = pct(d.engine_ce_wear);
        r.tc = pct(d.engine_tc_wear);
        r.avarias = Some(
            u8::from(d.drs_fault)
                | u8::from(d.ers_fault) << 1
                | u8::from(d.engine_blown) << 2
                | u8::from(d.engine_seized) << 3,
        );
        r
    }
}

/// Duas casas decimais, a partir do `f32` (sem as casas a mais da passagem a `f64`).
fn casas2(v: f32) -> f64 {
    (f64::from(v) * 100.0).round() / 100.0
}

fn por(o: &mut Map<String, Value>, chave: &str, v: Option<impl Into<Value>>) {
    if let Some(v) = v {
        o.insert(chave.into(), v.into());
    }
}

/// As quatro rodas; sem nenhuma, sem a chave.
fn por_rodas<T: Copy + Into<Value>>(o: &mut Map<String, Value>, chave: &str, v: [Option<T>; 4]) {
    if v.iter().any(Option::is_some) {
        let rodas = v.iter().map(|r| r.map_or(Value::Null, Into::into));
        o.insert(chave.into(), Value::Array(rodas.collect()));
    }
}

impl Momento {
    fn json(&self) -> Option<Value> {
        let mut o = Map::new();
        let (e, d) = (&self.estado, &self.danos);
        por(&mut o, "comp", e.composto);
        por(&mut o, "comp_real", e.composto_real);
        por(&mut o, "idade", e.idade);
        por(&mut o, "comb_kg", e.combustivel_kg.map(casas2));
        por(&mut o, "ers_mj", e.ers_mj.map(casas2));
        por_rodas(&mut o, "desg", d.desgaste.map(|w| w.map(casas2)));
        por_rodas(&mut o, "trav", d.travoes);
        por_rodas(&mut o, "bolhas", d.bolhas);
        for (chave, v) in [
            ("asa_fe", d.asa_fe),
            ("asa_fd", d.asa_fd),
            ("asa_t", d.asa_t),
            ("fundo", d.fundo),
            ("difusor", d.difusor),
            ("lateral", d.lateral),
            ("caixa", d.caixa),
            ("motor", d.motor),
            ("ice", d.ice),
            ("mguh", d.mguh),
            ("mguk", d.mguk),
            ("es", d.es),
            ("ce", d.ce),
            ("tc", d.tc),
            ("avarias", d.avarias),
        ] {
            por(&mut o, chave, v);
        }
        (!o.is_empty()).then_some(Value::Object(o))
    }
}

impl LinhaCarro {
    /// O corpo de `lap_extras.carro`. `None` se só houvesse `v` e `boxes` (não se envia).
    pub fn json(&self) -> Option<Value> {
        let mut o = Map::new();
        por(&mut o, "ini", self.ini.json());
        por(&mut o, "fim", self.fim.json());
        por(&mut o, "ers_gasto_mj", self.energia.gasto.map(casas2));
        por(&mut o, "ers_mguk_mj", self.energia.mguk.map(casas2));
        por(&mut o, "ers_mguh_mj", self.energia.mguh.map(casas2));
        por(&mut o, "rpm_max", self.rpm_max);
        por(&mut o, "motor_max_c", self.motor_max_c);
        por_rodas(&mut o, "pneu_max_c", self.pneu_max_c);
        por_rodas(&mut o, "travao_max_c", self.travao_max_c);
        if o.is_empty() {
            return None;
        }
        o.insert("v".into(), json!(1));
        o.insert("boxes".into(), json!(self.boxes));
        Some(Value::Object(o))
    }
}
