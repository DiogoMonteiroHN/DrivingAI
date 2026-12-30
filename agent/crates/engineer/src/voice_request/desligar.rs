//! "Desliga o modo atacar": o modo que o piloto não quer. Sem isto ligava-o, porque só se via "modo atacar".
//!
//! Decide-se por cada parte da frase: em "modo defender, nada de atacar" há um modo que ele quer e outro que
//! não. Se só diz o que não quer, não se muda nada e pede-se de novo, como em "sai do modo atacar".

use super::com_pausas;
use crate::Lingua;

/// O que se diz antes do modo para o desligar.
fn verbos(lingua: Lingua) -> &'static [&'static str] {
    match lingua {
        Lingua::PtPt | Lingua::PtBr => &[
            "desliga",
            "desligar",
            "desligas",
            "desligue",
            "desligues",
            "desliguem",
            "desligo",
            "desligamos",
            "desligada",
            "desfaz",
            "abandona",
            "tiramos",
            "desligado",
            "desativa",
            "desativar",
            "desative",
            "desativem",
            "desativado",
            "desactiva",
            "desactivar",
            "desactive",
            "desabilita",
            "desabilitar",
            "desabilite",
            "tira",
            "tirar",
            "tiras",
            "tire",
            "tires",
            "tirem",
            "retira",
            "retirar",
            "retire",
            "remove",
            "remover",
            "remova",
            "evita",
            "evitar",
            "evite",
            "cancela",
            "cancelar",
            "cancele",
            "anula",
            "anular",
            "anule",
            "termina",
            "terminar",
            "termine",
            "encerra",
            "encerrar",
            "encerre",
            "saia",
            "fim",
        ],
        Lingua::EsEs => &[
            "desactiva",
            "desactivar",
            "desactive",
            "desactivame",
            "desactivado",
            "desactivada",
            "deshabilita",
            "deshabilitar",
            "deshabilite",
            "olvidate",
            "acaba",
            "acabo",
            "desconecta",
            "desconectar",
            "desconecte",
            "apaga",
            "apagar",
            "apague",
            "apagado",
            "quita",
            "quitar",
            "quite",
            "quitame",
            "saca",
            "sacar",
            "saque",
            "sacame",
            "evita",
            "evitar",
            "evite",
            "termina",
            "terminar",
            "termine",
            "olvida",
            "olvidar",
            "olvide",
            "elimina",
            "eliminar",
            "elimine",
            "cancela",
            "salte",
            "fuera",
            "fin",
        ],
        Lingua::EnGb => &[
            "abort",
            "ditch",
            "finish",
            "disable",
            "disabled",
            "deactivate",
            "deactivated",
            "drop",
            "remove",
            "avoid",
            "kill",
            "forget",
            "cancel",
        ],
    }
}

/// O que pode estar entre o verbo e o modo: "tira o carro do modo", "evita usar o modo". Outra palavra é outra
/// coisa que se desliga: "desliga o limitador modo corrida".
const PELO_MEIO: [&str; 41] = [
    "o", "a", "os", "as", "de", "do", "da", "em", "no", "esse", "este", "ja", "ai", "la", "me",
    "nos", "carro", "andar", "usar", "estar", "agora", "el", "del", "ese", "coche", "en", "ya",
    "the", "that", "this", "of", "my", "our", "us", "car", "using", "tyre", "tyres", "fuel",
    "race", "now",
];

/// Onde começa o modo: o nome ou o verbo dele.
fn e_modo(w: &str, lingua: Lingua) -> bool {
    match lingua {
        Lingua::PtPt | Lingua::PtBr => [
            "modo",
            "atacar",
            "ataque",
            "defender",
            "defesa",
            "poupar",
            "poupanca",
            "economizar",
            "gerir",
            "gestao",
            "qualificacao",
            "lift",
        ]
        .contains(&w),
        Lingua::EsEs => [
            "modo",
            "atacar",
            "ataque",
            "defender",
            "defensa",
            "ahorrar",
            "ahorro",
            "cuidar",
            "clasificacion",
            "lift",
        ]
        .contains(&w),
        Lingua::EnGb => [
            "mode",
            "attack",
            "quali",
            "qualy",
            "attacking",
            "defend",
            "defending",
            "defence",
            "save",
            "saving",
            "qualifying",
            "lift",
        ]
        .contains(&w),
    }
}

/// As palavras `i` fazem um verbo de desligar ("nada de", "turn … off", "get … out")?
fn desliga(p: &[&str], i: usize, lingua: Lingua) -> bool {
    match (lingua, p[i]) {
        (Lingua::EnGb, "off" | "out") => p[..i].iter().any(|w| {
            [
                "turn",
                "turned",
                "turning",
                "switch",
                "switching",
                "shut",
                "take",
                "get",
                "come",
            ]
            .contains(w)
        }),
        (Lingua::PtPt | Lingua::PtBr | Lingua::EsEs, "nada") => p.get(i + 1) == Some(&"de"),
        (_, w) => verbos(lingua).contains(&w),
    }
}

/// Esta parte da frase desliga um modo.
fn parte_desliga(p: &[&str], lingua: Lingua) -> bool {
    let antes = (0..p.len()).filter(|&i| desliga(p, i, lingua)).any(|i| {
        p[i + 1..]
            .iter()
            .find(|w| !PELO_MEIO.contains(w))
            .is_some_and(|w| e_modo(w, lingua))
    });
    // "Attack mode off", "modo atacar desligado".
    let p = match p {
        [resto @ .., "please"] => resto,
        p => p,
    };
    let no_fim = p.split_last().is_some_and(|(u, resto)| {
        (*u == "off" || verbos(lingua).contains(u)) && resto.iter().any(|w| e_modo(w, lingua))
    });
    antes || no_fim
}

/// Só o verbo, a falar do que se disse antes: "modo atacar, desliga".
fn so_o_verbo(p: &[&str], lingua: Lingua) -> bool {
    matches!(p, [w] | [w, "isso" | "eso" | "that" | "it"] if verbos(lingua).contains(w))
        || matches!(p, ["turn" | "switch", "it" | "that", "off"] if lingua == Lingua::EnGb)
}

/// A frase sem as partes que desligam um modo. `None` se nenhuma desliga.
pub(crate) fn sem_o_modo_desligado(heard: &str, lingua: Lingua) -> Option<String> {
    let palavras = com_pausas(heard, lingua);
    let mut partes: Vec<Vec<&str>> = Vec::new();
    for (k, (w, pausa)) in palavras.iter().enumerate() {
        let seguinte = palavras.get(k + 1).map(|p| p.0.as_str());
        // "Desliga o DRS e ataca" são duas partes; "lift and coast" é uma.
        let junta = matches!(
            (lingua, w.as_str()),
            (Lingua::PtPt | Lingua::PtBr, "e") | (Lingua::EsEs, "y") | (Lingua::EnGb, "and")
        ) && seguinte != Some("coast");
        if *pausa || junta || partes.is_empty() {
            partes.push(Vec::new());
        }
        if !junta && let Some(p) = partes.last_mut() {
            p.push(w);
        }
    }
    let mut fica: Vec<Vec<&str>> = Vec::new();
    let mut tirou = false;
    for p in partes.into_iter().filter(|p| !p.is_empty()) {
        if parte_desliga(&p, lingua) {
            tirou = true;
        } else if so_o_verbo(&p, lingua)
            && fica
                .last()
                .is_some_and(|a| a.iter().any(|w| e_modo(w, lingua)))
        {
            fica.pop();
            tirou = true;
        } else {
            fica.push(p);
        }
    }
    let fica: Vec<String> = fica.iter().map(|p| p.join(" ")).collect();
    tirou.then(|| fica.join(", "))
}

/// "Modo atacar?!": o "?" conta mesmo que não seja o último sinal. Só para os modos: "box?!" continua a ser um
/// pedido, porque ali é pior não ouvir.
pub(crate) fn pergunta(heard: &str) -> bool {
    let sinais = heard.trim_end_matches(|c: char| !c.is_alphanumeric());
    heard[sinais.len()..].contains('?')
}

#[cfg(test)]
mod tests {
    use super::super::{VoiceRequest, interpret};
    use super::*;
    use crate::prefs::{DriverPrefs, PrefChange};

    /// O modo que a app põe com esta frase, se põe algum.
    fn modo(t: &str, l: Lingua) -> Option<String> {
        let pedido = match interpret(t, l) {
            VoiceRequest::Command(c) => c.to_string(),
            VoiceRequest::Free(t) => t,
            _ => return None,
        };
        match DriverPrefs::default().apply_command(&pedido) {
            PrefChange::Applied(m) => m
                .strip_prefix("Modo ")
                .map(|m| m.trim_end_matches('.').into()),
            _ => None,
        }
    }

    #[test]
    fn turning_a_mode_off_does_not_turn_it_on() {
        let pt = "Desliga o modo atacar.|Desliga o modo de ataque.|Modo atacar, desliga.|Modo atacar, tira.|\
            Podes desligar o modo defender.|Desativa o modo qualificação.|Tira o modo atacar.|\
            Tira-me do modo atacar.|Tira-nos do modo atacar.|Tira lá o modo atacar.|\
            Tira o carro do modo atacar.|Evita o modo atacar.|Evita usar o modo atacar.|Nada de poupar pneus.|\
            Nada de modo atacar.|Nada de andar em modo atacar.|Desliga o poupar combustível.|\
            Cancela o modo atacar.|Termina o modo atacar.|Desabilita o modo atacar.|Saia do modo atacar.|\
            Fim do modo atacar.|Desliga o lift and coast.|Modo atacar desligado.|Desliga aí o modo atacar.|Modo atacar?!|Modo atacar?...|Modo atacar?\"";
        let es = "Desactiva el modo atacar.|Apaga el modo ataque.|Nada de ahorrar neumáticos.|\
            Quítame el modo atacar.|Sácame del modo atacar.|Saca el coche del modo atacar.|\
            Termina el modo atacar.|Olvida el modo atacar.|Deshabilita el modo atacar.|Se acabó el modo atacar.|Modo atacar, desactívame.|Modo atacar?!";
        let en = "Turn off attack mode.|Turn attack mode off.|Switch off the attack mode.|Attack mode off.|\
            Attack mode is off.|Disable race mode.|Turn off my attack mode.|Get me off attack mode.|\
            Get out of attack mode.|Forget attack mode.|Turn off fuel saving.|Fuel saving off.|\
            Drop fuel saving.|Turn off tyre saving.|Turn off lift and coast.|Turn off quali mode.|Turn defend mode off please.|Attack mode, turn it off.|\
            Attack mode?!";
        for (frases, l) in [
            (pt, Lingua::PtPt),
            (pt, Lingua::PtBr),
            (es, Lingua::EsEs),
            (en, Lingua::EnGb),
        ] {
            for t in frases.split('|') {
                assert_eq!(modo(t, l), None, "{l:?} {t:?}");
            }
        }
    }

    /// O modo que ele quer continua a valer, mesmo que na mesma frase recuse outro ou desligue outra coisa.
    #[test]
    fn the_mode_the_driver_wants_still_counts() {
        for (t, l, quer) in [
            (
                "Tira o pé, modo poupar pneus.",
                Lingua::PtPt,
                "poupar pneus",
            ),
            ("Modo atacar!", Lingua::PtPt, "atacar"),
            ("Liga o modo atacar.", Lingua::PtPt, "atacar"),
            ("Nada, modo corrida.", Lingua::PtPt, "corrida"),
            ("Tira, modo corrida.", Lingua::PtPt, "corrida"),
            ("Modo defender, nada de atacar.", Lingua::PtPt, "defender"),
            (
                "Modo corrida, nada de poupar pneus.",
                Lingua::PtPt,
                "corrida",
            ),
            ("Evita atacar, modo defender.", Lingua::PtPt, "defender"),
            ("Tira o ataque, modo corrida.", Lingua::PtPt, "corrida"),
            (
                "Desliga o modo atacar, modo corrida.",
                Lingua::PtPt,
                "corrida",
            ),
            (
                "Desliga o modo atacar e modo corrida.",
                Lingua::PtBr,
                "corrida",
            ),
            (
                "Desliga o limitador, modo corrida.",
                Lingua::PtPt,
                "corrida",
            ),
            ("Desliga o limitador modo corrida.", Lingua::PtPt, "corrida"),
            ("Desliga o DRS e ataca.", Lingua::PtPt, "atacar"),
            (
                "Modo corrida, desliga os avisos dos pneus.",
                Lingua::PtPt,
                "corrida",
            ),
            ("Modo defender, nada de atacar.", Lingua::EsEs, "defender"),
            ("Modo carrera, desactiva el DRS.", Lingua::EsEs, "corrida"),
            ("Turn on attack mode.", Lingua::EnGb, "atacar"),
            ("Turn off defend mode, attack mode.", Lingua::EnGb, "atacar"),
            ("Attack mode, disable the limiter.", Lingua::EnGb, "atacar"),
            ("Back off, save the tyres.", Lingua::EnGb, "poupar pneus"),
            ("Come off, save the tyres.", Lingua::EnGb, "poupar pneus"),
            ("Get off, save fuel.", Lingua::EnGb, "poupar combustível"),
            ("Race mode, off we go.", Lingua::EnGb, "corrida"),
            ("Attack mode off the line.", Lingua::EnGb, "atacar"),
            ("Drop the tyre temps, attack mode.", Lingua::EnGb, "atacar"),
        ] {
            assert_eq!(modo(t, l).as_deref(), Some(quer), "{l:?} {t:?}");
        }
    }

    /// Nas boxes nada muda: "box?!" é um pedido.
    #[test]
    fn a_stop_is_still_a_stop() {
        for l in [Lingua::PtPt, Lingua::PtBr, Lingua::EsEs, Lingua::EnGb] {
            assert_eq!(interpret("Box?!", l), VoiceRequest::BoxNow, "{l:?}");
        }
    }
}
