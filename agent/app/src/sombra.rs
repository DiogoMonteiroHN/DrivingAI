//! O que o engenheiro mede sem dizer (regras em sombra), num ficheiro **só deste PC**: serve para
//! afinar uma regra antes de ela falar. Nunca se envia a ninguém.
//!
//! Uma linha de JSON por medida, um ficheiro por sessão na pasta `sombra` dos dados da app. Quem lê
//! a telemetria só entrega as linhas a uma fila com limite ([`entregar`]) e nunca espera; outra
//! thread escreve e apaga. Com o disco lento perdem-se medidas, não avisos.

use std::collections::BTreeMap;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, SyncSender};
use std::time::{SystemTime, UNIX_EPOCH};

use drivingai_engineer::ShadowLine;

/// O que cada sessão pode ocupar (bytes). Cheia, não se guarda mais nada dela.
const MAX_SESSAO: usize = 2 * 1024 * 1024;
/// O que a pasta toda pode ocupar (bytes): apagam-se as sessões mais antigas.
const MAX_TOTAL: u64 = 20 * 1024 * 1024;
/// Entregas à espera de serem escritas; daí em diante perdem-se.
const FILA: usize = 64;
const EXTENSAO: &str = "jsonl";

/// O que se mediu desde a entrega anterior, na sessão `geracao` do pipeline.
pub struct Lote {
    pub geracao: u32,
    pub linhas: Vec<ShadowLine>,
}

/// Uma linha do ficheiro.
#[derive(serde::Serialize)]
struct Linha<'a> {
    volta: u8,
    regra: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    curva: Option<u8>,
    valores: BTreeMap<&'a str, f32>,
    /// A frase que se diria; vazia se a regra ainda não tem uma.
    diria: &'a str,
}

/// O texto a juntar ao ficheiro: uma linha por medida, só as que cabem em `max` bytes.
fn texto(linhas: &[ShadowLine], max: usize) -> String {
    let mut out = String::new();
    for l in linhas {
        let linha = Linha {
            volta: l.lap,
            regra: l.rule,
            curva: l.corner,
            valores: l.values.iter().copied().collect(),
            diria: &l.would_say,
        };
        let Ok(json) = serde_json::to_string(&linha) else {
            continue;
        };
        if out.len() + json.len() + 1 > max {
            break;
        }
        out.push_str(&json);
        out.push('\n');
    }
    out
}

/// Os ficheiros de medidas da pasta e o tamanho de cada um, do mais antigo para o mais novo (o nome
/// começa pela hora). Só os que têm a nossa extensão.
fn medidas(pasta: &Path) -> io::Result<Vec<(PathBuf, u64)>> {
    let mut ficheiros: Vec<(PathBuf, u64)> = std::fs::read_dir(pasta)?
        .filter_map(|e| {
            let e = e.ok()?;
            // Não segue atalhos.
            let m = e.metadata().ok()?;
            let nosso = m.is_file() && e.path().extension().is_some_and(|x| x == EXTENSAO);
            nosso.then(|| (e.path(), m.len()))
        })
        .collect();
    ficheiros.sort();
    Ok(ficheiros)
}

/// Apaga todas as medidas, a pedido do piloto. As de uma sessão a correr recomeçam a seguir. Tenta
/// todos os ficheiros, e falha se algum ficou.
pub fn apagar_tudo(pasta: &Path) -> io::Result<()> {
    let ficheiros = match medidas(pasta) {
        // Ainda não se mediu nada.
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(()),
        f => f?,
    };
    let mut falhou = Ok(());
    for (f, _) in ficheiros {
        if let Err(e) = std::fs::remove_file(&f)
            && e.kind() != io::ErrorKind::NotFound
        {
            falhou = Err(e);
        }
    }
    falhou
}

/// Apaga as sessões mais antigas até o resto não passar de `max` bytes. O que não se deixa apagar
/// (aberto noutro programa) salta-se; só falha se, mesmo sem ele, a pasta continuar cheia.
fn arrumar(pasta: &Path, max: u64, apagar: impl Fn(&Path) -> io::Result<()>) -> io::Result<()> {
    let ficheiros = medidas(pasta)?;
    let mut total: u64 = ficheiros.iter().map(|f| f.1).sum();
    let mut falhou = Ok(());
    for (f, n) in ficheiros {
        if total <= max {
            return Ok(());
        }
        match apagar(&f) {
            Ok(()) => total -= n,
            Err(e) => falhou = Err(e),
        }
    }
    if total <= max { Ok(()) } else { falhou }
}

/// Junta `texto` ao fim do ficheiro.
fn acrescentar(ficheiro: &Path, texto: &str) -> io::Result<()> {
    std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(ficheiro)?
        .write_all(texto.as_bytes())
}

/// O ficheiro da sessão em curso.
struct Sessao {
    geracao: u32,
    ficheiro: PathBuf,
    escrito: usize,
}

/// Escreve um lote, e abre um ficheiro novo (arrumando a pasta) se é de outra sessão.
fn guardar(
    pasta: &Path,
    atual: &mut Option<Sessao>,
    lote: &Lote,
    escrever: &mut impl FnMut(&Path, &str) -> io::Result<()>,
) -> io::Result<()> {
    if atual.as_ref().is_none_or(|s| s.geracao != lote.geracao) {
        std::fs::create_dir_all(pasta)?;
        // Já com lugar para a sessão que começa.
        arrumar(pasta, MAX_TOTAL - MAX_SESSAO as u64, |f| {
            std::fs::remove_file(f)
        })?;
        let agora = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_secs());
        *atual = Some(Sessao {
            geracao: lote.geracao,
            ficheiro: pasta.join(format!("{agora:012}-{}.{EXTENSAO}", lote.geracao)),
            escrito: 0,
        });
    }
    let Some(s) = atual else { return Ok(()) };
    let t = texto(&lote.linhas, MAX_SESSAO.saturating_sub(s.escrito));
    if t.is_empty() {
        return Ok(());
    }
    // Conta também o que falhou a meio: pode ter ficado parte no disco.
    s.escrito += t.len();
    escrever(&s.ficheiro, &t)
}

/// Escreve tudo o que chega, até a app fechar. Avisa uma vez se não conseguir.
fn correr(
    rx: &Receiver<Lote>,
    pasta: &Path,
    log: &drivingai_diag::Log,
    mut escrever: impl FnMut(&Path, &str) -> io::Result<()>,
) {
    let (mut atual, mut avisou) = (None, false);
    for lote in rx {
        if let Err(e) = guardar(pasta, &mut atual, &lote, &mut escrever)
            && !std::mem::replace(&mut avisou, true)
        {
            log.warn("sombra", format!("medições não guardadas: {e}"));
        }
    }
}

/// Arranca a thread que escreve em `pasta`; devolve onde o agente entrega as medidas.
pub fn iniciar(log: Arc<drivingai_diag::Log>, pasta: PathBuf) -> Option<SyncSender<Lote>> {
    let (tx, rx) = mpsc::sync_channel(FILA);
    std::thread::Builder::new()
        .name("sombra".into())
        .spawn(move || correr(&rx, &pasta, &log, acrescentar))
        .ok()?;
    Some(tx)
}

/// Entrega o que se mediu. Nunca espera: com a fila cheia, perde-se.
pub fn entregar(tx: &SyncSender<Lote>, geracao: u32, linhas: Vec<ShadowLine>) {
    if !linhas.is_empty() {
        let _ = tx.try_send(Lote { geracao, linhas });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, Instant};

    /// Uma pasta só deste teste, apagada no fim.
    struct Pasta(PathBuf);

    impl Pasta {
        fn nova(nome: &str) -> Self {
            let p =
                std::env::temp_dir().join(format!("lapsmate-sombra-{nome}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&p);
            std::fs::create_dir_all(&p).unwrap();
            Self(p)
        }

        /// Os ficheiros de medidas, do mais antigo para o mais novo.
        fn ficheiros(&self) -> Vec<PathBuf> {
            let mut v: Vec<PathBuf> = std::fs::read_dir(&self.0)
                .unwrap()
                .map(|e| e.unwrap().path())
                .filter(|p| p.extension().is_some_and(|x| x == EXTENSAO))
                .collect();
            v.sort();
            v
        }
    }

    impl Drop for Pasta {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn linha(volta: u8) -> ShadowLine {
        ShadowLine::new(volta, "bateria.baixa", "Bateria baixa, recupera energia.")
            .at_corner(4)
            .value("pct", 12.3)
    }

    /// Corre a thread de escrita com estes lotes e espera que acabe.
    fn escreve(pasta: &Pasta, lotes: Vec<Lote>) {
        let (tx, rx) = mpsc::sync_channel(lotes.len().max(1));
        for l in lotes {
            tx.send(l).unwrap();
        }
        drop(tx);
        correr(&rx, &pasta.0, &drivingai_diag::Log::new(), acrescentar);
    }

    #[test]
    fn what_was_measured_ends_up_in_one_file_per_session() {
        let pasta = Pasta::nova("ficheiros");
        let sem_curva = ShadowLine::new(6, "energia.gasto", "").value("mau", f32::NAN);
        escreve(
            &pasta,
            vec![
                Lote {
                    geracao: 1,
                    linhas: vec![linha(5)],
                },
                Lote {
                    geracao: 1,
                    linhas: vec![sem_curva],
                },
                Lote {
                    geracao: 2,
                    linhas: vec![linha(1)],
                },
            ],
        );
        let f = pasta.ficheiros();
        assert_eq!(f.len(), 2);
        assert_eq!(
            std::fs::read_to_string(&f[0]).unwrap(),
            "{\"volta\":5,\"regra\":\"bateria.baixa\",\"curva\":4,\"valores\":{\"pct\":12.3},\
             \"diria\":\"Bateria baixa, recupera energia.\"}\n\
             {\"volta\":6,\"regra\":\"energia.gasto\",\"valores\":{},\"diria\":\"\"}\n"
        );
        assert_eq!(std::fs::read_to_string(&f[1]).unwrap().lines().count(), 1);
    }

    #[test]
    fn a_session_never_grows_past_its_limit() {
        let pasta = Pasta::nova("sessao");
        let cheia = (0..60)
            .map(|_| Lote {
                geracao: 1,
                linhas: vec![linha(9); 512],
            })
            .collect();
        escreve(&pasta, cheia);
        let t = std::fs::read_to_string(&pasta.ficheiros()[0]).unwrap();
        assert!(
            t.len() <= MAX_SESSAO && t.len() > MAX_SESSAO - 200,
            "{}",
            t.len()
        );
        // Nenhuma linha a meio.
        assert!(t.lines().all(|l| l.ends_with('}')) && t.ends_with('\n'));
    }

    #[test]
    fn the_oldest_sessions_go_first_and_nothing_else_is_touched() {
        let pasta = Pasta::nova("total");
        let mega = vec![b'x'; 1024 * 1024];
        for n in 0..25 {
            std::fs::write(pasta.0.join(format!("{n:012}-1.{EXTENSAO}")), &mega).unwrap();
        }
        std::fs::write(pasta.0.join("notas.txt"), &mega).unwrap();
        escreve(
            &pasta,
            vec![Lote {
                geracao: 3,
                linhas: vec![linha(1)],
            }],
        );
        let f = pasta.ficheiros();
        // 18 MB das antigas, as mais novas delas, e a de agora com os 2 MB dela.
        assert_eq!(f.len(), 19);
        assert!(f[0].ends_with(format!("{:012}-1.{EXTENSAO}", 7)));
        assert!(pasta.0.join("notas.txt").exists());
    }

    /// Um ficheiro antigo aberto noutro programa não se deixa apagar: apagam-se os seguintes, e as
    /// medições continuam. Se nenhum se deixa apagar, a pasta não passa do limite.
    #[test]
    fn a_file_that_cannot_be_deleted_does_not_stop_the_others() {
        let pasta = Pasta::nova("preso");
        for n in 0..5 {
            std::fs::write(pasta.0.join(format!("{n}.{EXTENSAO}")), [b'x'; 100]).unwrap();
        }
        let preso = |f: &Path| -> io::Result<()> {
            if f.ends_with(format!("0.{EXTENSAO}")) {
                return Err(io::Error::other("em uso"));
            }
            std::fs::remove_file(f)
        };
        arrumar(&pasta.0, 300, preso).unwrap();
        let ficaram: Vec<_> = [0, 3, 4]
            .map(|n| pasta.0.join(format!("{n}.{EXTENSAO}")))
            .into();
        assert_eq!(pasta.ficheiros(), ficaram);
        let nenhum = |_: &Path| -> io::Result<()> { Err(io::Error::other("em uso")) };
        assert!(arrumar(&pasta.0, 299, nenhum).is_err());
        assert!(arrumar(&pasta.0, 300, nenhum).is_ok(), "já cabe");
        assert_eq!(pasta.ficheiros(), ficaram);
    }

    /// O disco demora 2 s a escrever: quem lê a telemetria não espera por ele, e o que não cabe na
    /// fila perde-se em vez de encher a memória.
    #[test]
    fn a_slow_disk_never_holds_the_telemetry_thread() {
        let pasta = Pasta::nova("lento");
        let (tx, rx) = mpsc::sync_channel(FILA);
        let (feito, escritas) = mpsc::channel();
        let p = pasta.0.clone();
        std::thread::spawn(move || {
            correr(&rx, &p, &drivingai_diag::Log::new(), move |_, _| {
                std::thread::sleep(Duration::from_secs(2));
                feito.send(()).map_err(io::Error::other)
            });
        });
        let t = Instant::now();
        for _ in 0..1_000 {
            entregar(&tx, 1, vec![linha(3)]);
        }
        assert!(t.elapsed() < Duration::from_secs(1), "{:?}", t.elapsed());
        assert!(escritas.try_recv().is_err(), "ainda não escreveu nada");
        assert!(escritas.recv_timeout(Duration::from_secs(20)).is_ok());
    }

    #[test]
    fn a_disk_that_fails_warns_once_and_goes_on() {
        let pasta = Pasta::nova("falha");
        let log = drivingai_diag::Log::new();
        let (tx, rx) = mpsc::sync_channel(4);
        for _ in 0..3 {
            entregar(&tx, 1, vec![linha(3)]);
        }
        drop(tx);
        let mut vezes = 0;
        correr(&rx, &pasta.0, &log, |_, _| {
            vezes += 1;
            Err(io::Error::other("disco cheio"))
        });
        assert_eq!(vezes, 3);
        let avisos = log
            .snapshot()
            .iter()
            .filter(|l| format!("{l:?}").contains("medições não guardadas"))
            .count();
        assert_eq!(avisos, 1);
    }

    /// O botão apaga as medidas e só elas, e a sessão a correr continua a medir.
    #[test]
    fn deleting_takes_every_measurement_and_nothing_else() {
        let pasta = Pasta::nova("apagar");
        let lote = || Lote {
            geracao: 1,
            linhas: vec![linha(3)],
        };
        let mut atual = None;
        std::fs::write(pasta.0.join(format!("1-1.{EXTENSAO}")), "x").unwrap();
        std::fs::write(pasta.0.join("notas.txt"), "x").unwrap();
        guardar(&pasta.0, &mut atual, &lote(), &mut acrescentar).unwrap();
        assert_eq!(pasta.ficheiros().len(), 2);
        apagar_tudo(&pasta.0).unwrap();
        assert!(pasta.ficheiros().is_empty());
        assert!(pasta.0.join("notas.txt").exists());
        guardar(&pasta.0, &mut atual, &lote(), &mut acrescentar).unwrap();
        let f = pasta.ficheiros();
        assert_eq!(f.len(), 1);
        assert_eq!(std::fs::read_to_string(&f[0]).unwrap().lines().count(), 1);
        // Sem pasta não há nada para apagar.
        apagar_tudo(&pasta.0.join("nao-existe")).unwrap();
    }

    #[test]
    fn nothing_measured_opens_no_file() {
        let pasta = Pasta::nova("nada");
        let (tx, rx) = mpsc::sync_channel(1);
        entregar(&tx, 1, Vec::new());
        assert!(rx.try_recv().is_err());
        assert!(pasta.ficheiros().is_empty());
    }
}
