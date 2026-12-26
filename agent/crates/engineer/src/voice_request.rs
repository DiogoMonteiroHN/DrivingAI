//! O que o piloto pediu ao rádio (passo 8, parte 2), a partir do texto reconhecido no PC.
//!
//! O reconhecimento local (Whisper *tiny*) erra letras ("mado corrida", "modo carera"), por
//! isso os pedidos curtos que o engenheiro sabe responder procuram-se com tolerância a
//! erros pequenos, por língua. O que não for um destes pedidos vai, em PT-PT e PT-BR, para
//! [`crate::prefs::DriverPrefs::apply_command`] (que percebe pedidos mais livres, como "não
//! me fales dos pneus"). Em ES-ES e EN-GB só vai para lá, já em português, quem pede para
//! calar um tema ou para voltar a falar dele. O resto não se percebe: o engenheiro diz "Não
//! percebi, podes repetir?" (nunca inventa uma resposta).
//!
//! Uma queixa ("os pneus não têm aderência") não é um pedido e nunca muda nada: ver
//! [`complaint`].
//!
//! Em pista o engenheiro só responde com frases gravadas nas 4 línguas (regra da voz).

use crate::Lingua;
use crate::prefs::{Topic, temas};

/// O que o piloto pediu.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VoiceRequest {
    /// "Repete": a última mensagem outra vez.
    Repeat,
    /// "Qual é a minha melhor volta?"
    BestLap,
    /// Um pedido de preferência, já escrito como `apply_command` o percebe (PT-PT).
    Command(&'static str),
    /// Texto em português para `apply_command` (pedidos mais livres).
    Free(String),
    /// Não se percebeu.
    Unknown,
}

/// Uma queixa: um tema e uma negação sem verbo de falar ("não dá para travar na curva 4").
///
/// Ainda não é um [`VoiceRequest`]: hoje a resposta a uma queixa é [`NOT_UNDERSTOOD`]. Passa a
/// ser quando houver um conselho aberto para largar (só então se responde "Entendido.").
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Complaint {
    pub topic: Topic,
    /// O número da curva, se o piloto o disser.
    pub corner: Option<u8>,
}

/// A queixa que o piloto fez, se foi uma queixa. Não é uma queixa: uma pergunta, um pedido
/// para calar um tema ou para voltar a falar dele, nem "não te preocupes com os pneus".
///
/// "Os pneus não têm aderência, fala mais devagar" é uma queixa **e** um pedido: quem chama
/// tenta primeiro o pedido ([`interpret`]).
pub fn complaint(heard: &str, lingua: Lingua) -> Option<Complaint> {
    let t = normalize(heard);
    let words: Vec<&str> = t.split_whitespace().collect();
    if is_question(heard, &words, lingua) {
        return None;
    }
    temas::queixa(heard, lingua).map(|(topic, corner)| Complaint { topic, corner })
}

/// A resposta quando não se percebe (pedaço gravado `prefs.not_understood`).
pub const NOT_UNDERSTOOD: &str = "Não percebi, podes repetir?";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Act {
    Repeat,
    BestLap,
    Cmd(&'static str),
}

/// Pedidos curtos por língua (texto sem acentos, minúsculas) → o que fazer.
const PT: &[(&str, Act)] = &[
    ("repete", Act::Repeat),
    ("repita", Act::Repeat),
    ("podes repetir", Act::Repeat),
    ("nao ouvi", Act::Repeat),
    ("melhor volta", Act::BestLap),
    ("modo corrida", Act::Cmd("modo corrida")),
    ("modo qualificacao", Act::Cmd("modo qualificação")),
    ("modo quali", Act::Cmd("modo qualificação")),
    ("modo atacar", Act::Cmd("modo atacar")),
    ("modo ataque", Act::Cmd("modo atacar")),
    ("modo defender", Act::Cmd("modo defender")),
    ("modo defesa", Act::Cmd("modo defender")),
    ("poupar pneus", Act::Cmd("modo poupar pneus")),
    ("poupa os pneus", Act::Cmd("modo poupar pneus")),
    ("poupar combustivel", Act::Cmd("modo poupar combustível")),
    ("poupa combustivel", Act::Cmd("modo poupar combustível")),
    ("so o essencial", Act::Cmd("só o essencial")),
    ("mais devagar", Act::Cmd("fala mais devagar")),
    ("mais depressa", Act::Cmd("fala mais depressa")),
    ("mais alto", Act::Cmd("fala mais alto")),
    ("sobe o volume", Act::Cmd("fala mais alto")),
    ("mais baixo", Act::Cmd("fala mais baixo")),
    ("baixa o volume", Act::Cmd("fala mais baixo")),
    ("mais detalhe", Act::Cmd("quero mais detalhe")),
];

const BR: &[(&str, Act)] = &[
    ("pode repetir", Act::Repeat),
    ("nao entendi", Act::Repeat),
    ("modo classificacao", Act::Cmd("modo qualificação")),
    ("economizar pneus", Act::Cmd("modo poupar pneus")),
    ("economiza os pneus", Act::Cmd("modo poupar pneus")),
    (
        "economizar combustivel",
        Act::Cmd("modo poupar combustível"),
    ),
    ("economiza combustivel", Act::Cmd("modo poupar combustível")),
    ("mais rapido", Act::Cmd("fala mais depressa")),
];

const ES: &[(&str, Act)] = &[
    ("repite", Act::Repeat),
    ("repitelo", Act::Repeat),
    ("puedes repetir", Act::Repeat),
    ("no te he oido", Act::Repeat),
    ("mejor vuelta", Act::BestLap),
    ("modo carrera", Act::Cmd("modo corrida")),
    ("modo clasificacion", Act::Cmd("modo qualificação")),
    ("modo atacar", Act::Cmd("modo atacar")),
    ("modo ataque", Act::Cmd("modo atacar")),
    ("modo defender", Act::Cmd("modo defender")),
    ("modo defensa", Act::Cmd("modo defender")),
    ("cuidar los neumaticos", Act::Cmd("modo poupar pneus")),
    ("ahorrar neumaticos", Act::Cmd("modo poupar pneus")),
    ("ahorrar combustible", Act::Cmd("modo poupar combustível")),
    ("solo lo esencial", Act::Cmd("só o essencial")),
    ("mas despacio", Act::Cmd("fala mais devagar")),
    ("mas rapido", Act::Cmd("fala mais depressa")),
    ("mas alto", Act::Cmd("fala mais alto")),
    ("sube el volumen", Act::Cmd("fala mais alto")),
    ("mas bajo", Act::Cmd("fala mais baixo")),
    ("baja el volumen", Act::Cmd("fala mais baixo")),
    ("mas detalle", Act::Cmd("quero mais detalhe")),
];

const EN: &[(&str, Act)] = &[
    ("repeat", Act::Repeat),
    ("say again", Act::Repeat),
    ("come again", Act::Repeat),
    ("best lap", Act::BestLap),
    ("race mode", Act::Cmd("modo corrida")),
    ("qualifying mode", Act::Cmd("modo qualificação")),
    ("quali mode", Act::Cmd("modo qualificação")),
    ("attack mode", Act::Cmd("modo atacar")),
    ("defend mode", Act::Cmd("modo defender")),
    ("defence mode", Act::Cmd("modo defender")),
    ("save the tyres", Act::Cmd("modo poupar pneus")),
    ("save tyres", Act::Cmd("modo poupar pneus")),
    ("tyre saving", Act::Cmd("modo poupar pneus")),
    ("save fuel", Act::Cmd("modo poupar combustível")),
    ("fuel saving", Act::Cmd("modo poupar combustível")),
    ("lift and coast", Act::Cmd("modo poupar combustível")),
    ("essentials only", Act::Cmd("só o essencial")),
    ("only the essentials", Act::Cmd("só o essencial")),
    ("speak slower", Act::Cmd("fala mais devagar")),
    ("talk slower", Act::Cmd("fala mais devagar")),
    ("speak faster", Act::Cmd("fala mais depressa")),
    ("talk faster", Act::Cmd("fala mais depressa")),
    ("louder", Act::Cmd("fala mais alto")),
    ("volume up", Act::Cmd("fala mais alto")),
    ("quieter", Act::Cmd("fala mais baixo")),
    ("volume down", Act::Cmd("fala mais baixo")),
    ("more detail", Act::Cmd("quero mais detalhe")),
];

/// Palavras que negam, cancelam ou perguntam ("sai do modo atacar", "devo poupar pneus?",
/// "stop race mode"): aí não se adivinha um pedido curto (só "repete" e "melhor volta"). Em
/// português o texto segue para `apply_command`, que tem as suas próprias proteções.
const BLOCK_PT: &[&str] = &[
    "nao", "sem", "chega", "para", "pare", "parar", "sai", "sair", "esquece", "acabou", "acaba",
    "deixa", "larga", "devo", "deveria", "devia", "sera", "nunca", "jamais", "cancela",
];
const BLOCK_ES: &[&str] = &[
    // ("para" sozinho não: em espanhol também é "para a última volta".)
    "no", "deja", "dejar", "sal", "salir", "parar", "basta", "debo", "deberia", "nunca", "sin",
    "quita", "cancela", "jamas", "tampoco",
];
const BLOCK_EN: &[&str] = &[
    "no", "not", "dont", "stop", "quit", "cancel", "exit", "leave", "end", "never", "should",
    "shall", "without",
    // "I can't save the tyres", "the tyres won't…": uma queixa não muda o modo nem a voz.
    "cant", "cannot", "wont", "isnt", "arent", "wasnt", "doesnt", "didnt", "havent", "hasnt",
    "couldnt", "wouldnt", "shouldnt", "aint",
];
/// Sem o ponto de interrogação (o reconhecimento nem sempre o escreve), estas palavras no
/// princípio são uma pergunta: "porque é que os pneus não aguentam".
const QUESTION_PT: &[&str] = &[
    "porque", "por", "qual", "quais", "quanto", "quantos", "quantas", "como", "onde", "quando",
    "quem", "sera",
];
const QUESTION_ES: &[&str] = &[
    "por", "cual", "cuales", "cuanto", "cuantos", "cuantas", "como", "donde", "cuando", "quien",
];
/// Em inglês, uma pergunta começa assim ("is it louder now", "should I save the tyres").
const QUESTION_EN: &[&str] = &[
    "is", "are", "do", "does", "did", "should", "can", "could", "would", "will", "why", "how",
    "which", "when",
];

/// Um pedido curto ao rádio tem no máximo tantas palavras a mais do que o pedido da tabela
/// ("vamos lá, modo corrida agora"); conversa mais comprida não é um destes pedidos.
const EXTRA_WORDS: usize = 4;

/// A letra minúscula sem acento (o que não for letra acentuada fica igual).
pub(crate) fn sem_acento(c: char) -> char {
    match c {
        'á' | 'à' | 'â' | 'ã' | 'ä' => 'a',
        'é' | 'è' | 'ê' | 'ë' => 'e',
        'í' | 'ì' | 'î' | 'ï' => 'i',
        'ó' | 'ò' | 'ô' | 'õ' | 'ö' => 'o',
        'ú' | 'ù' | 'û' | 'ü' => 'u',
        'ç' => 'c',
        'ñ' => 'n',
        c => c,
    }
}

/// Minúsculas, sem acentos, só letras e algarismos separados por um espaço.
pub fn normalize(t: &str) -> String {
    let mut out = String::with_capacity(t.len());
    for c in t.chars().flat_map(char::to_lowercase) {
        match sem_acento(c) {
            '\'' | '’' => {}
            c if c.is_alphanumeric() => out.push(c),
            _ => out.push(' '),
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Distância de edição entre duas palavras ou frases (em letras).
fn distance(a: &[char], b: &[char]) -> usize {
    let mut prev: Vec<usize> = (0..=b.len()).collect();
    let mut cur = vec![0usize; b.len() + 1];
    for (i, &x) in a.iter().enumerate() {
        cur[0] = i + 1;
        for (j, &y) in b.iter().enumerate() {
            cur[j + 1] = (prev[j] + usize::from(x != y))
                .min(prev[j + 1] + 1)
                .min(cur[j] + 1);
        }
        std::mem::swap(&mut prev, &mut cur);
    }
    prev[b.len()]
}

/// Erros aceites num pedido com tantas letras: nenhum em pedidos curtos ("repete",
/// "louder", "mais alto"), 1 a partir de 10 letras ("mado corrida"), 2 a partir de 18.
fn allowed_errors(len: usize) -> usize {
    match len {
        0..=9 => 0,
        10..=17 => 1,
        _ => 2,
    }
}

/// O pedido da tabela que aparece no texto (palavras inteiras, com os erros aceites), ou
/// `None`. Compara com grupos de palavras seguidas do texto com o mesmo número de palavras
/// do pedido, ou uma a mais ou a menos (o Whisper junta ou separa palavras: "vou lume").
fn best_match(words: &[&str], table: &[(&'static str, Act)]) -> Option<Act> {
    let mut best: Option<(usize, usize, Act)> = None;
    for &(phrase, act) in table {
        let k = phrase.split(' ').count();
        if words.len() > k + EXTRA_WORDS {
            continue;
        }
        let needle: Vec<char> = phrase.chars().collect();
        let max = allowed_errors(needle.len());
        let mut d_min = usize::MAX;
        for n in k.saturating_sub(1).max(1)..=k + 1 {
            for w in words.windows(n) {
                let hay: Vec<char> = w.join(" ").chars().collect();
                d_min = d_min.min(distance(&needle, &hay));
            }
        }
        if d_min > max {
            continue;
        }
        // Menos erros ganha; com os mesmos erros, o pedido mais comprido (mais preciso).
        let better = match best {
            None => true,
            Some((bd, bl, _)) => d_min < bd || (d_min == bd && needle.len() > bl),
        };
        if better {
            best = Some((d_min, needle.len(), act));
        }
    }
    best.map(|(_, _, a)| a)
}

/// O piloto fez uma pergunta: pela pontuação ou pela primeira palavra.
fn is_question(heard: &str, words: &[&str], lingua: Lingua) -> bool {
    let first = words.first().copied().unwrap_or("");
    let asks = match lingua {
        // "Por favor, …" não pergunta; "por que…" sim.
        Lingua::PtPt | Lingua::PtBr => QUESTION_PT,
        Lingua::EsEs => QUESTION_ES,
        Lingua::EnGb => QUESTION_EN,
    };
    let second = words.get(1).copied().unwrap_or("");
    let order = match first {
        "por" => second != "que",
        // "Do not talk about the tyres", "can you stop talking about the tyres".
        "do" => second == "not",
        "can" | "could" | "will" | "would" => {
            second == "you" && words.iter().skip(2).take(2).any(|w| *w == "stop")
        }
        _ => false,
    };
    heard.trim_end().ends_with('?')
        || heard.trim_start().starts_with('¿')
        || asks.contains(&first) && !order
}

/// Em ES e EN: quem pede para calar um tema, ou para voltar a falar dele, já escrito em
/// português para `apply_command`.
fn topic_request(heard: &str, lingua: Lingua) -> Option<String> {
    let calar = temas::calar(heard, lingua);
    let ligar = temas::ligar(heard, lingua);
    // "Don't talk about the tyres, talk about braking again": as duas metades.
    let partes: Vec<String> = [(ligar, false), (calar, true)]
        .iter()
        .filter(|(t, _)| !t.is_empty())
        .map(|(t, calar)| temas::em_portugues(t, *calar))
        .collect();
    (!partes.is_empty()).then(|| partes.join(", mas "))
}

/// O que o piloto pediu, a partir do texto reconhecido na língua da voz.
pub fn interpret(heard: &str, lingua: Lingua) -> VoiceRequest {
    let t = normalize(heard);
    if t.is_empty() {
        return VoiceRequest::Unknown;
    }
    let portuguese = matches!(lingua, Lingua::PtPt | Lingua::PtBr);
    let words: Vec<&str> = t.split(' ').collect();
    let block: &[&str] = match lingua {
        Lingua::PtPt | Lingua::PtBr => BLOCK_PT,
        Lingua::EsEs => BLOCK_ES,
        Lingua::EnGb => BLOCK_EN,
    };
    // Em PT e ES só a pontuação conta aqui: "quando puderes, modo corrida" é um pedido.
    let question = heard.trim_end().ends_with('?')
        || heard.trim_start().starts_with('¿')
        || lingua == Lingua::EnGb && is_question(heard, &words, lingua);
    let blocked = question || words.iter().any(|w| block.contains(w));
    // "I can't hear you, louder": quem não ouve ou não percebe pode mudar a voz. (Em português
    // quem trata disso é o `apply_command`.)
    let cannot_hear = !question
        && !portuguese
        && (0..words.len())
            .filter(|&k| block.contains(&words[k]))
            .all(|k| temas::nao_ouviu(&words, k, lingua));
    let table: Vec<(&'static str, Act)> = match lingua {
        Lingua::PtPt => PT.to_vec(),
        // O piloto brasileiro também pode dizer as palavras de Portugal.
        Lingua::PtBr => BR.iter().chain(PT.iter()).copied().collect(),
        Lingua::EsEs => ES.to_vec(),
        Lingua::EnGb => EN.to_vec(),
    };
    // "Não ouvi, repete" e "qual é a minha melhor volta?" valem mesmo com o "não" ou a
    // pergunta; mudar o modo ou a voz não.
    let found = if blocked {
        let safe: Vec<(&'static str, Act)> = table
            .iter()
            .copied()
            .filter(|(_, a)| match a {
                Act::Repeat | Act::BestLap => true,
                Act::Cmd(c) => cannot_hear && c.starts_with("fala "),
            })
            .collect();
        best_match(&words, &safe)
    } else {
        best_match(&words, &table)
    };
    match found {
        Some(Act::Repeat) => VoiceRequest::Repeat,
        Some(Act::BestLap) => VoiceRequest::BestLap,
        Some(Act::Cmd(c)) => VoiceRequest::Command(c),
        None if portuguese => VoiceRequest::Free(heard.trim().to_string()),
        None if question => VoiceRequest::Unknown,
        None => topic_request(heard, lingua).map_or(VoiceRequest::Unknown, VoiceRequest::Free),
    }
}

/// "A tua melhor volta foi a volta 3: 1:23,456." — dita com pedaços gravados
/// (`summary.best_lap.N` e o tempo em `time.*`). `None` se a volta ou o tempo não se puderem
/// dizer com o que está gravado (volta 1 a 120, tempo até 9:59,949).
pub fn best_lap_call(lap: u8, time_ms: u32) -> Option<String> {
    if !(1..=120).contains(&lap) || time_ms == 0 || time_ms > crate::target::MAX_MS {
        return None;
    }
    let (min, resto) = (time_ms / 60_000, time_ms % 60_000);
    let (seg, mil) = (resto / 1000, resto % 1000);
    Some(if min == 0 {
        format!("{BEST_LAP_PREFIX}{lap}: {seg},{mil:03}.")
    } else {
        format!("{BEST_LAP_PREFIX}{lap}: {min}:{seg:02},{mil:03}.")
    })
}

const BEST_LAP_PREFIX: &str = "A tua melhor volta foi a volta ";

/// Os pedaços de [`best_lap_call`]: `summary.best_lap.N` e o tempo (como a volta-alvo).
pub fn best_lap_pieces(text: &str) -> Option<Vec<String>> {
    let rest = text.strip_prefix(BEST_LAP_PREFIX)?;
    let (n, tempo) = rest.split_once(": ")?;
    if n.is_empty() || !n.chars().all(|c| c.is_ascii_digit()) || n.starts_with('0') {
        return None;
    }
    let lap: u32 = n.parse().ok().filter(|l| (1..=120).contains(l))?;
    // O tempo diz-se como na volta-alvo: reaproveita-se a leitura dela.
    let mut out = crate::target::pieces(&format!("{} {tempo}", crate::target::TODAY))?;
    out[0] = format!("summary.best_lap.{lap}");
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pt(t: &str) -> VoiceRequest {
        interpret(t, Lingua::PtPt)
    }

    #[test]
    fn what_whisper_tiny_heard_in_the_tests() {
        // Textos que o Whisper tiny devolveu ao ouvir os pedaços gravados (ver o teste do
        // crate `drivingai-stt`), com os erros dele.
        assert_eq!(
            pt("Mado corrida, modo corrida,"),
            VoiceRequest::Command("modo corrida")
        );
        // Dois erros ("Mado-currida", sem o vocabulário no Whisper) já é demais: não adivinha.
        assert_eq!(
            pt("Mado-currida."),
            VoiceRequest::Free("Mado-currida.".into())
        );
        assert_eq!(
            pt("modo poupar pneu,"),
            VoiceRequest::Command("modo poupar pneus")
        );
        assert_eq!(pt("modo aticar."), VoiceRequest::Command("modo atacar"));
        assert_eq!(
            pt("Vamo mais alto, v"),
            VoiceRequest::Command("fala mais alto")
        );
        assert_eq!(
            interpret("Vou lume mais alto.", Lingua::PtBr),
            VoiceRequest::Command("fala mais alto")
        );
        assert_eq!(
            interpret("modo economizar pneus,", Lingua::PtBr),
            VoiceRequest::Command("modo poupar pneus")
        );
        assert_eq!(
            interpret("modo classificação, modo", Lingua::PtBr),
            VoiceRequest::Command("modo qualificação")
        );
        assert_eq!(
            interpret("modo carera, modo", Lingua::EsEs),
            VoiceRequest::Command("modo corrida")
        );
        assert_eq!(
            interpret("modo clacificación, modo clasificación, modo", Lingua::EsEs),
            VoiceRequest::Command("modo qualificação")
        );
        assert_eq!(
            interpret("modo cuidar los neumáticos. Modo", Lingua::EsEs),
            VoiceRequest::Command("modo poupar pneus")
        );
        assert_eq!(
            interpret("tyre saving mode, tyre", Lingua::EnGb),
            VoiceRequest::Command("modo poupar pneus")
        );
        assert_eq!(
            interpret("Volume up,", Lingua::EnGb),
            VoiceRequest::Command("fala mais alto")
        );
    }

    #[test]
    fn repeat_and_best_lap() {
        assert_eq!(pt("Repete!"), VoiceRequest::Repeat);
        assert_eq!(pt("Não ouvi, repete."), VoiceRequest::Repeat);
        assert_eq!(pt("Qual é a minha melhor volta?"), VoiceRequest::BestLap);
        assert_eq!(
            interpret("¿Cuál es mi mejor vuelta?", Lingua::EsEs),
            VoiceRequest::BestLap
        );
        assert_eq!(interpret("Say again?", Lingua::EnGb), VoiceRequest::Repeat);
        assert_eq!(
            interpret("What's my best lap?", Lingua::EnGb),
            VoiceRequest::BestLap
        );
    }

    #[test]
    fn negations_and_free_requests_go_to_apply_command() {
        assert_eq!(
            pt("Não me fales dos pneus"),
            VoiceRequest::Free("Não me fales dos pneus".into())
        );
        assert_eq!(
            pt("podes falar nas curvas"),
            VoiceRequest::Free("podes falar nas curvas".into())
        );
        // Em ES/EN só vai para o `apply_command`, já em português, quem pede para calar um
        // tema ou voltar a falar dele. (Até aqui este pedido não se percebia em ES/EN: a regra
        // "negação e verbo de falar" passou a valer nas 4 línguas.)
        assert_eq!(
            interpret("don't talk about the tyres", Lingua::EnGb),
            VoiceRequest::Free("não me fales de pneus".into())
        );
        assert_eq!(
            interpret(
                "No me hables de los neumáticos ni de la frenada.",
                Lingua::EsEs
            ),
            VoiceRequest::Free("não me fales de pneus nem de travagem".into())
        );
        assert_eq!(
            interpret("Talk about the tyres again.", Lingua::EnGb),
            VoiceRequest::Free("volta a falar de pneus".into())
        );
        // O resto não se adivinha.
        assert_eq!(
            interpret("Can you talk about the tyres again?", Lingua::EnGb),
            VoiceRequest::Unknown
        );
        assert_eq!(interpret("Música,", Lingua::EsEs), VoiceRequest::Unknown);
        assert_eq!(pt("   "), VoiceRequest::Unknown);
    }

    /// O que o piloto ouve e o que muda, como em `Pipeline::on_driver_said`.
    fn answer(p: &mut crate::DriverPrefs, heard: &str, lingua: Lingua) -> String {
        use crate::PrefChange;
        let r = match interpret(heard, lingua) {
            VoiceRequest::Command(c) => p.apply_command(c),
            VoiceRequest::Free(t) => p.apply_command(&t),
            VoiceRequest::Unknown => PrefChange::NotUnderstood,
            other => panic!("{heard} → {other:?}"),
        };
        match r {
            PrefChange::Applied(t) | PrefChange::Refused(t) => t,
            PrefChange::NotUnderstood => NOT_UNDERSTOOD.into(),
        }
    }

    #[test]
    fn a_complaint_in_any_language_changes_nothing_and_never_gets_an_ok() {
        for (l, heard, topic, corner) in [
            (
                Lingua::PtPt,
                "Não dá para travar aos cinquenta.",
                Topic::Braking,
                None,
            ),
            (
                Lingua::PtPt,
                "Os pneus não têm aderência.",
                Topic::Tyres,
                None,
            ),
            (Lingua::PtPt, "A bateria não chega.", Topic::Energy, None),
            (
                Lingua::PtPt,
                "Não consigo travar na curva 4.",
                Topic::Braking,
                Some(4),
            ),
            (
                Lingua::PtBr,
                "Não dá pra frear nos cinquenta.",
                Topic::Braking,
                None,
            ),
            (
                Lingua::PtBr,
                "Os pneus não têm aderência.",
                Topic::Tyres,
                None,
            ),
            (Lingua::PtBr, "A bateria não chega.", Topic::Energy, None),
            (
                Lingua::EsEs,
                "No puedo frenar a los cincuenta.",
                Topic::Braking,
                None,
            ),
            (
                Lingua::EsEs,
                "Los neumáticos no tienen agarre.",
                Topic::Tyres,
                None,
            ),
            (Lingua::EsEs, "La batería no llega.", Topic::Energy, None),
            (
                Lingua::EnGb,
                "I can't brake at fifty.",
                Topic::Braking,
                None,
            ),
            (Lingua::EnGb, "The tyres have no grip.", Topic::Tyres, None),
            (Lingua::EnGb, "The battery won't last.", Topic::Energy, None),
            // Com palavras de um pedido curto pelo meio.
            (Lingua::EnGb, "I can't save the tyres.", Topic::Tyres, None),
            (
                Lingua::EnGb,
                "The battery isn't louder.",
                Topic::Energy,
                None,
            ),
            (
                Lingua::EsEs,
                "No puedo ahorrar combustible.",
                Topic::Fuel,
                None,
            ),
            (
                Lingua::PtPt,
                "Não consigo poupar pneus.",
                Topic::Tyres,
                None,
            ),
            (
                Lingua::PtPt,
                "Não consigo travar mais devagar.",
                Topic::Braking,
                None,
            ),
        ] {
            let mut p = crate::DriverPrefs::default();
            assert_eq!(answer(&mut p, heard, l), NOT_UNDERSTOOD, "{l:?}: {heard}");
            assert_eq!(p, crate::DriverPrefs::default(), "{l:?}: {heard}");
            assert_eq!(
                complaint(heard, l),
                Some(Complaint { topic, corner }),
                "{l:?}: {heard}"
            );
        }
    }

    #[test]
    fn muting_and_bringing_back_works_in_the_four_languages() {
        for (l, mute, unmute) in [
            (
                Lingua::PtPt,
                "não me fales dos pneus",
                "volta a falar dos pneus",
            ),
            (
                Lingua::PtBr,
                "não fala dos pneus",
                "volte a falar dos pneus",
            ),
            (
                Lingua::EsEs,
                "no me hables de los neumáticos",
                "vuelve a hablar de los neumáticos",
            ),
            (
                Lingua::EnGb,
                "stop talking about the tyres",
                "talk about the tyres again",
            ),
        ] {
            let mut p = crate::DriverPrefs::default();
            assert_eq!(answer(&mut p, mute, l), "Combinado, deixo de falar disso.");
            assert_eq!(p.muted().collect::<Vec<_>>(), [Topic::Tyres], "{mute}");
            assert_eq!(complaint(mute, l), None, "{mute}");
            assert_eq!(answer(&mut p, unmute, l), "Combinado, volto a falar disso.");
            assert_eq!(p, crate::DriverPrefs::default(), "{unmute}");
            assert_eq!(complaint(unmute, l), None, "{unmute}");
        }
    }

    /// Quem não ouve ou não percebe pede para mudar a voz: essa negação não trava o pedido.
    /// Nas outras, e nos modos, continua a travar.
    #[test]
    fn who_cannot_hear_can_still_change_the_voice() {
        for (l, heard, reply) in [
            (
                Lingua::EnGb,
                "I can't hear you, louder.",
                "Volume mais alto.",
            ),
            (
                Lingua::EnGb,
                "Can't hear you, louder please.",
                "Volume mais alto.",
            ),
            (
                Lingua::EnGb,
                "I can't hear you, volume up.",
                "Volume mais alto.",
            ),
            (
                Lingua::EnGb,
                "i cannot hear you louder",
                "Volume mais alto.",
            ),
            (Lingua::EnGb, "cant hear talk slower", "Falo mais devagar."),
            (Lingua::EsEs, "No te oigo, más alto.", "Volume mais alto."),
            (Lingua::PtPt, "Não te ouço, mais alto.", "Volume mais alto."),
            // Não é a voz que o piloto quer mudar.
            (
                Lingua::EnGb,
                "I didn't understand race mode",
                NOT_UNDERSTOOD,
            ),
            (Lingua::EnGb, "The tyres aren't louder.", NOT_UNDERSTOOD),
            (
                Lingua::EnGb,
                "I can hear you, don't talk faster",
                NOT_UNDERSTOOD,
            ),
            (Lingua::EsEs, "No entiendo el modo carrera.", NOT_UNDERSTOOD),
        ] {
            let mut p = crate::DriverPrefs::default();
            assert_eq!(answer(&mut p, heard, l), reply, "{l:?}: {heard}");
        }
    }

    #[test]
    fn a_question_is_not_a_complaint() {
        for (l, t) in [
            (Lingua::PtPt, "Os pneus não têm aderência?"),
            (Lingua::PtPt, "porque é que os pneus não têm aderência"),
            (Lingua::PtBr, "por que os pneus não têm aderência"),
            (Lingua::EsEs, "¿Por qué los neumáticos no tienen agarre?"),
            (Lingua::EsEs, "por qué los neumáticos no tienen agarre"),
            (Lingua::EnGb, "why can't I brake later"),
            (Lingua::PtPt, ""),
        ] {
            assert_eq!(complaint(t, l), None, "{t}");
        }
        assert!(complaint("por favor, os pneus não têm aderência", Lingua::PtPt).is_some());
    }

    #[test]
    fn cancelling_or_asking_never_changes_the_mode() {
        // Casos do revisor: com a tolerância, estas frases mudavam o modo ao contrário.
        for t in [
            "para de poupar pneus",
            "sai do modo atacar",
            "esquece o modo corrida",
            "acabou o modo qualificação",
            "devo poupar pneus?",
            "poupar pneus ou atacar?",
        ] {
            assert!(
                !matches!(pt(t), VoiceRequest::Command(_)),
                "{t} → {:?}",
                pt(t)
            );
        }
        for t in [
            "stop attack mode",
            "quit race mode",
            "cancel fuel saving",
            "should I save the tyres?",
            "is it louder now",
        ] {
            assert_eq!(interpret(t, Lingua::EnGb), VoiceRequest::Unknown, "{t}");
        }
        assert_eq!(
            interpret("modo carrera para la última vuelta", Lingua::EsEs),
            VoiceRequest::Command("modo corrida")
        );
        for t in ["deja de ahorrar combustible", "sal del modo ataque"] {
            assert_eq!(interpret(t, Lingua::EsEs), VoiceRequest::Unknown, "{t}");
        }
    }

    #[test]
    fn radio_talk_is_not_a_request() {
        // Conversa normal de rádio (casos do revisor) não vira pedido curto.
        for t in [
            "muda para o modo de energia máximo",
            "modo de energia médio",
            "o carro à direita",
            "estou a perder na direita",
            "o volume está mais alto que o jogo",
            "a pressão está mais alta",
            "Bandeira vermelha, volta às boxes",
        ] {
            assert!(
                !matches!(
                    pt(t),
                    VoiceRequest::Command(_) | VoiceRequest::Repeat | VoiceRequest::BestLap
                ),
                "{t} → {:?}",
                pt(t)
            );
        }
        assert!(!matches!(
            interpret("pode atacar", Lingua::PtBr),
            VoiceRequest::Command(_)
        ));
    }

    #[test]
    fn unrelated_words_are_not_requests() {
        for t in ["Música,", "E aí!", "o carro da frente travou cedo", "modo"] {
            assert!(
                matches!(pt(t), VoiceRequest::Free(_)),
                "{t} não devia ser um pedido curto"
            );
        }
        assert_eq!(
            interpret("hello there", Lingua::EnGb),
            VoiceRequest::Unknown
        );
    }

    #[test]
    fn best_lap_is_said_with_recorded_pieces() {
        let t = best_lap_call(3, 83_456).unwrap();
        assert_eq!(t, "A tua melhor volta foi a volta 3: 1:23,456.");
        assert_eq!(
            best_lap_pieces(&t).unwrap(),
            [
                "summary.best_lap.3",
                "time.min.1",
                "time.sec.23",
                "time.end.5"
            ]
        );
        let t = best_lap_call(12, 58_031).unwrap();
        assert_eq!(
            best_lap_pieces(&t).unwrap(),
            ["summary.best_lap.12", "time.sec.58", "time.end.0"]
        );
        assert_eq!(best_lap_call(0, 83_456), None);
        assert_eq!(best_lap_call(121, 83_456), None);
        assert_eq!(best_lap_call(3, 0), None);
        assert_eq!(best_lap_call(3, 600_000), None);
        // Tudo o que se escreve tem pedaços: até ao último tempo, e nenhum depois.
        assert!(best_lap_pieces(&best_lap_call(3, 599_949).unwrap()).is_some());
        assert_eq!(best_lap_call(3, 599_950), None);
        assert_eq!(
            best_lap_pieces("A tua melhor volta foi a volta 03: 1:23,456."),
            None
        );
        assert_eq!(
            best_lap_pieces("A tua melhor volta foi a volta 200: 1:23,456."),
            None
        );
    }

    #[test]
    fn every_command_is_understood_by_apply_command() {
        // Cada pedido curto, passado a `apply_command`, muda mesmo alguma coisa (e a
        // resposta é uma frase gravada).
        for (_, act) in PT.iter().chain(BR).chain(ES).chain(EN) {
            if let Act::Cmd(c) = act {
                let mut p = crate::DriverPrefs::default();
                match p.apply_command(c) {
                    crate::PrefChange::Applied(r) => {
                        assert!(crate::speech::pieces(&r).is_some(), "{c} → {r}")
                    }
                    other => panic!("{c} → {other:?}"),
                }
            }
        }
    }
}
