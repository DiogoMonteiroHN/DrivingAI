//! Uma queixa dita ao rádio, pelo agente inteiro: não cala nada, não muda o que se guarda e a
//! resposta é "Não percebi, podes repetir?" (nunca um "Entendido." sem ter feito nada).

use std::sync::Arc;

use drivingai_engineer::{DriverPrefs, Lingua, Topic};
use drivingai_live::LiveHub;
use drivingai_pipeline::Pipeline;

const NAO_PERCEBI: &str = "Não percebi, podes repetir?";

fn agente(lingua: Lingua) -> Pipeline {
    let mut p = Pipeline::new(LiveHub::new(), DriverPrefs::default(), 25);
    p.set_language(lingua, Arc::new(|t: &str| Some(t.to_string())));
    p
}

#[test]
fn a_complaint_over_the_radio_changes_nothing() {
    for (lingua, frases) in [
        (
            Lingua::PtPt,
            [
                "Não dá para travar aos cinquenta.",
                "Os pneus não têm aderência.",
                "A bateria não chega.",
            ],
        ),
        (
            Lingua::PtBr,
            [
                "Não dá pra frear nos cinquenta.",
                "Os pneus não têm aderência.",
                "A bateria não chega.",
            ],
        ),
        (
            Lingua::EsEs,
            [
                "No puedo frenar a los cincuenta.",
                "Los neumáticos no tienen agarre.",
                "La batería no llega.",
            ],
        ),
        (
            Lingua::EnGb,
            [
                "I can't brake at fifty.",
                "The tyres have no grip.",
                "The battery isn't enough.",
            ],
        ),
    ] {
        let mut p = agente(lingua);
        let antes = p.prefs().to_text();
        for (n, frase) in frases.into_iter().enumerate() {
            let r = p.on_driver_said(frase, 1_000 + 10_000 * n as u64);
            assert_eq!(r.as_deref(), Some(NAO_PERCEBI), "{frase}");
            assert_eq!(p.prefs().to_text(), antes, "{frase}");
        }
    }
}

/// Quem pede para os avisos continuarem não fica sem eles.
#[test]
fn asking_for_the_calls_to_go_on_never_mutes_them() {
    for (lingua, frase) in [
        (Lingua::PtPt, "Não quero que os avisos dos pneus parem."),
        (Lingua::PtBr, "Não quero que os avisos de pneu parem."),
        (
            Lingua::EsEs,
            "No quiero que los avisos de neumáticos paren.",
        ),
        (Lingua::EnGb, "I don't want the tyre warnings to stop."),
    ] {
        let mut p = agente(lingua);
        let r = p.on_driver_said(frase, 1_000);
        assert_eq!(r.as_deref(), Some(NAO_PERCEBI), "{frase}");
        assert_eq!(*p.prefs(), DriverPrefs::default(), "{frase}");
    }
}

#[test]
fn asking_for_silence_still_works_and_can_be_undone() {
    for (lingua, calar, voltar) in [
        (
            Lingua::PtPt,
            "Não me fales dos pneus.",
            "Volta a falar dos pneus.",
        ),
        (
            Lingua::PtBr,
            "Para de falar dos pneus.",
            "Pode falar dos pneus de novo.",
        ),
        (
            Lingua::EsEs,
            "Deja de hablar de los neumáticos.",
            "Vuelve a hablar de los neumáticos.",
        ),
        (
            Lingua::EnGb,
            "Don't talk about the tyres.",
            "Talk about the tyres again.",
        ),
    ] {
        let mut p = agente(lingua);
        let r = p.on_driver_said(calar, 1_000);
        assert_eq!(r.as_deref(), Some("Combinado, deixo de falar disso."));
        assert!(p.prefs().is_muted(Topic::Tyres), "{calar}");
        let r = p.on_driver_said(voltar, 20_000);
        assert_eq!(r.as_deref(), Some("Combinado, volto a falar disso."));
        assert_eq!(*p.prefs(), DriverPrefs::default(), "{voltar}");
    }
}
