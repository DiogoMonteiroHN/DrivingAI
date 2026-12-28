//! Falas inventadas à secretária, como um piloto as diria: não provam o que o reconhecimento ouve.

use super::super::formas::FORMAS;
use super::super::{Question, StopLap, VoiceRequest, interpret};
use crate::Lingua::{self, EnGb, EsEs, PtBr, PtPt};
use VoiceRequest::{
    Ask, AskOtherCar, BoxNextLap, BoxNow, BoxOn, Cancel, HowToStop, NotThisLap, StayOut, WantsStop,
};

/// Maneiras comuns de dizer o mesmo, e frases com duas partes: conta o que ele quer.
const OUTRAS: &[(Lingua, VoiceRequest, &[&str])] = &[
    (
        PtPt,
        BoxNow,
        &[
            "Afinal não, vou parar agora.",
            "Os pneus já eram, box.",
            "Está a chover, box!",
            "Tenho um furo, box, box!",
            "Não, box!",
            "Vamos parar nesta volta.",
            "Boxe, boxe.",
            "Estou a entrar nas boxes.",
            "Vou já às boxes.",
            "Vou parar nesta volta, não na próxima.",
        ],
    ),
    (
        PtBr,
        BoxNow,
        &[
            "Tô indo pro box.",
            "Vou parar no final dessa volta.",
            "Os pneus tão mortos, box agora!",
            "Vou nessa volta pro box.",
        ],
    ),
    (
        EsEs,
        BoxNow,
        &[
            "Entramos en esta vuelta.",
            "Los neumáticos no aguantan, voy a boxes ahora.",
        ],
    ),
    (
        EnGb,
        BoxNow,
        &[
            "My tyres are worn, I'm boxing.",
            "Tyres are gone, box.",
            "Coming into the pits.",
            "Boxes this lap.",
            "Will box this lap.",
            "I'm boxing because the tyres are gone.",
            "The tyres won't last, I'm boxing.",
        ],
    ),
    (
        PtPt,
        BoxNextLap,
        &[
            "Não paro nesta, paro na próxima.",
            "Não vou parar nesta volta, vou parar na próxima.",
            "Paro na próxima, nesta não.",
            "Nesta não, na próxima.",
            "Não paro nesta, na próxima.",
            "Já não paro nesta, paro na próxima.",
            "Afinal não, paro na próxima.",
            "Fico em pista nesta volta e na próxima paro.",
            "Mais uma volta e paro.",
            "Mais uma volta e vou às boxes.",
            "Cancela, vou parar na próxima.",
            "Daqui a uma volta paro.",
            "Os pneus não aguentam mais, vou parar na próxima.",
        ],
    ),
    (
        PtBr,
        BoxNextLap,
        &[
            "Não vou parar agora, vou parar na próxima volta.",
            "A gente vai parar na próxima.",
            "A gente para na próxima volta.",
        ],
    ),
    (
        EsEs,
        BoxNextLap,
        &[
            "No paro en esta, paro en la próxima.",
            "Me quedo en pista esta vuelta, paro en la próxima.",
            "No, paro en la próxima.",
            "Una vuelta más y paro.",
        ],
    ),
    (
        EnGb,
        BoxNextLap,
        &[
            "Not boxing this lap, I'll box next lap.",
            "Stay out this lap, I'll box next lap.",
            "Actually no, I'll box next lap.",
            "Not this lap, next lap.",
            "One more lap then box.",
            "Stop next lap.",
        ],
    ),
    (
        PtPt,
        WantsStop,
        &[
            "Os pneus estão gastos, vou às boxes.",
            "Preciso de parar, os pneus estão mortos.",
            "Vou parar, estou sem pneus.",
            "Vou parar porque os pneus não têm aderência.",
            "A asa da frente está partida, vou às boxes.",
            "Vamos às boxes.",
            "Vou à boxe.",
            "Pit stop.",
            "Preciso de trocar de pneus.",
            "Tenho de ir à box.",
        ],
    ),
    (
        PtBr,
        WantsStop,
        &[
            "Os pneus tão gastos, vou pro box.",
            "Vamos pro box.",
            "Quero trocar pneu.",
        ],
    ),
    (
        EsEs,
        WantsStop,
        &[
            "Neumáticos gastados, voy a parar.",
            "Vamos a boxes.",
            "Me voy a boxes.",
            "Necesito cambiar neumáticos.",
        ],
    ),
    (
        EnGb,
        WantsStop,
        &[
            "Tyres are worn, I need to box.",
            "I'm going to the pits.",
            "I wanna box.",
        ],
    ),
    (
        PtPt,
        BoxOn(StopLap::Lap(12)),
        &[
            "Vou parar na volta doze.",
            "Paro na volta 12.",
            "Box na volta doze.",
        ],
    ),
    (PtBr, BoxOn(StopLap::Lap(12)), &["Vou parar na volta doze."]),
    (EsEs, BoxOn(StopLap::Lap(12)), &["Paro en la vuelta doce."]),
    (
        EnGb,
        BoxOn(StopLap::Lap(22)),
        &["Box on lap twenty two.", "I'll pit on lap 22."],
    ),
    (
        PtPt,
        BoxOn(StopLap::In(2)),
        &["Vou parar daqui a duas voltas.", "Box daqui a 2 voltas."],
    ),
    (
        PtBr,
        BoxOn(StopLap::In(2)),
        &["Vou parar daqui a duas voltas."],
    ),
    (
        EsEs,
        BoxOn(StopLap::In(2)),
        &["Dentro de dos vueltas paro."],
    ),
    (EnGb, BoxOn(StopLap::In(2)), &["I'll pit in two laps."]),
    (
        PtPt,
        BoxOn(StopLap::WindowEnd),
        &["Vou parar na última volta da janela."],
    ),
    (
        PtPt,
        StayOut,
        &[
            "Ainda não vou parar.",
            "Não entro nas boxes.",
            "Mudei de ideias, não paro.",
            "Vou parar, não!",
            "Box na próxima. Afinal não.",
            "Já não paro.",
            "Não paro na próxima.",
            "Os pneus estão bem, não vou parar.",
            "Não vou às boxes, os pneus estão bons.",
        ],
    ),
    (
        PtBr,
        StayOut,
        &[
            "Não vou mais parar.",
            "Não vou parar não.",
            "Deixa pra lá, não vou parar.",
        ],
    ),
    (EsEs, StayOut, &["Ya no voy a parar."]),
    (
        EnGb,
        StayOut,
        &["Actually no.", "I do not want to box.", "Let's stay out."],
    ),
    (
        PtPt,
        NotThisLap,
        &[
            "Não paro nesta volta.",
            "Fico mais uma volta.",
            "Só mais uma volta.",
            "Nesta não.",
            "Vou parar, mas não nesta volta.",
        ],
    ),
    (
        PtBr,
        NotThisLap,
        &["Não vou parar nessa volta.", "Mais uma volta."],
    ),
    (
        EsEs,
        NotThisLap,
        &["No paro en esta vuelta.", "Me quedo una vuelta más."],
    ),
    (
        EnGb,
        NotThisLap,
        &[
            "I won't stop this lap.",
            "Not stopping this lap.",
            "Not this lap.",
            "One more lap.",
        ],
    ),
    (PtPt, Cancel, &["Cancela.", "Esquece."]),
    (PtBr, Cancel, &["Cancela.", "Esquece.", "Deixa pra lá."]),
    (EsEs, Cancel, &["Cancela.", "Olvídalo."]),
    (EnGb, Cancel, &["Cancel that.", "Never mind."]),
    (
        PtPt,
        HowToStop,
        &[
            "Posso pedir para ir às boxes a partir de ti?",
            "Podes pedir a paragem?",
        ],
    ),
    (EsEs, HowToStop, &["¿Puedo pedirte la parada?"]),
    (
        EnGb,
        HowToStop,
        &["Can I ask you to box me?", "Can you request the pit stop?"],
    ),
    (
        PtPt,
        AskOtherCar,
        &[
            "Como estão os pneus do carro da frente?",
            "Como estão os pneus do da frente?",
            "Em que estado estão os pneus do de trás?",
            "Como estão os pneus do Hamilton?",
            "Os pneus dele estão gastos?",
            "Quando é que ele entra nas boxes?",
            "Quando é que o da frente vai parar?",
            "Quanto combustível tem ele?",
            "Qual é a melhor volta dele?",
            "Qual é a melhor volta do da frente?",
            "Qual foi a melhor volta do Hamilton?",
            "Qual foi a última volta dele?",
            "Quanto fez o da frente na última volta?",
        ],
    ),
    (
        PtBr,
        AskOtherCar,
        &[
            "Como tá o pneu do cara da frente?",
            "Como estão os pneus do cara da frente?",
        ],
    ),
    (
        EsEs,
        AskOtherCar,
        &[
            "¿Cómo están las gomas del coche de delante?",
            "¿Cómo están los neumáticos de Alonso?",
            "¿Cuándo va a parar él?",
            "¿Cuál es su mejor vuelta?",
            "¿Cuál fue su última vuelta?",
            "¿Cuál es la mejor vuelta del de delante?",
        ],
    ),
    (
        EnGb,
        AskOtherCar,
        &[
            "How are the tyres of the car ahead?",
            "How are his tyres?",
            "How are Hamilton's tyres?",
            "When is he stopping?",
            "What lap did he pit?",
            "What's his best lap?",
            "What was Hamilton's best lap?",
            "What was the last lap of the car behind?",
        ],
    ),
    (
        PtPt,
        Ask(Question::Tyres),
        &[
            "Pneus?",
            "E os pneus?",
            "Diz-me os pneus.",
            "Qual é o desgaste?",
            "Os pneus estão gastos?",
            "Quero saber como estão os pneus.",
            "Como estão os pneus do lado direito?",
            "Como estão os pneus de chuva?",
        ],
    ),
    (
        EsEs,
        Ask(Question::Tyres),
        &["¿Neumáticos?", "Quiero saber cómo están los neumáticos."],
    ),
    (
        EnGb,
        Ask(Question::Tyres),
        &[
            "Tyres?",
            "I want to know how the tyres are.",
            "How are these tyres doing?",
        ],
    ),
    (
        PtPt,
        Ask(Question::Fuel),
        &[
            "Combustível?",
            "A gasolina dá até ao fim?",
            "Vou ficar sem combustível?",
        ],
    ),
    (
        PtBr,
        Ask(Question::Fuel),
        &[
            "O combustível vai dar?",
            "Quero saber quanto combustível tenho.",
        ],
    ),
    (EsEs, Ask(Question::Fuel), &["¿Llego con el combustible?"]),
    (
        EnGb,
        Ask(Question::Fuel),
        &["Fuel?", "Am I okay on fuel?", "Will the fuel last?"],
    ),
    (
        PtPt,
        Ask(Question::Battery),
        &["Bateria?", "Vou ficar sem bateria?"],
    ),
    (
        EnGb,
        Ask(Question::Battery),
        &["How much energy do I have?"],
    ),
    (
        PtPt,
        Ask(Question::GapAhead),
        &[
            "Qual é a diferença?",
            "Quero saber a quanto está o da frente.",
        ],
    ),
    (EnGb, Ask(Question::GapAhead), &["Gap?"]),
    (
        PtPt,
        Ask(Question::GapBehind),
        &["Quem vem atrás?", "Qual é a minha vantagem?"],
    ),
    (PtBr, Ask(Question::GapBehind), &["Cadê o de trás?"]),
    (EsEs, Ask(Question::GapBehind), &["¿Quién viene detrás?"]),
    (
        EnGb,
        Ask(Question::GapBehind),
        &["Who's behind me?", "What's my lead?"],
    ),
    (PtPt, Ask(Question::LastLap), &["Que tempo fiz?"]),
    (
        PtPt,
        Ask(Question::PitWindow),
        &[
            "Quando troco de pneus?",
            "Quanto falta para a paragem?",
            "Vamos às boxes?",
            "Preciso de parar?",
            "Quantas voltas faltam para o pit?",
            "Quantas voltas faltam pro pit?",
            "Quanto falta para o pit?",
            "Em que volta entramos?",
        ],
    ),
    (
        PtBr,
        Ask(Question::PitWindow),
        &[
            "Quando a gente vai parar?",
            "Quantas voltas faltam para o pit?",
            "Quantas voltas faltam pro pit?",
            "Quanto falta para o pit?",
        ],
    ),
    (
        EsEs,
        Ask(Question::PitWindow),
        &["¿En qué vuelta entramos?", "¿Cuánto falta para el pit?"],
    ),
    (
        EnGb,
        Ask(Question::PitWindow),
        &[
            "When are we coming in?",
            "How long until the stop?",
            "How many laps to box?",
            "How long to the stop?",
        ],
    ),
    (
        PtPt,
        Ask(Question::TyresLast),
        &[
            "Aguento até ao fim com estes pneus?",
            "Quantas voltas aguento com estes pneus?",
            "Consigo ir até ao fim com estes pneus?",
            "Posso ir até ao fim com estes pneus?",
        ],
    ),
    (
        PtBr,
        Ask(Question::TyresLast),
        &["Aguento até o fim com esses pneus?"],
    ),
    (
        EsEs,
        Ask(Question::TyresLast),
        &[
            "¿Aguanto con estos neumáticos hasta el final?",
            "¿Aguantaré hasta el final con estos neumáticos?",
        ],
    ),
];

fn percebe(l: Lingua, quer: &VoiceRequest, falas: &[&str]) -> Vec<String> {
    let mal = falas.iter().map(|f| (f, interpret(f, l)));
    mal.filter(|(_, deu)| deu != quer)
        .map(|(f, deu)| format!("{l:?} {f:?}: {deu:?} em vez de {quer:?}"))
        .collect()
}

#[test]
fn what_he_wants_counts_and_not_only_the_words() {
    let mal: Vec<_> = OUTRAS
        .iter()
        .flat_map(|(l, q, f)| percebe(*l, q, f))
        .collect();
    assert!(mal.is_empty(), "{} mal:\n{}", mal.len(), mal.join("\n"));
}

#[test]
fn fifteen_ways_of_asking_for_each_thing_in_each_language() {
    let mal: Vec<_> = FORMAS
        .iter()
        .flat_map(|(l, q, f)| percebe(*l, q, f))
        .collect();
    assert!(mal.is_empty(), "{} mal:\n{}", mal.len(), mal.join("\n"));
    // 4 pedidos de paragem e as perguntas, em cada língua.
    assert_eq!(FORMAS.len(), 4 * (4 + Question::ALL.len()));
}

/// Nada disto é um pedido para parar.
#[test]
fn these_are_not_a_box_request() {
    for (l, falas) in [
        (
            PtPt,
            &[
                "não quero parar",
                "não dá para parar aqui",
                "para de falar",
                "Bandeira vermelha, volta às boxes",
                "o da frente vai parar",
                "o da frente foi às boxes",
                "vou parar de poupar",
                "quero parar de defender",
                "vou parar o carro",
                "saí das boxes agora",
                "não ouvi, box?",
                "a box dele foi lenta",
                "quando é a box",
                "devia ter parado",
            ][..],
        ),
        (
            PtBr,
            &[
                "não quero parar",
                "não dá pra parar aqui",
                "para de falar",
                "o da frente vai pro box",
                "vou parar de atacar",
                "o cara da frente parou",
                "saí do box agora",
                "volta pro box",
                "o box dele foi lento",
                "devia ter parado",
            ],
        ),
        (
            EsEs,
            &[
                "no quiero parar",
                "no se puede parar aquí",
                "deja de hablar",
                "el de delante va a parar",
                "voy a parar de ahorrar",
                "bandera roja, vuelve a boxes",
                "salí de boxes ahora",
                "quiero parar de defender",
                "el box de él fue lento",
                "debería haber parado",
            ],
        ),
        (
            EnGb,
            &[
                "I don't want to stop",
                "you can't stop here",
                "stop talking",
                "stop now",
                "the car ahead is boxing",
                "I'm going to stop saving",
                "red flag, back to the pits",
                "I want you to stop",
                "he will box",
                "the pit lane is busy",
                "I just left the box",
                "should have stopped",
            ],
        ),
    ] {
        for f in falas {
            let r = interpret(f, l);
            assert!(!matches!(r, BoxNow | BoxNextLap | WantsStop), "{f}: {r:?}");
        }
    }
}

/// Nada disto pede uma paragem, a desfaz ou pergunta alguma coisa das que se sabem.
const NADA: &[(Lingua, &[&str])] = &[
    (
        PtPt,
        &[
            "Esquece os pneus.",
            "Cancela o modo poupar.",
            "Falta mais uma volta.",
            "Mais uma volta e acaba.",
            "Não entro bem na curva 3.",
            "Vou parar na curva doze.",
            "Paro de atacar na próxima.",
            "O da frente vai parar nesta volta.",
            "O da frente parou, vou parar.",
            "Vou trocar o mapa do motor.",
            "Estou a entrar na reta.",
            "Na próxima volta.",
            "Agora não.",
            "Não.",
            "Não box.",
            "Não fico em pista.",
            "Não paro de derrapar.",
            "Não digas box.",
            "Vou parar na próxima paragem para duros.",
            "Vou parar na volta zero.",
            "Vou parar na volta duzentas.",
            "Já parei.",
            "Os pneus estão gastos.",
            "Os pneus estão frios.",
            "Acho que os pneus estão gastos.",
            "Os pneus aguentam.",
            "Quero saber dos pneus.",
            "O da frente tem os pneus gastos.",
            "Que tempo fiz na volta 3?",
            "Que tempo fez o da frente?",
            "Qual é a vantagem dele?",
        ],
    ),
    (
        PtBr,
        &[
            "Para.",
            "Para agora.",
            "Não para de falar.",
            "O pneu acabou.",
        ],
    ),
    (
        EsEs,
        &[
            "Para ya.",
            "No.",
            "Ahora no.",
            "Parada.",
            "No me quedo fuera.",
            "No pares.",
            "Paro de atacar.",
            "El de delante entra en esta vuelta.",
        ],
    ),
    (
        EnGb,
        &[
            "Stop.",
            "Stop now please.",
            "Stop the car.",
            "Not now.",
            "No.",
            "No grip.",
            "One more lap to go.",
            "He stops this lap.",
            "They will box next lap.",
            "The leader pits this lap.",
            "I'm in the pits.",
            "The box was slow.",
            "The tyres are gone.",
            "Tyres are cold.",
            "What time did Hamilton do?",
        ],
    ),
];

#[test]
fn what_is_not_for_the_pits_changes_nothing() {
    for (l, falas) in NADA {
        for f in *falas {
            let r = interpret(f, *l);
            let conversa = matches!(
                r,
                VoiceRequest::Free(_)
                    | VoiceRequest::UnsureStop
                    | VoiceRequest::Unknown
                    | VoiceRequest::Complaint { .. }
            );
            assert!(conversa, "{l:?} {f}: {r:?}");
        }
    }
}

/// Também não têm a ver com a paragem dele, mas agora têm resposta. (Mudou de propósito: o engenheiro dizia que não
/// tinha percebido.)
#[test]
fn these_questions_are_not_for_the_pits_either() {
    use crate::voice_request::Subject::{Brakes, Engine, NotYet, OthersStop, Rain};
    for (l, frase, quer) in [
        (PtPt, "Quanto tempo perco nas boxes?", NotYet),
        (PtPt, "Quem parou?", OthersStop),
        (PtPt, "Quando vai parar o Hamilton?", OthersStop),
        (PtPt, "Quando vai parar de chover?", Rain),
        (PtPt, "Que tempo vai fazer?", Rain),
        (PtPt, "Quem vai à frente?", NotYet),
        (PtPt, "Qual é o desgaste do motor?", Engine),
        (PtPt, "Os travões aguentam até ao fim?", Brakes),
        (PtPt, "Como estão os travões?", Brakes),
        (PtPt, "Como está o tempo?", Rain),
        (PtBr, "Como estão os freios?", Brakes),
        (EsEs, "¿Cómo están los frenos?", Brakes),
        (EnGb, "How are the brakes?", Brakes),
        (EsEs, "¿Qué tiempo hace?", Rain),
        (EnGb, "When is Hamilton stopping?", OthersStop),
        (EnGb, "Is he boxing this lap?", OthersStop),
        // Entra o Safety Car, não ele.
        (PtPt, "Quando vai entrar o safety car?", NotYet),
        (EsEs, "¿Cuándo va a entrar el safety car?", NotYet),
        (EnGb, "When will the safety car come in?", NotYet),
    ] {
        let r = interpret(frase, l);
        assert_eq!(r, VoiceRequest::Ask(Question::Other(quer)), "{frase}");
    }
}

/// "Preciso de poupar?" pergunta pelo combustível, ou pelos pneus ou pela bateria se os disser. Sem perguntar
/// é um pedido, ou conversa. (Mudou de propósito: o engenheiro dizia que não tinha percebido.)
#[test]
fn having_to_save_is_a_question_about_the_fuel() {
    use Question::{Battery, Fuel, Tyres};
    for (l, quer, falas) in [
        (
            PtPt,
            Fuel,
            &[
                "Preciso de poupar?",
                "Preciso de poupar combustível?",
                "Ainda tenho de poupar?",
                "Já posso parar de poupar?",
                "Já não preciso de poupar combustível?",
            ][..],
        ),
        (PtPt, Tyres, &["Preciso de poupar os pneus?"]),
        (PtPt, Battery, &["Tenho de poupar a bateria?"]),
        (
            PtBr,
            Fuel,
            &[
                "Preciso economizar?",
                "Já posso parar de economizar combustível?",
            ],
        ),
        (
            EsEs,
            Fuel,
            &[
                "¿Tengo que ahorrar?",
                "¿Todavía tengo que ahorrar combustible?",
            ],
        ),
        (EsEs, Tyres, &["¿Tengo que cuidar los neumáticos?"]),
        (
            EnGb,
            Fuel,
            &["Do I need to save fuel?", "Can I stop saving?"],
        ),
        (EnGb, Tyres, &["Should I save the tyres?"]),
    ] {
        for f in falas {
            assert_eq!(interpret(f, l), Ask(quer), "{l:?} {f}");
        }
    }
    let pede = interpret("Poupar combustível", PtPt);
    assert!(matches!(pede, VoiceRequest::Command(_)), "{pede:?}");
    for f in [
        "Preciso de poupar.",
        "Não sei onde perco tempo.",
        "Onde perde ele tempo?",
    ] {
        let r = interpret(f, PtPt);
        assert!(!matches!(r, Ask(_)), "{f}: {r:?}");
    }
}

/// Conversa, queixas e pedidos de fazer alguma coisa não são perguntas sobre como ela está.
#[test]
fn these_are_not_questions_about_the_race() {
    for (l, falas) in [
        (
            PtPt,
            &[
                "o carro da frente travou cedo",
                "como poupo os pneus?",
                "como guardo bateria?",
                "Não sei como estão os pneus.",
                "Não me digas a distância para o da frente.",
                "É a última volta?",
                "Quanto falta para a última volta?",
                "Quanta bateria tem o da frente?",
                "a asa da frente está partida",
                "Quanto perdi com a asa da frente?",
                "Posso parar de defender?",
                "Muda para o modo de energia máximo.",
                "qual é o melhor pneu",
                "a frente do carro foge",
            ][..],
        ),
        (
            EsEs,
            &[
                "el coche de delante frenó pronto",
                "¿cómo ahorro combustible?",
                "¿Es la última vuelta?",
                "¿Cuánto falta para la última vuelta?",
                "¿Cuánta batería tiene el de delante?",
                "el alerón de delante está roto",
                "No sé cómo están los neumáticos.",
            ],
        ),
        (
            EnGb,
            &[
                "the car ahead braked early",
                "how do I save the battery?",
                "Is this the last lap?",
                "How long until the last lap?",
                "How much fuel does the car ahead have?",
                "the front wing is broken",
                "I don't know how the tyres are.",
                "Can you stop talking about the tyres?",
                "Should I stop defending?",
                "How do I deploy the battery?",
            ],
        ),
    ] {
        for f in falas {
            let r = interpret(f, l);
            assert!(!matches!(r, Ask(_)), "{f}: {r:?}");
        }
    }
}

/// O que já se percebia antes continua igual, com as palavras novas pelo meio.
#[test]
fn a_mode_or_a_repeat_wins_over_a_question() {
    use VoiceRequest::{Command, Repeat};
    for (l, f, quer) in [
        (PtPt, "modo poupar pneus", Command("modo poupar pneus")),
        (PtPt, "poupa os pneus de trás", Command("modo poupar pneus")),
        (PtPt, "Podes repetir a distância?", Repeat),
        (
            EsEs,
            "modo carrera para la última vuelta",
            Command("modo corrida"),
        ),
        (
            EnGb,
            "save fuel for the last lap",
            Command("modo poupar combustível"),
        ),
        (EnGb, "Say again, what's the gap?", Repeat),
    ] {
        assert_eq!(interpret(f, l), quer, "{f}");
    }
    // Um pedido e uma queixa na mesma frase: conta o pedido.
    let r = interpret("Os pneus não têm aderência, fala mais devagar", PtPt);
    assert!(matches!(r, Command(_) | VoiceRequest::Free(_)), "{r:?}");
}

/// Um texto comprido ou estragado não faz o programa falhar.
#[test]
fn rubbish_is_not_a_request() {
    let longo = "box ".repeat(5_000);
    let conversa = "vou parar box quando paramos bateria ".repeat(1_000);
    let estranho = "bóx\u{0} \u{301}\u{fffd} 🏁 ¿¿¿";
    for l in [PtPt, PtBr, EsEs, EnGb] {
        // O reconhecimento às vezes repete a mesma palavra sem parar.
        assert_eq!(interpret(&longo, l), BoxNow);
        let r = interpret(&conversa, l);
        assert!(
            matches!(r, VoiceRequest::Free(_) | VoiceRequest::Unknown),
            "{l:?}"
        );
        let r = interpret(estranho, l);
        assert!(!matches!(r, Ask(_)), "{r:?}");
        for f in ["", "?", "¿", "a", "box de de de de o o", "não", "é"] {
            interpret(f, l);
        }
    }
}
