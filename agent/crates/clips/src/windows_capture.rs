//! Captura e codificação no Windows (só compila no Windows).
//!
//! - Captura: Windows.Graphics.Capture, só a janela do jogo, sem cursor e sem a moldura
//!   amarela, no máximo 30 imagens/s (crate `windows-capture`).
//! - Codificação: as APIs de transcodificação do Windows (Media Foundation). A imagem entra
//!   no tamanho da janela e o Windows reduz para 720p e codifica em H.264, com o codificador
//!   da placa gráfica quando existe (aceleração por hardware ligada) e o de software quando
//!   não. Sem áudio.
//! - Pedaços: cada codificador vive ~5 s e escreve um MP4 completo em memória; o seguinte já
//!   está preparado noutra thread para a troca ser rápida. Os pedaços vão para o anel.
//!
//! ⚠️ Por verificar no PC (não há Windows nesta sessão): que a troca de pedaços não perde
//! imagens; o custo em FPS; jogos em ecrã inteiro exclusivo (a captura pode sair preta: usar
//! "janela sem bordas"); o formato do MP4 que o Windows escreve (lido pelo `join`).

use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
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
use windows_capture::capture::{CaptureControl, Context, GraphicsCaptureApiHandler};
use windows_capture::d3d11::SendDirectX;
use windows_capture::frame::Frame;
use windows_capture::graphics_capture_api::InternalCaptureControl;
use windows_capture::settings::{
    ColorFormat, CursorCaptureSettings, DirtyRegionSettings, DrawBorderSettings,
    MinimumUpdateIntervalSettings, SecondaryWindowSettings, Settings,
};
use windows_capture::window::Window;

use crate::gravador::{Erro, FonteSegmentos, Ritmo};
use crate::janela::{JanelaInfo, escolher};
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

/// A captura a correr (numa thread do `windows-capture`).
pub(crate) struct Captura {
    control: CaptureControl<Handler, ErroCaptura>,
}

impl Captura {
    pub(crate) fn iniciar(
        perfil: Perfil,
        fonte: FonteSegmentos,
        inicio: Instant,
    ) -> Result<Self, Erro> {
        let janela = janela_do_jogo()?;
        let settings = Settings::new(
            janela,
            CursorCaptureSettings::WithoutCursor,
            DrawBorderSettings::WithoutBorder,
            SecondaryWindowSettings::Default,
            MinimumUpdateIntervalSettings::Custom(Duration::from_millis(1000 / u64::from(FPS))),
            DirtyRegionSettings::Default,
            ColorFormat::Bgra8,
            Flags {
                perfil,
                fonte,
                inicio,
            },
        );
        let control =
            Handler::start_free_threaded(settings).map_err(|e| Erro::Captura(e.to_string()))?;
        Ok(Self { control })
    }

    pub(crate) fn parar(self) {
        let _ = self.control.stop();
    }
}

fn janela_do_jogo() -> Result<Window, Erro> {
    let janelas = Window::enumerate().map_err(|e| Erro::Captura(e.to_string()))?;
    let infos: Vec<JanelaInfo> = janelas
        .iter()
        .map(|w| JanelaInfo {
            processo: w.process_name().unwrap_or_default(),
            largura: w.width().unwrap_or(0),
            altura: w.height().unwrap_or(0),
        })
        .collect();
    let i = escolher(&infos).ok_or(Erro::SemJanela)?;
    janelas.into_iter().nth(i).ok_or(Erro::SemJanela)
}

pub(crate) struct Flags {
    perfil: Perfil,
    fonte: FonteSegmentos,
    inicio: Instant,
}

pub(crate) struct Handler {
    perfil: Perfil,
    fonte: FonteSegmentos,
    inicio: Instant,
    ritmo: Ritmo,
    atual: Option<Pedaco>,
    /// Pedidos de codificadores novos (tamanho de entrada) à thread que os prepara.
    preparar: Sender<(u32, u32)>,
    preparados: Receiver<Result<Pedaco, ErroCaptura>>,
    /// Codificadores a fechar (o fecho espera pelo Windows; não pode parar a captura).
    fechar: Sender<Pedaco>,
    parou: bool,
}

impl GraphicsCaptureApiHandler for Handler {
    type Flags = Flags;
    type Error = ErroCaptura;

    fn new(ctx: Context<Self::Flags>) -> Result<Self, Self::Error> {
        let Flags {
            perfil,
            fonte,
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
        let (fechar, rx_fechar) = mpsc::channel::<Pedaco>();
        let fonte_fecho = fonte.clone();
        std::thread::Builder::new()
            .name("clips-fechar".into())
            .spawn(move || {
                for p in rx_fechar {
                    if let Some(seg) = p.acabar() {
                        fonte_fecho.enviar(seg);
                    }
                }
            })
            .map_err(|e| ErroCaptura(e.to_string()))?;
        Ok(Self {
            perfil,
            fonte,
            inicio,
            ritmo: Ritmo::new(FPS),
            atual: None,
            preparar,
            preparados,
            fechar,
            parou: false,
        })
    }

    fn on_frame_arrived(
        &mut self,
        frame: &mut Frame,
        control: InternalCaptureControl,
    ) -> Result<(), Self::Error> {
        if self.parou {
            return Ok(());
        }
        if let Err(e) = self.imagem(frame) {
            // Um erro do codificador pára os clips desta sessão (o resto da app continua).
            self.parou = true;
            if let Some(p) = self.atual.take() {
                let _ = self.fechar.send(p);
            }
            self.fonte.fim(Some(e.0));
            control.stop();
        }
        Ok(())
    }

    fn on_closed(&mut self) -> Result<(), Self::Error> {
        if let Some(p) = self.atual.take() {
            let _ = self.fechar.send(p);
        }
        self.fonte.fim(None);
        Ok(())
    }
}

impl Handler {
    fn imagem(&mut self, frame: &Frame) -> Result<(), ErroCaptura> {
        let agora = self.inicio.elapsed();
        if !self
            .ritmo
            .deixa(u64::try_from(agora.as_micros()).unwrap_or(u64::MAX))
        {
            return Ok(());
        }
        let (w, h) = (frame.width() & !1, frame.height() & !1);
        if w < 2 || h < 2 {
            return Ok(());
        }
        let trocar = self.atual.as_ref().is_none_or(|p| {
            p.entrada != (w, h)
                || p.duracao(agora) >= Duration::from_millis(self.perfil.segmento_ms)
        });
        if trocar {
            if let Some(p) = self.atual.take() {
                let _ = self.fechar.send(p);
            }
            // O preparado, se for do tamanho certo; senão, um novo já (só na primeira vez
            // ou quando a janela muda de tamanho).
            let pronto = match self.preparados.try_recv() {
                Ok(Ok(p)) if p.entrada == (w, h) => Some(p),
                _ => None,
            };
            let p = match pronto {
                Some(p) => p,
                None => Pedaco::novo(self.perfil, w, h)?,
            };
            self.atual = Some(p);
            let _ = self.preparar.send((w, h));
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
    tx: Sender<Amostra>,
    stream: InMemoryRandomAccessStream,
    mss: MediaStreamSource,
    tokens: (i64, i64),
    transcode: Option<JoinHandle<windows::core::Result<()>>>,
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
        let (tx, rx) = mpsc::channel::<Amostra>();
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
                    match amostra {
                        Some((surface, t)) => {
                            let s = MediaStreamSample::CreateFromDirect3D11Surface(&surface.0, t)?;
                            request.SetSample(&s)?;
                        }
                        None => request.SetSample(None)?,
                    }
                    deferral.Complete()?;
                    Ok(())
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
        let transcode = std::thread::Builder::new()
            .name("clips-codificar".into())
            .spawn(move || {
                let r = preparado.TranscodeAsync()?.join();
                drop(transcoder);
                r
            })
            .map_err(|e| ErroCaptura(e.to_string()))?;
        Ok(Self {
            entrada: (w, h),
            tx,
            stream,
            mss,
            tokens: (starting, requested),
            transcode: Some(transcode),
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
        self.tx
            .send(Some((SendDirectX::new(frame.as_raw_surface().clone()), t)))
            .map_err(|_| ErroCaptura("o codificador parou".into()))
    }

    /// Fecha o pedaço e devolve-o (`None` se não teve imagens ou o Windows falhou).
    fn acabar(mut self) -> Option<Segment> {
        let _ = self.tx.send(None);
        let ok = self
            .transcode
            .take()
            .is_some_and(|t| matches!(t.join(), Ok(Ok(()))));
        let _ = self.mss.RemoveStarting(self.tokens.0);
        let _ = self.mss.RemoveSampleRequested(self.tokens.1);
        let (t0, _) = self.primeiro?;
        if !ok {
            return None;
        }
        let mp4 = ler_stream(&self.stream).ok()?;
        let start_ms = u64::try_from(t0.as_millis()).ok()?;
        let end_ms =
            u64::try_from((self.ultimo + Duration::from_millis(1000 / u64::from(FPS))).as_millis())
                .ok()?;
        Some(Segment {
            start_ms,
            end_ms,
            mp4,
        })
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
