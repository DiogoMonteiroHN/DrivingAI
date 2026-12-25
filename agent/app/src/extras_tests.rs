//! Os extras do princípio ao fim, sem o jogo e sem rede: uma corrida **sintética** passa pelo
//! pipeline, as voltas e os extras vão para a fila no disco e seguem para um servidor falso.

#[path = "../../crates/pipeline/examples/corrida_24/simulador.rs"]
mod simulador;

use std::cell::RefCell;

use drivingai_cloud::extras::Concorrentes;
use drivingai_cloud::{Pedido, Transport};
use drivingai_engineer::DriverPrefs;
use drivingai_extras::formato;
use drivingai_live::LiveHub;
use drivingai_pipeline::Pipeline;
use simulador::{Corrida, Opcoes};

use super::*;

const PILOTO: &str = "00000000-0000-0000-0000-0000000000c1";
const SESSAO: &str = "11111111-2222-3333-4444-555555555555";
/// Só o meio conta (`{"sub": PILOTO}`); o resto é de mentira.
const TOKEN: &str = "e30.eyJzdWIiOiIwMDAwMDAwMC0wMDAwLTAwMDAtMDAwMC0wMDAwMDAwMDAwYzEifQ.x";

/// Aceita tudo e guarda o que recebeu.
#[derive(Default)]
struct Servidor(RefCell<Vec<(String, Vec<u8>)>>);

impl Transport for Servidor {
    fn enviar(&self, p: &Pedido<'_>) -> Result<(u16, String), String> {
        let url = p.url.split(".co/").nth(1).unwrap().to_string();
        self.0.borrow_mut().push((url, p.corpo.to_vec()));
        Ok((201, format!(r#"[{{"id":"{SESSAO}"}}]"#)))
    }
}

/// As voltas de uma corrida sintética e o último quadro dela. `ligado`: o servidor disse que quer
/// os dados dos outros carros.
fn corrida(voltas: u8, ligado: bool) -> (Vec<ClosedLap>, Option<Box<Quadro>>) {
    let mut sim = Corrida::nova(Opcoes {
        pista_m: 2_000,
        voltas,
        ..Opcoes::default()
    });
    let mut p = Pipeline::new(LiveHub::new(), DriverPrefs::default(), 25);
    if ligado {
        p.set_rivals(true);
    }
    let mut fechadas = Vec::new();
    let mut frame = Vec::new();
    while !sim.acabou() {
        frame.clear();
        sim.passo(&mut frame);
        for d in &frame {
            p.on_datagram(d, (sim.t * 1000.0) as u64);
        }
        fechadas.extend(p.take_closed_laps());
    }
    p.flush_closed_laps();
    fechadas.extend(p.take_closed_laps());
    (fechadas, p.take_rivals().pop().map(|(_, q)| q))
}

fn meta(n: u8) -> MetaVolta {
    MetaVolta {
        numero: u16::from(n),
        tempo_ms: None,
        s1_ms: None,
        s2_ms: None,
        s3_ms: None,
        valida: true,
        microsetores_ms: None,
        curvas: Vec::new(),
        mapa: None,
        setup: None,
        combustivel_kg: None,
        desgaste_pct: None,
        composto: None,
        anulada_m: None,
    }
}

/// Põe uma corrida acabada na fila, como a app faz. Devolve a fila e a pasta da sessão.
fn na_fila(nome: &str, fechadas: &[ClosedLap], quadro: Option<&Quadro>) -> (PathBuf, PathBuf) {
    let fila = std::env::temp_dir().join(format!("lapsmate-app-{nome}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&fila);
    let p = voltas::guardar_sessao(&fila, "s1", PILOTO, &nova_sessao(&fechadas[0])).unwrap();
    for v in fechadas {
        let ficheiro = drivingai_lapfile::encode(&v.lap).unwrap();
        voltas::guardar_volta(&p, &meta(v.lap.number), &ficheiro).unwrap();
        guardar_extras(&p, v.extras.as_ref().expect("com extras")).unwrap();
    }
    if let Some(q) = quadro {
        extras::guardar_concorrentes(&p, &q.json().unwrap()).unwrap();
    }
    voltas::fechar_sessao(&p).unwrap();
    (fila, p)
}

/// O ficheiro da volta `n` como chegou ao servidor.
fn chegou(s: &Servidor, n: u8) -> formato::Ficheiro {
    let url = format!("storage/v1/object/telemetria/{PILOTO}/{SESSAO}/{n}.zst");
    let recebidos = s.0.borrow();
    let (_, corpo) = recebidos.iter().find(|(u, _)| *u == url).unwrap();
    let lido = formato::ler(corpo).unwrap();
    assert_eq!(corpo, &formato::comprimir(&lido).unwrap());
    lido
}

#[test]
fn da_corrida_ao_servidor() {
    let (fechadas, quadro) = corrida(3, true);
    let quadro = quadro.expect("há quadro");
    assert_eq!(fechadas.len(), 3);
    let (fila, p) = na_fila("extras", &fechadas, Some(&quadro));

    let cfg = Config::new("https://abc.supabase.co", "chave").unwrap();
    let s = Servidor::default();
    let r = voltas::enviar_fila(&fila, &cfg, &s, TOKEN, 30);
    assert_eq!((r.enviadas, r.parou), (3, false));
    assert!(
        s.0.borrow()
            .iter()
            .all(|(u, _)| !u.contains("extras") && !u.contains("telemetria"))
    );
    let r = extras::enviar_extras(&fila, &cfg, &s, TOKEN, Concorrentes::Sim, &|| false);
    assert_eq!((r.linhas, r.ficheiros, r.quadros, r.fora), (3, 3, 1, 0));
    assert!(!p.exists(), "seguiu tudo: a pasta sai da fila");

    for v in &fechadas {
        // O que chega lê-se, e é o que saiu do gravador.
        let lido = chegou(&s, v.lap.number);
        assert_eq!(
            (lido.volta, lido.tempo_ms),
            (v.lap.number, Some(v.lap.time_ms))
        );
        assert!(!lido.rivais.is_empty());
    }
    let recebidos = s.0.borrow();
    let (_, corpo) = recebidos.last().unwrap();
    let q: serde_json::Value = serde_json::from_slice(corpo).unwrap();
    assert_eq!(q["dados"], quadro.json().unwrap());
    let _ = std::fs::remove_dir_all(&fila);
}

/// Sem um "sim" do servidor, nada dos outros carros sai do PC: nem o que se grava agora, nem o que
/// ficou na fila de quando estava ligado. O do piloto chega igual.
#[test]
fn com_os_outros_carros_desligados_chega_so_o_do_piloto() {
    let cfg = Config::new("https://abc.supabase.co", "chave").unwrap();
    let mut canais = Vec::new();
    for gravado_ligado in [false, true] {
        let (fechadas, quadro) = corrida(3, gravado_ligado);
        assert_eq!(quadro.is_some(), gravado_ligado);
        let (fila, p) = na_fila("desligado", &fechadas, quadro.as_deref());
        let s = Servidor::default();
        voltas::enviar_fila(&fila, &cfg, &s, TOKEN, 30);
        let r = extras::enviar_extras(&fila, &cfg, &s, TOKEN, Concorrentes::Nao, &|| false);
        assert_eq!((r.linhas, r.ficheiros, r.quadros, r.fora), (3, 3, 0, 0));
        assert_eq!(r.sem_concorrentes, if gravado_ligado { 4 } else { 0 });
        assert!(!p.exists());
        assert!(!s.0.borrow().iter().any(|(u, _)| u.contains("concorrentes")));
        let lidos: Vec<_> = (1..=3).map(|n| chegou(&s, n)).collect();
        assert!(lidos.iter().all(|f| f.rivais.is_empty()));
        canais.push(lidos);
        let _ = std::fs::remove_dir_all(&fila);
    }
    assert_eq!(canais[0], canais[1]);
}

/// Um teste só: os contadores são da app inteira.
#[test]
fn com_a_fila_atrasada_os_extras_cedem_o_lugar_as_voltas() {
    let (fechadas, quadro) = corrida(2, true);
    let quadro = quadro.expect("há quadro");
    let (tx, rx) = mpsc::sync_channel::<Entrega>(FILA_MEMORIA);
    let com = || Entrega::Volta(Box::new(fechadas[1].clone()));
    let quadro = || Entrega::Concorrentes {
        geracao: 1,
        quadro: quadro.clone(),
    };
    assert!(entregar(&tx, quadro()));
    // Ninguém os tira da fila: só as primeiras quatro levam extras, e o quadro já não entra
    // com a fila a meio.
    for _ in 0..FILA_MEMORIA + 3 {
        assert!(entregar(&tx, com()));
        entregar(&tx, quadro());
    }
    let na_fila: Vec<Entrega> = rx.try_iter().collect();
    assert_eq!(na_fila.len(), FILA_MEMORIA);
    assert_eq!(EM_TRANSITO.load(Ordering::SeqCst), FILA_MEMORIA);
    let (mut voltas, mut extras) = (0, 0);
    for e in &na_fila {
        if let Entrega::Volta(v) = e {
            voltas += 1;
            extras += usize::from(v.extras.is_some());
        }
    }
    assert_eq!(extras, MAX_EXTRAS_EM_TRANSITO);
    assert_eq!(EXTRAS_EM_TRANSITO.load(Ordering::SeqCst), extras);
    assert!(voltas > FILA_MEMORIA / 2);
    // Com a fila parada diz que parou, e os contadores não ficam a contar o que não entrou.
    EXTRAS_EM_TRANSITO.store(0, Ordering::SeqCst);
    drop(rx);
    assert!(!entregar(&tx, com()));
    assert_eq!(EXTRAS_EM_TRANSITO.load(Ordering::SeqCst), 0);
    assert_eq!(EM_TRANSITO.load(Ordering::SeqCst), FILA_MEMORIA);
    EM_TRANSITO.store(0, Ordering::SeqCst);
}
