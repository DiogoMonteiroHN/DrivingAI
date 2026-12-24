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

/// Até onde se sabe dizer o tempo com os pedaços gravados (`time.min.1` a `time.min.9`):
/// 9:59,949, que às décimas ainda é 9:59,9.
pub(crate) const MAX_MS: u32 = 10 * 60 * 1000 - 51;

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
/// `time.sec.23`, `time.end.5` (sem minutos abaixo de 1 min). O ecrã mostra as milésimas; a
/// voz diz só a décima mais próxima, como na rádio: com os três algarismos soltos, o fim do
/// tempo eram três colagens seguidas e não se percebia.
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
    let ms = (min * 60 + seg) * 1000 + d[0] * 100 + d[1] * 10 + d[2];
    if ms > MAX_MS {
        return None;
    }
    // Depois de arredondar: 1:59,960 são 2 minutos e 0,0.
    let t = crate::para_voz::decimas(ms);
    let mut out = vec!["target.today".to_string()];
    if t >= 600 {
        out.push(format!("time.min.{}", t / 600));
    }
    out.push(format!("time.sec.{}", t % 600 / 10));
    out.push(format!("time.end.{}", t % 10));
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
            ["target.today", "time.min.1", "time.sec.23", "time.end.5"]
        );
        assert_eq!(
            target_call(90_005).as_deref(),
            Some("Volta-alvo para hoje: 1:30,005.")
        );
        assert_eq!(
            pieces("Volta-alvo para hoje: 1:30,005.").unwrap()[2..],
            ["time.sec.30", "time.end.0"]
        );
        // Menos de um minuto: sem minutos.
        let curto = target_call(59_999).unwrap();
        assert_eq!(curto, "Volta-alvo para hoje: 59,999.");
        assert_eq!(
            pieces("Volta-alvo para hoje: 58,949.").unwrap(),
            ["target.today", "time.sec.58", "time.end.9"]
        );
        // Às décimas passa para o minuto seguinte: nunca "59 vírgula dez" nem "60".
        assert_eq!(
            pieces(&curto).unwrap(),
            ["target.today", "time.min.1", "time.sec.0", "time.end.0"]
        );
        assert_eq!(
            pieces("Volta-alvo para hoje: 1:23,950.").unwrap()[1..],
            ["time.min.1", "time.sec.24", "time.end.0"]
        );
        // Dez minutos ou mais (sem pedaço gravado) ou zero: não se diz.
        assert_eq!(target_call(600_000), None);
        assert_eq!(target_call(0), None);
        assert!(pieces(&target_call(599_949).unwrap()).is_some());
        // 9:59,950 já são dez minutos às décimas.
        assert_eq!(target_call(599_950), None);
        assert_eq!(pieces("Volta-alvo para hoje: 9:59,950."), None);
    }

    /// Em cada língua: o ecrã fica com as milésimas, os pedaços gravados dizem a décima, e a
    /// voz gerada (se faltar um pedaço) diz as mesmas palavras que os pedaços.
    #[test]
    fn screen_recorded_voice_and_generated_voice_agree_in_every_language() {
        let voz = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../voice");
        for (l, mostrado) in [
            (crate::Lingua::PtPt, "Volta-alvo para hoje: 1:23,456."),
            (crate::Lingua::PtBr, "Volta-alvo para hoje: 1:23,456."),
            (crate::Lingua::EsEs, "Vuelta objetivo para hoy: 1:23,456."),
            (crate::Lingua::EnGb, "Target lap for today: 1:23.456."),
        ] {
            let m = std::fs::read_to_string(voz.join(l.code()).join("manifest.json")).unwrap();
            let m: serde_json::Value = serde_json::from_str(&m).unwrap();
            let get = |id: &str| m["frases"][id]["texto"].as_str().map(str::to_string);
            let no_ecra = |t: &str| crate::speech::advice_in(t, l, false, &get).expect("gravado");
            assert_eq!(no_ecra("Volta-alvo para hoje: 1:23,456."), mostrado);
            for ms in (55_000..200_000).step_by(37) {
                for t in [
                    target_call(ms).unwrap(),
                    crate::best_lap_call(12, ms).unwrap(),
                ] {
                    let gravado: Vec<_> = crate::speech::pieces(&t)
                        .unwrap()
                        .iter()
                        .map(|id| get(id).expect("tudo gravado"))
                        .collect();
                    // Só o tempo (o número da volta fica em algarismos na voz gerada).
                    let gerada = crate::para_voz(&no_ecra(&t), l);
                    assert_eq!(gerada.split_once(": ").unwrap().1, gravado[1..].join(" "));
                }
            }
        }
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
