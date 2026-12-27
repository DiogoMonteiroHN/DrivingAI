//! O que se percebe quando o reconhecimento escreve mal, e o que nunca pode passar por um pedido.
//!
//! As frases dos pilotos são inventadas. O que "se ouviu" são formas que saíram de gravações de teste feitas com
//! vozes sintéticas (ver [`super::trocas`]), e não prova como ouve um piloto a sério.

use super::formas::{FORMAS, MAIS, SEM_PONTO};
use super::{Question, VoiceRequest, interpret};
use crate::Lingua::{self, EnGb, EsEs, PtBr, PtPt};
use Question::{BestLap, GapAhead, GapBehind, LastLap, Race, Tyres, TyresLast};
use VoiceRequest::{Ask, BoxNextLap, BoxNow, StayOut, WantsStop};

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
    ] {
        let r = interpret(t, PtPt);
        assert!(!ordem(&r), "{t}: {r:?}");
    }
    assert_eq!(interpret("Então, box.", PtPt), BoxNow);
    assert_eq!(interpret("Então não vou parar.", PtPt), StayOut);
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
