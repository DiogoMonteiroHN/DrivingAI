//! Os extras no pipeline inteiro, com a corrida **sintética** do exemplo `corrida_24`.

#[path = "../examples/corrida_24/simulador.rs"]
mod simulador;

use drivingai_engineer::DriverPrefs;
use drivingai_live::LiveHub;
use simulador::{Corrida, Opcoes};

use super::*;

struct Banco {
    sim: Corrida,
    p: Pipeline,
    voltas: Vec<ClosedLap>,
    desfeitas: Vec<(u32, u8)>,
    quadros: Vec<(u32, Box<Quadro>)>,
    ler: bool,
}

fn curta() -> Opcoes {
    Opcoes {
        pista_m: 2_000,
        voltas: 4,
        ..Opcoes::default()
    }
}

impl Banco {
    fn novo(o: Opcoes) -> Self {
        Self {
            sim: Corrida::nova(o),
            p: Pipeline::new(LiveHub::new(), DriverPrefs::default(), 25),
            voltas: Vec::new(),
            desfeitas: Vec::new(),
            quadros: Vec::new(),
            ler: true,
        }
    }

    fn dar(&mut self, d: &[u8]) {
        // O relógio da app não volta atrás com um flashback.
        let ms = u64::from(self.sim.frame_geral) * 1_000 / 60;
        self.p.on_datagram(d, ms);
        if self.ler {
            self.recolher();
        }
    }

    fn recolher(&mut self) {
        self.desfeitas.extend(self.p.take_undone_laps());
        self.voltas.extend(self.p.take_closed_laps());
        self.quadros.extend(self.p.take_rivals());
    }

    fn passo(&mut self) {
        let mut frame = Vec::new();
        self.sim.passo(&mut frame);
        for d in frame {
            self.dar(&d);
        }
    }

    fn ate(&mut self, volta: u8, d: f64) {
        for _ in 0..200_000 {
            if self.sim.onde(0) >= (volta, d) {
                return;
            }
            self.passo();
        }
        panic!("a simulação não chegou lá");
    }

    fn acabar(&mut self) {
        while !self.sim.acabou() {
            self.passo();
        }
        // Mais 2 s, para a última volta fechar com o tempo oficial.
        for _ in 0..120 {
            self.passo();
        }
        let d = self.sim.evento(b"SEND");
        self.dar(&d);
    }

    fn numeros(&self) -> Vec<u8> {
        self.voltas.iter().map(|v| v.lap.number).collect()
    }
}

#[test]
fn cada_volta_sai_com_os_extras_dela_e_a_sessao_com_o_quadro() {
    let mut b = Banco::novo(curta());
    b.acabar();
    assert_eq!(b.numeros(), [1, 2, 3, 4]);
    for v in &b.voltas {
        let x = v.extras.as_ref().expect("com extras");
        assert_eq!(x.numero, v.lap.number);
        let f = x.ficheiro.as_ref().expect("com ficheiro");
        assert_eq!(f.volta, v.lap.number);
        assert_eq!(f.tempo_ms, Some(v.lap.time_ms));
        assert!(!v.lap.time_estimated);
        assert!(x.carro.json().is_some());
    }
    // Um quadro por volta do piloto, e outro no fim.
    assert!(b.quadros.len() >= 4);
    let q = b.quadros.last().unwrap().1.json().unwrap();
    assert_eq!(q["final"], false);
    // A classificação final chega depois do SEND: vem outro quadro, sem mais voltas do piloto.
    let antes = b.quadros.len();
    let c = b.sim.classificacao();
    b.dar(&c);
    assert_eq!(b.quadros.len(), antes + 1);
    let q = b.quadros.last().unwrap().1.json().unwrap();
    assert_eq!(q["final"], true);
    // E os tempos que ainda faltavam também, sem ser a cada pacote.
    for i in 0..22 {
        let h = b.sim.historia(i);
        b.dar(&h);
    }
    b.p.flush_closed_laps();
    b.recolher();
    assert!(b.quadros.len() <= antes + 3);
    let q = b.quadros.last().unwrap().1.json().unwrap();
    for c in q["carros"].as_array().unwrap() {
        let i = c["carro"].as_u64().unwrap() as usize;
        let feitas = b.sim.tempos(i);
        let t = c["voltas"]["t"].as_array().unwrap();
        assert_eq!(t.len(), feitas.len(), "carro {i}");
        for (a, (ms, _)) in t.iter().zip(&feitas) {
            assert_eq!(a.as_u64(), Some(u64::from(*ms)));
        }
    }
}

#[test]
fn um_erro_nos_extras_nao_toca_nas_voltas_e_passa_na_sessao_seguinte() {
    let mut com = Banco::novo(curta());
    com.acabar();
    let mut sem = Banco::novo(curta());
    sem.ate(2, 900.0);
    sem.p.extras.rebentar = true;
    sem.acabar();
    assert_eq!(sem.numeros(), com.numeros());
    for (a, b) in com.voltas.iter().zip(&sem.voltas) {
        // A volta normal é a mesma, com ou sem extras.
        assert_eq!(a.lap, b.lap);
        assert_eq!(a.consumo, b.consumo);
        assert_eq!(a.setores_ms, b.setores_ms);
        assert_eq!(b.extras.is_some(), b.lap.number == 1);
    }
    let erro = sem.p.take_extras_error().expect("fica dito uma vez");
    assert!(erro.contains("voltas normais continuam"));
    assert!(sem.p.take_extras_error().is_none());
    // Outra sessão: voltam.
    let mut o = curta();
    o.uid = 43;
    sem.sim = Corrida::nova(o);
    sem.voltas.clear();
    sem.ate(3, 900.0);
    assert_eq!(sem.numeros(), [1, 2]);
    assert!(sem.voltas.iter().all(|v| v.extras.is_some()));
}

#[test]
fn uma_volta_desfeita_depois_de_sair_volta_a_sair_com_os_extras_novos() {
    let mut b = Banco::novo(curta());
    b.ate(2, 1_500.0);
    let antes = b.sim.clone();
    b.ate(3, 1_000.0);
    assert_eq!(b.numeros(), [1, 2]);
    b.sim.voltar_a(&antes);
    b.ate(3, 1_000.0);
    assert_eq!(b.desfeitas, [(b.voltas[0].generation, 2)]);
    assert_eq!(b.numeros(), [1, 2, 2]);
    let (velha, nova) = (&b.voltas[1], &b.voltas[2]);
    let f = nova.extras.as_ref().unwrap().ficheiro.as_ref().unwrap();
    assert_eq!(f.tempo_ms, Some(nova.lap.time_ms));
    assert_ne!(velha.extras, nova.extras);
}

#[test]
fn uma_volta_repetida_sem_ser_desfeita_vai_sem_extras() {
    let mut b = Banco::novo(curta());
    // Um flashback para a primeira metade da volta não desfaz a que já saiu.
    b.ate(2, 300.0);
    let antes = b.sim.clone();
    b.ate(3, 1_000.0);
    b.sim.voltar_a(&antes);
    b.ate(4, 1_000.0);
    assert!(b.desfeitas.is_empty());
    assert_eq!(b.numeros(), [1, 2, 2, 3]);
    let com: Vec<bool> = b.voltas.iter().map(|v| v.extras.is_some()).collect();
    assert_eq!(com, [true, true, false, true]);
}

#[test]
fn com_a_app_presa_so_quatro_voltas_guardam_extras() {
    let mut o = curta();
    o.voltas = 7;
    let mut b = Banco::novo(o);
    b.ler = false;
    b.acabar();
    b.recolher();
    assert_eq!(b.numeros(), [1, 2, 3, 4, 5, 6, 7]);
    let com: Vec<bool> = b.voltas.iter().map(|v| v.extras.is_some()).collect();
    assert_eq!(com, [false, false, false, true, true, true, true]);
}

#[test]
fn nos_outros_jogos_so_a_rotacao_e_sem_quadro() {
    let mut b = Banco::novo(curta());
    b.p.set_source(Source {
        game: Game::IRacing,
        track: Some("pista:1".into()),
        car: Some("carro:1".into()),
    });
    b.ate(3, 900.0);
    let x = b.voltas[1].extras.as_ref().unwrap();
    let c = &x.ficheiro.as_ref().unwrap().canais;
    assert!(!c.rpm.is_empty() && c.g_lat.is_empty() && c.motor_c.is_empty());
    assert!(x.ficheiro.as_ref().unwrap().rivais.is_empty());
    assert!(b.quadros.is_empty());
}

#[test]
fn a_memoria_dos_extras_nao_cresce_numa_corrida_inteira() {
    let mut o = curta();
    o.em_pista = 24;
    let mut b = Banco::novo(o);
    b.ate(1, 200.0);
    let inicio = b.p.extras_bytes();
    b.acabar();
    assert_eq!(b.p.extras_bytes(), inicio);
}
