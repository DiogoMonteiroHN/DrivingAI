//! O que os testes do gravador partilham: a corrida sintética, um "pipeline" pequeno e as regras
//! dos dois JSON do contrato (secções 3 e 4), escritas à parte do código que os faz.

#![allow(dead_code)]

#[path = "../../../pipeline/examples/corrida_24/simulador.rs"]
pub mod simulador;

use drivingai_extras::{ExtrasVolta, Gravador, Quadro};
use drivingai_session::F1SessionTracker;
use drivingai_telemetry_f1::{MAX_CARS, Packet, parse};
use serde_json::Value;
use simulador::{Corrida, Opcoes};

/// Bytes de um carro no LapData, no CarTelemetry e no CarStatus, a seguir aos 29 do cabeçalho.
pub const LAP_DATA_CARRO: usize = 57;
pub const TELEMETRIA_CARRO: usize = 59;
pub const ESTADO_CARRO: usize = 59;

/// Corre a simulação pelo mesmo caminho da app: o `F1SessionTracker` diz quando a volta fecha e
/// quando houve um flashback, e a volta sai 800 m depois da meta.
pub struct Banco {
    pub sim: Corrida,
    pub g: Gravador,
    pub tracker: F1SessionTracker,
    a_espera: Option<(u8, Option<u32>)>,
    pub saidas: Vec<(u8, Option<ExtrasVolta>)>,
    /// O maior valor de `bytes()` que se viu.
    pub memoria: usize,
    pub f1: bool,
}

impl Banco {
    /// Com os dados dos outros carros ligados (na app só se o servidor o disser).
    pub fn novo(o: Opcoes) -> Self {
        let mut b = Self::sem_concorrentes(o);
        b.g.com_concorrentes(true);
        b
    }

    pub fn sem_concorrentes(o: Opcoes) -> Self {
        Self {
            sim: Corrida::nova(o),
            g: Gravador::novo(),
            tracker: F1SessionTracker::new(),
            a_espera: None,
            saidas: Vec::new(),
            memoria: 0,
            f1: true,
        }
    }

    pub fn dar(&mut self, datagrama: &[u8]) {
        if let Ok(p) = parse(datagrama) {
            self.pacote(&p);
        }
    }

    pub fn pacote(&mut self, p: &Packet) {
        let geracao = self.tracker.session_generation();
        let fechada = self.tracker.push(p).map(|l| {
            let t = (l.time_ms > 0 && !l.time_estimated).then_some(l.time_ms);
            (l.number, t)
        });
        if self.tracker.session_generation() != geracao {
            self.sair();
            self.g.limpar();
        }
        let fb = self.tracker.take_flashback();
        if let Some(f) = &fb
            && self.a_espera.is_some_and(|(n, _)| n >= f.lap)
        {
            self.a_espera = None;
        }
        self.g.ler(self.f1, p, fb.map(|f| (f.lap, f.distance_m)));
        if let Some(l) = fechada {
            self.sair();
            self.a_espera = Some(l);
        }
        if self.a_espera.is_some()
            && self
                .tracker
                .current_samples()
                .last()
                .is_some_and(|s| s.distance_m >= 800.0)
        {
            self.sair();
        }
        self.memoria = self.memoria.max(self.g.bytes());
    }

    /// A volta que está à espera sai para a app.
    pub fn sair(&mut self) {
        if let Some((n, t)) = self.a_espera.take() {
            let x = self.g.volta(n, t);
            self.saidas.push((n, x));
        }
    }

    /// Um instante do jogo. `mexer` pode mudar um datagrama, ou deitá-lo fora (`false`).
    pub fn passo(&mut self, mexer: &mut dyn FnMut(&mut Vec<u8>) -> bool) {
        let mut frame = Vec::new();
        self.sim.passo(&mut frame);
        for mut d in frame {
            if mexer(&mut d) {
                self.dar(&d);
            }
        }
    }

    pub fn ate(
        &mut self,
        mexer: &mut dyn FnMut(&mut Vec<u8>) -> bool,
        mut chegou: impl FnMut(&Corrida) -> bool,
    ) {
        for _ in 0..200_000 {
            if chegou(&self.sim) {
                return;
            }
            self.passo(mexer);
        }
        panic!("a simulação não chegou lá");
    }

    /// Até o jogador estar a `d` metros da volta `n` (ou depois).
    pub fn ate_volta(&mut self, n: u8, d: f64) {
        self.ate(&mut |_| true, |s| s.onde(s.o.jogador) >= (n, d));
    }

    pub fn extras(&self, n: u8) -> &ExtrasVolta {
        self.saidas
            .iter()
            .rev()
            .find(|(m, _)| *m == n)
            .unwrap_or_else(|| panic!("a volta {n} não saiu"))
            .1
            .as_ref()
            .unwrap_or_else(|| panic!("a volta {n} saiu sem extras"))
    }

    pub fn quadro(&mut self) -> Value {
        let q: Box<Quadro> = self.g.quadro().expect("o quadro mudou");
        let v = q.json().expect("há carros");
        conferir_quadro(&v);
        v
    }
}

/// O id do pacote de um datagrama.
pub fn id(d: &[u8]) -> u8 {
    d[6]
}

fn inteiro(v: &Value, min: i64, max: i64) -> bool {
    v.as_i64().is_some_and(|n| (min..=max).contains(&n))
}

/// A secção 3 do contrato: lista fechada de chaves, tipos, limites e tamanhos.
pub fn conferir_quadro(v: &Value) {
    let o = v.as_object().expect("objeto");
    assert_eq!(o.len(), 3, "{:?}", o.keys());
    assert_eq!(o["v"], 1);
    assert!(o["final"].is_boolean());
    let carros = o["carros"].as_array().expect("lista");
    assert!((1..=MAX_CARS).contains(&carros.len()));
    let (mut vistos, mut eus) = (Vec::new(), 0);
    for c in carros {
        let c = c.as_object().expect("objeto");
        assert!(inteiro(&c["carro"], 0, 23));
        assert!(!vistos.contains(&&c["carro"]), "carro repetido");
        vistos.push(&c["carro"]);
        let ia = c["ia"].as_bool().expect("ia");
        for (chave, x) in c {
            let certo = match chave.as_str() {
                "carro" | "ia" => true,
                "eu" => {
                    eus += 1;
                    x == true
                }
                "equipa" => inteiro(x, 0, 999),
                "piloto" => ia && inteiro(x, 0, 999),
                "numero" => ia && inteiro(x, 1, 255),
                "grelha" | "pos" => inteiro(x, 1, 24),
                "estado" => inteiro(x, 2, 7),
                "paragens" => inteiro(x, 0, 99),
                "pen_s" | "avisos" => inteiro(x, 0, 255),
                "voltas" => {
                    conferir_voltas(x);
                    true
                }
                _ => false,
            };
            assert!(certo, "{chave}: {x}");
        }
    }
    assert!(eus <= 1);
    let texto = v.to_string();
    assert!(texto.len() <= drivingai_extras::MAX_JSON_QUADRO);
    assert!(!texto.contains("NOME"), "nunca o nome de ninguém");
}

fn conferir_voltas(v: &Value) {
    let o = v.as_object().expect("objeto");
    assert!(!o.is_empty());
    let tamanho = o.values().next().unwrap().as_array().unwrap().len();
    for (chave, l) in o {
        let (min, max) = match chave.as_str() {
            "t" | "s1" | "s2" | "s3" => (1, 3_600_000),
            "ok" => (0, 1),
            "meta" => (0, 86_400_000),
            "pos" => (1, 24),
            "comp" => (1, 255),
            "idade" => (0, 200),
            "box" => (0, 99),
            "pen" => (0, 255),
            _ => panic!("lista desconhecida: {chave}"),
        };
        let l = l.as_array().expect("lista");
        assert!((1..=100).contains(&l.len()));
        assert_eq!(l.len(), tamanho, "todas do mesmo tamanho");
        assert!(l.iter().any(|x| !x.is_null()), "{chave} só com null");
        assert!(
            l.iter().all(|x| x.is_null() || inteiro(x, min, max)),
            "{chave}: {l:?}"
        );
    }
}

/// A secção 4 do contrato.
pub fn conferir_carro(v: &Value) {
    fn decimal(v: &Value, max: f64) -> bool {
        v.as_f64().is_some_and(|x| {
            (0.0..=max).contains(&x) && ((x * 100.0).round() / 100.0 - x).abs() < 1e-9
        })
    }
    fn rodas(v: &Value, certo: impl Fn(&Value) -> bool) -> bool {
        v.as_array().is_some_and(|l| {
            l.len() == 4
                && l.iter().any(|x| !x.is_null())
                && l.iter().all(|x| x.is_null() || certo(x))
        })
    }
    let o = v.as_object().expect("objeto");
    assert_eq!(o["v"], 1);
    assert!(o["boxes"].is_boolean());
    assert!(o.len() > 2, "só com v e boxes não se envia");
    for (chave, x) in o {
        let certo = match chave.as_str() {
            "v" | "boxes" => true,
            "ini" | "fim" => {
                let m = x.as_object().expect("objeto");
                assert!(!m.is_empty());
                m.iter().all(|(k, x)| match k.as_str() {
                    "comp" | "comp_real" => inteiro(x, 1, 255),
                    "idade" => inteiro(x, 0, 200),
                    "comb_kg" => decimal(x, 500.0),
                    "ers_mj" => decimal(x, 10.0),
                    "desg" => rodas(x, |r| decimal(r, 100.0)),
                    "trav" | "bolhas" => rodas(x, |r| inteiro(r, 0, 100)),
                    "asa_fe" | "asa_fd" | "asa_t" | "fundo" | "difusor" | "lateral" | "caixa"
                    | "motor" | "ice" | "mguh" | "mguk" | "es" | "ce" | "tc" => inteiro(x, 0, 100),
                    "avarias" => inteiro(x, 0, 15),
                    _ => panic!("chave desconhecida: {k}"),
                })
            }
            "ers_gasto_mj" | "ers_mguk_mj" | "ers_mguh_mj" => decimal(x, 40.0),
            "rpm_max" => inteiro(x, 1, 25_000),
            "motor_max_c" => inteiro(x, 1, 250),
            "pneu_max_c" => rodas(x, |r| inteiro(r, 1, 200)),
            "travao_max_c" => rodas(x, |r| inteiro(r, 1, 2_000)),
            _ => false,
        };
        assert!(certo, "{chave}: {x}");
    }
    assert!(v.to_string().len() <= drivingai_extras::MAX_JSON_CARRO);
}
