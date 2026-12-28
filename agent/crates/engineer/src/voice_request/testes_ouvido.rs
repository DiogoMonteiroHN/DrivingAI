//! O que se percebe quando o reconhecimento escreve mal, e o que nunca pode passar por um pedido.
//!
//! As frases dos pilotos são inventadas. O que "se ouviu" são formas que saíram de gravações de teste feitas com
//! vozes sintéticas (ver [`super::trocas`]), e não prova como ouve um piloto a sério.

use super::formas::{FORMAS, MAIS, SEM_PONTO};
use super::{Question, VoiceRequest, interpret};
use crate::Lingua::{self, EnGb, EsEs, PtBr, PtPt};
use Question::{BestLap, GapAhead, GapBehind, LastLap, Race, Tyres, TyresLast};
use VoiceRequest::{Ask, BoxNextLap, BoxNow, NotThisLap, StayOut, UnsureStop, WantsStop};

const LINGUAS: [Lingua; 4] = [PtPt, PtBr, EsEs, EnGb];

/// Mexe na paragem, no modo ou na voz.
fn ordem(r: &VoiceRequest) -> bool {
    match r {
        BoxNow
        | BoxNextLap
        | VoiceRequest::BoxOn(_)
        | WantsStop
        | StayOut
        | VoiceRequest::NotThisLap
        | VoiceRequest::Cancel
        | VoiceRequest::Command(_) => true,
        VoiceRequest::Free(t) => {
            crate::prefs::DriverPrefs::default().apply_command(t)
                != crate::prefs::PrefChange::NotUnderstood
        }
        VoiceRequest::Repeat
        | VoiceRequest::HowToStop
        | Ask(_)
        | VoiceRequest::AskOtherCar
        | VoiceRequest::Complaint { .. }
        | VoiceRequest::UnsureStop
        | VoiceRequest::Unknown => false,
    }
}

fn percebe(casos: &[(Lingua, VoiceRequest, &[&str])]) {
    for (l, quer, ouvidos) in casos {
        for t in *ouvidos {
            assert_eq!(interpret(t, *l), *quer, "{l:?} {t}");
        }
    }
}

#[test]
fn a_misheard_box_is_still_a_box() {
    percebe(&[
        (
            PtPt,
            BoxNow,
            &["Fox.", "Vox!", "Fox, fox.", "Фокс.", "Foxes!"],
        ),
        (
            PtPt,
            BoxNow,
            &["Fox nesta volta.", "Walks agora.", "Ok, vox."],
        ),
        (
            PtPt,
            BoxNextLap,
            &["Fox na próxima volta.", "Próximo volta, vox."],
        ),
        (PtPt, WantsStop, &["Vou às botes.", "Quero parar-se."]),
        (PtBr, BoxNow, &["Fox.", "Бокс.", "Fox nessa volta."]),
        (PtBr, BoxNextLap, &["Fox na próxima volta."]),
        (
            EsEs,
            BoxNow,
            &["Vox.", "Books, books.", "Boxen esta vuelta."],
        ),
        (EsEs, BoxNextLap, &["Boxen la próxima vuelta."]),
        (EnGb, BoxNow, &["Boks.", "Fox this lap.", "Box this slap."]),
        (
            EnGb,
            BoxNow,
            &["Unboxing this lab.", "Fox now, please.", "Fox, box!"],
        ),
        (EnGb, WantsStop, &["A box."]),
        // Começa como um aviso do engenheiro, mas é um pedido.
        (
            EnGb,
            BoxNow,
            &[
                "It's raining, box for inters.",
                "It's raining: box for inters.",
            ],
        ),
        (
            EnGb,
            BoxNextLap,
            &["Fox next slap.", "I'm coming next slap."],
        ),
    ]);
}

/// "Quero parar no boxe" combinava a paragem já para esta volta; "no box" não.
#[test]
fn boxe_is_the_same_as_box() {
    percebe(&[
        (
            PtBr,
            WantsStop,
            &["Eu quero parar no boxe.", "Quero ir pro boxe."],
        ),
        (PtBr, BoxNextLap, &["Vou pro boxe na próxima volta."]),
        (PtBr, StayOut, &["Não vou pro boxe."]),
        (PtBr, Ask(Question::PitWindow), &["Quando eu vou pro boxe?"]),
        (PtPt, BoxNow, &["Boxe.", "Boxe, boxe!"]),
        (PtPt, WantsStop, &["Vou às boxe.", "Vou à boxe."]),
    ]);
    assert!(!ordem(&interpret("O da frente vai pro boxe.", PtBr)));
}

#[test]
fn a_misheard_no_still_cancels_the_stop() {
    percebe(&[
        (
            PtPt,
            StayOut,
            &["Fica em pista.", "Já não pago.", "Não quero pai."],
        ),
        (PtPt, StayOut, &["Não vou às botas."]),
        (EsEs, StayOut, &["Me quedo en vista."]),
        (EnGb, StayOut, &["And not boxing.", "I went box."]),
    ]);
}

/// "I won't box" ouve-se "I will box" ou "I want box", "not boxing" ouve-se "no boxing", e "nã vou parar" ouve-se
/// "na vou parar". Mais vale pedir para repetir do que combinar uma paragem ao contrário.
#[test]
fn a_refusal_never_becomes_a_box() {
    percebe(&[
        (
            EnGb,
            StayOut,
            &[
                "No boxing.",
                "No boxes.",
                "No pitting.",
                "No pits.",
                "No stopping.",
                "No coming in.",
                "I will not box.",
            ],
        ),
        (EnGb, VoiceRequest::NotThisLap, &["No boxing this lap."]),
        // "No, box!" continua a ser um pedido.
        (EnGb, BoxNow, &["No, boxing.", "No, coming in."]),
        // Quem quer parar diz isto, e percebe-se.
        (
            EnGb,
            WantsStop,
            &["I'll box.", "I want to box.", "I want a box."],
        ),
        (
            EnGb,
            WantsStop,
            &["I want new tyres.", "I will need to box."],
        ),
        (EnGb, BoxNow, &["I'll box this lap.", "We'll box this lap."]),
        (PtPt, BoxNextLap, &["Na próxima vou parar."]),
        (PtPt, WantsStop, &["Vou parar na box.", "Voa às boxes."]),
        (PtPt, BoxNextLap, &["Então, paragem na próxima volta."]),
    ]);
    let duvidas: [(Lingua, &[&str]); 3] = [
        (
            EnGb,
            &[
                "I will box this lap.",
                "I will box this lab.",
                "I will stop this slap.",
                "We will box this lap.",
                "We will pit next lap.",
                "I will box.",
                "I want box.",
                "We want box.",
                "We were box.",
                "I'm in box now.",
                "I will come in.",
                "Okay, I will box this lap.",
                "The box.",
                "The box this lap.",
                "The pits.",
                "And unboxing.",
                "And a boxing.",
                "And I want to pit this lap.",
                // "Boxing now": também não se combina ficar em pista.
                "Boxing no.",
                "Box no.",
            ],
        ),
        (
            PtPt,
            &[
                "Na vou parar.",
                "No vou parar.",
                "Na vou às boxes.",
                "Na voa às boxes.",
                "Eu na quero parar.",
                "Já na vou parar.",
                "Na paro nesta volta.",
                "Na box.",
                "E vou parar.",
            ],
        ),
        (PtBr, &["Na vou parar.", "E vou parar.", "No vou pro box."]),
    ];
    for (l, frases) in duvidas {
        for t in frases {
            let r = interpret(t, l);
            assert!(!ordem(&r), "{l:?} {t}: {r:?}");
        }
    }
}

/// "No need to box this lap" combinava uma paragem para esta volta. Com um "no" colado ao pedido nunca se combina:
/// se não é uma recusa conhecida, pede-se para repetir.
#[test]
fn no_need_to_box_is_a_refusal() {
    let recusas: [(VoiceRequest, &[&str]); 2] = [
        (
            StayOut,
            &[
                "No need to box.",
                "No need to pit.",
                "No reason to stop.",
                "There's no need to box.",
                "No pit stop.",
            ],
        ),
        (
            NotThisLap,
            &[
                "No need to box this lap.",
                "No need to box now.",
                "No reason to pit this lap.",
                "No pit stop this lap.",
                "No stop this lap.",
            ],
        ),
    ];
    for (quer, frases) in recusas {
        for t in frases {
            assert_eq!(interpret(t, EnGb), quer, "{t}");
            let t = format!("Tyres are good, {}", t.to_lowercase());
            assert_eq!(interpret(&t, EnGb), quer, "{t}");
        }
    }
    percebe(&[
        (
            EnGb,
            UnsureStop,
            &["No going to box.", "No I want to box.", "No need box."],
        ),
        (
            EnGb,
            BoxNow,
            &["No, box!", "No, box this lap.", "No. Pit this lap."],
        ),
        (EnGb, WantsStop, &["No, I want to box.", "I need to box."]),
        (EnGb, StayOut, &["No staying out.", "No, stay out."]),
    ]);
}

/// "Vou às boxes, não tenho aderência." respondia "Fica fora." e apagava a paragem combinada: o "não" é do motivo.
/// Sem uma pausa que os separe, também pode ser "vou às boxes não, …", e pede-se para repetir.
#[test]
fn a_reason_that_starts_with_no_does_not_cancel_the_stop() {
    let pedidos: [(Lingua, VoiceRequest, &str, &[&str]); 9] = [
        (
            PtPt,
            WantsStop,
            "Vou às boxes",
            &["não tenho aderência", "não há aderência", "não tenho pneus"],
        ),
        (
            PtPt,
            BoxNow,
            "Box",
            &["não há aderência", "não tenho pneus"],
        ),
        (
            PtPt,
            BoxNextLap,
            "Paro na próxima",
            &["não tenho aderência"],
        ),
        (
            PtBr,
            WantsStop,
            "Vou pro box",
            &["não tenho mais pneu", "não tem aderência"],
        ),
        (PtBr, BoxNow, "Box", &["não tem aderência"]),
        (
            EsEs,
            WantsStop,
            "Voy a boxes",
            &["no hay agarre", "no tengo agarre"],
        ),
        (EsEs, BoxNow, "Box", &["no hay agarre"]),
        (EnGb, BoxNow, "Box this lap", &["no grip", "no grip left"]),
        (EnGb, BoxNow, "I'm coming in", &["no grip left", "no grip"]),
    ];
    for (l, quer, pedido, motivos) in pedidos {
        for m in motivos {
            for pausa in [", ", ". ", "! "] {
                let t = format!("{pedido}{pausa}{m}.");
                assert_eq!(interpret(&t, l), quer, "{l:?} {t}");
            }
            let t = format!("{pedido} {m}.");
            let r = interpret(&t, l);
            assert!(r == quer || r == UnsureStop, "{l:?} {t}: {r:?}");
        }
    }
    // O "não" que é mesmo do pedido.
    percebe(&[
        (
            PtPt,
            StayOut,
            &["Vou às boxes, não.", "Não vou às boxes, não há chuva."],
        ),
        (PtPt, StayOut, &["Fico em pista, não há chuva."]),
        (PtBr, StayOut, &["Vou pro box não.", "Não vou pro box não."]),
        (EnGb, StayOut, &["Box, no, the tyres are good."]),
        (
            PtPt,
            NotThisLap,
            &["Nesta volta não.", "Nesta volta não, engenheiro."],
        ),
    ]);
}

/// "Cancela, já não chove." dava "Não percebi, podes repetir?", e a paragem ficava marcada: com o "não" ou sem ele,
/// ele já não para.
#[test]
fn a_refusal_with_a_reason_that_starts_with_no_is_still_a_refusal() {
    use VoiceRequest::Cancel;
    let recusas: [(Lingua, VoiceRequest, &[&str], &[&str]); 10] = [
        (
            PtPt,
            Cancel,
            &["Cancela", "Esquece"],
            &["já não chove", "não está a chover", "os pneus aguentam"],
        ),
        (
            PtPt,
            StayOut,
            &["Afinal não", "Vou parar não", "Fico em pista"],
            &["já não chove", "não tenho danos", "não está a chover"],
        ),
        (
            PtPt,
            NotThisLap,
            &["Nesta volta não", "Mais uma volta"],
            &["não está a chover", "já não chove"],
        ),
        (PtBr, Cancel, &["Cancela"], &["não tá chovendo"]),
        (
            PtBr,
            StayOut,
            &["Vou parar não", "Afinal não"],
            &["não tá chovendo", "não tenho danos"],
        ),
        (
            EsEs,
            Cancel,
            &["Cancela", "Olvídalo"],
            &["ya no está lloviendo", "ya no llueve"],
        ),
        (EsEs, StayOut, &["Al final no"], &["no tengo daños"]),
        (
            EnGb,
            Cancel,
            &["Cancel"],
            &["no damage", "it's not raining", "the tyres are fine"],
        ),
        (EnGb, StayOut, &["Actually no"], &["no damage", "no rain"]),
        (EnGb, NotThisLap, &["Not this lap"], &["no rain"]),
    ];
    for (l, quer, pedidos, motivos) in recusas {
        for p in pedidos {
            for m in motivos {
                for pausa in [", ", ". "] {
                    let t = format!("{p}{pausa}{m}.");
                    assert_eq!(interpret(&t, l), quer, "{l:?} {t}");
                }
            }
        }
    }
    percebe(&[
        // Com uma palavra pelo meio também.
        (
            PtPt,
            Cancel,
            &[
                "Cancela, afinal não está a chover.",
                "Cancela, ainda não chove.",
                "Não, cancela, já não chove.",
                "Cancela, por favor, já não chove.",
                "Ok, então cancela, já não chove.",
                "Cancela, já não chove e os pneus aguentam.",
                "Cancela já não chove.",
                "Cancela, já não... não chove.",
            ],
        ),
        (
            PtPt,
            NotThisLap,
            &[
                "Nesta volta não, afinal não chove.",
                "Mais uma volta, ainda não chove.",
            ],
        ),
        (EsEs, Cancel, &["Olvídalo, aquí no está lloviendo."]),
        (EnGb, Cancel, &["Cancel, actually no rain."]),
        // O "não" é outra vez do motivo, e ele quer parar: a pista está a secar.
        (
            PtPt,
            WantsStop,
            &[
                "Vou às boxes, já não chove.",
                "Vou às boxes, não está a chover.",
            ],
        ),
        (PtBr, WantsStop, &["Vou pro box, não tá chovendo."]),
        (EsEs, WantsStop, &["Voy a boxes, no llueve."]),
        (EsEs, BoxNow, &["Box, ya no llueve."]),
        (EsEs, BoxNextLap, &["Voy a parar en la próxima, no llueve."]),
        (EnGb, BoxNow, &["Box, not raining."]),
        // Um "box" depois de uma pausa já é outro pedido.
        (EnGb, BoxNextLap, &["No need to box, box next lap."]),
        (PtPt, BoxNextLap, &["Não paro, paro na próxima."]),
        (PtPt, BoxNow, &["Box, box, box, box!"]),
        // E um "não" repetido sozinho não é.
        (
            PtPt,
            NotThisLap,
            &["Nesta volta não, não.", "Nesta volta não, não, não!"],
        ),
        (EsEs, NotThisLap, &["Esta vuelta no, no."]),
        // "Só mais uma volta" não é uma condição.
        (
            PtPt,
            NotThisLap,
            &["Só mais uma volta com os pneus gastos."],
        ),
        (EsEs, NotThisLap, &["Solo una vuelta más con lluvia."]),
        (EnGb, NotThisLap, &["Only one more lap in the rain."]),
    ]);
}

/// Uma paragem marcada não se cancela sem ele o pedir: esqueceu os pneus que ia pôr, ou o motivo é para parar.
#[test]
fn forgetting_the_tyres_or_a_reason_to_stop_does_not_cancel_the_stop() {
    let frases: [(Lingua, &[&str]); 4] = [
        (
            PtPt,
            &[
                "Esquece os pneus.",
                "Esquece os pneus de chuva, já não chove.",
                "Esquece os macios, está a chover.",
                "Deixa estar os pneus, os pneus aguentam.",
                "Já não chove, esquece os intermédios.",
                "Esquece, tenho um furo.",
                "Esquece, não tenho aderência.",
                "Mudei de ideias, os pneus estão gastos.",
                "Mudei de ideias, os pneus estão bem gastos.",
                "Esquece, está a chover.",
                "Esquece, com esta chuva não aguentam.",
                "Mudei de ideias, nenhum dos pneus aguenta.",
                "Mudei de ideias, só pneus está bem.",
                "Mudei de ideias, macios porque já não chove.",
                "Mudei de ideias, só a asa porque os pneus estão bons.",
                "Não mudei de ideias, já não chove.",
            ],
        ),
        (
            PtBr,
            &[
                "Deixa pra lá os pneus, não tá chovendo.",
                "Não cancela, não tá chovendo.",
                "Não, não cancela, não tá chovendo.",
                "Esquece, os pneus não aguentam.",
            ],
        ),
        (
            EsEs,
            &[
                "Cancela los intermedios, ya no llueve.",
                "Cancela, si no llueve.",
                "Olvídalo, con esta lluvia no aguantan.",
                "He cambiado de idea, los neumáticos están muertos.",
            ],
        ),
        (
            EnGb,
            &[
                "Never mind the softs, it's raining.",
                "I've changed my mind, the tyres are gone.",
                "Forget it, no grip.",
                "Cancel, no it's raining.",
                "Changed my mind, rain tyres are fine.",
                "Forget it, it's no good in the rain.",
            ],
        ),
    ];
    for (l, frases) in frases {
        for t in frases {
            let r = interpret(t, l);
            let recusa = matches!(r, VoiceRequest::Cancel | StayOut | NotThisLap);
            assert!(!recusa, "{l:?} {t}: {r:?}");
        }
    }
}

/// Cancelar a paragem por outras palavras marcava uma. E no Brasil o "não" também vem depois: "cancela não".
#[test]
fn cancelling_in_other_words_is_a_doubt_and_never_an_order() {
    percebe(&[
        (
            PtPt,
            UnsureStop,
            &[
                "Deixa estar a box.",
                "Deixa estar a box, já não chove.",
                "Cancela, a box, já não chove.",
                "Cancela já a paragem, já não chove.",
            ],
        ),
        (
            PtBr,
            UnsureStop,
            &[
                "Deixa pra lá o box, não tá chovendo.",
                "Cancela não.",
                "Cancela não, não tá chovendo.",
                "Esquece não, não tá chovendo.",
            ],
        ),
        (EsEs, UnsureStop, &["Cancela ya la parada, no llueve."]),
        (
            EnGb,
            UnsureStop,
            &[
                "Cancel the pit.",
                "Cancel the pit, no rain.",
                "Never mind the box, no rain.",
            ],
        ),
        // Com uma pausa é um pedido novo.
        (EnGb, BoxNow, &["Cancel that, box now."]),
        (PtPt, WantsStop, &["Esquece, vou às boxes."]),
    ]);
}

/// Quem hesita repete uma palavra, e o reconhecimento põe-lhe uma vírgula.
#[test]
fn a_repeated_word_does_not_change_the_request() {
    percebe(&[
        (
            PtPt,
            WantsStop,
            &["Vou, vou às boxes.", "Vou às... às boxes."],
        ),
        (PtPt, BoxNextLap, &["Vou... vou parar na próxima."]),
        (PtPt, StayOut, &["Fico, fico em pista."]),
        (PtPt, NotThisLap, &["Mais, mais uma volta."]),
        (EsEs, WantsStop, &["Voy, voy a boxes."]),
        (EnGb, StayOut, &["Stay, stay out.", "Don't, don't box."]),
        (EnGb, WantsStop, &["I want to, to box."]),
        (
            EnGb,
            NotThisLap,
            &["I won't box, box now.", "I'm not boxing, boxing this lap."],
        ),
        (EnGb, StayOut, &["Cancel the pit, pit stop."]),
        (PtBr, NotThisLap, &["Não vou pro box... box agora."]),
        // Um "não" repetido antes de um motivo para parar é do motivo.
        (PtPt, BoxNow, &["Box! Não, não tenho pneus!"]),
        (
            PtPt,
            WantsStop,
            &["Vou às boxes, não, não tenho aderência."],
        ),
        (EsEs, WantsStop, &["Voy a boxes, no... no hay agarre."]),
        (EnGb, BoxNow, &["I'm coming in. No... no grip."]),
        (PtPt, BoxNow, &["Mais uma volta não, box!"]),
        (PtPt, StayOut, &["Mais uma volta? Não."]),
        // Aqui tanto pode ser do motivo como do pedido.
        (
            PtPt,
            UnsureStop,
            &[
                "Box, não, não chove.",
                "Box, já não... não chove.",
                "Mais uma volta não aguentam os pneus.",
                "Mais uma volta não, não tenho pneus.",
                "Mais uma volta não, já não chove.",
                "Mais uma volta não.",
            ],
        ),
        (EnGb, UnsureStop, &["Box this lap. No. No rain."]),
    ]);
}

/// "Só paro com chuva" é uma condição, como "só paro se chover".
#[test]
fn only_with_rain_is_a_condition() {
    percebe(&[
        (
            PtPt,
            UnsureStop,
            &[
                "Só vou às boxes com chuva.",
                "Só vou parar com os pneus gastos.",
                "Só paro na próxima com chuva.",
                "Só vou parar na chuva.",
                "Vou parar só com chuva.",
            ],
        ),
        (
            PtBr,
            UnsureStop,
            &["Só vou pro box com chuva.", "Só vou parar com chuva."],
        ),
        (
            EsEs,
            UnsureStop,
            &[
                "Solo voy a boxes con lluvia.",
                "Sólo voy a parar con lluvia.",
                "Voy a parar solo con lluvia.",
            ],
        ),
        (
            EnGb,
            UnsureStop,
            &[
                "Only box in the rain.",
                "I'll only pit in the rain.",
                "I'm only pitting in the rain.",
                "I'll box only with damage.",
            ],
        ),
        // Sem condição, é um pedido.
        (PtPt, BoxNextLap, &["Só paro na próxima."]),
        (PtPt, WantsStop, &["Só vou às boxes porque está a chover."]),
        (PtPt, WantsStop, &["Vou às boxes com danos."]),
        (EsEs, WantsStop, &["Voy a boxes con daños."]),
        (EnGb, BoxNow, &["Box this lap with damage."]),
    ]);
}

/// Não se sabe se para: diz-se isso ([`crate::answers::unsure_stop`]), e não que não se percebeu nada. Nem
/// "Entendido.", como a uma queixa dos pneus.
#[test]
fn a_doubt_about_the_stop_is_known_as_one() {
    percebe(&[
        (
            EnGb,
            UnsureStop,
            &["I will box.", "I will pit this lap.", "I'm in box."],
        ),
        (
            PtPt,
            UnsureStop,
            &["Então vou às boxes.", "Box não tem os pneus."],
        ),
        (EsEs, UnsureStop, &["Voy a boxes si llueve."]),
        (EnGb, VoiceRequest::Unknown, &["Blah blah."]),
    ]);
}

/// "Só vou parar se chover" não é "vou parar", bem ou mal escrito ("parar de chover").
#[test]
fn a_stop_with_a_condition_is_not_a_stop() {
    let nada: [(Lingua, &[&str]); 4] = [
        (
            PtPt,
            &[
                "Só vou parar se chover.",
                "Vou parar se chover.",
                "Só paro com chuva.",
                "Só vou parar se os pneus estão mortos.",
                "Vou parar se tenho danos.",
                "Vou parar se na próxima volta chover.",
                "Fox se chover.",
                "Box se chover.",
                "Só vou parar de chover.",
                "Vou parar a chover.",
                "Vou às boxes de chuva.",
                // O "se" some-se depois de um S.
                "Vou às boxes chover.",
                "Vou parar na próxima. Chover.",
            ],
        ),
        (
            PtBr,
            &[
                "Eu só vou parar se chover.",
                "Eu só vou parar de chover.",
                "Vou para o boxe chover.",
            ],
        ),
        (
            EsEs,
            &[
                "Solo voy a parar si llueve.",
                "Voy a boxes si llueve.",
                "Voy a boxes, si llueve.",
                "Voy a boxes y llueve.",
                "Voy a boxes llueve.",
                "Voy a parar si los neumáticos están muertos.",
                "Box en esta vuelta si llueve.",
            ],
        ),
        (EnGb, &["I'll box if it rains.", "A box if it rains."]),
    ];
    for (l, frases) in nada {
        for t in frases {
            let r = interpret(t, l);
            assert!(!ordem(&r), "{l:?} {t}: {r:?}");
        }
    }
    percebe(&[
        (
            PtPt,
            WantsStop,
            &[
                "Vou parar-se.",
                "Vou parar, está a chover.",
                "Vou parar porque está a chover.",
                "Vou parar, a asa está partida.",
                "Vou parar a asa está partida.",
            ],
        ),
        (PtPt, BoxNow, &["Quero parar-se nesta volta."]),
        (PtPt, BoxNextLap, &["Fox-se na próxima volta."]),
        (
            EsEs,
            WantsStop,
            &[
                "Sí, voy a parar.",
                "Vale, sí voy a parar.",
                "Voy a parar, sí.",
            ],
        ),
        (EsEs, BoxNextLap, &["No paro en esta, sí en la próxima."]),
        (EsEs, WantsStop, &["Voy a boxes, está lloviendo."]),
    ]);
}

/// "O da frente está em modo atacar" mudava o modo dele, e "ele vai mais depressa" a voz do engenheiro.
#[test]
fn what_the_other_car_does_changes_nothing() {
    let nada: [(Lingua, &[&str]); 4] = [
        (
            PtPt,
            &[
                "O da frente está em modo atacar.",
                "Ou da frente tem modo atacar.",
                "O detrás tem modo ataque.",
                "O de trás está em modo de atacar.",
                "O Hamilton está em modo atacar.",
                "Ele ataca nas retas.",
                "Ele vai mais depressa nas retas.",
                "O Hamilton vai mais depressa.",
                "Eu vou mais devagar aqui.",
                "O motor está mais alto.",
            ],
        ),
        (
            PtBr,
            &["O cara da frente tá em modo ataque.", "Ele tá mais rápido."],
        ),
        (
            EsEs,
            &[
                "El de delante va más rápido.",
                "El de delante está en modo atacar.",
                "Hamilton va más rápido.",
            ],
        ),
        (
            EnGb,
            &[
                "He's in attack mode.",
                "They are in race mode.",
                "Hamilton is in attack mode.",
                "The engine is louder.",
            ],
        ),
    ];
    for (l, frases) in nada {
        for t in frases {
            let r = interpret(t, l);
            assert!(!ordem(&r), "{l:?} {t}: {r:?}");
        }
    }
    // O que ele pede continua a valer, mesmo que a seguir fale do outro.
    let cmd = VoiceRequest::Command;
    percebe(&[
        (
            PtPt,
            cmd("modo atacar"),
            &[
                "Modo atacar, ele está perto.",
                "Ele está perto, modo atacar!",
            ],
        ),
        (PtPt, cmd("modo defender"), &["Modo defender do de trás."]),
        (
            PtPt,
            cmd("modo poupar pneus"),
            &["Poupa os pneus da frente."],
        ),
        (PtBr, cmd("fala mais devagar"), &["Vai mais devagar."]),
        (PtPt, cmd("modo corrida"), &["Esta volta em modo corrida."]),
        (EsEs, cmd("modo atacar"), &["Modo atacar, está cerca."]),
        (EnGb, cmd("modo corrida"), &["Go back to race mode."]),
        (EnGb, cmd("modo atacar"), &["Attack mode, he's close."]),
    ]);
    for (t, modo) in [
        ("Ataca, ele está perto.", "Modo atacar."),
        ("Ele está em modo atacar, modo defender.", "Modo defender."),
    ] {
        let VoiceRequest::Free(r) = interpret(t, PtPt) else {
            panic!("{t}");
        };
        let mudou = crate::DriverPrefs::default().apply_command(&r);
        assert_eq!(mudou, crate::PrefChange::Applied(modo.into()), "{t}");
    }
}

/// "Já não vou parar" ouve-se "então eu vou parar". Não se combina uma paragem ao contrário.
#[test]
fn then_i_will_stop_is_not_an_order() {
    for t in [
        "Então eu vou parar.",
        "Então vou parar.",
        "Então, vou parar.",
        "Então vou parar na próxima volta.",
        "Então paro nesta volta.",
        "Então vou às boxes.",
        "Então, para a próxima.",
        // "Nã vou parar", com uma vírgula que ele não disse.
        "Não, vou parar nesta volta.",
        "Não, vou entrar nas boxes.",
    ] {
        let r = interpret(t, PtPt);
        assert!(!ordem(&r), "{t}: {r:?}");
    }
    assert_eq!(interpret("Então, box.", PtPt), BoxNow);
    // No Brasil não se ouviu essa troca, e é assim que se diz.
    assert_eq!(interpret("Então vou pro box.", PtBr), WantsStop);
    assert_eq!(interpret("Então eu vou pro box agora.", PtBr), BoxNow);
    assert_eq!(interpret("Então não vou parar.", PtPt), StayOut);
    assert_eq!(interpret("Não, não vou parar.", PtPt), StayOut);
    assert_eq!(interpret("Não, box!", PtPt), BoxNow);
}

/// Respondia "Combinado, volto a falar disso.", como a "quero saber dos pneus".
#[test]
fn wanting_to_know_the_wear_is_a_question() {
    percebe(&[
        (PtPt, Ask(Tyres), &["Quero saber o desgaste dos pneus."]),
        (
            EsEs,
            Ask(Tyres),
            &["Quiero saber el desgaste de los neumáticos."],
        ),
    ]);
    let r = interpret("Quero saber dos pneus.", PtPt);
    assert!(matches!(r, VoiceRequest::Free(_)), "{r:?}");
}

#[test]
fn a_misheard_question_is_answered() {
    percebe(&[
        (
            PtPt,
            Ask(Tyres),
            &["Fiz-me como estão os pneus?", "Como estão os primeiros?"],
        ),
        (PtPt, Ask(Tyres), &["Os pneus estão bastos?"]),
        (
            PtPt,
            Ask(TyresLast),
            &[
                "Os pneus aguentam até o fim.",
                "Achas que os que meus aguentam?",
                "Os primeiros chegam ao fim.",
            ],
        ),
        (
            PtPt,
            Ask(GapBehind),
            &["A quanto está o que traz?", "E o caso de trás?"],
        ),
        (PtPt, Ask(BestLap), &["Qual foi a minha melhor bolta?"]),
        (PtPt, Ask(Race), &["Quantas foltas faltam?"]),
        (EsEs, Ask(GapAhead), &["¿A cuánto está el de adelante?"]),
        (
            EnGb,
            Ask(LastLap),
            &["Last luck time.", "Tell me my last slap."],
        ),
        (EnGb, Ask(TyresLast), &["Will the ties last?"]),
        (EnGb, Ask(BestLap), &["Best luck time."]),
    ]);
}

/// As formas com que se compara têm de se perceber à letra; as do fim, mesmo sem o ponto de interrogação.
#[test]
fn every_form_is_understood_as_written() {
    for (l, quer, frases) in MAIS.iter().chain(SEM_PONTO) {
        for t in *frases {
            assert_eq!(interpret(t, *l), *quer, "{l:?} {t}");
        }
    }
    for (l, quer, frases) in SEM_PONTO {
        for t in *frases {
            let t = t.trim_matches(['?', '¿']);
            assert_eq!(interpret(t, *l), *quer, "{l:?} {t}");
        }
    }
}

/// Uma palavra parecida não chega para uma ordem, nem numa pergunta para se responder a outra coisa.
#[test]
fn what_only_sounds_like_a_request_is_not_one() {
    let nada: [(Lingua, &[&str]); 4] = [
        (
            PtPt,
            &[
                "Passo na próxima volta.",
                "Ataco na próxima volta.",
                "Foco na próxima volta.",
                "Fogo!",
                "Fosse esta volta melhor.",
                "Gosto desta fox.",
                "Books.",
                "O da frente fox nesta volta.",
                "Ele vai às botes.",
                "Arme nesta volta.",
                "Fox na volta 2.",
                "Fox daqui a três voltas.",
                "Vou passar.",
                "Vou pará-lo.",
                "Como estão os travões?",
                "Como estão os outros?",
                "Quem são os primeiros?",
                "Onde estão os primeiros?",
                "Qual é o melhor primeiro?",
                "Como está o carro de cima?",
                "A quanto estou dos primeiros?",
                "Como está o tempo?",
                "Como está o meu colega?",
                "Os pneus não aguentam até ao fim.",
            ],
        ),
        (
            PtBr,
            &[
                "Foco na próxima volta.",
                "Focus na próxima volta.",
                "Passo ele na próxima volta.",
                "Eles não param nessa volta.",
                "Quer ir pro box nessa volta.",
                "Como estão os freios?",
                "Vou pegar ele.",
            ],
        ),
        (
            EsEs,
            &[
                "Vos en la próxima vuelta.",
                "Lo paso en la próxima vuelta.",
                "El de delante vox en esta vuelta.",
                "¿Cómo están los frenos?",
                "Me gusta la voz.",
                "Voy a pasar.",
            ],
        ),
        (
            EnGb,
            &[
                "Fox.",
                "Fox, fox.",
                // Um palavrão mal ouvido, e o que se passa.
                "Fox, my tyres are gone.",
                "Fox, I've got a puncture.",
                "Fox, it's raining.",
                "Fox, one more lap.",
                "Folks.",
                "He got hit this lap.",
                "Hit this lap.",
                "I like this fox.",
                "Not this luck.",
                "How are the brakes?",
                "I'll pass him next slap.",
            ],
        ),
    ];
    for (l, frases) in nada {
        for t in frases {
            let r = interpret(t, l);
            assert!(!ordem(&r) && !matches!(r, Ask(_)), "{l:?} {t}: {r:?}");
        }
    }
}

/// O microfone pode apanhar o engenheiro das colunas. Do catálogo todo da voz, só passam por ordens as frases
/// que são as mesmas palavras do piloto; e quase nenhuma por uma pergunta.
#[test]
fn the_engineer_does_not_answer_himself() {
    let iguais = |l: Lingua| -> &[&str] {
        match l {
            PtPt | PtBr => &[
                "Box, box.",
                "Box nesta volta.",
                "Ataca agora.",
                "Volume mais ",
                "Só o essencial a partir de agora.",
                "Modo ",
            ],
            EsEs => &[
                "Box, box.",
                "Box en esta vuelta.",
                "Volumen más ",
                "A partir de ahora, solo lo esencial.",
                "Modo ",
            ],
            EnGb => &[
                "Box, box.",
                "Box this lap.",
                // Também a diz o piloto, e o engenheiro cala-se quando ele carrega no botão.
                "It's raining: box for inters.",
                "Stay out.",
                "Volume up.",
                "Volume down.",
                "Essentials only from now on.",
                "Race mode.",
                "Qualifying mode.",
                "Tyre-saving mode.",
                "Fuel-saving mode.",
                "Attack mode.",
                "Defend mode.",
            ],
        }
    };
    for (l, yaml) in [
        (PtPt, include_str!("../../../../voice/catalog/pt-PT.yaml")),
        (PtBr, include_str!("../../../../voice/catalog/pt-BR.yaml")),
        (EsEs, include_str!("../../../../voice/catalog/es-ES.yaml")),
        (EnGb, include_str!("../../../../voice/catalog/en-GB.yaml")),
    ] {
        let frases: Vec<&str> = yaml
            .lines()
            .filter_map(|x| x.split_once("texto: \"")?.1.strip_suffix("\"}"))
            .collect();
        assert!(frases.len() > 1_000, "{l:?}: o catálogo mudou de formato");
        let mut perguntas = Vec::new();
        for f in &frases {
            let r = interpret(f, l);
            let igual = iguais(l).iter().any(|i| f.starts_with(i));
            assert!(igual || !ordem(&r), "{l:?} {f}: {r:?}");
            if matches!(r, Ask(_)) {
                perguntas.push(f);
            }
        }
        assert!(
            perguntas.len() * 100 <= frases.len(),
            "{l:?}: {perguntas:?}"
        );
    }
}

/// Com uma letra trocada, uma forma de pedir ou ainda se percebe, ou não é nada: nunca é outra ordem, e quase
/// nunca outra pergunta. (Uma amostra: as letras todas são muitas.)
#[test]
fn one_wrong_letter_never_turns_one_request_into_another() {
    let formas = FORMAS
        .iter()
        .map(|(l, quer, f)| (l, quer, &f[..]))
        .chain(MAIS.iter().chain(SEM_PONTO).map(|(l, q, f)| (l, q, *f)));
    let mut novas = "aostrepmu".chars().cycle();
    let (mut todas, mut trocadas) = (0, Vec::new());
    for (l, quer, frases) in formas {
        for t in frases {
            for (i, c) in t.char_indices().step_by(5) {
                if !c.is_alphabetic() {
                    continue;
                }
                let nova = novas.next().unwrap_or('a');
                let mal = format!("{}{nova}{}", &t[..i], &t[i + c.len_utf8()..]);
                let r = interpret(&mal, *l);
                let livre = matches!(r, VoiceRequest::Free(_));
                assert!(
                    r == *quer || livre || !ordem(&r),
                    "{l:?} {t} → {mal}: {r:?}"
                );
                todas += 1;
                if r != *quer && matches!(r, Ask(_)) {
                    trocadas.push(format!("{l:?} {t} → {mal}: {r:?}"));
                }
            }
        }
    }
    assert!(trocadas.len() * 100 <= todas, "{todas}: {trocadas:#?}");
}

/// Um texto comprido não se lê: isto corre na thread do engenheiro.
#[test]
fn a_long_text_is_not_a_request() {
    for l in LINGUAS {
        for t in [
            "vou parar já ".repeat(400),
            "box próxima volta next lap ".repeat(400),
            "ф".repeat(50_000),
        ] {
            assert_eq!(interpret(&t, l), VoiceRequest::Unknown, "{l:?}");
        }
    }
}
