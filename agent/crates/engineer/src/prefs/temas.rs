//! O que uma frase do piloto diz sobre um tema (pneus, travagem, bateria…): deixar de falar
//! dele, voltar a falar dele, ou uma queixa.
//!
//! **Só cala um tema quem o pede com uma negação e um verbo de falar:** "não me fales dos
//! pneus", "para de falar da travagem", "chega de avisos de combustível". "Os pneus não têm
//! aderência" também tem um tema e uma negação, mas é uma queixa: antes desligava os avisos
//! de pneus, e ficava guardado.
//!
//! **Na dúvida não se cala nada: pede-se para repetir.** O resto da frase pode virar o pedido
//! ao contrário ("não quero que os avisos dos pneus **parem**", "**nunca te disse** para não
//! falares dos pneus") ou falar só da hora ou da maneira ("não me avises **tão tarde**", "não
//! me fales **na** travagem"): ver [`Pedido::Duvida`].
//!
//! As palavras de cada língua estão em listas fechadas ([`PT`] serve o português de Portugal
//! e o do Brasil).

use super::Topic;
use crate::Lingua;
use crate::voice_request::sem_acento;

/// Uma palavra da frase, em minúsculas e sem acentos.
struct Palavra {
    w: String,
    /// Havia pontuação antes dela (começa outra parte da frase).
    corte: bool,
}

/// Começo de "por favor" e "please".
const CORTESIA: [&str; 2] = ["por", "please"];
/// "se faz favor" é um pedido, não uma condição.
const FAVOR: [&str; 3] = ["faz", "fizer", "fizeres"];
/// "**o** engenheiro não fala": conta o que se passa. Sem artigo, chama por ele.
const ARTIGOS: [&str; 4] = ["o", "a", "el", "the"];
/// Entre "onde" e o verbo: "onde (é que devo) travar", "where (I should) brake".
const DEVO: [&str; 16] = [
    "e", "que", "eu", "devo", "tenho", "de", "debo", "tengo", "hay", "ha", "to", "i", "should",
    "need", "have", "para",
];
/// O que pode fechar "não quero avisos dos pneus (agora)" sem mudar o pedido.
const AGORA: [&str; 16] = [
    "agora",
    "hoje",
    "durante",
    "nesta",
    "corrida",
    "qualificacao",
    "ahora",
    "hoy",
    "carrera",
    "clasificacion",
    "now",
    "today",
    "in",
    "during",
    "this",
    "race",
];

/// Lista fechada de palavras.
type Lista = &'static [&'static str];

/// As palavras de uma língua.
struct Falas {
    /// Negações que pedem silêncio quando vêm com um verbo de falar.
    nega: Lista,
    /// Negações de uma queixa.
    queixa: Lista,
    /// "sem": só é queixa com um tema ("sem bateria").
    sem: Lista,
    /// "para de", "chega de": pedem silêncio com um verbo de falar ou com "avisos".
    para: Lista,
    /// O que liga [`Self::para`] ao verbo ("de", "com"). Vazia: nada (inglês).
    para_liga: Lista,
    /// O que pode vir entre a negação e o verbo: "não (me voltes a) falar".
    antes: Lista,
    /// Destas, as que dizem que é um pedido: "não (quero) avisos".
    quer: Lista,
    /// Verbos de falar em formas que só servem para pedir ("não fales").
    verbos: Lista,
    /// Formas que também contam o que se passa ("ele não fala dos pneus"): só valem no
    /// princípio da frase.
    duvidosos: Lista,
    /// Formas que só contam o que se passa ("não me **falas** dos pneus").
    contam: Lista,
    /// O que pode estar antes de [`Self::duvidosos`] ("por favor, não fala…").
    comeco: Lista,
    /// "não quero **saber** dos pneus": só depois de [`Self::quer`].
    saber: Lista,
    /// "avisos", "conselhos": só depois de [`Self::quer`] ou de [`Self::para`].
    nomes: Lista,
    /// O tema vem antes do nome ("the **tyre** warnings").
    tema_primeiro: bool,
    /// Verbos de falar que pedem preposição ("tell me about": "don't tell me the tyres are
    /// gone" é um desabafo).
    com_prep: Lista,
    /// Uma pergunta ou uma condição: "**porque** não falas dos pneus", "**se** não me
    /// avisares dos pneus".
    se: Lista,
    /// Quem fala: "não quero que **você** me fale", "**ele** para de falar".
    sujeito: Lista,
    prep: Lista,
    /// Destas, as que na travagem e no acelerador dizem quando ("não me fales **na**
    /// travagem") e não de quê.
    lugar: Lista,
    /// "não me fales de nada **menos** dos pneus": é o único tema que se quer ouvir.
    menos: Lista,
    /// A hora ou a maneira: "não me avises da travagem tão **tarde**".
    hora: Lista,
    /// "não me digas **onde** travar".
    onde: Lista,
    /// Começos dos verbos que valem antes de [`Self::onde`].
    dizer: Lista,
    /// "não me fales da travagem **nem** me fales dos pneus".
    nem: Lista,
    liga: Lista,
    /// Palavras que não mudam nada entre o verbo e o tema.
    enche: Lista,
    /// "os pneus, não me fales **deles**".
    retoma: Lista,
    /// Começam outra parte da frase.
    mas: Lista,
    /// Começam outra parte, se até aí não houve negação ("fala mais alto **que** não ouço").
    que: Lista,
    /// Começos de palavras de quem não ouviu ou não percebeu (não é uma queixa do carro).
    ouvir: Lista,
    /// "não te **preocupes** com os pneus": também não é uma queixa.
    preocupar: &'static str,
    medo: &'static str,
    /// Voltar a falar: "**volta** a falar".
    volta: Lista,
    /// "**podes** falar".
    pode: Lista,
    /// Os verbos que valem depois de [`Self::pode`].
    falar: Lista,
    /// Pares que chegam sozinhos: "fala-me", "quero saber".
    pares: &'static [(&'static str, &'static str)],
    /// "outra vez", "de novo", com um verbo de falar.
    de_novo: &'static [(&'static str, &'static str)],
    curva: Lista,
    /// Começos de palavra, palavras inteiras e o tema delas.
    temas: &'static [(Lista, Lista, Topic)],
    /// De um a vinte; `|` separa as formas do mesmo número.
    numeros: Lista,
}

const PT: Falas = Falas {
    nega: &["nao", "nunca"],
    queixa: &["nao", "nunca", "jamais"],
    sem: &["sem"],
    para: &["para", "pare", "parem", "deixa", "deixe", "chega", "basta"],
    para_liga: &["de", "com"],
    antes: &[
        "me",
        "nos",
        "te",
        "mais",
        "nada",
        "quero",
        "queria",
        "que",
        "preciso",
        "precisas",
        "precisa",
        "tens",
        "tem",
        "de",
        "a",
        "o",
        "os",
        "as",
        "esses",
        "essas",
        "estes",
        "estas",
        "teus",
        "tuas",
        "seus",
        "suas",
        "volta",
        "voltes",
        "volte",
        "tornes",
        "torne",
        "fiques",
        "fica",
        "fique",
        "ficar",
        "estejas",
        "esteja",
        "vale",
        "pena",
        "e",
        "necessario",
        "des",
        "deem",
        "ouvir",
    ],
    quer: &["quero", "queria", "preciso", "des", "deem"],
    verbos: &[
        "fales",
        "fale",
        "falem",
        "falar",
        "falares",
        "falando",
        "digas",
        "diga",
        "digam",
        "dizer",
        "dizeres",
        "dizendo",
        "avises",
        "avise",
        "avisem",
        "avisar",
        "avisares",
        "avisando",
        "informes",
        "informe",
        "informar",
        "menciones",
        "mencione",
        "mencionar",
        "comentes",
        "comente",
        "comentar",
    ],
    duvidosos: &["fala", "diz", "avisa", "informa", "menciona", "comenta"],
    contam: &[
        "falas", "dizes", "avisas", "falaste", "disseste", "avisaste",
    ],
    comeco: &[
        "favor",
        "ok",
        "entao",
        "olha",
        "pronto",
        "agora",
        "e",
        "mas",
        "pa",
        "bom",
        "cara",
        "engenheiro",
    ],
    saber: &["saber", "ouvir"],
    nomes: &[
        "aviso",
        "avisos",
        "conselho",
        "conselhos",
        "mensagem",
        "mensagens",
        "dica",
        "dicas",
        "conversa",
        "conversas",
        "informacao",
        "informacoes",
    ],
    tema_primeiro: false,
    com_prep: &[],
    se: &["se", "caso", "porque", "quem"],
    sujeito: &["voce", "vc", "tu", "ele", "ela"],
    prep: &[
        "de", "do", "da", "dos", "das", "sobre", "em", "no", "na", "nos", "nas", "com",
    ],
    lugar: &["em", "no", "na", "nos", "nas"],
    menos: &[
        "so", "menos", "exceto", "excepto", "salvo", "senao", "apenas",
    ],
    hora: &[
        "tao", "tarde", "cedo", "alto", "baixo", "depressa", "devagar", "vezes", "tanto", "sempre",
        "hora", "ultimo", "cima", "meio", "antes", "depois", "saida", "enquanto",
    ],
    onde: &["onde", "quando", "como"],
    dizer: &["diz", "dig", "avis", "inform", "saber"],
    nem: &["nem"],
    liga: &["e", "nem", "ou"],
    enche: &[
        "comigo",
        "connosco",
        "conosco",
        "o",
        "a",
        "os",
        "as",
        "me",
        "mais",
        "nada",
        "por",
        "favor",
        "meu",
        "minha",
        "meus",
        "minhas",
        "teu",
        "tua",
        "teus",
        "tuas",
        "seu",
        "sua",
        "seus",
        "suas",
        "esse",
        "essa",
        "esses",
        "essas",
        "este",
        "esta",
        "estes",
        "estas",
        "pista",
        "curva",
        "curvas",
        "avisos",
        "conselhos",
        "ouvir",
        "falar",
    ],
    retoma: &[
        "deles", "delas", "dele", "dela", "disso", "disto", "nisso", "nisto", "isso", "isto",
    ],
    mas: &["mas", "porem"],
    que: &["que", "porque", "pois", "senao"],
    ouvir: &[
        "ouc",
        "oic",
        "ouv",
        "perceb",
        "entend",
        "compreend",
        "escut",
    ],
    preocupar: "preocup",
    medo: "medo",
    volta: &["volta", "volte", "voltar", "voltes"],
    pode: &["podes", "pode"],
    falar: &["falar"],
    pares: &[
        ("fala", "me"),
        ("fale", "me"),
        ("avisa", "me"),
        ("avise", "me"),
        ("quero", "saber"),
    ],
    de_novo: &[("outra", "vez"), ("de", "novo")],
    curva: &["curva"],
    temas: &[
        (
            &["trava", "travo", "frenag", "frea", "freio", "placa"],
            &[],
            Topic::Braking,
        ),
        (&["velocidade"], &["kmh"], Topic::CornerSpeed),
        (&["acelera"], &[], Topic::Throttle),
        (&["mudanc", "caixa", "marcha", "cambio"], &[], Topic::Gears),
        (&["energia", "bateria", "overtake"], &["ers"], Topic::Energy),
        (&["pneu"], &[], Topic::Tyres),
        (&["combustivel", "gasolina"], &["fuel"], Topic::Fuel),
        (&["diferenc"], &["gap", "gaps"], Topic::Gaps),
        // "cansaço" e "pausa(s)"; nunca "cansado" (é o piloto a descrever-se, não um tema).
        (&["cansac"], &["pausa", "pausas"], Topic::Fatigue),
        (&["limite"], &[], Topic::TrackLimits),
        (
            &["bandeira", "seguranca", "acidente", "penaliza"],
            &[],
            Topic::Safety,
        ),
    ],
    numeros: &[
        "um",
        "dois",
        "tres",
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
        "catorze|quatorze",
        "quinze",
        "dezasseis|dezesseis",
        "dezassete|dezessete",
        "dezoito",
        "dezanove|dezenove",
        "vinte",
    ],
};

const ES: Falas = Falas {
    nega: &["no", "nunca"],
    queixa: &["no", "nunca", "jamas", "tampoco"],
    sem: &["sin"],
    para: &["para", "pare", "deja", "deje", "basta"],
    para_liga: &["de", "con"],
    antes: &[
        "me",
        "nos",
        "te",
        "mas",
        "nada",
        "quiero",
        "queria",
        "que",
        "necesito",
        "necesitas",
        "hace",
        "falta",
        "de",
        "a",
        "los",
        "las",
        "esos",
        "esas",
        "estos",
        "estas",
        "tus",
        "sus",
        "vuelvas",
        "vuelva",
        "es",
        "necesario",
        "des",
        "oir",
        "escuchar",
    ],
    quer: &["quiero", "queria", "necesito", "des"],
    verbos: &[
        "hables",
        "hable",
        "hablen",
        "hablar",
        "hablarme",
        "hablando",
        "digas",
        "diga",
        "digan",
        "decir",
        "decirme",
        "avises",
        "avise",
        "avisen",
        "avisar",
        "avisarme",
        "informes",
        "informe",
        "informar",
        "informarme",
        "menciones",
        "mencione",
        "mencionar",
        "comentes",
        "comente",
        "comentar",
    ],
    duvidosos: &[],
    contam: &["hablas", "dices", "dice", "avisas", "avisa"],
    comeco: &["ingeniero"],
    saber: &["saber", "oir", "escuchar"],
    nomes: &[
        "aviso",
        "avisos",
        "consejo",
        "consejos",
        "mensaje",
        "mensajes",
        "charla",
        "informacion",
    ],
    tema_primeiro: false,
    com_prep: &[],
    se: &["si", "porque", "quien"],
    sujeito: &["tu", "usted", "el", "ella"],
    prep: &["de", "del", "sobre", "en", "con"],
    lugar: &["en"],
    menos: &["solo", "menos", "excepto", "salvo", "sino"],
    hora: &[
        "tan", "tarde", "pronto", "alto", "bajo", "rapido", "despacio", "veces", "tanto",
        "siempre", "hora", "ultimo", "encima", "medio", "antes", "despues", "salida", "mientras",
    ],
    onde: &["donde", "cuando", "como"],
    dizer: &["dig", "dec", "avis", "inform", "saber"],
    nem: &["ni"],
    liga: &["y", "e", "ni", "o"],
    enche: &[
        "conmigo", "el", "la", "los", "las", "lo", "me", "mas", "nada", "por", "favor", "mi",
        "mis", "tu", "tus", "su", "sus", "ese", "esa", "esos", "esas", "este", "esta", "estos",
        "estas", "pista", "curva", "curvas", "avisos", "consejos", "hablar", "oir",
    ],
    retoma: &["ellos", "ellas", "ello", "eso", "esto"],
    mas: &["pero"],
    que: &["que", "porque", "pues"],
    ouvir: &["oig", "oid", "oye", "oir", "entiend", "entend", "escuch"],
    preocupar: "preocup",
    medo: "miedo",
    volta: &["vuelve", "vuelva", "volver"],
    pode: &["puedes", "puede"],
    falar: &["hablar", "hablarme", "habla", "hablame", "avisame"],
    pares: &[],
    de_novo: &[("otra", "vez"), ("de", "nuevo")],
    curva: &["curva"],
    temas: &[
        (&["fren", "placa"], &[], Topic::Braking),
        (&["velocidad"], &[], Topic::CornerSpeed),
        (&["aceler"], &[], Topic::Throttle),
        (&["marcha", "cambio"], &["caja"], Topic::Gears),
        (&["energia", "bateria", "overtake"], &["ers"], Topic::Energy),
        (&["neumatic"], &["goma", "gomas"], Topic::Tyres),
        (&["combustible", "gasolina"], &[], Topic::Fuel),
        (&["diferenci"], &["gap", "gaps"], Topic::Gaps),
        (
            &["cansanci", "fatiga"],
            &["pausa", "pausas"],
            Topic::Fatigue,
        ),
        (&["limite"], &[], Topic::TrackLimits),
        (
            &["bandera", "seguridad", "accidente", "penaliza", "sancion"],
            &[],
            Topic::Safety,
        ),
    ],
    numeros: &[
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
        "dieciseis",
        "diecisiete",
        "dieciocho",
        "diecinueve",
        "veinte",
    ],
};

const EN: Falas = Falas {
    // "do not" chega aqui como "dont" (ver `palavras`).
    nega: &["dont", "never"],
    queixa: &[
        "dont", "never", "no", "not", "cant", "cannot", "wont", "isnt", "arent", "wasnt", "doesnt",
        "didnt", "havent", "hasnt", "couldnt", "wouldnt", "aint",
    ],
    sem: &["without"],
    para: &["stop", "quit"],
    para_liga: &[],
    antes: &[
        "me", "us", "want", "need", "to", "you", "any", "more", "the", "those", "these", "your",
        "keep", "with", "all", "give", "hear", "anything",
    ],
    quer: &["want", "need", "give"],
    verbos: &[
        "talking",
        "telling",
        "mentioning",
        "speaking",
        "warning",
        "saying",
        "reminding",
    ],
    duvidosos: &["talk", "tell", "mention", "speak", "warn", "say", "remind"],
    contam: &["told"],
    comeco: &[
        "please", "ok", "okay", "and", "so", "now", "just", "but", "mate", "hey", "engineer",
    ],
    saber: &["hear", "know"],
    nomes: &[
        "warnings",
        "advice",
        "messages",
        "talk",
        "tips",
        "calls",
        "updates",
        "chat",
        "reminders",
    ],
    tema_primeiro: true,
    com_prep: &[
        "tell",
        "telling",
        "warn",
        "warning",
        "say",
        "saying",
        "remind",
        "reminding",
    ],
    se: &["if", "unless", "why", "did", "who"],
    // "You" já está em `antes`.
    sujeito: &[],
    prep: &["about", "on", "of", "regarding"],
    lugar: &["on"],
    menos: &["except", "but", "only", "other"],
    hora: &[
        "late", "early", "soon", "loud", "loudly", "fast", "slowly", "much", "often", "always",
        "every", "last", "before", "after", "while",
    ],
    onde: &["where", "when", "how"],
    dizer: &["tell", "warn", "remind", "know"],
    nem: &["or", "nor"],
    liga: &["and", "or", "nor"],
    enche: &[
        "the",
        "my",
        "your",
        "me",
        "us",
        "to",
        "more",
        "any",
        "anymore",
        "anything",
        "else",
        "please",
        "corner",
        "track",
        "wear",
        "temperature",
        "temperatures",
        "temps",
        "pressure",
        "pressures",
        "level",
        "usage",
        "point",
        "points",
        "changes",
        "advice",
        "those",
        "these",
    ],
    retoma: &["them", "it", "that", "this"],
    mas: &["but"],
    que: &["because", "since"],
    ouvir: &["hear", "heard", "understand", "understood", "catch"],
    preocupar: "worry",
    medo: "fear",
    volta: &["start", "resume", "back"],
    pode: &["can"],
    falar: &["talk", "mention", "speak"],
    pares: &[],
    de_novo: &[("again", "")],
    curva: &["turn", "corner"],
    temas: &[
        (&["brak"], &[], Topic::Braking),
        (&[], &["speed", "speeds"], Topic::CornerSpeed),
        (&["throttle", "accelerat"], &[], Topic::Throttle),
        (
            &["upshift", "downshift"],
            &["gear", "gears", "gearbox", "gearing"],
            Topic::Gears,
        ),
        (&["batter", "overtake"], &["energy", "ers"], Topic::Energy),
        // "tired" é o piloto; por isso "tire" só como palavra inteira.
        (&["tyre"], &["tire", "tires"], Topic::Tyres),
        (&[], &["fuel", "petrol"], Topic::Fuel),
        (&[], &["gap", "gaps"], Topic::Gaps),
        (&[], &["fatigue", "tiredness", "breaks"], Topic::Fatigue),
        (&["limit"], &[], Topic::TrackLimits),
        (
            &["flag", "penalt", "accident"],
            &["safety", "crash", "crashes"],
            Topic::Safety,
        ),
    ],
    numeros: &[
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
        "twenty",
    ],
};

/// Onde acaba um pedido de silêncio ("não me fales", "chega de avisos").
struct Fim {
    /// A palavra a seguir ao verbo.
    depois: usize,
    /// O tema só conta com uma preposição ("não quero saber **dos** pneus").
    precisa_prep: bool,
    /// Temas ditos antes do nome, em inglês ("stop the **tyre** warnings").
    ja: Vec<Topic>,
    /// O pedido não tem verbo de falar: "não quero **avisos**".
    nome: bool,
}

/// O que quer um pedido de silêncio, visto o resto da frase.
enum Pedido {
    /// Calar estes temas. Nenhum: "não fales mais", "não me digas que os pneus acabaram".
    Calar(Vec<Topic>),
    /// O resto da frase vira o pedido ao contrário, ou só fala da hora ou da maneira.
    Duvida,
}

/// Os temas de um pedido.
#[derive(Default)]
struct Temas {
    temas: Vec<Topic>,
    /// A palavra a seguir ao último tema.
    depois: usize,
    /// Há um tema, mas não é esse que o piloto quer calar.
    duvida: bool,
}

impl Falas {
    fn de(lingua: Lingua) -> &'static Falas {
        match lingua {
            Lingua::PtPt | Lingua::PtBr => &PT,
            Lingua::EsEs => &ES,
            Lingua::EnGb => &EN,
        }
    }

    fn tema(&self, w: &str) -> Option<Topic> {
        self.temas
            .iter()
            .find(|(comecos, inteiras, _)| {
                inteiras.contains(&w) || comecos.iter().any(|c| w.starts_with(c))
            })
            .map(|t| t.2)
    }

    /// O pedido de silêncio que começa na palavra `i`, se houver um.
    fn silencio(&self, p: &[Palavra], i: usize) -> Option<Fim> {
        let w = p[i].w.as_str();
        let anterior = (i > 0 && !p[i].corte).then(|| p[i - 1].w.as_str());
        // "engenheiro, não fala dos pneus" pede; "o engenheiro não fala dos pneus" conta.
        let artigo = i > 1 && !p[i - 1].corte && ARTIGOS.contains(&p[i - 2].w.as_str());
        let chama = anterior.is_some_and(|a| self.comeco.contains(&a));
        let no_comeco = anterior.is_none() || chama && !artigo;
        let mut j = i + 1;
        // "no more tyre warnings": em inglês, "no" só pede silêncio assim.
        let no_more = w == "no" && self.nega.contains(&"dont") && no_comeco;
        let mut quer = false;
        if self.para.contains(&w) || no_more && p.get(j).is_some_and(|x| x.w == "more") {
            if self.para_liga.is_empty() {
                // "you stop talking about the tyres every lap" conta; "(can you) stop…" pede.
                let antes = if i > 1 { p[i - 2].w.as_str() } else { "" };
                let pede = match anterior.unwrap_or("") {
                    "you" => ["can", "could", "would", "will"].contains(&antes),
                    "to" => ["you", "need", "have"].contains(&antes),
                    a => no_comeco || ["can", "should", "must"].contains(&a),
                };
                if !pede {
                    return None;
                }
            } else {
                // "ele para de falar dos pneus", "o engenheiro deixa de falar dos pneus".
                let conta = anterior.is_some_and(|a| a != "tu" && self.sujeito.contains(&a));
                if conta || chama && artigo {
                    return None;
                }
                let liga = p.get(j).filter(|x| !x.corte)?;
                if !self.para_liga.contains(&liga.w.as_str()) {
                    return None;
                }
                j += 1;
            }
            quer = true;
        } else if !self.nega.contains(&w) {
            return None;
        }
        // "não quero ouvir…": o verbo de falar ainda pode vir a seguir ("…falar dos pneus").
        let mut ouvir = None;
        while j < p.len() && !p[j].corte && j <= i + 8 {
            let v = p[j].w.as_str();
            // "Talk" é as duas coisas: aí conta como verbo.
            let nome = self.nomes.contains(&v) && !self.duvidosos.contains(&v);
            let fim = |precisa_prep| {
                Some(Fim {
                    depois: j + 1,
                    precisa_prep,
                    ja: Vec::new(),
                    nome,
                })
            };
            if quer && self.nomes.contains(&v) {
                return fim(true);
            }
            if self.verbos.contains(&v) {
                return fim(self.com_prep.contains(&v));
            }
            if self.duvidosos.contains(&v) {
                // "nunca fala dos pneus" conta o que se passa; "não fala dos pneus" pede.
                let pede = quer || no_comeco && self.nega.first() == Some(&w);
                return pede.then(|| fim(self.com_prep.contains(&v))).flatten();
            }
            if self.saber.contains(&v) {
                // "i don't hear you talking about the tyres" não pede nada.
                if !quer {
                    break;
                }
                ouvir = fim(true);
            }
            // "não quero que **você** me fale": sem o "quero", conta o que se passa.
            if !(self.antes.contains(&v) || quer && self.sujeito.contains(&v)) {
                if quer && self.tema_primeiro && self.tema(v).is_some() {
                    return self.tema_antes_do_nome(p, j);
                }
                break;
            }
            quer |= self.quer.contains(&v);
            j += 1;
        }
        ouvir
    }

    /// "(stop the) tyre and brake warnings": os temas e, a fechar, o nome.
    fn tema_antes_do_nome(&self, p: &[Palavra], mut j: usize) -> Option<Fim> {
        let mut ja = Vec::new();
        while let Some(x) = p.get(j).filter(|x| !x.corte) {
            let w = x.w.as_str();
            if self.nomes.contains(&w) && !self.liga.contains(&p[j - 1].w.as_str()) {
                let mut depois = j + 1;
                // "(stop the tyre warnings) and the braking advice".
                let liga = |x: &Palavra| !x.corte && self.liga.contains(&x.w.as_str());
                if p.get(depois).is_some_and(liga)
                    && let Some(mais) = self.tema_antes_do_nome(p, depois + 1)
                {
                    mais.ja.into_iter().for_each(|t| junta(&mut ja, t));
                    depois = mais.depois;
                }
                return Some(Fim {
                    depois,
                    precisa_prep: true,
                    ja,
                    nome: true,
                });
            }
            match self.tema(w) {
                Some(t) => junta(&mut ja, t),
                None if self.liga.contains(&w) || self.enche.contains(&w) => {}
                None => return None,
            }
            j += 1;
        }
        None
    }

    /// Os temas a seguir ao verbo: "(não me fales) dos pneus nem da travagem". Pára na
    /// primeira palavra que já é outra conversa. `sobre`: "(advice) on braking" é sobre a
    /// travagem, e não enquanto se trava.
    fn a_seguir(&self, p: &[Palavra], inicio: usize, precisa_prep: bool, sobre: bool) -> Temas {
        let mut out = Temas {
            depois: inicio,
            ..Temas::default()
        };
        let (mut prep, mut lugar, mut nem, mut estranha) = (false, false, false, false);
        for k in inicio..p.len() {
            let w = p[k].w.as_str();
            let e_prep = self.prep.contains(&w);
            let tema = self.tema(w);
            let primeiro = out.temas.is_empty();
            if p[k].corte {
                // "dos pneus, da travagem" continua; "da travagem, os pneus não…" não.
                let continua = e_prep || !primeiro && (self.liga.contains(&w) || tema.is_some());
                if !continua && !CORTESIA.contains(&w) {
                    break;
                }
                (prep, lugar) = (false, false);
            }
            if e_prep {
                prep = true;
                lugar |= !sobre && self.lugar.contains(&w);
            } else if self.liga.contains(&w) {
                (prep, lugar) = (false, false);
                nem = self.nem.contains(&w);
            } else if let Some(t) = tema {
                // "não me fales na travagem", "don't talk to me on the brakes".
                if lugar && matches!(t, Topic::Braking | Topic::Throttle) {
                    out.duvida = primeiro;
                    break;
                }
                // Sem preposição ("a velocidade"), a frase tem de acabar ali: em "e os pneus
                // não têm aderência", os pneus já são outra conversa.
                let conta = prep || self.fecha(p, k + 1, primeiro) && !(precisa_prep && primeiro);
                if !conta {
                    break;
                }
                junta(&mut out.temas, t);
                out.depois = k + 1;
                (prep, lugar, nem) = (false, false, false);
            } else if self.enche.contains(&w) || nem && !primeiro && self.de_falar(w) {
                // "nem (me fales) dos pneus".
            } else if primeiro && (self.menos.contains(&w) || w == "que" && k > inicio) {
                // "de nada **menos** dos pneus", "de nada más **que** de los neumáticos".
                out.duvida = true;
                break;
            } else if primeiro
                && prep
                && !estranha
                && p.get(k + 1)
                    .is_some_and(|x| !x.corte && self.prep.contains(&x.w.as_str()))
            {
                // "do desgaste dos pneus", "da temperatura dos travões".
                estranha = true;
            } else {
                break;
            }
        }
        out
    }

    fn de_falar(&self, w: &str) -> bool {
        [self.verbos, self.duvidosos, self.quer, self.saber]
            .iter()
            .any(|l| l.contains(&w))
    }

    /// Dizer ou avisar, e não só falar: "não me **digas** que os pneus acabaram".
    fn diz(&self, w: &str) -> bool {
        self.dizer.iter().any(|d| w.starts_with(d))
    }

    /// "(não me digas) onde travar", "(don't tell me) when to brake", "(não me avises) para
    /// travar": o tema é o verbo, e a frase tem de acabar ali. "Não me digas para travar mais
    /// tarde" é um desabafo.
    fn onde_travar(&self, p: &[Palavra], inicio: usize) -> Option<Temas> {
        let w = |k: usize| p.get(k).filter(|x| !x.corte).map_or("", |x| x.w.as_str());
        let mut k = inicio;
        while self.enche.contains(&w(k)) && !(w(k) == "to" && self.tema(w(k + 1)).is_some()) {
            k += 1;
        }
        let onde = self.onde.contains(&w(k));
        if !onde && !["para", "pra", "to"].contains(&w(k)) {
            return None;
        }
        // "não me **fales** quando travar" é enquanto trava; "não me **digas** quando travar" não.
        let diz = self.diz(&p[inicio - 1].w);
        let mut out = Temas::default();
        let mut verbo = false;
        loop {
            if self.onde.contains(&w(k)) || out.temas.is_empty() {
                k += 1;
            }
            while DEVO.contains(&w(k)) {
                k += 1;
            }
            verbo |= w(k).ends_with('r') || ["to", "should"].contains(&p[k - 1].w.as_str());
            let certo = diz && verbo && self.fecha(p, k + 1, onde);
            let Some(t) = self.tema(w(k)).filter(|_| certo) else {
                break;
            };
            junta(&mut out.temas, t);
            k += 1;
            out.depois = k;
            if !self.liga.contains(&w(k)) {
                break;
            }
            k += 1;
        }
        out.duvida = out.temas.is_empty();
        (onde || !out.duvida).then_some(out)
    }

    /// A parte da frase acaba na palavra `k`, ou continua com uma ligação. No primeiro tema
    /// também com uma preposição ("as diferenças **para** trás", "a velocidade **na** curva").
    fn fecha(&self, p: &[Palavra], k: usize, primeiro: bool) -> bool {
        p.get(k).is_none_or(|x| {
            let w = x.w.as_str();
            x.corte
                || self.liga.contains(&w)
                || CORTESIA.contains(&w)
                || self.de_novo.iter().any(|(a, _)| *a == w)
                || primeiro && (self.prep.contains(&w) || w == "para")
        })
    }

    /// Os temas ditos antes do pedido: "dos pneus não me fales", "a travagem, não me fales
    /// mais disso". Só quando a frase não tem mais nada.
    fn antes_do_pedido(&self, p: &[Palavra], i: usize, depois: usize) -> Temas {
        let sem_mais = |x: &Palavra| {
            let w = x.w.as_str();
            self.prep.contains(&w) || self.enche.contains(&w) || self.liga.contains(&w)
        };
        let mut out = Temas {
            depois,
            ..Temas::default()
        };
        let resto = p[depois..]
            .iter()
            .take_while(|x| !x.corte)
            .all(|x| sem_mais(x) || self.retoma.contains(&x.w.as_str()));
        if !resto || i == 0 {
            return out;
        }
        let inicio = (0..i).rev().find(|&k| k == 0 || p[k].corte).unwrap_or(0);
        let mut lugar = false;
        for x in &p[inicio..i] {
            lugar |= self.lugar.contains(&x.w.as_str());
            match self.tema(&x.w) {
                // "na travagem não me fales".
                Some(Topic::Braking | Topic::Throttle) if lugar => out.duvida = true,
                Some(t) => junta(&mut out.temas, t),
                None if sem_mais(x) => {}
                None => {
                    out.temas.clear();
                    out.duvida = false;
                    return out;
                }
            }
        }
        out
    }

    /// A palavra `k` começa uma condição ou uma pergunta: "se não me avisares", "por que".
    fn condicao(&self, w: &[&str], k: usize) -> bool {
        let seguinte = w.get(k + 1).copied().unwrap_or("");
        self.se.contains(&w[k]) && !FAVOR.contains(&seguinte) || w[k] == "por" && seguinte == "que"
    }

    /// O que vem antes, na mesma parte da frase, vira o pedido ao contrário: "nunca te disse
    /// para não falares", "se não me avisares", "o pior é não me avisares". `desde`: onde
    /// acabou o pedido anterior, que não conta como negação.
    fn ao_contrario(&self, p: &[Palavra], i: usize, desde: usize, depois: usize) -> bool {
        let inicio = (1..=i)
            .rev()
            .find(|&k| p[k].corte || self.mas.contains(&p[k].w.as_str()))
            .unwrap_or(0);
        let antes: Vec<&str> = p[inicio..i].iter().map(|x| x.w.as_str()).collect();
        if (0..antes.len()).any(|k| self.condicao(&antes, k)) {
            return true;
        }
        let ultima = antes.last().copied().unwrap_or("");
        let verbo = p[depois - 1].w.as_str();
        // "o pior **é não** me avisares dos pneus" (e não "**e não** me avises").
        if ["e", "es"].contains(&ultima)
            && ["r", "res", "rme"].iter().any(|f| verbo.ends_with(f))
            && p[i + 1..depois - 1].iter().all(|x| x.w == "me")
        {
            return true;
        }
        // "não, não me fales" sem a vírgula: repetir não é negar duas vezes.
        let repete = |w: &str| self.nega.contains(&p[i].w.as_str()) && ["nao", "no"].contains(&w);
        !self.liga.contains(&ultima)
            && p[inicio.max(desde).min(i)..i]
                .iter()
                .map(|x| x.w.as_str())
                .rev()
                .skip_while(|w| repete(w))
                .any(|w| self.queixa.contains(&w))
    }

    /// O que vem a seguir à palavra `k`, até começar outra parte da frase. Em "não quero os
    /// avisos dos pneus" (`nome`), "e" não começa outra: "…e os outros avisos parem".
    fn resto<'a>(&self, p: &'a [Palavra], k: usize, nome: bool) -> Vec<&'a str> {
        let outra = |w: &str| {
            self.mas.contains(&w) || self.que.contains(&w) || !nome && self.liga.contains(&w)
        };
        p[k..]
            .iter()
            .take_while(|x| !x.corte)
            .map(|x| x.w.as_str())
            .take_while(|w| !outra(w))
            .collect()
    }

    /// O que vem depois dos temas muda o pedido: "tão tarde", "quando já estou a travar", "se
    /// estiverem bons", "só no fim". Em "não quero os avisos dos pneus" (`nome`), qualquer outra
    /// palavra pode ser "parem": só passa o que não muda nada.
    fn resto_muda(&self, resto: &[&str], nome: bool) -> bool {
        let inocente = |w: &str| {
            [self.enche, self.prep, self.liga, &CORTESIA, &FAVOR, &AGORA]
                .iter()
                .any(|l| l.contains(&w))
                || self.de_novo.iter().any(|(a, b)| *a == w || *b == w)
                || w.parse::<u8>().is_ok()
        };
        (0..resto.len()).any(|k| {
            let w = resto[k];
            // "não me fales dos pneus só da travagem" continua a calar os pneus.
            let so = self.menos.contains(&w) && !resto[k..].iter().any(|x| self.tema(x).is_some());
            self.hora.contains(&w)
                || self.onde.contains(&w)
                || so
                || self.condicao(resto, k)
                || nome && !inocente(w)
        })
    }

    /// "não quero **que os avisos** dos pneus…": falta um verbo, e tanto pode ser "parem" como
    /// "continuem". Em "não quero que me **dês** avisos" não falta.
    fn falta_o_verbo(&self, p: &[Palavra]) -> bool {
        let que = p.iter().rposition(|x| x.w == "que");
        que.is_some_and(|q| !p[q..].iter().any(|x| self.quer.contains(&x.w.as_str())))
    }

    /// Os pedidos de silêncio da frase, e a palavra em que cada um começa.
    fn pedidos(&self, p: &[Palavra]) -> Vec<(usize, Pedido)> {
        let mut out = Vec::new();
        let mut desde = 0;
        for i in 0..p.len() {
            let Some(fim) = self.silencio(p, i) else {
                continue;
            };
            let sobre = fim.nome && self.tema_primeiro && fim.ja.is_empty();
            let mut t = self.a_seguir(p, fim.depois, fim.precisa_prep, sobre);
            if t.temas.is_empty() && fim.ja.is_empty() && !t.duvida {
                t = self
                    .onde_travar(p, fim.depois)
                    .unwrap_or_else(|| self.antes_do_pedido(p, i, fim.depois));
            }
            let mut temas = fim.ja;
            t.temas.into_iter().for_each(|x| junta(&mut temas, x));
            let nome = fim.nome && self.nega.contains(&p[i].w.as_str());
            let resto = self.resto(p, t.depois.max(fim.depois), nome);
            let duvida = t.duvida
                || self.ao_contrario(p, i, desde, fim.depois)
                || nome && self.falta_o_verbo(&p[i..fim.depois])
                || if temas.is_empty() {
                    // "não me fales durante a travagem": fala de falar, não se queixa do carro.
                    !self.diz(&p[fim.depois - 1].w) && resto.iter().any(|w| self.tema(w).is_some())
                } else {
                    self.resto_muda(&resto, nome)
                };
            if duvida {
                out.push((i, Pedido::Duvida));
                continue;
            }
            if !temas.is_empty() {
                desde = t.depois;
            }
            out.push((i, Pedido::Calar(temas)));
        }
        out
    }

    /// Os temas que a frase manda calar.
    fn calar(&self, p: &[Palavra]) -> Vec<Topic> {
        let mut out = Vec::new();
        for (_, pedido) in self.pedidos(p) {
            if let Pedido::Calar(temas) = pedido {
                temas.into_iter().for_each(|t| junta(&mut out, t));
            }
        }
        out
    }

    /// Os temas de que o piloto quer voltar a ouvir falar. Uma parte da frase com negação
    /// nunca liga nada.
    fn ligar(&self, p: &[Palavra]) -> Vec<Topic> {
        let mut out = Vec::new();
        for (a, b) in cortes(p) {
            let c = &p[a..b];
            let e = |k: usize, l: Lista| c.get(k).is_some_and(|x| l.contains(&x.w.as_str()));
            if (0..c.len()).any(|k| e(k, self.queixa)) {
                continue;
            }
            let par = |k: usize, (x, y): (&str, &str)| {
                c[k].w == x && (y.is_empty() || c.get(k + 1).is_some_and(|s| s.w == y))
            };
            let fala = |k: usize| {
                e(k, self.verbos) || e(k, self.duvidosos) || e(k, self.falar) || e(k, self.nomes)
            };
            let perto = |k: usize, l: Lista| (k + 1..=k + 3).any(|j| e(j, l));
            let de_novo = (0..c.len()).any(|k| self.de_novo.iter().any(|&d| par(k, d)))
                && (0..c.len()).any(fala);
            let pede = de_novo
                || (0..c.len()).any(|k| {
                    e(k, self.volta) && (perto(k, self.verbos) || perto(k, self.falar))
                        || e(k, self.pode) && perto(k, self.falar)
                        || self.pares.iter().any(|&d| par(k, d))
                });
            if !pede {
                continue;
            }
            let antes = out.len();
            for x in c {
                if let Some(t) = self.tema(&x.w) {
                    junta(&mut out, t);
                }
            }
            // "volta a falar dos pneus, da travagem e da bateria": a lista continua.
            if out.len() > antes {
                let resto = self.a_seguir(p, b, true, true);
                resto.temas.into_iter().for_each(|t| junta(&mut out, t));
            }
        }
        out
    }

    /// A negação é sobre falar ou não falar, e não sobre o carro: "não pares de falar dos
    /// pneus", "não me falas dos pneus", "não há avisos dos pneus".
    fn sobre_falar(&self, seguintes: &[&str]) -> bool {
        let fala = |w: &&&str| {
            [self.verbos, self.duvidosos, self.falar, self.contam]
                .iter()
                .any(|l| l.contains(w))
        };
        let salta = |w: &&&str| {
            self.antes.contains(w)
                || self.sujeito.contains(w)
                || self.para.contains(w)
                || [
                    "pares", "deixes", "dejes", "esquecas", "esqueca", "olvides", "forget",
                ]
                .contains(w)
        };
        let verbo = seguintes.iter().find(|w| fala(w) || !salta(w));
        verbo.is_some_and(|w| fala(&w)) || seguintes.iter().take(2).any(|w| self.nomes.contains(w))
    }

    /// A palavra `i` nega alguma coisa que não é um pedido de silêncio: uma queixa ("não dá
    /// para travar") ou outra negação ("chega de poupar pneus"). Quem não ouviu ou diz para não
    /// nos preocuparmos não nega nada. `p` é uma parte da frase e `pedidos` os
    /// pedidos de silêncio dela.
    fn nega_outra_coisa(
        &self,
        p: &[Palavra],
        i: usize,
        pedidos: &[(usize, &Pedido)],
    ) -> Option<Nega> {
        let w = p[i].w.as_str();
        let seguintes: Vec<&str> = p[i + 1..]
            .iter()
            .take_while(|x| !x.corte)
            .map(|x| x.w.as_str())
            .collect();
        if seguintes.is_empty() {
            return None;
        }
        if pedidos.iter().any(|x| x.0 == i) {
            // "não me digas que os pneus já acabaram": tem um tema, mas não o manda calar.
            let desabafo = p.iter().any(|x| self.tema(&x.w).is_some())
                && pedidos
                    .iter()
                    .all(|x| matches!(x.1, Pedido::Calar(t) if t.is_empty()));
            return desabafo.then_some(Nega::Queixa);
        }
        if self.queixa.contains(&w) {
            let ouvir = seguintes
                .iter()
                .take(4)
                .any(|s| self.ouvir.iter().any(|o| s.starts_with(o)));
            let preocupa = seguintes
                .iter()
                .take(2)
                .any(|s| s.starts_with(self.preocupar));
            let nega = if self.sobre_falar(&seguintes) {
                Nega::Outra
            } else {
                Nega::Queixa
            };
            return (!ouvir && !preocupa).then_some(nega);
        }
        if self.sem.contains(&w) {
            let tema = p.iter().any(|x| self.tema(&x.w).is_some());
            return (tema && seguintes[0] != self.medo).then_some(Nega::Queixa);
        }
        (self.para.contains(&w) && self.para_liga.first() == Some(&seguintes[0]))
            .then_some(Nega::Outra)
    }

    /// As partes da frase: `(início, fim, o que nega)`.
    fn partes(&self, p: &[Palavra]) -> Vec<(usize, usize, Option<Nega>)> {
        let mut limites = vec![0];
        for k in 1..p.len() {
            let w = p[k].w.as_str();
            let desde = *limites.last().unwrap_or(&0);
            let ja_nega = p[desde..k]
                .iter()
                .any(|x| self.queixa.contains(&x.w.as_str()));
            // "não acho **que** deva travar antes": a negação vale para o resto da frase.
            if p[k].corte || self.mas.contains(&w) || self.que.contains(&w) && !ja_nega {
                limites.push(k);
            }
        }
        limites.push(p.len());
        let pedidos = self.pedidos(p);
        limites
            .windows(2)
            .map(|l| {
                let parte = &p[l[0]..l[1]];
                let aqui: Vec<(usize, &Pedido)> = pedidos
                    .iter()
                    .filter(|x| (l[0]..l[1]).contains(&x.0))
                    .map(|(i, x)| (i - l[0], x))
                    .collect();
                // "não me avises da travagem tão tarde": fala de falar, não se queixa do carro.
                let duvida = aqui.iter().any(|x| matches!(x.1, Pedido::Duvida))
                    && parte.iter().any(|x| self.tema(&x.w).is_some());
                let nega = if duvida {
                    Some(Nega::Outra)
                } else {
                    (0..parte.len()).find_map(|i| self.nega_outra_coisa(parte, i, &aqui))
                };
                (l[0], l[1], nega)
            })
            .collect()
    }
}

/// O que uma parte da frase nega, quando não é um pedido de silêncio.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Nega {
    /// "os pneus não têm aderência"
    Queixa,
    /// "chega de poupar pneus", "não pares de falar dos pneus"
    Outra,
}

/// Os troços entre pontuação.
fn cortes(p: &[Palavra]) -> Vec<(usize, usize)> {
    let mut v: Vec<usize> = (0..p.len()).filter(|&k| k == 0 || p[k].corte).collect();
    v.push(p.len());
    v.windows(2).map(|l| (l[0], l[1])).collect()
}

fn junta(v: &mut Vec<Topic>, t: Topic) {
    if !v.contains(&t) {
        v.push(t);
    }
}

/// As palavras de uma frase (as primeiras 500 letras).
fn palavras(texto: &str) -> Vec<Palavra> {
    let mut out: Vec<Palavra> = Vec::new();
    let (mut atual, mut corte) = (String::new(), false);
    for c in texto
        .chars()
        .take(500)
        .flat_map(char::to_lowercase)
        .chain([' '])
    {
        let c = sem_acento(c);
        if c.is_alphanumeric() {
            atual.push(c);
            continue;
        }
        if matches!(c, '\'' | '’') {
            continue;
        }
        if !atual.is_empty() {
            let w = std::mem::take(&mut atual);
            // "do not talk": o mesmo que "don't talk".
            match out.last_mut() {
                Some(a) if w == "not" && a.w == "do" && !corte => a.w = "dont".into(),
                _ => out.push(Palavra { w, corte }),
            }
            corte = false;
        }
        corte |= matches!(
            c,
            ',' | '.' | ';' | ':' | '!' | '?' | '…' | '(' | ')' | '\n'
        );
    }
    out
}

/// Os temas que esta frase manda calar (vazio: nenhum). Só com negação e verbo de falar.
pub(crate) fn calar(texto: &str, lingua: Lingua) -> Vec<Topic> {
    Falas::de(lingua).calar(&palavras(texto))
}

/// As palavras negam ouvir ou perceber alguma coisa na posição `k`: "I **can't** hear you".
pub(crate) fn nao_ouviu(palavras: &[&str], k: usize, lingua: Lingua) -> bool {
    let ouvir = Falas::de(lingua).ouvir;
    let mut perto = palavras.iter().skip(k + 1).take(3);
    perto.any(|w| ouvir.iter().any(|o| w.starts_with(o)))
}

/// Os temas de que o piloto quer voltar a ouvir falar (vazio: nenhum).
pub(crate) fn ligar(texto: &str, lingua: Lingua) -> Vec<Topic> {
    Falas::de(lingua).ligar(&palavras(texto))
}

/// A frase pede silêncio, com ou sem tema: "não fales mais".
pub(super) fn pede_silencio(texto: &str, lingua: Lingua) -> bool {
    let pedidos = Falas::de(lingua).pedidos(&palavras(texto));
    pedidos.iter().any(|x| matches!(x.1, Pedido::Calar(_)))
}

/// O que sobra da frase sem as partes que negam alguma coisa: em "os pneus não têm
/// aderência, fala mais devagar" sobra "fala mais devagar". `None`: não há nada a tirar.
pub(super) fn sem_queixas(texto: &str, lingua: Lingua) -> Option<Vec<String>> {
    let p = palavras(texto);
    let partes = Falas::de(lingua).partes(&p);
    partes.iter().any(|x| x.2.is_some()).then(|| {
        partes
            .iter()
            .filter(|x| x.2.is_none())
            .map(|&(a, b, _)| {
                let w: Vec<&str> = p[a..b].iter().map(|x| x.w.as_str()).collect();
                w.join(" ")
            })
            .collect()
    })
}

/// A queixa desta frase: o tema (o primeiro que ela diz) e a curva, se disser o número.
pub(crate) fn queixa(texto: &str, lingua: Lingua) -> Option<(Topic, Option<u8>)> {
    let (f, p) = (Falas::de(lingua), palavras(texto));
    if !f.calar(&p).is_empty() || !f.ligar(&p).is_empty() {
        return None;
    }
    let tema = |a: usize, b: usize| p[a..b].iter().find_map(|x| f.tema(&x.w));
    let partes = f.partes(&p);
    let topic = partes.iter().enumerate().find_map(|(n, &(a, b, nega))| {
        if nega != Some(Nega::Queixa) {
            return None;
        }
        // "os pneus, não têm aderência nenhuma": o tema ficou antes da vírgula.
        tema(a, b).or_else(|| {
            let &(a, b, _) = partes.get(n.checked_sub(1)?)?;
            (b - a <= 4).then(|| tema(a, b)).flatten()
        })
    })?;
    let numero = |k: usize| -> Option<usize> {
        let n = p.get(k).filter(|x| !x.corte)?.w.as_str();
        let extenso = |x: &&str| x.split('|').any(|y| y == n);
        let i = f.numeros.iter().position(extenso).map(|i| i + 1);
        n.parse().ok().or(i)
    };
    let curva = p
        .iter()
        .position(|x| f.curva.contains(&x.w.as_str()))
        .and_then(|k| match numero(k + 1)? {
            // "curva vinte e dois", "turn twenty two".
            20 => {
                let e = p.get(k + 2).is_some_and(|x| x.w == "e");
                let unidades = numero(k + 2 + usize::from(e)).filter(|u| *u < 10);
                Some(20 + unidades.unwrap_or(0))
            }
            n => Some(n),
        })
        .filter(|n| (1..=crate::corners::MAX_CORNERS).contains(n))
        .and_then(|n| u8::try_from(n).ok());
    Some((topic, curva))
}

/// Como o piloto pede em português um tema que pediu noutra língua: o que
/// [`super::DriverPrefs::apply_command`] percebe. `calar`: "não me fales de…".
pub(crate) fn em_portugues(temas: &[Topic], calar: bool) -> String {
    let nomes: Vec<&str> = temas
        .iter()
        .map(|t| match t {
            Topic::Braking => "travagem",
            Topic::CornerSpeed => "velocidade",
            Topic::Throttle => "acelerador",
            Topic::Gears => "mudanças",
            Topic::Energy => "energia",
            Topic::Tyres => "pneus",
            Topic::Fuel => "combustível",
            Topic::Gaps => "diferenças",
            Topic::Fatigue => "pausas",
            Topic::Safety => "bandeiras",
            Topic::TrackLimits => "limites",
        })
        .collect();
    if calar {
        format!("não me fales de {}", nomes.join(" nem de "))
    } else {
        format!("volta a falar de {}", nomes.join(" e de "))
    }
}

#[cfg(test)]
mod tests;
