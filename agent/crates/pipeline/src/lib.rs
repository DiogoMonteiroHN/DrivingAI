//! O agente por dentro: cada pacote do jogo passa por aqui.
//!
//! ```text
//! UDP do F1 25 → leitor → voltas (tracker) → treinador ao vivo → árbitro → rádio
//!                                                    ↘ ecrã ao vivo (20–30 Hz)
//! ```
//! Sem threads nem rede: quem chama (o gravador, a app) decide de onde vêm os pacotes e
//! o relógio, o que deixa testar tudo com sessões gravadas ou simuladas.

use std::sync::Arc;

use drivingai_core::{Lap, Sample};
use drivingai_engineer::arbiter::CORNER_KEY;
use drivingai_engineer::car_health::{CarChange, CarForm, CarHealth, FuelNow, Grip, HealthCall};
use drivingai_engineer::conditions::{Aviso, Condicoes, Previsao};
use drivingai_engineer::learn::{Suggestion, UsageLog};
use drivingai_engineer::live::too_late_for;
use drivingai_engineer::speech::Recorded;
use drivingai_engineer::spotter::{
    BLUE_KEY, CHEQUERED_KEY, COMING_IN_KEY, CarLap, CarPose, GRID_ROLL_MS, RED_KEY, Radio,
    SIDE_KEY, SpotCall, Spotter, TRACK_CLEAR_KEY, YELLOW_KEYS, close_ahead, close_behind,
};
use drivingai_engineer::steward::{Counters, Quando, Steward, StewardCall};
use drivingai_engineer::tyres::TyreWatch;
use drivingai_engineer::{
    Arbiter, Condition, Decision, DriverPrefs, DrivingMode, DrivingState, LapFacts, LiveCoach,
    Message, Priority, PttEvent, PushToTalk, Specialist, Topic, in_corner,
};
use drivingai_live::{LiveHub, LiveSnapshot, SectorColor, TeamEntry, TrackMap};
use drivingai_session::F1SessionTracker;
use drivingai_telemetry_f1::{
    Event, Formula, Header, Packet, PacketId, SessionKind, buttons, parse,
};

mod conselheiros;
mod especialistas;
mod extras;
pub mod licenca;
mod momentos;
mod painel;
mod pedidos;
pub use conselheiros::CarroNaJanela;
use conselheiros::da_bateria;
pub use drivingai_extras::{ExtrasVolta, Quadro};
pub use licenca::{ContagemLicenca, ResumoLicenca};
pub use momentos::{CONFIRMA_S, MomentoCorrida, TipoMomento};
pub use pedidos::Paragem;

/// Validade dos avisos de desgaste, dano e combustível (ms).
const HEALTH_TTL_MS: u64 = 30_000;

/// Até tantos metros depois da meta ainda se conta o combustível como o do início da volta. O
/// jogo manda o estado do carro pelo menos 10 vezes por segundo; mais longe do que isto, não se
/// viu a volta começar.
const INICIO_VOLTA_M: f32 = 100.0;

/// O que a asa da frente do F1 25 pode ter. Fora disto (ou 0, quando o jogo não o diz) não se guarda.
const ASA_DA_FRENTE: std::ops::RangeInclusive<f32> = 1.0..=50.0;

/// Validade dos avisos dos pneus (ms): uma reta a seguir, ou já não servem.
const TYRES_TTL_MS: u64 = 20_000;

/// Validade dos avisos do diretor desportivo (ms): ditos na reta seguinte, ou nunca.
const STEWARD_TTL_MS: u64 = 20_000;

/// Tradutor dos conselhos de curva para a língua da voz (ver [`Pipeline::set_language`]).
pub type Traduzir = Arc<dyn Fn(&str) -> Option<String> + Send + Sync>;

pub struct Pipeline {
    /// O jogo de onde vêm os pacotes (F1 25 por defeito).
    source: Source,
    tracker: F1SessionTracker,
    coach: LiveCoach,
    /// Chuva e Safety Car (avisos ditos uma vez em cada mudança).
    conditions: Condicoes,
    /// Carros ao lado, carro parado ou lento, bandeiras (passo 3.5).
    spotter: Spotter,
    /// Último pacote das voltas, para o spotter (quem está em pista e onde).
    spot_laps: Vec<CarLap>,
    /// Volta de formação (o jogo diz `m_safetyCarStatus` 3).
    corrida_formacao: bool,
    /// Limites de pista e penalizações do jogo (passo 3.5).
    steward: Steward,
    /// O que o engenheiro aprende com o uso (passo 3.7): cortes e repetições por tema.
    usage: UsageLog,
    /// Tema do que está a ser dito agora (para contar um corte).
    speaking_topic: Option<Topic>,
    /// Pneus frios à saída das boxes e quentes em pista (passo 3.5).
    tyres: TyreWatch,
    /// Desgaste dos pneus, dano na asa da frente e combustível (passo 3.5).
    car_health: CarHealth,
    arbiter: Arbiter,
    prefs: DriverPrefs,
    hub: Arc<LiveHub>,
    radio: String,
    speaking_until_ms: u64,
    publish_every_ms: u64,
    last_publish_ms: Option<u64>,
    /// Relógio do último pacote (ms de sessão), para o painel da equipa.
    clock_ms: u64,
    /// Transcrição da sessão: o que o engenheiro disse, onde e sobre que curva.
    said: Vec<Said>,
    /// Sessão do tracker que este estado segue (muda: outra pista ou reinício).
    generation: u32,
    /// Condição (seco, chuva…) de cada volta fechada, para escolher outra referência
    /// quando um flashback apaga a atual.
    lap_condition: Vec<(u8, Condition)>,
    /// O carro ao começar cada volta e ao passar a meta no fim dela (F1 25), para o comparar com o
    /// de agora.
    carro_no_inicio: Vec<(u8, CarForm)>,
    carro_no_fim: Vec<(u8, CarForm)>,
    /// Há um carro logo à frente do piloto.
    logo_atras: bool,
    /// A volta em que se saiu das boxes: pneus frios.
    volta_de_saida: Option<u8>,
    /// Já se leu o tempo (seco, chuva…) nesta sessão, ou depois do último flashback.
    tempo_lido: bool,
    /// Há um carro logo atrás dele (`None`: não se sabe).
    colado_atras: Option<bool>,
    /// Trajetória da volta em curso: (distância, x, z).
    path: Vec<PathPoint>,
    path_lap: Option<u8>,
    /// Trajetória da volta anterior, à espera de a volta fechar.
    prev_path: Option<(u8, Vec<PathPoint>)>,
    pos: Option<(f32, f32)>,
    map_lap: Option<(u8, u32)>,
    map_version: u32,
    /// Botão do volante para falar.
    ptt: PushToTalk,
    /// UDP Action (1 a 12) associada a esse botão no jogo.
    talk_action: u8,
    /// De onde vem o botão: da UDP Action ou lido diretamente do volante.
    talk_source: TalkSource,
    /// O modo de condução segue o tipo de sessão do jogo até o piloto escolher um.
    mode_auto: bool,
    session_kind: SessionKind,
    /// O que aconteceu com o botão desde a última leitura (para a voz e a app).
    talk_events: std::collections::VecDeque<PttEvent>,
    /// Pista da sessão (id do jogo), do último pacote de sessão.
    track_id: Option<i8>,
    /// Temperatura da pista (°C) no último pacote de sessão do F1 25.
    track_temp_c: Option<i8>,
    /// Estado do carro do piloto: (driver_status, pit_status, velocidade km/h), para saber
    /// se está na garagem ou parado nas boxes (briefing antes de sair).
    garagem: (Option<u8>, u8, u16),
    /// Voltas fechadas por ler (para guardar e enviar para a cloud).
    closed_laps: std::collections::VecDeque<ClosedLap>,
    /// Última volta fechada, ainda à espera: um flashback para trás da meta apaga-a. Sai
    /// quando a volta seguinte passa de [`EMIT_AFTER_M`], ao fim de [`EMIT_AFTER_MS`] com o
    /// jogo a enviar, ou quando a sessão muda.
    held_lap: Option<ClosedLap>,
    /// Quando (ms) essa volta fechou.
    held_since_ms: u64,
    /// F1 25: a última volta que já saiu (número, tempo em ms). Se um flashback voltar para
    /// dentro dela, a app tem de a desfazer.
    emitida: Option<(u8, u32)>,
    /// A última volta que saiu, se foi sem o tempo oficial. Se ele chegar, sai outra vez, completa.
    sem_tempo: Option<ClosedLap>,
    /// Voltas que já tinham saído e que um flashback apagou, ou cujo tempo oficial só chegou
    /// depois, por ler: (geração, número).
    desfeitas: Vec<(u32, u8)>,
    /// O jogo disse que esta sessão acabou.
    acabou: bool,
    /// O piloto já acabou a corrida (ou abandonou).
    terminou: bool,
    /// Está a ver outro carro.
    a_assistir: bool,
    /// As voltas da sessão quando se deu o último resumo (para não o repetir).
    summary_key: Option<(usize, Option<(u8, u32)>)>,
    /// Resumo pronto quando o jogo diz que a sessão acabou (antes de as voltas se perderem).
    end_summary: Vec<String>,
    /// Língua da voz das frases que não são de tempo real (resumo, plano de corrida).
    lingua: drivingai_engineer::Lingua,
    /// Conselho de curva (escrito em PT-PT) na língua da voz; `None`: não se diz.
    traduzir: Traduzir,
    /// As frases que a voz tem gravadas (ver [`Self::set_recorded`]).
    gravadas: Recorded,
    /// Voltas que contavam quando se sugeriu a última pausa (para não insistir).
    fatigue_at: Option<usize>,
    /// Saídas de pista por volta (3.11): (volta, teve saída), só voltas sem boxes nem
    /// flashbacks; e os avisos de limites do jogo (total da sessão) agora e no fim da última
    /// volta, para saber se houve aviso numa volta.
    saidas: Vec<(u8, bool, Condition)>,
    avisos_limites: Option<u8>,
    avisos_no_fecho: Option<u8>,
    /// Duelo em pista (passo 3.12): a volta do colega de equipa que serve de referência, para
    /// que sessão e condição (a app vai buscá-la à cloud), e a volta em que se disse a última
    /// frase do duelo.
    duel_ref: Option<(u32, Condition, drivingai_core::Lap)>,
    duel_said_at: Option<u8>,
    /// Volta-alvo adaptável (3.6 parte 2), vinda da cloud: (geração, condição, alvo ms).
    alvo: Option<(u32, Condition, u32)>,
    /// As condições desta sessão em que já se disse a volta-alvo / já se avisou que foi batida
    /// (uma vez por sessão e condição, mesmo que o alvo chegue outra vez).
    alvo_dito: Vec<Condition>,
    alvo_batido: Vec<Condition>,
    /// O carro estava nas boxes ou na garagem no último pacote das voltas (para saber quando
    /// sai para a pista).
    estava_nas_boxes: bool,
    /// As curvas já numeradas nesta sessão, uma por número, como foram vistas pela primeira vez.
    /// Quem dá os números, fixos na sessão, é o treinador ([`LiveCoach::number`]).
    session_corners: Vec<drivingai_engineer::Corner>,
    /// Já fechou uma volta nesta sessão: a numeração das curvas (oficial ou da app) está
    /// decidida e guardada com a sessão, já não muda.
    curvas_decididas: bool,
    /// Voltas fechadas sem referência com que as medir (número, condição): medem-se quando
    /// houver uma, ou no fim da sessão. As voltas em si estão no tracker.
    sem_medidas: Vec<(u8, Condition)>,
    /// Medidas tardias feitas contra a última volta que saiu: até fechar a seguinte, um
    /// flashback ainda a pode apagar e ficam aqui (volta, condição, curvas). A cloud não deixa mudar medidas já enviadas.
    por_confirmar: Vec<(u8, Condition, Vec<drivingai_engineer::CornerMetric>)>,
    /// Medidas por curva de voltas que já saíram, por ler: (geração, medidas de cada volta).
    curvas_tarde: Vec<(u32, MedidasTardias)>,
    /// Contagens para a licença do piloto nesta sessão.
    licenca: ContagemLicenca,
    /// Resumos finais da licença por ler: (geração, contagens). Saem no fim da sessão, na
    /// sessão nova e ao fechar a app, mesmo sem volta à espera (o que acontece depois da
    /// última volta fechada — uma batida e abandono — também conta).
    licenca_fim: Vec<(u32, ResumoLicenca)>,
    /// Resumos da equipa virtual por ler (geração, o que cada especialista fez), um por sessão.
    equipa_fim: Vec<(u32, Vec<drivingai_engineer::TeamSummary>)>,
    /// Canais do carro, traçado dos rivais e quadro dos concorrentes (0.2.3).
    extras: extras::Extras,
    /// Plano de corrida (3.13): já dito nesta sessão, ou a partida já começou (semáforos).
    plano_feito: bool,
    /// Desde quando o plano está pronto à espera do estado e dos danos do carro (F1 25).
    plano_espera_desde: Option<u64>,
    /// Os semáforos apagaram-se nesta sessão (a corrida começou).
    arrancou: bool,
    /// O que o jogo disse da corrida (último pacote de sessão), à espera de o carro estar
    /// parado na grelha.
    plano_info: Option<drivingai_engineer::RaceInfo>,
    /// Já chegou telemetria do carro (a velocidade é a verdadeira, não o 0 de arranque).
    velocidade_lida: bool,
    /// Volta em que o jogo diz que o piloto está (`m_currentLapNum`).
    volta_jogo: Option<u8>,
    /// A que distância da meta vai nessa volta (`m_lapDistance`).
    distancia_volta: f32,
    /// Viu-se o número da volta passar para esta, vindo da anterior.
    viu_a_meta: bool,
    /// O plano foi a última coisa entregue à voz (para o cortar se a partida começar).
    plano_a_falar: bool,
    /// Cortar a voz da conversa já (o plano estava a falar e a partida começou).
    cortar_conversa: bool,
    /// Ele carregou no botão a meio de uma frase ([`Self::carregou`]): a app cala-a já…
    calar: bool,
    /// …e ainda não se sabe se vai falar ou se foi um toque.
    calada: bool,
    /// Último setup do carro do piloto (pacote Car Setups).
    setup: Option<drivingai_telemetry_f1::CarSetup>,
    /// A asa da frente escolhida para a próxima paragem ([`Self::next_front_wing`]).
    proxima_asa: Option<f32>,
    /// Desgaste por volta de cada composto em cada pista e consumo de combustível por volta,
    /// medidos nos treinos e na qualificação (3.13): fica
    /// enquanto a app está aberta (um fim de semana inteiro), não muda com a sessão.
    desgaste: drivingai_engineer::WearLearner,
    /// Sessão e categoria já entregues por [`Self::take_category`].
    categoria_lida: Option<(u32, Formula)>,
    /// O estado do carro no início da volta atual (para o consumo da volta, 3.4).
    inicio_volta: Option<InicioVolta>,
    /// O carro na última passagem pela meta: volta que acabou, estado e danos. O tempo oficial
    /// pode demorar, e o consumo da volta mede-se aqui, não quando ela fecha.
    na_meta: Option<(
        u8,
        drivingai_telemetry_f1::CarStatus,
        Option<drivingai_telemetry_f1::CarDamage>,
    )>,
    /// Setores 1 e 2 (ms) da volta em curso, lidos no terceiro setor: (volta, s1, s2).
    setores: Option<(u8, u32, u32)>,
    /// Estado e danos do carro do piloto (pacotes 7 e 10 do F1 25), os mais recentes, com o
    /// id da sessão do jogo de onde vieram.
    car_status: Option<(u64, drivingai_telemetry_f1::CarStatus)>,
    car_damage: Option<(u64, drivingai_telemetry_f1::CarDamage)>,
    /// Id da sessão do jogo do último pacote das voltas (o estado do carro só vale se for
    /// da mesma).
    uid_voltas: Option<u64>,
    /// Quando chegou o último pacote com o id da sessão (ver [`Self::sem_sessao`]).
    com_id_ms: Option<u64>,
    /// Sessão e número da imagem do último pacote de cada tipo (ver [`Self::fora_de_ordem`]).
    imagens: [(u64, u32); 6],
    /// Quando se entregou cada aviso de segurança: (chave da frase, relógio da sessão).
    avisos: Vec<(&'static str, f32)>,
    /// O relógio da sessão no último pacote, e no último das voltas.
    sessao_s: f32,
    voltas_s: f32,
    /// O jogo voltou atrás e o pacote das voltas, que diz para onde, ainda não chegou (ver
    /// [`Self::ler_relogio`]).
    a_voltar_atras: bool,
    /// O relógio da sessão quando as luzes se apagaram.
    luzes_s: Option<f32>,
    /// A última bandeira vermelha: o relógio da sessão e a volta do piloto (ver
    /// [`Self::corrida_parada`]).
    vermelha: Option<(f32, u8)>,
    /// Voltas com Safety Car (ou virtual) em parte delas: (volta, onde se viu primeiro).
    neutras: Vec<(u8, f32)>,
    /// Voltas em que a pista passou de seca a molhada, ou ao contrário: (volta, onde).
    mistas: Vec<(u8, f32)>,
    /// O que espera pela vez para se repetir: a chave da frase que se repete, e se é de segurança ou
    /// de regras.
    a_repetir: String,
    repete_obrigatoria: bool,
    /// Há uma frase nova sobre o estado da pista ([`e_da_pista`]) que ainda não se ouviu.
    pista_por_dizer: bool,
    /// A distância medida na meta já não é essa.
    distancia_mudou: bool,
    /// O piloto está em ritmo (PLANO §4.19): não se interrompe com conselhos pequenos.
    em_ritmo: bool,
    /// Plano de corrida pronto para a voz da conversa.
    briefing: Vec<String>,
    /// "Repete" de uma frase da voz da conversa (o resumo, na língua da voz): a app diz-a
    /// pela voz da conversa (a de pista só tem as frases gravadas).
    repetir_conversa: Option<String>,
    /// Seguir o plano de corrida em pista (passo 3.13): o que o jogo diz agora da corrida.
    corrida: drivingai_engineer::RaceNow,
    seguir_plano: drivingai_engineer::RaceFollow,
    /// Pneus, tempo, combustível, bateria e danos para o ecrã ao vivo.
    painel: painel::Recolha,
    /// O que dizem os pneus, a energia, o estratega e os elogios.
    especialistas: especialistas::Especialistas,
    /// Prioridades do stint, energia, pneus e aderência em corrida, com as ordens em vigor.
    conselheiros: conselheiros::Conselheiros,
    /// Deteta as ultrapassagens e a chegada à meta (para os clips), e as que estão por ler.
    momentos: momentos::Momentos,
    momentos_prontos: Vec<MomentoCorrida>,
    /// Ainda não há quem perceba o que o piloto diz ([`Self::set_listener`]).
    sem_ouvinte: bool,
}

/// Abaixo disto (km/h) o carro está parado (briefings, plano de corrida).
const PARADO_KMH: u16 = 5;

/// Quanto o plano de corrida espera pelo estado e pelos danos do carro (pacotes 7 e 10; a
/// especificação dá aos danos 10 por segundo num sítio e 2 por segundo noutro). Sem eles,
/// diz-se sem pneus nem combustível. Curto, para os semáforos não chegarem a meio da espera.
const CAR_STATE_WAIT_MS: u64 = 1_000;

/// Distância (m) na volta seguinte a partir da qual a volta fechada já não volta atrás
/// (os flashbacks do jogo só recuam alguns segundos).
const EMIT_AFTER_M: f32 = 800.0;

/// O mesmo em tempo, com o jogo a enviar: quem pára logo a seguir à meta, ou vai para a
/// garagem, nunca chega aos [`EMIT_AFTER_M`] e a volta ficava à espera sem fim. Um pouco mais
/// do que os 800 m demoram em andamento.
const EMIT_AFTER_MS: u64 = 20_000;

/// Em que ponto está a sessão, para a app saber quanto esperar com o jogo parado antes de a
/// dar por acabada.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionPhase {
    /// O jogo disse que acabou, ou o piloto terminou a corrida.
    Over,
    /// Corrida por terminar (pausa ou abandono: o jogo não distingue).
    RaceUnfinished,
    Open,
}

/// O jogo de onde vêm os pacotes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Game {
    #[default]
    F1_25,
    IRacing,
    /// Assetto Corsa Competizione.
    Acc,
    /// Le Mans Ultimate.
    Lmu,
}

impl Game {
    /// Id do jogo na cloud (coluna `jogo` das sessões).
    pub fn id(self) -> &'static str {
        match self {
            Game::F1_25 => "f1-25",
            Game::IRacing => "iracing",
            Game::Acc => "acc",
            Game::Lmu => "lmu",
        }
    }

    /// Nome para mostrar ao piloto.
    pub fn label(self) -> &'static str {
        match self {
            Game::F1_25 => "F1 25",
            Game::IRacing => "iRacing",
            Game::Acc => "ACC",
            Game::Lmu => "Le Mans Ultimate",
        }
    }

    /// Dá para saber com certeza que o piloto ultrapassou outro carro em pista (e se há um logo atrás
    /// dele)? É preciso saber
    /// por que carro passou, e se esse não estava nas boxes, parado ou fora de corrida. Só o
    /// F1 25 o diz, com a posição, as boxes e o estado de todos os carros em cada pacote. Dos
    /// outros jogos só temos a posição do piloto, e uma posição ganha pode ser uma paragem ou um
    /// abandono à frente dele:
    /// - iRacing: `PlayerCarPosition`, e ⚠️ não se sabe se muda a meio da volta ou só na meta;
    /// - ACC: `position`; a memória partilhada não tem o estado dos outros carros;
    /// - LMU: `mPlace`, da pontuação do jogo (~5 vezes por segundo). Os outros carros também lá
    ///   estão, mas o tradutor não os passa.
    pub fn sees_overtakes(self) -> bool {
        self == Game::F1_25
    }
}

/// De onde vêm os pacotes: o jogo e, nos jogos que não são o F1 25, os ids da pista e do
/// carro (`pista:<id>`, `carro:<id>`; nunca nomes: os nomes atribuem-se na cloud).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Source {
    pub game: Game,
    pub track: Option<String>,
    pub car: Option<String>,
}

/// Uma volta fechada, com o que é preciso para a guardar na cloud.
#[derive(Debug, Clone)]
pub struct ClosedLap {
    /// Jogo da volta.
    pub game: Game,
    /// Pista para a cloud (`pista:<id do jogo>`), se se sabe.
    pub track_key: Option<String>,
    /// Carro para a cloud, se se sabe: no F1 25 a categoria (`f1`, `f2`…, ver
    /// [`drivingai_telemetry_f1::Formula::car_key`]); `carro:<id do jogo>` nos outros.
    pub car_key: Option<String>,
    /// Categoria do carro no F1 25, se o jogo já a disse.
    pub formula: Option<Formula>,
    /// Muda a cada sessão nova: as voltas com a mesma geração são da mesma sessão.
    pub generation: u32,
    pub lap: drivingai_core::Lap,
    /// Id da pista no jogo (o nome atribui-se na cloud, confirmado).
    pub track_id: Option<i8>,
    /// Temperatura da pista (°C) quando a volta fechou, se o jogo a diz (F1 25).
    pub track_temp_c: Option<i8>,
    pub session_kind: SessionKind,
    pub condition: Condition,
    /// Cada curva da referência medida nesta volta. A primeira referência da sessão mede-se a
    /// ela própria (sem diferença); vazio antes dela (ver [`Pipeline::take_late_corners`]).
    pub corners: Vec<drivingai_engineer::CornerMetric>,
    /// As curvas desta sessão têm os números oficiais da pista (nas medidas e no mapa). Igual
    /// em todas as voltas da sessão. `false`: numeração da app, pela ordem das travagens.
    pub official_corners: bool,
    /// O mapa da pista, se esta volta o desenhou (passou a ser a referência e as posições
    /// do jogo cobrem a volta toda). Curvas com a mesma numeração das medidas.
    pub map: Option<TrackMap>,
    /// Contagens da licença da sessão até esta volta sair (a última volta da sessão leva
    /// o resumo final: sai no fim da sessão ou quando outra começa).
    pub licenca: ResumoLicenca,
    /// O setup do carro quando a volta fechou (pacote Car Setups do jogo), se o jogo o enviou.
    pub setup: Option<drivingai_telemetry_f1::CarSetup>,
    /// Consumo da volta (3.4, programa de pneus e combustível): combustível gasto (kg) e
    /// subida do desgaste do pneu mais gasto (pontos %), medidos com os pacotes 7 e 10 entre
    /// o fim da volta anterior e o fim desta. Só em voltas sem boxes nem flashbacks.
    pub consumo: Consumo,
    /// Tempos dos setores 1, 2 e 3 (ms), se o jogo deu os dois primeiros e o tempo oficial da
    /// volta; o terceiro é o que falta para o tempo da volta.
    pub setores_ms: Option<[u32; 3]>,
    /// Os extras da volta (0.2.3), se os há: seguem à parte e a falta deles não muda nada.
    pub extras: Option<Box<ExtrasVolta>>,
}

/// Medidas por curva de voltas que saíram antes de haver com que as medir: (volta, curvas).
pub type MedidasTardias = Vec<(u8, Vec<drivingai_engineer::CornerMetric>)>;

/// Consumo de uma volta; `None` = não medido.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Consumo {
    pub combustivel_kg: Option<f32>,
    pub desgaste_pct: Option<f32>,
    /// Composto visual dos pneus no fim da volta (só com combustível ou desgaste medidos),
    /// para o site só comparar voltas com os mesmos pneus.
    pub composto: Option<u8>,
}

/// Junta às curvas da sessão (`sessao`) as que ainda lá não estão. As medidas de todas as voltas,
/// o mapa, o resumo e a voz falam das mesmas curvas, com os números do treinador.
fn junta_curvas(
    sessao: &mut Vec<drivingai_engineer::Corner>,
    curvas: &[drivingai_engineer::Corner],
) {
    for c in curvas {
        if !sessao.iter().any(|s| s.number == c.number) {
            sessao.push(*c);
        }
    }
}

/// As curvas da referência em vigor, com a numeração da sessão.
fn curvas_da_sessao(
    coach: &LiveCoach,
    sessao: &mut Vec<drivingai_engineer::Corner>,
) -> Vec<drivingai_engineer::Corner> {
    junta_curvas(sessao, coach.corners());
    coach.corners().to_vec()
}

/// Os três setores de uma volta fechada: só com o tempo oficial e os setores dessa volta.
fn setores_da_volta(lap: &drivingai_core::Lap, lidos: Option<(u8, u32, u32)>) -> Option<[u32; 3]> {
    let (n, s1, s2) = lidos?;
    if n != lap.number || lap.time_estimated {
        return None;
    }
    let s3 = lap.time_ms.checked_sub(s1.checked_add(s2)?)?;
    (s3 > 0).then_some([s1, s2, s3])
}

/// O que interessa do estado e dos danos do carro para saber o que se lhe pode pedir.
fn forma_do_carro(
    st: &drivingai_telemetry_f1::CarStatus,
    d: Option<&drivingai_telemetry_f1::CarDamage>,
) -> CarForm {
    let maior = |v: [u8; 4]| v.into_iter().filter(|p| *p <= 100).max().unwrap_or(0);
    CarForm {
        compound: st.visual_tyre_compound,
        wear_pct: d.and_then(pneu_mais_gasto),
        damage_pct: d.map_or([0; 5], |d| {
            [
                d.front_left_wing_damage,
                d.front_right_wing_damage,
                d.rear_wing_damage,
                d.floor_damage,
                d.diffuser_damage,
            ]
        }),
        brakes_pct: d.map_or(0, |d| maior(d.brakes_damage)),
        // ⚠️ Não está confirmado o que `m_tyresDamage` tem a mais do que o desgaste: só conta o que
        // passa dele.
        puncture_pct: d.map_or(0, |d| {
            maior(std::array::from_fn(|i| {
                d.tyres_damage[i].saturating_sub(d.tyres_wear[i].ceil() as u8)
            }))
        }),
    }
}

/// O desgaste (%) do pneu mais gasto; `None` se algum não for um número entre 0 e 100.
fn pneu_mais_gasto(d: &drivingai_telemetry_f1::CarDamage) -> Option<f32> {
    let w = d.tyres_wear;
    w.iter()
        .all(|x| (0.0..=100.0).contains(x))
        .then(|| w.iter().copied().fold(0.0, f32::max))
}

/// Dano (%) num pneu, para lá do desgaste, com que já não se diz que os pneus estão bem [nosso].
const FURO_PCT: u8 = 1;

/// Limites plausíveis do consumo de uma volta (os mesmos da tabela `lap_consumo`).
const MAX_COMBUSTIVEL_KG: f32 = 10.0;
const MAX_DESGASTE_PCT: f32 = 25.0;

/// O estado do carro no início de uma volta (fim da anterior), para medir o consumo dela.
#[derive(Debug, Clone, Copy)]
struct InicioVolta {
    volta: u8,
    combustivel_kg: f32,
    composto: u8,
    idade: u8,
    desgaste: Option<f32>,
}

/// Voltas fechadas guardadas por ler (as mais antigas saem primeiro).
const MAX_CLOSED_LAPS: usize = 64;
/// Ultrapassagens e chegadas por ler (se ninguém as ler, perdem-se as novas).
const MAX_MOMENTOS: usize = 16;
/// Destas, quantas podem ter extras (as mais antigas perdem-nos; a volta fica).
const MAX_COM_EXTRAS: usize = 4;

/// Eventos do botão guardados por ler (os mais antigos saem primeiro).
const MAX_TALK_EVENTS: usize = 64;

/// De onde vem o botão para falar. Uma só fonte de cada vez: no F1 25 o mesmo botão pode
/// chegar pelas duas (lido do volante e como UDP Action) e contava duas vezes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TalkSource {
    /// A UDP Action do F1 25 (evento `BUTN`): sem botão do volante escolhido, ou com esse
    /// volante desligado.
    #[default]
    UdpAction,
    /// O botão escolhido na app, lido diretamente do volante (todos os jogos).
    Wheel,
    /// Nenhuma: o piloto está agora a escolher o botão (carregar nele não é falar).
    Choosing,
}

/// UDP Action usada por defeito para falar.
pub const DEFAULT_TALK_ACTION: u8 = 1;
/// Quanto tempo uma repetição pedida pelo piloto espera por uma reta (ms).
const REPEAT_TTL_MS: u64 = 15_000;
/// Depois de ele carregar no botão, em quanto tempo já se sabe se fala ou se foi um toque (ms).
const ATE_SE_SABER_MS: u64 = 1_000;
/// Em corrida, uma resposta vale pelo menos uma volta e mais isto (ms): numa pista comprida, a reta onde
/// ela cabe pode só voltar daqui a uma volta.
const FOLGA_RESPOSTA_MS: u64 = 10_000;
/// Quanto tempo um aviso de Safety Car ou bandeira pode esperar (ms): depois já não serve.
const FLAG_TTL_MS: u64 = 10_000;
/// Chave dos avisos de Safety Car e bandeira verde, e a dos avisos de chuva.
const BANDEIRA: &str = "condicoes-bandeira";
const CHUVA: &str = "condicoes-chuva";
/// Chave da frase que o piloto pediu para repetir.
const REPETE: &str = "repeat";
/// Os pacotes sem o id da sessão não contam até este tempo (ms) depois de um que o traga.
const SEM_ID_MS: u64 = 5_000;
/// Quanto tempo um aviso de chuva espera por uma reta (ms).
const RAIN_TTL_MS: u64 = 45_000;
/// Chaves das chamadas do plano para parar nas boxes.
const PLANO_JANELA: &str = "plano-janela";
const PLANO_ULTIMA: &str = "plano-ultima-volta";
const PLANO_SC: &str = "plano-safety-car";
const PLANO_CHUVA: &str = "plano-chuva";
/// Uma chamada do plano em pista ("para nesta volta") só serve nesta volta (cerca de 1 min).
const PLAN_TTL_MS: u64 = 30_000;
/// A frase do duelo vale pouco tempo (é sobre a volta que acabou).
const DUEL_TTL_MS: u64 = 30_000;
/// A volta-alvo e o "bateste-a" esperam até 20 s por uma reta (depois já não fazem sentido).
const TARGET_TTL_MS: u64 = 20_000;
/// No máximo uma frase do duelo a cada tantas voltas (não é para repetir sempre).
const DUEL_EVERY_LAPS: u8 = 3;

/// Ponto da trajetória: (distância na volta, x, z).
type PathPoint = (f32, f32, f32);

/// Uma frase dita pelo engenheiro, com o sítio onde foi dita (para um flashback a apagar).
#[derive(Debug, Clone)]
struct Said {
    /// Chave da mensagem (de uma repetição, a da frase que se repetiu).
    key: String,
    lap: u8,
    distance_m: f32,
    corner: Option<u8>,
    text: String,
    /// Dito pela voz da conversa (o resumo), não pela de pista: o "repete" diz-se igual.
    conversa: bool,
    /// Tema da frase, para aprender com o uso (não há nas respostas do próprio engenheiro).
    topic: Option<Topic>,
    /// Um conselho de curva para outro carro ou outra pista ([`Pipeline::larga_conselhos`]).
    passou: bool,
    /// É de segurança ou de regras: também a repetição (e a repetição dela) não espera nem se cala.
    obrigatoria: bool,
    /// De "trava mais tarde": a diferença medida (m). Repetida, também se cala com um carro à frente.
    later_m: Option<f32>,
}

/// Um pacote com um número de imagem até tantas (meio segundo a 60 Hz) abaixo do último do mesmo
/// tipo chegou fora de ordem.
const IMAGENS_TROCADAS: u32 = 30;
/// Um pacote com o relógio da sessão mais do que isto (s) atrás do último das voltas é de depois de
/// um flashback; menos, só chegou fora de ordem.
const RECUO_S: f32 = 0.5;
/// O jogo só dá o estado da sessão (o Safety Car, as amarelas) duas vezes por segundo: um aviso dado
/// até tanto tempo (s) depois do momento para onde se voltou pode já ser de antes dele.
const ATRASO_SESSAO_S: f32 = 1.0;

/// Frases sobre o estado da pista: a mais nova desmente as de antes.
fn e_da_pista(chave: &str) -> bool {
    YELLOW_KEYS.contains(&chave)
        || [
            BANDEIRA,
            TRACK_CLEAR_KEY,
            RED_KEY,
            CHEQUERED_KEY,
            COMING_IN_KEY,
        ]
        .contains(&chave)
}

/// O que há agora, para saber se uma frase que espera (ou que se pede outra vez) ainda serve.
#[derive(Debug, Clone, Copy)]
struct Agora {
    /// Safety Car em pista (ou virtual), ou bandeira vermelha.
    neutra: bool,
    /// O Safety Car (não o virtual) em pista.
    safety_car: bool,
    boxes: bool,
    distancia_mudou: bool,
    azul: bool,
    amarela: bool,
    /// A janela de paragem está aberta, sem ser na última volta dela; ou é essa a volta.
    janela_aberta: bool,
    janela_acaba: bool,
}

impl Agora {
    /// Informação que deixou de servir enquanto esperava: uma distância que já não é essa
    /// (alguém trocou de lugar, há Safety Car ou o piloto entrou nas boxes), poupar uns pneus que
    /// vão mudar, os conselhos das curvas com Safety Car ou nas boxes, e parar quando o Safety
    /// Car já recolheu, a volta de parar já passou ou o piloto já está a parar. "Janela aberta" não
    /// se diz na última volta dela: aí diz-se para parar.
    fn ja_nao_serve(self, chave: &str) -> bool {
        match chave {
            especialistas::DISTANCIA => self.distancia_mudou || self.neutra || self.boxes,
            PLANO_SC => self.boxes || !self.safety_car,
            PLANO_JANELA => self.boxes || !self.janela_aberta,
            PLANO_ULTIMA => self.boxes || !self.janela_acaba,
            especialistas::STINT => self.boxes,
            k => k.starts_with("corner.") && (self.neutra || self.boxes),
        }
    }

    /// O mesmo para uma frase já dita que se pede outra vez. Um conselho de curva não é sobre
    /// agora: repete-se, a não ser que o carro ou a pista tenham mudado ([`Said::passou`]).
    fn repetida_mentia(self, chave: &str) -> bool {
        match chave {
            BLUE_KEY => !self.azul,
            TRACK_CLEAR_KEY => self.amarela,
            k if YELLOW_KEYS.contains(&k) => !self.amarela,
            k => !k.starts_with("corner.") && self.ja_nao_serve(k),
        }
    }
}

/// Máximo de frases guardadas na transcrição de uma sessão.
const MAX_SAID: usize = 5_000;

/// `a` vem antes de `b` (números de volta, com a volta 255 → 0).
fn lap_before(a: u8, b: u8) -> bool {
    a != b && b.wrapping_sub(a) < 128
}

/// Máximo de pontos da trajetória por volta.
const MAX_PATH: usize = 6_000;
/// Distância mínima (m) entre pontos da trajetória.
const PATH_STEP_M: f32 = 5.0;

impl Pipeline {
    pub fn new(hub: Arc<LiveHub>, prefs: DriverPrefs, hz: u32) -> Self {
        let source = Source::default();
        let mut tracker = F1SessionTracker::new();
        tracker.set_prompt_lap_times(source.game == Game::F1_25);
        Self {
            source,
            tracker,
            coach: LiveCoach::new(),
            conditions: Condicoes::new(),
            spotter: Spotter::new(),
            spot_laps: Vec::new(),
            corrida_formacao: false,
            steward: Steward::new(),
            usage: UsageLog::new(),
            speaking_topic: None,
            tyres: TyreWatch::new(),
            car_health: CarHealth::new(),
            arbiter: Arbiter::new(),
            prefs,
            hub,
            radio: String::new(),
            speaking_until_ms: 0,
            publish_every_ms: 1000 / u64::from(hz.clamp(5, 60)),
            last_publish_ms: None,
            clock_ms: 0,
            said: Vec::new(),
            generation: 0,
            lap_condition: Vec::new(),
            carro_no_inicio: Vec::new(),
            carro_no_fim: Vec::new(),
            logo_atras: false,
            volta_de_saida: None,
            tempo_lido: false,
            colado_atras: None,
            path: Vec::new(),
            path_lap: None,
            summary_key: None,
            end_summary: Vec::new(),
            lingua: drivingai_engineer::Lingua::PtPt,
            traduzir: Arc::new(|m: &str| Some(m.to_string())),
            gravadas: Recorded::default(),
            fatigue_at: None,
            saidas: Vec::new(),
            avisos_limites: None,
            avisos_no_fecho: None,
            duel_ref: None,
            duel_said_at: None,
            alvo: None,
            alvo_dito: Vec::new(),
            alvo_batido: Vec::new(),
            estava_nas_boxes: false,
            prev_path: None,
            pos: None,
            map_lap: None,
            map_version: 0,
            ptt: PushToTalk::new(),
            talk_action: DEFAULT_TALK_ACTION,
            talk_source: TalkSource::default(),
            mode_auto: true,
            session_kind: SessionKind::Unknown,
            track_id: None,
            track_temp_c: None,
            garagem: (None, 0, 0),
            closed_laps: std::collections::VecDeque::new(),
            held_lap: None,
            held_since_ms: 0,
            emitida: None,
            sem_tempo: None,
            desfeitas: Vec::new(),
            acabou: false,
            terminou: false,
            a_assistir: false,
            session_corners: Vec::new(),
            curvas_decididas: false,
            sem_medidas: Vec::new(),
            por_confirmar: Vec::new(),
            curvas_tarde: Vec::new(),
            licenca: ContagemLicenca::new(),
            licenca_fim: Vec::new(),
            equipa_fim: Vec::new(),
            extras: extras::Extras::novo(),
            plano_feito: false,
            plano_espera_desde: None,
            arrancou: false,
            plano_info: None,
            velocidade_lida: false,
            volta_jogo: None,
            distancia_volta: f32::NAN,
            viu_a_meta: false,
            plano_a_falar: false,
            cortar_conversa: false,
            calar: false,
            calada: false,
            setup: None,
            proxima_asa: None,
            desgaste: drivingai_engineer::WearLearner::new(),
            categoria_lida: None,
            inicio_volta: None,
            na_meta: None,
            setores: None,
            car_status: None,
            car_damage: None,
            uid_voltas: None,
            com_id_ms: None,
            imagens: Default::default(),
            avisos: Vec::new(),
            sessao_s: 0.0,
            voltas_s: 0.0,
            a_voltar_atras: false,
            luzes_s: None,
            vermelha: None,
            neutras: Vec::new(),
            mistas: Vec::new(),
            a_repetir: String::new(),
            repete_obrigatoria: false,
            pista_por_dizer: false,
            distancia_mudou: false,
            em_ritmo: false,
            briefing: Vec::new(),
            repetir_conversa: None,
            corrida: drivingai_engineer::RaceNow::default(),
            seguir_plano: drivingai_engineer::RaceFollow::new(),
            painel: painel::Recolha::default(),
            especialistas: Default::default(),
            conselheiros: Default::default(),
            momentos: Default::default(),
            momentos_prontos: Vec::new(),
            sem_ouvinte: false,
            talk_events: std::collections::VecDeque::new(),
        }
    }

    /// Escolhe a UDP Action (1 a 12) do botão para falar. Fora disso, devolve `false`.
    pub fn set_talk_action(&mut self, action: u8) -> bool {
        if buttons::udp_action(action).is_none() {
            return false;
        }
        self.talk_action = action;
        self.ptt.reset();
        true
    }

    /// Muda a fonte do botão para falar. O que estava carregado na fonte antiga esquece-se
    /// (o "largar" dela já não conta e o piloto ficava "a falar").
    pub fn set_talk_source(&mut self, source: TalkSource) {
        if source != self.talk_source {
            self.talk_source = source;
            self.ptt.reset();
        }
    }

    /// Botão do volante lido diretamente (crate `drivingai-wheel`): segurar = falar, toque =
    /// repete, em qualquer jogo. Só conta com [`TalkSource::Wheel`].
    pub fn on_wheel_button(&mut self, down: bool, now_ms: u64) {
        if self.talk_source != TalkSource::Wheel {
            return;
        }
        self.on_button(down, now_ms);
    }

    /// Passagem do tempo para o botão do volante sem pacotes do jogo (menu, pausa): o
    /// "segurar = falar" não pode esperar pelo próximo pacote. Chamar umas vezes por segundo.
    pub fn tick_wheel_button(&mut self, now_ms: u64) {
        if self.talk_source != TalkSource::Wheel {
            return;
        }
        if let Some(ev) = self.ptt.tick(now_ms) {
            self.on_talk(ev, now_ms);
        }
    }

    /// Modo escolhido pelo piloto (`Some`) ou automático pela sessão do jogo (`None`).
    pub fn set_driving_mode(&mut self, mode: Option<DrivingMode>) {
        match mode {
            Some(m) => {
                self.mode_auto = false;
                self.prefs.mode = m;
            }
            None => {
                self.mode_auto = true;
                self.apply_auto_mode();
            }
        }
    }

    pub fn mode_is_auto(&self) -> bool {
        self.mode_auto
    }

    /// Qualificação, treinos e contra-relógio: volta no limite. Corrida: consistência.
    fn apply_auto_mode(&mut self) {
        if !self.mode_auto {
            return;
        }
        let m = match self.session_kind {
            SessionKind::Race => DrivingMode::Race,
            SessionKind::Practice
            | SessionKind::Qualifying
            | SessionKind::SprintShootout
            | SessionKind::TimeTrial => DrivingMode::Qualifying,
            SessionKind::Unknown => return,
        };
        self.prefs.mode = m;
    }

    /// A voz sabe quanto demora a frase que começou agora (pedaços gravados): substitui a
    /// estimativa por carácter. Limitado a 30 s (uma frase do engenheiro nunca é tão longa).
    pub fn set_speech_duration(&mut self, now_ms: u64, duration: std::time::Duration) {
        if self.speaking_until_ms != 0 {
            let ms = u64::try_from(duration.as_millis())
                .unwrap_or(u64::MAX)
                .min(30_000);
            self.speaking_until_ms = now_ms.saturating_add(ms.max(1));
        }
    }

    /// A voz da conversa (briefing, plano de corrida, resumo) começou agora e dura isto: a
    /// voz fica ocupada até lá (o árbitro não fala por cima). Até 60 s.
    pub fn set_conversation_duration(&mut self, now_ms: u64, duration: std::time::Duration) {
        let ms = u64::try_from(duration.as_millis())
            .unwrap_or(u64::MAX)
            .min(60_000);
        self.speaking_until_ms = now_ms.saturating_add(ms.max(1));
        // A voz da conversa (resposta, plano, resumo) não é uma frase de um tema.
        self.speaking_topic = None;
    }

    /// Pode-se falar de coisas que não são tempo real (briefing): o carro está na garagem ou
    /// parado nas boxes, e a voz está calada. Em pista, nunca (só frases gravadas).
    pub fn quiet_for_briefing(&self, now_ms: u64) -> bool {
        let (estado, boxes, kmh) = self.garagem;
        let parado = estado == Some(0) || (boxes == 2 && kmh < 5);
        parado && now_ms >= self.speaking_until_ms
    }

    /// A sessão é um treino livre (o jogo disse-o). Desconhecida: não.
    pub fn is_practice(&self) -> bool {
        matches!(self.session_kind, SessionKind::Practice)
    }

    /// A sessão é uma corrida (os briefings parados não se dizem nas paragens nas boxes).
    pub fn is_race(&self) -> bool {
        matches!(self.session_kind, SessionKind::Race)
    }

    /// O engenheiro está a falar.
    pub fn speaking(&self, now_ms: u64) -> bool {
        now_ms < self.speaking_until_ms
    }

    /// A voz está a dizer um aviso crítico: um `TalkStart` não o corta.
    pub fn saying_critical(&self) -> bool {
        self.speaking_until_ms != 0 && self.arbiter.current_priority() == Some(Priority::Critical)
    }

    /// Voltas fechadas (já definitivas) desde a última leitura.
    pub fn take_closed_laps(&mut self) -> Vec<ClosedLap> {
        self.closed_laps.drain(..).collect()
    }

    /// Ultrapassagens (já confirmadas) e chegadas à meta desde a última leitura.
    pub fn take_moments(&mut self) -> Vec<MomentoCorrida> {
        std::mem::take(&mut self.momentos_prontos)
    }

    /// O que aconteceu com o botão para falar desde a última chamada: começar a ouvir
    /// (quem chama corta a voz, exceto se [`Self::saying_critical`]), fim da pergunta,
    /// "repete", botão encravado.
    pub fn take_talk_events(&mut self) -> Vec<PttEvent> {
        std::mem::take(&mut self.talk_events).into()
    }

    pub fn prefs(&self) -> &DriverPrefs {
        &self.prefs
    }

    pub fn prefs_mut(&mut self) -> &mut DriverPrefs {
        &mut self.prefs
    }

    /// Tudo o que o engenheiro disse nesta sessão (para a transcrição; sem o que um
    /// flashback desfez).
    pub fn transcript(&self) -> Vec<&str> {
        self.said.iter().map(|s| s.text.as_str()).collect()
    }

    pub fn condition(&self) -> Condition {
        self.coach.condition()
    }

    /// Pista para a cloud: no F1 25, o id do pacote de sessão; nos outros jogos, o da fonte.
    fn track_key(&self) -> Option<String> {
        match self.source.game {
            Game::F1_25 => self.track_id.map(|t| format!("pista:{t}")),
            _ => self.source.track.clone(),
        }
    }

    /// Carro para a cloud: no F1 25, a categoria do pacote de sessão (`None` enquanto o jogo
    /// não a disser: nunca "f1" à sorte); nos outros jogos, o da fonte.
    pub fn car_key(&self) -> Option<String> {
        match self.source.game {
            Game::F1_25 => self.formula().map(Formula::car_key),
            _ => self.source.car.clone(),
        }
    }

    /// Categoria do carro nesta sessão do F1 25 (`m_formula`), se o jogo já a disse.
    fn formula(&self) -> Option<Formula> {
        (self.source.game == Game::F1_25)
            .then(|| self.tracker.formula().map(Formula))
            .flatten()
    }

    /// O carro tem os pneus do F1 atual: os limites de temperatura e os intermédios só servem
    /// para esses (no F1 25, só depois de se saber a categoria).
    fn f1_tyres(&self) -> bool {
        self.source.game != Game::F1_25 || self.formula().is_some_and(Formula::f1_tyres)
    }

    /// A categoria e a pista de cada sessão do F1 25, uma vez, para o registo da app.
    pub fn take_category(&mut self) -> Option<(Formula, i8)> {
        let agora = (self.generation, self.formula()?);
        let pista = self.track_id?;
        (self.categoria_lida.replace(agora) != Some(agora)).then_some((agora.1, pista))
    }

    /// A próxima nota sobre os tempos das voltas para os registos da app (F1 25): o que faltou
    /// para fechar uma volta com o tempo oficial. Só números da telemetria.
    pub fn take_lap_note(&mut self) -> Option<String> {
        self.tracker.take_note()
    }

    /// A sessão em curso (muda a cada sessão nova do jogo) e a pista dela, se já se sabe
    /// (só no F1 25: os desafios por pista ainda só existem para ele).
    pub fn track_now(&self) -> Option<(u32, i8)> {
        self.track_id.map(|t| (self.generation, t))
    }

    /// Processa um datagrama UDP do jogo. `now_ms` é o relógio de quem chama.
    /// Devolve o que o rádio deve dizer agora (normalmente nada ou uma mensagem).
    pub fn on_datagram(&mut self, data: &[u8], now_ms: u64) -> Vec<Decision> {
        let Ok(packet) = parse(data) else {
            self.tracker.push_datagram(data);
            return Vec::new();
        };
        self.on_packet(&packet, now_ms)
    }

    /// Diz de que jogo vêm os pacotes e os ids da pista e do carro (para a cloud). Um jogo
    /// diferente do anterior começa uma sessão nova.
    pub fn set_source(&mut self, source: Source) {
        if source != self.source {
            // Outro jogo, pista ou carro: nada do anterior fica no ecrã.
            self.painel.limpar();
        }
        if source.game != self.source.game {
            self.track_id = None;
            self.track_temp_c = None;
            // O "largar" da UDP Action vinha do jogo que ficou para trás; o do volante chega
            // na mesma.
            if self.talk_source == TalkSource::UdpAction {
                self.ptt.reset();
            }
        }
        self.tracker
            .set_prompt_lap_times(source.game == Game::F1_25);
        self.source = source;
    }

    pub fn source(&self) -> &Source {
        &self.source
    }

    /// Processa um pacote já lido: do F1 25 (por [`Self::on_datagram`]) ou traduzido de outro
    /// jogo para os mesmos tipos (iRacing, ACC). Devolve o que o rádio deve dizer agora.
    pub fn on_packet(&mut self, packet: &Packet, now_ms: u64) -> Vec<Decision> {
        self.clock_ms = now_ms;
        let vazio = self
            .sem_sessao(packet, now_ms)
            .or_else(|| self.fora_de_ordem(packet));
        if vazio.is_none() {
            self.ler_relogio(packet);
        }
        let packet = vazio.as_ref().unwrap_or(packet);
        match packet {
            Packet::Motion(m) => {
                if let Some(i) = m.header.player_index() {
                    let w = m.cars[i].world_position;
                    if w[0].is_finite() && w[2].is_finite() {
                        self.pos = Some((w[0], w[2]));
                    }
                    let poses: Vec<CarPose> = m
                        .cars
                        .iter()
                        .map(|c| CarPose {
                            pos: c.world_position,
                            vel: c.world_velocity,
                            forward: c.forward_dir,
                            right: c.right_dir,
                        })
                        .collect();
                    let radio = Radio::of(&self.arbiter);
                    let calls = self
                        .spotter
                        .on_motion(i, &poses, &self.spot_laps, radio, now_ms);
                    self.push_spot(calls, now_ms);
                }
            }
            Packet::LapData(l) => {
                self.uid_voltas = Some(l.header.session_uid);
                if let Some(i) = l.header.player_index() {
                    self.spot_laps = l
                        .cars
                        .iter()
                        .map(|c| CarLap {
                            // `m_resultStatus` 2 = ativo; `m_pitStatus` 0 = fora das boxes.
                            active: c.result_status == 2,
                            // Nas boxes, ou na garagem (`m_driverStatus` 0).
                            in_pits: c.pit_status != 0 || c.driver_status == 0,
                            lap_distance_m: c.lap_distance_m,
                            sector: c.sector,
                        })
                        .collect();
                    let me = &l.cars[i];
                    self.avisos_limites = Some(me.corner_cutting_warnings);
                    // `m_resultStatus`: 3 acabou; daí para cima, abandonou ou foi desclassificado.
                    self.terminou = me.result_status >= 3;
                    // Setor 2 = o terceiro: os dois primeiros já são definitivos.
                    if me.sector == 2 && me.sector1_time_ms > 0 && me.sector2_time_ms > 0 {
                        self.setores =
                            Some((me.current_lap_num, me.sector1_time_ms, me.sector2_time_ms));
                    } else if self.setores.is_some_and(|(n, ..)| n == me.current_lap_num)
                        && self
                            .tracker
                            .current_samples()
                            .last()
                            .is_some_and(|s| me.current_lap_time_ms < s.time_ms)
                    {
                        // Voltou atrás na mesma volta (flashback, com o relógio): mede-se de
                        // novo. Com o relógio a andar é só a meta, antes do número da volta.
                        self.setores = None;
                    }
                    let len = self.tracker.track_length_m().unwrap_or(0.0);
                    // No contrarrelógio os outros carros são fantasmas.
                    let com_carros = self.session_kind != SessionKind::TimeTrial;
                    let ms = f32::from(self.garagem.2) / 3.6;
                    self.logo_atras = com_carros && close_ahead(i, &self.spot_laps, len, ms);
                    // Nos outros jogos não se sabe onde andam os outros carros.
                    let sabe =
                        self.source.game.sees_overtakes() && len > 0.0 && self.velocidade_lida;
                    self.colado_atras = sabe.then(|| close_behind(i, &self.spot_laps, len, ms));
                    // O tempo mudou e ainda não há volta de referência para o de agora: serve a
                    // mais rápida da sessão, só para saber quem vai lento. À chuva anda-se a bem
                    // mais de metade do que se anda a seco.
                    let voltas = self.tracker.laps().laps().iter();
                    let reference = self.coach.reference().or_else(|| {
                        voltas
                            .filter(|v| v.usable())
                            .min_by_key(|v| (v.time_estimated, v.time_ms))
                    });
                    let ref_speed = |d: f32| {
                        reference
                            .and_then(|r| r.sample_near(d))
                            .map(|s| s.speed_kmh / 3.6)
                    };
                    let calls =
                        self.spotter
                            .on_lap_data(i, &self.spot_laps, len, &ref_speed, now_ms);
                    self.push_spot(calls, now_ms);
                    self.track_path(l.cars[i].current_lap_num, l.cars[i].lap_distance_m);
                    self.garagem.0 = Some(l.cars[i].driver_status);
                    self.garagem.1 = l.cars[i].pit_status;
                    // Saiu das boxes (ou da garagem) para a pista: a volta-alvo, uma vez.
                    let nas_boxes = l.cars[i].pit_status != 0 || l.cars[i].driver_status == 0;
                    if self.estava_nas_boxes && !nas_boxes {
                        self.say_target(now_ms);
                        self.coach.out_of_pits();
                        if self.trocou_para_secos(l.cars[i].current_lap_num) {
                            self.coach.track_drying();
                        }
                        self.volta_de_saida = Some(l.cars[i].current_lap_num);
                    }
                    self.estava_nas_boxes = nas_boxes;
                    let volta = l.cars[i].current_lap_num;
                    if let Some(n) = self.volta_jogo
                        && volta == n.wrapping_add(1)
                    {
                        self.na_meta = self
                            .car_status()
                            .map(|st| (n, *st, self.car_damage().copied()));
                    }
                    self.distancia_volta = l.cars[i].lap_distance_m;
                    if self.distancia_volta <= INICIO_VOLTA_M
                        && !self.carro_no_inicio.iter().any(|(n, _)| *n == volta)
                        && let (Some(st), Some(d)) = (self.car_status(), self.car_damage())
                    {
                        let carro = forma_do_carro(st, Some(d));
                        self.carro_no_inicio.push((volta, carro));
                    }
                    let antes = self.volta_jogo.replace(volta);
                    if antes != Some(volta) {
                        self.viu_a_meta = antes.is_some_and(|n| volta == n.wrapping_add(1));
                        self.especialistas.na_meta(&l.cars, i);
                    }
                    self.corrida.lap = l.cars[i].current_lap_num;
                    self.corrida.pit_stops = l.cars[i].num_pit_stops;
                    self.corrida.in_pits = l.cars[i].pit_status != 0;
                    self.distancia_mudou = self.especialistas.distancia_mudou(&l.cars, i);
                    self.o_que_ja_nao_serve();
                }
            }
            Packet::CarSetups(c) => {
                // Numa corrida do F1 25, na volta em que o carro entrou nas boxes, o jogo mandou um
                // setup que não era o do piloto (todos os campos diferentes) e na seguinte voltou o
                // certo. Lá dentro fica o que havia; o primeiro depois de sair já conta (a asa da
                // frente pode mudar na paragem).
                let nas_boxes = self.is_race() && self.estava_nas_boxes;
                if let Some(i) = c.header.player_index()
                    && !nas_boxes
                    && c.cars[i].is_set()
                {
                    self.setup = Some(c.cars[i]);
                    let asa = c.next_front_wing;
                    self.proxima_asa = ASA_DA_FRENTE.contains(&asa).then_some(asa);
                }
            }
            // Só o carro do piloto (os outros não interessam aos especialistas dele). Sem
            // carro do piloto (espectador, índice 255), esquece o que havia.
            Packet::CarStatus(c) => {
                self.car_status = c
                    .header
                    .player_index()
                    .map(|i| (c.header.session_uid, c.cars[i]));
                if let Some(i) = c.header.player_index() {
                    let nas_boxes = self.garagem.1 != 0 || self.garagem.0 == Some(0);
                    // O primeiro pacote de uma volta pode ainda trazer a distância do fim da
                    // anterior.
                    let fim = self.tracker.track_length_m().unwrap_or(f32::INFINITY);
                    let at_start = self.distancia_volta <= INICIO_VOLTA_M
                        || self.viu_a_meta && self.distancia_volta >= fim - INICIO_VOLTA_M;
                    let call = self.car_health.on_status(&FuelNow {
                        fuel_kg: c.cars[i].fuel_in_tank,
                        lap: self.corrida.lap,
                        total_laps: self.corrida.total_laps,
                        race: self.session_kind == SessionKind::Race,
                        at_start,
                        odd: nas_boxes || self.corrida.safety_car != 0,
                        finished: self.terminou,
                        race_rules: self.em_corrida(),
                        grip: self.aderencia_do_consumo(&c.cars[i]),
                    });
                    self.push_health(call.into_iter().collect(), now_ms);
                    self.especialistas_na_volta(call.is_some(), now_ms);
                    let bandeira = c.cars[i].vehicle_fia_flags;
                    if bandeira != 2 && self.arbiter.withdraw(|m| m.key == BLUE_KEY) {
                        self.spotter.blue_unheard();
                    }
                    let azul = self.spotter.own_flag(bandeira, now_ms);
                    self.push_spot(azul.into_iter().collect(), now_ms);
                }
            }
            Packet::CarDamage(c) => {
                self.car_damage = c
                    .header
                    .player_index()
                    .map(|i| (c.header.session_uid, c.cars[i]));
                if let Some(i) = c.header.player_index() {
                    let d = &c.cars[i];
                    let calls = self.car_health.on_damage(
                        d.tyres_wear,
                        d.front_left_wing_damage,
                        d.front_right_wing_damage,
                    );
                    self.push_health(calls, now_ms);
                }
            }
            Packet::CarTelemetry(t) => {
                if let Some(i) = t.header.player_index() {
                    self.garagem.2 = t.cars[i].speed_kmh;
                    self.velocidade_lida = true;
                    let nas_boxes = self.garagem.1 != 0 || self.garagem.0 == Some(0);
                    let sem_limites = self.pneus_sem_limites();
                    // Em corrida, à saída das boxes, "Volta de saída" (o conselheiro dos pneus) fica no
                    // lugar de "Pneus frios, primeira volta com cuidado.".
                    let corrida = self.em_corrida();
                    let aviso = self.tyres.on_telemetry(
                        t.cars[i].tyres_inner_temperature,
                        nas_boxes,
                        sem_limites,
                        now_ms,
                    );
                    if let Some(text) =
                        aviso.filter(|t| !corrida || *t != drivingai_engineer::tyres::COLD)
                    {
                        let msg = Message::new(
                            especialistas::TEMPERATURA,
                            Topic::Tyres,
                            Priority::Normal,
                            text,
                            now_ms,
                            TYRES_TTL_MS,
                        );
                        self.arbiter.push(msg, &self.prefs);
                    }
                    if t.cars[i].speed_kmh >= PARADO_KMH {
                        self.cut_plan_if_speaking(now_ms);
                    }
                }
            }
            _ => {}
        }
        if let Packet::Session(s) = packet {
            let antes = self.coach.condition();
            self.coach
                .set_condition(Condition::from_f1(s.weather, s.track_temperature));
            if self.coach.condition() != antes {
                // Outra condição (ex.: começou a chover): o ritmo é o das voltas desta.
                self.update_rhythm();
            }
            if std::mem::replace(&mut self.tempo_lido, true)
                && !self.coach.condition().same_grip(antes)
            {
                self.pista_mudou();
            }
            // Só o F1 25 diz a pista neste campo; os outros jogos dizem-na na fonte.
            if self.source.game == Game::F1_25 {
                self.track_id = Some(s.track_id);
                self.track_temp_c = Some(s.track_temperature);
                // As curvas levam o número oficial da pista, se houver tabela confirmada.
                if !self.curvas_decididas {
                    self.coach
                        .set_official(drivingai_engineer::official_corners(
                            s.track_id,
                            f32::from(s.track_length_m),
                        ));
                }
            }
            let previsao: Vec<Previsao> = s
                .weather_forecast
                .iter()
                .filter(|f| f.session_type == s.session_type)
                .map(|f| Previsao {
                    minutos: f.time_offset_min,
                    tempo: f.weather,
                })
                .collect();
            for aviso in
                self.conditions
                    .on_session(s.weather, s.safety_car_status, &previsao, now_ms)
            {
                let msg = match aviso {
                    Aviso::Critico(t) => Message::new(
                        BANDEIRA,
                        Topic::Safety,
                        Priority::Critical,
                        t,
                        now_ms,
                        FLAG_TTL_MS,
                    ),
                    Aviso::Importante(t) => {
                        Message::new(CHUVA, Topic::Safety, Priority::High, t, now_ms, RAIN_TTL_MS)
                            .by(Specialist::Weather)
                    }
                    Aviso::Conselho(t) => Message::new(
                        "condicoes-conselho",
                        Topic::Safety,
                        Priority::Normal,
                        t,
                        now_ms,
                        // Mesmo prazo do aviso: um conselho de chuva dito sozinho minutos
                        // depois (ou depois de "a pista está a secar") já não serve.
                        RAIN_TTL_MS,
                    )
                    .by(Specialist::Weather),
                };
                if msg.key == BANDEIRA {
                    self.nova_da_pista();
                    self.anotar_aviso(BANDEIRA);
                }
                self.arbiter.push(msg, &self.prefs);
            }
            // Primeiro as zonas, com o Safety Car de antes: se o Safety Car acaba no mesmo
            // pacote em que as amarelas acabam, diz-se só "Bandeira verde.".
            self.corrida_formacao = s.safety_car_status == 3;
            let zones: Vec<(f32, i8)> = s.marshal_zones.iter().map(|z| (z.start, z.flag)).collect();
            let calls = self
                .spotter
                .on_marshal_zones(&zones, f32::from(s.track_length_m), now_ms);
            self.push_spot(calls, now_ms);
            self.spotter
                .set_safety_car(matches!(s.safety_car_status, 1 | 2));
            // A amarela voltou antes de se dizer "Pista livre.".
            if self.spotter.track_is_yellow() && self.arbiter.withdraw(|m| m.key == TRACK_CLEAR_KEY)
            {
                self.spotter.track_clear_unheard();
                self.pista_por_dizer = false;
            }
            let kind = SessionKind::from_f1(s.session_type);
            if kind != self.session_kind {
                self.session_kind = kind;
                self.apply_auto_mode();
            }
            // Plano de corrida: guarda-se o que o jogo diz da corrida; diz-se no fim deste
            // pacote, se o carro estiver mesmo parado na grelha (ver `maybe_race_plan`).
            self.plano_info = (kind == SessionKind::Race && !self.plano_feito).then(|| {
                drivingai_engineer::RaceInfo {
                    total_laps: s.total_laps,
                    pit_window: (s.pit_stop_window_ideal_lap, s.pit_stop_window_latest_lap),
                    forecast: s
                        .weather_forecast
                        .iter()
                        .filter(|f| f.session_type == s.session_type)
                        .map(|f| (f.time_offset_min, f.weather, f.rain_percentage))
                        .collect(),
                    track_temp_c: s.track_temperature,
                    ..Default::default()
                }
            });
        }
        if let Packet::Session(s) = packet {
            self.follow_race_plan(s, now_ms);
            if self.pista_neutra()
                && let Some(n) = self.volta_jogo
                && !self.volta_neutra(n)
            {
                self.neutras.push((n, self.distancia_volta));
            }
        }
        // Semáforos acesos ou apagados: a partida começou, o plano já não se diz.
        if let Packet::Event(e) = packet
            && matches!(e.event, Event::StartLights { .. } | Event::LightsOut)
        {
            if matches!(e.event, Event::LightsOut) {
                self.arrancou = true;
                self.luzes_s = Some(self.sessao_s);
                // Também numa segunda partida, depois de uma bandeira vermelha.
                self.spotter.lights_out(now_ms);
            }
            self.plano_feito = true;
            self.plano_info = None;
            self.briefing.clear();
            self.repetir_conversa = None;
            self.cut_plan_if_speaking(now_ms);
        }
        // Bandeiras e Safety Car a recolher (eventos do jogo): o spotter avisa.
        if let Packet::Event(e) = packet {
            let call = match e.event {
                Event::RedFlag => {
                    self.car_health.lap_is_odd();
                    Some(self.spotter.red_flag())
                }
                Event::ChequeredFlag => Some(self.spotter.chequered()),
                Event::SafetyCar {
                    safety_car_type,
                    event_type,
                } => self.spotter.safety_car_event(safety_car_type, event_type),
                _ => None,
            };
            self.push_spot(call.into_iter().collect(), now_ms);
        }
        // UDP Action (evento BUTN), se for ela a fonte do botão. Os botões antes da corrida
        // podem vir com o ano e os números de imagem a 0 (bug do F1 25): não se usam esses
        // campos aqui.
        if self.talk_source == TalkSource::UdpAction
            && let Packet::Event(e) = packet
            && let Event::Buttons { status } = e.event
        {
            let down = buttons::is_udp_action_pressed(status, self.talk_action);
            self.on_button(down, now_ms);
        }
        if let Some(ev) = self.ptt.tick(now_ms) {
            self.on_talk(ev, now_ms);
        }
        // Calou-se a voz, e o botão desapareceu antes de se saber o que ele queria (o volante desligou-se): o
        // aviso que se estava a dizer volta a dizer-se.
        if self.calada && !self.ptt.pressed() {
            self.calada = false;
            self.cortou(now_ms);
        }
        // Fim da sessão dito pelo jogo: resumo já (com as voltas ainda todas aqui).
        if let Packet::Event(e) = packet
            && matches!(e.event, Event::SessionEnded)
        {
            // F1 25: a última volta pode ainda estar à espera do tempo oficial, e entra no resumo.
            self.close_waiting_lap();
            self.flush_closed_laps();
            self.end_summary = self.session_summary(true);
            self.acabou = true;
            // Depois do resumo: a voz não muda com as medidas que só se fazem agora.
            self.finish_corner_metrics();
        }
        let closed = self.tracker.push(packet).cloned();
        if self.tracker.session_generation() != self.generation {
            self.new_session();
        }
        self.licenca.on_packet(packet);
        let flashback = self.tracker.take_flashback();
        if let Some(fb) = &flashback {
            self.undo_emitted(fb);
            let relogio = match packet {
                Packet::LapData(l) => l.header.session_time,
                _ => f32::NEG_INFINITY,
            };
            self.undo_until(fb.lap, fb.distance_m, relogio, now_ms);
        }
        // Também depois do flashback, e já na sessão nova se for outra.
        self.conselheiros_pacote(packet, now_ms);
        self.ler_momentos(packet, now_ms);
        // Depois do flashback: o que este pacote traz de novo já não se perde com ele.
        self.diretor(packet, now_ms);
        self.extras.ler(
            self.source.game == Game::F1_25,
            packet,
            flashback.map(|f| (f.lap, f.distance_m)),
            self.generation,
            now_ms,
        );
        if let Some(lap) = closed {
            self.lap_closed(lap, now_ms);
        }
        if let Some(n) = self.tracker.take_completed() {
            self.lap_completed(n, now_ms);
        }
        // Só com o pacote das voltas: é ele que diz se houve um flashback (já tratado acima).
        if matches!(packet, Packet::LapData(_))
            && let Some(h) = &self.held_lap
            && (now_ms.saturating_sub(self.held_since_ms) >= EMIT_AFTER_MS
                || (self
                    .tracker
                    .current_samples()
                    .last()
                    .is_some_and(|s| s.distance_m > EMIT_AFTER_M)
                    && self.tracker.current_lap() == Some(h.lap.number.wrapping_add(1))))
        {
            let h = self.held_lap.take().expect("existe");
            self.emit_closed(h);
        }
        if matches!(packet, Packet::LapData(_)) {
            let neutra = self.pista_neutra();
            let saida = self.volta_jogo.is_some_and(|n| self.volta_das_boxes(n));
            let devagar = neutra || saida || self.corrida.in_pits;
            // Em corrida, os conselhos contam-se por volta com os outros temas, e nenhum vai contra
            // o que já se mandou fazer.
            self.arbiter.on_lap(self.corrida.lap);
            self.rever_ordens();
            let corrida = self.em_corrida();
            self.coach
                .set_race(corrida.then_some(&self.conselheiros.ordens));
            let calar = devagar || self.prioridades_mandam();
            if self.coach.set_car(self.carro_mudou()) {
                self.larga_conselhos();
            }
            // Em corrida os conselhos levam os números da sessão, que podem não ser os do treinador: quem
            // os cria é que os retira.
            let amarelas = self.curvas_com_amarela();
            if !corrida && !amarelas.is_empty() {
                self.arbiter.withdraw(|m| {
                    let n = m.key.strip_prefix(CORNER_KEY).and_then(|n| n.parse().ok());
                    n.is_some_and(|n| amarelas.contains(&n))
                });
            }
            let amostras = self.tracker.current_samples();
            if let Some(d) = amostras.last().map(|s| s.distance_m) {
                if devagar || self.spotter.yellow_at(d) {
                    self.coach.not_racing(d);
                }
                if self.logo_atras || self.spotter.alongside() {
                    self.coach.close_behind(d);
                }
            }
            let calls = self.coach.on_progress(amostras, &self.prefs);
            if neutra || saida {
                self.coach.forget_tips();
            }
            let calls = calls.into_iter().filter(|c| !amarelas.contains(&c.corner));
            for call in calls.filter(|_| !calar) {
                if self.em_ritmo && call.loss_ms < drivingai_engineer::fatigue::SMALL_TIP_MS {
                    continue;
                }
                self.arbiter
                    .push(Message::from_call(call, now_ms), &self.prefs);
            }
            self.conselheiros_progresso(now_ms);
        }

        // Volta de formação, grelha antes da partida, contrarrelógio (fantasmas): o spotter
        // não fala de outros carros.
        self.spotter.set_quiet_cars(
            self.corrida_formacao
                || self.session_kind == SessionKind::TimeTrial
                || (self.session_kind == SessionKind::Race
                    && !(self.arrancou || self.corrida.lap >= 2)),
        );
        let d = self
            .tracker
            .current_samples()
            .last()
            .map_or(f32::NAN, |s| s.distance_m);
        let speaking = self.speaking(now_ms);
        if !speaking && self.speaking_until_ms != 0 {
            self.ouviu_ate_ao_fim();
            self.arbiter.finished_speaking(self.speaking_until_ms);
            self.speaking_until_ms = 0;
            self.speaking_topic = None;
        }
        // Um conselho para antes de uma curva já não serve em cima dela, nem depois.
        let len = self.tracker.track_length_m().unwrap_or(0.0);
        // (O que tem janela própria sai da fila pela conta do árbitro.)
        self.arbiter.withdraw(|m| {
            m.window.is_none() && m.before_m.is_some_and(|b| too_late_for(b, d, len))
        });
        self.calar_na_volta_da_paragem();
        self.arruma_quem_rebentou();
        let mut out = Vec::new();
        let racing = self.em_corrida();
        // Nas boxes ou parado (um pião) o tempo da referência não diz nada: não há travagem à espera.
        let parado = self.velocidade_lida && self.garagem.2 < PARADO_KMH;
        let (coach, sem_medida) = (&self.coach, self.corrida.in_pits || parado);
        let ate = |m: Option<f32>| match m {
            _ if sem_medida => None,
            Some(m) => coach.ms_until(d, m),
            None => coach.free_ms(d),
        };
        if !self.a_voltar_atras
            && let Some(dec) = self.arbiter.poll_at(
                DrivingState {
                    now_ms,
                    in_corner: in_corner(self.coach.braking_zones(), d),
                    speaking,
                    // Botão carregado (mesmo que ainda possa ser um toque): não começa a falar.
                    driver_talking: self.ptt.blocks_engineer(),
                    alongside: self.spotter.alongside(),
                    close_ahead: self.logo_atras || racing && self.spotter.slow_ahead(),
                    racing,
                    close_behind: self.colado_atras,
                    hurried: racing && coach.hurried(d, f32::from(self.garagem.2)),
                    longest_straight: racing
                        && self.arbiter.late_reply(now_ms)
                        && coach.on_longest_straight(d),
                },
                &ate,
                &self.prefs,
            )
        {
            let ate_travar_ms = ate(None);
            let (Decision::Say(m) | Decision::Interrupt(m)) = &dec;
            self.spotter
                .on_air(m, matches!(dec, Decision::Interrupt(_)), now_ms);
            let text = m.text.clone();
            // Aprender com o uso: o que o engenheiro diz, por tema (a repetição pedida e as
            // respostas dele próprio não contam).
            let learn_topic =
                (m.from != Specialist::Engineer && m.key != REPETE).then_some(m.topic);
            // Uma repetição é a frase que repete.
            let (key, obrigatoria) = if m.key == REPETE {
                (self.a_repetir.clone(), self.repete_obrigatoria)
            } else {
                // Nem as respostas dele, nem o lembrete que o piloto pediu.
                let pedida = m.from == Specialist::Engineer || m.key == pedidos::BOX;
                (m.key.clone(), !pedida && m.topic.mandatory())
            };
            if e_da_pista(&m.key) {
                self.pista_por_dizer = false;
            }
            let repetida = m
                .is_repeat()
                .then(|| self.said.iter().rposition(|s| s.text == text))
                .flatten();
            if let Some(i) = repetida {
                // Foi cortada e diz-se do princípio: é a mesma, não conta duas vezes.
                self.said.remove(i);
            } else if let Some(t) = learn_topic.filter(|_| !m.is_repeat()) {
                self.usage.said(t);
            }
            if m.key == BANDEIRA {
                self.conditions.bandeira_ouvida();
            }
            self.speaking_topic = learn_topic;
            let corner = m.key.strip_prefix(CORNER_KEY).and_then(|n| n.parse().ok());
            if let (Some(n), Some(gap), false) = (corner, m.later_m, m.is_repeat()) {
                self.coach.later_said(n, gap);
            }
            // Quem só perguntou pelos pneus não recebeu uma ordem: os conselhos ficam, a não ser que ela já
            // valesse, ou que o engenheiro lha fosse dar agora.
            let ordem = !pedidos::e_resposta(&key)
                || self.conselheiros.ordens.tyres
                || self.resposta_e_ordem(&text);
            if text == drivingai_engineer::stint::SAVE_TYRES && ordem {
                self.coach.save_tyres();
                // O que esperava pela vez gastava-os.
                self.arbiter.withdraw(|m| {
                    m.later_m.is_some()
                        || m.key.starts_with(CORNER_KEY) && m.topic == Topic::Throttle
                });
            }
            if m.is_repeat() {
                self.ouviu_outra_vez(m);
            } else {
                self.conselheiros_ouvida(m, now_ms);
            }
            self.medir_invasao(m, ate_travar_ms);
            // Estimativa: a voz diz a seguir quanto demora ([`Self::set_speech_duration`]).
            self.speaking_until_ms = now_ms + u64::from(m.ms);
            if self.said.len() >= MAX_SAID {
                self.said.drain(..MAX_SAID / 10);
            }
            self.said.push(Said {
                key,
                lap: self.tracker.current_lap().unwrap_or(0),
                distance_m: if d.is_finite() { d } else { 0.0 },
                corner,
                text: text.clone(),
                conversa: false,
                topic: learn_topic,
                passou: false,
                obrigatoria,
                later_m: m.later_m,
            });
            // O ecrã mostra o que se disse na língua da voz (o texto dos pedaços gravados
            // nessa língua). Sem texto nessa língua a voz ES/EN não a diz: o ecrã também não
            // (fica a anterior, como na janela da app).
            // (A resposta a um pedido traz também o que não se ouve.)
            if let Some(t) = self.escrito(m) {
                self.radio = t;
            }
            out.push(dec);
        }
        // O que saiu da fila sem se ouvir volta a quem o criou. Fora de corrida, como sempre: só a
        // "Pista livre.", que ainda faz falta ao piloto se a pista continuar livre (sem bandeira
        // vermelha), e a frase da bateria, que ficou de uma corrida em que ele mudou de modo: sem a
        // receber de volta, o conselheiro dela esperava-a até ao fim.
        for m in self.arbiter.take_unheard() {
            if m.key == TRACK_CLEAR_KEY && !self.spotter.track_is_yellow() && !self.corrida_parada()
            {
                self.spotter.track_clear_unheard();
                self.arbiter.handed_back(&m);
            }
            if racing || da_bateria(&m.key) {
                self.conselheiros_por_ouvir(&m);
            }
        }
        if self
            .last_publish_ms
            .is_none_or(|t| now_ms >= t + self.publish_every_ms || now_ms < t)
        {
            self.last_publish_ms = Some(now_ms);
            self.hub.publish(&self.snapshot());
        }
        self.painel.ler(self.source.game, packet, now_ms);
        self.painel.publicar(&self.hub, now_ms);
        if out.is_empty() {
            self.maybe_race_plan(now_ms);
        } else {
            self.plano_a_falar = false;
        }
        out
    }

    /// Um pacote sem o id da sessão (UID 0) no meio de uma: pode trazer os campos a zero (bug
    /// visto no F1 25). Lido como os outros, parecia um flashback para a volta 0 e apagava as
    /// voltas, a fila do rádio e o carro que está ao lado. Fica sem conteúdo, e o resto (a
    /// voz, o botão) segue. Os eventos leem-se: os botões vêm muitas vezes assim. Sem nenhum
    /// pacote com id há [`SEM_ID_MS`], é o jogo que não o dá, e lê-se tudo.
    fn sem_sessao(&mut self, packet: &Packet, now_ms: u64) -> Option<Packet> {
        let header = match packet {
            Packet::Event(_) => return None,
            p => p.header()?,
        };
        if header.session_uid != 0 {
            self.com_id_ms = Some(now_ms);
            return None;
        }
        self.com_id_ms
            .filter(|&t| now_ms.saturating_sub(t) < SEM_ID_MS)
            .map(|_| Packet::Other {
                header: *header,
                // Um tipo que aqui ninguém lê.
                id: PacketId::LobbyInfo,
            })
    }

    /// Um pacote que chegou depois de outro mais novo do mesmo tipo (a rede trocou-os). Lido como
    /// os outros, o das voltas parecia um flashback: cortava a frase de segurança a meio, esvaziava
    /// a fila do rádio (a bandeira vermelha só se dá uma vez) e apagava amostras da volta. Fica sem
    /// conteúdo. Pelo número da imagem que, na especificação da EA, não volta atrás com um
    /// flashback (`m_overallFrameIdentifier`; ⚠️ por confirmar no jogo): se voltasse, um flashback
    /// recua muito mais do que [`IMAGENS_TROCADAS`], e lia-se na mesma.
    fn fora_de_ordem(&mut self, packet: &Packet) -> Option<Packet> {
        let tipo = match packet {
            Packet::Motion(_) => 0,
            Packet::Session(_) => 1,
            Packet::LapData(_) => 2,
            Packet::CarTelemetry(_) => 3,
            Packet::CarStatus(_) => 4,
            Packet::CarDamage(_) => 5,
            _ => return None,
        };
        let header = *packet.header()?;
        let (sessao, ultima) = self.imagens[tipo];
        let imagem = header.overall_frame_identifier;
        if sessao == header.session_uid
            && (1..=IMAGENS_TROCADAS).contains(&ultima.saturating_sub(imagem))
        {
            return Some(Packet::Other {
                header,
                id: PacketId::LobbyInfo,
            });
        }
        self.imagens[tipo] = (header.session_uid, imagem);
        None
    }

    /// O relógio da sessão, e se o jogo acabou de voltar atrás: pelo evento do flashback ou por um
    /// pacote com o relógio atrasado. Até ao pacote das voltas, que diz para onde, não se começa a
    /// dizer nada: uma bandeira que esperava pela vez pode já não ter acontecido.
    fn ler_relogio(&mut self, packet: &Packet) {
        let Some(h) = packet.header() else {
            return;
        };
        // Os eventos vêm às vezes com o cabeçalho a zeros.
        if h.session_uid != 0 || !matches!(packet, Packet::Event(_)) {
            let antes = std::mem::replace(&mut self.sessao_s, h.session_time);
            // Um flashback para antes das luzes: apagam-se outra vez quando o relógio lá chegar (não
            // se sabe se o jogo volta a mandar o evento).
            if self
                .luzes_s
                .is_some_and(|l| antes < l && l <= self.sessao_s)
            {
                self.spotter.lights_out(self.clock_ms);
            }
        }
        match packet {
            Packet::LapData(_) => {
                self.voltas_s = h.session_time;
                self.a_voltar_atras = false;
            }
            Packet::Event(e) => {
                self.a_voltar_atras |= matches!(e.event, Event::Flashback { .. });
            }
            _ => {
                self.a_voltar_atras |= self.uid_voltas == Some(h.session_uid)
                    && h.session_time + RECUO_S < self.voltas_s;
            }
        }
    }

    /// O que o engenheiro aprendeu com o uso (para guardar no PC).
    pub fn usage(&self) -> &UsageLog {
        &self.usage
    }

    /// Repõe o que estava guardado no PC (ao abrir a app).
    pub fn set_usage(&mut self, log: UsageLog) {
        self.usage = log;
    }

    /// Propostas ao piloto (aprender com o uso): nunca segurança nem limites de pista.
    pub fn suggestions(&self) -> Vec<Suggestion> {
        self.usage.suggestions(&self.prefs)
    }

    /// O piloto aceitou uma proposta: muda as preferências. `false` se já não vale.
    pub fn accept_suggestion(&mut self, s: Suggestion) -> bool {
        self.usage.accept(s, &mut self.prefs)
    }

    /// O piloto recusou: não volta a ser proposta.
    pub fn decline_suggestion(&mut self, s: Suggestion) {
        self.usage.decline(s);
    }

    /// Esquecer tudo o que aprendeu.
    pub fn forget_usage(&mut self) {
        self.usage.forget();
    }

    /// Entrega ao árbitro o desgaste, o dano e o combustível.
    fn push_health(&mut self, calls: Vec<HealthCall>, now_ms: u64) {
        for c in calls {
            let msg = match c {
                HealthCall::TyresWorn => Message::new(
                    especialistas::DESGASTE,
                    Topic::Tyres,
                    Priority::Normal,
                    c.text(),
                    now_ms,
                    HEALTH_TTL_MS,
                ),
                // Dano: importante e não se silencia (segurança); é dos sistemas do carro.
                HealthCall::FrontWing => Message::new(
                    especialistas::ASA,
                    Topic::Safety,
                    Priority::High,
                    c.text(),
                    now_ms,
                    HEALTH_TTL_MS,
                )
                .by(Specialist::Systems),
                HealthCall::SaveFuel => Message::new(
                    especialistas::COMBUSTIVEL,
                    Topic::Fuel,
                    Priority::Normal,
                    self.pede_combustivel(),
                    now_ms,
                    HEALTH_TTL_MS,
                ),
            };
            self.arbiter.push(msg, &self.prefs);
        }
    }

    /// Entrega ao árbitro o que o spotter tem a dizer (segurança: não se silencia).
    fn push_spot(&mut self, calls: Vec<SpotCall>, now_ms: u64) {
        for c in calls {
            if c.key == SIDE_KEY && !c.text.is_empty() {
                // Com carros ao lado, a distância medida na meta já não é essa.
                self.arbiter.withdraw(|m| m.key == especialistas::DISTANCIA);
            }
            if e_da_pista(c.key) && !c.text.is_empty() {
                self.nova_da_pista();
            }
            self.anotar_aviso(c.key);
            self.arbiter.push(c.message(now_ms), &self.prefs);
        }
    }

    /// Este aviso de segurança entregou-se agora (para um flashback saber se é de antes dele).
    fn anotar_aviso(&mut self, chave: &'static str) {
        self.avisos.retain(|(k, _)| *k != chave);
        self.avisos.push((chave, self.sessao_s));
    }

    /// O que muda o que se gasta por volta: quanto chove e o tipo de pneu. `None` enquanto o jogo não disser
    /// que tempo faz (também logo a seguir a um flashback).
    fn aderencia_do_consumo(&self, st: &drivingai_telemetry_f1::CarStatus) -> Option<Grip> {
        let chove = match self.coach.condition() {
            Condition::LightRain => 1,
            Condition::HeavyRain => 2,
            _ => 0,
        };
        self.tempo_lido
            .then(|| (chove, forma_do_carro(st, None).wet_tyres()))
    }

    /// Não se sabe a que temperatura trabalham estes pneus: chuva a cair, ou intermédios ou pneus de chuva
    /// montados (composto visual 7 e 8 na especificação). E os limites são os dos pneus do F1: com outro
    /// carro (F2, clássicos) também não servem.
    fn pneus_sem_limites(&self) -> bool {
        self.coach.condition().is_wet()
            || self
                .car_status()
                .is_some_and(|c| matches!(c.visual_tyre_compound, 7 | 8))
            || !self.f1_tyres()
    }

    /// Há mais a dizer dos pneus do que o desgaste (furo, bolhas, frios, quentes ou há pouco quentes, chuva),
    /// ou não se sabe: não se diz que estão bem, nem a meio do stint nem a quem pergunta.
    fn pneus_por_ver(&self) -> bool {
        let pneus = self.painel.painel().pneus;
        let (Some(st), Some(d), Some(pneus)) = (self.car_status(), self.car_damage(), pneus) else {
            return true;
        };
        self.pneus_sem_limites()
            || forma_do_carro(st, Some(d)).puncture_pct >= FURO_PCT
            || d.tyre_blisters.iter().any(|&b| b > 0)
            || pneus.frios
            || pneus.rodas.iter().any(|r| r.quente)
            || self.tyres.hot(self.clock_ms)
    }

    /// Safety Car em pista (ou virtual), ou bandeira vermelha: anda-se devagar por obrigação.
    fn pista_neutra(&self) -> bool {
        matches!(self.corrida.safety_car, 1 | 2) || self.corrida_parada()
    }

    /// Houve Safety Car (ou virtual) ou bandeira vermelha em parte desta volta?
    fn volta_neutra(&self, n: u8) -> bool {
        self.neutras.iter().any(|&(v, _)| v == n)
    }

    /// Esta volta não serve de medida às outras nem se compara com elas: andou-se devagar por
    /// obrigação, ou foi parte a seco e parte à chuva.
    fn volta_a_parte(&self, n: u8) -> bool {
        self.volta_neutra(n) || self.mistas.iter().any(|&(v, _)| v == n)
    }

    /// É a volta em que se saiu das boxes, com os pneus frios? (No contrarrelógio, recomeçar a volta
    /// pode parecer uma saída.)
    fn volta_das_boxes(&self, n: u8) -> bool {
        self.volta_de_saida == Some(n) && self.session_kind != SessionKind::TimeTrial
    }

    /// Ao sair das boxes na volta `n`: trocou pneus de chuva por pneus de seco? A volta anterior
    /// começou-se ainda com os de antes.
    fn trocou_para_secos(&self, n: u8) -> bool {
        let antes = self.carro_no_inicio.iter().rev().find(|(v, _)| *v != n);
        let agora = self.car_status().map(|st| forma_do_carro(st, None));
        antes.is_some_and(|(_, c)| c.wet_tyres()) && agora.is_some_and(|c| c.dry_tyres())
    }

    /// Esta volta deu-se à chuva com pneus de chuva e a de referência ainda com pneus de seco? Com
    /// pneus tão diferentes não se comparam curvas, e o engenheiro calava-se até uma volta ser mais
    /// rápida do que essa, o que pode nunca acontecer se a pista molhou mais.
    fn estreia_pneus_de_chuva(&self, lap: &Lap) -> bool {
        let carro = |n: u8| self.carro_no_fim.iter().find(|(v, _)| *v == n);
        let referencia = self.coach.reference().and_then(|r| carro(r.number));
        self.coach.condition().is_wet()
            && !self.volta_das_boxes(lap.number)
            && carro(lap.number).is_some_and(|(_, c)| c.wet_tyres())
            && referencia.is_some_and(|(_, c)| c.dry_tyres())
    }

    /// As curvas que ficam num setor com amarela.
    fn curvas_com_amarela(&self) -> Vec<u8> {
        let curvas = self.coach.corners().iter();
        curvas
            .filter(|c| self.spotter.yellow_at(c.apex_m))
            .map(|c| c.number)
            .collect()
    }

    /// Começou ou parou de chover: o que se mediu era de outra pista.
    fn pista_mudou(&mut self) {
        self.larga_conselhos();
        self.coach.track_changed();
        if let Some(n) = self.volta_jogo {
            self.mistas.push((n, self.distancia_volta));
            // A anterior ainda espera pelo tempo oficial, e fechava já com o tempo de agora.
            let antes = n.wrapping_sub(1);
            if !self.lap_condition.iter().any(|&(v, _)| v == antes) {
                self.mistas.push((antes, f32::INFINITY));
            }
        }
    }

    /// Os conselhos de curva que já se mediram eram para outro carro ou outra pista: os que esperam
    /// pela vez não se dizem, o que se está a dizer não volta à fila se o cortarem, e nenhum se
    /// repete a pedido.
    fn larga_conselhos(&mut self) {
        let repete = self.a_repetir.starts_with(CORNER_KEY);
        self.arbiter
            .forget(|m| m.key.starts_with(CORNER_KEY) || repete && m.key == REPETE);
        for s in &mut self.said {
            s.passou |= s.corner.is_some();
        }
    }

    fn agora(&self) -> Agora {
        Agora {
            neutra: self.pista_neutra(),
            safety_car: self.corrida.safety_car == 1,
            boxes: self.corrida.in_pits,
            distancia_mudou: self.distancia_mudou,
            azul: self.car_status().is_some_and(|c| c.vehicle_fia_flags == 2),
            amarela: self.spotter.track_is_yellow(),
            // (Com a corrida parada já se mandou toda a gente às boxes.)
            janela_aberta: self.corrida.window_is_open() && !self.corrida_parada(),
            janela_acaba: self.corrida.window_ends_this_lap() && !self.corrida_parada(),
        }
    }

    /// A frase com esta chave deixou de servir enquanto esperava? Se é de um conselheiro, diz ele.
    fn ja_nao_serve(&self, agora: Agora, chave: &str) -> bool {
        self.conselheiros_ainda_serve(chave)
            .map_or_else(|| agora.ja_nao_serve(chave), |serve| !serve)
    }

    /// O mesmo para uma frase já dita que se pede outra vez.
    fn repetida_mentia(&self, chave: &str) -> bool {
        self.conselheiros_ainda_serve(chave)
            .map_or_else(|| self.agora().repetida_mentia(chave), |serve| !serve)
    }

    /// Tira da fila o que deixou de servir enquanto esperava ([`Agora`]).
    fn o_que_ja_nao_serve(&mut self) {
        let agora = self.agora();
        let fora = |m: &Message| {
            self.ja_nao_serve(agora, &m.key)
                || m.key == REPETE && self.repetida_mentia(&self.a_repetir)
        };
        let fora: Vec<String> = self
            .arbiter
            .pending()
            .iter()
            .filter(|m| fora(m))
            .map(|m| m.key.clone())
            .collect();
        if !fora.is_empty() {
            self.arbiter.withdraw(|m| fora.contains(&m.key));
        }
    }

    /// Há uma frase nova sobre o estado da pista: repetir a de antes era mentira.
    fn nova_da_pista(&mut self) {
        self.pista_por_dizer = true;
        if e_da_pista(&self.a_repetir) {
            self.arbiter.withdraw(|m| m.key == REPETE);
        }
    }

    /// Diz o plano de corrida se o carro está mesmo parado na grelha antes da partida:
    /// telemetria e volta já lidas (nunca com o 0 de antes de chegar a telemetria), volta 1,
    /// voz calada e nada mais dito neste pacote.
    fn maybe_race_plan(&mut self, now_ms: u64) {
        if self.plano_feito
            || !self.velocidade_lida
            || self.garagem.2 >= PARADO_KMH
            || !self.volta_jogo.is_some_and(|l| l <= 1)
            || now_ms < self.speaking_until_ms
        {
            // A espera recomeça quando voltar a estar parado na grelha com a voz calada.
            self.plano_espera_desde = None;
            return;
        }
        if self.plano_info.is_none() {
            return;
        }
        if self.source.game == Game::F1_25
            && (self.car_status().is_none() || self.car_damage().is_none())
        {
            let desde = *self.plano_espera_desde.get_or_insert(now_ms);
            if now_ms.saturating_sub(desde) < CAR_STATE_WAIT_MS {
                return;
            }
        }
        let Some(mut info) = self.plano_info.take() else {
            return;
        };
        self.plano_feito = true;
        self.plano_espera_desde = None;
        info.no_inters = !self.f1_tyres();
        self.fill_tyres_and_fuel(&mut info);
        if let Some(t) = drivingai_engineer::race_plan(&info, self.lingua) {
            self.briefing.push(t);
        }
    }

    /// Fim de uma volta: guarda se teve uma saída de pista (volta invalidada pelo jogo ou um
    /// aviso de limites novo nela), para o cansaço (3.11). Voltas com boxes ou flashbacks não
    /// contam (um flashback desfaz a saída). Os avisos são o total da sessão no jogo: se
    /// descerem (o jogo reiniciou a contagem), nessa volta não se conta aviso.
    fn note_off_track(&mut self, lap: &drivingai_core::Lap) {
        // Sem o total do jogo ainda (sessão nova): não se inventa um 0 para comparar.
        let antes = std::mem::replace(&mut self.avisos_no_fecho, self.avisos_limites);
        if lap.pit || lap.flashbacks > 0 {
            return;
        }
        let aviso = matches!((antes, self.avisos_limites), (Some(a), Some(b)) if b > a);
        self.saidas.retain(|&(n, _, _)| n != lap.number);
        self.saidas
            .push((lap.number, !lap.valid || aviso, self.coach.condition()));
        // Só interessam as últimas voltas (as 5 recentes e até 10 antes).
        let max = drivingai_engineer::fatigue::RECENT * 3;
        if self.saidas.len() > max {
            self.saidas.drain(..self.saidas.len() - max);
        }
    }

    /// Fim de uma volta do F1 25 em treinos ou qualificação: o desgaste dos pneus e o
    /// combustível gasto nessa volta ensinam o ritmo de desgaste do composto e o consumo
    /// nesta pista com este carro (para o plano de corrida, que diz "nos treinos"). Só voltas sem boxes e
    /// sem flashbacks; sem estado ou danos do carro desta sessão, nada.
    fn learn_wear(&mut self, lap: &drivingai_core::Lap) {
        if self.source.game != Game::F1_25
            || !matches!(
                self.session_kind,
                SessionKind::Practice | SessionKind::Qualifying
            )
        {
            return;
        }
        let (Some(track), Some(Formula(formula)), Some((st, Some(dmg)))) = (
            self.track_id,
            self.formula(),
            self.car_at_the_line(lap.number),
        ) else {
            return;
        };
        let sample = drivingai_engineer::TyreSample {
            formula,
            track,
            compound: st.visual_tyre_compound,
            age_laps: st.tyres_age_laps,
            wear: dmg.tyres_wear,
            fuel_kg: st.fuel_in_tank,
            clean_lap: !lap.pit && lap.flashbacks == 0,
        };
        self.desgaste.on_lap(sample);
    }

    /// O estado e os danos do carro quando a volta `n` passou a meta.
    fn car_at_the_line(
        &self,
        n: u8,
    ) -> Option<(
        drivingai_telemetry_f1::CarStatus,
        Option<drivingai_telemetry_f1::CarDamage>,
    )> {
        self.na_meta
            .filter(|(v, ..)| *v == n)
            .map(|(_, st, d)| (st, d))
    }

    /// O carro de agora comparado com o da volta de referência.
    fn carro_mudou(&self) -> CarChange {
        let agora = self
            .car_status()
            .map(|st| forma_do_carro(st, self.car_damage()));
        self.coach
            .reference()
            .map_or(CarChange::Same, |r| self.muda_desde(agora, r.number))
    }

    /// Este carro comparado com o da volta `n`. Os outros jogos não dão o estado do carro, nem onde
    /// andam os outros carros: sem se saber, em corrida conta como pior (não se manda travar mais
    /// tarde), e sozinho em pista como o mesmo.
    fn muda_desde(&self, carro: Option<CarForm>, n: u8) -> CarChange {
        let da_volta = |v: &[(u8, CarForm)]| v.iter().find(|(v, _)| *v == n).map(|(_, c)| *c);
        // Sem se ter visto a volta começar, o dano pode ter sido a meio dela: conta como inteiro.
        let inicio = da_volta(&self.carro_no_inicio).unwrap_or_default();
        let referencia = da_volta(&self.carro_no_fim).unwrap_or_default();
        match carro {
            Some(c) => c.change_since(&referencia.over_a_lap(&inicio)),
            None if self.is_race() => CarChange::Worse,
            None => CarChange::Same,
        }
    }

    /// Consumo da volta que fechou (combustível e desgaste entre as duas passagens pela meta) e
    /// guarda o fim dela como início da seguinte. Só com o estado do carro desta sessão, uma
    /// volta sem boxes nem flashbacks, o início medido para esta mesma volta e valores
    /// plausíveis; o desgaste só se for o mesmo jogo de pneus (composto igual e idade +1; o jogo
    /// pode mudar a idade um pacote antes ou depois do número da volta, e aí é +0 ou +2).
    fn lap_consumption(&mut self, lap: &drivingai_core::Lap) -> Consumo {
        let agora = if self.source.game == Game::F1_25 {
            self.car_at_the_line(lap.number).map(|(st, d)| InicioVolta {
                volta: lap.number.wrapping_add(1),
                combustivel_kg: st.fuel_in_tank,
                composto: st.visual_tyre_compound,
                idade: st.tyres_age_laps,
                desgaste: d.as_ref().and_then(pneu_mais_gasto),
            })
        } else {
            None
        };
        let inicio = std::mem::replace(&mut self.inicio_volta, agora);
        let (Some(i), Some(a)) = (inicio, agora) else {
            return Consumo::default();
        };
        if i.volta != lap.number || lap.pit || lap.flashbacks > 0 {
            return Consumo::default();
        }
        let kg = i.combustivel_kg - a.combustivel_kg;
        let mesmo_jogo =
            a.composto == i.composto && (i.idade..=i.idade.saturating_add(2)).contains(&a.idade);
        let pct = match (i.desgaste, a.desgaste) {
            (Some(w0), Some(w1)) if mesmo_jogo => Some(w1 - w0),
            _ => None,
        };
        let combustivel_kg =
            Some(kg).filter(|k| k.is_finite() && (0.0..=MAX_COMBUSTIVEL_KG).contains(k));
        let desgaste_pct = pct.filter(|w| w.is_finite() && (0.0..=MAX_DESGASTE_PCT).contains(w));
        Consumo {
            combustivel_kg,
            desgaste_pct,
            composto: (combustivel_kg.is_some() || desgaste_pct.is_some()).then_some(a.composto),
        }
    }

    /// Completa o plano com os pneus da grelha, o desgaste medido nos treinos com esse
    /// composto nesta pista e a margem de combustível: o depósito na grelha a dividir pelo
    /// consumo por volta dos treinos nesta pista, menos as voltas da corrida (pacotes 7 e 10
    /// desta sessão). O valor do MFD não se usa: não está confirmado o que é.
    fn fill_tyres_and_fuel(&self, info: &mut drivingai_engineer::RaceInfo) {
        let Some(st) = self.car_status() else {
            return;
        };
        // Só o que se mediu com este carro (a F2 e o F1 gastam de maneira diferente).
        let medida = self.formula().zip(self.track_id);
        if let Some(kg) = medida.and_then(|(f, t)| self.desgaste.fuel_rate(f.0, t))
            && st.fuel_in_tank.is_finite()
            && st.fuel_in_tank > 0.0
        {
            info.fuel_margin_laps = Some(st.fuel_in_tank / kg - f32::from(info.total_laps));
        }
        // Um valor que não é número entre 0 e 100 estraga a medida: sem desgaste na grelha.
        let wear_pct = self
            .car_damage()
            .and_then(pneu_mais_gasto)
            .unwrap_or(f32::NAN);
        info.start_tyre = Some(drivingai_engineer::StartTyre {
            compound: st.visual_tyre_compound,
            age_laps: st.tyres_age_laps,
            wear_pct,
        });
        info.practice_wear =
            medida.and_then(|(f, t)| self.desgaste.rate(f.0, t, st.visual_tyre_compound));
    }

    /// A partida começou (semáforos, ou o carro a andar) com o plano ainda a falar: corta-o.
    fn cut_plan_if_speaking(&mut self, now_ms: u64) {
        if self.plano_a_falar && now_ms < self.speaking_until_ms {
            self.cortar_conversa = true;
            self.speaking_until_ms = now_ms;
        }
        self.plano_a_falar = false;
    }

    /// O "repete" pedido de uma frase da voz da conversa (o resumo), se houver.
    pub fn take_repeat_conversation(&mut self) -> Option<String> {
        self.repetir_conversa.take()
    }

    /// Briefing que não é tempo real (plano de corrida), para a voz da conversa.
    pub fn take_briefing(&mut self) -> Vec<String> {
        let b = std::mem::take(&mut self.briefing);
        if !b.is_empty() {
            self.plano_a_falar = true;
        }
        b
    }

    /// A app deve calar já a voz da conversa (o plano de corrida, a partida começou).
    pub fn take_cut_conversation(&mut self) -> bool {
        std::mem::take(&mut self.cortar_conversa)
    }

    /// "Repete" (toque no botão ou pedido por voz): a última mensagem outra vez. Se já não é
    /// verdade, não se repete: sobre os carros ao lado, diz-se o que há agora, e a uma pergunta
    /// responde-se outra vez. A que ele próprio cortou e já ia voltar sai agora, e uma vez só. "Não percebi,
    /// podes repetir?" não conta: quem a ouve e diz "repete" quer a de antes (ver [`Self::nao_se_repete`]). `false`:
    /// não há nada para repetir.
    fn repeat_last(&mut self, now_ms: u64) -> bool {
        let ha = |s: &&Said| !Self::nao_se_repete(&s.key, &s.text);
        let Some(last) = self.said.iter().rfind(ha) else {
            // Sessão nova ou tudo desfeito por um flashback.
            return false;
        };
        if let Some(q) = self.pergunta_da_chave(&last.key) {
            self.pergunta(q, now_ms);
            return true;
        }
        if let Some(t) = last.topic {
            self.usage.repeated(t);
        }
        let volta = |m: &Message| m.is_repeat() && m.key == last.key && m.text == last.text;
        if self.arbiter.pending().iter().any(volta) {
            self.arbiter
                .wanted_again(&last.key, now_ms.saturating_add(REPEAT_TTL_MS));
        } else if last.conversa {
            self.repetir_conversa = Some(last.text.clone());
        } else if last.key == SIDE_KEY {
            self.spotter.ask_again(now_ms);
        } else if last.passou
            || self.repetida_mentia(&last.key)
            || self.pista_por_dizer && e_da_pista(&last.key)
        {
            return false;
        } else {
            self.a_repetir.clone_from(&last.key);
            self.repete_obrigatoria = last.obrigatoria;
            // Em corrida a curva pode já ter passado, e "mais tarde" não se diz com um carro perto. Fora
            // dela é o mesmo texto, já.
            let corrida = self.em_corrida();
            let texto = if corrida {
                self.sem_a_seguir(&last.text)
            } else {
                last.text.clone()
            };
            // Pedido do piloto: não se silencia por tema, mas espera por uma reta.
            let mut msg = Message::new(
                REPETE,
                Topic::Safety,
                Priority::High,
                texto,
                now_ms,
                REPEAT_TTL_MS,
            )
            .by(Specialist::Engineer);
            if corrida {
                msg.later_m = last.later_m;
            }
            // Segurança e regras não esperam por uma reta onde caibam.
            if corrida && !last.obrigatoria {
                msg = msg.reply();
                // É sobre o que se acabou de ouvir: não vale tanto como uma resposta.
                msg.expires_ms = now_ms.saturating_add(REPEAT_TTL_MS);
            }
            self.arbiter.push(msg, &self.prefs);
        }
        true
    }

    /// "A seguir, curva 3: …" pedido outra vez: a curva já pode ter passado, diz-se "Curva 3: …" (se
    /// estiver gravado).
    fn sem_a_seguir(&self, texto: &str) -> String {
        texto
            .strip_prefix("A seguir, curva ")
            .map(|resto| format!("Curva {resto}"))
            .filter(|t| self.gravadas.can_say(t))
            .unwrap_or_else(|| texto.into())
    }

    /// O botão para falar está carregado neste momento (mesmo que ainda possa ser só um
    /// toque): a app abre o microfone já, para não perder o início da pergunta.
    pub fn talk_pressed(&self) -> bool {
        self.ptt.blocks_engineer()
    }

    fn on_button(&mut self, down: bool, now_ms: u64) {
        let antes = self.ptt.pressed();
        if let Some(ev) = self.ptt.on_button(down, now_ms) {
            self.on_talk(ev, now_ms);
        } else if !antes && self.ptt.pressed() {
            self.carregou(now_ms);
        }
    }

    /// Carregou no botão a meio de uma frase: cala-se já, sem esperar para saber se é um toque. Pelas colunas,
    /// a voz do engenheiro no princípio da gravação parecia a dele (ver `onset`, na `stt`), e a ordem que ele
    /// desse não se aceitava. Um aviso crítico acaba de ser dito, e a voz da conversa só pára quando ele falar.
    fn carregou(&mut self, now_ms: u64) {
        let frase = self.arbiter.current_priority();
        if !self.speaking(now_ms) {
            // Já tinha acabado, e o jogo é que não enviou nada desde então.
            self.ouviu_ate_ao_fim();
        } else if frase.is_some_and(|p| p != Priority::Critical) {
            (self.calar, self.calada) = (true, true);
            // Não acaba por si antes de se saber o que ele quer.
            self.speaking_until_ms = self.speaking_until_ms.max(now_ms + ATE_SE_SABER_MS);
        }
    }

    /// A app deve calar já a voz: ele carregou no botão para falar.
    pub fn take_hush(&mut self) -> bool {
        std::mem::take(&mut self.calar)
    }

    /// Ele cortou o que se estava a dizer (se não for crítico).
    fn cortou(&mut self, now_ms: u64) {
        if self.speaking_until_ms == 0
            || self.arbiter.current_priority() == Some(Priority::Critical)
        {
            return;
        }
        // Em corrida, de um aviso (segurança, regras, chuva, Safety Car) ele não ouviu o fim: volta a
        // dizer-se. O que ele pediu, não.
        let racing = self.em_corrida();
        let aviso = |m: &Message| {
            let pedida = pedidos::e_resposta(&m.key) || m.key == REPETE;
            let importa =
                m.priority == Priority::High || m.topic.mandatory() && m.priority != Priority::Low;
            racing && importa && !pedida
        };
        self.arbiter.driver_cuts(now_ms, aviso);
        self.speaking_until_ms = 0;
        self.speaking_topic = None;
    }

    fn on_talk(&mut self, ev: PttEvent, now_ms: u64) {
        let calada = std::mem::take(&mut self.calada);
        match ev {
            PttEvent::TalkStart => {
                // O piloto vai falar: a voz do engenheiro pára (quem chama corta o áudio),
                // exceto um aviso crítico, que acaba de ser dito.
                if !self.saying_critical()
                    && let Some(t) = self.speaking_topic.take()
                {
                    // Cortou a frase a meio: conta para aprender com o uso.
                    self.usage.cut(t);
                }
                self.cortou(now_ms);
            }
            PttEvent::TalkEnd { .. } => {
                if calada {
                    self.cortou(now_ms);
                }
                // A seguir vem a resposta à pergunta: as dicas esperam o intervalo normal. Um
                // aviso crítico que ainda se está a dizer não acabou: ninguém o pode cortar.
                if self.arbiter.current_priority() != Some(Priority::Critical)
                    || now_ms >= self.speaking_until_ms
                {
                    self.arbiter.finished_speaking(now_ms);
                }
                self.arbiter.driver_done(now_ms);
            }
            PttEvent::Repeat => {
                // Já se calou: diz-se do princípio, sem esperar pelo tempo que lhe faltava.
                if calada {
                    self.cortou(now_ms);
                }
                if self
                    .said
                    .iter()
                    .all(|s| Self::nao_se_repete(&s.key, &s.text))
                {
                    // Nada para repetir: o toque nem se anuncia.
                    return;
                }
                self.repeat_last(now_ms);
            }
            PttEvent::Stuck => {}
        }
        if self.talk_events.len() >= MAX_TALK_EVENTS {
            self.talk_events.pop_front();
        }
        self.talk_events.push_back(ev);
    }

    /// O tracker fechou uma volta: fica à espera (ver `held_lap`) e o engenheiro comenta-a.
    fn lap_closed(&mut self, lap: Lap, now_ms: u64) {
        if let Some((st, d)) = self.car_at_the_line(lap.number) {
            self.carro_no_fim.retain(|(n, _)| *n != lap.number);
            let carro = forma_do_carro(&st, d.as_ref());
            self.carro_no_fim.push((lap.number, carro));
        }
        self.note_off_track(&lap);
        self.learn_wear(&lap);
        let consumo = self.lap_consumption(&lap);
        let setores_ms = setores_da_volta(&lap, self.setores);
        // A anterior à espera (se for outra volta) já é definitiva.
        if let Some(h) = self.held_lap.take()
            && h.lap.number != lap.number
        {
            self.emit_closed(h);
        }
        // Com mais uma volta inteira feita, um flashback já não chega à anterior.
        self.confirm_waiting();
        // Medidas por curva face à referência em vigor (antes de a volta poder passar a
        // ser a referência nova).
        let mut sem_referencia = self.coach.reference().is_none();
        let corners = match self.coach.reference() {
            Some(r) => {
                let fixas = curvas_da_sessao(&self.coach, &mut self.session_corners);
                drivingai_engineer::lap_metrics(&lap, r, &fixas)
            }
            None => Vec::new(),
        };
        self.curvas_decididas = true;
        self.held_since_ms = now_ms;
        self.held_lap = Some(ClosedLap {
            game: self.source.game,
            track_key: self.track_key(),
            car_key: self.car_key(),
            formula: self.formula(),
            generation: self.generation,
            corners,
            official_corners: !self.coach.official().is_empty(),
            lap: lap.clone(),
            track_id: self.track_id,
            track_temp_c: self.track_temp_c,
            session_kind: self.session_kind,
            condition: self.coach.condition(),
            map: None,
            licenca: ResumoLicenca::default(),
            setup: self.setup,
            consumo,
            setores_ms,
            // Só quando a volta sai: até lá um flashback ainda a pode mudar.
            extras: None,
        });
        self.lap_condition.retain(|&(n, _)| n != lap.number);
        self.lap_condition
            .push((lap.number, self.coach.condition()));
        // O ritmo já com esta volta: a volta que tira (ou põe) o piloto em ritmo é julgada
        // com o estado novo.
        self.update_rhythm();
        // Atrás do Safety Car anda-se devagar de propósito: não se diz como fazer essas curvas,
        // nem a volta serve de medida às outras (nem a que foi meia a seco e meia à chuva). Se ele
        // saiu já depois dela, a volta conta, mas não é altura de falar de curvas.
        let calls = if self.volta_a_parte(lap.number) {
            self.coach.on_slow_lap();
            Vec::new()
        } else {
            let calls = self.coach.on_lap_closed(&lap, &self.prefs);
            if self.estreia_pneus_de_chuva(&lap) {
                // Mesmo mais lenta, é esta que mede as seguintes. Ela não tem com que se comparar, e
                // o site sabe assim que daqui em diante a referência é outra.
                sem_referencia |= self.coach.set_reference(lap.clone());
            }
            calls
        };
        let calar = self.pista_neutra()
            || self.corrida.in_pits
            || self.volta_das_boxes(lap.number)
            || self.prioridades_mandam();
        let amarelas = self.curvas_com_amarela();
        let calls = calls.into_iter().filter(|c| !amarelas.contains(&c.corner));
        if self.pista_neutra() {
            self.coach.forget_tips();
        }
        for call in calls.filter(|_| !calar) {
            if self.em_ritmo && call.loss_ms < drivingai_engineer::fatigue::SMALL_TIP_MS {
                continue;
            }
            // Não repete no resumo uma curva já comentada durante a volta.
            let already = self
                .said
                .iter()
                .any(|s| s.lap == lap.number && s.corner == Some(call.corner));
            if !already {
                self.arbiter
                    .push(Message::from_call(call, now_ms), &self.prefs);
            }
        }
        self.conselheiros_volta(&lap, now_ms);
        if sem_referencia {
            self.measure_first_reference(&lap);
        }
        self.maybe_update_map(&lap);
        self.check_fatigue(now_ms);
        self.check_duel(&lap, now_ms);
        self.elogia(now_ms);
        self.check_target_beaten(&lap, now_ms);
    }

    /// Fecha já a volta que ainda esperava pelo tempo oficial (ver
    /// [`F1SessionTracker::close_pending`]).
    fn close_waiting_lap(&mut self) {
        if let Some(lap) = self.tracker.close_pending().cloned() {
            self.lap_closed(lap, self.clock_ms);
        }
    }

    /// O tempo oficial da última volta chegou já depois de ela fechar com uma estimativa. Se
    /// ainda está à espera, completa-se; se já saiu, sai outra vez, completa, e a de antes
    /// desfaz-se (nunca fica a dobrar).
    fn lap_completed(&mut self, n: u8, now_ms: u64) {
        let Some(lap) = self
            .tracker
            .laps()
            .laps()
            .last()
            .filter(|l| l.number == n)
            .cloned()
        else {
            return;
        };
        let setores_ms = setores_da_volta(&lap, self.setores);
        let g = self.generation;
        let desta = |c: &ClosedLap| c.generation == g && c.lap.number == n;
        if let Some(h) = self.held_lap.as_mut().filter(|h| desta(h)) {
            h.lap = lap.clone();
            h.setores_ms = setores_ms;
        } else if let Some(mut c) = self.sem_tempo.take().filter(desta) {
            c.lap = lap.clone();
            c.setores_ms = setores_ms;
            self.take_back(n);
            self.emit_closed(c);
        }
        // O resumo já dito continua a ser o destas voltas: não se repete.
        if let Some((_, Some((v, ms)))) = &mut self.summary_key
            && *v == n
        {
            *ms = lap.time_ms;
        }
        self.update_rhythm();
        let mesma_condicao = self
            .lap_condition
            .iter()
            .any(|&(v, c)| v == n && c == self.coach.condition());
        if mesma_condicao && !self.volta_a_parte(n) && self.coach.on_lap_completed(&lap) {
            // A referência mudou a meio da volta: nada sobre curvas já passadas.
            let agora = self.tracker.current_lap();
            let calls = self
                .said
                .iter()
                .filter(|s| Some(s.lap) == agora && s.corner.is_some())
                .count();
            let d = self.tracker.current_samples().last();
            self.coach.resume_at(d.map_or(0.0, |s| s.distance_m), calls);
        }
        self.check_duel(&lap, now_ms);
        self.elogia(now_ms);
        self.check_target_beaten(&lap, now_ms);
    }

    /// Tira das voltas entregues a volta `n` desta sessão: das que estão por ler ou, se já
    /// foram lidas, pedindo à app que a desfaça (fila e cloud). As medidas tardias dela não são
    /// da volta que a substitui.
    fn take_back(&mut self, n: u8) {
        let (g, antes) = (self.generation, self.closed_laps.len());
        self.closed_laps
            .retain(|c| c.generation != g || c.lap.number != n);
        // Ainda por ler: chega tirá-la daqui.
        if self.closed_laps.len() == antes {
            self.desfeitas.push((g, n));
        }
        for (geracao, voltas) in &mut self.curvas_tarde {
            if *geracao == g {
                voltas.retain(|(v, _)| *v != n);
            }
        }
        self.curvas_tarde.retain(|(_, voltas)| !voltas.is_empty());
    }

    /// Uma volta fechada, já definitiva: segue para quem a guarda (ver
    /// [`Self::take_closed_laps`]).
    fn emit_closed(&mut self, mut c: ClosedLap) {
        c.licenca = self.licenca.resumo();
        self.emitida = (c.game == Game::F1_25).then_some((c.lap.number, c.lap.time_ms));
        self.juntar_extras(&mut c);
        self.sem_tempo = c.lap.time_estimated.then(|| c.clone());
        if self.closed_laps.len() >= MAX_CLOSED_LAPS {
            self.closed_laps.pop_front();
        }
        self.closed_laps.push_back(c);
        self.measure_waiting(None, false);
    }

    /// Os extras da volta que sai agora. O gravador entrega cada volta uma vez só: se esta já tinha
    /// saído sem o tempo oficial (ver `sem_tempo`), leva os dessa saída, agora com o tempo.
    fn juntar_extras(&mut self, c: &mut ClosedLap) {
        let oficial = (c.lap.time_ms > 0 && !c.lap.time_estimated).then_some(c.lap.time_ms);
        match &mut c.extras {
            Some(x) => {
                if let Some(f) = &mut x.ficheiro {
                    f.tempo_ms = oficial;
                }
            }
            None => c.extras = self.extras.volta(c.lap.number, oficial),
        }
        self.extras.quadro(c.generation);
        if c.extras.is_some() {
            let mut antigas = self
                .closed_laps
                .iter_mut()
                .rev()
                .filter(|v| v.extras.is_some());
            if let Some(v) = antigas.nth(MAX_COM_EXTRAS - 1) {
                v.extras = None;
            }
        }
    }

    /// Fechou uma volta sem haver referência. Se passou a sê-lo, mede-se a ela própria (sem
    /// diferença: não há com que comparar); senão fica à espera de uma referência.
    fn measure_first_reference(&mut self, lap: &Lap) {
        if self.coach.reference().is_some() {
            let fixas = curvas_da_sessao(&self.coach, &mut self.session_corners);
            if let Some(h) = self.held_lap.as_mut() {
                h.corners = drivingai_engineer::lap_measures(lap, &fixas);
            }
        } else {
            self.sem_medidas.push((lap.number, self.coach.condition()));
        }
    }

    /// Mede as voltas que saíram sem medidas: contra a referência da condição delas, se já
    /// existe. Se essa é a última volta que saiu, só seguem quando um flashback já não a puder
    /// apagar (ver [`Self::confirm_waiting`]). No fim da sessão (`fim`), as que sobram medem-se
    /// sem diferença, com as curvas da sessão; sem nenhuma volta que conte, a mais rápida
    /// completa (mesmo anulada) serve só para saber onde são as curvas: nunca passa a melhor
    /// volta nem a referência do treinador.
    /// `anteriores`: as voltas da sessão que acabou, se o tracker já as esqueceu.
    fn measure_waiting(&mut self, anteriores: Option<&drivingai_core::SessionLaps>, fim: bool) {
        if fim {
            self.confirm_waiting();
        }
        if self.sem_medidas.is_empty() {
            return;
        }
        let laps = anteriores.unwrap_or(self.tracker.laps()).laps();
        let mut so_agora = Vec::new();
        if fim && self.session_corners.is_empty() {
            let curvas = laps
                .iter()
                .filter(|l| l.is_complete() && !l.pit)
                .min_by_key(|l| l.time_ms)
                .map(drivingai_engineer::detect_corners)
                .unwrap_or_default();
            if self.coach.has_numbers() {
                // Com os números do treinador, que os guarda: se a sessão continuar, são estes.
                self.session_corners = self.coach.number(&curvas);
            } else {
                // Sem tabela, a ordem das travagens desta volta serve só para estas medidas: ela
                // pode ter cortado uma curva, que ficava sem voz e sem medidas até ao fim.
                so_agora = curvas;
            }
        }
        let mut medidas = MedidasTardias::new();
        // A última volta que saiu ainda pode desaparecer com um flashback (só no F1 25).
        let incerta = self.emitida.map(|(n, _)| n).filter(|_| !fim);
        let por_confirmar = &mut self.por_confirmar;
        let (coach, fixas) = (&self.coach, &mut self.session_corners);
        self.sem_medidas.retain(|&(n, condition)| {
            let Some(lap) = laps.iter().rev().find(|l| l.number == n) else {
                return !fim;
            };
            let curvas = match coach.reference_for(condition) {
                Some((r, k)) => {
                    junta_curvas(fixas, k);
                    let curvas = drivingai_engineer::lap_metrics(lap, r, k);
                    if incerta == Some(r.number) {
                        por_confirmar.push((n, condition, curvas));
                        return false;
                    }
                    curvas
                }
                None if fim && fixas.is_empty() => drivingai_engineer::lap_measures(lap, &so_agora),
                None if fim => drivingai_engineer::lap_measures(lap, fixas),
                None => return true,
            };
            medidas.push((n, curvas));
            false
        });
        self.push_late(medidas);
    }

    /// Medidas tardias feitas contra uma referência que já não pode desaparecer: seguem.
    fn confirm_waiting(&mut self) {
        let medidas = std::mem::take(&mut self.por_confirmar)
            .into_iter()
            .map(|(n, _, curvas)| (n, curvas))
            .collect();
        self.push_late(medidas);
    }

    fn push_late(&mut self, mut medidas: MedidasTardias) {
        medidas.retain(|(_, curvas)| !curvas.is_empty());
        if medidas.is_empty() {
            return;
        }
        // Se a volta sair outra vez com o tempo oficial, leva já estas medidas.
        if let Some(c) = &mut self.sem_tempo
            && let Some((_, curvas)) = medidas.iter().find(|(n, _)| *n == c.lap.number)
        {
            c.corners.clone_from(curvas);
        }
        if self.curvas_tarde.len() >= 16 {
            self.curvas_tarde.remove(0);
        }
        self.curvas_tarde.push((self.generation, medidas));
    }

    /// A sessão acabou (ou o jogo está parado há tanto tempo que conta como acabada), ou a app
    /// vai fechar: mede as voltas que ficaram sem medidas. Não se usa numa pausa (ainda pode vir
    /// uma volta que conte). Se a sessão continuar, a numeração das curvas não muda; só numa pista
    /// sem tabela, e se ainda nenhuma volta contou, começa na primeira que contar.
    pub fn finish_corner_metrics(&mut self) {
        self.measure_waiting(None, true);
    }

    /// A língua da voz do resumo e do plano de corrida, e como dizer nela os conselhos de
    /// curva (escritos em PT-PT). Por defeito: PT-PT, conselhos tal como estão.
    pub fn set_language(&mut self, lingua: drivingai_engineer::Lingua, traduzir: Traduzir) {
        self.lingua = lingua;
        self.traduzir = traduzir;
    }

    /// As frases que a voz tem gravadas. Em pista só se dizem essas: as outras não gastam a vez
    /// nem contam como ditas. Por defeito (sem voz ligada), todas servem.
    pub fn set_recorded(&mut self, gravadas: Recorded) {
        self.coach.set_recorded(gravadas.clone());
        self.arbiter.set_recorded(gravadas.clone());
        self.conselheiros_gravadas(&gravadas);
        self.gravadas = gravadas;
    }

    /// Uma frase do motor (escrita em PT-PT) na língua da voz, para mostrar: o texto dos
    /// pedaços gravados nessa língua (ver `set_language`). `None`: não há texto nessa língua.
    pub fn na_lingua(&self, text: &str) -> Option<String> {
        (self.traduzir)(text)
    }

    /// Resumo por voz (PLANO §4.18). `ended`: o jogo disse que a sessão acabou ("Sessão
    /// terminada"); senão é um "Resumo até agora" (o jogo parou de enviar, pode ser pausa).
    /// Só se repete se, entretanto, se fecharem mais voltas. Fica na transcrição.
    pub fn session_summary(&mut self, ended: bool) -> Vec<String> {
        let laps = self.tracker.laps().laps();
        let key = (laps.len(), laps.last().map(|l| (l.number, l.time_ms)));
        if laps.is_empty() || Some(key) == self.summary_key {
            return Vec::new();
        }
        self.summary_key = Some(key);
        // Também as zonas que só a referência mais recente tem.
        junta_curvas(&mut self.session_corners, self.coach.corners());
        // As voltas meias a seco e meias à chuva não se comparam com nenhuma.
        let condicoes: Vec<_> = self
            .lap_condition
            .iter()
            .filter(|(n, _)| !self.mistas.iter().any(|(v, _)| v == n))
            .copied()
            .collect();
        // O carro com que cada volta acabou, face ao da melhor.
        let carro_da = |n: u8| self.carro_no_fim.iter().find(|(v, _)| *v == n).map(|c| c.1);
        let r = drivingai_engineer::session_summary(
            laps,
            &LapFacts {
                conditions: &condicoes,
                fair: &|l, melhor, c, a| {
                    if self.volta_a_parte(l.number) {
                        return None;
                    }
                    let carro = self.muda_desde(carro_da(l.number), melhor.number);
                    self.coach.fair_in_lap(l.number, c, carro, a)
                },
                official: self.coach.official(),
                fuel_left: self.combustivel_a_mais().filter(|_| ended),
                energy: self.factos_da_bateria().filter(|_| ended),
            },
            &self.session_corners,
            ended,
            matches!(self.session_kind, SessionKind::Race),
            self.lingua,
            &*self.traduzir,
        );
        if !r.is_empty() {
            if self.said.len() >= MAX_SAID {
                self.said.drain(..MAX_SAID / 10);
            }
            self.said.push(Said {
                key: String::new(),
                lap: self.tracker.current_lap().unwrap_or(0),
                distance_m: 0.0,
                corner: None,
                text: r.join(" "),
                conversa: true,
                topic: None,
                passou: false,
                obrigatoria: false,
                later_m: None,
            });
        }
        r
    }

    /// Voltas que contam para o ritmo e os elogios: completas, com tempo oficial, sem Safety Car
    /// e na condição de agora (seco, chuva…).
    fn laps_que_contam(&self) -> Vec<&drivingai_core::Lap> {
        let agora = self.coach.condition();
        self.tracker
            .laps()
            .laps()
            .iter()
            .filter(|l| l.usable() && !l.time_estimated && !self.volta_a_parte(l.number))
            .filter(|l| {
                self.lap_condition
                    .iter()
                    .rev()
                    .find(|(n, _)| *n == l.number)
                    .is_none_or(|(_, c)| *c == agora)
            })
            .collect()
    }

    /// Em ritmo? (Atualiza-se a cada volta fechada.)
    fn update_rhythm(&mut self) {
        // As últimas voltas fechadas têm de contar todas: um pião (volta inválida) pelo meio
        // não é ritmo, mesmo que as válidas à volta sejam regulares.
        let n = drivingai_engineer::fatigue::RHYTHM_LAPS;
        let todas = self.tracker.laps().laps();
        let seguidas = todas.len() >= n
            && todas[todas.len() - n..]
                .iter()
                .all(|l| l.usable() && !l.time_estimated && !self.volta_a_parte(l.number));
        self.em_ritmo = seguidas && drivingai_engineer::in_rhythm(&self.laps_que_contam());
    }

    /// O piloto está em ritmo (conselhos pequenos não se dizem).
    pub fn in_rhythm(&self) -> bool {
        self.em_ritmo
    }

    /// Cansaço e concentração (PLANO §4.19): se as últimas voltas ficaram bem mais
    /// irregulares, uma sugestão de pausa, com calma (prioridade baixa; como tudo o que não
    /// é crítico, o árbitro só a diz fora das curvas, a menos que o piloto o tenha pedido).
    /// Nunca em corrida nem em ataque/defesa (o §4.19 diz "nunca a meio de um duelo"; ainda
    /// não há deteção de duelo). No máximo uma a cada
    /// [`drivingai_engineer::fatigue::COOLDOWN_LAPS`] voltas.
    fn check_fatigue(&mut self, now_ms: u64) {
        if matches!(self.session_kind, SessionKind::Race)
            || matches!(
                self.prefs.mode,
                DrivingMode::Race | DrivingMode::Attack | DrivingMode::Defend
            )
        {
            return;
        }
        let agora = self.coach.condition();
        let contam: Vec<&drivingai_core::Lap> = self
            .tracker
            .laps()
            .laps()
            .iter()
            .filter(|l| l.usable() && !l.time_estimated)
            .collect();
        // A pausa entre sugestões conta todas as voltas (também noutra condição).
        if self
            .fatigue_at
            .is_some_and(|n| contam.len() < n + drivingai_engineer::fatigue::COOLDOWN_LAPS)
        {
            return;
        }
        let laps: Vec<&drivingai_core::Lap> = contam
            .iter()
            .copied()
            .filter(|l| {
                self.lap_condition
                    .iter()
                    .rev()
                    .find(|(n, _)| *n == l.number)
                    .is_none_or(|(_, c)| *c == agora)
            })
            .collect();
        // Os tempos a variar mais (com número) primeiro; depois as saídas de pista; por fim a
        // irregularidade sem número (microssetores, travagens). Decisão (3.11): a pausa de
        // COOLDOWN_LAPS conta só voltas que contam (válidas); a sair da pista, o silêncio pode
        // durar mais de 10 voltas no total — mais vale calar do que repetir.
        // Só as voltas na condição de agora (como o resto do cansaço): começar a chover e
        // escorregar não é cansaço.
        let saidas: Vec<bool> = self
            .saidas
            .iter()
            .filter(|&&(_, _, c)| c == agora)
            .map(|&(_, s, _)| s)
            .collect();
        let text = drivingai_engineer::fatigue::lap_time_call(&laps)
            .or_else(|| drivingai_engineer::off_track_call(&saidas).map(str::to_string))
            .or_else(|| drivingai_engineer::fatigue_call(&laps));
        if let Some(text) = text {
            self.fatigue_at = Some(contam.len());
            self.arbiter.push(
                Message::new(
                    "fatigue",
                    Topic::Fatigue,
                    Priority::Low,
                    text,
                    now_ms,
                    90_000,
                ),
                &self.prefs,
            );
        }
    }

    /// A volta do colega para o duelo em pista (a app vai buscá-la à cloud no início da
    /// sessão). Só vale para esta sessão e condição; `None` desliga o duelo.
    pub fn set_duel_reference(
        &mut self,
        generation: u32,
        condition: Condition,
        lap: Option<drivingai_core::Lap>,
    ) {
        if generation != self.generation {
            return;
        }
        self.duel_ref = lap.map(|l| (generation, condition, l));
    }

    /// A volta-alvo adaptável desta sessão e condição (a app vai buscá-la à cloud). `None`:
    /// ainda não há voltas nesta pista, carro e condição. Outra condição volta a dizê-la.
    pub fn set_target(&mut self, generation: u32, condition: Condition, alvo_ms: Option<u32>) {
        if generation != self.generation {
            return;
        }
        self.alvo = alvo_ms.map(|a| (generation, condition, a));
    }

    /// A volta-alvo para a sessão e a condição de agora (a janela mostra-a como "Alvo").
    pub fn target_ms(&self) -> Option<u32> {
        self.alvo
            .filter(|(g, c, _)| *g == self.generation && *c == self.coach.condition())
            .map(|(_, _, a)| a)
    }

    /// Ao sair das boxes (ou, se o alvo chegou com o carro já em pista, na passagem pela
    /// meta seguinte): "Volta-alvo para hoje: 1:23,456." (pedaços gravados), uma vez por
    /// sessão e condição, nunca em corrida.
    fn say_target(&mut self, now_ms: u64) {
        let cond = self.coach.condition();
        if self.alvo_dito.contains(&cond) || matches!(self.session_kind, SessionKind::Race) {
            return;
        }
        let Some(text) = self
            .target_ms()
            .and_then(drivingai_engineer::target::target_call)
        else {
            return;
        };
        self.alvo_dito.push(cond);
        self.arbiter.push(
            Message::new(
                "alvo",
                Topic::Gaps,
                Priority::Low,
                text,
                now_ms,
                TARGET_TTL_MS,
            )
            .by(drivingai_engineer::Specialist::Performance),
            &self.prefs,
        );
    }

    /// "Bateste a volta-alvo." na primeira volta que conta mais rápida do que o alvo (uma vez
    /// por sessão e condição, nunca em corrida). Se o alvo ainda não foi dito (chegou com o
    /// carro já em pista), diz-se agora, na passagem pela meta.
    fn check_target_beaten(&mut self, lap: &drivingai_core::Lap, now_ms: u64) {
        let cond = self.coach.condition();
        if matches!(self.session_kind, SessionKind::Race) || self.alvo_batido.contains(&cond) {
            return;
        }
        let Some(alvo) = self.target_ms() else {
            return;
        };
        if !lap.usable() || lap.time_estimated || lap.time_ms == 0 || lap.time_ms >= alvo {
            self.say_target(now_ms);
            return;
        }
        // Bateu-o: já não se diz o alvo; avisa-se.
        self.alvo_dito.push(cond);
        self.alvo_batido.push(cond);
        self.arbiter.push(
            Message::new(
                especialistas::ELOGIO,
                Topic::Gaps,
                Priority::Normal,
                drivingai_engineer::target::BEATEN.to_string(),
                now_ms,
                TARGET_TTL_MS,
            )
            .by(drivingai_engineer::Specialist::Performance),
            &self.prefs,
        );
    }

    /// Há volta do colega para esta sessão e condição.
    pub fn has_duel_reference(&self, generation: u32, condition: Condition) -> bool {
        self.duel_ref
            .as_ref()
            .is_some_and(|(g, c, _)| *g == generation && *c == condition)
    }

    /// Duelo em pista (passo 3.12, PLANO §4.20): no fim de uma volta que conta, a curva onde
    /// o colega ganha mais ("Curva 6: o teu colega ganha-te 0,2 segundos."), só com pedaços
    /// gravados. Prioridade baixa (o árbitro diz fora das curvas), tema "diferenças", nunca
    /// em corrida nem com o piloto em ritmo, só na condição da volta do colega e no máximo
    /// uma vez a cada [`DUEL_EVERY_LAPS`] voltas.
    fn check_duel(&mut self, lap: &drivingai_core::Lap, now_ms: u64) {
        if matches!(self.session_kind, SessionKind::Race) || self.em_ritmo {
            return;
        }
        let Some((g, cond, mate)) = &self.duel_ref else {
            return;
        };
        if *g != self.generation || *cond != self.coach.condition() {
            return;
        }
        if !lap.usable() || lap.time_estimated {
            return;
        }
        if self
            .duel_said_at
            .is_some_and(|n| lap.number < n.saturating_add(DUEL_EVERY_LAPS))
        {
            return;
        }
        // Só as curvas que já têm número na sessão (o mesmo dos conselhos): um dado agora podia
        // não ser o que elas vão ter.
        let corners = self
            .coach
            .numbered(&drivingai_engineer::detect_corners(lap));
        if let Some(text) = drivingai_engineer::duel_call(lap, mate, &corners) {
            self.duel_said_at = Some(lap.number);
            self.arbiter.push(
                Message::new(
                    "duelo",
                    Topic::Gaps,
                    Priority::Low,
                    text,
                    now_ms,
                    DUEL_TTL_MS,
                )
                // O treinador (performance): conselho de ritmo, com o colega como referência.
                .by(drivingai_engineer::Specialist::Performance),
                &self.prefs,
            );
        }
    }

    /// Plano de corrida em pista (passo 3.13): janela de paragem, Safety Car e chuva, só
    /// em corrida e depois da partida (semáforos apagados; ou com a app aberta a meio da
    /// corrida, da volta 2 em diante). Nunca na volta de formação.
    fn follow_race_plan(&mut self, s: &drivingai_telemetry_f1::PacketSession, now_ms: u64) {
        self.a_assistir = s.is_spectating;
        if SessionKind::from_f1(s.session_type) != SessionKind::Race {
            return;
        }
        self.corrida.total_laps = s.total_laps;
        self.corrida.pit_window = (s.pit_stop_window_ideal_lap, s.pit_stop_window_latest_lap);
        self.corrida.safety_car = s.safety_car_status;
        self.corrida.weather = s.weather;
        if !(self.arrancou || self.corrida.lap >= 2) {
            return;
        }
        let corrida = self.corrida_com_trocas();
        for text in self.seguir_plano.update(&corrida) {
            // Uma chave por frase (o árbitro troca mensagens com a mesma chave).
            use drivingai_engineer::race_follow as rf;
            // A F2 e os clássicos não têm intermédios.
            if text == rf::RAIN_INTERS && !self.f1_tyres() {
                continue;
            }
            let c = &self.conselheiros;
            let calada = match text {
                // Já se lhe lembrou a paragem nesta volta, e era dizer o mesmo; ou ele disse que fica em pista,
                // ou que para mais à frente.
                rf::WINDOW_LAST => {
                    self.ouviu_nesta_volta(pedidos::BOX) || c.pedidos.recusa_a_ultima(&corrida)
                }
                // Já disse em que volta quer parar, ou vai ouvir "Box nesta volta.": não precisa de saber que
                // pode.
                rf::WINDOW_OPEN => {
                    let ordem = c.boxes.em_vez_da_janela(self, &c.pedidos);
                    if ordem {
                        let (volta, m) = (corrida.lap, self.distancia_volta);
                        self.conselheiros.boxes.cala_a_janela(volta, m);
                    } else if c.boxes.janela_calada() && c.pedidos.fica_em(&corrida) {
                        // Ia ouvir a ordem, e disse que fica em pista: é como se já lho tivessem dito.
                        continue;
                    }
                    ordem || self.conselheiros.pedidos.pediu_paragem()
                }
                _ => false,
            };
            // Se mudar de ideias, diz-se. Com a corrida parada já se mandou toda a gente às boxes, e quem
            // abandonou já não para.
            let janela = [rf::WINDOW_OPEN, rf::WINDOW_LAST].contains(&text);
            if calada || janela && (self.corrida_parada() || self.fora_da_corrida()) {
                self.seguir_plano.unheard(text);
                continue;
            }
            let (id, priority) = match text {
                rf::WINDOW_LAST => (PLANO_ULTIMA, Priority::High),
                rf::SC_PIT => (PLANO_SC, Priority::High),
                rf::RAIN_INTERS => (PLANO_CHUVA, Priority::High),
                _ => (PLANO_JANELA, Priority::Normal),
            };
            let mut msg = Message::new(id, Topic::Tyres, priority, text, now_ms, PLAN_TTL_MS)
                .by(Specialist::Strategist);
            if id == PLANO_JANELA {
                msg = msg.off_budget();
            }
            self.arbiter.push(msg, &self.prefs);
        }
    }

    /// O resumo do fim da sessão, quando o jogo disse que a sessão acabou (a app diz-o).
    pub fn take_end_summary(&mut self) -> Vec<String> {
        std::mem::take(&mut self.end_summary)
    }

    /// A volta à espera sai já (fim da sessão ou da app); no F1 25, mesmo que ainda esperasse
    /// pelo tempo oficial. Também deixa pronto o resumo da licença da sessão até agora.
    pub fn flush_closed_laps(&mut self) {
        self.close_waiting_lap();
        if let Some(h) = self.held_lap.take() {
            self.emit_closed(h);
        }
        // O que a equipa virtual fez nesta sessão (todos os jogos), se alguém observou algo.
        let equipa = self.arbiter.team_summary();
        if !equipa.is_empty() {
            match self.equipa_fim.last_mut() {
                Some((g, antigo)) if *g == self.generation => *antigo = equipa,
                _ => {
                    if self.equipa_fim.len() >= 16 {
                        self.equipa_fim.remove(0);
                    }
                    self.equipa_fim.push((self.generation, equipa));
                }
            }
        }
        self.extras.quadro(self.generation);
        // Os três jogos contam a licença: o iRacing e o ACC traduzem os incidentes, as
        // penalizações e as voltas apagadas para os eventos do F1 (ver os tradutores).
        let r = self.licenca.resumo();
        match self.licenca_fim.last_mut() {
            Some((g, antigo)) if *g == self.generation => *antigo = r,
            _ => {
                if self.licenca_fim.len() >= 16 {
                    self.licenca_fim.remove(0);
                }
                self.licenca_fim.push((self.generation, r));
            }
        }
    }

    /// Resumos finais da licença por ler (geração, contagens), da sessão mais antiga para a
    /// mais nova. Ler depois de [`Self::take_closed_laps`]: as voltas da sessão vão primeiro.
    pub fn take_licence_summaries(&mut self) -> Vec<(u32, ResumoLicenca)> {
        std::mem::take(&mut self.licenca_fim)
    }

    /// Resumos da equipa virtual por ler (geração, especialistas), como
    /// [`Self::take_licence_summaries`].
    pub fn take_team_summaries(&mut self) -> Vec<(u32, Vec<drivingai_engineer::TeamSummary>)> {
        std::mem::take(&mut self.equipa_fim)
    }

    /// Liga ou desliga os dados dos **outros** carros nos extras: o traçado dos rivais no ficheiro
    /// da volta e o quadro dos concorrentes ([`Self::take_rivals`]). Desligado por omissão. O
    /// motor, a caixa, os pneus e os travões do piloto seguem sempre.
    ///
    /// Desligar tira-os também das voltas que ainda não saíram daqui.
    pub fn set_rivals(&mut self, ligado: bool) {
        self.extras.com_concorrentes(ligado);
        if !ligado {
            let a_espera = self.closed_laps.iter_mut().chain(&mut self.sem_tempo);
            for x in a_espera.filter_map(|c| c.extras.as_deref_mut()) {
                x.sem_rivais();
            }
        }
    }

    /// Quadros dos concorrentes por ler (geração, quadro), como [`Self::take_team_summaries`].
    pub fn take_rivals(&mut self) -> Vec<(u32, Box<Quadro>)> {
        self.extras.tirar_quadros()
    }

    /// Porque é que os extras pararam nesta sessão, uma vez (para o registo da app).
    pub fn take_extras_error(&mut self) -> Option<&'static str> {
        self.extras.tirar_erro()
    }

    /// Memória reservada para os extras (bytes).
    pub fn extras_bytes(&self) -> usize {
        self.extras.bytes()
    }

    /// Medidas por curva, por ler, de voltas que já saíram (geração, voltas). Ler depois de
    /// [`Self::take_closed_laps`]: as voltas vão primeiro.
    pub fn take_late_corners(&mut self) -> Vec<(u32, MedidasTardias)> {
        std::mem::take(&mut self.curvas_tarde)
    }

    /// Voltas que já tinham saído em [`Self::take_closed_laps`] e que um flashback apagou
    /// (geração, número): a app tira-as da fila e da cloud. Ler antes das voltas fechadas (a
    /// mesma volta pode fechar outra vez).
    pub fn take_undone_laps(&mut self) -> Vec<(u32, u8)> {
        std::mem::take(&mut self.desfeitas)
    }

    /// A sessão em curso (a mesma de [`ClosedLap::generation`]).
    pub fn generation(&self) -> u32 {
        self.generation
    }

    /// Em que ponto está a sessão em curso.
    pub fn session_phase(&self) -> SessionPhase {
        if self.acabou || (self.is_race() && self.licenca.resumo().terminou) {
            SessionPhase::Over
        } else if self.is_race() {
            SessionPhase::RaceUnfinished
        } else {
            SessionPhase::Open
        }
    }

    /// Sessão nova (outra pista, reinício): esquece tudo o que era da anterior —
    /// referência, curvas, mapa, rádio e transcrição.
    fn new_session(&mut self) {
        // A última volta da sessão anterior já não volta atrás.
        self.flush_closed_laps();
        // As voltas dela já saíram do tracker: as que ficaram sem medidas medem-se agora.
        if let Some(anteriores) = self.tracker.take_previous_laps() {
            self.measure_waiting(Some(&anteriores), true);
        }
        self.sem_medidas.clear();
        self.por_confirmar.clear();
        self.emitida = None;
        self.sem_tempo = None;
        self.acabou = false;
        self.terminou = false;
        self.a_assistir = false;
        // O desgaste aprendido fica; a volta seguinte não se compara com a da outra sessão.
        self.desgaste.break_stint();
        self.inicio_volta = None;
        self.na_meta = None;
        self.setores = None;
        self.avisos.clear();
        self.voltas_s = 0.0;
        self.a_voltar_atras = false;
        self.luzes_s = None;
        self.vermelha = None;
        self.neutras.clear();
        self.mistas.clear();
        self.tempo_lido = false;
        self.volta_de_saida = None;
        self.pista_por_dizer = false;
        self.licenca = ContagemLicenca::new();
        self.extras.nova_sessao();
        self.plano_feito = false;
        self.plano_espera_desde = None;
        self.arrancou = false;
        self.plano_info = None;
        self.velocidade_lida = false;
        self.volta_jogo = None;
        self.plano_a_falar = false;
        self.briefing.clear();
        self.repetir_conversa = None;
        self.session_corners.clear();
        self.curvas_decididas = false;
        self.summary_key = None;
        self.fatigue_at = None;
        self.saidas.clear();
        self.avisos_limites = None;
        self.avisos_no_fecho = None;
        self.duel_ref = None;
        self.duel_said_at = None;
        self.alvo = None;
        self.alvo_dito.clear();
        self.alvo_batido.clear();
        self.end_summary.clear();
        self.generation = self.tracker.session_generation();
        let condition = self.coach.condition();
        self.conditions = Condicoes::new();
        self.spotter.reset();
        self.steward.reset();
        self.tyres.reset();
        self.car_health.reset();
        self.spot_laps.clear();
        self.corrida_formacao = false;
        self.coach = LiveCoach::new();
        self.coach.set_recorded(self.gravadas.clone());
        self.coach.set_condition(condition);
        self.arbiter.clear();
        self.arbiter.clear_team();
        self.radio.clear();
        self.speaking_until_ms = 0;
        self.speaking_topic = None;
        self.said.clear();
        self.lap_condition.clear();
        self.carro_no_inicio.clear();
        self.carro_no_fim.clear();
        self.logo_atras = false;
        self.colado_atras = None;
        self.corrida = drivingai_engineer::RaceNow::default();
        self.seguir_plano = drivingai_engineer::RaceFollow::new();
        self.setup = None;
        self.proxima_asa = None;
        self.car_status = None;
        self.car_damage = None;
        self.painel.limpar();
        self.especialistas = Default::default();
        self.conselheiros_sessao_nova();
        self.momentos = Default::default();
        self.em_ritmo = false;
        self.path.clear();
        // A pista e o estado do carro voltam a ler-se da sessão nova.
        self.track_id = None;
        self.track_temp_c = None;
        self.garagem = (None, 0, 0);
        self.path_lap = None;
        self.prev_path = None;
        self.pos = None;
        self.map_lap = None;
        self.ptt.reset();
        (self.calar, self.calada) = (false, false);
        self.talk_events.clear();
        self.hub.publish_map(&TrackMap::default());
        self.map_version = self.map_version.wrapping_add(1);
    }

    /// Flashback para dentro da última volta que já tinha saído (o jogo esteve parado no
    /// ecrã do flashback mais do que a app espera, ou o carro já ia longe): fica por desfazer.
    /// Só com um recuo a sério (segunda metade da volta, com o relógio a condizer): recomeçar
    /// uma volta ou a sessão nunca apaga nada do que já foi guardado.
    fn undo_emitted(&mut self, fb: &drivingai_session::Flashback) {
        let Some((n, time_ms)) = self.emitida else {
            return;
        };
        let meia = self.tracker.track_length_m().unwrap_or(f32::INFINITY) / 2.0;
        if fb.lap != n || fb.distance_m < meia || fb.lap_time_ms < time_ms / 2 {
            return;
        }
        self.emitida = None;
        self.extras.desfeita(n);
        self.sem_tempo = None;
        self.take_back(n);
        // As medidas tardias de outras voltas feitas contra ela fazem-se outra vez, quando houver
        // outra referência.
        self.sem_medidas
            .extend(self.por_confirmar.drain(..).map(|(v, c, _)| (v, c)));
    }

    /// Houve bandeira vermelha e a corrida ainda não recomeçou. Recomeça quando as luzes se
    /// apagam outra vez; ⚠️ por confirmar que o jogo o diz também nessa partida, e por isso, duas
    /// voltas depois, já se conta que sim.
    fn corrida_parada(&self) -> bool {
        self.vermelha.is_some_and(|(desde, volta)| {
            let partiu = self
                .luzes_s
                .is_some_and(|l| (desde..=self.sessao_s).contains(&l));
            !partiu && self.corrida.lap < volta.saturating_add(2)
        })
    }

    /// As ultrapassagens e a chegada à meta, para os clips (ver [`momentos`]).
    fn ler_momentos(&mut self, packet: &Packet, now_ms: u64) {
        match packet {
            Packet::Event(e) if matches!(e.event, Event::RedFlag) => {
                self.vermelha = Some((self.sessao_s, self.corrida.lap));
            }
            Packet::CarTelemetry(t) => self.momentos.velocidades(&t.cars),
            Packet::LapData(l) => {
                // Um flashback para antes da bandeira desfá-la.
                let agora_s = l.header.session_time;
                self.vermelha = self.vermelha.filter(|v| v.0 <= agora_s + RECUO_S);
                let prova = momentos::Prova {
                    corrida: self.is_race(),
                    ve_os_outros: self.source.game.sees_overtakes(),
                    neutra: self.corrida.safety_car != 0,
                    parada: self.corrida_parada(),
                    pista_m: self.tracker.track_length_m().unwrap_or(0.0),
                };
                let mut novos = Vec::new();
                self.momentos.ler(l, prova, now_ms, &mut novos);
                for (tipo, quando_ms) in novos {
                    if self.momentos_prontos.len() < MAX_MOMENTOS {
                        self.momentos_prontos.push(MomentoCorrida {
                            generation: self.generation,
                            tipo,
                            quando_ms,
                        });
                    }
                }
            }
            _ => {}
        }
    }

    /// O diretor desportivo: os contadores do pacote das voltas e o evento `PENA` do F1 25. No
    /// iRacing e no ACC o evento é traduzido para a licença e não diz ao certo que penalização
    /// é (a bandeira preta do iRacing tanto pode ser uma passagem como uma paragem): fica de fora.
    fn diretor(&mut self, packet: &Packet, now_ms: u64) {
        let quando = |h: &Header| Quando {
            sessao_s: h.session_time,
            pc_ms: now_ms,
        };
        // Sem o id da sessão os campos podem vir a 0 (bug do F1 25): os contadores iam a zero e
        // voltavam, e dizia-se tudo outra vez.
        let sem_sessao = |h: &Header| h.session_uid == 0;
        let calls: Vec<StewardCall> = match packet {
            Packet::LapData(l) if sem_sessao(&l.header) => return,
            Packet::Event(e) if sem_sessao(&e.header) => return,
            Packet::LapData(l) => {
                let Some(i) = l.header.player_index() else {
                    return;
                };
                let eu = &l.cars[i];
                let agora = Counters {
                    track_limits: eu.corner_cutting_warnings,
                    penalties_s: eu.penalties_s,
                    drive_throughs: eu.unserved_drive_through,
                    stop_gos: eu.unserved_stop_go,
                };
                self.steward.on_lap_data(agora, quando(&l.header))
            }
            Packet::Event(e) if self.source.game == Game::F1_25 => match e.event {
                Event::Penalty {
                    penalty_type,
                    vehicle_idx,
                    time,
                    ..
                } if e.header.player_index() == Some(usize::from(vehicle_idx)) => {
                    let c = self
                        .steward
                        .on_penalty(penalty_type, time, quando(&e.header));
                    c.into_iter().collect()
                }
                _ => return,
            },
            _ => return,
        };
        for c in calls {
            // O que não está gravado fica no painel da equipa, sem se dizer (o árbitro trata).
            let msg = Message::new(
                c.key,
                Topic::TrackLimits,
                Priority::High,
                c.text,
                now_ms,
                STEWARD_TTL_MS,
            )
            .by(Specialist::Steward);
            self.arbiter.push(msg, &self.prefs);
        }
    }

    /// Flashback para (`lap`, `distance_m`): tudo o que aconteceu depois deixa de existir.
    fn undo_until(&mut self, lap: u8, distance_m: f32, sessao_s: f32, now_ms: u64) {
        let after = |l: u8, d: f32| lap_before(lap, l) || (l == lap && d > distance_m);
        // As voltas que o flashback apagou já não contam como saídas de pista.
        self.saidas.retain(|&(n, _, _)| lap_before(n, lap));
        // Uma sugestão de pausa feita numa volta que o flashback apagou nunca chegou a ser
        // dita: não bloqueia a próxima (as voltas do tracker já foram cortadas).
        let contam = self
            .tracker
            .laps()
            .laps()
            .iter()
            .filter(|l| l.usable() && !l.time_estimated)
            .count();
        // Só se o flashback apagou voltas que contavam desde a sugestão (contam desceu abaixo
        // do que era quando se disse). Com `<`, um flashback que não apagava nada também
        // apagava a pausa, e a sugestão repetia-se na volta seguinte (revisão do 3.11).
        self.fatigue_at = self.fatigue_at.filter(|&n| n <= contam);
        // Flashback para trás da meta da volta à espera: essa volta não aconteceu.
        if self
            .held_lap
            .as_ref()
            .is_some_and(|h| !lap_before(h.lap.number, lap))
        {
            self.held_lap = None;
        }
        self.path.retain(|p| p.0 <= distance_m);
        let before = self.said.len();
        self.said.retain(|s| !after(s.lap, s.distance_m));
        if self.said.len() != before {
            self.radio.clear();
        }
        self.neutras.retain(|&(n, d)| !after(n, d));
        let mudancas = self.mistas.len();
        self.mistas.retain(|&(n, d)| !after(n, d));
        if self.mistas.len() < mudancas {
            self.coach.track_settled();
        }
        // O tempo volta a ser o desse momento: lê-lo não é a pista a mudar.
        self.tempo_lido = false;
        // Nada do que estava para ser dito se diz, a não ser a resposta a um pedido do piloto (que se
        // refaz com o que há nesse momento) e uma penalização ou uma bandeira de
        // antes desse momento, que continuam a contar e o jogo não volta a dar. O diretor não se
        // zera: ele sabe o que valia nesse momento, e zerá-lo engolia a penalização do pacote
        // seguinte.
        let (diretor, avisos) = (&self.steward, &self.avisos);
        let de_antes = |m: &Message, ate_s: f32| {
            let dado = avisos.iter().find(|(k, _)| m.key == *k);
            dado.map(|&(_, s)| s <= ate_s)
        };
        let uma_vez = [RED_KEY, CHEQUERED_KEY, COMING_IN_KEY];
        let por_ouvir = self.arbiter.clear_except(
            |m| {
                m.from == Specialist::Steward && diretor.ainda_vale(m.created_ms, &m.text, sessao_s)
                    || pedidos::e_resposta(&m.key)
                    || uma_vez.contains(&m.key.as_str()) && de_antes(m, sessao_s) == Some(true)
            },
            |m| de_antes(m, sessao_s + ATRASO_SESSAO_S) != Some(false),
        );
        self.pista_por_dizer = false;
        // O resto volta a medir-se. O que se avisa uma só vez e ficou por ouvir tem de poder
        // avisar-se outra vez, se ainda for verdade.
        for m in por_ouvir {
            match m.key.as_str() {
                BANDEIRA => self.conditions.bandeira_por_ouvir(),
                CHUVA => self.conditions.chuva_por_ouvir(),
                k if self.em_corrida() || da_bateria(k) => self.conselheiros_por_ouvir(&m),
                _ => {
                    if let Some(c) = HealthCall::from_text(&m.text) {
                        self.car_health.unheard(c);
                    }
                }
            }
        }
        // O combustível e os pneus voltaram atrás: o consumo desta volta já não se mede.
        self.inicio_volta = None;
        self.spotter.on_flashback();
        self.momentos.voltou(sessao_s);
        // De volta à partida: um carro da grelha pode ainda não ter tido tempo de arrancar. Se for
        // para antes das luzes, conta quando o relógio voltar a passar por elas (`ler_relogio`).
        if let Some(luzes) = self.luzes_s.filter(|&l| l <= sessao_s) {
            let ha_ms = ((sessao_s - luzes) * 1_000.0) as u64;
            if ha_ms < GRID_ROLL_MS {
                self.spotter.lights_out(now_ms.saturating_sub(ha_ms));
            }
        }
        self.tyres.on_flashback();
        self.car_health.on_flashback(lap);
        self.especialistas.on_flashback(lap);
        if self.arbiter.current_priority().is_none() {
            self.speaking_until_ms = 0;
            self.speaking_topic = None;
        }
        // Se a referência (de agora ou de outra condição) era uma volta apagada, passa para a
        // melhor que sobra nessa condição; sem nenhuma, fica sem referência até haver outra.
        self.lap_condition.retain(|&(n, _)| lap_before(n, lap));
        self.carro_no_fim.retain(|&(n, _)| lap_before(n, lap));
        self.carro_no_inicio.retain(|&(n, _)| !lap_before(lap, n));
        self.sem_medidas.retain(|&(n, _)| lap_before(n, lap));
        for condition in self.coach.forget_laps_from(lap) {
            let best = self
                .tracker
                .laps()
                .laps()
                .iter()
                .filter(|l| {
                    l.usable()
                        && !self.volta_a_parte(l.number)
                        && self
                            .lap_condition
                            .iter()
                            .any(|&(n, c)| n == l.number && c == condition)
                })
                .min_by_key(|l| (l.time_estimated, l.time_ms))
                .cloned();
            if let Some(best) = best {
                self.coach.set_reference_for(condition, best);
            }
        }
        // Retoma o treinador no ponto do flashback: nada sobre curvas já passadas.
        let calls = self
            .said
            .iter()
            .filter(|s| s.lap == lap && s.corner.is_some())
            .count();
        self.coach.resume_at(distance_m, calls);
        // As voltas apagadas pelo flashback já não contam para o ritmo.
        self.update_rhythm();
        self.conselheiros_flashback(lap, distance_m);
    }

    /// Junta o ponto atual à trajetória da volta.
    fn track_path(&mut self, lap: u8, d: f32) {
        if self.path_lap != Some(lap) {
            let back = self.prev_path.as_ref().is_some_and(|(n, _)| *n == lap);
            if back {
                // Flashback para a volta anterior: retoma a trajetória dela.
                self.path = self.prev_path.take().map(|(_, p)| p).unwrap_or_default();
            } else {
                if let Some(prev) = self.path_lap
                    && lap == prev.wrapping_add(1)
                {
                    self.prev_path = Some((prev, std::mem::take(&mut self.path)));
                }
                self.path.clear();
            }
            self.path_lap = Some(lap);
        }
        let (Some((x, z)), true) = (self.pos, d.is_finite() && d >= 0.0) else {
            return;
        };
        // O primeiro ponto ainda era o do fim da volta anterior (o tracker também o deita fora).
        if let [only] = self.path[..]
            && self
                .tracker
                .track_length_m()
                .is_some_and(|len| only.0 - d > len / 2.0)
        {
            self.path.clear();
        }
        if self.path.len() < MAX_PATH && self.path.last().is_none_or(|p| d >= p.0 + PATH_STEP_M) {
            self.path.push((d, x, z));
        }
    }

    /// Desenha o mapa a partir da volta de referência (a melhor): a primeira volta
    /// completa e, depois, sempre que a referência muda.
    fn maybe_update_map(&mut self, lap: &Lap) {
        let Some(reference) = self.coach.reference() else {
            return;
        };
        if reference.number != lap.number || self.map_lap == Some((lap.number, lap.time_ms)) {
            return;
        }
        let Some((n, path)) = self.prev_path.take() else {
            return;
        };
        let len = lap.track_length_m;
        let covered = n == lap.number
            && path.first().is_some_and(|p| p.0 < 80.0)
            && path.last().is_some_and(|p| p.0 > len - 80.0);
        if !covered {
            return;
        }
        let mut points = Vec::new();
        let mut next = f32::MIN;
        for &(d, x, z) in &path {
            if d >= next {
                points.push((x, z));
                next = d + 10.0;
            }
        }
        // As curvas desta referência, com os números das medidas e da voz. Cada uma fica onde foi
        // vista pela primeira vez: numa chicane o ponto mais lento salta de um lado para o outro,
        // e o número dela ia parar em cima do da curva ao lado.
        let fixas = curvas_da_sessao(&self.coach, &mut self.session_corners);
        let mut onde: Vec<(u8, f32)> = self
            .session_corners
            .iter()
            .filter(|s| fixas.iter().any(|c| c.number == s.number))
            .map(|s| (s.number, s.apex_m))
            .collect();
        // Com numeração oficial vão todas as curvas da pista (também as quase a fundo, sem
        // travagem): as medidas no ponto mais lento, as outras no sítio da tabela.
        for o in self.coach.official() {
            if !onde.iter().any(|(n, _)| *n == o.number) {
                onde.push((o.number, o.at_m));
            }
        }
        onde.sort_by_key(|(n, _)| *n);
        let corners: Vec<(u8, f32, f32)> = onde
            .iter()
            .filter_map(|&(n, m)| {
                path.iter()
                    .min_by(|a, b| (a.0 - m).abs().total_cmp(&(b.0 - m).abs()))
                    .map(|p| (n, p.1, p.2))
            })
            .collect();
        // Traçado real (OpenStreetMap) alinhado com este contorno do jogo, por mínimos
        // quadrados (sem offsets à mão); só no F1 25, onde o id da pista é o do ficheiro.
        let real = match (self.source.game, self.track_id) {
            (Game::F1_25, Some(t)) => {
                drivingai_live::osm::real_no_jogo("f1-25", i64::from(t), &points)
                    .unwrap_or_default()
            }
            _ => Vec::new(),
        };
        self.hub.publish_map(&TrackMap {
            points: points.clone(),
            corners: corners.clone(),
            real,
        });
        let saved = TrackMap {
            points,
            corners,
            real: Vec::new(),
        };
        if let Some(h) = self.held_lap.as_mut()
            && h.lap.number == lap.number
            && h.generation == self.generation
        {
            h.map = Some(saved);
        }
        self.map_version = self.map_version.wrapping_add(1);
        self.map_lap = Some((lap.number, lap.time_ms));
    }

    /// Estado do carro do piloto (pacote Car Status do F1 25), se já chegou nesta sessão (o
    /// mesmo id de sessão do último pacote das voltas: um pacote atrasado da sessão anterior
    /// não conta).
    pub fn car_status(&self) -> Option<&drivingai_telemetry_f1::CarStatus> {
        self.car_status
            .as_ref()
            .filter(|(u, _)| Some(*u) == self.uid_voltas)
            .map(|(_, c)| c)
    }

    /// Danos e desgaste do carro do piloto (pacote Car Damage do F1 25), nas mesmas
    /// condições de [`Self::car_status`].
    pub fn car_damage(&self) -> Option<&drivingai_telemetry_f1::CarDamage> {
        self.car_damage
            .as_ref()
            .filter(|(u, _)| Some(*u) == self.uid_voltas)
            .map(|(_, c)| c)
    }

    /// A asa da frente que o jogo diz que fica na próxima paragem (`m_nextFrontWingValue`, F1 25).
    /// ⚠️ Por confirmar no jogo: se muda quando o piloto mexe nela no menu das boxes.
    pub fn next_front_wing(&self) -> Option<f32> {
        self.proxima_asa
    }

    /// O instante atual para o ecrã ao vivo.
    pub fn snapshot(&self) -> LiveSnapshot {
        let samples = self.tracker.current_samples();
        let last = samples.last().copied().unwrap_or_default();
        let laps = self.tracker.laps();
        let reference = self.coach.reference();
        let delta_ms = reference
            .and_then(|r| r.time_at(last.distance_m))
            .map_or(0, |t| (last.time_ms as f32 - t).round() as i32);
        LiveSnapshot {
            lap: self
                .tracker
                .current_lap()
                .or_else(|| laps.laps().last().map(|l| l.number.wrapping_add(1)))
                .unwrap_or(1),
            lap_time_ms: last.time_ms,
            delta_ms,
            // A volta de referência (o delta mede-se contra ela); a volta-alvo adaptável só se
            // diz, não substitui este "Alvo". Um tempo estimado não se mostra como alvo.
            target_ms: reference.filter(|r| !r.time_estimated).map(|r| r.time_ms),
            ideal_ms: laps.ideal_lap_ms().map(|t| t.round() as u32),
            distance_m: last.distance_m,
            track_length_m: self.tracker.track_length_m().unwrap_or(0.0),
            speed_kmh: last.speed_kmh,
            gear: last.gear,
            throttle: last.throttle,
            brake: last.brake,
            microsectors: self.microsector_colors(samples, reference),
            radio: self.radio.clone(),
            pos: self.pos,
            map_version: self.map_version,
            listening: self.ptt.talking() && !self.sem_ouvinte,
            mode: self.prefs.mode.label().to_string(),
            team: self
                .arbiter
                .team(self.clock_ms)
                .into_iter()
                .map(|l| TeamEntry {
                    id: l.who.id(),
                    status: l.status.code(),
                    // Na língua da voz, como o rádio; sem texto nessa língua a linha não vai.
                    text: (self.traduzir)(&l.text).unwrap_or_default(),
                    said: l.said,
                })
                .collect(),
        }
    }

    /// Cores dos microsetores já completos na volta em curso.
    fn microsector_colors(&self, samples: &[Sample], reference: Option<&Lap>) -> Vec<SectorColor> {
        let laps = self.tracker.laps();
        let n = laps.microsectors();
        let (Some(len), Some(first), Some(last)) = (
            self.tracker.track_length_m(),
            samples.first(),
            samples.last(),
        ) else {
            return Vec::new();
        };
        let best = laps.best_microsectors();
        let mine_ref = reference.and_then(|r| r.microsector_times(n));
        let step = len / n as f32;
        let time_at = |d: f32| -> Option<f32> {
            let i = samples.partition_point(|s| s.distance_m < d);
            let s = samples.get(i)?;
            Some(s.time_ms as f32)
        };
        let mut out = vec![SectorColor::None; n];
        for (k, slot) in out.iter_mut().enumerate() {
            let (a, b) = (step * k as f32, step * (k + 1) as f32);
            if b > last.distance_m || a < first.distance_m - 1.0 {
                continue;
            }
            let t0 = if k == 0 { Some(0.0) } else { time_at(a) };
            let (Some(t0), Some(t1)) = (t0, time_at(b.min(last.distance_m))) else {
                continue;
            };
            let t = t1 - t0;
            *slot = match (&best, &mine_ref) {
                (Some(bm), _) if t <= bm[k].0 => SectorColor::Purple,
                (_, Some(mr)) if t <= mr[k] => SectorColor::Green,
                (None, None) => SectorColor::None,
                _ => SectorColor::Yellow,
            };
        }
        out
    }
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod extras_tests;
