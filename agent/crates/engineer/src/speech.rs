//! Das frases do engenheiro para os pedaços de voz gravados (passo 7).
//!
//! O engenheiro escreve frases curtas com números ("Curva 1: estás a travar na placa dos
//! 100. Trava nos 50."). A voz não as lê com um TTS genérico: junta pedaços gravados da
//! biblioteca (`agent/voice/<língua>/`), cada um com um id que é o mesmo em todas as
//! línguas (`corner.1`, `brake.current.100`, `brake.target.50`). Este módulo converte a
//! frase nesses ids. Se alguma parte não tiver pedaço conhecido, devolve `None` e a voz
//! diz a frase inteira com a voz gerada na hora (nunca meia frase gravada e meia gerada).

/// Ids dos pedaços de voz que dizem esta frase, ou `None` se não for uma frase conhecida.
pub fn pieces(text: &str) -> Option<Vec<String>> {
    let text = text.trim();
    let (head, rest) = corner_prefix(text)?;
    let mut out = vec![head];
    out.extend(corner_body(rest)?);
    Some(out)
}

/// "Curva 3: …" → `corner.3`; "A seguir, curva 3: …" → `corner.next.3`.
fn corner_prefix(text: &str) -> Option<(String, &str)> {
    let (kind, after) = if let Some(r) = text.strip_prefix("A seguir, curva ") {
        ("corner.next.", r)
    } else {
        ("corner.", text.strip_prefix("Curva ")?)
    };
    let (n, rest) = after.split_once(": ").or_else(|| after.split_once(':'))?;
    let n = number(n)?;
    Some((format!("{kind}{n}"), rest.trim()))
}

fn number(s: &str) -> Option<u32> {
    let s = s.trim();
    (!s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
        .then(|| s.parse().ok())
        .flatten()
}

/// Lê "<prefixo><número><sufixo>" e devolve o número.
fn between(s: &str, prefix: &str, suffix: &str) -> Option<u32> {
    number(s.strip_prefix(prefix)?.strip_suffix(suffix)?)
}

/// Ordinal da mudança ("3.ª") → 3.
fn gear(s: &str) -> Option<u32> {
    number(s.strip_suffix(".ª")?)
}

fn corner_body(rest: &str) -> Option<Vec<String>> {
    let one = |id: String| Some(vec![id]);
    if rest == "perdes tempo aqui, segue a linha da referência." {
        return one("corner.lose_time".into());
    }
    // Duas frases: placa onde travou + placa onde travar.
    for (start, id) in [
        ("estás a travar na placa dos ", "brake.current"),
        ("da última vez travaste na placa dos ", "brake.last"),
    ] {
        if let Some((a, b)) = rest.split_once(". Trava nos ")
            && let Some(a) = a.strip_prefix(start).and_then(number)
            && let Some(b) = b.strip_suffix('.').and_then(number)
        {
            return Some(vec![format!("{id}.{a}"), format!("brake.target.{b}")]);
        }
    }
    if let Some((x, b)) = rest.split_once(" metros mais tarde, perto da placa dos ")
        && let Some(x) = x.strip_prefix("trava ").and_then(number)
        && let Some(b) = b.strip_suffix('.').and_then(number)
    {
        return Some(vec![format!("brake.later.{x}"), format!("brake.near.{b}")]);
    }
    if let Some(x) = between(rest, "trava ", " metros mais tarde.") {
        return one(format!("brake.later.{x}"));
    }
    if let Some(x) = between(rest, "trava ", " metros mais cedo.") {
        return one(format!("brake.earlier.{x}"));
    }
    if let Some(x) = between(rest, "acelera a fundo ", " metros mais cedo.") {
        return one(format!("throttle.earlier.{x}"));
    }
    if let Some((t, m)) = rest.split_once(" km/h no meio em vez de ")
        && let Some(t) = t.strip_prefix("leva mais velocidade, ").and_then(number)
        && let Some(m) = m.strip_suffix('.').and_then(number)
    {
        return Some(vec![
            format!("speed.carry.{t}"),
            format!("speed.insteadof.{m}"),
        ]);
    }
    if let Some(g) = rest
        .strip_prefix("faz a curva em ")
        .and_then(|g| g.strip_suffix('.'))
        .and_then(gear)
    {
        return one(format!("gear.do.{g}"));
    }
    brief(rest)
}

/// Briefing: "trava nos 100, em 3.ª, 125 km/h no meio." (a placa e a mudança são opcionais).
fn brief(rest: &str) -> Option<Vec<String>> {
    let body = rest.strip_suffix(" km/h no meio.")?;
    let mut parts: Vec<&str> = body.split(", ").collect();
    let speed = number(parts.pop()?)?;
    let mut out = Vec::new();
    for p in parts {
        if let Some(b) = p.strip_prefix("trava nos ").and_then(number) {
            out.push(format!("brief.brake.{b}"));
        } else if let Some(m) = between(p, "trava a ", " metros") {
            out.push(format!("brief.brake.m.{m}"));
        } else {
            let g = p.strip_prefix("em ").and_then(gear)?;
            out.push(format!("gear.brief.{g}"));
        }
    }
    out.push(format!("speed.apex.{speed}"));
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(text: &str) -> Vec<String> {
        pieces(text).unwrap_or_else(|| panic!("sem pedaços: {text}"))
    }

    #[test]
    fn braking_with_boards() {
        assert_eq!(
            p("Curva 1: estás a travar na placa dos 100. Trava nos 50."),
            ["corner.1", "brake.current.100", "brake.target.50"]
        );
        assert_eq!(
            p("A seguir, curva 4: da última vez travaste na placa dos 150. Trava nos 100."),
            ["corner.next.4", "brake.last.150", "brake.target.100"]
        );
        assert_eq!(
            p("Curva 9: trava 20 metros mais tarde, perto da placa dos 100."),
            ["corner.9", "brake.later.20", "brake.near.100"]
        );
        assert_eq!(
            p("Curva 2: trava 15 metros mais cedo."),
            ["corner.2", "brake.earlier.15"]
        );
    }

    #[test]
    fn speed_throttle_gear_and_line() {
        assert_eq!(
            p("Curva 7: leva mais velocidade, 125 km/h no meio em vez de 110."),
            ["corner.7", "speed.carry.125", "speed.insteadof.110"]
        );
        assert_eq!(
            p("Curva 3: acelera a fundo 15 metros mais cedo."),
            ["corner.3", "throttle.earlier.15"]
        );
        assert_eq!(
            p("Curva 12: faz a curva em 3.ª."),
            ["corner.12", "gear.do.3"]
        );
        assert_eq!(
            p("Curva 5: perdes tempo aqui, segue a linha da referência."),
            ["corner.5", "corner.lose_time"]
        );
    }

    #[test]
    fn briefings() {
        assert_eq!(
            p("Curva 1: trava nos 50, em 2.ª, 90 km/h no meio."),
            [
                "corner.1",
                "brief.brake.50",
                "gear.brief.2",
                "speed.apex.90"
            ]
        );
        assert_eq!(
            p("Curva 6: em 7.ª, 245 km/h no meio."),
            ["corner.6", "gear.brief.7", "speed.apex.245"]
        );
        assert_eq!(
            p("Curva 6: 245 km/h no meio."),
            ["corner.6", "speed.apex.245"]
        );
        assert_eq!(
            p("Curva 2: trava a 20 metros, em 4.ª, 160 km/h no meio."),
            [
                "corner.2",
                "brief.brake.m.20",
                "gear.brief.4",
                "speed.apex.160"
            ]
        );
    }

    /// Todas as frases que o engenheiro gera hoje (curvas, antes da curva e briefings) têm
    /// pedaços: nenhuma cai na voz gerada na hora por falta de padrão.
    #[test]
    fn every_engineer_phrase_maps_to_pieces() {
        use crate::testlaps::{make_lap, track};
        use crate::{compare, corner_brief, detect_corners};
        let reference = make_lap(1, &track());
        let corners = detect_corners(&reference);
        assert!(!corners.is_empty());
        let mut texts = Vec::new();
        for c in &corners {
            texts.push(corner_brief(c));
        }
        type Variant = Box<dyn Fn(&mut crate::testlaps::Spec)>;
        let variants: Vec<Variant> = vec![
            Box::new(|s| s.decel = 22.0),
            Box::new(|s| s.decel = 60.0),
            Box::new(|s| s.vmin_kmh -= 17.0),
            Box::new(|s| s.accel *= 0.5),
            Box::new(|s| s.gear += 1),
            Box::new(|s| {
                s.decel = 30.0;
                s.vmin_kmh -= 9.0;
            }),
        ];
        for (i, v) in variants.iter().enumerate() {
            for k in 0..track().len() {
                let mut t = track();
                v(&mut t[k]);
                let lap = make_lap(2, &t);
                for a in compare(&lap, &reference, &corners, 0.0) {
                    texts.extend(a.messages.iter().cloned());
                    texts.extend(crate::live::before_phrase(a).messages);
                }
            }
            assert!(texts.len() > i, "a variante {i} gerou frases");
        }
        let missing: Vec<&String> = texts.iter().filter(|t| pieces(t).is_none()).collect();
        assert!(missing.is_empty(), "frases sem pedaços: {missing:#?}");
        assert!(texts.len() > 20, "{texts:?}");
    }

    #[test]
    fn unknown_phrases_have_no_pieces() {
        for t in [
            "",
            "Olá.",
            "Curva x: trava nos 50.",
            "Curva 1: trava nos -50, 90 km/h no meio.",
            "Curva 1: estás a travar na placa dos 100. Trava já.",
            "Curva 1: algo novo que ainda não foi gravado.",
        ] {
            assert_eq!(pieces(t), None, "{t}");
        }
    }
}
