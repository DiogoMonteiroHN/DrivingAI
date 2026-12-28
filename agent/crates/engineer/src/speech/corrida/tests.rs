use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use super::*;
use crate::Lingua;
use crate::para_voz::extenso;
use crate::speech::{Recorded, pieces as de_todas};

const LINGUAS: [&str; 4] = ["pt-PT", "pt-BR", "es-ES", "en-GB"];

fn pasta(lingua: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../voice")
        .join(lingua)
}

fn manifesto(lingua: &str) -> serde_json::Value {
    let m = std::fs::read_to_string(pasta(lingua).join("manifest.json")).unwrap();
    serde_json::from_str(&m).unwrap()
}

/// Cada linha da tabela com os números que pode ter.
fn textos(tabela: &[Frase]) -> Vec<String> {
    let mut out = Vec::new();
    for f in tabela {
        if f.0.contains("{}") {
            let numeros = match f.0 {
                TEMPERATURA_DA_PISTA => 10..=60,
                t if t.contains("volta {}") => 1..=60,
                _ => 1..=30,
            };
            out.extend(numeros.map(|n| com_numero(f.0, n)));
        } else {
            out.push(f.0.to_string());
        }
    }
    out
}

/// A tabela tal como está no desenho aprovado (secção 12), com a curva 8 e a volta 12.
#[test]
fn every_combination_has_its_pieces_and_its_mark() {
    use Manda::{Conduzir, LevantarOPe, Nada};
    let esperado: &[(&str, &[&str], Manda)] = &[
        (
            "Onde perdeste mais tempo foi na curva 8.",
            &["summary.lost_most", "corner.end.8"],
            Nada,
        ),
        (
            "Curva 8: muito bem, igual à referência.",
            &["corner.8", "corner.good"],
            Nada,
        ),
        ("Boa travagem.", &["praise.good_braking"], Nada),
        ("Isso mesmo.", &["praise.thats_it"], Nada),
        (
            "Boa volta! Mas ainda há tempo na travagem da curva 8.",
            &["praise.good_lap", "praise.more_in_braking", "corner.end.8"],
            Nada,
        ),
        (
            "Overtake disponível.",
            &["energy.overtake_available"],
            Conduzir,
        ),
        (
            "Overtake disponível. Usa-o à saída da curva 8.",
            &[
                "energy.overtake_available",
                "energy.overtake_use_exit",
                "corner.end.8",
            ],
            Conduzir,
        ),
        (
            "Overtake indisponível.",
            &["energy.overtake_unavailable"],
            Nada,
        ),
        ("Pista a 34 graus.", &["track.temp.34"], Nada),
        (
            "Volta ao modo de energia médio.",
            &["energy.medium"],
            Conduzir,
        ),
        (
            "Guarda energia na reta para a saída da curva 8.",
            &["energy.save_for", "corner.end.8"],
            Conduzir,
        ),
        (
            "Modo de energia máximo a partir da curva 8.",
            &["energy.max_from", "corner.end.8"],
            Conduzir,
        ),
        (
            "Levanta o pé antes da curva 8.",
            &["energy.harvest_before", "corner.end.8"],
            LevantarOPe,
        ),
        (
            "Bateria baixa, recupera energia.",
            &["energy.battery_low"],
            Nada,
        ),
        (
            "Bateria cheia, podes gastar.",
            &["energy.battery_full"],
            Nada,
        ),
        (
            "Volta de saída, aquece os pneus.",
            &["session.out_lap"],
            Nada,
        ),
        ("Os pneus estão bem.", &["tyres.ok"], Nada),
        ("Box nesta volta.", &["pit.box_this_lap"], Nada),
        ("Fica fora.", &["pit.stay_out"], Nada),
        ("Paramos na volta 12.", &["pit.on_lap", "lap.end.12"], Nada),
        (
            "A tua última volta foi de 1:23,456.",
            &["voice.last_lap", "time.min.1", "time.sec.23", "time.end.5"],
            Nada,
        ),
        (
            "Ainda não tens nenhuma volta válida.",
            &["voice.no_valid_lap"],
            Nada,
        ),
        (
            "Estás a mais de dez segundos do carro da frente.",
            &["gap.start", "gap.ahead.many"],
            Nada,
        ),
        (
            "Estás a mais de dez segundos do carro de trás.",
            &["gap.start", "gap.behind.many"],
            Nada,
        ),
        ("Tens os detalhes no painel.", &["summary.see_panel"], Nada),
        (
            "Entendido. A paragem pede-se no jogo.",
            &["pit.ask_in_game"],
            Nada,
        ),
        ("Bateria a meio.", &["energy.battery_half"], Nada),
        (
            "A seguir, curva 8: acelera com suavidade à saída.",
            &["corner.next.8", "rain.smooth_throttle"],
            Conduzir,
        ),
        (
            "A seguir, curva 8: menos volante na entrada.",
            &["corner.next.8", "limits.tip_less_steer"],
            Conduzir,
        ),
        (
            "A seguir, curva 8: acelera um pouco mais tarde.",
            &["corner.next.8", "limits.tip_throttle_later"],
            Conduzir,
        ),
        (
            "Curva 8: leva mais velocidade.",
            &["corner.8", "speed.more"],
            Conduzir,
        ),
        (
            "A seguir, curva 8: leva mais velocidade.",
            &["corner.next.8", "speed.more"],
            Conduzir,
        ),
    ];
    for (texto, ids, manda) in esperado {
        // Por onde a voz pergunta, não só por esta tabela.
        assert_eq!(de_todas(texto).as_deref().unwrap_or_default(), *ids);
        assert_eq!(marca(texto), *manda, "{texto}");
    }
    // Não há linhas a mais nem a menos (a última volta não está na tabela: tem um tempo).
    assert_eq!(esperado.len(), FRASES.len() + 1);
}

/// O pedaço no manifesto e o `.ogg` no disco, nas 4 línguas, com todos os números.
#[test]
fn everything_is_recorded_in_every_language() {
    let mut ids: BTreeSet<String> = textos(FRASES)
        .iter()
        .flat_map(|t| de_todas(t).unwrap_or_else(|| panic!("sem pedaços: {t}")))
        .collect();
    ids.insert("voice.last_lap".into());
    for lingua in LINGUAS {
        let m = manifesto(lingua);
        for id in &ids {
            assert!(m["frases"].get(id).is_some(), "{id} em {lingua}");
            let som = pasta(lingua).join(format!("{id}.ogg"));
            assert!(som.is_file(), "{}", som.display());
        }
    }
}

/// O que se ouve em PT-PT são as palavras do texto: um id trocado dizia outra coisa.
#[test]
fn the_voice_says_the_words_of_the_text() {
    let m = manifesto("pt-PT");
    let palavras = |t: &str| {
        t.to_lowercase()
            .split(|c: char| !c.is_alphanumeric())
            .filter(|p| !p.is_empty())
            .map(|p| match p.parse() {
                Ok(n) => extenso(n, Lingua::PtPt),
                Err(_) => p.to_string(),
            })
            .collect::<Vec<_>>()
            .join(" ")
    };
    for t in textos(FRASES) {
        let dito: Vec<&str> = de_todas(&t)
            .unwrap()
            .iter()
            .map(|id| m["frases"][id]["texto"].as_str().unwrap())
            .collect();
        assert_eq!(palavras(&dito.join(" ")), palavras(&t));
    }
}

#[test]
fn a_number_without_audio_has_no_pieces() {
    for t in [
        "Levanta o pé antes da curva 0.",
        "Levanta o pé antes da curva 31.",
        "Levanta o pé antes da curva 08.",
        "Levanta o pé antes da curva -8.",
        "Levanta o pé antes da curva 99999999999.",
        "Levanta o pé antes da curva {}.",
        "Levanta o pé antes da curva oito.",
        "Paramos na volta 61.",
        "Curva 31: muito bem, igual à referência.",
        "A seguir, curva 8. menos volante na entrada.",
        "A tua última volta foi de 0:00,000.",
        "A tua última volta foi de amanhã.",
        "A tua última volta foi de ",
    ] {
        assert_eq!(de_todas(t), None, "{t}");
    }
    assert!(in_catalog("lap.end.1") && in_catalog("lap.end.60"));
    assert!(!in_catalog("lap.end.0") && !in_catalog("lap.end.61") && !in_catalog("corner.end.{}"));
}

/// O desenho escreve "Curva N, …" como se ouve; o resto do engenheiro escreve "Curva N: …".
#[test]
fn a_comma_after_the_corner_is_the_same_phrase() {
    for (a, b) in [
        (
            "Curva 8, muito bem, igual à referência.",
            "Curva 8: muito bem, igual à referência.",
        ),
        (
            "A seguir, curva 8, menos volante na entrada.",
            "A seguir, curva 8: menos volante na entrada.",
        ),
        (
            "Curva 8, mais três décimas. Travaste tarde.",
            "Curva 8: mais três décimas. Travaste tarde.",
        ),
    ] {
        assert_eq!(de_todas(a), de_todas(b));
        assert!(de_todas(a).is_some());
        assert_eq!(marca(a), marca(b));
    }
}

#[test]
fn the_last_lap_is_said_like_the_target_lap() {
    assert_eq!(
        ultima_volta(83_456).as_deref(),
        Some("A tua última volta foi de 1:23,456.")
    );
    let t = ultima_volta(59_999).unwrap();
    assert_eq!(
        de_todas(&t).unwrap(),
        ["voice.last_lap", "time.min.1", "time.sec.0", "time.end.0"]
    );
    assert_eq!(marca(&t), Manda::Nada);
    assert_eq!(ultima_volta(0), None);
    assert_eq!(ultima_volta(u32::MAX), None);
}

/// Uma frase por gravar já tem texto, pedaço e marca. Sem o pedaço na biblioteca não se diz; com
/// ele, passa a dizer-se sem mudar código.
#[test]
fn a_phrase_waiting_for_its_audio_is_said_as_soon_as_it_exists() {
    let novos = [
        (ASA_MAIS_UM, "wing.front_more", Manda::Nada),
        (ASA_MENOS_UM, "wing.front_less", Manda::Nada),
        (PASSAGEM_TARDE, "pass.late", Manda::Nada),
        (PASSAGEM_CEDO, "pass.early", Manda::Nada),
        (PASSAGEM_DEVAGAR, "pass.slow", Manda::Nada),
        (PASSAGEM_ACELERADOR, "pass.throttle", Manda::Nada),
        (POUPA_MAIS, "fuel.still_short", Manda::Nada),
        (COMBUSTIVEL_A_JUSTA, "fuel.just_enough", Manda::Nada),
        (PNEUS_NAO_AGUENTAM, "tyres.not_to_end", Manda::Nada),
        (JA_PARASTE, "pit.already", Manda::Nada),
        (EM_PRIMEIRO, "gap.leading", Manda::Nada),
        (MAIS_DE_METADE, "energy.above_half", Manda::Nada),
        (MENOS_DE_METADE, "energy.below_half", Manda::Nada),
    ];
    assert_eq!(novos.len(), POR_GRAVAR.len());
    let com = |ids: BTreeSet<String>| {
        Recorded::new(move |t| {
            de_todas(t).is_some_and(|p| p.iter().all(|id| ids.contains(id.as_str())))
        })
    };
    for lingua in LINGUAS {
        let ids: BTreeSet<String> = manifesto(lingua)["frases"]
            .as_object()
            .unwrap()
            .keys()
            .cloned()
            .collect();
        for (modelo, id, manda) in novos {
            let texto = com_numero(modelo, 8);
            assert!(de_todas(&texto).unwrap().contains(&id.to_string()), "{id}");
            assert_eq!(marca(&texto), manda, "{texto}");
            let mut sem = ids.clone();
            sem.remove(id);
            assert!(!com(sem.clone()).has(&texto), "{lingua}: {texto}");
            sem.insert(id.to_string());
            assert!(com(sem).has(&texto), "{lingua}: {texto}");
        }
    }
}

const CAUSAS: [(&str, &str); 4] = [
    ("Travaste tarde.", "pass.late"),
    ("Travaste cedo.", "pass.early"),
    ("Passaste devagar.", "pass.slow"),
    ("Aceleraste tarde.", "pass.throttle"),
];

/// "Curva 8: mais três décimas. Travaste tarde.", com todas as curvas, décimas e causas: os pedaços
/// certos, e nunca manda fazer nada.
#[test]
fn what_a_corner_just_cost_has_its_pieces_and_asks_for_nothing() {
    let t = passagem(8, 3, PASSAGEM_TARDE);
    assert_eq!(t, "Curva 8: mais três décimas. Travaste tarde.");
    assert_eq!(
        de_todas(&t).unwrap(),
        ["corner.8", "delta.plus.3", "pass.late"]
    );
    assert_eq!(
        passagem(12, 1, PASSAGEM_DEVAGAR),
        "Curva 12: mais uma décima. Passaste devagar."
    );
    for curva in 1..=30 {
        for decimas in 1..=9 {
            for (causa, id) in CAUSAS {
                let t = passagem(curva, decimas, causa);
                let ids = [
                    format!("corner.{curva}"),
                    format!("delta.plus.{decimas}"),
                    id.into(),
                ];
                assert_eq!(de_todas(&t).unwrap(), ids, "{t}");
                assert_eq!(marca(&t), Manda::Nada, "{t}");
                assert!(ids.iter().all(|id| crate::speech::in_catalog(id)), "{t}");
            }
        }
    }
    // Sem a causa: só a curva e o tempo.
    for (curva, decimas) in (1..=30).flat_map(|c| (1..=9).map(move |d| (c, d))) {
        let t = so_o_tempo(curva, decimas);
        let ids = [format!("corner.{curva}"), format!("delta.plus.{decimas}")];
        assert_eq!(de_todas(&t).unwrap(), ids, "{t}");
        assert_eq!(marca(&t), Manda::Nada, "{t}");
    }
    assert_eq!(so_o_tempo(8, 3), "Curva 8: mais três décimas.");
    // Fora do que está gravado, nunca se diz mais do que foi nem se rebenta.
    assert_eq!(passagem(8, 0, PASSAGEM_CEDO), passagem(8, 1, PASSAGEM_CEDO));
    assert_eq!(
        passagem(8, 12, PASSAGEM_CEDO),
        passagem(8, 9, PASSAGEM_CEDO)
    );
    assert!(!in_catalog("delta.plus.0") && !in_catalog("delta.plus.10"));
    assert!(!in_catalog("pass.other"));
}

/// Um texto parecido, ou com um número que não há, não tem pedaços: nem se diz metade.
#[test]
fn almost_the_same_text_has_no_pieces() {
    for t in [
        "Curva 0: mais três décimas. Travaste tarde.",
        "Curva 31: mais três décimas. Travaste tarde.",
        "Curva 08: mais três décimas. Travaste tarde.",
        "Curva oito: mais três décimas. Travaste tarde.",
        "Curva : mais três décimas. Travaste tarde.",
        "Curva 8: mais 3 décimas. Travaste tarde.",
        "Curva 8: mais dez décimas. Travaste tarde.",
        "Curva 8: mais um segundo. Travaste tarde.",
        "Curva 8: mais três décimas. Travaste.",
        "Curva 8: mais três décimas. .",
        "Curva 8: mais três décimas",
        "Curva 8: mais três décimas..",
        "Curva 31: mais três décimas.",
        "Curva 8: mais dez décimas.",
        "Curva 8: menos três décimas. Travaste tarde.",
        "Curva 8: mais três décimas. Travaste tarde. Travaste cedo.",
        "A seguir, curva 8: mais três décimas. Travaste tarde.",
    ] {
        assert_eq!(de_todas(t), None, "{t}");
    }
}

/// A curva, as décimas e as quatro causas têm áudio nas 4 línguas. Se faltar o de uma causa, a frase dela não
/// se diz. Só o tempo pode dizer-se sempre.
#[test]
fn without_the_reason_recorded_only_the_time_can_be_said() {
    for lingua in LINGUAS {
        let m = manifesto(lingua);
        let mut ids: BTreeSet<String> = m["frases"].as_object().unwrap().keys().cloned().collect();
        let gravados = (1..=30)
            .map(|n| format!("corner.{n}"))
            .chain((1..=9).map(|n| format!("delta.plus.{n}")))
            .chain(CAUSAS.map(|(_, id)| id.to_string()));
        for id in gravados {
            assert!(ids.contains(&id), "{id} em {lingua}");
        }
        let catalogo = pasta("catalog").join(format!("{lingua}.yaml"));
        let catalogo = std::fs::read_to_string(catalogo).unwrap();
        for (causa, id) in CAUSAS {
            assert!(
                catalogo.contains(&format!("{{id: {id}, tipo: fim, ")),
                "{id} em {lingua}"
            );
            ids.remove(id);
            let sem = ids.clone();
            let voz = Recorded::new(move |t| {
                de_todas(t).is_some_and(|p| p.iter().all(|i| sem.contains(i)))
            });
            assert!(!voz.can_say(&passagem(8, 3, causa)), "{lingua}: {causa}");
            assert!(voz.can_say(&so_o_tempo(8, 3)), "{lingua}");
        }
    }
    // O que se escreve em português é o que está no catálogo para gravar.
    let pt = std::fs::read_to_string(pasta("catalog").join("pt-PT.yaml")).unwrap();
    for (causa, id) in CAUSAS {
        assert!(pt.contains(&format!("{{id: {id}, tipo: fim, texto: \"{causa}\"}}")));
    }
    for (n, d) in DECIMAS.iter().enumerate() {
        let linha = format!(
            "{{id: delta.plus.{}, tipo: fim, texto: \"mais {d}.\"}}",
            n + 1
        );
        assert!(pt.contains(&linha), "{linha}");
    }
}

/// Nenhum pedaço que o engenheiro sabe dizer fica sem marca.
#[test]
fn every_recorded_piece_has_a_mark() {
    let mut vistos = 0;
    for (id, _) in manifesto("pt-PT")["frases"].as_object().unwrap() {
        if crate::speech::in_catalog(id) {
            vistos += 1;
            assert!(marca_do_pedaco(id).is_some() || in_catalog(id), "{id}");
        }
    }
    assert!(vistos > 900, "{vistos}");
    assert_eq!(marca_do_pedaco("coisa.nova"), None);
}

#[test]
fn what_the_phrases_we_already_had_tell_him_to_do() {
    use Manda::{Conduzir, Nada};
    for (t, manda) in [
        ("Curva 3: trava 15 metros mais tarde.", Conduzir),
        ("A seguir, curva 3: trava 15 metros mais cedo.", Conduzir),
        ("Curva 3: acelera a fundo 15 metros mais cedo.", Conduzir),
        (
            "Curva 3: leva mais velocidade, 125 km/h no meio em vez de 110.",
            Conduzir,
        ),
        ("Curva 3: faz a curva em 3.ª.", Conduzir),
        (
            "Curva 3: perdes tempo aqui, segue a linha da referência.",
            Conduzir,
        ),
        // Sem pedaços (105 metros não estão gravados): na dúvida, conta-se que manda.
        ("Curva 3: trava 105 metros mais tarde.", Conduzir),
        ("Curva 3: o teu colega ganha-te 0,2 segundos.", Nada),
        // Pedidos gerais.
        (crate::car_health::SAVE_FUEL, Nada),
        (crate::stint::SAVE_TYRES, Nada),
        (crate::stint::REAR_TYRES, Nada),
        ("Tens combustível para mais doze voltas.", Nada),
        (
            "Estás a um segundo e duas décimas do carro da frente.",
            Nada,
        ),
        ("Entendido.", Nada),
        ("Uma frase qualquer.", Nada),
        ("", Nada),
    ] {
        assert_eq!(marca(t), manda, "{t}");
    }
}

/// Segurança, regras, chuva e o plano de corrida nunca se calam por causa de um carro à volta.
#[test]
fn safety_and_rules_never_tell_him_how_to_drive() {
    let frases = crate::spotter::PHRASES
        .iter()
        .chain(&crate::steward::PHRASES)
        .chain(&crate::car_health::PHRASES)
        .chain(&crate::speech::PLAN)
        .chain(
            crate::speech::FIXED
                .iter()
                .filter(|(_, id)| ["flag.", "rain."].iter().any(|p| id.starts_with(p))),
        );
    let mut n = 0;
    for (t, _) in frases {
        n += 1;
        assert_eq!(marca(t), Manda::Nada, "{t}");
    }
    assert!(n > 35, "{n}");
    for m in crate::conditions::MINUTOS_GRAVADOS {
        let t = format!("Chuva dentro de {m} minutos.");
        assert_eq!(marca(&t), Manda::Nada, "{t}");
    }
}
