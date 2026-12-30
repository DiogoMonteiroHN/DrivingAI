//! O agente a correr dentro da app: ouve o jogo, corre o engenheiro e o ecrã ao vivo.
//!
//! Corre numa thread própria, independente da janela: fechar a janela não pára o
//! engenheiro (fica no ícone da bandeja). A janela só lê o estado e muda preferências.

use std::net::UdpSocket;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use drivingai_audio::{Speaker, Voice};
use drivingai_diag::Log;
use drivingai_engineer::speech::Recorded;
use drivingai_engineer::{Decision, DriverPrefs, DrivingMode, PttEvent, Topic, speech};
use drivingai_live::{
    Aviso as AvisoNoEcra, FormatoErrado, LiveConfig, LiveHub, LiveServer, SemOuvido,
};
use drivingai_pipeline::{CarroNaJanela, Game, Pipeline, Source};
use drivingai_stt::{Heard, What};
use drivingai_telemetry_acc::AccSource;
use drivingai_telemetry_f1::{DEFAULT_UDP_PORT, parse};
use drivingai_telemetry_iracing::{IracingSource, SourceState};
use drivingai_telemetry_lmu::LmuSource;
use drivingai_voice::{Library, Speech};

use crate::formato::{Errado, Formato};
use crate::ouvido::Porque;
use crate::paragem::{Fazer, Paragem};
use crate::volante::{Aviso, BotaoVolante, Estado, Falha, Volante};

/// Margem para a voz gerada na hora (arranque e ritmo estimado).
const GENERATED_MARGIN: Duration = Duration::from_millis(1_500);

/// Espera por um datagrama do F1 quando nenhum jogo de memória partilhada está aberto.
const UDP_WAIT: Duration = Duration::from_millis(250);
/// Com o iRacing, o ACC ou o Le Mans Ultimate aberto, o ciclo acorda a cada 10 ms para ler a memória (os jogos
/// escrevem a ~60 Hz; cada leitura sem amostra nova é barata).
const SHM_TICK: Duration = Duration::from_millis(10);
/// Um jogo de memória partilhada fechado procura-se de 2 em 2 s.
const SHM_LOOK_EVERY: Duration = Duration::from_secs(2);

/// Os jogos lidos pela memória partilhada e quando procurar cada um, se estiver fechado.
struct ShmGames {
    iracing: IracingSource,
    acc: AccSource,
    lmu: LmuSource,
    next_iracing: Instant,
    next_acc: Instant,
    next_lmu: Instant,
    /// O jogo que está a alimentar o engenheiro (se vários estiverem abertos, o primeiro).
    active: Option<Game>,
}

impl ShmGames {
    fn new() -> Self {
        let now = Instant::now();
        Self {
            iracing: IracingSource::new(),
            acc: AccSource::new(),
            lmu: LmuSource::new(),
            next_iracing: now,
            next_acc: now,
            next_lmu: now,
            active: None,
        }
    }

    fn state(&self, game: Game) -> SourceState {
        match game {
            Game::Acc => self.acc.state(),
            Game::Lmu => self.lmu.state(),
            _ => self.iracing.state(),
        }
    }

    /// Estes pacotes seguem para o engenheiro? Só os do jogo ativo; o primeiro jogo com
    /// pacotes passa a ativo e deixa de o ser quando deixa de estar ao vivo (fechado, no menu,
    /// ou com a memória parada: ex.: o LMU fechado com um overlay a manter a memória aberta).
    fn take(&mut self, game: Game, packets: &[drivingai_telemetry_f1::Packet]) -> bool {
        if let Some(a) = self.active
            && self.state(a) != SourceState::Live
        {
            self.active = None;
        }
        if packets.is_empty() {
            return false;
        }
        match self.active {
            Some(a) => a == game,
            None => {
                self.active = Some(game);
                true
            }
        }
    }

    fn open(&self) -> bool {
        self.iracing.state() != SourceState::Closed
            || self.acc.state() != SourceState::Closed
            || self.lmu.state() != SourceState::Closed
    }

    fn live(&self) -> bool {
        self.iracing.state() == SourceState::Live
            || self.acc.state() == SourceState::Live
            || self.lmu.state() == SourceState::Live
    }
}

/// Sem pacotes há mais do que isto: o jogo não está a enviar.
const GAME_TIMEOUT: Duration = Duration::from_secs(2);
/// Quem fecha a app e a abre logo a seguir: a anterior ainda tem a porta do jogo durante o
/// último envio (até 3,3 s, ver `voltas::ao_sair`). Só depois disto se diz que é outra app.
const PORTA_OCUPADA: Duration = Duration::from_secs(6);
/// De quanto em quanto tempo se volta a tentar a porta do jogo, enquanto outra app a tem.
const TENTAR_PORTA: Duration = Duration::from_secs(1);

pub struct Agent {
    inner: Mutex<Inner>,
    log: Arc<Log>,
    /// A porta onde se ouve o F1 25.
    porta: u16,
    speaker: Speaker,
    /// A língua da voz.
    lingua: drivingai_engineer::Lingua,
    /// Quanto o próprio LapsMate gasta (CPU e RAM), atualizado a cada 5 s.
    perf: Mutex<Option<drivingai_syscheck::perf::PerfStats>>,
    /// Para onde vão as voltas fechadas (guardar e enviar para a cloud), se houver.
    voltas: Mutex<Option<std::sync::mpsc::SyncSender<crate::voltas::Entrega>>>,
    /// Uma escrita do que aprendeu de cada vez (uma escrita velha nunca tapa um "esquecer");
    /// guarda se a última falhou, para o aviso não se repetir a cada 2 s.
    usage_io: Mutex<bool>,
    /// Clips dos melhores momentos (recebem as voltas fechadas), se houver.
    clips: Mutex<Option<Arc<crate::clips::Clips>>>,
    /// Para onde vai o que se mede sem dizer (um ficheiro só deste PC), se houver.
    sombra: Mutex<Option<std::sync::mpsc::SyncSender<crate::sombra::Lote>>>,
    /// Botão do volante lido diretamente (todos os jogos).
    volante: std::sync::OnceLock<Volante>,
    /// Como está o ouvido do engenheiro, para a janela.
    ouvido: crate::ouvido::Ouvido,
}

/// Intervalo entre leituras do próprio processo.
const PERF_EVERY: Duration = Duration::from_secs(5);

/// De quanto em quanto tempo se vê se mudou o que o ecrã ao vivo avisa (a percentagem da descarga).
const AVISAR: Duration = Duration::from_millis(500);

struct Inner {
    pipe: Pipeline,
    /// O último pacote que se percebeu: só esses contam como jogo ligado.
    last_packet: Option<Instant>,
    /// O último datagrama, percebido ou não: há um jogo a correr neste PC.
    last_data: Option<Instant>,
    /// Em que formato é que o F1 está a enviar.
    formato: Formato,
    /// O ecrã ao vivo, para os avisos, e quando se viu pela última vez se mudaram.
    hub: Arc<LiveHub>,
    avisado: Instant,
    started: Instant,
    udp_error: Option<String>,
    /// Outra app tem a porta do F1 25.
    porta_ocupada: bool,
    live_url: Option<String>,
    last_radio: String,
    /// Como está o botão do volante (a janela avisa quando o volante se desliga).
    volante: Estado,
    /// Pedaços de voz gravados da língua do piloto (`None`: só a voz gerada na hora).
    library: Option<Library>,
    /// O que a janela diz sobre a biblioteca de voz.
    library_note: String,
    /// Frases que ficaram por dizer por não estarem gravadas na língua da voz.
    caladas: Arc<AtomicU64>,
    /// Ficheiro das preferências do piloto e o que lá está (para só escrever quando mudam).
    prefs_file: Option<PathBuf>,
    prefs_saved: String,
    prefs_checked: Instant,
    /// Último erro ao guardar (para não o repetir no registo a cada 2 s).
    prefs_error: Option<String>,
    /// O que o engenheiro aprendeu com o uso (passo 3.7) e o que está no disco.
    usage_saved: String,
    /// Microfone e reconhecimento de fala local (passo 8, parte 2), quando o modelo estiver
    /// pronto. O microfone só ouve com o botão carregado e mais 200 ms; com o jogo a enviar dados fica
    /// preparado, parado.
    ouvido: Option<drivingai_stt::Listener>,
    /// Quando é que o modelo do reconhecimento fica carregado.
    corrida: crate::ouvido::Corrida,
    /// Falou sem haver quem o ouvisse, nesta sessão ([`Pipeline::generation`]): o ecrã ao vivo diz porquê.
    falou_sem_ouvido: Option<u32>,
}

/// O piloto falou: faz o que ele pediu, ou pede-lhe para repetir. Nunca fica calado, porque ele tem de saber
/// quando o pedido dele não valeu. Devolve a linha para o registo, que nunca leva o que ele disse.
fn atende(
    pipe: &mut Pipeline,
    ouvido: &crate::ouvido::Ouvido,
    h: Heard,
    now_ms: u64,
) -> Result<String, String> {
    use crate::ouvido::Falha;
    let (falha, nota) = match h.what {
        What::Text(t) => {
            ouvido.ouviu();
            let resposta = if h.cut {
                pipe.on_driver_said_cut(&t, now_ms)
            } else {
                pipe.on_driver_said(&t, now_ms)
            };
            return Ok(match resposta {
                Some(r) => format!("pedido por voz → {r}"),
                None => "pedido por voz → repete a última frase".into(),
            });
        }
        What::Nothing => (Falha::Microfone, "do microfone não veio fala".into()),
        What::NoMic(e) => (Falha::Microfone, e),
        What::Late => (
            Falha::Reconhecimento,
            "o que o piloto disse só se percebeu tarde demais: não se fez".into(),
        ),
        What::Failed(e) => (Falha::Reconhecimento, e),
    };
    ouvido.nao_ouviu(falha);
    let r = pipe.on_driver_not_heard(now_ms);
    Err(format!("{nota} → {r}"))
}

/// De quanto em quanto tempo se vê se as preferências mudaram (pedidos por voz incluídos).
const PREFS_CHECK: Duration = Duration::from_secs(2);

/// Ficheiro do que o engenheiro aprendeu com o uso, na pasta das preferências.
fn usage_file(prefs_file: &std::path::Path) -> PathBuf {
    prefs_file.with_file_name("aprendizagem.txt")
}

/// Escreve num `.tmp` e troca (um corte de luz nunca deixa o ficheiro a meio).
fn write_atomic(path: &std::path::Path, text: &str) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let tmp = path.with_extension("tmp");
    std::fs::write(&tmp, text)?;
    std::fs::rename(&tmp, path)
}

/// O que a janela mostra.
#[derive(Debug, Clone, serde::Serialize)]
pub struct Status {
    /// Chegam pacotes que a app percebe.
    pub jogo_ligado: bool,
    /// O que o jogo de F1 envia (ou estava a enviar, antes da pausa) e a app não lê.
    pub formato: Option<Errado>,
    /// Que jogo está a enviar (nome próprio, igual em todas as línguas).
    pub jogo: Option<&'static str>,
    /// Um problema que não deixa ouvir jogo nenhum.
    pub erro_telemetria: Option<String>,
    /// A porta do F1 25, se outra app a tem. Os outros jogos não a usam: com um deles ligado, não se diz.
    pub porta_ocupada: Option<u16>,
    pub volta: Option<u8>,
    pub alvo_ms: Option<u32>,
    pub ideal_ms: Option<u32>,
    pub radio: String,
    pub a_ouvir: bool,
    /// Como está o botão do volante (ver `volante::Estado::id`).
    pub volante: &'static str,
    /// O reconhecimento de voz está pronto (a janela mostra os exemplos de pedidos).
    pub microfone: bool,
    /// Como está o que é preciso para perceber os pedidos por voz (descarga, o que falhou).
    pub ouvido: crate::ouvido::Vista,
    /// Porque é que o engenheiro ainda não ouve o piloto, enquanto não ouve.
    pub sem_ouvido: Option<Porque>,
    pub ecra_url: Option<String>,
    pub voz_velocidade: u8,
    pub voz_volume: u8,
    /// Estado da voz: biblioteca, saída de som e o último problema.
    pub voz_estado: String,
    /// Quanto o LapsMate gasta ("CPU 0,3 % · 48 MB") e se está dentro do orçamento.
    pub desempenho: Option<String>,
    /// Memória do processo que percebe os pedidos por voz (MB), enquanto existe. Não entra no orçamento.
    pub voz_mb: Option<u32>,
    pub dentro_orcamento: bool,
    /// Modo de condução escolhido (id, ou "auto": segue a sessão do jogo), o que está em
    /// vigor agora e a lista para escolher.
    pub modo: &'static str,
    pub modo_atual: &'static str,
    /// Id do modo em vigor (para a janela o dizer na língua do piloto).
    pub modo_atual_id: &'static str,
    pub modos: Vec<ModeView>,
    /// Temas de que o engenheiro deixou de falar (ids), para a janela os mostrar e voltar a
    /// ligar. Vazia: não há nenhum calado.
    pub calados: Vec<&'static str>,
    /// Os pneus e o combustível, só em corrida e só o que se mediu.
    pub pneus: Option<PneusView>,
    pub combustivel: Option<CombustivelView>,
    /// O que se vê antes de parar nas boxes: só factos do jogo. `None`: não há paragem (ou jogo).
    pub paragem: Option<ParagemView>,
}

/// O que o jogo diz antes de uma paragem ([`drivingai_pipeline::Paragem`]). A janela escreve-o na língua
/// dela.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct ParagemView {
    pub pedida: Option<u8>,
    pub janela: Option<(u8, u8)>,
    pub compostos: Vec<&'static str>,
    pub falta_composto: bool,
    pub gasto: Option<(&'static str, u8)>,
    pub dano_asa: Option<u8>,
    pub asa: Option<u8>,
    pub proxima_asa: Option<f32>,
}

impl From<drivingai_pipeline::Paragem> for ParagemView {
    fn from(p: drivingai_pipeline::Paragem) -> Self {
        Self {
            pedida: p.pedida,
            janela: p.janela,
            compostos: p.compostos,
            falta_composto: p.falta_composto,
            gasto: p.gasto,
            dano_asa: p.dano_asa,
            asa: p.asa,
            proxima_asa: p.proxima_asa,
        }
    }
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct ModeView {
    pub id: &'static str,
    pub nome: &'static str,
    pub ajuda: &'static str,
}

/// Diferença de desgaste (pontos) entre os pneus de um lado e do outro que vale a pena mostrar.
const LADO_QUE_CONTA: f32 = 3.0;

/// O pneu mais gasto (%), agora e no fim do stint a este ritmo, e o lado que gasta mais.
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize)]
pub struct PneusView {
    pub gastos: u8,
    pub no_fim: Option<u8>,
    /// Pontos a mais nos da esquerda (negativo: nos da direita); `None`: parecidos.
    pub esquerda: Option<i8>,
}

/// As voltas que o depósito dava no início desta, as que faltam a contar com ela, e quantas não chegam.
/// `a_poupar`: chega, mas só ao que ele gasta por lhe terem pedido para poupar. `sem_medida`: chega assim, e
/// ainda não se sabe se chega sem poupar.
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize)]
pub struct CombustivelView {
    pub voltas: f32,
    pub faltam: Option<u8>,
    pub em_falta: Option<f32>,
    pub a_poupar: bool,
    pub sem_medida: bool,
}

/// O carro, com os números arredondados para a janela.
fn carro(c: CarroNaJanela) -> (Option<PneusView>, Option<CombustivelView>) {
    let pct = |v: f32| v.round().clamp(0.0, 100.0) as u8;
    let pneus = c.pneus.map(|s| PneusView {
        gastos: pct(s.worst_now),
        no_fim: s.worst_at_end.map(pct),
        esquerda: Some(s.left_right_diff)
            .filter(|d| d.abs() >= LADO_QUE_CONTA)
            .map(|d| d.round().clamp(-100.0, 100.0) as i8),
    });
    let combustivel = c.combustivel.map(|(n, faltam)| {
        // Para baixo: nunca se promete mais do que há.
        let voltas = (n.clamp(0.0, 999.0) * 10.0).floor() / 10.0;
        // Só falta quando a voz também o diz: uma ou duas décimas podem ser o erro da medida.
        let em_falta = faltam.filter(|_| c.nao_chega);
        CombustivelView {
            voltas,
            faltam,
            em_falta: em_falta.map(|f| f32::from(f) - voltas),
            a_poupar: c.a_poupar && !c.nao_chega,
            sem_medida: c.sem_medida && !c.nao_chega,
        }
    });
    (pneus, combustivel)
}

/// O que cada modo muda, em palavras do piloto.
fn mode_help(m: DrivingMode) -> &'static str {
    match m {
        DrivingMode::Qualifying => {
            "Volta no limite: todos os conselhos de travagem, curva e aceleração."
        }
        DrivingMode::Race => {
            "Consistência: só os erros que custam mesmo tempo, menos conselhos por volta."
        }
        DrivingMode::SaveTyres => {
            "Sem patinar nem bloquear: nunca te pede para travar mais tarde nem acelerar mais cedo."
        }
        DrivingMode::SaveFuel => {
            "Levantar o pé e deixar correr: travar cedo e mudar cedo deixam de ser erros."
        }
        DrivingMode::Attack => {
            "Como a qualificação (as linhas de ultrapassagem chegam com os dados dos outros carros)."
        }
        DrivingMode::Defend => {
            "Como a corrida (proteger o interior chega com os dados dos outros carros)."
        }
    }
}

/// O tema com este id, da lista fechada dos que se podem calar (`None`: qualquer outro texto,
/// e a segurança e os limites de pista, que nunca se calam).
fn tema_que_se_cala(id: &str) -> Option<Topic> {
    Topic::from_id(id).filter(|t| !t.mandatory())
}

/// Os ids dos temas calados.
fn calados(prefs: &DriverPrefs) -> Vec<&'static str> {
    prefs.muted().map(Topic::id).collect()
}

impl Agent {
    /// A volta fechada que está à espera segue já para a fila (jogo parado, app a fechar).
    /// Nunca espera: se a fila estiver cheia, perde-se. `fim`: a app vai mesmo fechar, e as
    /// voltas ainda sem medidas por curva medem-se já (numa pausa, não).
    pub fn flush_laps(&self, fim: bool) {
        let mut s = self.lock();
        s.pipe.flush_closed_laps();
        self.registar_tempos(&mut s);
        if fim {
            s.pipe.finish_corner_metrics();
        }
        self.entregar_voltas(&mut s, false);
    }

    /// O jogo está parado há muito (ver `paragem`): a sessão conta como acabada e o resumo
    /// dela pode seguir para a cloud. As voltas ainda sem medidas por curva medem-se já: é
    /// agora que o piloto vai ver a sessão ao site, e numa em que nenhuma volta contou elas não
    /// chegavam lá antes de fechar a app. Se ele voltar à mesma sessão, as voltas novas
    /// medem-se como sempre, com os mesmos números de curva (ver
    /// [`Pipeline::finish_corner_metrics`]); estas só ficam sem a diferença para uma referência
    /// feita depois da pausa.
    fn close_session(&self) {
        let mut s = self.lock();
        s.pipe.flush_closed_laps();
        self.registar_tempos(&mut s);
        s.pipe.finish_corner_metrics();
        self.entregar_voltas(&mut s, true);
        self.log.info(
            "voltas",
            "jogo parado há muito: a sessão conta como acabada",
        );
    }

    /// O que faltou para fechar cada volta sem o tempo oficial, nos registos (poucas linhas por
    /// volta e só com números da telemetria).
    fn registar_tempos(&self, s: &mut Inner) {
        while let Some(nota) = s.pipe.take_lap_note() {
            self.log.info("voltas", nota);
        }
    }

    /// Passa à fila das voltas (outra thread: comprimir, guardar e enviar nunca atrasam a
    /// telemetria nem a voz) e aos clips o que saiu do pipeline. Nunca espera: com a fila
    /// cheia, perde-se. `acabou`: a sessão em curso conta como acabada.
    fn entregar_voltas(&self, s: &mut Inner, acabou: bool) {
        use crate::voltas::Entrega;
        // Primeiro as que um flashback apagou: a mesma volta pode vir outra vez a seguir.
        let desfeitas = s.pipe.take_undone_laps();
        let fechadas = s.pipe.take_closed_laps();
        // Medidas por curva de voltas que já seguiram (só agora houve com que as medir).
        let curvas = s.pipe.take_late_corners();
        let resumos = s.pipe.take_licence_summaries();
        let equipas = s.pipe.take_team_summaries();
        // Os extras (0.2.3): os das voltas vão dentro delas, o quadro dos concorrentes à parte.
        let quadros = s.pipe.take_rivals();
        if let Some(erro) = s.pipe.take_extras_error() {
            self.log.warn("extras", erro);
        }
        for erro in s.pipe.take_advisor_errors() {
            self.log.error("engenheiro", erro);
        }
        // Os clips só leem um resumo de cada volta (a volta segue inteira para a fila).
        if !fechadas.is_empty()
            && let Some(c) = self
                .clips
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .as_ref()
        {
            for v in &fechadas {
                c.volta(crate::clips::resumo(v), v.lap.number);
            }
        }
        if desfeitas.is_empty()
            && fechadas.is_empty()
            && curvas.is_empty()
            && resumos.is_empty()
            && equipas.is_empty()
            && quadros.is_empty()
            && !acabou
        {
            return;
        }
        // O resumo de uma sessão que já não é a de agora: essa acabou.
        let atual = s.pipe.generation();
        let mut acabadas: Vec<u32> = resumos.iter().map(|r| r.0).collect();
        acabadas.retain(|g| *g != atual);
        acabadas.extend(acabou.then_some(atual));
        // Voltas, depois as medidas tardias, os resumos finais da licença, os da equipa virtual e
        // o quadro dos concorrentes.
        let entregas = desfeitas
            .into_iter()
            .map(|(geracao, numero)| Entrega::Desfeita { geracao, numero })
            .chain(fechadas.into_iter().map(|v| Entrega::Volta(Box::new(v))))
            .chain(
                curvas
                    .into_iter()
                    .map(|(geracao, voltas)| Entrega::Curvas { geracao, voltas }),
            )
            .chain(
                resumos
                    .into_iter()
                    .map(|(geracao, resumo)| Entrega::Resumo { geracao, resumo }),
            )
            .chain(
                equipas
                    .into_iter()
                    .map(|(geracao, linhas)| Entrega::Equipa { geracao, linhas }),
            )
            .chain(
                quadros
                    .into_iter()
                    .map(|(geracao, quadro)| Entrega::Concorrentes { geracao, quadro }),
            )
            .chain(
                acabadas
                    .into_iter()
                    .map(|geracao| Entrega::Acabou { geracao }),
            );
        if let Some(tx) = self
            .voltas
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .as_ref()
        {
            for e in entregas {
                if !crate::voltas::entregar(tx, e) {
                    self.log
                        .warn("voltas", "a fila de voltas parou: as voltas não se guardam");
                    break;
                }
            }
        }
    }

    /// Passa aos clips as ultrapassagens e a chegada à meta, com a hora verdadeira de cada uma.
    /// Nunca espera (ver [`crate::clips::Clips::momento`]).
    fn entregar_momentos(&self, s: &mut Inner) {
        let momentos = s.pipe.take_moments();
        if momentos.is_empty() {
            return;
        }
        let clips = self.clips.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(c) = clips.as_ref() {
            for m in momentos {
                c.momento(m, s.started + Duration::from_millis(m.quando_ms));
            }
        }
    }

    /// Passa à thread da sombra o que se mediu sem dizer. Nunca espera nem escreve no disco.
    fn entregar_sombra(&self, s: &mut Inner) {
        let linhas = s.pipe.take_shadow();
        if linhas.is_empty() {
            return;
        }
        let sombra = self.sombra.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(tx) = sombra.as_ref() {
            crate::sombra::entregar(tx, s.pipe.generation(), linhas);
        }
    }

    /// Liga o ficheiro do que se mede sem dizer.
    pub fn set_shadow_sink(&self, tx: std::sync::mpsc::SyncSender<crate::sombra::Lote>) {
        *self.sombra.lock().unwrap_or_else(PoisonError::into_inner) = Some(tx);
    }

    /// Liga os clips dos melhores momentos (recebem cada volta fechada).
    pub fn set_clips(&self, clips: Arc<crate::clips::Clips>) {
        *self.clips.lock().unwrap_or_else(PoisonError::into_inner) = Some(clips);
    }

    /// O número da volta em curso, se há jogo (os clips veem quando o piloto passa a linha
    /// com o relógio real: o da volta do jogo pára nas pausas).
    pub fn volta_atual(&self) -> Option<u8> {
        let s = self.lock();
        let jogo = s.last_packet.is_some_and(|t| t.elapsed() <= GAME_TIMEOUT);
        jogo.then(|| s.pipe.snapshot().lap)
    }

    /// Há quanto tempo chegou alguma coisa do jogo, mesmo num formato que não se lê (`None`: nada desde que a
    /// app abriu). É o que conta para não estorvar quem está a jogar.
    pub fn telemetry_age(&self) -> Option<Duration> {
        self.lock().last_data.map(|t| t.elapsed())
    }

    /// Há um jogo a enviar dados agora: nada de atualizações.
    pub fn a_jogar(&self) -> bool {
        self.telemetry_age().is_some_and(|t| t <= GAME_TIMEOUT)
    }

    /// Liga a saída das voltas fechadas (guardar e enviar para a cloud).
    pub fn set_lap_sink(&self, tx: std::sync::mpsc::SyncSender<crate::voltas::Entrega>) {
        *self.voltas.lock().unwrap_or_else(PoisonError::into_inner) = Some(tx);
    }

    /// Arranca o ecrã ao vivo e a thread que ouve o jogo.
    pub fn start(
        log: Arc<Log>,
        voice_dir: Option<PathBuf>,
        lang: &str,
        prefs_file: Option<PathBuf>,
        conta: Arc<crate::conta::Conta>,
    ) -> Arc<Self> {
        Self::start_na_porta(DEFAULT_UDP_PORT, log, voice_dir, lang, prefs_file, conta)
    }

    fn start_na_porta(
        porta: u16,
        log: Arc<Log>,
        voice_dir: Option<PathBuf>,
        lang: &str,
        prefs_file: Option<PathBuf>,
        conta: Arc<crate::conta::Conta>,
    ) -> Arc<Self> {
        let (library, library_note) = load_library(voice_dir, lang, &log);
        let voz_le_pt = drivingai_voice::reads_portuguese_text(lang);
        let lingua = drivingai_engineer::Lingua::from_code(lang);
        let traduzir = tradutor(lingua, voz_le_pt, library.as_ref());
        let caladas = Arc::new(AtomicU64::new(0));
        let gravadas = gravadas(voz_le_pt, library.as_ref(), caladas.clone());
        // As preferências do piloto ficam de uma vez para a outra (estragadas: o padrão).
        // Lê só o princípio (um ficheiro enorme ou estragado não enche a memória).
        let prefs_saved = prefs_file
            .as_ref()
            .and_then(|f| {
                use std::io::Read;
                let mut b = Vec::new();
                std::fs::File::open(f)
                    .ok()?
                    .take(drivingai_engineer::prefs::MAX_PREFS_TEXT as u64 * 4)
                    .read_to_end(&mut b)
                    .ok()?;
                Some(String::from_utf8_lossy(&b).into_owned())
            })
            .unwrap_or_default();
        let prefs = DriverPrefs::from_text(&prefs_saved);
        // O que o engenheiro aprendeu com o uso (ao lado das preferências; estragado: zero).
        let usage_saved = prefs_file
            .as_ref()
            .and_then(|f| {
                use std::io::Read;
                let mut b = Vec::new();
                std::fs::File::open(usage_file(f))
                    .ok()?
                    .take(32_768)
                    .read_to_end(&mut b)
                    .ok()?;
                Some(String::from_utf8_lossy(&b).into_owned())
            })
            .unwrap_or_default();
        // O que conta como "guardado" é a forma normalizada: sem ficheiro (PC novo) ou com
        // um antigo, nada se escreve nem se envia para a conta até o piloto mudar algo
        // (senão o padrão deste PC apagava as preferências da conta).
        let prefs_saved = prefs.to_text();
        // A placa de som e a voz gerada (ElevenLabs pelo nosso servidor, com a voz do Windows
        // como reserva) abrem-se na thread da voz.
        let lang = lang.to_string();
        let speaker = Speaker::start(Voice::open, move || {
            crate::voz_cloud::sintetizador(conta, &lang)
        });
        let hub = LiveHub::new();
        // O ecrã ao vivo fala a língua da voz.
        let ecra = LiveConfig {
            lingua: lingua.code().to_string(),
            ..Default::default()
        };
        let live = LiveServer::start(ecra.clone(), hub.clone())
            .or_else(|_| {
                // Porta habitual ocupada: o sistema escolhe outra.
                LiveServer::start(LiveConfig { port: 0, ..ecra }, hub.clone())
            })
            .map_err(|e| log.error("ecrã", format!("não arrancou: {e}")))
            .ok();
        let agent = Arc::new(Self {
            inner: Mutex::new(Inner {
                pipe: {
                    let mut p = Pipeline::new(hub.clone(), prefs, drivingai_live::DEFAULT_LIVE_HZ);
                    p.set_language(lingua, traduzir);
                    p.set_recorded(gravadas);
                    p.set_usage(drivingai_engineer::learn::UsageLog::from_text(&usage_saved));
                    // Até o modelo estar pronto (ver `ouvido`).
                    p.set_listener(false);
                    p
                },
                last_packet: None,
                last_data: None,
                formato: Formato::default(),
                hub,
                avisado: Instant::now(),
                started: Instant::now(),
                udp_error: None,
                porta_ocupada: false,
                live_url: live.as_ref().map(|s| s.url("127.0.0.1")),
                last_radio: String::new(),
                volante: Estado::default(),
                library,
                library_note,
                caladas,
                prefs_file,
                prefs_saved,
                prefs_checked: Instant::now(),
                prefs_error: None,
                usage_saved,
                ouvido: None,
                corrida: crate::ouvido::Corrida::default(),
                falou_sem_ouvido: None,
            }),
            ouvido: crate::ouvido::Ouvido::default(),
            usage_io: Mutex::new(false),
            log,
            porta,
            speaker,
            lingua,
            perf: Mutex::new(None),
            voltas: Mutex::new(None),
            clips: Mutex::new(None),
            sombra: Mutex::new(None),
            volante: std::sync::OnceLock::new(),
        });
        // Botão do volante: a thread só guarda uma referência fraca ao agente.
        let fraco = Arc::downgrade(&agent);
        let _ = agent.volante.set(Volante::arrancar(move |aviso| {
            if let Some(a) = fraco.upgrade() {
                a.on_wheel(aviso);
            }
        }));
        // Medidor do próprio processo, numa thread à parte (barato: só este processo).
        let m = agent.clone();
        if let Err(e) = thread::Builder::new()
            .name("desempenho".into())
            .spawn(move || {
                if std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| m.watch_perf()))
                    .is_err()
                {
                    m.log
                        .warn("desempenho", "a medição parou por um erro interno");
                    *m.perf.lock().unwrap_or_else(PoisonError::into_inner) = None;
                }
            })
        {
            agent
                .log
                .warn("desempenho", format!("a medição não arrancou: {e}"));
        }
        // O modelo do reconhecimento de voz: conferido (ou descarregado uma vez) numa thread
        // à parte (ver `ouvido`).
        let models = agent
            .lock()
            .prefs_file
            .as_ref()
            .and_then(|f| f.parent().map(|d| d.join("modelos")));
        if let Some(dir) = models {
            let a = agent.clone();
            let spawned = thread::Builder::new()
                .name("modelo de voz".into())
                .spawn(move || {
                    let l = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                        crate::ouvido::preparar(&a, &dir, a.lingua.code())
                    }));
                    match l {
                        Ok(l) => a.ha_ouvido(l),
                        Err(_) => {
                            a.log
                                .warn("microfone", "o ouvido parou por um erro interno");
                            a.ouvido.avariou();
                        }
                    }
                });
            if let Err(e) = spawned {
                agent.ouvido.avariou();
                agent.log.warn(
                    "microfone",
                    format!("o reconhecimento de voz não arrancou: {e}"),
                );
            }
        }
        let a = agent.clone();
        let spawned = thread::Builder::new().name("agente".into()).spawn(move || {
            // O servidor do ecrã vive enquanto a thread do agente viver.
            let _live = live;
            // Se o agente for abaixo, a janela tem de o dizer (não ficar «à espera do jogo»).
            if std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| a.run())).is_err() {
                a.fail("o engenheiro parou por um erro interno; fecha e reabre o LapsMate");
            }
        });
        if let Err(e) = spawned {
            agent.fail(&format!(
                "o engenheiro não arrancou ({e}); reabre o LapsMate"
            ));
        }
        agent
    }

    /// Como está o ouvido do engenheiro (o modelo dos pedidos por voz).
    pub fn ouvido(&self) -> &crate::ouvido::Ouvido {
        &self.ouvido
    }

    pub fn registo(&self) -> &Log {
        &self.log
    }

    /// O ouvido ficou pronto (`None`: neste PC não funciona).
    fn ha_ouvido(&self, l: Option<drivingai_stt::Listener>) {
        let mut s = self.lock();
        s.pipe.set_listener(l.is_some());
        s.ouvido = l;
        self.avisar(&mut s);
    }

    /// Porque é que ainda não há quem ouça o piloto.
    fn porque(&self, s: &Inner) -> Option<Porque> {
        let vista = || self.ouvido.vista().porque();
        s.ouvido.is_none().then(vista).flatten()
    }

    /// Diz ao ecrã ao vivo o que há para avisar: porque é que não se ouve o piloto, se ele falou nesta sessão, e
    /// o jogo no formato errado. Só segue o que mudou.
    fn avisar(&self, s: &mut Inner) {
        s.avisado = Instant::now();
        let falou = s.falou_sem_ouvido == Some(s.pipe.generation());
        let porque = self.porque(s).filter(|_| falou);
        s.hub.publish_aviso(AvisoNoEcra {
            sem_ouvido: porque.map(|p| SemOuvido {
                id: p.id,
                falta: p.falta,
                mb: p.mb,
            }),
            formato: s.formato.errado(s.avisado).map(|e| FormatoErrado {
                id: e.id,
                curto: e.curto,
                formato: e.formato,
                jogo: e.jogo,
            }),
        });
    }

    /// Falou sem haver quem o ouça. O ecrã ao vivo passa a dizer porquê logo que ele começa, e depois de largar o
    /// botão a voz manda-o lá ver ([`Pipeline::on_driver_with_no_listener`]): as duas coisas ou nenhuma.
    fn falou_para_ninguem(&self, s: &mut Inner, events: &[PttEvent], now_ms: u64) {
        let acabou = events.iter().any(|e| matches!(e, PttEvent::TalkEnd { .. }));
        if !acabou && !events.contains(&PttEvent::TalkStart) {
            return;
        }
        s.corrida.falou = true;
        let porque = self.porque(s);
        // Quase pronto, o porquê saía do ecrã antes de ele o ler.
        if s.live_url.is_some() && porque.is_some_and(|p| !p.quase()) {
            s.falou_sem_ouvido = Some(s.pipe.generation());
            self.avisar(s);
        }
        if acabou {
            let ecra_diz = s.falou_sem_ouvido == Some(s.pipe.generation())
                && porque.is_some_and(|p| !p.quase());
            s.pipe.on_driver_with_no_listener(ecra_diz, now_ms);
            let id = porque.map_or("pronto", |p| p.id);
            self.log
                .warn("microfone", format!("falou, e ainda não o ouço: {id}"));
        }
    }

    /// O modelo do reconhecimento fica carregado, e o microfone preparado (sem ouvir), enquanto o jogo envia
    /// dados; depois largam-se (ver [`crate::ouvido::Corrida`]). Barato: chama-se a cada pacote.
    fn manter_ouvido(s: &mut Inner) {
        let Some(l) = s.ouvido.as_mut() else { return };
        let ultimo = s.last_packet.map(|t| t.elapsed());
        let botao = s.volante == Estado::Ligado;
        l.keep_ready(s.corrida.usa_a_voz(ultimo, botao));
        l.keep_loaded(
            s.corrida
                .carregar(ultimo, botao, drivingai_syscheck::memoria_livre),
        );
    }

    /// Diz uma frase. Se ainda se ouvia o fim de uma pergunta, acaba antes: o microfone não apanha a voz
    /// do engenheiro.
    fn dizer(&self, s: &mut Inner, said: Speech) {
        if let Some(l) = s.ouvido.as_mut() {
            l.hush();
        }
        self.speaker.say(said);
    }

    /// O microfone segue o botão: começa a ouvir ao carregar, acaba logo depois de largar (e manda
    /// reconhecer) ou quando o botão fica preso. O que se ouviu vai para o engenheiro.
    /// Nada aqui espera pelo microfone nem pelo reconhecimento (corre na thread da
    /// telemetria).
    fn sync_listener(&self, s: &mut Inner, events: &[PttEvent], now_ms: u64) {
        let Some(l) = s.ouvido.as_mut() else {
            self.falou_para_ninguem(s, events, now_ms);
            return;
        };
        for ev in events {
            match ev {
                PttEvent::TalkEnd { .. } => {
                    l.release();
                    // Com o engenheiro a falar, o fim da pergunta trazia a voz dele.
                    if s.pipe.speaking(now_ms) {
                        l.hush();
                    }
                }
                PttEvent::Repeat | PttEvent::Stuck => l.cancel(),
                // Já não é um toque: o modelo carrega enquanto o piloto fala.
                PttEvent::TalkStart => {
                    s.corrida.falou = true;
                    l.prepare();
                }
            }
        }
        if s.pipe.talk_pressed() {
            l.press();
        } else if l.recording() {
            // O botão deixou de contar sem evento (sessão nova, botão trocado): fecha.
            l.cancel();
        }
        self.ler_respostas(s, now_ms);
    }

    /// Entrega ao engenheiro o que já se percebeu. Também sem pacotes do jogo (menus, a experimentar o botão):
    /// passados 4 s o pedido já não valia ([`drivingai_stt::listener::TOO_LATE`]).
    fn ler_respostas(&self, s: &mut Inner, now_ms: u64) {
        Self::manter_ouvido(s);
        let Some(l) = s.ouvido.as_ref() else {
            return;
        };
        let heard: Vec<Heard> = std::iter::from_fn(|| l.try_heard()).collect();
        for h in heard {
            if let Some(n) = &h.note {
                self.log.info("microfone", n.clone());
            }
            match atende(&mut s.pipe, &self.ouvido, h, now_ms) {
                Ok(feito) => self.log.info("microfone", feito),
                Err(falha) => self.log.warn("microfone", falha),
            }
            // A resposta escrita vê-se já: a voz espera por uma reta.
            if let Some(t) = s.pipe.ultima_resposta() {
                s.last_radio = t.to_string();
            }
        }
    }

    /// Regista um erro que pára o agente e mostra-o na janela.
    fn fail(&self, msg: &str) {
        self.log.error("agente", msg.to_string());
        self.lock().udp_error = Some(msg.to_string());
    }

    fn watch_perf(&self) {
        let Some(mut mon) = drivingai_syscheck::perf::SelfMonitor::new() else {
            self.log
                .warn("desempenho", "não consegui ler o próprio processo");
            return;
        };
        let mut avisado = false;
        loop {
            thread::sleep(PERF_EVERY);
            // (O engenheiro só espera por esta leitura, não pela medição.)
            let voz = self.lock().ouvido.as_ref().and_then(|l| l.process());
            let st = mon.sample(voz);
            // Com média de pelo menos 1 minuto: um arranque não conta como fora do orçamento.
            // Avisa ao passar do orçamento e outra vez se voltar a passar depois de recuperar.
            let fora = st.samples >= 12 && !st.within_budget();
            if fora && !avisado {
                self.log.warn(
                    "desempenho",
                    format!(
                        "fora do orçamento: {} (pico {:.1} %)",
                        st.label(),
                        st.cpu_peak_pct
                    ),
                );
            } else if !fora && avisado {
                self.log.info(
                    "desempenho",
                    format!("de volta ao orçamento: {}", st.label()),
                );
            }
            avisado = fora;
            *self.perf.lock().unwrap_or_else(PoisonError::into_inner) = Some(st);
        }
    }

    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn run(&self) {
        let porta = self.porta;
        let (mut socket, mut ocupada) = match abrir_porta(porta, PORTA_OCUPADA) {
            Ok(s) => (s, None),
            Err(e) => {
                // Os outros jogos não precisam dela. O ciclo corre com uma porta qualquer, onde ninguém envia
                // nada, e troca-a pela do jogo quando a outra app a largar.
                match UdpSocket::bind(("127.0.0.1", 0)) {
                    Ok(s) => {
                        let msg = format!("a porta {porta} está ocupada por outra app ({e})");
                        self.log.error("telemetria", msg);
                        self.lock().porta_ocupada = true;
                        (s, Some(Instant::now()))
                    }
                    Err(e) => return self.fail(&format!("não consigo ouvir o jogo: {e}")),
                }
            }
        };
        let _ = socket.set_read_timeout(Some(UDP_WAIT));
        if ocupada.is_none() {
            self.log
                .info("telemetria", format!("à espera do jogo na porta {porta}"));
        }
        // Buffer grande: no Windows um datagrama maior do que o buffer dá erro.
        let mut buf = vec![0u8; 64 * 1024];
        let mut connected = false;
        let mut shm = ShmGames::new();
        let mut paragem = Paragem::default();
        loop {
            if ocupada.is_some_and(|t| t.elapsed() >= TENTAR_PORTA) {
                ocupada = Some(Instant::now());
                if let Ok(s) = UdpSocket::bind(("127.0.0.1", porta)) {
                    let espera = if shm.open() { SHM_TICK } else { UDP_WAIT };
                    let _ = s.set_read_timeout(Some(espera));
                    (socket, ocupada) = (s, None);
                    self.lock().porta_ocupada = false;
                    self.log.info(
                        "telemetria",
                        format!("porta {porta} livre: à espera do jogo"),
                    );
                }
            }
            self.poll_shm(&mut shm, &socket);
            let got = socket.recv_from(&mut buf);
            // Preferências (também com o jogo a enviar 60 pacotes/s): compara com o lock,
            // escreve sem ele.
            let (pending, check) = {
                let mut s = self.lock();
                if s.prefs_checked.elapsed() >= PREFS_CHECK {
                    (Self::prefs_to_save(&mut s), true)
                } else {
                    (None, false)
                }
            };
            self.write_prefs(pending);
            if check {
                self.save_usage();
            }
            let mut s = self.lock();
            let now_ms = s.started.elapsed().as_millis() as u64;
            if s.avisado.elapsed() >= AVISAR {
                self.avisar(&mut s);
            }
            match got {
                Ok((n, _)) => {
                    let agora = Instant::now();
                    s.last_data = Some(agora);
                    let dados = &buf[..n.min(drivingai_recording::MAX_DATAGRAM)];
                    if shm.live() {
                        // O iRacing ou o ACC estão a enviar: um datagrama na porta do F1 é de
                        // outra app.
                        continue;
                    }
                    if let Some(w) = s.formato.chegou(dados, agora) {
                        let jogo = w.old_game.map_or("jogo".into(), |ano| format!("F1 {ano}"));
                        self.log.warn(
                            "telemetria",
                            format!("o {jogo} envia no formato {}, e só leio o 2026", w.format),
                        );
                    }
                    let Ok(pacote) = parse(dados) else {
                        // Não se percebeu: não é o jogo ligado, nem impede o que se faz sem ele.
                        s.pipe.on_datagram(dados, now_ms);
                        self.sem_pacote(s, now_ms, &mut connected, &mut paragem);
                        continue;
                    };
                    s.last_packet = Some(agora);
                    if !connected {
                        connected = true;
                        self.log.info("telemetria", "jogo ligado");
                    }
                    if s.pipe.source().game != Game::F1_25 {
                        s.pipe.set_source(Source::default());
                        self.log.info("telemetria", "jogo: F1 25");
                    }
                    let decs = s.pipe.on_packet(&pacote, now_ms);
                    self.after_packet(&mut s, decs, now_ms);
                }
                Err(e) => {
                    // Erros que não são o tempo de espera (p. ex. ligação recusada no
                    // Windows) podem repetir-se: não ocupar o processador a girar.
                    if !matches!(
                        e.kind(),
                        std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
                    ) {
                        drop(s);
                        thread::sleep(Duration::from_millis(50));
                        continue;
                    }
                    self.sem_pacote(s, now_ms, &mut connected, &mut paragem);
                }
            }
        }
    }

    /// Mais uma volta do ciclo sem um pacote que se perceba: nada chegou, ou chegou noutro formato.
    fn sem_pacote(
        &self,
        mut s: MutexGuard<'_, Inner>,
        now_ms: u64,
        connected: &mut bool,
        paragem: &mut Paragem,
    ) {
        if *connected && s.last_packet.is_some_and(|t| t.elapsed() > GAME_TIMEOUT) {
            *connected = false;
            self.log.info("telemetria", "o jogo deixou de enviar dados");
        }
        self.ler_respostas(&mut s, now_ms);
        // Jogo parado (fim da sessão, menus, jogo fechado): ver `paragem`.
        let fase = s.pipe.session_phase();
        match paragem.ver(s.last_packet, Instant::now(), fase) {
            None => {}
            Some(Fazer::Voltas) => {
                drop(s);
                self.flush_laps(false);
            }
            // O jogo parou de enviar (fim da sessão ou pausa longa): "resumo até agora", uma vez
            // (numa só mensagem). Se o jogo voltar a meio, a primeira mensagem nova corta-o: é o
            // que se quer.
            Some(Fazer::Resumo) => {
                let resumo = s.pipe.session_summary(false);
                // Escrito na língua da voz (ver `tradutor`).
                if !resumo.is_empty() {
                    let texto = resumo.join(" ");
                    let said = self.plan_conversation(&mut s, &texto);
                    self.dizer(&mut s, said);
                    self.log.info("engenheiro", "resumo do fim da sessão");
                    s.last_radio = texto;
                }
            }
            Some(Fazer::Fechar) => {
                drop(s);
                self.close_session();
            }
        }
    }

    /// Depois de cada pacote (de qualquer jogo): diz o que o engenheiro decidiu, o resumo e o
    /// plano de corrida, e manda as voltas fechadas para a fila.
    fn after_packet(&self, s: &mut Inner, decs: Vec<Decision>, now_ms: u64) {
        // O carro de cada sessão fica no registo, para se conferir com o que o jogo mostra.
        if let Some((f, pista)) = s.pipe.take_category() {
            self.log.info("telemetria", nota_categoria(f, pista));
        }
        self.registar_tempos(s);
        // Ele carregou no botão a meio de uma frase: cala-se antes de o microfone começar a ouvir.
        if s.pipe.take_hush() {
            self.speaker.stop();
        }
        // A partida começou com o plano de corrida ainda a falar: cala-o antes
        // de dizer o que vem a seguir (um aviso da partida não se corta).
        if s.pipe.take_cut_conversation() {
            self.speaker.stop();
            self.log
                .info("engenheiro", "plano de corrida cortado: partida");
        }
        for d in decs {
            let (Decision::Say(m) | Decision::Interrupt(m)) = d;
            // Só chegam aqui frases todas gravadas (ver [`gravadas`]) ou, sem biblioteca de voz,
            // as que a voz do Windows lê.
            let said = self.plan_speech(s, &m.text);
            // A duração diz ao árbitro quando a voz acaba. A voz gerada demora
            // a começar e o ritmo dela é estimado: dar-lhe margem.
            let mut dur = said.duration();
            if matches!(said, Speech::Generated { .. }) {
                dur += GENERATED_MARGIN;
            }
            s.pipe.set_speech_duration(now_ms, dur);
            self.dizer(s, said);
            s.last_radio = s.pipe.escrito(&m).unwrap_or(m.text);
        }
        // Fim da sessão dito pelo jogo: o resumo (uma só mensagem, porque cada
        // frase nova cortaria a anterior).
        let resumo = s.pipe.take_end_summary();
        // O resumo e o plano de corrida são escritos na língua da voz.
        if !resumo.is_empty() {
            let texto = resumo.join(" ");
            let said = self.plan_conversation(s, &texto);
            s.pipe.set_speech_duration(now_ms, said.duration());
            self.dizer(s, said);
            self.log.info("engenheiro", "resumo do fim da sessão");
            s.last_radio = texto;
        }
        // "Repete" do resumo: pela voz da conversa (a de pista só tem frases gravadas).
        if let Some(texto) = s.pipe.take_repeat_conversation() {
            let said = self.plan_conversation(s, &texto);
            s.pipe
                .set_conversation_duration(now_ms, said.duration() + GENERATED_MARGIN);
            self.dizer(s, said);
            s.last_radio = texto;
        }
        // Plano de corrida antes da partida (não é tempo real: voz da conversa).
        // (Com o detalhe mínimo não se diz, como os outros briefings.)
        let minimo = s.pipe.prefs_mut().detail == drivingai_engineer::Detail::Minimal;
        for texto in s.pipe.take_briefing() {
            if minimo {
                continue;
            }
            let said = self.plan_conversation(s, &texto);
            s.pipe
                .set_conversation_duration(now_ms, said.duration() + GENERATED_MARGIN);
            self.dizer(s, said);
            self.log.info("engenheiro", "plano de corrida");
            s.last_radio = texto;
        }
        self.entregar_momentos(s);
        self.entregar_voltas(s, false);
        self.entregar_sombra(s);
        let talk = s.pipe.take_talk_events();
        self.sync_listener(s, &talk, now_ms);
        for ev in talk {
            match ev {
                PttEvent::TalkStart => {
                    // O piloto vai falar: a voz cala-se, exceto um aviso crítico.
                    if !s.pipe.saying_critical() {
                        self.speaker.stop();
                    }
                }
                PttEvent::Stuck => {
                    self.log
                        .warn("botão", "botão para falar preso mais de 20 s");
                }
                PttEvent::TalkEnd { .. } | PttEvent::Repeat => {}
            }
        }
    }

    /// Jogos de memória partilhada (iRacing, ACC): um jogo fechado só se procura de 2 em 2 s;
    /// aberto, lê-se a cada volta do ciclo (o ciclo passa a acordar a cada 10 ms).
    fn poll_shm(&self, g: &mut ShmGames, socket: &UdpSocket) {
        let was_open = g.open();
        let now = Instant::now();
        if g.iracing.state() != SourceState::Closed || now >= g.next_iracing {
            let before = g.iracing.state();
            let p = g.iracing.poll();
            if self.shm_state(Game::IRacing, before, g.iracing.state()) {
                g.next_iracing = now + SHM_LOOK_EVERY;
            }
            if g.take(Game::IRacing, &p.packets) {
                self.feed(Game::IRacing, &p.packets, p.identity.track, p.identity.car);
            }
        }
        if g.acc.state() != SourceState::Closed || now >= g.next_acc {
            let before = g.acc.state();
            let p = g.acc.poll();
            if self.shm_state(Game::Acc, before, g.acc.state()) {
                g.next_acc = now + SHM_LOOK_EVERY;
            }
            if g.take(Game::Acc, &p.packets) {
                self.feed(Game::Acc, &p.packets, p.identity.track, p.identity.car);
            }
        }
        if g.lmu.state() != SourceState::Closed || now >= g.next_lmu {
            let before = g.lmu.state();
            let p = g.lmu.poll();
            if self.shm_state(Game::Lmu, before, g.lmu.state()) {
                g.next_lmu = now + SHM_LOOK_EVERY;
            }
            if g.take(Game::Lmu, &p.packets) {
                self.feed(Game::Lmu, &p.packets, p.identity.track, p.identity.car);
            }
        }
        let open = g.open();
        if open != was_open {
            let _ = socket.set_read_timeout(Some(if open { SHM_TICK } else { UDP_WAIT }));
        }
    }

    /// Regista as mudanças de estado de um jogo. Devolve `true` se o jogo está fechado.
    fn shm_state(&self, game: Game, before: SourceState, after: SourceState) -> bool {
        if after != before {
            let nome = game.label();
            match after {
                SourceState::Live => self.log.info("telemetria", format!("jogo: {nome}")),
                SourceState::Unsupported => self.log.warn(
                    "telemetria",
                    format!("o {nome} está aberto mas a versão não é a que conhecemos"),
                ),
                SourceState::Closed => self.log.info("telemetria", format!("o {nome} fechou")),
                SourceState::Waiting => {}
            }
        }
        after == SourceState::Closed
    }

    /// Passa ao pipeline os pacotes traduzidos de um jogo de memória partilhada.
    fn feed(
        &self,
        game: Game,
        packets: &[drivingai_telemetry_f1::Packet],
        track: Option<String>,
        car: Option<String>,
    ) {
        if packets.is_empty() {
            return;
        }
        let mut s = self.lock();
        let source = Source { game, track, car };
        if *s.pipe.source() != source {
            s.pipe.set_source(source);
        }
        s.formato.esquece();
        s.last_packet = Some(Instant::now());
        s.last_data = s.last_packet;
        let now_ms = s.started.elapsed().as_millis() as u64;
        for p in packets {
            let decs = s.pipe.on_packet(p, now_ms);
            self.after_packet(&mut s, decs, now_ms);
        }
    }

    pub fn status(&self) -> Status {
        let perf = *self.perf.lock().unwrap_or_else(PoisonError::into_inner);
        let mut s = self.lock();
        let snap = s.pipe.snapshot();
        let prefs = s.pipe.prefs_mut().clone();
        let formato = s.formato.errado(Instant::now());
        // Um pacote percebido no meio de quase todos por perceber não é o jogo ligado.
        let jogo_ligado =
            formato.is_none() && s.last_packet.is_some_and(|t| t.elapsed() <= GAME_TIMEOUT);
        let agora = jogo_ligado.then(|| s.pipe.carro_na_janela());
        let (pneus, combustivel) = carro(agora.unwrap_or_default());
        Status {
            jogo_ligado,
            formato,
            jogo: jogo_ligado.then(|| s.pipe.source().game.label()),
            erro_telemetria: s.udp_error.clone(),
            porta_ocupada: (s.porta_ocupada && !jogo_ligado).then_some(self.porta),
            volta: jogo_ligado.then_some(snap.lap),
            alvo_ms: snap.target_ms,
            ideal_ms: snap.ideal_ms,
            radio: s.last_radio.clone(),
            // O estado do botão agora (não o último evento: uma sessão nova ou a troca da
            // fonte do botão esquecem-no sem evento, e a janela ficava "a ouvir").
            a_ouvir: snap.listening,
            volante: s.volante.id(),
            microfone: s.ouvido.is_some(),
            ouvido: self.ouvido.vista(),
            sem_ouvido: self.porque(&s),
            ecra_url: s.live_url.clone(),
            voz_velocidade: prefs.voice_rate_pct,
            voz_volume: prefs.voice_volume_pct,
            voz_estado: {
                let mut nota = self.voice_note(&s.library_note);
                let caladas = s.caladas.load(Ordering::Relaxed);
                if caladas > 0 {
                    nota.push_str(&format!(
                        " · {caladas} mensagens por dizer (não gravadas nesta língua)"
                    ));
                }
                nota
            },
            desempenho: perf.map(|p| p.label()),
            voz_mb: perf.and_then(|p| p.voice_mb).map(|mb| mb.round() as u32),
            dentro_orcamento: perf.is_none_or(|p| p.samples < 12 || p.within_budget()),
            modo: if s.pipe.mode_is_auto() {
                "auto"
            } else {
                prefs.mode.id()
            },
            modo_atual: prefs.mode.label(),
            modo_atual_id: prefs.mode.id(),
            modos: std::iter::once(ModeView {
                id: "auto",
                nome: "Automático (pela sessão)",
                ajuda: "Qualificação nos treinos, na qualificação e no contra-relógio; corrida na corrida.",
            })
            .chain(DrivingMode::ALL.into_iter().map(|m| ModeView {
                id: m.id(),
                nome: m.label(),
                ajuda: mode_help(m),
            }))
            .collect(),
            calados: calados(&prefs),
            pneus,
            combustivel,
            paragem: s
                .pipe
                .paragem()
                .filter(|_| jogo_ligado)
                .map(ParagemView::from),
        }
    }

    /// Pedaços gravados se houver todos, senão a frase inteira para a voz gerada na hora.
    fn plan_speech(&self, s: &mut Inner, text: &str) -> Speech {
        let prefs = s.pipe.prefs_mut().clone();
        let pieces = speech::pieces(text);
        match s.library.as_mut() {
            Some(lib) => lib.plan(
                pieces.as_deref(),
                &drivingai_engineer::para_voz(text, self.lingua),
                u16::from(prefs.voice_rate_pct),
                prefs.voice_volume_pct,
            ),
            None => voz_gerada(text, self.lingua, &prefs, false),
        }
    }

    /// O carro está na garagem ou parado nas boxes e a voz calada (briefing sem cortar nada
    /// nem falar em pista).
    pub fn quiet_for_briefing(&self) -> bool {
        let s = self.lock();
        let now_ms = s.started.elapsed().as_millis() as u64;
        s.pipe.quiet_for_briefing(now_ms)
    }

    /// A sessão em curso, a pista, o carro (a categoria: `f1`, `f2`…) e a condição, para o que
    /// vem da cloud (desafios, duelo, volta-alvo). `None` enquanto o jogo não disser a pista e
    /// a categoria: nunca se pede a volta de outro carro.
    pub fn track_now(&self) -> Option<(u32, i8, String, drivingai_engineer::Condition)> {
        let s = self.lock();
        let (g, t) = s.pipe.track_now()?;
        Some((g, t, s.pipe.car_key()?, s.pipe.condition()))
    }

    /// Duelo em pista (passo 3.12): a volta do colega para esta sessão e condição.
    pub fn set_duel_reference(
        &self,
        generation: u32,
        condition: drivingai_engineer::Condition,
        lap: Option<drivingai_core::Lap>,
    ) {
        self.lock()
            .pipe
            .set_duel_reference(generation, condition, lap);
    }

    /// Volta-alvo adaptável (passo 3.6 parte 2) para esta sessão e condição.
    pub fn set_target(
        &self,
        generation: u32,
        condition: drivingai_engineer::Condition,
        alvo_ms: Option<u32>,
    ) {
        self.lock().pipe.set_target(generation, condition, alvo_ms);
    }

    /// Liga ou desliga a gravação dos dados dos outros carros (ver [`crate::concorrentes`]).
    pub fn set_rivals(&self, ligado: bool) {
        self.lock().pipe.set_rivals(ligado);
    }

    /// A sessão é um treino livre (para o briefing do programa do dia).
    pub fn is_practice(&self) -> bool {
        self.lock().pipe.is_practice()
    }

    /// A sessão é uma corrida.
    pub fn is_race(&self) -> bool {
        self.lock().pipe.is_race()
    }

    /// O piloto pediu só o essencial: os briefings parados não se dizem.
    pub fn detail_minimal(&self) -> bool {
        self.lock().pipe.prefs_mut().detail == drivingai_engineer::Detail::Minimal
    }

    /// Pode-se dizer um briefing já, nesta sessão (confirmado no mesmo lock em que se fala:
    /// o pedido à cloud pode ter demorado e o piloto ter saído das boxes ou mudado de sessão).
    fn briefing_ok(s: &mut Inner, sessao: u32, so_treino: bool) -> bool {
        let now_ms = s.started.elapsed().as_millis() as u64;
        s.pipe.prefs_mut().detail != drivingai_engineer::Detail::Minimal
            && s.pipe.quiet_for_briefing(now_ms)
            && s.pipe.track_now().map(|(g, _)| g) == Some(sessao)
            && (!so_treino || s.pipe.is_practice())
    }

    /// A frase está gravada (todos os pedaços) na biblioteca da língua da voz.
    pub fn has_recording(&self, text: &str) -> bool {
        let s = self.lock();
        match (speech::pieces(text), s.library.as_ref()) {
            (Some(ids), Some(lib)) => ids.iter().all(|id| lib.get(id).is_some()),
            _ => false,
        }
    }

    /// Diz o briefing do programa do dia (3.4) só se ainda for o momento (parado nas boxes, a
    /// voz calada, a mesma sessão de treino) e só se estiver gravado na língua da voz (nunca
    /// voz gerada). `false`: não disse.
    pub fn say_recorded(&self, sessao: u32, text: &str) -> bool {
        let mut s = self.lock();
        let now_ms = s.started.elapsed().as_millis() as u64;
        if !Self::briefing_ok(&mut s, sessao, true) {
            return false;
        }
        let said = self.plan_speech(&mut s, text);
        if matches!(said, Speech::Generated { .. }) {
            return false;
        }
        s.pipe.set_conversation_duration(now_ms, said.duration());
        self.dizer(&mut s, said);
        s.last_radio = s.pipe.na_lingua(text).unwrap_or_else(|| text.to_string());
        true
    }

    /// A língua da voz (para escrever as frases que não são de tempo real).
    pub fn lingua(&self) -> drivingai_engineer::Lingua {
        self.lingua
    }

    /// Diz uma frase que não é tempo real (briefing antes de sair): voz da conversa, só se
    /// ainda for o momento (parado nas boxes, a voz calada, a mesma sessão). O texto tem de vir
    /// já na língua da voz ([`Self::lingua`]). Com o detalhe no mínimo não diz nada.
    pub fn say_conversation(&self, sessao: u32, text: &str) -> bool {
        let mut s = self.lock();
        let now_ms = s.started.elapsed().as_millis() as u64;
        if !Self::briefing_ok(&mut s, sessao, false) {
            return false;
        }
        let said = self.plan_conversation(&mut s, text);
        s.pipe
            .set_conversation_duration(now_ms, said.duration() + GENERATED_MARGIN);
        self.dizer(&mut s, said);
        s.last_radio = text.to_string();
        true
    }

    /// O que não é tempo real (resumo do fim da sessão, conversa): voz gerada, que pode ir
    /// à cloud (ElevenLabs pelo nosso servidor). Nunca para o que se diz em pista.
    fn plan_conversation(&self, s: &mut Inner, text: &str) -> Speech {
        voz_gerada(text, self.lingua, s.pipe.prefs_mut(), true)
    }

    fn voice_note(&self, library_note: &str) -> String {
        let v = self.speaker.state();
        if let Some(e) = v.device_error {
            return format!("Sem saída de som: {e}");
        }
        let mut note = library_note.to_string();
        if let Some(e) = v.synth_error {
            note.push_str(&format!(" · frases novas sem voz: {e}"));
        }
        if v.silent > 0 {
            note.push_str(&format!(" · {} mensagens por dizer", v.silent));
        }
        if let Some(e) = v.last_error {
            note.push_str(&format!(" (último problema: {e})"));
        }
        note
    }

    /// Velocidade da voz (80–150 %) e volume (0–100 %).
    pub fn set_voice(&self, rate_pct: u8, volume_pct: u8) {
        let mut s = self.lock();
        let p = s.pipe.prefs_mut();
        p.voice_rate_pct = rate_pct.clamp(80, 150);
        p.voice_volume_pct = volume_pct.min(100);
        let pending = Self::prefs_to_save(&mut s);
        drop(s);
        self.write_prefs(pending);
    }

    /// O engenheiro volta a falar de um tema calado. Guarda já. `false`: o id não é um tema
    /// que se possa calar.
    pub fn unmute_topic(&self, id: &str) -> bool {
        let Some(tema) = tema_que_se_cala(id) else {
            return false;
        };
        let pending = {
            let mut s = self.lock();
            s.pipe.prefs_mut().unmute(tema);
            Self::prefs_to_save(&mut s)
        };
        self.write_prefs(pending);
        true
    }

    /// O que há para escrever, se as preferências mudaram desde a última vez (janela ou
    /// pedido por voz). Só compara: a escrita no disco faz-se fora do lock.
    /// Guarda o que o engenheiro aprendeu, se mudou desde a última escrita. Uma escrita de
    /// cada vez, com o texto tirado já dentro dela: nunca se grava por cima uma fotografia
    /// mais velha. Nunca chamar com o `inner` trancado.
    fn save_usage(&self) {
        let mut falhou = self.usage_io.lock().unwrap_or_else(|e| e.into_inner());
        let pending = {
            let s = self.lock();
            let text = s.pipe.usage().to_text();
            if text == s.usage_saved {
                return;
            }
            s.prefs_file.as_ref().map(|f| (usage_file(f), text))
        };
        let Some((f, text)) = pending else {
            return;
        };
        match write_atomic(&f, &text) {
            Ok(()) => {
                self.lock().usage_saved = text;
                *falhou = false;
            }
            Err(e) => {
                if !*falhou {
                    self.log.warn("aprendizagem", format!("não guardada: {e}"));
                }
                *falhou = true;
            }
        }
    }

    /// Propostas do que o engenheiro aprendeu com o uso (ids estáveis, para a janela).
    pub fn suggestions(&self) -> Vec<String> {
        self.lock()
            .pipe
            .suggestions()
            .into_iter()
            .map(|s| s.id())
            .collect()
    }

    /// O piloto aceitou (`true`) ou recusou uma proposta. Guarda já.
    pub fn answer_suggestion(&self, id: &str, accept: bool) -> bool {
        let Some(sug) = drivingai_engineer::learn::Suggestion::from_id(id) else {
            return false;
        };
        let (prefs, ok) = {
            let mut s = self.lock();
            let ok = if accept {
                s.pipe.accept_suggestion(sug)
            } else {
                s.pipe.decline_suggestion(sug);
                true
            };
            (Self::prefs_to_save(&mut s), ok)
        };
        self.write_prefs(prefs);
        self.save_usage();
        ok
    }

    /// Esquecer tudo o que aprendeu. Guarda já.
    pub fn forget_usage(&self) {
        self.lock().pipe.forget_usage();
        self.save_usage();
    }

    fn prefs_to_save(s: &mut Inner) -> Option<(PathBuf, String)> {
        s.prefs_checked = Instant::now();
        let text = s.pipe.prefs_mut().to_text();
        if text == s.prefs_saved {
            return None;
        }
        Some((s.prefs_file.clone()?, text))
    }

    /// Escreve (sem o lock) e regista o que ficou no disco. Se falhar, volta a tentar na
    /// verificação seguinte; o aviso só se repete se o erro mudar.
    fn write_prefs(&self, pending: Option<(PathBuf, String)>) {
        let Some((file, text)) = pending else {
            return;
        };
        let r = write_atomic(&file, &text);
        let mut s = self.lock();
        match r {
            Ok(()) => {
                s.prefs_saved = text;
                s.prefs_error = None;
                // Por enviar para a conta (a thread das preferências trata disso).
                let _ = std::fs::write(file.with_extension("pendente"), b"");
            }
            Err(e) => {
                let e = e.to_string();
                if s.prefs_error.as_deref() != Some(e.as_str()) {
                    self.log.warn("preferências", format!("não guardadas: {e}"));
                    s.prefs_error = Some(e);
                }
            }
        }
    }

    /// As preferências como ficam guardadas (para a conta).
    pub fn prefs_text(&self) -> String {
        self.lock().pipe.prefs_mut().to_text()
    }

    /// Há mudanças por enviar para a conta?
    pub fn prefs_pending(&self) -> bool {
        self.prefs_pending_file().is_some_and(|f| f.exists())
    }

    /// O texto enviado chegou à conta: deixa de haver mudanças por enviar, a menos que o
    /// piloto tenha mudado algo entretanto (aí fica para o envio seguinte).
    pub fn prefs_sent(&self, enviado: &str) {
        let s = self.lock();
        if s.pipe.prefs().to_text() == enviado
            && let Some(f) = s.prefs_file.as_ref()
        {
            let _ = std::fs::remove_file(f.with_extension("pendente"));
        }
    }

    /// Esquece as mudanças por enviar (vieram da conta, ou a conta recusou).
    pub fn prefs_forget_pending(&self) {
        if let Some(f) = self.prefs_pending_file() {
            let _ = std::fs::remove_file(f);
        }
    }

    /// A conta cujas preferências este PC tem (para não as levar para outra conta).
    pub fn prefs_account(&self) -> Option<String> {
        let f = self.lock().prefs_file.clone()?.with_extension("conta");
        let t = std::fs::read_to_string(f).ok()?;
        let t = t.trim();
        (t.len() == 36 && t.bytes().all(|b| b.is_ascii_hexdigit() || b == b'-'))
            .then(|| t.to_string())
    }

    pub fn set_prefs_account(&self, uid: &str) {
        if let Some(f) = self.lock().prefs_file.clone() {
            let _ = write_atomic(&f.with_extension("conta"), uid);
        }
    }

    fn prefs_pending_file(&self) -> Option<PathBuf> {
        self.lock()
            .prefs_file
            .as_ref()
            .map(|f| f.with_extension("pendente"))
    }

    /// As preferências que vieram da conta (outro PC): aplicam-se e ficam no ficheiro, sem
    /// as voltar a enviar. O modo de condução fica (segue a sessão).
    pub fn replace_prefs_from_cloud(&self, text: &str) {
        let pending = {
            let mut s = self.lock();
            let mode = s.pipe.prefs_mut().mode;
            let mut novas = DriverPrefs::from_text(text);
            novas.mode = mode;
            *s.pipe.prefs_mut() = novas;
            let texto = s.pipe.prefs_mut().to_text();
            s.prefs_saved = texto.clone();
            s.prefs_file.clone().map(|f| (f, texto))
        };
        if let Some((f, t)) = pending
            && let Err(e) = write_atomic(&f, &t)
        {
            self.log.warn("preferências", format!("não guardadas: {e}"));
        }
        self.log.info("preferências", "recebidas da conta");
    }

    /// Guarda já, se mudaram (ao sair da app).
    pub fn save_prefs_now(&self) {
        let pending = Self::prefs_to_save(&mut self.lock());
        self.write_prefs(pending);
        self.save_usage();
    }

    /// Pontos da verificação do PC sobre a voz: (título, estado, detalhe, o que fazer).
    /// Se já chegou algum pacote do jogo desde que a app abriu (passou a firewall).
    pub fn game_heard(&self) -> bool {
        self.lock().last_data.is_some()
    }

    pub fn voice_checks(&self) -> Vec<(&'static str, &'static str, String, String)> {
        let v = self.speaker.state();
        let has_library = self.lock().library.is_some();
        let mut out = Vec::new();
        out.push(match &v.device_error {
            None => (
                "Saída de som",
                "verde",
                "a voz toca no dispositivo de som por defeito".into(),
                String::new(),
            ),
            Some(e) => (
                "Saída de som",
                "vermelho",
                e.clone(),
                "Liga os auscultadores ou colunas e reabre o LapsMate.".into(),
            ),
        });
        out.push(if has_library {
            (
                "Voz gravada",
                "verde",
                self.lock().library_note.clone(),
                String::new(),
            )
        } else {
            (
                "Voz gravada",
                "amarelo",
                self.lock().library_note.clone(),
                "Reinstala o LapsMate para repor a voz gravada.".into(),
            )
        });
        // Em pista só frases gravadas; a voz gerada diz o resumo, o desafio e o plano de corrida.
        out.push(match &v.synth_error {
            None => (
                "Voz gerada na hora",
                "verde",
                "diz o resumo, o desafio e o plano de corrida; em pista, só frases gravadas".into(),
                String::new(),
            ),
            Some(e) => (
                "Voz gerada na hora",
                "amarelo",
                e.clone(),
                "O resumo, o desafio e o plano de corrida ficam por dizer até haver a voz da cloud ou uma voz do Windows nesta língua.".into(),
            ),
        });
        out
    }

    /// Modo de condução escolhido na janela (só ids conhecidos).
    pub fn set_mode(&self, id: &str) -> bool {
        if id == "auto" {
            self.lock().pipe.set_driving_mode(None);
            self.log.info("modo", "automático (pela sessão)");
            return true;
        }
        match DrivingMode::from_id(id) {
            Some(m) => {
                self.lock().pipe.set_driving_mode(Some(m));
                self.log.info("modo", m.label());
                true
            }
            None => false,
        }
    }

    /// UDP Action do botão para falar (1 a 12).
    pub fn set_talk_action(&self, action: u8) -> bool {
        self.lock().pipe.set_talk_action(action)
    }

    /// O que a thread do volante diz: o botão mudou, o tempo passou com ele carregado, ou o
    /// volante ligou-se, desligou-se ou está a ser escolhido.
    pub fn on_wheel(&self, aviso: Aviso) {
        let mut s = self.lock();
        let now_ms = s.started.elapsed().as_millis() as u64;
        aviso.aplicar(&mut s.pipe, now_ms);
        if let Aviso::Estado(e) = aviso {
            s.volante = e;
            match e {
                Estado::Ligado => self.log.info("botão", "volante ligado"),
                Estado::Desligado => self.log.warn(
                    "botão",
                    "volante escolhido não encontrado; no F1 25 conta a UDP Action",
                ),
                Estado::SemBotao | Estado::AEscolher => {}
            }
        }
        self.after_packet(&mut s, Vec::new(), now_ms);
    }

    /// Botão do volante a seguir (`None`: nenhum).
    pub fn set_wheel_button(&self, b: Option<&BotaoVolante>) -> Result<(), Falha> {
        self.volante.get().ok_or(Falha::parou())?.usar(b)?;
        match b {
            Some(b) => self.log.info(
                "botão",
                format!("volante {} ({}), botão {}", b.nome, b.dispositivo, b.botao),
            ),
            None => self.log.info("botão", "sem botão do volante"),
        }
        Ok(())
    }

    /// Espera que o piloto carregue num botão do volante (bloqueia até 10 s).
    pub fn choose_wheel_button(&self) -> Result<BotaoVolante, Falha> {
        let r = self.volante.get().ok_or(Falha::parou())?.escolher();
        if let Err(f) = &r {
            // Vai com o "Reportar problema": diz que volantes o Windows deixou abrir.
            self.log.warn(
                "botão",
                format!(
                    "nenhum botão escolhido ({}); volantes abertos: [{}]",
                    f.erro,
                    f.volantes.join(", ")
                ),
            );
        }
        r
    }

    pub fn live_url(&self) -> Option<String> {
        self.lock().live_url.clone()
    }
}

/// Uma frase para a voz gerada na hora. O `text` é o que a janela mostra ("1 minuto e 35,306
/// segundos"); a voz recebe-o com os tempos por extenso e às décimas ("um minuto e trinta e
/// cinco vírgula três"): em algarismos saíam gaguejados.
fn voz_gerada(
    text: &str,
    lingua: drivingai_engineer::Lingua,
    prefs: &drivingai_engineer::DriverPrefs,
    conversation: bool,
) -> Speech {
    Speech::Generated {
        text: drivingai_engineer::para_voz(text, lingua),
        speed: (f32::from(prefs.voice_rate_pct) / 100.0)
            .clamp(drivingai_voice::MIN_SPEED, drivingai_voice::MAX_SPEED),
        volume: f32::from(prefs.voice_volume_pct.min(100)) / 100.0,
        conversation,
    }
}

/// Como dizer na língua da voz um conselho de curva (o motor escreve-os em PT-PT): ver
/// `speech::advice_in`, com os textos dos pedaços desta biblioteca (só os que têm `.ogg`).
fn tradutor(
    lingua: drivingai_engineer::Lingua,
    voz_le_pt: bool,
    library: Option<&Library>,
) -> drivingai_pipeline::Traduzir {
    let textos: std::collections::HashMap<String, String> = library
        .map(|l| {
            l.texts()
                .map(|(id, t)| (id.to_string(), t.to_string()))
                .collect()
        })
        .unwrap_or_default();
    Arc::new(move |m: &str| {
        drivingai_engineer::speech::advice_in(m, lingua, voz_le_pt, &|id| textos.get(id).cloned())
    })
}

/// As frases que se podem dizer em pista: as que têm todos os pedaços nesta biblioteca (`caladas`
/// conta as outras, mas só as que eram para sair: ver [`Recorded::can_say`]). Diz também quanto dura
/// cada uma ([`Recorded::ms`]). Sem biblioteca (instalação estragada), a voz do Windows lê as
/// portuguesas.
fn gravadas(voz_le_pt: bool, library: Option<&Library>, caladas: Arc<AtomicU64>) -> Recorded {
    // Uma vez por língua: de cada pedaço, quanto dura e a pausa que leva a seguir.
    let pedacos: Option<Arc<std::collections::HashMap<String, (Duration, Duration)>>> = library
        .map(|l| {
            let tabela = l.durations().map(|(id, d, p)| (id.to_string(), (d, p)));
            Arc::new(tabela.collect())
        });
    let duracoes = pedacos.clone();
    Recorded::new(move |text| match &pedacos {
        Some(t) => speech::pieces(text).is_some_and(|p| p.iter().all(|id| t.contains_key(id))),
        None => voz_le_pt,
    })
    .on_missing(move || {
        caladas.fetch_add(1, Ordering::Relaxed);
    })
    .with_ms(move |text| {
        let dura = match &duracoes {
            Some(t) => {
                let ids = speech::pieces(text)?;
                let (ultimo, antes) = ids.split_last()?;
                let mut soma = t.get(ultimo)?.0;
                for id in antes {
                    let (som, pausa) = t.get(id)?;
                    soma += *som + *pausa;
                }
                soma
            }
            // Estimativa da voz do Windows, que demora a começar.
            None => {
                let letras = u32::try_from(text.chars().count()).ok()?;
                Duration::from_millis(speech::MS_PER_CHAR.into()) * letras + GENERATED_MARGIN
            }
        };
        u32::try_from(dura.as_micros().div_ceil(1_000)).ok()
    })
}

/// Lê a biblioteca de voz (manifesto + `.ogg`). Sem ela, tudo vai para a voz gerada na hora.
fn load_library(dir: Option<PathBuf>, lang: &str, log: &Log) -> (Option<Library>, String) {
    let Some(dir) = dir else {
        log.warn("voz", "biblioteca de voz não encontrada");
        return (None, "Sem voz gravada instalada".into());
    };
    match Library::load(&dir) {
        Ok(lib) if !lib.language().eq_ignore_ascii_case(lang) => {
            log.warn(
                "voz",
                format!("biblioteca de voz em {} (esperado {lang})", lib.language()),
            );
            (None, format!("A voz gravada instalada não é {lang}"))
        }
        Ok(lib) => {
            let missing = lib.missing_files().len();
            log.info(
                "voz",
                format!(
                    "voz {} com {} pedaços ({missing} ficheiros em falta)",
                    lib.language(),
                    lib.len()
                ),
            );
            let note = format!("Voz gravada {} ({} pedaços)", lib.language(), lib.len());
            (Some(lib), note)
        }
        Err(e) => {
            log.warn("voz", format!("biblioteca de voz ilegível: {e}"));
            (None, format!("Voz gravada ilegível: {e}"))
        }
    }
}

/// Abre a porta do jogo no próprio PC; ocupada, insiste até `prazo`.
fn abrir_porta(porta: u16, prazo: Duration) -> std::io::Result<UdpSocket> {
    let inicio = Instant::now();
    loop {
        match UdpSocket::bind(("127.0.0.1", porta)) {
            Err(_) if inicio.elapsed() < prazo => thread::sleep(Duration::from_millis(100)),
            r => return r,
        }
    }
}

/// O que fica no registo de cada sessão do F1 25: o valor de `m_formula` tal como o jogo o
/// mandou, o nome dele na especificação e o carro com que as voltas se guardam.
fn nota_categoria(f: drivingai_telemetry_f1::Formula, pista: i8) -> String {
    format!(
        "sessão: m_formula {} ({}), carro {}, pista:{pista}",
        f.0,
        f.spec_name(),
        f.car_key()
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use drivingai_telemetry_f1::Formula;

    #[test]
    fn abrir_a_app_logo_depois_de_a_fechar_espera_pela_porta_do_jogo() {
        // A app anterior ainda está no último envio, com a porta aberta.
        let anterior = UdpSocket::bind(("127.0.0.1", 0)).unwrap();
        let porta = anterior.local_addr().unwrap().port();
        assert!(abrir_porta(porta, Duration::ZERO).is_err(), "ocupada");
        let fecha = thread::spawn(move || {
            thread::sleep(Duration::from_millis(300));
            drop(anterior);
        });
        assert!(abrir_porta(porta, Duration::from_secs(30)).is_ok());
        fecha.join().unwrap();
    }

    #[test]
    fn o_registo_diz_a_categoria_de_cada_sessao() {
        assert_eq!(
            nota_categoria(Formula::F2, 3),
            "sessão: m_formula 2 (F2), carro f2, pista:3"
        );
        assert_eq!(
            nota_categoria(Formula(8), 3),
            "sessão: m_formula 8 (F1 World), carro formula-8, pista:3"
        );
    }

    /// Sem o jogo a enviar nada (menus, a experimentar o botão), um pedido faz-se na mesma, sem ele ter de voltar
    /// a carregar no botão.
    #[test]
    fn sem_jogo_um_pedido_por_voz_tambem_se_faz() {
        struct Percebe;
        impl drivingai_stt::listener::Transcriber for Percebe {
            fn transcribe(&mut self, _: &[f32], _: &str) -> Result<String, String> {
                Ok("modo atacar".into())
            }
        }
        let log = Arc::new(Log::default());
        let conta = crate::conta::Conta::new(log.clone());
        let a = Agent::start(log, None, "pt-PT", None, conta);
        let l = drivingai_stt::Listener::with(Box::new(Percebe), "pt-PT");
        let audio = drivingai_stt::Audio {
            mono: vec![0.1; 16_000],
            rate: drivingai_stt::SAMPLE_RATE,
            ..Default::default()
        };
        l.submit(audio).unwrap();
        a.lock().ouvido = Some(l);
        let t = Instant::now();
        while a.lock().pipe.prefs_mut().mode != DrivingMode::Attack {
            let s = a.lock();
            assert!(
                t.elapsed() < PORTA_OCUPADA + Duration::from_secs(4),
                "{:?}",
                s.udp_error
            );
            drop(s);
            thread::sleep(Duration::from_millis(20));
        }
        assert_eq!(a.ouvido().vista().surdo, None);
    }

    /// A app a correr numa porta livre, sem voz nem modelo, com o registo dela.
    fn a_correr_na_porta() -> (Arc<Agent>, u16, Arc<Log>) {
        let livre = UdpSocket::bind(("127.0.0.1", 0)).unwrap();
        let porta = livre.local_addr().unwrap().port();
        drop(livre);
        let log = Arc::new(Log::default());
        let conta = crate::conta::Conta::new(log.clone());
        let a = Agent::start_na_porta(porta, log.clone(), None, "pt-PT", None, conta);
        (a, porta, log)
    }

    /// Outra app tem a porta do F1 25: a janela di-lo, os outros jogos funcionam na mesma, e a app liga-se
    /// sozinha quando essa app se fecha.
    #[test]
    fn com_a_porta_ocupada_a_app_espera_por_ela() {
        let outra = UdpSocket::bind(("127.0.0.1", 0)).unwrap();
        let porta = outra.local_addr().unwrap().port();
        let log = Arc::new(Log::default());
        let conta = crate::conta::Conta::new(log.clone());
        let a = Agent::start_na_porta(porta, log.clone(), None, "pt-PT", None, conta);
        espera("não disse que a porta está ocupada", || {
            a.status().porta_ocupada == Some(porta)
        });
        assert_eq!(a.status().erro_telemetria, None);
        // Com outro jogo ligado não há nada a dizer.
        let mut b = 2026_u16.to_le_bytes().to_vec();
        b.extend([25, 1, 0, 1, 3]);
        b.resize(27, 0);
        b.extend([0, 255]);
        b.extend(b"BUTN");
        b.resize(45, 0);
        a.feed(Game::IRacing, &[parse(&b).unwrap()], None, None);
        let s = a.status();
        assert!(s.jogo_ligado && s.porta_ocupada.is_none());
        // O ciclo continua vivo: repara que esse jogo se calou.
        espera("o ciclo parou", || a.status().porta_ocupada == Some(porta));
        drop(outra);
        espera("não se ligou sozinha", || {
            a.status().porta_ocupada.is_none()
        });
        let jogo = UdpSocket::bind(("127.0.0.1", 0)).unwrap();
        espera("não ouviu o F1 25", || {
            let _ = jogo.send_to(&b, ("127.0.0.1", porta));
            a.status().jogo == Some("F1 25")
        });
        let ocupada = |l: &&drivingai_diag::Entry| l.text.contains("ocupada");
        assert_eq!(log.snapshot().iter().filter(ocupada).count(), 1);
    }

    /// Espera que isto se cumpra.
    fn espera(o_que: &str, pronto: impl Fn() -> bool) {
        let t = Instant::now();
        while !pronto() {
            assert!(t.elapsed() < Duration::from_secs(20), "{o_que}");
            thread::sleep(Duration::from_millis(5));
        }
    }

    /// O jogo a enviar em 2025: nem a janela nem o ecrã ao vivo dizem que está ligado, e dizem o formato que
    /// chega. Em pausa, enquanto ele o muda, continuam a dizer o que fazer. Em 2026, verde logo.
    #[test]
    fn o_jogo_so_esta_ligado_com_pacotes_que_se_percebem() {
        // Um evento de botões (nenhum carregado), com o cabeçalho deste formato. Sintético.
        let evento = |formato: u16| {
            let mut b = formato.to_le_bytes().to_vec();
            b.extend([25, 1, 0, 1, 3]);
            b.resize(27, 0);
            b.extend([0, 255]);
            b.extend(b"BUTN");
            b.resize(45, 0);
            b
        };
        assert!(parse(&evento(2026)).is_ok() && parse(&evento(2025)).is_err());
        let (a, porta, log) = a_correr_na_porta();
        let jogo = UdpSocket::bind(("127.0.0.1", 0)).unwrap();
        let manda = |formato: u16| {
            let _ = jogo.send_to(&evento(formato), ("127.0.0.1", porta));
        };
        let ecra = || a.lock().hub.aviso_json().1.to_string();
        let aviso = |id: &str| {
            format!(
                r#"{{"formato":{{"id":"{id}","curto":"formatoCurto","formato":2025,"jogo":0}}}}"#
            )
        };
        let formato = || a.status().formato.map(|e| (e.id, e.formato));
        espera("não viu o formato 2025", || {
            manda(2025);
            assert!(!a.status().jogo_ligado);
            formato() == Some(("formato", 2025))
        });
        // Um de 2026 perdido no meio não o faz ligado.
        manda(2026);
        for _ in 0..20 {
            manda(2025);
            let s = a.status();
            assert!(!s.jogo_ligado && s.jogo.is_none() && s.volta.is_none());
            thread::sleep(Duration::from_millis(5));
        }
        espera("o ecrã ao vivo não o disse", || {
            manda(2025);
            ecra() == aviso("formato")
        });
        // Mas há alguém a jogar: nada de atualizações, e a descarga vai devagar.
        assert!(a.a_jogar() && a.game_heard());
        // Pausa: o jogo cala-se, e a janela e o ecrã continuam a dizer onde se muda.
        espera("a pausa apagou o que fazer", || {
            let e = a.status().formato.expect("o que fazer desapareceu");
            assert_eq!(e.formato, 2025);
            e.calado && ecra() == aviso("formatoCalado")
        });
        assert!(!a.status().jogo_ligado);
        // Muda nas definições do jogo.
        espera("não ficou verde", || {
            manda(2026);
            let s = a.status();
            s.jogo_ligado && s.formato.is_none() && s.jogo == Some("F1 25")
        });
        espera("o aviso ficou no ecrã", || {
            manda(2026);
            ecra() == "{}"
        });
        // Outra vez em 2025, e a seguir abre outro jogo: já não é do F1 que se fala.
        espera("não viu o formato 2025 outra vez", || {
            manda(2025);
            formato() == Some(("formato", 2025))
        });
        let evento = parse(&evento(2026)).unwrap();
        a.feed(Game::IRacing, &[evento], None, None);
        let s = a.status();
        assert!(s.jogo_ligado && s.formato.is_none() && s.jogo == Some("iRacing"));
        let linhas: Vec<_> = log.snapshot().into_iter().map(|e| e.text).collect();
        let formato = linhas.iter().filter(|t| t.contains("formato 2025"));
        assert_eq!(formato.count(), 2, "{linhas:?}");
    }

    /// Fala enquanto o modelo desce: o ecrã ao vivo diz porquê e quanto falta, e a voz manda-o lá ver. As duas
    /// coisas ou nenhuma.
    #[test]
    fn quem_fala_antes_de_haver_ouvido_fica_a_saber_porque() {
        use crate::ouvido::Ouvido;
        let (a, _, log) = a_correr_na_porta();
        let ecra = || a.lock().hub.aviso_json().1.to_string();
        let falta = |n: u64| format!(r#"{{"ouvido":{{"id":"descarregar","falta":{n},"mb":0}}}}"#);
        let fala = |eventos: &[PttEvent]| {
            let mut s = a.lock();
            let now_ms = s.started.elapsed().as_millis() as u64;
            a.sync_listener(&mut s, eventos, now_ms);
        };
        // A frase já está na fila? (Já lá estando, não se põe outra.)
        let manda_ver = || {
            let mut s = a.lock();
            let now_ms = s.started.elapsed().as_millis() as u64;
            !s.pipe.on_driver_with_no_listener(true, now_ms)
        };
        let larga = PttEvent::TalkEnd { held_ms: 900 };
        // A conferir o que já cá está: daqui a nada já não havia porquê no ecrã.
        fala(&[PttEvent::TalkStart]);
        fala(&[larga]);
        assert_eq!(ecra(), "{}");
        assert_eq!(a.status().sem_ouvido.unwrap().id, "conferir");
        // A descarregar. Sem ele falar, só a janela o diz.
        a.ouvido.desceu(40);
        assert_eq!(a.status().sem_ouvido.unwrap().falta, 60);
        thread::sleep(AVISAR * 2);
        assert_eq!(ecra(), "{}");
        // Um toque é "repete", e não é falar.
        fala(&[PttEvent::Repeat]);
        assert_eq!(ecra(), "{}");
        fala(&[PttEvent::TalkStart]);
        assert_eq!(ecra(), falta(60));
        fala(&[larga]);
        assert!(manda_ver());
        // A percentagem anda com a descarga, mesmo sem pacotes do jogo.
        a.ouvido.desceu(55);
        espera("a percentagem não andou", || ecra() == falta(45));
        // Já o ouve: o aviso sai, e a frase que ainda não se disse também.
        struct Percebe;
        impl drivingai_stt::listener::Transcriber for Percebe {
            fn transcribe(&mut self, _: &[f32], _: &str) -> Result<String, String> {
                Ok(String::new())
            }
        }
        let l = drivingai_stt::Listener::with(Box::new(Percebe), "pt-PT");
        a.ha_ouvido(Some(l));
        assert_eq!(ecra(), "{}");
        let s = a.status();
        assert!(s.microfone && s.sem_ouvido.is_none());
        assert!(!manda_ver(), "a frase ficou na fila");
        // O registo diz porquê, sem repetir a percentagem nem nada do que ele disse.
        let linhas: Vec<_> = log.snapshot().into_iter().map(|e| e.text).collect();
        let deu = |id: &str| {
            linhas
                .iter()
                .any(|t| t.ends_with(&format!("não o ouço: {id}")))
        };
        assert!(deu("conferir") && deu("descarregar"), "{linhas:?}");
        // Sem ouvido nenhum, também há uma razão.
        let o = Ouvido::default();
        o.avariou();
        assert_eq!(o.vista().porque().unwrap().id, "avaria");
    }

    /// Quem fala e não é percebido ouve "Não percebi, podes repetir?", e o registo não leva o que ele disse.
    #[test]
    fn quem_fala_tem_sempre_uma_resposta() {
        let mut p = Pipeline::new(LiveHub::new(), DriverPrefs::default(), 25);
        let o = crate::ouvido::Ouvido::default();
        let ouve = |what: What, cut: bool| Heard {
            what,
            cut,
            note: None,
        };
        for (h, surdo) in [
            (What::Nothing, None),
            (What::Late, None),
            (What::Failed("avariou".into()), Some("reconhecimento")),
            (What::NoMic("não abriu".into()), Some("microfone")),
        ] {
            let r = atende(&mut p, &o, ouve(h.clone(), false), 1_000);
            assert!(
                r.is_err_and(|n| n.ends_with("→ Não percebi, podes repetir?")),
                "{h:?}"
            );
            assert_eq!(o.vista().surdo, surdo, "{h:?}");
        }
        let diz = |t: &str| What::Text(t.into());
        let r = atende(&mut p, &o, ouve(diz("Modo corrida."), false), 2_000);
        assert_eq!(r, Ok("pedido por voz → Modo corrida.".into()));
        assert_eq!(o.vista().surdo, None);
        let r = atende(&mut p, &o, ouve(diz("o segredo dele"), false), 3_000);
        assert!(r.is_ok_and(|n| !n.contains("segredo")));
        // A uma ordem de paragem pode faltar o "não" do princípio: não se aceita.
        let pede = |cut, ms| {
            atende(
                &mut Pipeline::new(LiveHub::new(), DriverPrefs::default(), 25),
                &o,
                ouve(diz("Vou às boxes."), cut),
                ms,
            )
            .unwrap()
        };
        assert!(pede(true, 4_000).ends_with("→ Não percebi, podes repetir?"));
        assert!(!pede(false, 5_000).ends_with("→ Não percebi, podes repetir?"));
        // O que ele cortou para falar espera pela resposta tanto tempo como ela vale.
        let vale = drivingai_stt::listener::TOO_LATE.as_millis();
        assert_eq!(vale, u128::from(drivingai_engineer::arbiter::HEAR_OUT_MS));
    }

    #[test]
    fn so_se_voltam_a_ligar_temas_da_lista() {
        let mut prefs = DriverPrefs::default();
        assert!(calados(&prefs).is_empty(), "nada calado, nada na janela");
        prefs.mute(Topic::Tyres);
        prefs.mute(Topic::Braking);
        prefs.mute(Topic::Safety);
        assert_eq!(calados(&prefs), ["travagem", "pneus"]);
        // Tudo o que a janela mostra se pode voltar a ligar.
        for t in Topic::ALL {
            assert_eq!(tema_que_se_cala(t.id()).is_some(), !t.mandatory(), "{t:?}");
        }
        for id in [
            "",
            "Pneus",
            "pneus ",
            "pneus,travagem",
            "../pneus",
            "calar:pneus",
            "🏎️",
        ] {
            assert_eq!(tema_que_se_cala(id), None, "{id}");
        }
        assert_eq!(tema_que_se_cala(&"x".repeat(1_000_000)), None);
    }

    #[test]
    fn a_janela_mostra_os_pneus_e_o_combustivel_que_se_mediram() {
        assert_eq!(carro(CarroNaJanela::default()), (None, None));
        let stint = |agora, fim, lado| drivingai_engineer::StintView {
            worst_now: agora,
            worst_at_end: fim,
            left_right_diff: lado,
        };
        let c = |pneus, combustivel, nao_chega| {
            carro(CarroNaJanela {
                pneus: Some(pneus),
                combustivel: Some(combustivel),
                nao_chega,
                a_poupar: false,
                sem_medida: false,
            })
        };
        let (p, f) = c(stint(30.4, Some(49.6), 2.9), (12.38, Some(10)), false);
        let pneus = |gastos, no_fim, esquerda| PneusView {
            gastos,
            no_fim,
            esquerda,
        };
        assert_eq!(p, Some(pneus(30, Some(50), None)));
        let f = f.unwrap();
        assert_eq!((f.voltas, f.faltam, f.em_falta), (12.3, Some(10), None));
        // Não chega: diz-se quanto falta. Um desgaste impossível não passa dos 100 %.
        let (p, f) = c(stint(80.0, Some(130.0), -4.2), (9.55, Some(10)), true);
        assert_eq!(p, Some(pneus(80, Some(100), Some(-4))));
        assert!((f.unwrap().em_falta.unwrap() - 0.5).abs() < 1e-3);
        // Falta tão pouco que pode ser o erro da medida, e a voz não o diz: a janela também não.
        for n in [9.9999, 9.95, 9.75] {
            let (_, f) = c(stint(1.0, None, 0.0), (n, Some(10)), false);
            assert_eq!(f.unwrap().em_falta, None, "{n}");
        }
        // Chega por ele estar a poupar, ou ainda não se sabe se chega sem isso: a janela di-lo, e não só o
        // número.
        for (nao_chega, a_poupar) in [(false, true), (false, false), (true, true)] {
            for sem_medida in [false, true] {
                let (_, f) = carro(CarroNaJanela {
                    pneus: None,
                    combustivel: Some((8.35, Some(8))),
                    nao_chega,
                    a_poupar,
                    sem_medida,
                });
                let f = f.unwrap();
                assert_eq!(f.a_poupar, a_poupar && !nao_chega);
                assert_eq!(f.sem_medida, sem_medida && !nao_chega);
            }
        }
        // Sem se saber quantas voltas faltam, só o que há; antes de haver medidas, sem previsão.
        let (p, f) = c(stint(1.0, None, 0.0), (f32::NAN, None), false);
        assert_eq!(p, Some(pneus(1, None, None)));
        assert!(f.unwrap().em_falta.is_none());
        let textos = include_str!("../ui/textos.js");
        let js = include_str!("../ui/app.js");
        for chave in [
            "pneus",
            "pneusFim",
            "esquerda",
            "direita",
            "combustivel",
            "porFazer",
            "emFalta",
            "aPoupar",
            "semMedida",
        ] {
            assert_eq!(textos.matches(&format!("\"carro.{chave}\": \"")).count(), 4);
            assert!(js.contains(&format!("\"carro.{chave}\"")), "{chave}");
        }
    }

    /// A janela só mostra os temas que conhece: um tema novo sem nome nas 4 línguas ficava
    /// calado sem se ver.
    #[test]
    fn a_janela_tem_o_nome_de_cada_tema_que_se_cala() {
        let js = include_str!("../ui/app.js");
        let textos = include_str!("../ui/textos.js");
        for t in Topic::ALL.into_iter().filter(|t| !t.mandatory()) {
            let nome = js
                .split_once(&format!("\"{}\": \"", t.id()))
                .and_then(|(_, resto)| resto.split_once('"'))
                .unwrap_or_else(|| panic!("{t:?} não está em TEMAS (app.js)"))
                .0;
            let chave = format!("\"tema.{nome}\": \"");
            assert_eq!(textos.matches(&chave).count(), 4, "{t:?}");
        }
        for chave in ["titulo", "ajuda", "ligar", "ligarTema"] {
            let chave = format!("\"calados.{chave}\": \"");
            assert_eq!(textos.matches(&chave).count(), 4, "{chave}");
        }
    }

    /// O que se vê antes de parar tem texto nas 4 línguas: cada frase, cada pneu e cada composto.
    #[test]
    fn a_janela_tem_os_textos_da_paragem() {
        let textos = include_str!("../ui/textos.js");
        for chave in [
            "titulo",
            "ajuda",
            "pedida",
            "janela",
            "janelaVolta",
            "compostos",
            "faltaComposto",
            "gasto",
            "danoAsa",
            "asa",
            "asaAgora",
            "pneu.fe",
            "pneu.fd",
            "pneu.te",
            "pneu.td",
            "composto.macio",
            "composto.medio",
            "composto.duro",
            "composto.superMacio",
            "composto.intermedio",
            "composto.chuva",
            "composto.seco",
        ] {
            let chave = format!("\"paragem.{chave}\": \"");
            assert_eq!(textos.matches(&chave).count(), 4, "{chave}");
            assert!(!textos.contains(&format!("{chave}\"")), "{chave} vazio");
        }
    }

    #[test]
    fn a_janela_recebe_os_factos_da_paragem() {
        let v = ParagemView::from(drivingai_pipeline::Paragem {
            pedida: Some(9),
            janela: Some((8, 11)),
            compostos: vec!["macio"],
            falta_composto: true,
            gasto: Some(("te", 41)),
            dano_asa: Some(0),
            asa: Some(28),
            proxima_asa: Some(29.5),
        });
        assert_eq!(
            serde_json::to_value(&v).unwrap(),
            serde_json::json!({
                "pedida": 9, "janela": [8, 11], "compostos": ["macio"], "falta_composto": true,
                "gasto": ["te", 41], "dano_asa": 0, "asa": 28, "proxima_asa": 29.5
            })
        );
    }

    #[test]
    fn the_generated_voice_gets_the_times_in_words_and_tenths() {
        let prefs = drivingai_engineer::DriverPrefs::default();
        let mostrado = "A tua melhor volta foi a volta 3: 1 minuto e 35,306 segundos.";
        let Speech::Generated {
            text, conversation, ..
        } = voz_gerada(mostrado, drivingai_engineer::Lingua::PtPt, &prefs, true)
        else {
            panic!("não é voz gerada");
        };
        assert!(conversation);
        assert_eq!(
            text,
            "A tua melhor volta foi a volta 3: um minuto e trinta e cinco vírgula três."
        );
    }
    #[test]
    fn on_track_only_what_is_recorded_is_said_in_any_language() {
        let voz = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../voice");
        for lingua in ["pt-PT", "pt-BR", "es-ES", "en-GB"] {
            let mut lib = Library::load(&voz.join(lingua)).unwrap();
            let le_pt = drivingai_voice::reads_portuguese_text(lingua);
            let caladas = Arc::new(AtomicU64::new(0));
            let g = gravadas(le_pt, Some(&lib), caladas.clone());
            for (frase, sim) in [
                ("Curva 1: trava 100 metros mais tarde.", true),
                ("Curva 1: trava 105 metros mais tarde.", false),
                ("Carro do lado esquerdo.", true),
                ("Uma frase que ninguém gravou.", false),
            ] {
                assert_eq!(g.has(frase), sim, "{lingua}: {frase}");
                // O mesmo que a voz faria: nunca chega à voz gerada.
                let dita = lib.plan(speech::pieces(frase).as_deref(), frase, 100, 100);
                assert_eq!(matches!(dita, Speech::Recorded { .. }), sim, "{lingua}");
            }
            assert_eq!(caladas.load(Ordering::Relaxed), 2, "{lingua}");
        }
        // Sem biblioteca, a voz do Windows lê os avisos em português; nas outras línguas, nada.
        let conta = || Arc::new(AtomicU64::new(0));
        assert!(gravadas(true, None, conta()).has("Carro do lado esquerdo."));
        assert!(!gravadas(false, None, conta()).has("Carro do lado esquerdo."));
    }

    /// O árbitro sabe quanto dura cada frase antes de a dizer: o mesmo que ela demora a tocar, a
    /// qualquer velocidade. É com isto que uma frase acaba antes da travagem.
    #[test]
    fn the_arbiter_knows_how_long_each_phrase_really_takes() {
        use drivingai_engineer::speech::corrida;
        let voz = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../voice");
        for lingua in ["pt-PT", "pt-BR", "es-ES", "en-GB"] {
            let mut lib = Library::load(&voz.join(lingua)).unwrap();
            let g = gravadas(true, Some(&lib), Arc::new(AtomicU64::new(0)));
            for frase in [
                "Livre.".to_string(),
                "Curva 1: trava 100 metros mais tarde.".into(),
                "A seguir, curva 12: trava 15 metros mais cedo.".into(),
                "Curva 7: leva mais velocidade, 125 km/h no meio em vez de 110.".into(),
                corrida::com_numero(corrida::OVERTAKE_A_SAIDA, 8),
                corrida::ultima_volta(83_456).unwrap(),
            ] {
                let pedacos = speech::pieces(&frase);
                for pct in [80, 100, 150] {
                    g.set_rate(pct);
                    let toca = lib.plan(pedacos.as_deref(), &frase, pct.into(), 100);
                    assert!(matches!(toca, Speech::Recorded { .. }), "{lingua}: {frase}");
                    let (toca, conta) = (toca.duration().as_millis(), u128::from(g.ms(&frase)));
                    assert!(
                        conta >= toca && conta <= toca + 3,
                        "{lingua} {pct} %: {frase} {conta} {toca}"
                    );
                }
            }
        }
        // Sem biblioteca: a estimativa da voz do Windows, com a margem dela.
        let g = gravadas(true, None, Arc::new(AtomicU64::new(0)));
        assert_eq!(g.ms("Livre."), 6 * 65 + 1_500);
    }

    /// Perguntar se uma frase se pode dizer (para escolher outra) não é deixá-la por dizer.
    #[test]
    fn only_the_phrases_that_were_due_count_as_silenced() {
        let voz = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../voice/pt-PT");
        let lib = Library::load(&voz).unwrap();
        let caladas = Arc::new(AtomicU64::new(0));
        let g = gravadas(true, Some(&lib), caladas.clone());
        assert!(!g.can_say("Uma frase que ninguém gravou.") && g.can_say("Livre."));
        assert_eq!(caladas.load(Ordering::Relaxed), 0);
        assert!(!g.has("Uma frase que ninguém gravou."));
        assert_eq!(caladas.load(Ordering::Relaxed), 1);
    }
}
