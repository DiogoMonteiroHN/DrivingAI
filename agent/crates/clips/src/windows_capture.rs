//! Captura e codificação no Windows (só compila no Windows).
//!
//! - Captura: Windows.Graphics.Capture, só a janela do jogo, sem cursor e sem a moldura
//!   amarela, no máximo 30 imagens/s (crate `windows-capture`).
//! - Codificação: as APIs de transcodificação do Windows (Media Foundation). A imagem entra
//!   no tamanho da janela e o Windows reduz para 720p e codifica em H.264, com o codificador
//!   da placa gráfica quando existe (aceleração por hardware ligada) e o de software quando
//!   não. Sem áudio.
//! - A janela do jogo encontra-se sem abrir o processo dele (ver `processos`). Do
//!   `windows-capture` **nunca** se usa `Window::process_name()`: abre o processo com leitura
//!   de memória.
//! - Pedaços: cada codificador vive ~5 s e escreve um MP4 completo em memória; o seguinte já
//!   está preparado noutra thread para a troca ser rápida. Os pedaços vão para o anel.
//!
//! ⚠️ Por verificar no PC (não há Windows nesta sessão): que a troca de pedaços não perde
//! imagens; o custo em FPS; jogos em ecrã inteiro exclusivo (a captura pode sair preta: usar
//! "janela sem bordas"); o formato do MP4 que o Windows escreve (lido pelo `join`); se a
//! preparação do codificador pede imagens antes de começar (a thread que prepara ficaria à
//! espera e não haveria clips, mas a captura e o jogo não param); a superfície da captura
//! enviada sem cópia (ver `Pedaco::enviar`).

use std::collections::HashSet;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender, SyncSender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use windows::Foundation::{TimeSpan, TypedEventHandler};
use windows::Graphics::DirectX::Direct3D11::IDirect3DSurface;
use windows::Media::Core::{
    MediaStreamSample, MediaStreamSource, MediaStreamSourceSampleRequestedEventArgs,
    MediaStreamSourceStartingEventArgs, VideoStreamDescriptor,
};
use windows::Media::MediaProperties::{
    MediaEncodingProfile, MediaEncodingSubtypes, VideoEncodingProperties, VideoEncodingQuality,
};
use windows::Media::Transcoding::MediaTranscoder;
use windows::Storage::Streams::{DataReader, IRandomAccessStream, InMemoryRandomAccessStream};
use windows::System::Threading::{ThreadPool, WorkItemHandler, WorkItemOptions, WorkItemPriority};
use windows::core::Interface;
use windows_capture::capture::{
    CaptureControl, Context, GraphicsCaptureApiError, GraphicsCaptureApiHandler,
};
use windows_capture::d3d11::SendDirectX;
use windows_capture::frame::Frame;
use windows_capture::graphics_capture_api;
use windows_capture::graphics_capture_api::InternalCaptureControl;
use windows_capture::settings::{
    ColorFormat, CursorCaptureSettings, DirtyRegionSettings, DrawBorderSettings,
    MinimumUpdateIntervalSettings, SecondaryWindowSettings, Settings,
};
use windows_capture::window::Window;

use crate::gravador::{Erro, FonteSegmentos, Ritmo};
use crate::janela::{JanelaInfo, MIN_ALTURA, MIN_LARGURA, escolher};
use crate::ring::Segment;
use crate::{FPS, Perfil, tamanho_saida};

type Amostra = Option<(SendDirectX<IDirect3DSurface>, TimeSpan)>;

#[derive(Debug)]
pub(crate) struct ErroCaptura(String);

impl std::fmt::Display for ErroCaptura {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for ErroCaptura {}

impl From<windows::core::Error> for ErroCaptura {
    fn from(e: windows::core::Error) -> Self {
        Self(e.to_string())
    }
}

/// Quantos pedaços podem esperar pelo fecho. Se o Windows encravar a fechar, os seguintes
/// perdem-se (em vez de se juntarem codificadores abertos sem fim).
const MAX_POR_FECHAR: usize = 3;
/// Quanto tempo se espera que o Windows acabe de escrever um pedaço.
const PRAZO_FECHO: Duration = Duration::from_secs(10);
/// Imagens à espera do codificador; se ele se atrasar (codificador de software num PC
/// fraco), as seguintes deitam-se fora em vez de se acumularem.
const MAX_IMAGENS_A_ESPERA: usize = 4;
/// Uma janela que muda de tamanho só ganha codificador novo depois de ficar quieta este
/// tempo (arrastar a borda não cria dezenas de codificadores).
const TAMANHO_ESTAVEL: Duration = Duration::from_secs(1);
/// Falhas seguidas a preparar um codificador antes de desistir dos clips nesta sessão.
const MAX_FALHAS: u32 = 3;
/// Um pedaço pode esticar até este número de vezes a sua duração à espera do seguinte.
const MAX_ESTICAR: u64 = 3;

/// O Windows recusou uma captura sem cursor e sem moldura: nesta execução não se volta a pedir.
/// Se a recusa foi dessas opções, o `windows-capture` 2.0.1 sai sem tirar o aviso de imagens
/// novas, e o que a tentativa criou (placa gráfica, texturas, `Handler`) fica preso até a app
/// fechar. Uma vez não faz mal; a cada nova tentativa, sim.
static SEM_PEDIR: AtomicBool = AtomicBool::new(false);

/// O que a thread de fecho recebe, por ordem: pedaços a fechar e, no fim, o aviso de que a
/// captura acabou (depois do último pedaço, para ele ainda entrar nos clips).
enum Fecho {
    Pedaco(Pedaco),
    Fim(Option<String>),
}

/// A captura a correr (numa thread do `windows-capture`) e a thread que fecha os pedaços.
pub(crate) struct Captura {
    control: CaptureControl<Handler, ErroCaptura>,
    fechar: SyncSender<Fecho>,
    fecho_acabou: Receiver<()>,
}

impl Captura {
    pub(crate) fn iniciar(
        perfil: Perfil,
        jogos: &[&'static str],
        fonte: FonteSegmentos,
        inicio: Instant,
    ) -> Result<Self, Erro> {
        let janela = janela_do_jogo(jogos)?;
        let (fechar, rx_fechar) = mpsc::sync_channel::<Fecho>(MAX_POR_FECHAR);
        let (tx_acabou, fecho_acabou) = mpsc::channel::<()>();
        std::thread::Builder::new()
            .name("clips-fechar".into())
            .spawn(move || {
                // Acaba no fim da captura, e não quando todos largam o outro lado do canal:
                // uma tentativa que o Windows recusou pode ficar com ele (ver `SEM_PEDIR`).
                while let Ok(f) = rx_fechar.recv() {
                    match f {
                        Fecho::Pedaco(p) => match p.acabar() {
                            Ok(Some(seg)) => {
                                fonte.enviar(seg);
                            }
                            // Sem imagens: nada se perdeu.
                            Ok(None) => {}
                            Err(e) => fonte.falhou(e.0),
                        },
                        Fecho::Fim(erro) => {
                            fonte.fim(erro);
                            break;
                        }
                    }
                }
                let _ = tx_acabou.send(());
            })
            .map_err(|e| Erro::Captura(e.to_string()))?;
        let settings = |cursor, borda| {
            Settings::new(
                janela,
                cursor,
                borda,
                SecondaryWindowSettings::Default,
                // A cadência (30 imagens/s) é do `Ritmo`: pedir um intervalo mínimo ao
                // Windows falha nas versões sem essa opção.
                MinimumUpdateIntervalSettings::Default,
                DirtyRegionSettings::Default,
                ColorFormat::Bgra8,
                Flags {
                    perfil,
                    fechar: fechar.clone(),
                    inicio,
                },
            )
        };
        // Sem cursor e sem a moldura amarela quando o Windows deixa; senão, com eles (as
        // versões mais antigas não têm estas opções).
        let mut cursor = CursorCaptureSettings::WithoutCursor;
        let mut borda = DrawBorderSettings::WithoutBorder;
        if SEM_PEDIR.load(Ordering::Relaxed) {
            cursor = CursorCaptureSettings::Default;
            borda = DrawBorderSettings::Default;
        }
        let control = loop {
            match Handler::start_free_threaded(settings(cursor, borda)) {
                Err(GraphicsCaptureApiError::GraphicsCaptureApiError(
                    graphics_capture_api::Error::BorderConfigUnsupported,
                )) if borda != DrawBorderSettings::Default => borda = DrawBorderSettings::Default,
                Err(GraphicsCaptureApiError::GraphicsCaptureApiError(
                    graphics_capture_api::Error::CursorConfigUnsupported,
                )) if cursor != CursorCaptureSettings::Default => {
                    cursor = CursorCaptureSettings::Default
                }
                // Outra recusa: pode ser do cursor ou da moldura (o Windows pode ter a opção
                // e não a deixar mudar). Tenta-se uma vez sem pedir nada; antes um clip com a
                // moldura do que nenhum.
                Err(GraphicsCaptureApiError::GraphicsCaptureApiError(
                    graphics_capture_api::Error::WindowsError(_),
                )) if borda != DrawBorderSettings::Default
                    || cursor != CursorCaptureSettings::Default =>
                {
                    SEM_PEDIR.store(true, Ordering::Relaxed);
                    borda = DrawBorderSettings::Default;
                    cursor = CursorCaptureSettings::Default;
                }
                r => break r,
            }
        }
        .map_err(|e| Erro::Captura(e.to_string()))?;
        Ok(Self {
            control,
            fechar,
            fecho_acabou,
        })
    }

    /// Pára a captura e espera (com prazo) que o último pedaço chegue ao anel.
    pub(crate) fn parar(self) {
        // Pára a thread da captura; o `Drop` do `Handler` manda o pedaço atual e o fim para
        // a thread de fecho, que acaba quando os despachar.
        let _ = self.control.stop();
        // Se nunca chegou nenhuma imagem, o `Handler` não disse nada.
        let _ = self.fechar.try_send(Fecho::Fim(None));
        let _ = self
            .fecho_acabou
            .recv_timeout(PRAZO_FECHO + Duration::from_secs(2));
    }
}

fn janela_do_jogo(jogos: &[&'static str]) -> Result<Window, Erro> {
    let janelas = Window::enumerate().map_err(|e| Erro::Captura(e.to_string()))?;
    // Uma janela que fechou entretanto (sem dono) nunca é a do jogo.
    let (janelas, infos): (Vec<Window>, Vec<JanelaInfo>) = janelas
        .into_iter()
        .filter_map(|w| {
            let info = JanelaInfo {
                dono: w.process_id().ok()?,
                largura: w.width().unwrap_or(0),
                altura: w.height().unwrap_or(0),
            };
            Some((w, info))
        })
        .unzip();
    let donos: HashSet<u32> = infos.iter().map(|j| j.dono).collect();
    let abertos = crate::processos::jogos_abertos(donos, jogos).map_err(Erro::Captura)?;
    let i = escolher(&infos, &abertos).map_err(Erro::SemJanela)?;
    janelas
        .into_iter()
        .nth(i)
        .ok_or_else(|| Erro::SemJanela(Default::default()))
}

pub(crate) struct Flags {
    perfil: Perfil,
    fechar: SyncSender<Fecho>,
    inicio: Instant,
}

pub(crate) struct Handler {
    perfil: Perfil,
    inicio: Instant,
    ritmo: Ritmo,
    atual: Option<Pedaco>,
    /// Pedidos de codificadores novos (tamanho de entrada) à thread que os prepara. A
    /// captura nunca cria um codificador ela própria (podia ficar à espera do Windows).
    /// `None` depois do fim (a thread que prepara acaba).
    preparar: Option<Sender<(u32, u32)>>,
    preparados: Receiver<Result<Pedaco, ErroCaptura>>,
    /// Falhas seguidas a preparar um codificador do tamanho atual.
    falhas: u32,
    /// Já chegou alguma imagem ou o fim da janela (uma tentativa de arranque que o Windows
    /// recusou não pode avisar a app de um fim).
    arrancou: bool,
    /// Tamanho do codificador pedido e ainda não recebido.
    a_preparar: Option<(u32, u32)>,
    /// O preparado já recebido (para a próxima troca).
    seguinte: Option<Pedaco>,
    /// Último tamanho visto e desde quando.
    tamanho: Option<((u32, u32), Duration)>,
    fechar: SyncSender<Fecho>,
    fim_enviado: bool,
}

impl GraphicsCaptureApiHandler for Handler {
    type Flags = Flags;
    type Error = ErroCaptura;

    fn new(ctx: Context<Self::Flags>) -> Result<Self, Self::Error> {
        let Flags {
            perfil,
            fechar,
            inicio,
        } = ctx.flags;
        let (preparar, rx_prep) = mpsc::channel::<(u32, u32)>();
        let (tx_prep, preparados) = mpsc::channel();
        std::thread::Builder::new()
            .name("clips-preparar".into())
            .spawn(move || {
                for (w, h) in rx_prep {
                    if tx_prep.send(Pedaco::novo(perfil, w, h)).is_err() {
                        break;
                    }
                }
            })
            .map_err(|e| ErroCaptura(e.to_string()))?;
        Ok(Self {
            perfil,
            inicio,
            ritmo: Ritmo::new(FPS),
            atual: None,
            preparar: Some(preparar),
            preparados,
            falhas: 0,
            arrancou: false,
            a_preparar: None,
            seguinte: None,
            tamanho: None,
            fechar,
            fim_enviado: false,
        })
    }

    fn on_frame_arrived(
        &mut self,
        frame: &mut Frame,
        control: InternalCaptureControl,
    ) -> Result<(), Self::Error> {
        if self.fim_enviado {
            return Ok(());
        }
        self.arrancou = true;
        if let Err(e) = self.imagem(frame) {
            // Um erro do codificador pára os clips desta sessão (o resto da app continua).
            self.terminar(Some(e.0));
            control.stop();
        }
        Ok(())
    }

    fn on_closed(&mut self) -> Result<(), Self::Error> {
        self.arrancou = true;
        self.terminar(None);
        Ok(())
    }
}

impl Drop for Handler {
    fn drop(&mut self) {
        if self.arrancou {
            self.terminar(None);
        }
    }
}

impl Handler {
    /// Manda o pedaço atual e o fim para a thread de fecho (uma vez só).
    fn terminar(&mut self, erro: Option<String>) {
        if self.fim_enviado {
            return;
        }
        self.fim_enviado = true;
        self.fechar_atual();
        self.seguinte = None;
        // Acaba a thread que prepara e larga os codificadores já preparados.
        self.preparar = None;
        while self.preparados.try_recv().is_ok() {}
        if let Err(mpsc::TrySendError::Full(Fecho::Fim(erro))) =
            self.fechar.try_send(Fecho::Fim(erro))
        {
            // A thread de fecho está encravada: o aviso vai mesmo assim (fora de ordem).
            let fechar = self.fechar.clone();
            let _ = std::thread::Builder::new()
                .name("clips-fim".into())
                .spawn(move || {
                    let _ = fechar.send(Fecho::Fim(erro));
                });
        }
    }

    fn fechar_atual(&mut self) {
        if let Some(p) = self.atual.take() {
            // Fila cheia (o Windows encravou a fechar): este pedaço perde-se.
            let _ = self.fechar.try_send(Fecho::Pedaco(p));
        }
    }

    fn imagem(&mut self, frame: &Frame) -> Result<(), ErroCaptura> {
        let agora = self.inicio.elapsed();
        // Codificadores preparados entretanto (os de outro tamanho deitam-se fora).
        while let Ok(r) = self.preparados.try_recv() {
            match r {
                Ok(p) if self.a_preparar == Some(p.entrada) => {
                    self.a_preparar = None;
                    self.falhas = 0;
                    self.seguinte = Some(p);
                }
                // De um tamanho que já não interessa: deita-se fora.
                Ok(_) => {}
                Err(e) => {
                    // Volta a tentar na próxima imagem; à terceira seguida, desiste.
                    self.a_preparar = None;
                    self.falhas += 1;
                    if self.falhas >= MAX_FALHAS {
                        return Err(e);
                    }
                }
            }
        }
        if !self
            .ritmo
            .deixa(u64::try_from(agora.as_micros()).unwrap_or(u64::MAX))
        {
            return Ok(());
        }
        let (w, h) = (frame.width(), frame.height());
        if w < MIN_LARGURA || h < MIN_ALTURA {
            // Minimizada: fecha o pedaço e espera que volte.
            self.fechar_atual();
            return Ok(());
        }
        match self.tamanho {
            Some((t, _)) if t == (w, h) => {}
            // A primeira imagem conta logo como estável; uma mudança espera.
            None => self.tamanho = Some(((w, h), agora.saturating_sub(TAMANHO_ESTAVEL))),
            Some(_) => self.tamanho = Some(((w, h), agora)),
        }
        let estavel = self
            .tamanho
            .is_some_and(|(_, desde)| agora.saturating_sub(desde) >= TAMANHO_ESTAVEL);
        if self.atual.as_ref().is_some_and(|p| p.entrada != (w, h)) {
            self.fechar_atual();
        }
        if self.seguinte.as_ref().is_some_and(|p| p.entrada != (w, h)) {
            self.seguinte = None;
        }
        // Há sempre um codificador a ser preparado para a próxima troca.
        if estavel && self.seguinte.is_none() && self.a_preparar != Some((w, h)) {
            self.a_preparar = Some((w, h));
            if let Some(tx) = &self.preparar {
                let _ = tx.send((w, h));
            }
        }
        let trocar = self
            .atual
            .as_ref()
            .is_none_or(|p| p.duracao(agora) >= Duration::from_millis(self.perfil.segmento_ms));
        if trocar {
            if let Some(p) = self.seguinte.take() {
                self.fechar_atual();
                self.atual = Some(p);
            } else if self.atual.as_ref().is_some_and(|p| {
                p.duracao(agora) >= Duration::from_millis(self.perfil.segmento_ms * MAX_ESTICAR)
            }) {
                // O seguinte não chega (o Windows encravou a preparar): fecha este, para não
                // crescer sem fim, e perde as imagens até haver codificador.
                self.fechar_atual();
                return Ok(());
            } else if self.atual.is_some() {
                // O seguinte ainda não está pronto: o pedaço atual estica um pouco.
            } else {
                // Ainda sem codificador (a arrancar ou a janela mudou): esta imagem perde-se.
                return Ok(());
            }
        }
        if let Some(p) = self.atual.as_mut() {
            p.enviar(frame, agora)?;
        }
        Ok(())
    }
}

/// Um codificador que escreve um pedaço MP4 em memória.
struct Pedaco {
    entrada: (u32, u32),
    /// `None` depois de fechado (largar o canal é o fim do vídeo para o codificador).
    tx: Option<SyncSender<Amostra>>,
    stream: InMemoryRandomAccessStream,
    mss: MediaStreamSource,
    tokens: (i64, i64),
    /// Recebe o resultado da codificação quando acaba.
    transcode: Receiver<windows::core::Result<()>>,
    /// Primeiro e último instante enviados (relógio do gravador) e o carimbo do Windows da
    /// primeira imagem.
    primeiro: Option<(Duration, TimeSpan)>,
    ultimo: Duration,
}

impl Pedaco {
    fn novo(perfil: Perfil, w: u32, h: u32) -> Result<Self, ErroCaptura> {
        let (sw, sh) = tamanho_saida(w, h);
        let profile = MediaEncodingProfile::CreateMp4(VideoEncodingQuality::HD720p)?;
        // Sem áudio (nem do jogo nem do rádio).
        profile.SetAudio(None)?;
        let video = profile.Video()?;
        video.SetSubtype(&MediaEncodingSubtypes::H264()?)?;
        video.SetWidth(sw)?;
        video.SetHeight(sh)?;
        video.SetBitrate(perfil.bitrate)?;
        video.FrameRate()?.SetNumerator(FPS)?;
        video.FrameRate()?.SetDenominator(1)?;

        let entrada =
            VideoEncodingProperties::CreateUncompressed(&MediaEncodingSubtypes::Bgra8()?, w, h)?;
        let descriptor = VideoStreamDescriptor::Create(&entrada)?;
        let mss = MediaStreamSource::CreateFromDescriptor(&descriptor)?;
        mss.SetBufferTime(Duration::from_millis(30).into())?;
        let starting = mss.Starting(&TypedEventHandler::<
            MediaStreamSource,
            MediaStreamSourceStartingEventArgs,
        >::new(|_, args| {
            if let Some(args) = args.as_ref() {
                args.Request()?
                    .SetActualStartPosition(TimeSpan { Duration: 0 })?;
            }
            Ok(())
        }))?;
        let (tx, rx) = mpsc::sync_channel::<Amostra>(MAX_IMAGENS_A_ESPERA);
        let rx = Arc::new(Mutex::new(rx));
        let requested = mss.SampleRequested(&TypedEventHandler::<
            MediaStreamSource,
            MediaStreamSourceSampleRequestedEventArgs,
        >::new(move |_, args| {
            let Some(args) = args.as_ref() else {
                return Ok(());
            };
            let request = args.Request()?;
            // Nunca bloquear a thread do Windows que pede as amostras.
            let deferral = request.GetDeferral()?;
            let rx = rx.clone();
            ThreadPool::RunWithPriorityAndOptionsAsync(
                &WorkItemHandler::new(move |_| {
                    let amostra = rx.lock().map_or(None, |r| r.recv().ok().flatten());
                    let r = match amostra {
                        Some((surface, t)) => {
                            MediaStreamSample::CreateFromDirect3D11Surface(&surface.0, t)
                                .and_then(|s| request.SetSample(&s))
                        }
                        None => request.SetSample(None),
                    };
                    // O pedido fecha-se sempre, mesmo com erro: sem isto o codificador ficava
                    // à espera para sempre desta imagem e o pedaço perdia-se. Um pedido
                    // fechado sem imagem é o fim do vídeo deste pedaço.
                    let fim = deferral.Complete();
                    r.and(fim)
                }),
                WorkItemPriority::Normal,
                WorkItemOptions::None,
            )?;
            Ok(())
        }))?;

        let stream = InMemoryRandomAccessStream::new()?;
        let destino: IRandomAccessStream = stream.cast()?;
        let transcoder = MediaTranscoder::new()?;
        // Codificador da placa quando existe; o Windows usa o de software se não houver.
        transcoder.SetHardwareAccelerationEnabled(true)?;
        let preparado = transcoder
            .PrepareMediaStreamSourceTranscodeAsync(&mss, &destino, &profile)?
            .join()?;
        if !preparado.CanTranscode()? {
            return Err(ErroCaptura(format!(
                "o Windows não consegue codificar: {:?}",
                preparado.FailureReason()?
            )));
        }
        let (tx_fim, transcode) = mpsc::channel();
        std::thread::Builder::new()
            .name("clips-codificar".into())
            .spawn(move || {
                let r = preparado.TranscodeAsync().and_then(|a| a.join());
                drop(transcoder);
                let _ = tx_fim.send(r);
            })
            .map_err(|e| ErroCaptura(e.to_string()))?;
        Ok(Self {
            entrada: (w, h),
            tx: Some(tx),
            stream,
            mss,
            tokens: (starting, requested),
            transcode,
            primeiro: None,
            ultimo: Duration::ZERO,
        })
    }

    fn duracao(&self, agora: Duration) -> Duration {
        self.primeiro
            .map_or(Duration::ZERO, |(t0, _)| agora.saturating_sub(t0))
    }

    fn enviar(&mut self, frame: &Frame, agora: Duration) -> Result<(), ErroCaptura> {
        let carimbo = frame.timestamp()?;
        let (_, t0) = *self.primeiro.get_or_insert((agora, carimbo));
        let t = TimeSpan {
            Duration: (carimbo.Duration - t0.Duration).max(0),
        };
        self.ultimo = agora;
        let Some(tx) = self.tx.as_ref() else {
            return Ok(());
        };
        // ⚠️ A superfície é a da captura, sem cópia (como o codificador do próprio
        // `windows-capture`): se o codificador se atrasar, o Windows pode já ter escrito a
        // imagem seguinte nela. Ver no PC se aparecem imagens repetidas ou rasgadas.
        match tx.try_send(Some((SendDirectX::new(frame.as_raw_surface().clone()), t))) {
            Ok(()) | Err(mpsc::TrySendError::Full(_)) => Ok(()),
            Err(mpsc::TrySendError::Disconnected(_)) => {
                Err(ErroCaptura("o codificador parou".into()))
            }
        }
    }

    /// Fecha o pedaço e devolve-o (`None` se não teve imagens). O erro diz porque se perdeu.
    fn acabar(mut self) -> Result<Option<Segment>, ErroCaptura> {
        // Largar o canal: o codificador recebe as imagens que faltam e depois o fim.
        drop(self.tx.take());
        // Com prazo: se o Windows encravar, o pedaço perde-se (a thread fica para trás).
        let r = self.transcode.recv_timeout(PRAZO_FECHO);
        let _ = self.mss.RemoveStarting(self.tokens.0);
        let _ = self.mss.RemoveSampleRequested(self.tokens.1);
        let Some((t0, _)) = self.primeiro else {
            return Ok(None);
        };
        match r {
            Ok(r) => r.map_err(|e| ErroCaptura(format!("o Windows não codificou o vídeo: {e}")))?,
            Err(_) => return Err(ErroCaptura("o codificador do Windows não acabou".into())),
        }
        let mp4 = ler_stream(&self.stream)?;
        let ms = |d: Duration| u64::try_from(d.as_millis()).unwrap_or(u64::MAX);
        Ok(Some(Segment {
            start_ms: ms(t0),
            end_ms: ms(self.ultimo + Duration::from_millis(1000 / u64::from(FPS))),
            mp4,
        }))
    }
}

fn ler_stream(stream: &InMemoryRandomAccessStream) -> windows::core::Result<Vec<u8>> {
    let tamanho = u32::try_from(stream.Size()?).unwrap_or(u32::MAX);
    let entrada = stream.GetInputStreamAt(0)?;
    let leitor = DataReader::CreateDataReader(&entrada)?;
    let lidos = leitor.LoadAsync(tamanho)?.join()?;
    let mut buf = vec![0u8; lidos as usize];
    leitor.ReadBytes(&mut buf)?;
    Ok(buf)
}
