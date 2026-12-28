//! O ouvido do engenheiro: ter neste PC o que é preciso para perceber os pedidos por voz.
//!
//! Numa thread à parte: vê se o processador serve, confere o modelo (SHA-256) ou descarrega-o
//! (415 MB, uma vez) e só depois liga o microfone ao engenheiro. Uma descarga que falhe tenta-se
//! outra vez, com esperas cada vez maiores, sem ser preciso reabrir a app. O piloto pode mandá-la parar e
//! continuar na janela, e a escolha fica guardada. Até estar pronto, o botão do volante só serve para calar o
//! engenheiro e repetir; a quem fala, o engenheiro diz para ver o painel, e o ecrã diz porque é que ainda não o
//! ouve ([`Vista::porque`]).
//!
//! Quem reconhece a voz é outro processo: este mesmo programa, arrancado com [`ARG`] (ver
//! `drivingai_stt::helper`).

use std::path::{Path, PathBuf};
use std::sync::{Condvar, Mutex, MutexGuard, OnceLock, PoisonError};
use std::time::{Duration, Instant};

use drivingai_stt::model::{self, DownloadError, Https, Watch};
use drivingai_stt::{Launch, Listener, MODEL, Verified};

use crate::agent::Agent;

/// O argumento com que a app se arranca a si própria para reconhecer a voz.
pub const ARG: &str = "--ouvir";

/// Com o jogo ligado, a descarga não passa disto (bytes por segundo): uma corrida online precisa
/// da ligação. Assim o modelo todo leva uns 14 minutos.
const RITMO_COM_JOGO: u64 = 500_000;

/// Sem pacotes há mais do que isto, a corrida acabou: o modelo sai da memória. Uma pausa mais
/// curta não o faz sair.
const LARGAR: Duration = Duration::from_secs(60);

/// Memória livre para o modelo ficar carregado a corrida toda: os 0,5 GB dele (a maior parte é o
/// ficheiro, que o Windows pode recuperar) e 0,6 GB de folga para o jogo. Com menos, carrega enquanto
/// o piloto fala e sai logo a seguir.
const MEMORIA_LIVRE: u64 = 1_100_000_000;

/// Se existir na pasta dos modelos, o piloto mandou parar a descarga.
const PARADA: &str = "descarga-parada.txt";

/// Falou estas vezes seguidas e não se ouviu nada: já não é azar, e a janela diz o que ver.
const SURDO: u8 = 3;

/// Porque é que não se soube o que ele disse.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Falha {
    /// Do microfone não veio fala (ou ele nem abriu).
    Microfone,
    /// O reconhecimento falhou ou chegou tarde demais.
    Reconhecimento,
}

/// Como está o ouvido.
#[derive(Debug, Clone, Default)]
enum Estado {
    /// A conferir o que já cá está.
    #[default]
    AConferir,
    /// A descarregar: bytes que já cá estão.
    ADescarregar(u64),
    /// A descarga falhou e tenta-se outra vez em `ate`.
    Falhou {
        erro: DownloadError,
        ate: Instant,
    },
    /// O piloto mandou parar a descarga (ver [`Ouvido::descarregar`]).
    Parada,
    /// O processador não tem as instruções de que o reconhecimento precisa.
    SemProcessador,
    /// Algo falhou nesta app, e só reabrindo é que se tenta outra vez.
    Avaria,
    Pronto,
}

/// O que a janela mostra. Os textos estão em `docs/localizacao/textos-app.md` (`ouvido.*`).
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct Vista {
    /// `conferir`, `descarregar`, `falhou`, `parada`, `processador`, `avaria` ou `pronto`.
    pub id: &'static str,
    /// Quanto já desceu, de 0 a 100.
    pub pct: u64,
    /// Tamanho do modelo (MB).
    pub mb: u64,
    /// O que correu mal: `ligacao`, `servidor`, `espaco`, `disco` ou `ficheiro`.
    pub erro: Option<&'static str>,
    /// Espaço que é preciso ter livre (MB).
    pub precisa_mb: Option<u64>,
    /// Minutos até tentar outra vez.
    pub minutos: Option<u64>,
    /// Ele falou várias vezes seguidas e não se percebeu nada: `microfone` ou `reconhecimento`.
    pub surdo: Option<&'static str>,
}

/// Porque é que o engenheiro ainda não ouve o piloto, numa frase: a mesma no cimo da janela e no ecrã ao vivo
/// (`aviso.ouvido.*` em `docs/localizacao/textos-app.md`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
pub struct Porque {
    /// `conferir`, `descarregar`, `parada`, `processador`, `avaria`, ou o que correu mal ([`Vista::erro`]).
    pub id: &'static str,
    /// Quanto falta descarregar (%). Só chega a 0 quando já cá está tudo.
    pub falta: u64,
    /// Espaço que é preciso ter livre (MB).
    pub mb: u64,
}

impl Porque {
    /// Só falta conferir o que já cá está: dura 1 ou 2 segundos.
    pub fn quase(&self) -> bool {
        self.id == "conferir"
    }
}

impl Vista {
    /// `None`: já o ouve.
    pub fn porque(&self) -> Option<Porque> {
        let id = match self.id {
            "pronto" => return None,
            "falhou" => self.erro.unwrap_or("servidor"),
            "descarregar" if self.pct >= 100 => "conferir",
            id => id,
        };
        Some(Porque {
            id,
            falta: 100 - self.pct.min(100),
            mb: self.precisa_mb.unwrap_or(0),
        })
    }
}

/// O estado, partilhado entre a thread que prepara o modelo e a janela.
#[derive(Debug, Default)]
pub struct Ouvido {
    estado: Mutex<Estado>,
    /// O piloto mandou parar a descarga, e onde é que isso fica guardado.
    parada: Mutex<bool>,
    mudou: Condvar,
    ficheiro: OnceLock<PathBuf>,
    /// Quantas vezes seguidas não se soube o que ele disse, e a última razão.
    falhas: Mutex<Option<(u8, Falha)>>,
}

fn tranca<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Ouvido {
    fn passa_a(&self, e: Estado) {
        *tranca(&self.estado) = e;
    }

    /// Já desceu esta percentagem do modelo.
    #[cfg(test)]
    pub fn desceu(&self, pct: u64) {
        self.passa_a(Estado::ADescarregar((MODEL.bytes * pct).div_ceil(100)));
    }

    /// A thread que prepara o ouvido não arrancou, ou foi abaixo.
    pub fn avariou(&self) {
        self.passa_a(Estado::Avaria);
    }

    pub fn vista(&self) -> Vista {
        let parada = self.parada();
        let mut v = ver(&tranca(&self.estado), Instant::now(), parada);
        v.surdo = match *tranca(&self.falhas) {
            Some((n, f)) if n >= SURDO => Some(match f {
                Falha::Microfone => "microfone",
                Falha::Reconhecimento => "reconhecimento",
            }),
            _ => None,
        };
        v
    }

    /// Lê a escolha guardada na pasta dos modelos.
    fn lembra(&self, pasta: &Path) {
        let f = self.ficheiro.get_or_init(|| pasta.join(PARADA));
        *tranca(&self.parada) = f.is_file();
    }

    fn parada(&self) -> bool {
        *tranca(&self.parada)
    }

    /// Os botões "Parar" (`false`) e "Descarregar" (`true`) da janela. O que já desceu fica guardado, e a
    /// escolha também: quem parou não volta a descarregar por reabrir a app.
    pub fn descarregar(&self, quer: bool) -> std::io::Result<()> {
        *tranca(&self.parada) = !quer;
        self.mudou.notify_all();
        let Some(f) = self.ficheiro.get() else {
            return Ok(());
        };
        if !quer {
            if let Some(d) = f.parent() {
                std::fs::create_dir_all(d)?;
            }
            return std::fs::write(f, "");
        }
        match std::fs::remove_file(f) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
            _ => Ok(()),
        }
    }

    /// Espera até o piloto voltar a querer a descarga.
    fn espera_que_queira(&self) {
        let g = tranca(&self.parada);
        drop(self.mudou.wait_while(g, |parada| *parada));
    }

    /// Espera este tempo, ou menos se o piloto mandar parar.
    fn espera(&self, tempo: Duration) {
        let g = tranca(&self.parada);
        drop(self.mudou.wait_timeout_while(g, tempo, |parada| !*parada));
    }

    /// Percebeu-se o que ele disse.
    pub fn ouviu(&self) {
        *tranca(&self.falhas) = None;
    }

    /// Ele segurou o botão, falou, e não se soube o que disse.
    pub fn nao_ouviu(&self, f: Falha) {
        let mut g = tranca(&self.falhas);
        *g = Some((g.map_or(0, |(n, _)| n).saturating_add(1), f));
    }
}

fn ver(e: &Estado, agora: Instant, parada: bool) -> Vista {
    let mut v = Vista {
        id: "conferir",
        pct: 0,
        mb: (MODEL.bytes + 500_000) / 1_000_000,
        erro: None,
        precisa_mb: None,
        minutos: None,
        surdo: None,
    };
    match e {
        Estado::AConferir => {}
        // Vê-se logo ao carregar no botão, mesmo que a thread ainda esteja à espera da rede.
        Estado::ADescarregar(_) | Estado::Falhou { .. } if parada => v.id = "parada",
        Estado::Parada => v.id = "parada",
        Estado::ADescarregar(b) => {
            v.id = "descarregar";
            v.pct = b * 100 / MODEL.bytes;
        }
        Estado::Falhou { erro, ate } => {
            v.id = "falhou";
            v.erro = Some(erro.id());
            if let DownloadError::NoSpace { needed } = erro {
                v.precisa_mb = Some(needed.div_ceil(1_000_000));
            }
            let falta = ate.saturating_duration_since(agora).as_secs();
            v.minutos = Some(falta.div_ceil(60).max(1));
        }
        Estado::SemProcessador => v.id = "processador",
        Estado::Avaria => v.id = "avaria",
        Estado::Pronto => v.id = "pronto",
    }
    v
}

/// O que a descarga conta e pergunta.
struct Vigia<'a> {
    agent: &'a Agent,
    pasta: &'a Path,
    /// Bytes que havia quando esta tentativa começou, e agora.
    inicio: Option<u64>,
    agora: u64,
    /// O jogo está ligado (vê-se uma vez por segundo, para não estorvar a telemetria).
    jogo: (Instant, bool),
}

impl Vigia<'_> {
    /// Desceu alguma coisa nesta tentativa.
    fn avancou(&self) -> bool {
        self.inicio.is_some_and(|i| self.agora > i)
    }
}

impl Watch for Vigia<'_> {
    fn progress(&mut self, bytes: u64) {
        self.inicio.get_or_insert(bytes);
        self.agora = bytes;
        self.agent.ouvido().passa_a(Estado::ADescarregar(bytes));
    }

    fn free_bytes(&mut self) -> Option<u64> {
        const GB: f64 = 1024.0 * 1024.0 * 1024.0;
        let (_, _, disco) = drivingai_syscheck::pc_basico(self.pasta);
        disco.map(|gb| (gb * GB) as u64)
    }

    fn max_rate(&mut self) -> Option<u64> {
        if self.jogo.0.elapsed() >= Duration::from_secs(1) {
            self.jogo = (Instant::now(), a_correr(self.agent.telemetry_age()));
        }
        self.jogo.1.then_some(RITMO_COM_JOGO)
    }

    fn stop(&mut self) -> bool {
        self.agent.ouvido().parada()
    }
}

/// O último pacote do jogo chegou há pouco.
fn a_correr(ultimo: Option<Duration>) -> bool {
    ultimo.is_some_and(|t| t < LARGAR)
}

/// Quantas falhas seguidas contam depois de mais uma: uma ligação que vai avançando aos bocados
/// recomeça a conta.
fn falhas(antes: u32, erro: &DownloadError, avancou: bool) -> u32 {
    if avancou && matches!(erro, DownloadError::Network(_)) {
        1
    } else {
        antes + 1
    }
}

/// Deixa o ouvido pronto e devolve-o (`None`: não funciona neste PC). Bloqueia, talvez horas:
/// chamar numa thread à parte.
pub fn preparar(agent: &Agent, pasta: &Path, lingua: &str) -> Option<Listener> {
    let (log, estado) = (agent.registo(), agent.ouvido());
    if !drivingai_stt::cpu::supported() {
        log.warn(
            "microfone",
            "este processador não tem as instruções AVX2: os pedidos por voz ficam desligados",
        );
        estado.passa_a(Estado::SemProcessador);
        return None;
    }
    // O outro processo é este programa. Sem se saber onde está, não há quem ouça.
    let exe = std::env::current_exe()
        .map_err(|e| {
            log.warn("microfone", format!("não sei onde está a app: {e}"));
            estado.avariou();
        })
        .ok()?;
    estado.lembra(pasta);
    let modelo = model::installed(pasta, &MODEL).unwrap_or_else(|| descarregar(agent, pasta));
    if model::remove_old(pasta, &modelo) {
        log.info("microfone", "apaguei o que havia de modelos de voz antigos");
    }
    let l = Listener::new(
        modelo,
        Launch {
            exe,
            args: vec![ARG.into()],
        },
        lingua,
    );
    estado.passa_a(Estado::Pronto);
    log.info(
        "microfone",
        "reconhecimento de voz pronto (no PC, sem cloud)",
    );
    Some(l)
}

/// Descarrega o modelo, as vezes que forem precisas e quando o piloto quiser.
fn descarregar(agent: &Agent, pasta: &Path) -> Verified {
    let (log, estado) = (agent.registo(), agent.ouvido());
    let mut seguidas = 0;
    loop {
        if estado.parada() {
            estado.passa_a(Estado::Parada);
            log.info("microfone", "descarga do modelo de voz parada pelo piloto");
            estado.espera_que_queira();
            estado.passa_a(Estado::AConferir);
            seguidas = 0;
        }
        let mut vigia = Vigia {
            agent,
            pasta,
            inicio: None,
            agora: 0,
            jogo: (Instant::now(), a_correr(agent.telemetry_age())),
        };
        let erro = match model::download(pasta, &MODEL, &mut Https::new(), &mut vigia) {
            Ok(m) => return m,
            Err(DownloadError::Stopped) => continue,
            Err(e) => e,
        };
        seguidas = falhas(seguidas, &erro, vigia.avancou());
        let espera = erro.retry_after(seguidas);
        log.warn(
            "microfone",
            format!(
                "{erro}; tento outra vez daqui a {} min",
                espera.as_secs() / 60
            ),
        );
        estado.passa_a(Estado::Falhou {
            erro,
            ate: Instant::now() + espera,
        });
        estado.espera(espera);
    }
}

/// Quando é que o microfone fica preparado e o modelo carregado: com o jogo a enviar dados (uma corrida, mas
/// também um treino ou a qualificação) e até [`LARGAR`] depois, para nenhuma pergunta esperar por eles, e só
/// para quem fala com o engenheiro (o modelo, só com memória para isso).
#[derive(Debug, Default)]
pub struct Corrida {
    /// O piloto já falou desde que a app abriu.
    pub falou: bool,
    /// Há memória que chegue (visto uma vez por corrida).
    memoria: Option<bool>,
}

impl Corrida {
    /// Está a correr e pode falar com o engenheiro: o microfone fica preparado (sem ouvir). `ultimo`: há
    /// quanto tempo chegou o último pacote do jogo. `botao`: há um botão do volante escolhido e ligado.
    pub fn usa_a_voz(&self, ultimo: Option<Duration>, botao: bool) -> bool {
        a_correr(ultimo) && (botao || self.falou)
    }

    /// O modelo fica carregado. `livre`: quanta memória há livre.
    pub fn carregar(
        &mut self,
        ultimo: Option<Duration>,
        botao: bool,
        livre: impl FnOnce() -> Option<u64>,
    ) -> bool {
        if !a_correr(ultimo) {
            self.memoria = None;
            return false;
        }
        self.usa_a_voz(ultimo, botao)
            && *self
                .memoria
                .get_or_insert_with(|| livre().is_none_or(|b| b >= MEMORIA_LIVRE))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_janela_ve_o_progresso_e_o_que_correu_mal() {
        let agora = Instant::now();
        let v = |e| ver(&e, agora, false);
        assert_eq!(v(Estado::default()).id, "conferir");
        let d = v(Estado::ADescarregar(165_858_493));
        assert_eq!((d.id, d.pct, d.mb), ("descarregar", 40, 415));
        // Só diz 100 % quando já cá está tudo.
        assert_eq!(v(Estado::ADescarregar(MODEL.bytes - 1)).pct, 99);
        assert_eq!(v(Estado::ADescarregar(MODEL.bytes)).pct, 100);
        let falhou = |erro, segundos| {
            let f = v(Estado::Falhou {
                erro,
                ate: agora + Duration::from_secs(segundos),
            });
            assert_eq!(f.id, "falhou");
            (f.erro.unwrap(), f.precisa_mb, f.minutos.unwrap())
        };
        assert_eq!(
            falhou(DownloadError::Network("x".into()), 61),
            ("ligacao", None, 2)
        );
        // O servidor não deixou: não se manda ninguém ver a internet.
        assert_eq!(falhou(DownloadError::Busy, 0), ("servidor", None, 1));
        let erro = DownloadError::Server("o servidor respondeu 503".into());
        assert_eq!(falhou(erro, 60), ("servidor", None, 1));
        let espaco = DownloadError::NoSpace {
            needed: 614_646_232,
        };
        assert_eq!(falhou(espaco, 300), ("espaco", Some(615), 5));
        assert_eq!(v(Estado::SemProcessador).id, "processador");
        assert_eq!(v(Estado::Avaria).id, "avaria");
        assert_eq!(v(Estado::Pronto).id, "pronto");
        // Mandou parar: vê-se logo, e só enquanto há alguma coisa para descarregar.
        let p = |e| ver(&e, agora, true).id;
        assert_eq!(p(Estado::ADescarregar(1)), "parada");
        let erro = DownloadError::Busy;
        assert_eq!(p(Estado::Falhou { erro, ate: agora }), "parada");
        assert_eq!(p(Estado::Parada), "parada");
        assert_eq!(p(Estado::AConferir), "conferir");
        assert_eq!(p(Estado::Pronto), "pronto");
    }

    /// O que se diz a quem fala sem ser ouvido: a razão certa, e a percentagem que falta mesmo.
    #[test]
    fn diz_porque_e_que_ainda_nao_o_ouve() {
        let agora = Instant::now();
        let p = |e| ver(&e, agora, false).porque().map(|p| (p.id, p.falta));
        assert_eq!(p(Estado::Pronto), None);
        assert_eq!(p(Estado::AConferir).unwrap().0, "conferir");
        // Anda com a descarga, e nunca diz que falta 0 % antes de acabar.
        let desceu = |b| p(Estado::ADescarregar(b)).unwrap();
        assert_eq!(desceu(0), ("descarregar", 100));
        assert_eq!(desceu(MODEL.bytes * 2 / 5 + 1), ("descarregar", 60));
        assert_eq!(desceu(MODEL.bytes / 2), ("descarregar", 50));
        assert_eq!(desceu(MODEL.bytes - 1), ("descarregar", 1));
        // Já cá está tudo: só falta conferir.
        assert_eq!(desceu(MODEL.bytes).0, "conferir");
        for (erro, id) in [
            (DownloadError::Network(String::new()), "ligacao"),
            (DownloadError::Busy, "servidor"),
            (DownloadError::Server(String::new()), "servidor"),
            (DownloadError::NoSpace { needed: 1 }, "espaco"),
            (DownloadError::Disk(String::new()), "disco"),
            (DownloadError::Wrong { resumed: false }, "ficheiro"),
        ] {
            assert_eq!(p(Estado::Falhou { erro, ate: agora }).unwrap().0, id);
        }
        let erro = DownloadError::NoSpace {
            needed: 614_646_232,
        };
        let espaco = ver(&Estado::Falhou { erro, ate: agora }, agora, false).porque();
        assert_eq!(espaco.unwrap().mb, 615);
        assert_eq!(p(Estado::Parada).unwrap().0, "parada");
        let parou = ver(&Estado::ADescarregar(1), agora, true).porque();
        assert_eq!(parou.unwrap().id, "parada");
        assert_eq!(p(Estado::SemProcessador).unwrap().0, "processador");
        assert_eq!(p(Estado::Avaria).unwrap().0, "avaria");
    }

    #[test]
    fn quem_para_a_descarga_nao_a_volta_a_ter_por_reabrir_a_app() {
        let pasta = std::env::temp_dir().join(format!("lapsmate-parada-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&pasta);
        let abre = || {
            let o = Ouvido::default();
            o.lembra(&pasta);
            o
        };
        let o = abre();
        assert!(!o.parada());
        o.descarregar(false).unwrap();
        assert!(o.parada() && abre().parada());
        // Parada, não fica à espera da próxima tentativa.
        let t = Instant::now();
        o.espera(Duration::from_secs(30));
        assert!(t.elapsed() < Duration::from_secs(5));
        // Quem estava à espera que ele quisesse continua logo.
        std::thread::scope(|s| {
            let espera = s.spawn(|| o.espera_que_queira());
            std::thread::sleep(Duration::from_millis(50));
            assert!(!espera.is_finished());
            o.descarregar(true).unwrap();
            espera.join().unwrap();
        });
        assert!(!o.parada() && !abre().parada());
        // Carregar duas vezes não é um erro.
        o.descarregar(true).unwrap();
        o.espera(Duration::from_millis(1));
        let _ = std::fs::remove_dir_all(&pasta);
    }

    #[test]
    fn a_janela_avisa_quem_fala_e_nao_e_ouvido() {
        let o = Ouvido::default();
        let surdo = |vezes: &[Falha]| {
            vezes.iter().for_each(|&f| o.nao_ouviu(f));
            o.vista().surdo
        };
        use Falha::{Microfone, Reconhecimento};
        assert_eq!(surdo(&[Microfone, Microfone]), None);
        assert_eq!(surdo(&[Microfone]), Some("microfone"));
        assert_eq!(surdo(&[Reconhecimento]), Some("reconhecimento"));
        // Percebeu-se uma vez: o aviso sai e a conta recomeça.
        o.ouviu();
        assert_eq!(surdo(&[]), None);
        assert_eq!(surdo(&[Reconhecimento, Reconhecimento]), None);
        assert_eq!(surdo(&[Reconhecimento]), Some("reconhecimento"));
    }

    /// Cada estado e cada erro têm uma frase nas 4 línguas, com os números que dizem.
    #[test]
    fn a_janela_tem_os_textos_do_ouvido() {
        let js = include_str!("../ui/app.js");
        let textos = include_str!("../ui/textos.js");
        let erros = [
            DownloadError::Network(String::new()),
            DownloadError::Busy,
            DownloadError::NoSpace { needed: 1 },
            DownloadError::Disk(String::new()),
            DownloadError::Wrong { resumed: false },
        ]
        .map(|e| format!("erro.{}", e.id()));
        let numeros = |chave: &str| -> &[&str] {
            match chave {
                "descarregar" => &["{pct}", "{mb}"],
                "erro.espaco" | "parada" | "memoria" => &["{mb}"],
                "tentar" => &["{min}"],
                _ => &[],
            }
        };
        let fixas = [
            "conferir",
            "descarregar",
            "devagar",
            "processador",
            "avaria",
            "tentar",
            "parada",
            "parar",
            "baixar",
            "surdo.microfone",
            "surdo.reconhecimento",
            "memoria",
        ];
        for chave in fixas.into_iter().chain(erros.iter().map(String::as_str)) {
            let linhas: Vec<_> = textos
                .lines()
                .filter(|l| l.contains(&format!("\"ouvido.{chave}\": \"")))
                .collect();
            assert_eq!(linhas.len(), 4, "{chave}");
            for l in linhas {
                assert!(!l.contains("\": \"\""), "{chave} vazio");
                for n in numeros(chave) {
                    assert!(l.contains(n), "{chave}: falta {n}");
                }
            }
        }
        // O porquê, no cimo da janela e no ecrã ao vivo.
        let vivo = include_str!("../../crates/live/assets/textos.js");
        let outros = ["conferir", "descarregar", "parada", "processador", "avaria"];
        let erros = erros.iter().map(|e| e.trim_start_matches("erro."));
        for id in outros.into_iter().chain(erros) {
            for t in [textos, vivo] {
                let linhas = t.lines();
                let frases: Vec<_> = linhas
                    .filter(|l| l.contains(&format!("\"aviso.ouvido.{id}\": \"")))
                    .collect();
                assert_eq!(frases.len(), 4, "{id}");
                let numero = match id {
                    "descarregar" => "{falta}",
                    "espaco" => "{mb}",
                    _ => "",
                };
                assert!(frases.iter().all(|l| l.contains(numero)), "{id}");
            }
        }
        assert!(js.contains("\"aviso.ouvido.\" + s.sem_ouvido.id"));
        assert!(js.contains("\"ouvido.erro.\" + o.erro"));
        assert!(js.contains("\"ouvido.surdo.\" + o.surdo"));
    }

    /// O modelo tem 415 MB: ao desinstalar sai com a app, mas uma atualização não o deita fora.
    #[test]
    fn desinstalar_apaga_o_modelo() {
        let conf: serde_json::Value =
            serde_json::from_str(include_str!("../tauri.conf.json")).unwrap();
        let hooks = conf["bundle"]["windows"]["nsis"]["installerHooks"].as_str();
        assert_eq!(hooks, Some("windows/desinstalar.nsh"));
        let nsh = include_str!("../windows/desinstalar.nsh");
        let faz: Vec<_> = nsh.lines().map(str::trim).collect();
        let onde = |l: &str| faz.iter().position(|x| *x == l).expect(l);
        // A pasta é a que a app usa (`data_dir` e `modelos`), e só essa vai com tudo o que tem.
        let apaga = onde(r#"RMDir /r "$LOCALAPPDATA\LapsMate\modelos""#);
        assert_eq!(nsh.matches("/r ").count(), 1);
        assert!(onde("!macro NSIS_HOOK_POSTUNINSTALL") < apaga);
        assert!(onde("${If} $UpdateMode <> 1") < apaga);
        assert!(onde("${AndIf} $EXEDIR != $INSTDIR") < apaga);
        assert!(apaga < onde("${EndIf}"));
        assert!(nsh.is_ascii());
    }

    #[test]
    fn uma_ligacao_que_avanca_recomeca_a_conta_das_falhas() {
        let rede = DownloadError::Network(String::new());
        assert_eq!(falhas(0, &rede, false), 1);
        assert_eq!(falhas(3, &rede, false), 4);
        assert_eq!(falhas(3, &rede, true), 1);
        // Descer tudo para depois não servir não é avançar.
        assert_eq!(falhas(3, &DownloadError::Wrong { resumed: true }, true), 4);
        assert_eq!(falhas(3, &DownloadError::Busy, true), 4);
    }

    #[test]
    fn o_modelo_so_fica_carregado_em_corrida_e_para_quem_fala() {
        let agora = Some(Duration::ZERO);
        let muita = || Some(8_000_000_000);
        let mut c = Corrida::default();
        // Sem jogo, ou sem sinal de que o piloto fale com o engenheiro.
        assert!(!c.carregar(None, true, muita));
        assert!(!c.carregar(agora, false, muita));
        assert!(c.carregar(agora, true, muita));
        c.falou = true;
        assert!(c.carregar(agora, false, muita));
        // Uma pausa curta não o tira da memória; passado um minuto, sai.
        assert!(c.carregar(Some(Duration::from_secs(59)), false, muita));
        assert!(!c.carregar(Some(LARGAR), false, muita));
        // Pouca memória: vê-se uma vez por corrida.
        assert!(!c.carregar(agora, true, || Some(1_000_000_000)));
        assert!(!c.carregar(agora, true, || panic!("já se viu")));
        c.carregar(None, true, muita);
        assert!(c.carregar(agora, true, muita));
        // Sem se saber, carrega (como antes).
        assert!(Corrida::default().carregar(agora, true, || None));
    }

    /// O microfone segue a mesma regra, e não depende da memória que houver.
    #[test]
    fn o_microfone_so_fica_preparado_em_corrida_e_para_quem_fala() {
        let agora = Some(Duration::ZERO);
        let mut c = Corrida::default();
        assert!(!c.usa_a_voz(None, true));
        assert!(!c.usa_a_voz(agora, false));
        assert!(!c.carregar(agora, true, || Some(1_000_000_000)));
        assert!(c.usa_a_voz(agora, true));
        c.falou = true;
        assert!(c.usa_a_voz(agora, false));
        assert!(c.usa_a_voz(Some(Duration::from_secs(59)), false));
        assert!(!c.usa_a_voz(Some(LARGAR), true));
    }
}
