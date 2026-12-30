//! "Desliga o modo atacar": o modo que o piloto não quer. Sem isto ligava-o, porque só se via "modo atacar".
//!
//! Decide-se por cada parte da frase: em "modo defender, nada de atacar" há um modo que ele quer e outro que
//! não. Se só diz o que não quer, não se muda nada e pede-se de novo, como em "sai do modo atacar".

use super::com_pausas;
use crate::Lingua;

/// O que se diz antes do modo para o desligar. Só verbos com um sentido: "termina", "evita", "saca", "forget" ou
/// "drop" também aparecem em pedidos ("vamos terminar a poupar pneus"), e perder uma ordem certa é pior.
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
            "desativa",
            "desativar",
            "desative",
            "desativem",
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
            "tiramos",
            "retira",
            "retirar",
            "retire",
            "remove",
            "remover",
            "remova",
            "cancela",
            "cancelar",
            "cancele",
            "anula",
            "anular",
            "anule",
        ],
        Lingua::EsEs => &[
            "desactiva",
            "desactivar",
            "desactive",
            "desactivame",
            "deshabilita",
            "deshabilitar",
            "deshabilite",
            "desconecta",
            "desconectar",
            "desconecte",
            "apaga",
            "apagar",
            "apague",
            "quita",
            "quitar",
            "quite",
            "quitame",
            "elimina",
            "eliminar",
            "elimine",
            "cancela",
            "cancelar",
            "cancele",
            "anula",
            "anular",
            "anule",
        ],
        Lingua::EnGb => &["disable", "deactivate", "remove", "cancel"],
    }
}

/// "Modo atacar desligado". Só depois do modo: em "limitador desligado modo atacar" é o limitador.
fn desligado(w: &str, lingua: Lingua) -> bool {
    match lingua {
        Lingua::PtPt | Lingua::PtBr => [
            "desligado",
            "desligada",
            "desativado",
            "desactivado",
            "cancelado",
        ]
        .contains(&w),
        Lingua::EsEs => ["desactivado", "desactivada", "apagado", "cancelado"].contains(&w),
        Lingua::EnGb => ["off", "disabled", "deactivated", "cancelled"].contains(&w),
    }
}

/// O que pode estar entre o verbo e o modo: "tira o carro do modo", "evita usar o modo". Outra palavra é outra
/// coisa que se desliga: "desliga o limitador modo corrida". ("Em" não: "vamos terminar em modo atacar".)
const PELO_MEIO: [&str; 30] = [
    "o", "a", "os", "as", "de", "do", "da", "esse", "este", "ai", "la", "me", "nos", "carro",
    "andar", "usar", "estar", "el", "del", "ese", "coche", "the", "that", "this", "of", "my",
    "our", "us", "car", "using",
];

/// O que se diz por cortesia ou pressa, e não muda o pedido.
const DE_PASSAGEM: [&str; 16] = [
    "please", "por", "favor", "podes", "pode", "puedes", "can", "you", "ja", "ya", "now", "agora",
    "ahora", "so", "solo", "just",
];

/// O resto do nome de um modo, depois de [`e_modo`]: "modo **de corrida**", "poupar **pneus**".
const NOME: [&str; 25] = [
    "de",
    "da",
    "do",
    "corrida",
    "carrera",
    "race",
    "classificacao",
    "pneu",
    "pneus",
    "neumaticos",
    "gomas",
    "borracha",
    "combustivel",
    "gasolina",
    "combustible",
    "fuel",
    "tyre",
    "tyres",
    "the",
    "and",
    "coast",
    "thing",
    "is",
    "esta",
    "los",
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

/// A palavra `i` faz um verbo de desligar ("nada de", "turn … off", "get out of")?
fn desliga(p: &[&str], i: usize, lingua: Lingua) -> bool {
    let seguinte = p.get(i + 1).copied().unwrap_or("");
    match (lingua, p[i]) {
        (Lingua::EnGb, "off") => p[..i]
            .iter()
            .rfind(|w| **w != "it" && !PELO_MEIO.contains(w))
            .is_some_and(|w| ["turn", "turning", "switch", "switching", "shut"].contains(w)),
        (Lingua::EnGb, "out") => {
            seguinte == "of" && i > 0 && matches!(p[i - 1], "get" | "come" | "us" | "me")
        }
        (Lingua::PtPt | Lingua::PtBr | Lingua::EsEs, "nada") => seguinte == "de",
        (_, w) => verbos(lingua).contains(&w),
    }
}

/// O modo começa na palavra `i`? Em inglês o nome pode vir antes: "tyre saving", "race mode".
fn comeca_um_modo(p: &[&str], i: usize, lingua: Lingua) -> bool {
    let nome_antes = lingua == Lingua::EnGb
        && ["tyre", "tyres", "fuel", "race"].contains(&p[i])
        && matches!(p.get(i + 1), Some(&("saving" | "mode")));
    nome_antes || e_modo(p[i], lingua)
}

/// Só o nome de um modo, sem mais nada: "o modo defender".
fn so_o_nome(p: &[&str], lingua: Lingua) -> bool {
    let Some(i) = p.iter().position(|w| !PELO_MEIO.contains(w)) else {
        return false;
    };
    comeca_um_modo(p, i, lingua)
        && p[i + 1..]
            .iter()
            .all(|w| e_modo(w, lingua) || NOME.contains(w))
}

/// Esta parte da frase desliga um modo.
fn parte_desliga(p: &[&str], lingua: Lingua) -> bool {
    let antes = (0..p.len()).filter(|&i| desliga(p, i, lingua)).any(|i| {
        // "Nada de andar em modo atacar".
        let em = |k: usize| {
            matches!(p[k], "em" | "en" | "no") && matches!(p[k - 1], "andar" | "estar" | "usar")
        };
        (i + 1..p.len())
            .find(|&k| !PELO_MEIO.contains(&p[k]) && !em(k))
            .is_some_and(|k| comeca_um_modo(p, k, lingua))
    });
    // "Attack mode off", "modo atacar desligado". Não "modo atacar com o DRS desligado".
    let no_fim = p.split_last().is_some_and(|(u, resto)| {
        let resto = match resto {
            ["turn" | "switch", r @ ..] => r,
            r => r,
        };
        (desligado(u, lingua) || verbos(lingua).contains(u)) && so_o_nome(resto, lingua)
    });
    antes || no_fim
}

/// Só o verbo, a falar do que se disse antes: "modo atacar, desliga".
fn so_o_verbo(p: &[&str], lingua: Lingua) -> bool {
    let verbo = |w: &&str| verbos(lingua).contains(w) || desligado(w, lingua);
    match p {
        ["off"] | ["turn" | "switch", "off"] | ["turn" | "switch", "it" | "that", "off"] => {
            lingua == Lingua::EnGb
        }
        [w] => {
            verbo(w)
                || ["lo", "la"]
                    .iter()
                    .any(|f| lingua == Lingua::EsEs && w.strip_suffix(f).is_some_and(|v| verbo(&v)))
        }
        [w, "isso" | "eso" | "that" | "it"] => verbo(w),
        _ => false,
    }
}

/// A frase sem as partes que desligam um modo. `None` se nenhuma desliga.
pub(crate) fn sem_o_modo_desligado(heard: &str, lingua: Lingua) -> Option<String> {
    let palavras = com_pausas(heard, lingua);
    // Cada parte, e o "e" ou o "nem" que a liga à anterior.
    let mut partes: Vec<(Vec<&str>, &str)> = Vec::new();
    for (k, (w, pausa)) in palavras.iter().enumerate() {
        let seguinte = palavras.get(k + 1).map(|p| p.0.as_str());
        // "Desliga o DRS e ataca" são duas partes; "lift and coast" é uma.
        let junta = match lingua {
            Lingua::PtPt | Lingua::PtBr => matches!(w.as_str(), "e" | "nem"),
            Lingua::EsEs => matches!(w.as_str(), "y" | "ni"),
            Lingua::EnGb => matches!(w.as_str(), "and" | "or" | "nor"),
        } && seguinte != Some("coast");
        if *pausa || junta || partes.is_empty() {
            partes.push((Vec::new(), if junta { w } else { "" }));
        }
        if !junta && let Some(p) = partes.last_mut() {
            p.0.push(w);
        }
    }
    let mut fica: Vec<Vec<&str>> = Vec::new();
    let (mut tirou, mut a_anterior) = (false, false);
    for (p, junta) in partes.into_iter().filter(|p| !p.0.is_empty()) {
        let limpa: Vec<&str> = p
            .iter()
            .copied()
            .filter(|w| !DE_PASSAGEM.contains(w))
            .collect();
        // "Desliga o modo atacar e o modo defender": o verbo é dos dois. Mas em "desliga a poupança e atacar",
        // sem artigo, o segundo é um pedido.
        let do_mesmo_verbo = matches!(junta, "nem" | "ni" | "or" | "nor")
            || !junta.is_empty()
                && matches!(limpa.first(), Some(&("o" | "a" | "el" | "la" | "the")));
        let mais_um = do_mesmo_verbo && a_anterior && so_o_nome(&limpa, lingua);
        a_anterior = parte_desliga(&limpa, lingua) || mais_um;
        if a_anterior {
            tirou = true;
        } else if so_o_verbo(&limpa, lingua)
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
            Tira o carro do modo atacar.|Nada de poupar pneus.|\
            Nada de modo atacar.|Nada de andar em modo atacar.|Desliga o poupar combustível.|\
            Cancela o modo atacar.|Desabilita o modo atacar.|Desliga o lift and coast.|Desliga o modo atacar e o modo defender.|Nada de modo atacar, nem modo defender.|Desliga por favor o modo atacar.|Desliga só o modo atacar.|Modo atacar, desliga já.|Modo atacar, podes desligar.|Modo atacar desligado.|Desliga aí o modo atacar.|Modo atacar?!|Modo atacar?...|Modo atacar?\"";
        let es = "Desactiva el modo atacar.|Apaga el modo ataque.|Modo ataque, apágalo.|Nada de ahorrar neumáticos.|\
            Quítame el modo atacar.|Deshabilita el modo atacar.|Modo atacar, desactívame.|Modo atacar?!";
        let en = "Turn off attack mode.|Turn attack mode off.|Switch off the attack mode.|Attack mode off.|Attack mode off now.|Attack mode, turn off.|Turn the attack mode thing off.|\
            Attack mode is off.|Disable race mode.|Turn off my attack mode.|Get out of attack mode.|Turn off fuel saving.|Fuel saving off.|\
            Turn off tyre saving.|Turn off lift and coast.|Turn off quali mode.|Turn defend mode off please.|Attack mode, turn it off.|\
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
            (
                "Vamos terminar a poupar pneus.",
                Lingua::PtPt,
                "poupar pneus",
            ),
            (
                "Temos de terminar a poupar combustível.",
                Lingua::PtPt,
                "poupar combustível",
            ),
            ("Para terminar modo atacar.", Lingua::PtPt, "atacar"),
            ("Limitador desligado modo atacar.", Lingua::PtPt, "atacar"),
            (
                "Com o DRS desligado modo defender.",
                Lingua::PtPt,
                "defender",
            ),
            ("Desliga o modo poupança e atacar.", Lingua::PtPt, "atacar"),
            ("Tira a poupança e ataque.", Lingua::PtBr, "atacar"),
            (
                "Desliga o ataque e poupar pneus.",
                Lingua::PtPt,
                "poupar pneus",
            ),
            ("DRS apagado modo ataque.", Lingua::EsEs, "atacar"),
            ("Ya estoy fuera modo ataque.", Lingua::EsEs, "atacar"),
            ("Saca el modo ataque.", Lingua::EsEs, "atacar"),
            ("Limiter disabled attack mode.", Lingua::EnGb, "atacar"),
            ("Forget that attack mode.", Lingua::EnGb, "atacar"),
            ("Tira o ataque, modo corrida.", Lingua::PtPt, "corrida"),
            (
                "Desliga o modo atacar, modo corrida.",
                Lingua::PtPt,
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
            ("Modo atacar até ao fim.", Lingua::PtPt, "atacar"),
            (
                "Modo poupar pneus até ao fim.",
                Lingua::PtPt,
                "poupar pneus",
            ),
            (
                "Vamos poupar combustível até ao fim.",
                Lingua::PtPt,
                "poupar combustível",
            ),
            ("Vamos terminar em modo atacar.", Lingua::PtPt, "atacar"),
            ("Quase no fim modo atacar.", Lingua::PtPt, "atacar"),
            ("Encerra em modo ataque.", Lingua::PtBr, "atacar"),
            ("Modo atacar com DRS desligado.", Lingua::PtPt, "atacar"),
            ("Modo corrida com o ERS desligado.", Lingua::PtPt, "corrida"),
            (
                "Tira o modo atacar e põe o modo defender.",
                Lingua::PtPt,
                "defender",
            ),
            ("Modo ataque hasta el fin.", Lingua::EsEs, "atacar"),
            ("Por fin modo ataque.", Lingua::EsEs, "atacar"),
            ("Acaba en modo ataque.", Lingua::EsEs, "atacar"),
            ("Modo ataque con el DRS apagado.", Lingua::EsEs, "atacar"),
            (
                "Save fuel to the finish.",
                Lingua::EnGb,
                "poupar combustível",
            ),
            ("Attack mode until the finish.", Lingua::EnGb, "atacar"),
            ("Attack mode with the limiter off.", Lingua::EnGb, "atacar"),
            ("Save tyres when I back off.", Lingua::EnGb, "poupar pneus"),
            ("Forget the tyres attack mode.", Lingua::EnGb, "atacar"),
            (
                "Forget the race save the tyres.",
                Lingua::EnGb,
                "poupar pneus",
            ),
            ("Take the gloves off attack mode.", Lingua::EnGb, "atacar"),
            (
                "Turn off attack mode and save fuel.",
                Lingua::EnGb,
                "poupar combustível",
            ),
            ("Forget it save fuel.", Lingua::EnGb, "poupar combustível"),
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
