//! Frases inventadas, nas 4 línguas: o que cala, o que não cala e o que volta a ligar.

use super::*;
use crate::prefs::{DriverPrefs, DrivingMode, PrefChange};
use crate::voice_request::{VoiceRequest, interpret};

const PT_: Lingua = Lingua::PtPt;
const BR_: Lingua = Lingua::PtBr;
const ES_: Lingua = Lingua::EsEs;
const EN_: Lingua = Lingua::EnGb;
use Topic::*;

/// Queixas: têm um tema e uma negação, mas ninguém pediu silêncio.
const QUEIXAS: &[(Lingua, &str, Topic)] = &[
    (PT_, "Não dá para travar aos cinquenta.", Braking),
    (PT_, "Os pneus não têm aderência.", Tyres),
    (PT_, "A bateria não chega.", Energy),
    (PT_, "a bateria não chega ao fim da volta", Energy),
    (PT_, "os pneus, não têm aderência nenhuma", Tyres),
    (PT_, "não consigo travar mais tarde", Braking),
    (PT_, "os travões não agarram", Braking),
    (PT_, "não tenho velocidade na reta", CornerSpeed),
    (PT_, "não consigo acelerar mais cedo", Throttle),
    (PT_, "as mudanças não entram", Gears),
    (PT_, "o combustível não chega até ao fim", Fuel),
    (PT_, "estou sem bateria", Energy),
    (PT_, "sem pneus não dá para nada", Tyres),
    (PT_, "nunca mais apanho os pneus à temperatura certa", Tyres),
    (PT_, "não me digas que os pneus já acabaram", Tyres),
    (PT_, "não me digas para travar mais tarde", Braking),
    (PT_, "não quero saber se os pneus aguentam", Tyres),
    (PT_, "acho que não dá para travar depois da curva", Braking),
    (PT_, "não tenho travões e a bateria acabou", Braking),
    (PT_, "não tens de travar por mim", Braking),
    (BR_, "Não dá pra frear nos cinquenta.", Braking),
    (BR_, "Os pneus não têm aderência.", Tyres),
    (BR_, "A bateria não dá.", Energy),
    (BR_, "a frenagem não está funcionando", Braking),
    (BR_, "o câmbio não engata", Gears),
    (BR_, "o freio não segura", Braking),
    (ES_, "No se puede frenar a los cincuenta.", Braking),
    (ES_, "Los neumáticos no tienen agarre.", Tyres),
    (ES_, "La batería no llega.", Energy),
    (ES_, "no puedo acelerar antes", Throttle),
    (ES_, "me quedo sin combustible", Fuel),
    (ES_, "no me digas que los neumáticos ya no valen", Tyres),
    (EN_, "I can't brake at fifty.", Braking),
    (EN_, "The tyres have no grip.", Tyres),
    (EN_, "The tyres don't grip.", Tyres),
    (EN_, "The battery isn't enough.", Energy),
    (EN_, "there's no fuel left", Fuel),
    (EN_, "don't tell me the tyres are gone", Tyres),
    (EN_, "I'm running without battery", Energy),
];

/// Pedidos de silêncio: negação e verbo de falar.
const CALAR: &[(Lingua, &str, &[Topic])] = &[
    (PT_, "Não me fales dos pneus.", &[Tyres]),
    (PT_, "não me digas nada da travagem", &[Braking]),
    (PT_, "não quero saber da bateria", &[Energy]),
    (PT_, "não quero saber nada dos pneus", &[Tyres]),
    (PT_, "para de falar dos pneus", &[Tyres]),
    (PT_, "Pára de falar da travagem", &[Braking]),
    (PT_, "deixa de falar do combustível", &[Fuel]),
    (PT_, "deixa de me falar do combustível", &[Fuel]),
    (PT_, "chega de avisos de travagem", &[Braking]),
    (PT_, "chega de falar dos pneus", &[Tyres]),
    (PT_, "para com os avisos dos pneus", &[Tyres]),
    (PT_, "não quero mais avisos dos pneus", &[Tyres]),
    (PT_, "não quero ouvir falar dos pneus", &[Tyres]),
    (PT_, "não quero ouvir mais nada dos pneus", &[Tyres]),
    (PT_, "não quero que me fales dos pneus", &[Tyres]),
    (PT_, "não precisas de me falar dos pneus", &[Tyres]),
    (PT_, "não me voltes a falar dos pneus", &[Tyres]),
    (PT_, "não me fales dos pneus outra vez", &[Tyres]),
    (PT_, "nunca mais me fales dos pneus", &[Tyres]),
    (PT_, "não me fales do desgaste dos pneus", &[Tyres]),
    (PT_, "não me fales, por favor, dos pneus", &[Tyres]),
    (PT_, "não me digas as diferenças", &[Gaps]),
    (PT_, "não me digas a velocidade na curva 4", &[CornerSpeed]),
    (PT_, "não fales comigo dos pneus", &[Tyres]),
    (PT_, "dos pneus não me fales", &[Tyres]),
    (PT_, "os pneus, não me fales mais deles", &[Tyres]),
    (
        PT_,
        "não me fales dos pneus nem da travagem",
        &[Tyres, Braking],
    ),
    (
        PT_,
        "não me fales de pneus, travagem e bateria",
        &[Tyres, Braking, Energy],
    ),
    (
        PT_,
        "não me fales dos pneus, da travagem e das mudanças",
        &[Tyres, Braking, Gears],
    ),
    // O que vem a seguir ao pedido já é outra conversa.
    (
        PT_,
        "não me fales da travagem, os pneus não têm aderência",
        &[Braking],
    ),
    (
        PT_,
        "não me fales da travagem e os pneus não têm aderência",
        &[Braking],
    ),
    (
        PT_,
        "os pneus não têm aderência, não me fales da travagem",
        &[Braking],
    ),
    (BR_, "Não fala dos pneus.", &[Tyres]),
    (BR_, "não fale mais da frenagem", &[Braking]),
    (BR_, "não me fala dos pneus", &[Tyres]),
    (BR_, "por favor não fala dos pneus", &[Tyres]),
    (BR_, "pare de falar das marchas", &[Gears]),
    (BR_, "para de ficar falando dos pneus", &[Tyres]),
    (BR_, "não fica falando dos pneus", &[Tyres]),
    (BR_, "não me diga nada do combustível", &[Fuel]),
    (BR_, "não precisa falar da bateria", &[Energy]),
    (ES_, "No me hables de los neumáticos.", &[Tyres]),
    (ES_, "no me digas nada de la frenada", &[Braking]),
    (ES_, "no quiero saber nada de la batería", &[Energy]),
    (ES_, "no quiero oír hablar de los neumáticos", &[Tyres]),
    (ES_, "deja de hablarme de los neumáticos", &[Tyres]),
    (ES_, "para de hablar del combustible", &[Fuel]),
    (ES_, "basta de avisos de los neumáticos", &[Tyres]),
    (ES_, "no hace falta que me hables de las marchas", &[Gears]),
    (
        ES_,
        "no me hables de los neumáticos ni de la frenada",
        &[Tyres, Braking],
    ),
    (EN_, "Don't talk about the tyres.", &[Tyres]),
    (EN_, "do not talk to me about the tyres", &[Tyres]),
    (EN_, "please don't mention the battery", &[Energy]),
    (EN_, "stop talking about braking", &[Braking]),
    (EN_, "stop telling me about the fuel", &[Fuel]),
    (EN_, "I don't want to hear about the tyres", &[Tyres]),
    (
        EN_,
        "I don't want to hear any more about the tyres",
        &[Tyres],
    ),
    (EN_, "you don't need to tell me about the gaps", &[Gaps]),
    (EN_, "no more tyre warnings", &[Tyres]),
    (EN_, "stop the brake warnings", &[Braking]),
    (
        EN_,
        "don't talk about tyres, braking or fuel",
        &[Tyres, Braking, Fuel],
    ),
    (
        EN_,
        "don't talk about the brakes, the tyres have no grip",
        &[Braking],
    ),
    // "Se faz favor" não é uma condição, repetir o "não" não é negar duas vezes, e um pedido
    // não estraga o que vem a seguir.
    (PT_, "se faz favor não me fales dos pneus", &[Tyres]),
    (PT_, "não me fales dos pneus se faz favor", &[Tyres]),
    (PT_, "não não me fales dos pneus", &[Tyres]),
    (PT_, "não, para de falar dos pneus", &[Tyres]),
    (PT_, "já te disse para não falares dos pneus", &[Tyres]),
    (PT_, "tu para de falar dos pneus", &[Tyres]),
    (PT_, "não me fales nos pneus", &[Tyres]),
    (PT_, "não me fales dos pneus que já é tarde", &[Tyres]),
    (PT_, "não me fales dos pneus e fala mais alto", &[Tyres]),
    (PT_, "não quero avisos dos pneus agora", &[Tyres]),
    (
        PT_,
        "não preciso que me dês conselhos de travagem",
        &[Braking],
    ),
    (
        PT_,
        "não quero avisos dos pneus nem conselhos de travagem",
        &[Braking, Tyres],
    ),
    (
        PT_,
        "não quero os avisos de travagem na curva 4",
        &[Braking],
    ),
    (PT_, "não me fales dos pneus na travagem", &[Tyres]),
    (PT_, "não me fales dos pneus só da travagem", &[Tyres]),
    (PT_, "não me fales dos pneus até eu pedir", &[Tyres]),
    (
        PT_,
        "não me fales da travagem e não me fales dos pneus",
        &[Braking, Tyres],
    ),
    (
        PT_,
        "não me fales da travagem não me fales dos pneus",
        &[Braking, Tyres],
    ),
    (
        PT_,
        "os pneus não têm aderência e não me fales da travagem",
        &[Braking],
    ),
    // "nem me fales" continua o pedido.
    (
        PT_,
        "Não me fales da travagem, nem me fales dos pneus.",
        &[Braking, Tyres],
    ),
    (
        PT_,
        "não me fales da travagem nem quero saber dos pneus",
        &[Braking, Tyres],
    ),
    (
        ES_,
        "no me hables de la frenada ni me digas nada de los neumáticos",
        &[Braking, Tyres],
    ),
    (
        EN_,
        "don't talk about braking or tell me about the tyres",
        &[Braking, Tyres],
    ),
    // "Onde travar", "quando travar": o tema é o verbo.
    (PT_, "não me digas onde travar", &[Braking]),
    (PT_, "para de me dizer onde travar", &[Braking]),
    (PT_, "não me digas quando travar", &[Braking]),
    (PT_, "não me avises para travar", &[Braking]),
    (PT_, "não me digas onde é que devo travar", &[Braking]),
    (PT_, "não quero que me digas como travar", &[Braking]),
    (
        PT_,
        "não me digas onde travar nem quando acelerar",
        &[Braking, Throttle],
    ),
    (BR_, "para de me dizer onde frear", &[Braking]),
    (BR_, "não me avisa pra frear", &[Braking]),
    (ES_, "deja de decirme dónde frenar", &[Braking]),
    (ES_, "no me digas cuándo tengo que frenar", &[Braking]),
    (EN_, "don't tell me where to brake", &[Braking]),
    (EN_, "stop telling me when to brake", &[Braking]),
    (EN_, "don't tell me where I should brake", &[Braking]),
    // Quem fala no meio do pedido.
    (BR_, "Não quero que você fale dos pneus.", &[Tyres]),
    (BR_, "Eu não quero que você me fale dos pneus.", &[Tyres]),
    (BR_, "não preciso que você me avise dos pneus", &[Tyres]),
    (PT_, "eu não quero que tu me fales dos pneus", &[Tyres]),
    (
        ES_,
        "no quiero que tú me hables de los neumáticos",
        &[Tyres],
    ),
    (BR_, "engenheiro não me fala dos pneus", &[Tyres]),
    (BR_, "engenheiro para de falar dos pneus", &[Tyres]),
    (BR_, "cara não me fala dos pneus", &[Tyres]),
    (BR_, "tá bom não fala mais dos pneus", &[Tyres]),
    // "Stop" como pedido, e não a contar o que se passa.
    (EN_, "Do not talk about the tyres.", &[Tyres]),
    (EN_, "Do not talk to me about the tyres.", &[Tyres]),
    (EN_, "Please do not talk about the tyres.", &[Tyres]),
    (EN_, "please stop talking about the tyres", &[Tyres]),
    (EN_, "just stop talking about the tyres", &[Tyres]),
    (EN_, "Can you stop talking about the tyres.", &[Tyres]),
    (
        EN_,
        "could you please stop talking about the tyres",
        &[Tyres],
    ),
    (EN_, "will you stop talking about the tyres", &[Tyres]),
    (EN_, "I want you to stop talking about the tyres", &[Tyres]),
    (EN_, "you can stop talking about the tyres", &[Tyres]),
    (EN_, "No, don't talk about the tyres.", &[Tyres]),
    (EN_, "I don't want any more tyre warnings please", &[Tyres]),
    (
        EN_,
        "I don't want tyre warnings or brake warnings",
        &[Tyres, Braking],
    ),
    (
        EN_,
        "stop the tyre warnings and the braking advice",
        &[Tyres, Braking],
    ),
    // "Advice on braking" é sobre a travagem; "on the brakes" é enquanto trava.
    (EN_, "no more advice on braking", &[Braking]),
];

/// Voltar a falar de um tema.
const LIGAR: &[(Lingua, &str, &[Topic])] = &[
    (PT_, "volta a falar dos pneus", &[Tyres]),
    (PT_, "Podes voltar a falar da travagem.", &[Braking]),
    (PT_, "podes falar dos pneus outra vez", &[Tyres]),
    (PT_, "podes falar dos pneus", &[Tyres]),
    (PT_, "fala-me dos pneus", &[Tyres]),
    (PT_, "avisa-me da bateria", &[Energy]),
    (PT_, "quero saber dos pneus", &[Tyres]),
    (PT_, "fala dos pneus de novo", &[Tyres]),
    (PT_, "quero os avisos dos pneus outra vez", &[Tyres]),
    (
        PT_,
        "volta a falar dos pneus e da travagem",
        &[Braking, Tyres],
    ),
    (
        PT_,
        "volta a falar dos pneus, da travagem e da bateria",
        &[Braking, Energy, Tyres],
    ),
    (PT_, "não percebi, volta a falar dos pneus", &[Tyres]),
    (BR_, "volte a falar dos pneus", &[Tyres]),
    (BR_, "pode falar da frenagem de novo", &[Braking]),
    (ES_, "vuelve a hablar de los neumáticos", &[Tyres]),
    (ES_, "puedes hablar de la frenada", &[Braking]),
    (ES_, "háblame de los neumáticos otra vez", &[Tyres]),
    (EN_, "talk about the tyres again", &[Tyres]),
    (EN_, "you can talk about the tyres", &[Tyres]),
    (EN_, "start talking about the battery again", &[Energy]),
];

/// Nem calar, nem ligar.
const NADA: &[(Lingua, &str)] = &[
    (PT_, "não te preocupes com os pneus"),
    (PT_, "não percebi nada dos pneus"),
    (PT_, "os pneus estão a patinar outra vez"),
    (PT_, "não me fales nas curvas"),
    (PT_, "não quero travar, os avisos dos pneus estão bons"),
    (PT_, "chega de poupar pneus"),
    (PT_, "não precisas de poupar os pneus"),
    (PT_, "box box"),
    (PT_, ""),
    (ES_, "los neumáticos patinan otra vez"),
    (EN_, "the tyres are gone again"),
    (EN_, "don't worry about the tyres"),
    (EN_, "tell me about the tyres"),
];

/// Negam, têm um tema e falam de falar, mas ninguém pediu silêncio (nem se queixou do carro).
const SOBRE_FALAR: &[(Lingua, &str)] = &[
    (PT_, "tu não me falas dos pneus"),
    (PT_, "o engenheiro não fala dos pneus"),
    (PT_, "porque não fala dos pneus"),
    (PT_, "não há avisos dos pneus"),
    (PT_, "não pares de falar dos pneus"),
    (PT_, "não deixes de me avisar da bateria"),
    (PT_, "não quero que deixe de falar dos pneus"),
    (PT_, "não te esqueças de me falar dos pneus"),
    (BR_, "você não fala dos pneus"),
    (BR_, "não pare de falar dos pneus"),
    (ES_, "tú no me hablas de los neumáticos"),
    (ES_, "no dejes de hablar de los neumáticos"),
    (EN_, "you don't tell me about the tyres"),
    (EN_, "why don't you talk about the tyres"),
    (EN_, "don't stop talking about the tyres"),
    (EN_, "don't forget to tell me about the tyres"),
];

/// Parecem pedidos de silêncio e não são: há uma negação e um verbo de falar (ou "avisos"),
/// mas o piloto quer continuar a ouvir, ou queixa-se da hora ou da maneira.
const NAO_PEDEM_SILENCIO: &[(Lingua, &str)] = &[
    // Os avisos são para continuar.
    (PT_, "Não quero que os avisos dos pneus parem."),
    (PT_, "não quero que os avisos de pneus acabem"),
    (PT_, "não quero que os avisos de travagem desapareçam"),
    (PT_, "não quero os avisos dos pneus desligados"),
    (BR_, "Não quero que os avisos de pneu parem."),
    (ES_, "No quiero que los avisos de neumáticos paren."),
    (ES_, "no quiero que los avisos de frenada se acaben"),
    (EN_, "I don't want the tyre warnings to stop."),
    (EN_, "I don't need the braking advice to stop."),
    (EN_, "I don't want the tyre warnings to go away"),
    (
        PT_,
        "não quero que os avisos dos pneus e os outros avisos parem",
    ),
    (PT_, "não quero que os avisos dos pneus, parem"),
    (
        ES_,
        "no quiero que los avisos de neumáticos que me das acaben",
    ),
    (
        EN_,
        "I don't want the tyre warnings or the brake warnings to stop",
    ),
    // Nega duas vezes.
    (PT_, "Nunca te disse para não falares dos pneus."),
    (PT_, "não te pedi para não falares dos pneus"),
    (PT_, "não quero que não me fales dos pneus"),
    (BR_, "eu não pedi pra você não falar dos pneus"),
    (BR_, "não quero que você pare de falar dos pneus"),
    (ES_, "No te he dicho que no me hables de los neumáticos."),
    (
        EN_,
        "it's not that i don't want you to talk about the tyres",
    ),
    (EN_, "I didn't tell you to stop talking about the tyres"),
    // Uma condição ou uma pergunta.
    (PT_, "Se não me avisares dos pneus, vou ficar sem eles."),
    (PT_, "se não falares da bateria eu gasto tudo"),
    (
        PT_,
        "se não me avisares dos pneus e não me falares da travagem",
    ),
    (PT_, "não me fales dos pneus se estiverem bons"),
    (BR_, "por que não falar dos pneus"),
    (ES_, "por qué no hablar de los neumáticos"),
    (EN_, "If you stop talking about the tyres, I'll lose them."),
    (EN_, "don't talk about the tyres unless they are gone"),
    (EN_, "Mate, why did you stop talking about the tyres."),
    // Conta o que se passa.
    (EN_, "You stop talking about the tyres every lap."),
    (EN_, "i don't hear you talking about the tyres"),
    (
        PT_,
        "o engenheiro deixa de falar dos pneus a meio da corrida",
    ),
    (BR_, "ele para de falar dos pneus toda volta"),
    (BR_, "o cara não me fala dos pneus"),
    (ES_, "el ingeniero deja de hablar de los neumáticos"),
    (PT_, "o problema é não me avisares dos pneus"),
    (PT_, "quem te disse para não falares dos pneus"),
    (ES_, "lo malo es no avisarme de los neumáticos"),
    (EN_, "who told you to stop talking about the tyres"),
    // A hora ou a maneira do aviso.
    (PT_, "não me avises da travagem quando já estou a travar"),
    (PT_, "não me avises dos pneus só no fim"),
    (PT_, "não fales tão alto dos pneus"),
    (EN_, "don't tell me about braking when I'm already braking"),
    (PT_, "Não me avises da travagem tão tarde."),
    (PT_, "não quero os avisos de travagem tão tarde"),
    (
        PT_,
        "não me avises da travagem em cima da curva avisa antes",
    ),
    (PT_, "não me avises da travagem depois da curva"),
    (PT_, "não me fales dos pneus a toda a hora"),
    (BR_, "não me avisa da frenagem tão tarde"),
    (ES_, "No me avises de la frenada tan tarde."),
    (ES_, "no quiero los avisos de frenada tan tarde"),
    (EN_, "Don't warn me about braking so late."),
    (EN_, "i don't want tyre warnings so late"),
    (EN_, "don't talk about the tyres so often"),
    // Silêncio enquanto trava ou acelera, e não sobre a travagem.
    (PT_, "não me digas nada na travagem"),
    (PT_, "não me fales na zona de travagem"),
    (PT_, "não quero ouvir nada na travagem"),
    (PT_, "na travagem não me fales"),
    (PT_, "não me fales no acelerador"),
    (BR_, "Não fala comigo na frenagem."),
    (ES_, "No me hables en la frenada."),
    (ES_, "no me digas nada en la frenada"),
    (EN_, "Don't talk to me on the brakes."),
    (EN_, "don't say anything on the brakes"),
    (EN_, "don't talk to me when I brake"),
    (PT_, "não me fales durante a travagem"),
    (ES_, "no me hables mientras freno"),
    (EN_, "don't talk to me under braking"),
    // O tema é o único que o piloto quer ouvir.
    (PT_, "não me fales de mais nada só dos pneus"),
    (PT_, "Não me fales de mais nada, só dos pneus."),
    (PT_, "não me fales de nada menos dos pneus"),
    (PT_, "não me fales de nada exceto dos pneus"),
    (ES_, "no me hables de nada más que de los neumáticos"),
    (ES_, "no me hables de nada excepto de los neumáticos"),
    (EN_, "don't talk about anything except about the tyres"),
];

fn em_ordem(mut v: Vec<Topic>) -> Vec<Topic> {
    v.sort();
    v
}

#[test]
fn a_complaint_never_mutes_nor_unmutes() {
    for &(l, frase, _) in QUEIXAS {
        assert_eq!(calar(frase, l), [], "{l:?}: {frase}");
        assert_eq!(ligar(frase, l), [], "{l:?}: {frase}");
    }
    for &(l, frase) in NADA.iter().chain(SOBRE_FALAR).chain(NAO_PEDEM_SILENCIO) {
        assert_eq!(calar(frase, l), [], "{l:?}: {frase}");
        assert_eq!(ligar(frase, l), [], "{l:?}: {frase}");
    }
}

/// O pedido como o rádio o recebe: do texto reconhecido, na língua da voz, às preferências.
fn dito_ao_radio(p: &mut DriverPrefs, frase: &str, l: Lingua) -> PrefChange {
    match interpret(frase, l) {
        VoiceRequest::Command(c) => p.apply_command(c),
        VoiceRequest::Free(t) => p.apply_command(&t),
        VoiceRequest::Unknown | VoiceRequest::Complaint { .. } => PrefChange::NotUnderstood,
        outro => panic!("{l:?}: {frase} → {outro:?}"),
    }
}

/// As mesmas listas, nas 4 línguas, por [`interpret`] e `apply_command`.
#[test]
fn the_radio_mutes_and_brings_back_in_the_four_languages() {
    for &(l, frase, temas) in CALAR {
        let mut p = DriverPrefs::default();
        let r = dito_ao_radio(&mut p, frase, l);
        let certo = PrefChange::Applied("Combinado, deixo de falar disso.".into());
        assert_eq!(r, certo, "{l:?}: {frase}");
        let certo = em_ordem(temas.to_vec());
        assert_eq!(p.muted().collect::<Vec<_>>(), certo, "{l:?}: {frase}");
    }
    for &(l, frase, temas) in LIGAR {
        let mut p = DriverPrefs::default();
        temas.iter().for_each(|t| {
            p.mute(*t);
        });
        let r = dito_ao_radio(&mut p, frase, l);
        let certo = PrefChange::Applied("Combinado, volto a falar disso.".into());
        assert_eq!(r, certo, "{l:?}: {frase}");
        assert_eq!(p, DriverPrefs::default(), "{l:?}: {frase}");
    }
}

/// "Não quero que os avisos parem", "não me avises tão tarde": não muda nada, a resposta é
/// "Não percebi", e também não é uma queixa do carro.
#[test]
fn what_only_looks_like_a_request_for_silence_changes_nothing() {
    for &(l, frase) in NAO_PEDEM_SILENCIO {
        let mut p = DriverPrefs::default();
        let r = dito_ao_radio(&mut p, frase, l);
        assert_eq!(r, PrefChange::NotUnderstood, "{l:?}: {frase}");
        assert_eq!(p, DriverPrefs::default(), "{l:?}: {frase}");
        assert_eq!(queixa(frase, l), None, "{l:?}: {frase}");
    }
}

/// Duas metades na mesma frase: fazem-se as duas, em qualquer língua.
#[test]
fn both_halves_of_a_request_are_done() {
    for (l, frase) in [
        (PT_, "não me fales dos pneus, fala-me da travagem"),
        (
            ES_,
            "no me hables de los neumáticos, vuelve a hablar de la frenada",
        ),
        (EN_, "Don't talk about the tyres, talk about braking again."),
    ] {
        let mut p = DriverPrefs::default();
        p.mute(Tyres);
        p.mute(Braking);
        let r = dito_ao_radio(&mut p, frase, l);
        let certo = PrefChange::Applied("Combinado, deixo de falar disso.".into());
        assert_eq!(r, certo, "{frase}");
        assert_eq!(p.muted().collect::<Vec<_>>(), [Tyres], "{frase}");
    }
}

#[test]
fn only_a_negated_verb_of_speaking_mutes() {
    for &(l, frase, temas) in CALAR {
        let certo = em_ordem(temas.to_vec());
        assert_eq!(em_ordem(calar(frase, l)), certo, "{l:?}: {frase}");
    }
    for &(l, frase, temas) in LIGAR {
        let certo = em_ordem(temas.to_vec());
        assert_eq!(em_ordem(ligar(frase, l)), certo, "{l:?}: {frase}");
        assert_eq!(calar(frase, l), [], "{l:?}: {frase}");
    }
}

/// O que se guarda no ficheiro depois de cada queixa é o que lá estava, ligado ou calado.
#[test]
fn a_complaint_changes_no_saved_preference() {
    let portuguesas = QUEIXAS
        .iter()
        .map(|&(l, frase, _)| (l, frase))
        .chain(SOBRE_FALAR.iter().copied())
        .filter(|q| matches!(q.0, PT_ | BR_));
    let mut calado = DriverPrefs {
        detail: crate::Detail::Full,
        speak_in_corners: true,
        voice_rate_pct: 110,
        timing: crate::CallTiming::BeforeCorner,
        mode: DrivingMode::Race,
        ..DriverPrefs::default()
    };
    Topic::ALL.iter().for_each(|t| {
        calado.mute(*t);
    });
    for (_, frase) in portuguesas {
        for antes in [DriverPrefs::default(), calado.clone()] {
            // Também com um remate que fala de outra coisa, com e sem vírgula.
            for fim in ["", ", diz-me o que fazer", " diz-me o que fazer na saída"] {
                let mut p = antes.clone();
                let frase = format!("{}{fim}", frase.trim_end_matches('.'));
                assert_eq!(
                    p.apply_command(&frase),
                    PrefChange::NotUnderstood,
                    "{frase}"
                );
                assert_eq!(p, antes, "{frase}");
                assert_eq!(p.to_text(), antes.to_text(), "{frase}");
            }
        }
    }
}

/// O que cala e o que volta a ligar, pelo caminho todo (e o que fica no ficheiro).
#[test]
fn apply_command_mutes_and_brings_back_exactly_those_topics() {
    let portuguesa = |f: &&(Lingua, &str, &[Topic])| matches!(f.0, PT_ | BR_);
    for (_, frase, temas) in CALAR.iter().filter(portuguesa) {
        let mut p = DriverPrefs::default();
        assert_eq!(
            p.apply_command(frase),
            PrefChange::Applied("Combinado, deixo de falar disso.".into()),
            "{frase}"
        );
        let certo = em_ordem(temas.to_vec());
        assert_eq!(p.muted().collect::<Vec<_>>(), certo, "{frase}");
        assert_eq!(DriverPrefs::from_text(&p.to_text()), p, "{frase}");
    }
    for (_, frase, temas) in LIGAR.iter().filter(portuguesa) {
        let mut p = DriverPrefs::default();
        temas.iter().for_each(|t| {
            p.mute(*t);
        });
        assert_eq!(
            p.apply_command(frase),
            PrefChange::Applied("Combinado, volto a falar disso.".into()),
            "{frase}"
        );
        assert_eq!(p, DriverPrefs::default(), "{frase}");
    }
}

/// A frase, a resposta e o que tem de ficar nas preferências.
type Caso = (&'static str, &'static str, fn(&DriverPrefs) -> bool);

/// "Não percebi" só quando não há nada a fazer: o pedido que vem com a queixa faz-se.
#[test]
fn a_request_next_to_a_complaint_is_still_done() {
    let casos: [Caso; 8] = [
        (
            "os pneus não têm aderência, fala mais devagar",
            "Falo mais devagar.",
            |p| p.voice_rate_pct == 90,
        ),
        (
            "fala mais devagar que não consigo acompanhar",
            "Falo mais devagar.",
            |p| p.voice_rate_pct == 90,
        ),
        (
            "os pneus não aguentam, modo poupar pneus",
            "Modo poupar pneus.",
            |p| p.mode == DrivingMode::SaveTyres,
        ),
        ("chega de poupar pneus, ataca", "Modo atacar.", |p| {
            p.mode == DrivingMode::Attack
        }),
        (
            "não consigo travar, mas podes falar nas curvas",
            "Entendido, também falo nas curvas.",
            |p| p.speak_in_corners,
        ),
        (
            "a bateria não chega, não me fales dos pneus",
            "Combinado, deixo de falar disso.",
            |p| p.is_muted(Tyres) && !p.is_muted(Energy),
        ),
        (
            "não percebi, fala mais devagar",
            "Falo mais devagar.",
            |p| p.voice_rate_pct == 90,
        ),
        ("não te ouço", "Volume mais alto.", |p| {
            p.voice_volume_pct == 90
        }),
    ];
    for (frase, resposta, certo) in casos {
        let mut p = DriverPrefs::default();
        assert_eq!(
            p.apply_command(frase),
            PrefChange::Applied(resposta.into()),
            "{frase}"
        );
        assert!(certo(&p), "{frase}: {p:?}");
    }
}

/// "Não me fales" e "volta a falar" na mesma frase: cada tema fica como foi pedido.
#[test]
fn mute_one_topic_and_bring_back_another() {
    let mut p = DriverPrefs::default();
    p.apply_command("não me fales dos pneus");
    let r = p.apply_command("volta a falar dos pneus, mas não me fales da travagem");
    assert_eq!(
        r,
        PrefChange::Applied("Combinado, deixo de falar disso.".into())
    );
    assert_eq!(p.muted().collect::<Vec<_>>(), [Braking]);
    // Segurança e limites de pista nunca se calam, em nenhuma língua.
    for (l, frase) in [
        (PT_, "para de falar dos limites de pista"),
        (ES_, "no me hables de los límites de pista"),
        (EN_, "stop talking about track limits"),
    ] {
        let temas = calar(frase, l);
        assert_eq!(temas, [TrackLimits], "{frase}");
        let mut p = DriverPrefs::default();
        let r = p.apply_command(&em_portugues(&temas, true));
        assert!(matches!(r, PrefChange::Refused(_)), "{frase}: {r:?}");
        assert_eq!(p, DriverPrefs::default());
    }
}

/// Um pedido noutra língua chega ao `apply_command` em português: tem de dar os mesmos temas.
#[test]
fn every_topic_survives_the_trip_to_portuguese() {
    for t in Topic::ALL {
        assert_eq!(calar(&em_portugues(&[t], true), PT_), [t], "{t:?}");
        assert_eq!(ligar(&em_portugues(&[t], false), PT_), [t], "{t:?}");
    }
    let todos = em_portugues(&Topic::ALL, true);
    assert_eq!(calar(&todos, PT_), Topic::ALL);
    let todos = em_portugues(&Topic::ALL, false);
    assert_eq!(em_ordem(ligar(&todos, PT_)), em_ordem(Topic::ALL.to_vec()));
}

#[test]
fn a_complaint_knows_its_topic_and_corner() {
    for &(l, frase, tema) in QUEIXAS {
        assert_eq!(queixa(frase, l), Some((tema, None)), "{l:?}: {frase}");
    }
    for (l, frase, curva) in [
        (PT_, "não consigo travar na curva 4", Some(4)),
        (PT_, "na curva quatro não dá para travar", Some(4)),
        (PT_, "não dá para travar na curva vinte e dois", Some(22)),
        (BR_, "não dá pra frear na curva quatorze", Some(14)),
        (ES_, "no puedo frenar en la curva siete", Some(7)),
        (EN_, "I can't brake into turn twelve", Some(12)),
        (EN_, "can't brake for turn twenty one", Some(21)),
        // Números que não são uma curva.
        (PT_, "não consigo travar na curva 0", None),
        (PT_, "não consigo travar na curva 41", None),
        (
            PT_,
            "não consigo travar na curva 99999999999999999999",
            None,
        ),
        (PT_, "não consigo travar nesta curva", None),
    ] {
        assert_eq!(queixa(frase, l), Some((Braking, curva)), "{l:?}: {frase}");
    }
    // Pedidos, preocupações e ordens não são queixas.
    for &(l, frase, _) in CALAR.iter().chain(LIGAR) {
        assert_eq!(queixa(frase, l), None, "{l:?}: {frase}");
    }
    for &(l, frase) in SOBRE_FALAR {
        assert_eq!(queixa(frase, l), None, "{l:?}: {frase}");
    }
    for (l, frase) in [
        (PT_, "não te preocupes com os pneus"),
        (PT_, "não percebi nada dos pneus"),
        (PT_, "chega de poupar pneus"),
        (PT_, "os pneus estão bons"),
        (PT_, "ataca sem medo, os pneus aguentam"),
        (PT_, "não tenho aderência"),
        (EN_, "don't worry about the tyres"),
    ] {
        assert_eq!(queixa(frase, l), None, "{l:?}: {frase}");
    }
}

/// O texto vem de um microfone: nada do que lá venha pode rebentar.
#[test]
fn odd_text_never_breaks() {
    let longo = "não me fales dos pneus ".repeat(5_000);
    let so_nega = "não ".repeat(5_000);
    let lista = format!("não me fales {}", "dos pneus e ".repeat(2_000));
    for l in [PT_, BR_, ES_, EN_] {
        for t in [
            "",
            " ",
            ",,,",
            "não",
            "não,",
            "para",
            "para de",
            "chega de",
            "no more",
            "do not",
            "don't",
            "curva",
            "\u{0}\u{202e}não\u{0}",
            "🏎️ não 🏎️",
            "ẞß İ não ŉ",
            &longo,
            &so_nega,
            &lista,
        ] {
            calar(t, l);
            ligar(t, l);
            queixa(t, l);
            sem_queixas(t, l);
            pede_silencio(t, l);
        }
    }
}
