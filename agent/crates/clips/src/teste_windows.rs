//! O caminho verdadeiro dos clips, do princípio ao fim, no Windows: encontrar a janela pelo
//! nome do programa, capturar, codificar, juntar e guardar. É o que os outros testes não
//! veem (só há captura no Windows) e o que falhou na 0.2.1 sem ninguém dar por isso.
//!
//! Precisa de um ambiente de trabalho aberto e do codificador H.264 do Windows: corre num
//! passo próprio do `windows.yml`. Num PC:
//! `cargo test -p drivingai-clips --lib -- --ignored --nocapture clip_a_serio_no_windows`

use std::path::{Path, PathBuf};
use std::process::{Child, Command};
use std::time::{Duration, Instant};

use windows::Foundation::TimeSpan;
use windows::Graphics::Imaging::BitmapDecoder;
use windows::Media::Editing::{MediaClip, MediaComposition, VideoFramePrecision};
use windows::Storage::StorageFile;
use windows::Storage::Streams::IRandomAccessStream;
use windows::core::{HSTRING, Interface};

use crate::clipper::Resultado;
use crate::gravador::{Erro, Evento, Gravador};
use crate::{MAX_CLIP_BYTES, Perfil, TipoMomento, join, pasta, tamanho_saida};

/// A nossa janela faz de jogo: só muda a lista de nomes, o resto é o que a app usa.
const JOGO_DE_TESTE: &[&str] = &["lapsmate-janela-teste.exe"];
const JANELA: (u32, u32) = (1024, 768);

/// O programa da janela animada (`tests/janela-animada.ps1`); fecha-se com o teste.
struct Janela(Child);

impl Janela {
    fn abrir(dir: &Path) -> Self {
        let exe = dir.join(JOGO_DE_TESTE[0]);
        let raiz = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into());
        let estado =
            Command::new(Path::new(&raiz).join(r"System32\WindowsPowerShell\v1.0\powershell.exe"))
                .args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-File"])
                .arg(Path::new(env!("CARGO_MANIFEST_DIR")).join(r"tests\janela-animada.ps1"))
                .arg(&exe)
                .status()
                .expect("o PowerShell não arrancou");
        assert!(estado.success(), "a janela de teste não compilou");
        Self(
            Command::new(exe)
                .spawn()
                .expect("a janela de teste não abriu"),
        )
    }
}

impl Drop for Janela {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// Repete `f` até dar alguma coisa ou passar o prazo.
fn esperar<T>(prazo: Duration, mut f: impl FnMut() -> Option<T>) -> Option<T> {
    let ate = Instant::now() + prazo;
    loop {
        if let Some(v) = f() {
            return Some(v);
        }
        if Instant::now() >= ate {
            return None;
        }
        std::thread::sleep(Duration::from_millis(200));
    }
}

#[test]
#[ignore = "precisa de um ambiente de trabalho do Windows (passo próprio do windows.yml)"]
fn clip_a_serio_no_windows() {
    // Sem `..` no caminho: as APIs de ficheiros do Windows usadas em baixo não os aceitam.
    let dir: PathBuf = Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .unwrap()
        .join(r"target\clip-a-serio");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();

    // Antes de haver janela: diz que não a encontra (e a lista de programas funciona).
    let antes = Gravador::iniciar_com(Perfil::normal(), JOGO_DE_TESTE).err();
    assert!(matches!(&antes, Some(Erro::SemJanela(_))), "{antes:?}");

    let _janela = Janela::abrir(&dir);
    let mut ultimo = None;
    let g = esperar(Duration::from_secs(20), || {
        match Gravador::iniciar_com(Perfil::normal(), JOGO_DE_TESTE) {
            Ok(g) => Some(g),
            Err(e) => {
                ultimo = Some(e);
                None
            }
        }
    })
    .unwrap_or_else(|| panic!("não comecei a gravar: {ultimo:?}"));
    println!("janela encontrada, a capturar");

    let primeiro = esperar(Duration::from_secs(30), || {
        let s = g.saude();
        (s.ultimo_pedaco.is_some() || s.parou).then_some(s)
    });
    let s = primeiro.unwrap_or_else(|| panic!("30 s sem vídeo: {:?}", g.saude()));
    assert!(!s.parou, "a captura parou: {:?}", s.falha);
    println!("primeiro vídeo aos {} ms", g.agora_ms());

    // Um momento com o "antes" todo gravado, como os que a app pede.
    let quando = Duration::from_millis(Perfil::normal().antes_ms + 5_000);
    std::thread::sleep(quando.saturating_sub(Duration::from_millis(g.agora_ms())));
    g.momento_agora(TipoMomento::VoltaRecorde);
    let clip = esperar(Duration::from_secs(25), || {
        g.eventos().into_iter().next().map(|e| match e {
            Evento::Clip(r) => r,
            Evento::CapturaParou(e) => panic!("a captura parou: {e:?}"),
        })
    });
    let clip = match clip {
        Some(Resultado::Pronto(c)) => c,
        r => panic!("não saiu clip: {r:?}; {:?}", g.saude()),
    };
    let saude = g.saude();
    g.parar();

    // Lido pelo nosso leitor, como a app antes de enviar.
    let (ms, imagens) = join::probe(&clip.mp4).expect("clip ilegível");
    println!(
        "clip: {ms} ms, {imagens} imagens, {} KB; {saude:?}",
        clip.mp4.len() / 1024
    );
    assert!((15_000..=30_000).contains(&ms), "duração: {ms} ms");
    assert!(
        ms.abs_diff(clip.duracao_ms()) <= 1_500,
        "o vídeo tem {ms} ms e o gravador diz {} ms",
        clip.duracao_ms()
    );
    // O runner não tem placa gráfica: basta que se veja movimento (num PC são 30 por segundo).
    let fps = u64::from(imagens) * 1000 / ms;
    assert!((5..=31).contains(&fps), "{fps} imagens por segundo");
    assert!(clip.mp4.len() as u64 <= MAX_CLIP_BYTES);
    // Uma imagem preta ou parada quase não gasta: ~15 s pretos não chegam a 100 KB.
    assert!(clip.mp4.len() > 300_000, "{} bytes", clip.mp4.len());

    // Guardado na pasta como a app o guarda.
    let ficheiro = pasta::guardar(
        &dir,
        &clip.mp4,
        1_797_861_909,
        TipoMomento::VoltaRecorde,
        pasta::MAX_PASTA_BYTES,
    )
    .expect("não se guardou");
    assert_eq!(pasta::listar(&dir).len(), 1);

    // E aberto pelo próprio Windows, que não sabe nada do nosso código.
    match abrir_no_windows(&ficheiro) {
        Ok(v) => {
            println!("o Windows vê: {}×{}, {} ms", v.largura, v.altura, v.ms);
            assert_eq!((v.largura, v.altura), tamanho_saida(JANELA.0, JANELA.1));
            assert!(v.ms.abs_diff(ms) <= 1_000, "duração: {} e {ms} ms", v.ms);
            let [a, b] = &v.imagens;
            for i in [a, b] {
                let (min, max) = (i.iter().min().unwrap(), i.iter().max().unwrap());
                assert!(max - min > 50, "imagem lisa (preta?): de {min} a {max}");
            }
            assert_ne!(a, b, "a imagem não mexe");
        }
        // Um Windows Server pode não ter esta API: diz-se, e valem as verificações de cima.
        Err(e) => println!("::warning::o clip não foi aberto pelo Windows neste runner: {e}"),
    }
    // O passo do `windows.yml` exige esta linha: um filtro errado (0 testes) não passa.
    println!("CLIP-A-SERIO: OK");
}

struct Visto {
    largura: u32,
    altura: u32,
    ms: u64,
    /// Duas imagens do clip (pontos em bruto), a um quarto e a três quartos.
    imagens: [Vec<u8>; 2],
}

fn abrir_no_windows(ficheiro: &Path) -> windows::core::Result<Visto> {
    let f = StorageFile::GetFileFromPathAsync(&HSTRING::from(ficheiro.as_os_str()))?.join()?;
    let clip = MediaClip::CreateFromFileAsync(&f)?.join()?;
    let video = clip.GetVideoEncodingProperties()?;
    let duracao = clip.OriginalDuration()?.Duration;
    let filme = MediaComposition::new()?;
    filme.Clips()?.Append(&clip)?;
    let imagem = |quartos: i64| -> windows::core::Result<Vec<u8>> {
        let t = TimeSpan {
            Duration: duracao * quartos / 4,
        };
        let stream = filme
            .GetThumbnailAsync(t, 320, 240, VideoFramePrecision::NearestFrame)?
            .join()?;
        let leitor = BitmapDecoder::CreateAsync(&stream.cast::<IRandomAccessStream>()?)?.join()?;
        let pontos = leitor.GetPixelDataAsync()?.join()?.DetachPixelData()?;
        // Sem a transparência (sempre 255): só as cores.
        Ok(pontos.chunks(4).flat_map(|p| &p[..3]).copied().collect())
    };
    Ok(Visto {
        largura: video.Width()?,
        altura: video.Height()?,
        ms: u64::try_from(duracao / 10_000).unwrap_or(0),
        imagens: [imagem(1)?, imagem(3)?],
    })
}
