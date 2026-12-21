//! Atualizações a sério (passo 1.10): o atualizador do Tauri ligado aos Releases do GitHub
//! (`plugins.updater` em `tauri.conf.json`), com a assinatura verificada antes de instalar.
//!
//! A regra é a de `drivingai-update` (`.claude/skills/release-windows`): nunca atualiza
//! sozinha, nunca durante o jogo; avisa com o que mudou e [Atualizar agora] [Mais tarde].
//!
//! Sem chave pública no `tauri.conf.json` (ainda por gerar: passos em `docs/ESTADO.md`) não
//! pergunta nada à rede e a janela diz "atualizações automáticas por configurar".

use std::sync::{Arc, Mutex, MutexGuard};
use std::thread;
use std::time::{Duration, Instant};

use drivingai_update::{Available, Decision};
use tauri::{AppHandle, State};
use tauri_plugin_updater::{Update, UpdaterExt};

use crate::agent::Agent;

/// Primeira verificação depois de arrancar (o jogo e a voz primeiro) e depois a cada 6 h.
const PRIMEIRA: Duration = Duration::from_secs(2 * 60);
const INTERVALO: Duration = Duration::from_secs(6 * 3600);
/// Limites de tempo: a pergunta ao servidor e a descarga do instalador (ligações penduradas
/// não deixam o cartão preso em "a instalar" nem param as verificações).
const TEMPO_VERIFICAR: Duration = Duration::from_secs(30);
const TEMPO_DESCARREGAR: Duration = Duration::from_secs(15 * 60);

/// A versão desta app.
const VERSAO: &str = env!("CARGO_PKG_VERSION");

#[derive(Default)]
struct Interno {
    /// A versão nova encontrada (o que o servidor diz e o pacote para instalar).
    nova: Option<(Available, Update)>,
    /// Quando o piloto carregou em "Mais tarde".
    adiada_em: Option<Instant>,
    a_instalar: bool,
    /// A última instalação desta versão falhou (a app continua na versão que tem).
    falhou: bool,
}

pub struct Atualizacoes {
    log: Arc<drivingai_diag::Log>,
    agent: Arc<Agent>,
    estado: Mutex<Interno>,
}

/// O que a janela mostra.
#[derive(serde::Serialize)]
pub struct Vista {
    /// Há chave pública: as atualizações automáticas estão ligadas.
    configurada: bool,
    /// A versão instalada.
    atual: &'static str,
    /// "nada", "jogo" (há versão nova, mas está a jogar), "adiada", "perguntar" ou
    /// "a_instalar".
    estado: &'static str,
    /// A versão nova (vazio em "nada").
    versao: String,
    /// O que mudou (só em "perguntar").
    notas: String,
    seguranca: bool,
    /// A última tentativa de instalar esta versão falhou.
    falhou: bool,
}

impl Atualizacoes {
    pub fn new(log: Arc<drivingai_diag::Log>, agent: Arc<Agent>) -> Arc<Self> {
        Arc::new(Self {
            log,
            agent,
            estado: Mutex::new(Interno::default()),
        })
    }

    fn interno(&self) -> MutexGuard<'_, Interno> {
        self.estado.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Há telemetria a chegar (sessão de jogo ativa): nada de avisos nem instalações.
    fn a_jogar(&self) -> bool {
        self.agent.status().jogo_ligado
    }

    /// A regra (`drivingai_update::decide`) para o que está guardado agora.
    fn decidir(i: &Interno, a_jogar: bool) -> Decision {
        drivingai_update::decide(
            VERSAO,
            i.nova.as_ref().map(|(a, _)| a),
            a_jogar,
            i.adiada_em.map(|t| t.elapsed()),
        )
    }

    fn vista(&self, configurada: bool) -> Vista {
        // Antes do lock: o estado do agente tem o seu.
        let a_jogar = self.a_jogar();
        let i = self.interno();
        let versao = i
            .nova
            .as_ref()
            .map(|(a, _)| a.version.clone())
            .unwrap_or_default();
        let (estado, versao, notas, seguranca) = if i.a_instalar {
            ("a_instalar", versao, String::new(), false)
        } else {
            match Self::decidir(&i, a_jogar) {
                Decision::Nothing => ("nada", String::new(), String::new(), false),
                Decision::HoldWhilePlaying => ("jogo", versao, String::new(), false),
                Decision::Snoozed => ("adiada", versao, String::new(), false),
                Decision::Ask {
                    version,
                    notes,
                    security,
                } => ("perguntar", version, notes, security),
            }
        };
        Vista {
            configurada,
            atual: VERSAO,
            falhou: i.falhou && estado != "nada",
            estado,
            versao,
            notas,
            seguranca,
        }
    }
}

/// Há chave pública no `tauri.conf.json` (`plugins.updater.pubkey`)?
pub fn configurada(app: &AppHandle) -> bool {
    app.config()
        .plugins
        .0
        .get("updater")
        .and_then(|u| u.get("pubkey"))
        .and_then(|k| k.as_str())
        .is_some_and(|k| !k.trim().is_empty())
}

/// O atualizador. Antes de o instalador fechar a app (no Windows corre e a app sai com
/// `exit(0)`, sem passar pelo `RunEvent::Exit`) guarda as voltas, as preferências e os
/// registos, e faz a limpeza do Tauri (ícone da bandeja, janelas), que este gancho substitui.
fn atualizador(
    app: &AppHandle,
    a: &Arc<Atualizacoes>,
) -> Result<tauri_plugin_updater::Updater, String> {
    let agent = a.agent.clone();
    let log = a.log.clone();
    let handle = app.clone();
    app.updater_builder()
        .timeout(TEMPO_VERIFICAR)
        .on_before_exit(move || {
            agent.flush_laps();
            agent.save_prefs_now();
            crate::voltas::esperar_fila(Duration::from_millis(800));
            log.info("app", "saída para instalar a versão nova");
            let _ = log.flush_to_disk(&crate::data_dir());
            handle.cleanup_before_exit();
        })
        .build()
        .map_err(|e| e.to_string())
}

/// Pergunta aos Releases se há versão nova e guarda-a (sem mostrar nada: a janela decide).
async fn verificar(app: &AppHandle, a: &Arc<Atualizacoes>) {
    let r = match atualizador(app, a) {
        Ok(u) => u.check().await.map_err(|e| e.to_string()),
        Err(e) => Err(e),
    };
    match r {
        Ok(Some(u)) => {
            let disponivel = Available {
                version: u.version.clone(),
                notes: u.body.clone().unwrap_or_default(),
                security: u
                    .raw_json
                    .get("seguranca")
                    .and_then(|s| s.as_bool())
                    .unwrap_or(false),
            };
            let mut i = a.interno();
            if i.a_instalar {
                return;
            }
            let outra = i
                .nova
                .as_ref()
                .is_none_or(|(v, _)| v.version != disponivel.version);
            if outra {
                a.log.info(
                    "atualizacoes",
                    format!("versão nova: {}", disponivel.version),
                );
                // Uma versão diferente volta a perguntar (o "Mais tarde" era para a outra).
                i.adiada_em = None;
                i.falhou = false;
            }
            i.nova = Some((disponivel, u));
        }
        Ok(None) => {
            let mut i = a.interno();
            if !i.a_instalar {
                i.nova = None;
                i.falhou = false;
            }
        }
        // Sem rede, servidor em baixo, ou resposta estranha: tenta na próxima.
        Err(e) => a
            .log
            .info("atualizacoes", format!("não consegui verificar: {e}")),
    }
}

/// Verifica pouco depois de arrancar e depois a cada 6 h, numa thread à parte. Sem chave
/// pública não arranca (não pergunta nada à rede).
pub fn iniciar(app: &AppHandle, a: Arc<Atualizacoes>) {
    if !configurada(app) {
        a.log
            .info("atualizacoes", "atualizações automáticas por configurar");
        return;
    }
    let app = app.clone();
    let l = a.log.clone();
    let spawned = thread::Builder::new()
        .name("atualizacoes".into())
        .spawn(move || {
            let mut espera = PRIMEIRA;
            loop {
                thread::sleep(espera);
                espera = INTERVALO;
                tauri::async_runtime::block_on(verificar(&app, &a));
            }
        });
    if let Err(e) = spawned {
        l.warn("atualizacoes", format!("a verificação não arrancou: {e}"));
    }
}

#[tauri::command]
pub fn atualizacao_estado(app: AppHandle, a: State<'_, Arc<Atualizacoes>>) -> Vista {
    a.vista(configurada(&app))
}

/// "Mais tarde": o aviso volta daqui a 24 h (1 h numa correção de segurança).
#[tauri::command]
pub fn atualizacao_mais_tarde(app: AppHandle, a: State<'_, Arc<Atualizacoes>>) -> Vista {
    a.interno().adiada_em = Some(Instant::now());
    a.vista(configurada(&app))
}

/// "Atualizar agora": só quando a regra pergunta (versão nova, sem jogo, sem "Mais tarde").
/// Descarrega, verifica a assinatura e, se o jogo continuar parado, instala (o instalador
/// reinicia a app). Se o jogo arrancar entretanto, não instala e volta a perguntar depois.
/// Se falhar, a app fica na versão que tem.
#[tauri::command]
pub fn atualizar_agora(app: AppHandle, a: State<'_, Arc<Atualizacoes>>) -> Result<Vista, String> {
    let a_jogar = a.a_jogar();
    if !drivingai_update::may_install(true, a_jogar) {
        return Err("jogo".into());
    }
    let mut update = {
        let mut i = a.interno();
        if i.a_instalar {
            drop(i);
            return Ok(a.vista(configurada(&app)));
        }
        if !matches!(Atualizacoes::decidir(&i, a_jogar), Decision::Ask { .. }) {
            return Err("nada".into());
        }
        let Some((_, u)) = i.nova.clone() else {
            return Err("nada".into());
        };
        i.a_instalar = true;
        i.falhou = false;
        u
    };
    update.timeout = Some(TEMPO_DESCARREGAR);
    let a2 = a.inner().clone();
    a.log.info(
        "atualizacoes",
        format!("a descarregar a versão {}", update.version),
    );
    tauri::async_runtime::spawn(async move {
        // A assinatura é verificada ao descarregar, antes de devolver o instalador.
        let r = match update.download(|_, _| {}, || {}).await {
            Ok(_) if a2.a_jogar() => {
                a2.log.info(
                    "atualizacoes",
                    "o jogo arrancou: a instalação fica para depois",
                );
                Ok(())
            }
            Ok(bytes) => update.install(bytes),
            Err(e) => Err(e),
        };
        let mut i = a2.interno();
        i.a_instalar = false;
        if let Err(e) = r {
            a2.log
                .warn("atualizacoes", format!("a instalação falhou: {e}"));
            i.falhou = true;
        }
    });
    Ok(a.vista(configurada(&app)))
}
