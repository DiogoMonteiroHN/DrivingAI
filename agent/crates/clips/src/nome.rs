//! Nomes dos clips: o ficheiro no PC e o caminho na cloud.
//!
//! No PC: `AAAAMMDD-HHMMSS-<momento>.mp4` (hora UTC; só letras, números e `-`). Na cloud:
//! `<id do piloto>/<id do clip>.mp4`, o formato que a regra do Storage aceita (pasta do
//! próprio, nada mais).

use crate::TipoMomento;

/// Nome do ficheiro no PC para um clip feito em `unix_s` (segundos desde 1970, UTC).
pub fn ficheiro(unix_s: u64, tipo: TipoMomento) -> String {
    let (a, m, d) = civil(unix_s / 86_400);
    let s = unix_s % 86_400;
    format!(
        "{a:04}{m:02}{d:02}-{:02}{:02}{:02}-{}.mp4",
        s / 3600,
        s / 60 % 60,
        s % 60,
        tipo.slug()
    )
}

/// O nome é um dos nossos (para nunca enviar nem apagar outro ficheiro da pasta)?
pub fn e_ficheiro_valido(nome: &str) -> bool {
    let Some(base) = nome.strip_suffix(".mp4") else {
        return false;
    };
    let b = base.as_bytes();
    // AAAAMMDD-HHMMSS-<slug>
    if b.len() < 17 || b[8] != b'-' || b[15] != b'-' {
        return false;
    }
    if !b[..8].iter().chain(&b[9..15]).all(u8::is_ascii_digit) {
        return false;
    }
    let slug = &base[16..];
    [
        TipoMomento::VoltaRecorde,
        TipoMomento::MelhorCurva,
        TipoMomento::DesafioSemanal,
    ]
    .iter()
    .any(|t| t.slug() == slug)
}

/// O momento de um nome de ficheiro nosso.
pub fn tipo_do_ficheiro(nome: &str) -> Option<TipoMomento> {
    if !e_ficheiro_valido(nome) {
        return None;
    }
    let slug = &nome[16..nome.len() - 4];
    [
        TipoMomento::VoltaRecorde,
        TipoMomento::MelhorCurva,
        TipoMomento::DesafioSemanal,
    ]
    .into_iter()
    .find(|t| t.slug() == slug)
}

/// Quando foi gravado um clip nosso, em RFC 3339 UTC (`2026-12-21T14:05:09Z`), lido do
/// nome do ficheiro.
pub fn gravado_em(nome: &str) -> Option<String> {
    if !e_ficheiro_valido(nome) {
        return None;
    }
    let b = &nome[..15];
    Some(format!(
        "{}-{}-{}T{}:{}:{}Z",
        &b[0..4],
        &b[4..6],
        &b[6..8],
        &b[9..11],
        &b[11..13],
        &b[13..15]
    ))
}

/// Um UUID em texto (minúsculas, com hífenes), como o Supabase os dá.
pub fn e_uuid(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() == 36
        && b.iter().enumerate().all(|(i, c)| match i {
            8 | 13 | 18 | 23 => *c == b'-',
            _ => c.is_ascii_digit() || (b'a'..=b'f').contains(c),
        })
}

/// Caminho do clip na cloud (bucket `clips`): `<piloto>/<clip>.mp4`. `None` se algum dos
/// ids não for um UUID (nunca se monta um caminho com texto qualquer).
pub fn caminho_cloud(piloto: &str, clip: &str) -> Option<String> {
    (e_uuid(piloto) && e_uuid(clip)).then(|| format!("{piloto}/{clip}.mp4"))
}

/// Dias desde 1970-01-01 → (ano, mês, dia), calendário gregoriano (algoritmo de H. Hinnant).
fn civil(dias: u64) -> (u64, u64, u64) {
    let z = dias + 719_468;
    let era = z / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let a = yoe + era * 400 + u64::from(m <= 2);
    (a, m, d)
}
