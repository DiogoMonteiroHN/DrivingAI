//! A pasta dos clips no PC: guardar com nome único, listar e apagar só os nossos ficheiros,
//! com um teto de espaço. **Nunca se apaga nada sozinho:** com a pasta cheia, os clips
//! novos não se guardam (o piloto escolhe o que apagar).

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

use crate::nome::{e_ficheiro_valido, ficheiro};
use crate::{MAX_CLIP_BYTES, TipoMomento};

/// Espaço máximo da pasta dos clips no PC (bytes). Os clips enviados para a cloud saem da
/// pasta (parte 3); até lá ficam aqui.
pub const MAX_PASTA_BYTES: u64 = 2 * 1024 * 1024 * 1024;

#[derive(Debug)]
pub enum ErroPasta {
    /// A pasta passaria do teto: o clip não se guarda.
    Cheia {
        usados: u64,
    },
    /// Clip vazio ou maior do que o máximo.
    ClipInvalido,
    /// Já há clips com este nome em todos os segundos à volta.
    SemNome,
    Io(std::io::Error),
}

impl std::fmt::Display for ErroPasta {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Cheia { usados } => write!(f, "pasta dos clips cheia ({usados} bytes)"),
            Self::ClipInvalido => write!(f, "clip vazio ou grande demais"),
            Self::SemNome => write!(f, "sem nome livre para o clip"),
            Self::Io(e) => write!(f, "erro no disco: {e}"),
        }
    }
}

impl std::error::Error for ErroPasta {}

impl From<std::io::Error> for ErroPasta {
    fn from(e: std::io::Error) -> Self {
        Self::Io(e)
    }
}

/// Os nossos clips na pasta (nome e tamanho), do mais antigo para o mais recente. Outros
/// ficheiros são ignorados.
pub fn listar(dir: &Path) -> Vec<(String, u64)> {
    let Ok(entradas) = fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut v: Vec<(String, u64)> = entradas
        .flatten()
        .filter_map(|e| {
            let nome = e.file_name().into_string().ok()?;
            let meta = e.metadata().ok()?;
            (meta.is_file() && e_ficheiro_valido(&nome)).then_some((nome, meta.len()))
        })
        .collect();
    v.sort();
    v
}

/// Espaço ocupado pelos nossos clips (bytes).
pub fn usados(dir: &Path) -> u64 {
    listar(dir).iter().map(|(_, b)| b).sum()
}

/// Guarda um clip feito em `unix_s`. Escreve primeiro num ficheiro temporário e só depois
/// lhe dá o nome final (um clip a meio nunca parece um clip).
pub fn guardar(
    dir: &Path,
    mp4: &[u8],
    unix_s: u64,
    tipo: TipoMomento,
    max_pasta: u64,
) -> Result<PathBuf, ErroPasta> {
    if mp4.is_empty() || mp4.len() as u64 > MAX_CLIP_BYTES {
        return Err(ErroPasta::ClipInvalido);
    }
    let usados = usados(dir);
    if usados + mp4.len() as u64 > max_pasta {
        return Err(ErroPasta::Cheia { usados });
    }
    fs::create_dir_all(dir)?;
    // Dois clips do mesmo tipo no mesmo segundo: o segundo fica com o segundo seguinte.
    let destino = (0..10)
        .map(|i| dir.join(ficheiro(unix_s + i, tipo)))
        .find(|p| !p.exists())
        .ok_or(ErroPasta::SemNome)?;
    let tmp = destino.with_extension("mp4.parcial");
    {
        let mut f = fs::File::create(&tmp)?;
        f.write_all(mp4)?;
        f.sync_all()?;
    }
    if let Err(e) = fs::rename(&tmp, &destino) {
        let _ = fs::remove_file(&tmp);
        return Err(e.into());
    }
    Ok(destino)
}

/// Apaga os `.mp4.parcial` que um corte de luz ou uma falha deixou a meio (chamar no
/// arranque, antes de gravar).
pub fn limpar_parciais(dir: &Path) {
    let Ok(entradas) = fs::read_dir(dir) else {
        return;
    };
    for e in entradas.flatten() {
        let Ok(nome) = e.file_name().into_string() else {
            continue;
        };
        if let Some(base) = nome.strip_suffix(".parcial")
            && e_ficheiro_valido(base)
        {
            let _ = fs::remove_file(e.path());
        }
    }
}

/// Apaga um clip da pasta. Só aceita nomes nossos (nunca outro ficheiro nem outra pasta).
pub fn apagar(dir: &Path, nome: &str) -> Result<(), ErroPasta> {
    if !e_ficheiro_valido(nome) {
        return Err(ErroPasta::ClipInvalido);
    }
    fs::remove_file(dir.join(nome))?;
    // A reserva na cloud e o dono guardados ao lado (se houver) já não servem.
    let _ = fs::remove_file(dir.join(format!("{nome}.reserva")));
    let _ = fs::remove_file(dir.join(format!("{nome}.dono")));
    Ok(())
}

/// Guarda de quem é o clip (o id da conta ligada quando foi gravado). Num PC partilhado, um
/// clip só se envia para a conta de quem o gravou.
pub fn marcar_dono(clip: &Path, piloto: &str) -> Result<(), ErroPasta> {
    if !crate::nome::e_uuid(piloto) {
        return Err(ErroPasta::ClipInvalido);
    }
    let mut destino = clip.as_os_str().to_owned();
    destino.push(".dono");
    fs::write(PathBuf::from(destino), piloto)?;
    Ok(())
}

/// O clip é deste piloto? Sem dono guardado (gravado sem conta ligada) não é de ninguém: fica
/// no PC.
pub fn e_do_piloto(dir: &Path, nome: &str, piloto: &str) -> bool {
    e_ficheiro_valido(nome)
        && fs::read_to_string(dir.join(format!("{nome}.dono"))).is_ok_and(|d| d.trim() == piloto)
}
