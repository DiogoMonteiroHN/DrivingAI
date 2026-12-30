//! LapsMate — janela pequena + ícone na bandeja (passo 10).
//!
//! A janela mostra o estado (jogo ligado, volta, alvo, última mensagem do rádio), a voz
//! (velocidade e volume), o botão do volante, a verificação do sistema e o link para o
//! ecrã ao vivo. Fechar a janela esconde-a: o engenheiro continua na bandeja.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod agent;
mod alvo;
mod atualizacoes;
mod avaliacao;
mod clips;
mod concorrentes;
mod conta;
mod desafio_semanal;
mod desafios;
mod duelo;
mod formato;
mod ouvido;
mod paragem;
mod preferencias;
mod sobre;
mod sombra;
mod volante;
mod voltas;
mod voz_cloud;

use std::path::PathBuf;
use std::sync::{Arc, mpsc};
use std::thread;
use std::time::Duration;

use tauri::menu::{Menu, MenuItem};
use tauri::tray::TrayIconBuilder;
use tauri::{Manager, RunEvent, State, WindowEvent};
use tauri_plugin_opener::OpenerExt;

use agent::{Agent, Status};

/// Pasta dos dados da app (registos, relatórios, id anónimo do PC).
fn data_dir() -> PathBuf {
    std::env::var_os("LOCALAPPDATA")
        .map(|d| PathBuf::from(d).join("LapsMate"))
        .or_else(|| {
            std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share/lapsmate"))
        })
        .unwrap_or_else(|| PathBuf::from("lapsmate-dados"))
}

// Línguas da app e da voz: as ativas do registo (`agent/voice/locales.yaml`), geradas por
// `scripts/linguas-app.py`.
use drivingai_cloud::linguas::LINGUAS;

/// A língua guardada (`lingua.txt`: "pt-BR", ou "auto pt-BR" quando veio do Windows).
/// Sem ficheiro: PT-PT, automática. Um ficheiro estranho nunca impede a app de arrancar.
fn lingua_guardada() -> (&'static str, bool) {
    let t = std::fs::read_to_string(data_dir().join("lingua.txt")).unwrap_or_default();
    let auto = t.trim_start().starts_with("auto") || t.trim().is_empty();
    let l = t.split_whitespace().last().unwrap_or("");
    (
        LINGUAS.into_iter().find(|x| *x == l).unwrap_or("pt-PT"),
        auto,
    )
}

/// A língua da voz: a escolhida, se a biblioteca gravada dela está instalada; senão PT-PT.
/// Em pista, o motor escreve em português: PT-BR lê o mesmo texto com a voz do Brasil; ES e
/// EN dizem só os pedaços gravados na sua língua (o resto fica por dizer; ver `agent.rs`,
/// `voz_le_pt`). O resumo, o desafio e o plano de corrida escrevem-se na língua da voz.
fn lingua_da_voz(escolhida: &'static str) -> &'static str {
    let Some(dir) = voice_dir(escolhida).filter(|_| LINGUAS.contains(&escolhida)) else {
        return "pt-PT";
    };
    // ES e EN dependem da biblioteca gravada (sem ela ficariam mudos): tem de carregar e ser
    // da língua pedida; senão PT-PT.
    if drivingai_voice::reads_portuguese_text(escolhida)
        || drivingai_voice::Library::load(&dir)
            .is_ok_and(|l| l.language().eq_ignore_ascii_case(escolhida) && !l.is_empty())
    {
        escolhida
    } else {
        "pt-PT"
    }
}

/// Pasta da biblioteca de voz: ao lado do executável (instalador) ou nos dados da app.
fn voice_dir(lang: &str) -> Option<PathBuf> {
    let beside_exe = std::env::current_exe()
        .ok()
        .and_then(|e| e.parent().map(|d| d.join("voice").join(lang)));
    [beside_exe, Some(data_dir().join("voice").join(lang))]
        .into_iter()
        .flatten()
        .find(|d| d.join("manifest.json").is_file())
}

/// A língua da app: a guardada, a da voz (a desta execução) e se é automática (do Windows).
#[derive(serde::Serialize)]
struct LinguaView {
    lingua: &'static str,
    voz: &'static str,
    auto: bool,
}

/// A língua com que a voz arrancou nesta execução.
static LINGUA_VOZ: std::sync::OnceLock<&'static str> = std::sync::OnceLock::new();

#[tauri::command]
fn lingua() -> LinguaView {
    let (l, auto) = lingua_guardada();
    LinguaView {
        lingua: l,
        voz: LINGUA_VOZ.get().copied().unwrap_or(l),
        auto,
    }
}

/// Guarda a língua (`auto`: a do Windows, que a janela deteta). A janela muda já; a voz do
/// engenheiro muda na próxima vez que a app abrir.
#[tauri::command]
fn definir_lingua(lingua: String, auto: bool) -> Result<LinguaView, String> {
    let l = LINGUAS
        .into_iter()
        .find(|x| *x == lingua)
        .ok_or("língua desconhecida")?;
    let texto = if auto {
        format!("auto {l}")
    } else {
        l.to_string()
    };
    let dir = data_dir();
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    std::fs::write(dir.join("lingua.txt"), texto).map_err(|e| e.to_string())?;
    Ok(self::lingua())
}

/// Propostas do engenheiro, aprendidas com o uso (ids: `calar:<tema>`, `devagar`).
#[tauri::command]
fn aprendizagem(agent: State<'_, Arc<Agent>>) -> Vec<String> {
    agent.suggestions()
}

/// Aceitar ou recusar uma proposta.
#[tauri::command]
fn responder_proposta(
    agent: State<'_, Arc<Agent>>,
    id: String,
    aceitar: bool,
) -> Result<Status, String> {
    if agent.answer_suggestion(&id, aceitar) {
        Ok(agent.status())
    } else {
        // A janela mostra o texto na língua dela (`aprender.jaNaoVale`).
        Err("proposta".into())
    }
}

/// Esquecer tudo o que o engenheiro aprendeu com o uso.
#[tauri::command]
fn esquecer_aprendizagem(agent: State<'_, Arc<Agent>>) {
    agent.forget_usage();
}

/// Apagar o que se mediu sem dizer, guardado só neste PC ([`sombra`]).
#[tauri::command]
fn apagar_medicoes(agent: State<'_, Arc<Agent>>) -> Result<(), String> {
    sombra::apagar_tudo(&pasta_sombra()).map_err(|e| {
        let aviso = format!("medições não apagadas: {e}");
        agent.registo().warn("sombra", aviso.clone());
        aviso
    })
}

/// Onde ficam as medições em sombra.
fn pasta_sombra() -> PathBuf {
    data_dir().join("sombra")
}

/// O engenheiro volta a falar de um tema calado (botão "Voltar a ligar"). O `id` vem da janela:
/// só vale se for um dos temas da lista fechada.
#[tauri::command]
fn ligar_tema(agent: State<'_, Arc<Agent>>, id: String) -> Result<Status, String> {
    if agent.unmute_topic(&id) {
        Ok(agent.status())
    } else {
        Err("Tema desconhecido.".into())
    }
}

/// Parar ou continuar a descarga do que é preciso para perceber os pedidos por voz.
#[tauri::command]
fn ouvido_descarregar(agent: State<'_, Arc<Agent>>, descarregar: bool) -> Status {
    if let Err(e) = agent.ouvido().descarregar(descarregar) {
        let aviso = format!("não guardei a escolha da descarga: {e}");
        agent.registo().warn("microfone", aviso);
    }
    agent.status()
}

#[tauri::command]
fn estado(agent: State<'_, Arc<Agent>>) -> Status {
    agent.status()
}

#[tauri::command]
fn definir_voz(agent: State<'_, Arc<Agent>>, velocidade: u8, volume: u8) -> Status {
    agent.set_voice(velocidade, volume);
    agent.status()
}

#[tauri::command]
fn definir_modo(agent: State<'_, Arc<Agent>>, modo: String) -> Result<Status, String> {
    if agent.set_mode(&modo) {
        Ok(agent.status())
    } else {
        Err("Modo desconhecido.".into())
    }
}

#[tauri::command]
fn definir_botao(agent: State<'_, Arc<Agent>>, acao: u8) -> Result<(), String> {
    if agent.set_talk_action(acao) {
        Ok(())
    } else {
        Err("A UDP Action tem de ser de 1 a 12.".into())
    }
}

/// Botão do volante para falar, em todos os jogos (`None`: nenhum).
#[tauri::command]
fn definir_botao_volante(
    agent: State<'_, Arc<Agent>>,
    botao: Option<volante::BotaoVolante>,
) -> Result<(), volante::Falha> {
    agent.set_wheel_button(botao.as_ref())
}

/// Espera (até 10 s) que o piloto carregue no botão do volante que quer usar. Não muda o
/// botão em uso: a janela guarda-o e chama `definir_botao_volante`.
#[tauri::command]
async fn escolher_botao_volante(
    agent: State<'_, Arc<Agent>>,
) -> Result<volante::BotaoVolante, volante::Falha> {
    let a = agent.inner().clone();
    tauri::async_runtime::spawn_blocking(move || a.choose_wheel_button())
        .await
        .map_err(|_| volante::Falha::parou())?
}

#[derive(serde::Serialize)]
struct CheckView {
    titulo: &'static str,
    estado: &'static str,
    detalhe: String,
    o_que_fazer: String,
}

/// Verificação do sistema (sem esperar pelo jogo: o agente já está a ouvir a porta).
#[tauri::command]
async fn verificar(agent: State<'_, Arc<Agent>>) -> Result<Vec<CheckView>, ()> {
    let voice = agent.voice_checks();
    let heard = agent.game_heard();
    let dir = data_dir();
    let checks = tauri::async_runtime::spawn_blocking(move || {
        drivingai_syscheck::run(&drivingai_syscheck::Options {
            // O agente já tem a porta, ou a janela diz que outra app a tem: não a voltar a pedir.
            telemetry_port: 0,
            wait_for_game: Duration::ZERO,
            live_port: 0,
            voice_dir: None,
            data_dir: &dir,
            cloud: None,
            game_heard: Some(heard),
        })
    })
    .await
    .unwrap_or_default();
    let mut out: Vec<CheckView> = checks
        .into_iter()
        // A saída de som vem do altifalante da app (voice_checks), que já a tem aberta.
        .filter(|c| !matches!(c.id, "udp" | "live" | "voice" | "audio"))
        .map(|c| CheckView {
            titulo: c.title,
            estado: c.status.label(),
            detalhe: c.detail,
            o_que_fazer: c.fix,
        })
        .collect();
    out.extend(
        voice
            .into_iter()
            .map(|(titulo, estado, detalhe, o_que_fazer)| CheckView {
                titulo,
                estado,
                detalhe,
                o_que_fazer,
            }),
    );
    Ok(out)
}

/// "Reportar problema": guarda o relatório (sem dados pessoais) para enviar mais tarde.
#[tauri::command]
fn reportar(rep: State<'_, Reporter>, descricao: String) -> Result<String, String> {
    let text: String = descricao.chars().take(2_000).collect();
    if text.trim().is_empty() {
        return Err("Escreve o que aconteceu.".into());
    }
    rep.log.info("app", "problema reportado pelo piloto");
    drivingai_diag::Report::new(
        &rep.pc,
        "reportado pelo piloto",
        "app",
        "relatório do piloto",
        &rep.log,
    )
    .with_description(&text)
    .save_pending(&data_dir().join("relatorios"))
    .map(|_| {
        // Acorda o envio; se já estiver acordado, este segue na mesma volta.
        match &rep.enviar_ja {
            // Cheio = já vai enviar; desligado = o envio parou: fica guardado.
            Some(tx) if !matches!(tx.try_send(()), Err(mpsc::TrySendError::Disconnected(_))) => {
                "Obrigado! O relatório segue para a nossa equipa assim que houver ligação.".into()
            }
            _ => "Obrigado! O relatório fica guardado e segue quando a ligação à cloud existir."
                .into(),
        }
    })
    .map_err(|e| format!("Não consegui guardar o relatório: {e}"))
}

/// O que o "Reportar problema" precisa.
struct Reporter {
    log: Arc<drivingai_diag::Log>,
    pc: String,
    /// Acorda o envio para a cloud (o relatório do piloto segue logo, se houver ligação).
    enviar_ja: Option<mpsc::SyncSender<()>>,
}

/// Entre voltas de envio, e o primeiro atraso depois de arrancar (o jogo e a voz primeiro).
const ENVIO_INTERVALO: Duration = Duration::from_secs(30 * 60);
const ENVIO_ARRANQUE: Duration = Duration::from_secs(60);

/// Envia os relatórios guardados para a cloud, numa thread à parte e com pouca pressa:
/// um minuto depois de arrancar, depois a cada 30 min, ou logo após "Reportar problema".
/// Sem cloud configurada (ainda não há servidor) não arranca.
fn start_report_sender(log: Arc<drivingai_diag::Log>) -> Option<mpsc::SyncSender<()>> {
    let Some(cfg) = drivingai_cloud::Config::from_build() else {
        log.info("cloud", "envio de relatórios por configurar");
        return None;
    };
    let (tx, rx) = mpsc::sync_channel::<()>(1);
    let l = log.clone();
    let spawned = thread::Builder::new()
        .name("relatorios".into())
        .spawn(move || {
            let corre = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                let https = drivingai_cloud::Https::default();
                let dir = data_dir().join("relatorios");
                let mut espera = ENVIO_ARRANQUE;
                loop {
                    match rx.recv_timeout(espera) {
                        Ok(()) | Err(mpsc::RecvTimeoutError::Timeout) => {}
                        Err(mpsc::RecvTimeoutError::Disconnected) => return,
                    }
                    espera = ENVIO_INTERVALO;
                    let r = drivingai_cloud::enviar_pendentes(
                        &dir,
                        &cfg,
                        &https,
                        None,
                        drivingai_cloud::MAX_POR_VEZ,
                    );
                    if r.enviados + r.recusados > 0 || r.adiado.is_some() {
                        l.info(
                            "cloud",
                            format!(
                                "relatórios: {} enviados, {} recusados{}",
                                r.enviados,
                                r.recusados,
                                r.adiado
                                    .map(|m| format!("; fica para depois ({m})"))
                                    .unwrap_or_default()
                            ),
                        );
                    }
                }
            }));
            if corre.is_err() {
                l.warn("cloud", "o envio de relatórios parou por um erro interno");
            }
        });
    match spawned {
        Ok(_) => Some(tx),
        Err(e) => {
            log.warn("cloud", format!("o envio de relatórios não arrancou: {e}"));
            None
        }
    }
}

/// Estado da conta (ligada, à espera do código, desligada).
#[tauri::command]
fn conta_estado(conta: State<'_, Arc<conta::Conta>>) -> conta::Vista {
    conta.vista()
}

/// Pede um código para ligar a app à conta e abre a página do site onde se escreve.
#[tauri::command]
async fn ligar_conta(
    app: tauri::AppHandle,
    conta: State<'_, Arc<conta::Conta>>,
) -> Result<conta::Vista, String> {
    let c = conta.inner().clone();
    let vista = tauri::async_runtime::spawn_blocking(move || c.ligar())
        .await
        .map_err(|_| "Erro interno.".to_string())??;
    let url = conta::pagina_ligar();
    if url.starts_with("https://") {
        let _ = app.opener().open_url(url, None::<&str>);
    }
    Ok(vista)
}

/// Cancela a espera ou esquece a conta neste PC.
#[tauri::command]
fn desligar_conta(conta: State<'_, Arc<conta::Conta>>) -> conta::Vista {
    conta.desligar()
}

#[tauri::command]
fn abrir_ecra(app: tauri::AppHandle, agent: State<'_, Arc<Agent>>) -> Result<(), String> {
    open_live(&app, &agent)
}

/// Abre o ecrã ao vivo no browser. Só o endereço do próprio PC (127.0.0.1).
fn open_live(app: &tauri::AppHandle, agent: &Agent) -> Result<(), String> {
    let url = agent.live_url().ok_or("O ecrã ao vivo não arrancou.")?;
    if !url.starts_with("http://127.0.0.1:") {
        return Err("Endereço inesperado.".into());
    }
    app.opener()
        .open_url(url, None::<&str>)
        .map_err(|e| e.to_string())
}

fn show_window(app: &tauri::AppHandle) {
    if let Some(w) = app.get_webview_window("principal") {
        let _ = w.show();
        let _ = w.unminimize();
        let _ = w.set_focus();
    }
}

#[tauri::command]
fn clips_estado(clips: State<'_, Arc<clips::Clips>>) -> clips::Vista {
    clips.vista()
}

#[tauri::command]
fn definir_clips(
    clips: State<'_, Arc<clips::Clips>>,
    ligado: bool,
    modo: String,
) -> Result<clips::Vista, String> {
    let modo = match modo.as_str() {
        "normal" => drivingai_clips::Modo::Normal,
        "leve" => drivingai_clips::Modo::Leve,
        _ => return Err("modo desconhecido".into()),
    };
    clips.definir(ligado, modo)
}

/// Abre a pasta dos clips no Explorador (só essa pasta, decidida do lado do Rust).
#[tauri::command]
fn abrir_pasta_clips(
    app: tauri::AppHandle,
    clips: State<'_, Arc<clips::Clips>>,
) -> Result<(), String> {
    let dir = clips.pasta();
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    app.opener()
        .open_path(dir.to_string_lossy(), None::<&str>)
        .map_err(|e| e.to_string())
}

fn main() {
    // Este mesmo programa, arrancado por ele próprio só para reconhecer a voz (ver `ouvido`): não
    // abre janela, registo nem portas.
    if std::env::args_os().nth(1).is_some_and(|a| a == ouvido::ARG) {
        drivingai_stt::helper::serve();
        return;
    }
    // Antes de tudo: os relatórios e os pedidos à cloud dizem a versão da app.
    drivingai_diag::set_app_version(env!("CARGO_PKG_VERSION"));
    drivingai_cloud::definir_versao(env!("CARGO_PKG_VERSION"));
    let dir = data_dir();
    let log = Arc::new(drivingai_diag::Log::new());
    let pc = drivingai_diag::pc_id(&dir).unwrap_or_else(|_| drivingai_diag::random_id());
    drivingai_diag::install_panic_hook(log.clone(), dir, pc.clone());
    let reporter = Reporter {
        log: log.clone(),
        pc,
        enviar_ja: start_report_sender(log.clone()),
    };
    log.info(
        "app",
        format!("arranque (versão {})", env!("CARGO_PKG_VERSION")),
    );
    let conta = conta::Conta::new(log.clone());
    let lingua_voz = lingua_da_voz(lingua_guardada().0);
    let _ = LINGUA_VOZ.set(lingua_voz);
    let agent = Agent::start(
        log.clone(),
        voice_dir(lingua_voz),
        lingua_voz,
        Some(data_dir().join("preferencias.txt")),
        conta.clone(),
    );
    if let Some(tx) = voltas::iniciar(log.clone(), conta.clone()) {
        agent.set_lap_sink(tx);
    }
    if let Some(tx) = sombra::iniciar(log.clone(), pasta_sombra()) {
        agent.set_shadow_sink(tx);
    }
    preferencias::iniciar(log.clone(), conta.clone(), agent.clone());
    desafios::iniciar(log.clone(), conta.clone(), agent.clone());
    duelo::iniciar(log.clone(), conta.clone(), agent.clone());
    alvo::iniciar(log.clone(), conta.clone(), agent.clone());
    concorrentes::iniciar(log.clone(), conta.clone(), agent.clone());
    let clips = clips::iniciar(log.clone(), data_dir(), agent.clone(), conta.clone());
    agent.set_clips(clips.clone());

    let atualizacoes = atualizacoes::Atualizacoes::new(log.clone(), agent.clone());

    let result = tauri::Builder::default()
        // Uma só cópia: abrir de novo mostra a janela que já existe (uma porta UDP, um ícone).
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            show_window(app);
        }))
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .manage(agent)
        .manage(reporter)
        .manage(conta)
        .manage(clips)
        .manage(atualizacoes)
        .invoke_handler(tauri::generate_handler![
            estado,
            definir_voz,
            definir_modo,
            definir_botao,
            definir_botao_volante,
            escolher_botao_volante,
            verificar,
            reportar,
            conta_estado,
            ligar_conta,
            desligar_conta,
            abrir_ecra,
            lingua,
            definir_lingua,
            aprendizagem,
            responder_proposta,
            ligar_tema,
            esquecer_aprendizagem,
            apagar_medicoes,
            ouvido_descarregar,
            clips_estado,
            definir_clips,
            abrir_pasta_clips,
            atualizacoes::atualizacao_estado,
            atualizacoes::atualizacao_mais_tarde,
            atualizacoes::atualizar_agora,
            atualizacoes::procurar_atualizacoes,
            avaliacao::avaliacao_pedir,
            avaliacao::avaliacao_adiar,
            avaliacao::avaliacao_abrir,
            sobre::sobre,
            sobre::licencas_lista,
            sobre::licenca_texto,
            sobre::abrir_site
        ])
        .setup(|app| {
            let abrir = MenuItem::with_id(app, "abrir", "Abrir o LapsMate", true, None::<&str>)?;
            let ecra = MenuItem::with_id(app, "ecra", "Ecrã ao vivo", true, None::<&str>)?;
            let sair = MenuItem::with_id(app, "sair", "Sair", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&abrir, &ecra, &sair])?;
            let mut tray = TrayIconBuilder::new()
                .tooltip("LapsMate — engenheiro de corrida")
                .menu(&menu)
                .on_menu_event(|app, event| match event.id.as_ref() {
                    "abrir" => show_window(app),
                    "ecra" => {
                        let agent = app.state::<Arc<Agent>>();
                        let _ = open_live(app, &agent);
                    }
                    "sair" => {
                        // Ao sair há um último envio (até 2,5 s): a janela fecha já.
                        if let Some(w) = app.get_webview_window("principal") {
                            let _ = w.hide();
                        }
                        app.exit(0);
                    }
                    _ => {}
                });
            if let Some(icon) = app.default_window_icon() {
                tray = tray.icon(icon.clone());
            }
            tray.build(app)?;
            let a = app
                .state::<Arc<atualizacoes::Atualizacoes>>()
                .inner()
                .clone();
            atualizacoes::iniciar(app.handle(), a);
            Ok(())
        })
        .on_window_event(|window, event| {
            // Fechar a janela só a esconde: o engenheiro continua a correr.
            if let WindowEvent::CloseRequested { api, .. } = event {
                api.prevent_close();
                let _ = window.hide();
            }
        })
        .build(tauri::generate_context!());
    match result {
        Ok(app) => {
            let log_exit = log.clone();
            let agent_exit = app.state::<Arc<Agent>>().inner().clone();
            app.run(move |app, event| {
                // Ao sair, guardar os registos desta sessão.
                if let RunEvent::Exit = event {
                    voltas::ao_sair(&agent_exit);
                    log_exit.info("app", "saída");
                    let _ = log_exit.flush_to_disk(&data_dir());
                    // Sai já: o que o Windows ainda mandasse à janela depois deste evento
                    // fazia o `tao` encravar ("cannot move state from Destroyed").
                    app.cleanup_before_exit();
                    std::process::exit(0);
                }
            });
        }
        Err(e) => {
            log.error("app", format!("a janela não abriu: {e}"));
            let _ = log.flush_to_disk(&data_dir());
        }
    }
}
