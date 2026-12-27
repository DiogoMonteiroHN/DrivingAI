//! Os extras no pipeline inteiro, com a corrida **sintética** do exemplo `corrida_24`.

#[path = "../examples/corrida_24/simulador.rs"]
pub(crate) mod simulador;

use drivingai_engineer::DriverPrefs;
use drivingai_extras::formato::{Canais, Ficheiro, Valor};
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
    /// Pode mudar um datagrama antes de a app o ver, ou deitá-lo fora (`false`).
    mexer: Mexer,
}

type Mexer = Box<dyn FnMut(&Corrida, &mut Vec<u8>) -> bool>;

/// Cabeçalho, e bytes de um carro no LapData.
const CABECALHO: usize = 29;
const LAP_DATA: usize = 57;
/// Num carro do LapData: a última volta, o relógio, a distância e o número da volta.
const ULTIMA: usize = 0;
const RELOGIO: usize = 4;
const DISTANCIA: usize = 20;
const NUMERO: usize = 33;
/// A temperatura do motor do piloto (carro 0) no CarTelemetry.
const MOTOR: usize = CABECALHO + 38;
/// Na simulação o motor nunca passa dos 115 °C: este é o sinal do que não pode ficar gravado.
const A_FERVER: u8 = 200;

fn id(d: &[u8]) -> u8 {
    d[6]
}

fn por(d: &mut [u8], carro: usize, campo: usize, valor: &[u8]) {
    let o = CABECALHO + carro * LAP_DATA + campo;
    d[o..o + valor.len()].copy_from_slice(valor);
}

fn curta() -> Opcoes {
    Opcoes {
        pista_m: 2_000,
        voltas: 4,
        ..Opcoes::default()
    }
}

impl Banco {
    /// Com os dados dos outros carros ligados (na app só se o servidor o disser).
    fn novo(o: Opcoes) -> Self {
        let mut b = Self::por_omissao(o);
        b.p.set_rivals(true);
        b
    }

    fn por_omissao(o: Opcoes) -> Self {
        Self {
            sim: Corrida::nova(o),
            p: Pipeline::new(LiveHub::new(), DriverPrefs::default(), 25),
            voltas: Vec::new(),
            desfeitas: Vec::new(),
            quadros: Vec::new(),
            ler: true,
            mexer: Box::new(|_, _| true),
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
        for mut d in frame {
            if (self.mexer)(&self.sim, &mut d) {
                self.dar(&d);
            }
        }
    }

    /// Os canais e os rivais da saída `k`, com o tempo do ficheiro.
    fn ficheiro(&self, k: usize) -> &Ficheiro {
        let x = self.voltas[k].extras.as_ref().expect("com extras");
        let f = x.ficheiro.as_ref().expect("com ficheiro");
        assert_eq!((x.numero, f.volta), (self.voltas[k].lap.number, f.volta));
        f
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

/// Numa corrida de uma volta, a classificação final chega antes de essa volta sair. A app só tem onde
/// guardar o quadro depois da primeira volta da sessão: um que saísse antes perdia-se.
#[test]
fn o_quadro_nunca_sai_antes_da_primeira_volta_da_sessao() {
    let mut b = Banco::novo(Opcoes {
        voltas: 1,
        ..curta()
    });
    while !b.sim.acabou() {
        b.passo();
    }
    for i in 0..22 {
        let h = b.sim.historia(i);
        b.dar(&h);
    }
    let c = b.sim.classificacao();
    b.dar(&c);
    assert!(b.voltas.is_empty() && b.quadros.is_empty());
    b.p.flush_closed_laps();
    b.recolher();
    assert_eq!(b.numeros(), [1]);
    assert_eq!(b.quadros.len(), 1);
    let q = b.quadros[0].1.json().unwrap();
    assert_eq!(q["final"], true);
    let eu = &q["carros"][0]["voltas"]["t"];
    assert_eq!(eu[0].as_u64(), Some(u64::from(b.sim.tempos(0)[0].0)));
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
    // Com outro tempo: igual ao da desfeita, a app não o aceitava como o oficial da nova.
    b.sim.o.ritmo[0] = 0.95;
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

// As maneiras de uma volta fechar (0.2.2) e os extras dela: nunca perdidos, nem a dobrar, nem
// presos à volta errada, nem com o que é da volta seguinte ou de uma desfeita.

/// A coluna não tem pontos por saber.
#[track_caller]
fn inteira<T: Valor>(coluna: &[T], quem: &str) {
    let faltam = coluna.iter().filter(|v| v.ausente()).count();
    assert!(!coluna.is_empty() && faltam == 0, "{quem}: faltam {faltam}");
}

/// Os canais e os rivais estão inteiros, e nada do motor foi apanhado a ferver.
#[track_caller]
fn so_dela(f: &Ficheiro) {
    inteira(&f.canais.rpm, "rpm");
    inteira(&f.canais.motor_c, "motor");
    assert!(f.canais.motor_c.iter().all(|&t| t < 150), "volta errada");
    for r in &f.rivais {
        inteira(&r.t, "tempo do rival");
        assert!(r.t.windows(2).all(|w| w[0] <= w[1]));
    }
}

/// Uma corrida em que o jogo não diz o tempo da volta 2 (nem na "última volta" nem no histórico)
/// e, na volta 3, o motor ferve.
fn sem_o_tempo_da_volta_2() -> Banco {
    let mut b = Banco::novo(curta());
    b.mexer = Box::new(|sim, d| {
        if sim.onde(0).0 != 3 {
            return true;
        }
        match id(d) {
            2 => por(d, 0, ULTIMA, &sim.tempos(0)[0].0.to_le_bytes()),
            6 => d[MOTOR] = A_FERVER,
            11 => return d[CABECALHO] != 0,
            _ => {}
        }
        true
    });
    b
}

/// O histórico do piloto, duas vezes (o jogo repete-o), e mais uns pacotes.
fn historico(b: &mut Banco) {
    for _ in 0..3 {
        let h = b.sim.historia(0);
        b.dar(&h);
    }
}

#[test]
fn uma_volta_que_saiu_sem_tempo_sai_outra_vez_com_os_mesmos_extras_e_o_tempo_dela() {
    let mut b = sem_o_tempo_da_volta_2();
    b.ate(3, 900.0);
    assert_eq!(b.numeros(), [1, 2]);
    assert!(b.voltas[1].lap.time_estimated);
    let antes = b.ficheiro(1).clone();
    assert_eq!(
        antes.tempo_ms, None,
        "uma estimativa nunca vai como oficial"
    );
    so_dela(&antes);
    assert!(!antes.rivais.is_empty());

    historico(&mut b);
    b.ate(3, 1_500.0);
    historico(&mut b);
    assert_eq!(b.desfeitas, [(b.voltas[1].generation, 2)], "uma só vez");
    assert_eq!(b.numeros(), [1, 2, 2]);
    let oficial = b.sim.tempos(0)[1].0;
    assert_eq!(b.voltas[2].lap.time_ms, oficial);
    let depois = b.ficheiro(2).clone();
    assert_eq!(depois.tempo_ms, Some(oficial));
    // O resto é igual: nem se perdeu, nem tem rivais ou canais de mais tarde.
    let mesmos = Ficheiro {
        tempo_ms: None,
        ..depois
    };
    assert!(mesmos == antes, "os canais e os rivais são os mesmos");
    let carro = |k: usize| &b.voltas[k].extras.as_ref().unwrap().carro;
    assert_eq!(carro(1), carro(2));
    // E a volta 3 leva os dela.
    b.ate(4, 900.0);
    assert_eq!(b.numeros(), [1, 2, 2, 3]);
    let f = b.ficheiro(3);
    assert_eq!(f.tempo_ms, Some(b.voltas[3].lap.time_ms));
    assert!(f.canais.motor_c.contains(&A_FERVER));
}

#[test]
fn uma_volta_que_recebe_o_tempo_ainda_a_espera_sai_uma_vez_com_ele() {
    let mut b = sem_o_tempo_da_volta_2();
    b.ate(3, 500.0);
    assert_eq!(
        b.numeros(),
        [1],
        "a 2 já fechou, com uma estimativa, mas não saiu"
    );
    historico(&mut b);
    b.ate(3, 900.0);
    assert_eq!(b.numeros(), [1, 2]);
    assert!(b.desfeitas.is_empty());
    let f = b.ficheiro(1);
    assert_eq!(f.tempo_ms, Some(b.sim.tempos(0)[1].0));
    so_dela(f);
}

#[test]
fn uma_volta_sem_tempo_desfeita_por_um_flashback_leva_os_extras_de_quando_se_refez() {
    // O flashback apanha a volta 2 já fechada: ainda à espera (aos 500 m) ou já entregue.
    for (metros, desfeitas) in [(500.0, 0), (900.0, 1)] {
        let mut b = sem_o_tempo_da_volta_2();
        b.ate(2, 1_500.0);
        let antes = b.sim.clone();
        // O que se vai desfazer: a ferver desde aqui.
        let mut normal = std::mem::replace(
            &mut b.mexer,
            Box::new(|sim, d| {
                match id(d) {
                    2 if sim.onde(0).0 == 3 => {
                        por(d, 0, ULTIMA, &sim.tempos(0)[0].0.to_le_bytes());
                    }
                    6 => d[MOTOR] = A_FERVER,
                    11 => return d[CABECALHO] != 0,
                    _ => {}
                }
                true
            }),
        );
        b.ate(3, metros);
        assert_eq!(b.voltas.len(), 1 + desfeitas);
        std::mem::swap(&mut b.mexer, &mut normal);
        b.sim.voltar_a(&antes);
        b.sim.o.ritmo[0] = 0.95;
        b.ate(3, 900.0);
        assert_eq!(b.desfeitas.len(), desfeitas, "{metros}");
        assert_eq!(b.voltas.len(), 2 + desfeitas, "{metros}");
        so_dela(b.ficheiro(1 + desfeitas));
        // O tempo que chega agora é o da que valeu: sai outra vez, e com os extras dela.
        let valeu = b.ficheiro(1 + desfeitas).canais.clone();
        assert!(b.voltas[1 + desfeitas].lap.time_estimated);
        b.mexer = Box::new(|_, d| id(d) != 11);
        b.ate(3, 950.0);
        let f = b.ficheiro(2 + desfeitas);
        assert_eq!(f.tempo_ms, Some(b.sim.tempos(0)[1].0));
        assert!(f.canais == valeu);
        assert_eq!(b.voltas.len(), 3 + desfeitas);
    }
}

#[test]
fn o_tempo_que_so_chega_depois_do_fim_da_sessao_leva_os_extras() {
    let mut b = sem_o_tempo_da_volta_2();
    b.ate(3, 20.0);
    let d = b.sim.evento(b"SEND");
    b.dar(&d);
    assert_eq!(b.numeros(), [1, 2]);
    assert!(b.voltas[1].lap.time_estimated);
    let antes = b.ficheiro(1).clone();
    so_dela(&antes);
    historico(&mut b);
    assert_eq!(b.numeros(), [1, 2, 2]);
    let depois = b.ficheiro(2);
    assert_eq!(depois.tempo_ms, Some(b.sim.tempos(0)[1].0));
    assert!(depois.canais == antes.canais && depois.rivais == antes.rivais);
}

/// O que os primeiros três pacotes depois da meta dizem de diferente, em todos os carros. Não se sabe
/// se o jogo o faz: o que não pode é dar dados errados.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Meta {
    Certa,
    /// O número já é o novo, a distância ainda é a do fim da volta.
    DistanciaAntiga,
    /// O número ainda é o antigo, a distância já é a da volta nova.
    NumeroAntigo,
    /// O mesmo, e o relógio também já recomeçou.
    NumeroAntigoRelogioNovo,
    /// O número e a distância já são os novos, o relógio ainda é o da volta anterior.
    RelogioAntigo,
    /// Só o número é novo.
    SoNumeroNovo,
    /// Só o relógio é novo.
    SoRelogioNovo,
}

const METAS: [Meta; 6] = [
    Meta::DistanciaAntiga,
    Meta::NumeroAntigo,
    Meta::NumeroAntigoRelogioNovo,
    Meta::RelogioAntigo,
    Meta::SoNumeroNovo,
    Meta::SoRelogioNovo,
];

/// Troca os pacotes da meta; e o motor do piloto ferve na volta 2, desde o primeiro instante dela.
fn na_meta(meta: Meta) -> Mexer {
    let mut voltas = [1u8; 24];
    let mut faltam = [0u8; 24];
    Box::new(move |sim, d| {
        if id(d) == 6 && sim.onde(0).0 == 2 {
            d[MOTOR] = A_FERVER;
        }
        if id(d) != 2 || meta == Meta::Certa {
            return true;
        }
        for i in 0..sim.o.em_pista {
            let n = sim.onde(i).0;
            // Um flashback também muda o número.
            if n != voltas[i] {
                faltam[i] = if n > voltas[i] { 3 } else { 0 };
                voltas[i] = n;
            }
            if faltam[i] == 0 || n == 1 {
                continue;
            }
            faltam[i] -= 1;
            let (distancia, numero, relogio) = match meta {
                Meta::Certa => (false, false, false),
                Meta::DistanciaAntiga => (true, false, false),
                Meta::NumeroAntigo => (false, true, true),
                Meta::NumeroAntigoRelogioNovo => (false, true, false),
                Meta::RelogioAntigo => (false, false, true),
                Meta::SoNumeroNovo => (true, false, true),
                Meta::SoRelogioNovo => (true, true, false),
            };
            if distancia {
                let fim = f32::from(sim.o.pista_m) - 1.0;
                por(d, i, DISTANCIA, &fim.to_le_bytes());
            }
            if numero {
                por(d, i, NUMERO, &[n - 1]);
            }
            if relogio {
                let (ultima, _) = sim.tempos(i)[usize::from(n) - 2];
                let o = CABECALHO + i * LAP_DATA + RELOGIO;
                let t = u32::from_le_bytes(d[o..o + 4].try_into().unwrap());
                por(d, i, RELOGIO, &(ultima + t).to_le_bytes());
            }
        }
        true
    })
}

/// Os mesmos rivais, com os mesmos traçados, e as mesmas metas no quadro que com a meta certa.
fn os_mesmos_rivais(b: &Banco, certo: &Banco, nome: &str) {
    assert_eq!(b.numeros(), certo.numeros(), "{nome}");
    let perto = |a: u32, b: u32, folga: u32| a.abs_diff(b) <= folga;
    for k in 0..b.voltas.len() {
        // Sem o cuidado, uma volta deles ficava incompleta (e não saía) ou era a de um flashback.
        let quem = |b: &Banco| -> Vec<(u8, u8, u8)> {
            let r = &b.ficheiro(k).rivais;
            r.iter().map(|r| (r.carro, r.volta, r.papeis)).collect()
        };
        assert_eq!(quem(b), quem(certo), "{nome}, saída {k}");
        for (r, c) in b.ficheiro(k).rivais.iter().zip(&certo.ficheiro(k).rivais) {
            let quem = format!("{nome}, saída {k}, carro {}", r.carro);
            inteira(&r.t, &quem);
            assert!(r.t.windows(2).all(|w| w[0] <= w[1]), "{quem}");
            // Três pacotes são 50 ms.
            let mut par = r.t.iter().zip(&c.t);
            assert!(par.all(|(&a, &b)| b.ausente() || perto(a, b, 60)), "{quem}");
        }
    }
    let quadro = |b: &Banco| b.quadros.last().expect("quadro").1.json().unwrap();
    let (q, c) = (quadro(b), quadro(certo));
    for (q, c) in q["carros"]
        .as_array()
        .unwrap()
        .iter()
        .zip(c["carros"].as_array().unwrap())
    {
        let (m, certas) = (&q["voltas"]["meta"], &c["voltas"]["meta"]);
        let (m, certas) = (m.as_array().unwrap(), certas.as_array().unwrap());
        assert_eq!(m.len(), certas.len(), "{nome}: {}", q["carro"]);
        for (a, b) in m.iter().zip(certas) {
            let igual = match (a.as_u64(), b.as_u64()) {
                (Some(a), Some(b)) => perto(a as u32, b as u32, 2),
                (a, b) => a == b,
            };
            assert!(igual, "{nome}, carro {}: {m:?} {certas:?}", q["carro"]);
        }
        for chave in ["pos", "idade", "box", "pen", "t"] {
            let (a, b) = (&q["voltas"][chave], &c["voltas"][chave]);
            assert_eq!(a, b, "{nome}, carro {}: {chave}", q["carro"]);
        }
    }
}

#[test]
fn na_meta_nada_passa_de_uma_volta_para_a_outra() {
    let corrida = |meta| {
        let mut b = Banco::novo(curta());
        b.mexer = na_meta(meta);
        b.acabar();
        b
    };
    let certo = corrida(Meta::Certa);
    assert_eq!(certo.numeros(), [1, 2, 3, 4]);
    for meta in METAS {
        let b = corrida(meta);
        os_mesmos_rivais(&b, &certo, &format!("{meta:?}"));
        for (k, v) in b.voltas.iter().enumerate() {
            let f = b.ficheiro(k);
            inteira(&f.canais.rpm, &format!("{meta:?}, volta {}", k + 1));
            let ferve = k == 1;
            let dela = |&t: &u8| (t == A_FERVER) == ferve;
            assert!(f.canais.motor_c.iter().all(dela), "{meta:?}, volta {k}");
            let maximo = v.extras.as_ref().unwrap().carro.motor_max_c;
            assert_eq!(maximo == Some(A_FERVER), ferve, "{meta:?}, volta {k}");
        }
    }
}

/// O flashback apaga a volta que os rivais acabaram depois do momento para onde se voltou: tem de se
/// saber quando a acabaram, mesmo com a meta trocada.
#[test]
fn um_flashback_apaga_as_voltas_dos_rivais_mesmo_com_a_meta_trocada() {
    let corrida = |meta, de: f64| {
        let mut b = Banco::novo(curta());
        b.mexer = na_meta(meta);
        b.ate(2, 1_500.0);
        let antes = b.sim.clone();
        b.ate(3, de);
        b.sim.voltar_a(&antes);
        b.sim.o.ritmo[0] = 0.95;
        b.acabar();
        b
    };
    // Pouco depois da meta (só alguns a passaram) ou bem depois.
    for de in [120.0, 600.0] {
        let certo = corrida(Meta::Certa, de);
        for meta in METAS {
            os_mesmos_rivais(&corrida(meta, de), &certo, &format!("{meta:?}, {de} m"));
        }
    }
}

/// Se o relógio da volta nova de um carro nunca recomeçar, não se inventa quando ele passou a meta nem
/// os tempos dele ao longo da volta.
#[test]
fn sem_o_relogio_da_volta_nova_nao_ha_meta_nem_tracado() {
    let mut b = Banco::novo(curta());
    b.mexer = Box::new(|sim, d| {
        if id(d) == 2 && sim.onde(1).0 == 2 {
            let o = CABECALHO + LAP_DATA + RELOGIO;
            let t = u32::from_le_bytes(d[o..o + 4].try_into().unwrap());
            por(d, 1, RELOGIO, &(sim.tempos(1)[0].0 + t).to_le_bytes());
        }
        true
    });
    b.acabar();
    let q = b.quadros.last().expect("quadro").1.json().unwrap();
    let meta: Vec<bool> = (q["carros"][1]["voltas"]["meta"].as_array().unwrap().iter())
        .map(|m| m.is_null())
        .collect();
    assert_eq!(meta, [true, false, false, false]);
    assert_eq!(q["carros"][1]["voltas"]["pos"].as_array().unwrap().len(), 4);
    for k in 0..b.voltas.len() {
        for r in b.ficheiro(k).rivais.iter().filter(|r| r.carro == 1) {
            assert_ne!(r.volta, 2, "saída {k}");
        }
    }
}

#[test]
fn a_app_aberta_a_meio_da_volta_nao_toma_a_meta_pelo_principio_dela() {
    let mut b = Banco::novo(curta());
    // A app só abre a meio da volta 2, que acaba com um pacote a mais ainda com o número dela.
    let mut a_mais = 3u8;
    b.mexer = Box::new(move |sim, d| {
        if sim.onde(0) < (2, 1_000.0) {
            return false;
        }
        if sim.onde(0).0 == 3 && id(d) == 2 && a_mais > 0 {
            a_mais -= 1;
            por(d, 0, NUMERO, &[2]);
            let (ultima, _) = sim.tempos(0)[1];
            por(d, 0, RELOGIO, &(ultima + 20).to_le_bytes());
        }
        true
    });
    b.ate(3, 900.0);
    let x = b.voltas[0].extras.as_ref().expect("com extras");
    assert_eq!(x.numero, 2);
    let linha = x.carro.json().unwrap();
    assert!(linha.get("ini").is_none(), "não se viu começar: {linha}");
    assert!(linha.get("fim").is_some());
}

#[test]
fn uma_volta_recomecada_mesmo_antes_da_meta_nao_fica_com_a_de_antes() {
    // O relógio e a distância voltam a zero ao pé da meta, mas o número nunca muda.
    let mut b = Banco::novo(curta());
    b.mexer = Box::new(|sim, d| {
        match id(d) {
            // A volta 3 do simulador é a 2 outra vez; a 4 passa a ser a 3.
            2 if sim.onde(0).0 > 2 => por(d, 0, NUMERO, &[sim.onde(0).0 - 1]),
            6 if sim.onde(0).0 == 2 => d[MOTOR] = A_FERVER,
            _ => {}
        }
        true
    });
    b.ate(4, 900.0);
    let k = b.numeros().iter().rposition(|&n| n == 2).expect("volta 2");
    let f = b.ficheiro(k);
    assert!(f.canais.motor_c.iter().all(|&t| t != A_FERVER));
    assert!(f.canais.rpm.iter().filter(|v| v.ausente()).count() < 30);
}

#[test]
fn um_salto_de_duas_voltas_fecha_a_que_esperava_com_os_extras_dela() {
    // Passa a meta da volta 1 sem o tempo dela, e perde-se a rede até ao meio da volta 4.
    let mut o = curta();
    o.voltas = 5;
    let mut b = Banco::novo(o);
    b.mexer = Box::new(|sim, d| {
        let onde = sim.onde(0);
        if onde > (2, 10.0) && onde < (4, 600.0) {
            return false;
        }
        match id(d) {
            2 if onde.0 == 2 => por(d, 0, ULTIMA, &0u32.to_le_bytes()),
            6 if onde.0 >= 2 => d[MOTOR] = A_FERVER,
            11 => return d[CABECALHO] != 0,
            _ => {}
        }
        true
    });
    b.ate(4, 700.0);
    b.p.flush_closed_laps();
    b.recolher();
    assert_eq!(b.numeros(), [1]);
    so_dela(b.ficheiro(0));
    // Da 4 fica só o que se viu: o princípio não se inventa.
    b.ate(5, 900.0);
    assert_eq!(b.numeros(), [1, 4]);
    let rpm = &b.ficheiro(1).canais.rpm;
    assert!(rpm[..100].iter().all(|v| v.ausente()));
    inteira(&rpm[125..], "o resto da volta 4");
}

/// O que é só do piloto: canais e linha do carro.
fn do_piloto(b: &Banco) -> Vec<(u8, Option<u32>, Canais, Option<String>)> {
    (0..b.voltas.len())
        .map(|k| {
            let (f, x) = (b.ficheiro(k), b.voltas[k].extras.as_ref().unwrap());
            (
                f.volta,
                f.tempo_ms,
                f.canais.clone(),
                x.carro.json().map(|j| j.to_string()),
            )
        })
        .collect()
}

#[test]
fn por_omissao_nada_dos_outros_carros_e_o_do_piloto_igual() {
    let correr = |mut b: Banco| {
        b.acabar();
        b
    };
    let sem = correr(Banco::por_omissao(curta()));
    let com = correr(Banco::novo(curta()));
    assert!((0..4).all(|k| sem.ficheiro(k).rivais.is_empty()));
    assert!(sem.quadros.is_empty());
    assert!((1..4).all(|k| !com.ficheiro(k).rivais.is_empty()));
    assert!(!com.quadros.is_empty());
    assert_eq!(do_piloto(&sem), do_piloto(&com));
    // Nem se reserva memória para eles.
    assert!(sem.p.extras_bytes() * 3 < com.p.extras_bytes());
}

#[test]
fn desligar_a_meio_tira_os_outros_carros_do_que_ainda_nao_saiu() {
    let mut b = Banco::novo(curta());
    b.ler = false;
    b.ate(3, 900.0);
    b.p.set_rivals(false);
    b.recolher();
    assert_eq!(b.numeros(), [1, 2]);
    assert!((0..2).all(|k| b.ficheiro(k).rivais.is_empty()));
    assert!(b.quadros.is_empty());
    b.ler = true;
    b.acabar();
    assert_eq!(b.numeros(), [1, 2, 3, 4]);
    assert!((0..4).all(|k| b.ficheiro(k).rivais.is_empty()));
    assert!(b.quadros.is_empty());
    let mut tudo = Banco::novo(curta());
    tudo.acabar();
    assert_eq!(do_piloto(&b), do_piloto(&tudo), "o do piloto não muda");
}

#[test]
fn desligar_tira_os_outros_carros_da_volta_que_ainda_espera_o_tempo() {
    let mut b = sem_o_tempo_da_volta_2();
    b.ate(3, 900.0);
    let antes = b.voltas.len();
    assert!(!b.ficheiro(antes - 1).rivais.is_empty());
    b.p.set_rivals(false);
    historico(&mut b);
    assert_eq!(b.voltas.len(), antes + 1, "saiu outra vez, com o tempo");
    let f = b.ficheiro(antes);
    assert!(f.volta == 2 && f.tempo_ms.is_some() && f.rivais.is_empty());
}

#[test]
fn ligar_a_meio_conta_a_partir_dai_e_vale_na_sessao_seguinte() {
    let mut b = Banco::por_omissao(curta());
    b.ate(2, 1_000.0);
    b.p.set_rivals(true);
    b.acabar();
    assert!((0..2).all(|k| b.ficheiro(k).rivais.is_empty()));
    // Na volta 3 os rivais já deram uma volta inteira à vista.
    assert!(!b.ficheiro(3).rivais.is_empty());
    let (_, q) = b.quadros.last().expect("há quadro");
    let q = q.json().unwrap();
    assert_eq!(q["carros"].as_array().unwrap().len(), 22);
    // Outra sessão, sem ninguém tocar em nada: continua ligado. E desligado também fica.
    for ligado in [true, false] {
        b.p.set_rivals(ligado);
        b.voltas.clear();
        b.quadros.clear();
        b.sim = Corrida::nova(Opcoes {
            uid: 77 + u64::from(ligado),
            ..curta()
        });
        b.acabar();
        assert_eq!(b.numeros(), [1, 2, 3, 4]);
        assert_eq!(!b.ficheiro(3).rivais.is_empty(), ligado);
        assert_eq!(!b.quadros.is_empty(), ligado);
    }
}

#[test]
fn um_erro_nos_extras_nao_liga_os_outros_carros() {
    let mut b = Banco::por_omissao(curta());
    b.ate(1, 500.0);
    b.p.extras.rebentar = true;
    b.acabar();
    b.voltas.clear();
    b.sim = Corrida::nova(Opcoes { uid: 78, ..curta() });
    b.acabar();
    assert!(b.quadros.is_empty() && b.ficheiro(3).rivais.is_empty());
}

/// Porque é que uma diferença abaixo de 5 m entre a volta do piloto (LMLAP) e a de um rival
/// (LMEXT) não é real: na volta normal a velocidade vem do pacote anterior (o LapData chega antes
/// do CarTelemetry do mesmo instante); nos extras é a do mesmo instante. Não se acerta a volta
/// normal: as novas deixavam de se comparar com as que já estão guardadas.
#[test]
fn a_velocidade_da_volta_normal_vem_um_pacote_atras_e_a_dos_rivais_nao() {
    for (hz, atraso_max_m) in [(60.0, 1.6), (20.0, 4.7)] {
        let mut b = Banco::novo(Opcoes { hz, ..curta() });
        // O que o jogo mandou em cada instante: (volta, distância, velocidade) de cada carro.
        type Instante = [(u8, f32, f32); 24];
        let visto: std::rc::Rc<std::cell::RefCell<Vec<Instante>>> = Default::default();
        let v2 = visto.clone();
        b.mexer = Box::new(move |_, d| {
            let f32_de = |o: usize| f32::from_le_bytes(d[o..o + 4].try_into().unwrap());
            match id(d) {
                2 => v2.borrow_mut().push(std::array::from_fn(|i| {
                    let o = CABECALHO + i * LAP_DATA;
                    (d[o + NUMERO], f32_de(o + DISTANCIA), 0.0)
                })),
                6 => {
                    let mut v = v2.borrow_mut();
                    for (i, c) in v.last_mut().unwrap().iter_mut().enumerate() {
                        let o = CABECALHO + i * 59;
                        c.2 = f32::from(u16::from_le_bytes([d[o], d[o + 1]]));
                    }
                }
                _ => {}
            }
            true
        });
        b.ate(4, 900.0);
        let visto = visto.borrow();

        // A volta normal: cada amostra tem a distância de um instante e a velocidade do anterior.
        let volta = &b.voltas[2].lap;
        assert_eq!(volta.number, 3);
        let (mut atraso, mut diferentes) = (0.0f32, 0);
        for s in volta.samples() {
            let k = visto
                .iter()
                .position(|x| (x[0].0, x[0].1) == (3, s.distance_m))
                .expect("é um instante do jogo");
            let (antes, agora) = (visto[k - 1][0], visto[k][0]);
            assert_eq!(s.speed_kmh, antes.2, "aos {} m", s.distance_m);
            diferentes += usize::from(antes.2 != agora.2);
            if antes.0 == 3 {
                atraso = atraso.max(agora.1 - antes.1);
            }
        }
        assert!(
            diferentes > 100 && atraso > 1.0 && atraso < atraso_max_m,
            "{atraso} m a {hz} Hz"
        );

        // Um rival: a velocidade em cada ponto é a que ele levava nesse sítio.
        let r = &b.ficheiro(2).rivais[0];
        let dele: Vec<_> = visto
            .iter()
            .map(|x| x[usize::from(r.carro)])
            .filter(|x| x.0 == r.volta)
            .collect();
        let mut pontos = 0;
        for (i, &v) in r.v.iter().enumerate() {
            let d = i as f32 * 5.0;
            let Some(w) = dele.windows(2).find(|w| w[0].1 <= d && d <= w[1].1) else {
                continue;
            };
            let certa = w[0].2 + (w[1].2 - w[0].2) * (d - w[0].1) / (w[1].1 - w[0].1).max(1e-3);
            assert!(
                (f32::from(v) - certa).abs() <= 1.0,
                "aos {d} m: {v} e não {certa}"
            );
            pontos += 1;
        }
        assert!(pontos > 390);
    }
}

/// O combustível e o desgaste medem-se em três sítios: a voz (`car_health`), o cartão «A tua
/// equipa» (o `consumo` de cada volta) e o separador Carro (o princípio e o fim da volta). Dizem o
/// mesmo, e nenhum toma a volta da paragem por uma volta normal.
#[test]
fn a_voz_o_cartao_da_equipa_e_o_separador_carro_medem_o_mesmo() {
    let mut b = Banco::por_omissao(Opcoes {
        pista_m: 2_000,
        voltas: 9,
        paragens: vec![(0, 4)],
        ..Opcoes::default()
    });
    b.ate(9, 100.0);
    let voz = b.p.car_health.fuel_laps(9).expect("a voz mediu");
    b.acabar();
    let pior = |d: [Option<f32>; 4]| d.into_iter().flatten().fold(0.0_f32, f32::max);
    // (volta, combustível no fim, combustível por volta) das voltas normais.
    let mut normais = Vec::new();
    for v in &b.voltas {
        let (n, c) = (v.lap.number, v.consumo);
        let carro = &v.extras.as_ref().expect("com extras").carro;
        let (ini, fim) = (carro.ini, carro.fim);
        // A volta 1 vem da grelha; na 4 entra-se nas boxes e na 5 sai-se.
        assert_eq!(c.combustivel_kg.is_none(), [1, 4, 5].contains(&n), "{n}");
        assert_eq!(c.desgaste_pct.is_none(), [1, 4, 5].contains(&n), "{n}");
        assert_eq!(carro.boxes, [4, 5].contains(&n), "{n}");
        if let (Some(kg), Some(pct)) = (c.combustivel_kg, c.desgaste_pct) {
            let no_fim = fim.estado.combustivel_kg.unwrap();
            assert!((kg - (ini.estado.combustivel_kg.unwrap() - no_fim)).abs() < 0.02);
            assert!((pct - (pior(fim.danos.desgaste) - pior(ini.danos.desgaste))).abs() < 0.05);
            normais.push((n, no_fim, kg));
        }
    }
    // As voltas que a voz diz que o combustível dá, ao começar a 9, são o depósito no fim da 8 a
    // dividir por esse consumo.
    let &(_, no_fim, kg) = normais.iter().find(|x| x.0 == 8).expect("a volta 8");
    assert!((voz - no_fim / kg).abs() < 0.5, "{voz} {normais:?}");
}
