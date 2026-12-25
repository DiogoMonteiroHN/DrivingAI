//! Do texto mostrado ao que a voz gerada na hora diz (ElevenLabs ou a voz do Windows).
//!
//! O ecrã mostra as milésimas ("1 minuto e 35,306 segundos"); a voz diz os tempos como na
//! rádio, por extenso e às décimas ("um minuto e trinta e cinco vírgula três"). Medido em
//! dezembro de 2026 com o modelo da ElevenLabs em uso (`eleven_turbo_v2_5`, que não prepara os
//! números): com algarismos, as três voltas do resumo saíram mal em pt-PT e es-ES (gaguejadas ou
//! sem as decimais, também com "35,3"); por extenso e às décimas saíram certas nas 4 línguas.
//!
//! As palavras são as dos pedaços gravados (`time.*`), e o arredondamento é sempre o de
//! [`decimas`]: a voz gerada e a gravada dizem o mesmo tempo. O servidor (função `voz`,
//! `supabase/functions/voz/falado.ts`) põe por palavras, com o valor exato, os números que
//! lhe chegam em algarismos (o debrief do site, versões antigas da app) e não muda os tempos
//! que já vão por extenso: provado com os exemplos de `docs/localizacao/tempos-ditos.json`.

use crate::lingua::Lingua::{self, EnGb, EsEs, PtBr, PtPt};

/// Milissegundos em décimas, à mais próxima (35 306 → 353; 59 960 → 600, um minuto certo).
pub fn decimas(ms: u32) -> u32 {
    ms.saturating_add(50) / 100
}

/// O texto como a voz o deve dizer: tempos de volta, segundos e outras decimais por extenso;
/// o resto fica igual (os números inteiros saem bem em algarismos).
pub fn para_voz(texto: &str, l: Lingua) -> String {
    let mut out = String::with_capacity(texto.len() + 48);
    let mut resto = texto;
    let mut antes = ' ';
    while let Some(c) = resto.chars().next() {
        let comeca =
            c.is_ascii_digit() && !antes.is_alphanumeric() && !matches!(antes, '.' | ',' | ':');
        let n = match numero(resto, l).filter(|_| comeca) {
            Some((dito, n)) => {
                // "unos 0,2 segundos" → "cerca de dos décimas" (sem tropeçar no género).
                if l == EsEs && out.ends_with(" unos ") {
                    out.truncate(out.len() - "unos ".len());
                    out.push_str("cerca de ");
                }
                out.push_str(&dito);
                n
            }
            None => {
                out.push(c);
                c.len_utf8()
            }
        };
        antes = resto[..n].chars().next_back().unwrap_or(' ');
        resto = &resto[n..];
    }
    out
}

/// O número no início de `s` por extenso e quantos bytes ocupa, ou `None` se fica como está.
fn numero(s: &str, l: Lingua) -> Option<(String, usize)> {
    let (a, r) = inteiro(s)?;
    let usados = |r: &str| s.len() - r.len();
    // "1:35,306"
    if let Some(r) = r.strip_prefix(':') {
        let (ms, r) = segundos(r, ',').or_else(|| segundos(r, '.'))?;
        let dois = s
            .as_bytes()
            .get(s.find(':')? + 2)
            .is_some_and(u8::is_ascii_digit);
        return (dois && ms < 60_000 && a < 60).then(|| (volta(a * 60_000 + ms, l), usados(r)));
    }
    // "1 minuto e 35,306 segundos", "1 minute 35.306"
    let minutos = [
        " minuto e ",
        " minutos e ",
        " minuto y ",
        " minutos y ",
        " minute ",
        " minutes ",
    ];
    if let Some((ms, r)) = minutos
        .iter()
        .find_map(|m| segundos(r.strip_prefix(m)?, l.decimal()))
        && ms < 60_000
        && a < 60
    {
        return Some((
            volta(a * 60_000 + ms, l),
            usados(sem_unidade(r).unwrap_or(r)),
        ));
    }
    // "58,031 segundos", "0,5 segundos"
    let (ms, r) = segundos(s, l.decimal())?;
    if let Some(r) = sem_unidade(r) {
        let dito = if decimas(ms) < 100 {
            diferenca(ms, l)
        } else {
            match volta(ms, l) {
                v if decimas(ms) >= 600 => v,
                v if l == EnGb => v + " seconds",
                v => v + " segundos",
            }
        };
        return Some((dito, usados(r)));
    }
    let casas = usados(r) - (s.find(l.decimal())? + 1);
    match casas {
        // Milésimas sem unidade: um tempo de volta ("58,031").
        3 => return Some((volta(ms, l), usados(r))),
        // Outras decimais: "2,3 por cento", "1,4 voltas".
        1 if a <= 99 => {}
        _ => return None,
    }
    let femin = r.starts_with(" voltas") || r.starts_with(" vueltas");
    let palavra = |n: u32| {
        if femin { feminino(n, l) } else { extenso(n, l) }
    };
    Some((
        format!("{} {} {}", palavra(a), virgula(l), palavra(ms / 100 % 10)),
        usados(r),
    ))
}

/// Um inteiro de 1 a 3 algarismos no início de `s`.
fn inteiro(s: &str) -> Option<(u32, &str)> {
    let n = s.bytes().take_while(u8::is_ascii_digit).count();
    (1..=3)
        .contains(&n)
        .then(|| Some((s[..n].parse().ok()?, &s[n..])))?
}

/// "35,306" → 35 306 ms: segundos com 1 a 3 casas e nada colado a seguir.
fn segundos(s: &str, decimal: char) -> Option<(u32, &str)> {
    let (seg, r) = inteiro(s)?;
    let r = r.strip_prefix(decimal)?;
    let (frac, depois) = inteiro(r)?;
    let casas = r.len() - depois.len();
    let mut seguintes = depois.chars();
    let colado = match seguintes.next() {
        Some(c) if c.is_alphanumeric() => true,
        // "1.234.567" não é um tempo; "35,306." é o fim da frase.
        Some('.' | ',' | ':') => seguintes.next().is_some_and(|c| c.is_ascii_digit()),
        _ => false,
    };
    (!colado).then(|| (seg * 1000 + frac * 10u32.pow(3 - casas as u32), depois))
}

/// O que vem depois de " segundos" (ou " seconds"), se `s` começar assim.
fn sem_unidade(s: &str) -> Option<&str> {
    s.strip_prefix(" segundos")
        .or_else(|| s.strip_prefix(" seconds"))
        .filter(|r| !r.starts_with(char::is_alphanumeric))
}

/// Tempo de volta: "um minuto e trinta e cinco vírgula três", "cinquenta e oito vírgula zero".
fn volta(ms: u32, l: Lingua) -> String {
    let d = decimas(ms);
    let (min, s, d) = (d / 600, d % 600 / 10, d % 10);
    let resto = format!("{} {} {}", extenso(s, l), virgula(l), extenso(d, l));
    match (l, min) {
        (_, 0) => resto,
        (EnGb, 1) => format!("one minute {resto}"),
        (EnGb, n) => format!("{} minutes {resto}", extenso(n, l)),
        (EsEs, 1) => format!("un minuto y {resto}"),
        (EsEs, n) => format!("{} minutos y {resto}", extenso(n, l)),
        (_, 1) => format!("um minuto e {resto}"),
        (_, n) => format!("{} minutos e {resto}", extenso(n, l)),
    }
}

/// Diferença de menos de 10 s, como nas frases gravadas: "cinco décimas", "um segundo e duas
/// décimas", "one point two seconds".
fn diferenca(ms: u32, l: Lingua) -> String {
    let t = decimas(ms);
    let (s, d) = (t / 10, t % 10);
    let segs = match (l, s) {
        (EnGb, 1) => "one second".to_string(),
        (EnGb, _) => format!("{} seconds", extenso(s, l)),
        (EsEs, 1) => "un segundo".to_string(),
        (_, 1) => "um segundo".to_string(),
        _ => format!("{} segundos", extenso(s, l)),
    };
    if d == 0 {
        return segs;
    }
    let nome = match (l, d) {
        (PtPt | EsEs, 1) => "décima",
        (PtPt | EsEs, _) => "décimas",
        (PtBr, 1) => "décimo",
        (PtBr, _) => "décimos",
        (EnGb, 1) => "tenth",
        (EnGb, _) => "tenths",
    };
    let d = match l {
        PtPt | EsEs => feminino(d, l),
        PtBr | EnGb => extenso(d, l),
    };
    match (l, s) {
        (_, 0) => format!("{d} {nome}"),
        (EnGb, _) => format!("{} point {d} seconds", extenso(s, l)),
        (EsEs, _) => format!("{segs} y {d} {nome}"),
        _ => format!("{segs} e {d} {nome}"),
    }
}

fn virgula(l: Lingua) -> &'static str {
    match l {
        PtPt | PtBr => "vírgula",
        EsEs => "coma",
        EnGb => "point",
    }
}

pub(crate) fn feminino(n: u32, l: Lingua) -> String {
    let m = extenso(n, l);
    let troca = |de: &str, para: &str| m.strip_suffix(de).map(|r| format!("{r}{para}"));
    match l {
        PtPt | PtBr => troca("um", "uma").or_else(|| troca("dois", "duas")),
        EsEs => troca("uno", "una"),
        EnGb => None,
    }
    .unwrap_or(m)
}

/// Número por extenso, de 0 a 99, como no catálogo das vozes (`scripts/voz/numeros.py`).
pub(crate) fn extenso(n: u32, l: Lingua) -> String {
    const PT: [&str; 20] = [
        "zero",
        "um",
        "dois",
        "três",
        "quatro",
        "cinco",
        "seis",
        "sete",
        "oito",
        "nove",
        "dez",
        "onze",
        "doze",
        "treze",
        "catorze",
        "quinze",
        "dezasseis",
        "dezassete",
        "dezoito",
        "dezanove",
    ];
    const ES: [&str; 30] = [
        "cero",
        "uno",
        "dos",
        "tres",
        "cuatro",
        "cinco",
        "seis",
        "siete",
        "ocho",
        "nueve",
        "diez",
        "once",
        "doce",
        "trece",
        "catorce",
        "quince",
        "dieciséis",
        "diecisiete",
        "dieciocho",
        "diecinueve",
        "veinte",
        "veintiuno",
        "veintidós",
        "veintitrés",
        "veinticuatro",
        "veinticinco",
        "veintiséis",
        "veintisiete",
        "veintiocho",
        "veintinueve",
    ];
    const EN: [&str; 20] = [
        "zero",
        "one",
        "two",
        "three",
        "four",
        "five",
        "six",
        "seven",
        "eight",
        "nine",
        "ten",
        "eleven",
        "twelve",
        "thirteen",
        "fourteen",
        "fifteen",
        "sixteen",
        "seventeen",
        "eighteen",
        "nineteen",
    ];
    const PT_DEZENAS: [&str; 8] = [
        "vinte",
        "trinta",
        "quarenta",
        "cinquenta",
        "sessenta",
        "setenta",
        "oitenta",
        "noventa",
    ];
    const ES_DEZENAS: [&str; 8] = [
        "veinte",
        "treinta",
        "cuarenta",
        "cincuenta",
        "sesenta",
        "setenta",
        "ochenta",
        "noventa",
    ];
    const EN_DEZENAS: [&str; 8] = [
        "twenty", "thirty", "forty", "fifty", "sixty", "seventy", "eighty", "ninety",
    ];
    let (simples, dezenas, liga): (&[&str], _, _) = match l {
        PtPt | PtBr => (&PT, PT_DEZENAS, " e "),
        EsEs => (&ES, ES_DEZENAS, " y "),
        EnGb => (&EN, EN_DEZENAS, "-"),
    };
    match (l, n) {
        (PtBr, 14) => return "quatorze".into(),
        (PtBr, 16) => return "dezesseis".into(),
        (PtBr, 17) => return "dezessete".into(),
        (PtBr, 19) => return "dezenove".into(),
        _ => {}
    }
    let i = n as usize;
    if let Some(p) = simples.get(i) {
        return (*p).to_string();
    }
    let Some(dezena) = dezenas.get((i / 10).wrapping_sub(2)) else {
        return n.to_string();
    };
    match i % 10 {
        0 => (*dezena).to_string(),
        u => format!("{dezena}{liga}{}", simples[u]),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LINGUAS: [Lingua; 4] = [PtPt, PtBr, EsEs, EnGb];

    /// Os textos dos pedaços gravados de uma língua (id → texto).
    fn gravados(l: Lingua) -> serde_json::Value {
        let voz = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../voice");
        serde_json::from_str(
            &std::fs::read_to_string(voz.join(l.code()).join("manifest.json")).unwrap(),
        )
        .unwrap()
    }

    /// Os exemplos que a função `voz` também usa (`supabase/functions/voz/falado.test.ts`), para
    /// provar que o servidor não muda os tempos que a app já manda por extenso.
    #[test]
    fn what_the_app_sends_to_the_generated_voice() {
        let casos: serde_json::Value = serde_json::from_str(include_str!(
            "../../../../docs/localizacao/tempos-ditos.json"
        ))
        .unwrap();
        let mut n = 0;
        for l in LINGUAS {
            for c in casos["app"][l.code()].as_array().unwrap() {
                let (texto, dito) = (c[0].as_str().unwrap(), c[1].as_str().unwrap());
                assert_eq!(para_voz(texto, l), dito, "{l:?}: {texto}");
                // Já por extenso: passar outra vez não muda nada.
                assert_eq!(para_voz(dito, l), dito, "{l:?}: {dito}");
                n += 1;
            }
        }
        assert!(n >= 40, "{n} casos");
    }

    #[test]
    fn the_same_words_as_the_recorded_pieces() {
        for l in LINGUAS {
            let g = gravados(l);
            let texto = |id: String| g["frases"][&id]["texto"].as_str().unwrap().to_string();
            for n in 0..60 {
                let dito = format!("{} {}", extenso(n, l), virgula(l));
                assert_eq!(texto(format!("time.sec.{n}")), dito);
            }
            for n in 0..10 {
                assert_eq!(
                    texto(format!("time.end.{n}")),
                    format!("{}.", extenso(n, l))
                );
            }
            for t in 1..=30 {
                // "um segundo e quatro décimas." (duelo com o colega)
                let dito = texto(format!("duel.gain.{t}"));
                let voz = diferenca(t * 100, l);
                assert!(dito.starts_with(&voz), "{l:?} {t}: {dito} / {voz}");
            }
        }
    }

    #[test]
    fn every_time_is_said_and_never_with_ten_tenths_or_sixty_seconds() {
        for l in LINGUAS {
            let dez = format!("{} {}", virgula(l), extenso(10, l));
            let sessenta = extenso(60, l);
            for ms in (50_000..=130_000).step_by(7).chain(59_900..60_100) {
                let dito = para_voz(&crate::spoken_time_in(ms, l), l);
                assert!(!dito.contains(|c: char| c.is_ascii_digit()), "{ms}: {dito}");
                assert!(!dito.ends_with(&dez) && !dito.contains(&sessenta), "{dito}");
            }
        }
    }

    #[test]
    fn other_numbers_and_odd_text_stay_as_they_are() {
        for t in [
            "Sessão terminada: 5 voltas, 3 contam para a melhor volta.",
            "Curva 9: trava 20 metros mais tarde, perto da placa dos 100.",
            "F1 25, versão 0.2.1, 1.234,5678 e 12:75,300 e 1:2,300.",
            "7",
            "7,",
            "7:",
            "1 minuto e",
            "1 minuto e 5",
            "3,14",
            "123,4 km",
            "",
        ] {
            assert_eq!(para_voz(t, PtPt), t);
        }
        // Em inglês a vírgula não é decimal.
        assert_eq!(para_voz("1,5 seconds", EnGb), "1,5 seconds");
    }
}
