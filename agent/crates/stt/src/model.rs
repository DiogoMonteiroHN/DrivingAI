//! O modelo do Whisper: qual, onde se descarrega e como se confere.
//!
//! O ficheiro só é usado se tiver exatamente o tamanho e o SHA-256 esperados (um ficheiro
//! trocado, cortado ou estragado nunca chega ao whisper.cpp). A descarga é feita uma vez,
//! por HTTPS, para um `.tmp` que só passa a ser o modelo depois de conferido.

use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

/// Um ficheiro de modelo conhecido.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ModelFile {
    /// Nome do ficheiro na pasta dos modelos.
    pub file_name: &'static str,
    pub url: &'static str,
    /// SHA-256 em hexadecimal minúsculo.
    pub sha256: &'static str,
    pub bytes: u64,
}

/// Whisper *tiny* multilíngue, quantizado (q5_1): o mais leve que percebe PT, ES e EN.
/// Fonte: repositório oficial do whisper.cpp no Hugging Face (`ggerganov/whisper.cpp`).
pub const MODEL: ModelFile = ModelFile {
    file_name: "ggml-tiny-q5_1.bin",
    url: "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-tiny-q5_1.bin",
    sha256: "818710568da3ca15689e31a743197b520007872ff9576237bda97bd1b469c3d7",
    bytes: 32_152_673,
};

/// Onde fica o modelo dentro da pasta dos modelos.
pub fn path_in(dir: &Path, m: &ModelFile) -> PathBuf {
    dir.join(m.file_name)
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// O ficheiro existe, tem o tamanho certo e o SHA-256 certo.
pub fn verify(path: &Path, m: &ModelFile) -> bool {
    let Ok(meta) = std::fs::metadata(path) else {
        return false;
    };
    if !meta.is_file() || meta.len() != m.bytes {
        return false;
    }
    let Ok(mut f) = std::fs::File::open(path) else {
        return false;
    };
    let mut ctx = ring::digest::Context::new(&ring::digest::SHA256);
    let mut buf = vec![0u8; 64 * 1024];
    loop {
        match f.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => ctx.update(&buf[..n]),
            Err(_) => return false,
        }
    }
    hex(ctx.finish().as_ref()) == m.sha256
}

/// Copia `src` para `dest` (um `.tmp` ao lado), parando se passar de `m.bytes`, confere o
/// SHA-256 e só então troca pelo nome final. Separado da rede para se testar.
pub fn install_from(src: &mut dyn Read, dir: &Path, m: &ModelFile) -> Result<PathBuf, String> {
    std::fs::create_dir_all(dir).map_err(|e| format!("não criei a pasta dos modelos: {e}"))?;
    let dest = path_in(dir, m);
    let tmp = dest.with_extension("tmp");
    let result = (|| {
        let mut out =
            std::fs::File::create(&tmp).map_err(|e| format!("não escrevi o modelo: {e}"))?;
        let mut ctx = ring::digest::Context::new(&ring::digest::SHA256);
        let mut total: u64 = 0;
        let mut buf = vec![0u8; 64 * 1024];
        loop {
            let n = src
                .read(&mut buf)
                .map_err(|e| format!("descarga interrompida: {e}"))?;
            if n == 0 {
                break;
            }
            total += n as u64;
            if total > m.bytes {
                return Err("o modelo descarregado é maior do que o esperado".to_string());
            }
            ctx.update(&buf[..n]);
            out.write_all(&buf[..n])
                .map_err(|e| format!("não escrevi o modelo: {e}"))?;
        }
        out.sync_all()
            .map_err(|e| format!("não escrevi o modelo: {e}"))?;
        if total != m.bytes || hex(ctx.finish().as_ref()) != m.sha256 {
            return Err("o modelo descarregado não confere (SHA-256)".to_string());
        }
        Ok(())
    })();
    match result {
        Ok(()) => {
            std::fs::rename(&tmp, &dest).map_err(|e| format!("não guardei o modelo: {e}"))?;
            Ok(dest)
        }
        Err(e) => {
            let _ = std::fs::remove_file(&tmp);
            Err(e)
        }
    }
}

/// Criptografia do TLS: ring, como em `drivingai-cloud` (o aws-lc precisa de NASM e CMake
/// no Windows).
#[allow(deprecated)]
fn crypto() -> rustls::crypto::CryptoProvider {
    rustls::crypto::ring::default_provider()
}

/// O modelo em `dir`, descarregando-o se faltar (ou se o que lá está não conferir).
/// Bloqueia: chamar numa thread à parte.
pub fn ensure(dir: &Path, m: &ModelFile) -> Result<PathBuf, String> {
    let dest = path_in(dir, m);
    if verify(&dest, m) {
        return Ok(dest);
    }
    let tls = ureq::tls::TlsConfig::builder()
        .root_certs(ureq::tls::RootCerts::PlatformVerifier)
        .unversioned_rustls_crypto_provider(Arc::new(crypto()))
        .build();
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .tls_config(tls)
        // 31 MB numa ligação lenta (1 Mbit/s ≈ 4 min) ainda passa.
        .timeout_global(Some(Duration::from_secs(15 * 60)))
        .timeout_connect(Some(Duration::from_secs(20)))
        // O Hugging Face redireciona para a CDN dele.
        .max_redirects(5)
        .https_only(true)
        .user_agent(concat!("LapsMate/", env!("CARGO_PKG_VERSION")))
        .build()
        .into();
    let resp = agent
        .get(m.url)
        .call()
        .map_err(|e| format!("não descarreguei o modelo de voz: {e}"))?;
    let mut body = resp.into_body();
    let mut reader = body.as_reader();
    install_from(&mut reader, dir, m)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tiny(content: &[u8]) -> ModelFile {
        let d = ring::digest::digest(&ring::digest::SHA256, content);
        let sha: &'static str = Box::leak(hex(d.as_ref()).into_boxed_str());
        ModelFile {
            file_name: "teste.bin",
            url: "https://exemplo.invalid/teste.bin",
            sha256: sha,
            bytes: content.len() as u64,
        }
    }

    fn dir(nome: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("drivingai-stt-{}-{nome}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    #[test]
    fn a_good_download_is_installed_and_verified() {
        let m = tiny(b"modelo de teste");
        let d = dir("bom");
        let p = install_from(&mut &b"modelo de teste"[..], &d, &m).unwrap();
        assert!(verify(&p, &m));
        assert!(!p.with_extension("tmp").exists());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_wrong_or_too_long_download_is_thrown_away() {
        let m = tiny(b"modelo de teste");
        let d = dir("mau");
        assert!(install_from(&mut &b"modelo de TESTE"[..], &d, &m).is_err());
        assert!(install_from(&mut &b"modelo de teste e mais"[..], &d, &m).is_err());
        assert!(install_from(&mut &b"modelo"[..], &d, &m).is_err());
        assert!(!path_in(&d, &m).exists());
        assert!(!path_in(&d, &m).with_extension("tmp").exists());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_changed_file_does_not_verify() {
        let m = tiny(b"modelo de teste");
        let d = dir("mudado");
        let p = install_from(&mut &b"modelo de teste"[..], &d, &m).unwrap();
        std::fs::write(&p, b"modelo de tesTe").unwrap();
        assert!(!verify(&p, &m));
        assert!(!verify(&d.join("nao-existe.bin"), &m));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn the_model_is_pinned() {
        assert_eq!(MODEL.sha256.len(), 64);
        assert!(
            MODEL
                .url
                .starts_with("https://huggingface.co/ggerganov/whisper.cpp/")
        );
        assert!(MODEL.url.ends_with(MODEL.file_name));
    }
}
