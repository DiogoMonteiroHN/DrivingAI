//! Volta-alvo em pista (passo 3.6 parte 2; PLANO §4.6): a volta-alvo adaptável do site
//! ("O meu estilo") dita ao sair das boxes e o aviso quando o piloto a bate. Só pedaços
//! gravados: `target.today` seguido do tempo em `time.*` (já gravados nas 4 línguas) e
//! `target.beaten`.
//!
//! ⚠️ Quando dizer (a afinar com voltas reais): ao sair das boxes na primeira vez de cada
//! sessão e condição, nunca em corrida; "Bateste a volta-alvo." na primeira volta válida da
//! sessão mais rápida do que o alvo.

/// O início da frase da volta-alvo (pedaço `target.today`).
pub const TODAY: &str = "Volta-alvo para hoje:";
/// Bateu a volta-alvo (pedaço `target.beaten`).
pub const BEATEN: &str = "Bateste a volta-alvo.";

/// Frases inteiras gravadas como um só pedaço.
pub const PHRASES: [(&str, &str); 1] = [(BEATEN, "target.beaten")];

/// Até onde se sabe dizer o tempo com os pedaços gravados (`time.min.1` a `time.min.9`).
const MAX_MS: u32 = 10 * 60 * 1000 - 1;

/// "Volta-alvo para hoje: 1:23,456." (o texto da rádio; a voz diz os pedaços de
/// [`pieces`]). `None` se o tempo não se puder dizer com o que está gravado.
pub fn target_call(alvo_ms: u32) -> Option<String> {
    if alvo_ms == 0 || alvo_ms > MAX_MS {
        return None;
    }
    let (min, resto) = (alvo_ms / 60_000, alvo_ms % 60_000);
    let (seg, mil) = (resto / 1000, resto % 1000);
    Some(if min == 0 {
        format!("{TODAY} {seg},{mil:03}.")
    } else {
        format!("{TODAY} {min}:{seg:02},{mil:03}.")
    })
}

/// Os pedaços de "Volta-alvo para hoje: 1:23,456.": `target.today`, `time.min.1`,
/// `time.sec.23`, `time.dig.4`, `time.dig.5`, `time.end.6` (sem minutos abaixo de 1 min).
pub fn pieces(text: &str) -> Option<Vec<String>> {
    let tempo = text
        .strip_prefix(TODAY)?
        .strip_prefix(' ')?
        .strip_suffix('.')?;
    let (antes, mil) = tempo.split_once(',')?;
    let (min, seg) = match antes.split_once(':') {
        Some((m, s)) => (m.parse::<u32>().ok().filter(|m| (1..=9).contains(m))?, s),
        None => (0, antes),
    };
    let seg_ok = if min > 0 {
        seg.len() == 2
    } else {
        (1..=2).contains(&seg.len())
    };
    let seg = seg.parse::<u32>().ok().filter(|&s| s < 60 && seg_ok)?;
    let d: Vec<u32> = mil.chars().map(|c| c.to_digit(10)).collect::<Option<_>>()?;
    if d.len() != 3 {
        return None;
    }
    let mut out = vec!["target.today".to_string()];
    if min > 0 {
        out.push(format!("time.min.{min}"));
    }
    out.push(format!("time.sec.{seg}"));
    out.push(format!("time.dig.{}", d[0]));
    out.push(format!("time.dig.{}", d[1]));
    out.push(format!("time.end.{}", d[2]));
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_target_is_said_with_recorded_time_pieces() {
        let t = target_call(83_456).unwrap();
        assert_eq!(t, "Volta-alvo para hoje: 1:23,456.");
        assert_eq!(
            pieces(&t).unwrap(),
            [
                "target.today",
                "time.min.1",
                "time.sec.23",
                "time.dig.4",
                "time.dig.5",
                "time.end.6"
            ]
        );
        assert_eq!(
            target_call(90_005).as_deref(),
            Some("Volta-alvo para hoje: 1:30,005.")
        );
        assert_eq!(
            pieces("Volta-alvo para hoje: 1:30,005.").unwrap()[2..],
            ["time.sec.30", "time.dig.0", "time.dig.0", "time.end.5"]
        );
        // Menos de um minuto: sem minutos.
        let curto = target_call(59_999).unwrap();
        assert_eq!(curto, "Volta-alvo para hoje: 59,999.");
        assert_eq!(
            pieces(&curto).unwrap()[..2],
            ["target.today", "time.sec.59"]
        );
        // Dez minutos ou mais (sem pedaço gravado) ou zero: não se diz.
        assert_eq!(target_call(600_000), None);
        assert_eq!(target_call(0), None);
        assert!(target_call(599_999).is_some());
    }

    #[test]
    fn strange_text_has_no_pieces() {
        for t in [
            "Volta-alvo para hoje: 1:23,45.",
            "Volta-alvo para hoje: 1:3,456.",
            "Volta-alvo para hoje: 10:23,456.",
            "Volta-alvo para hoje: 1:60,000.",
            "Volta-alvo para hoje 1:23,456.",
            "Volta-alvo para hoje: 1:23,4a6.",
            "Volta-alvo para hoje: 1:23,456",
        ] {
            assert_eq!(pieces(t), None, "{t}");
        }
    }
}
