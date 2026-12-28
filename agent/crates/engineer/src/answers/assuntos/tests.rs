//! Todos os valores são inventados.

use super::super::tests::{LINGUAS, gravadas};
use super::super::{Answer, answer};
use super::*;
use crate::speech::corrida::VER_PAINEL;
use crate::steward::{DRIVE_THROUGH, PENALTY_5S, PENALTY_10S};
use crate::voice_request::Question;

fn responde(s: Subject, f: &Facts, l: Lingua) -> Answer {
    answer(Question::Other(s), f, &gravadas(l, &[]), l)
}

fn com(more: More) -> Facts {
    Facts {
        more,
        ..Facts::default()
    }
}

/// O que se ouve, igual em todas as línguas, e o ecrã em português de Portugal.
fn ouve_e_ve(s: Subject, more: More) -> (String, String) {
    let f = com(more);
    let r: Vec<Answer> = LINGUAS.iter().map(|&l| responde(s, &f, l)).collect();
    assert!(r.iter().all(|a| a.say == r[0].say), "{s:?}: {r:?}");
    // Escrito na língua dele (há frases iguais em português e em espanhol: "Pista: 34 °C.").
    assert!(r.iter().all(|a| !a.screen.is_empty()), "{s:?}");
    assert_ne!(r[0].screen, r[3].screen);
    (r[0].say.clone(), r[0].screen.clone())
}

fn previsao(f: Forecast) -> More {
    More {
        weather: Some(Weather {
            forecast: Some(f),
            ..Weather::default()
        }),
        ..More::default()
    }
}

/// Sem dados não há factos: nem "sem danos", nem "sem chuva", nem "sem penalizações", nem um número.
#[test]
fn without_data_nothing_is_claimed() {
    let nunca = [
        "sem danos",
        "sin daños",
        "no damage",
        "no front wing",
        "sem chuva",
        "sin lluvia",
        "no rain",
        "não está a chover",
        "não está chovendo",
        "sem penaliza",
        "sem puni",
        "sin sancion",
        "no penal",
        "não há safety",
        "no hay safety",
        "no safety",
        "overtake disp",
        "overtake indisp",
    ];
    for s in Subject::ALL {
        for l in LINGUAS {
            let a = responde(s, &Facts::default(), l);
            let quer = if s == Subject::Radio {
                ENTENDIDO
            } else {
                VER_PAINEL
            };
            assert_eq!(a.say, quer, "{s:?}");
            assert!(a.screen.chars().count() > 7, "{s:?} {l:?}: {a:?}");
            let t = a.screen.to_lowercase();
            assert!(!nunca.iter().any(|n| t.contains(n)), "{s:?} {l:?}: {t}");
            let numero = t.contains(|c: char| c.is_ascii_digit());
            // "Onde travo na curva 4?" é só o exemplo do que se pode perguntar.
            assert!(!numero || s == Subject::Corner(None), "{s:?} {l:?}: {t}");
        }
    }
}

/// O que se ouve é sempre uma frase inteira das gravadas, com os limites com que já se diz sozinha.
#[test]
fn what_is_recorded_is_said_when_the_game_gives_the_fact() {
    let danos = |e, d| More {
        damage: Some(Damage {
            front_wing: [e, d],
            ..Damage::default()
        }),
        ..More::default()
    };
    let regras = |p: Penalties| More {
        penalties: Some(p),
        ..More::default()
    };
    let segundos = |s| {
        regras(Penalties {
            seconds: s,
            ..Penalties::default()
        })
    };
    let avisos = |n| {
        regras(Penalties {
            warnings: n,
            ..Penalties::default()
        })
    };
    let chuva = |min| {
        previsao(Forecast {
            until_min: 60,
            rain: Some((min, 70)),
            ..Forecast::default()
        })
    };
    let boost = |ready| More {
        boost: Some(Boost::Overtake {
            ready,
            active: false,
            clear: true,
        }),
        ..More::default()
    };
    for (s, more, quer) in [
        (Subject::Damage, danos(WING_PCT, 0), FRONT_WING),
        (Subject::Damage, danos(0, WING_PCT), FRONT_WING),
        (Subject::Damage, danos(WING_PCT - 1, 0), VER_PAINEL),
        (Subject::Damage, danos(0, 0), VER_PAINEL),
        (Subject::Rain, chuva(5), "Chuva dentro de 5 minutos."),
        // Entre dois números gravados, o de baixo: nunca se promete tempo a mais.
        (Subject::Rain, chuva(19), "Chuva dentro de 15 minutos."),
        (Subject::Rain, chuva(45), VER_PAINEL),
        (Subject::Penalties, segundos(5), PENALTY_5S),
        (Subject::Penalties, segundos(10), PENALTY_10S),
        (Subject::Penalties, segundos(15), VER_PAINEL),
        (Subject::Penalties, segundos(0), VER_PAINEL),
        (
            Subject::Penalties,
            regras(Penalties {
                drive_throughs: 1,
                ..Penalties::default()
            }),
            DRIVE_THROUGH,
        ),
        // Meia resposta era pior do que nenhuma.
        (
            Subject::Penalties,
            regras(Penalties {
                seconds: 5,
                drive_throughs: 1,
                ..Penalties::default()
            }),
            VER_PAINEL,
        ),
        (Subject::TrackLimits, avisos(1), LIMITS[0]),
        (Subject::TrackLimits, avisos(5), LIMITS[4]),
        (Subject::TrackLimits, avisos(6), VER_PAINEL),
        (Subject::TrackLimits, avisos(0), VER_PAINEL),
        (Subject::Overtake, boost(true), OVERTAKE),
        (Subject::Overtake, boost(false), OVERTAKE_FECHADO),
        // Com uma bandeira amarela o engenheiro também não o diz: vê-se.
        (
            Subject::Overtake,
            More {
                boost: Some(Boost::Overtake {
                    ready: true,
                    active: false,
                    clear: false,
                }),
                ..More::default()
            },
            VER_PAINEL,
        ),
        (
            Subject::TrackTemp,
            More {
                track_c: Some(34),
                ..More::default()
            },
            "Pista a 34 graus.",
        ),
        (
            Subject::TrackTemp,
            More {
                track_c: Some(8),
                ..More::default()
            },
            VER_PAINEL,
        ),
        (
            Subject::TrackTemp,
            More {
                track_c: Some(-3),
                ..More::default()
            },
            VER_PAINEL,
        ),
        (
            Subject::StopNow,
            More {
                safety_car: Some(1),
                sc_good_time: true,
                ..More::default()
            },
            SC_PIT,
        ),
        (
            Subject::StopNow,
            More {
                safety_car: Some(1),
                ..More::default()
            },
            VER_PAINEL,
        ),
        (Subject::Radio, More::default(), ENTENDIDO),
    ] {
        assert_eq!(ouve_e_ve(s, more).0, quer, "{s:?} {more:?}");
    }
}

/// Atrás do Safety Car, a frase da janela ("Paramos na volta 12.") calava o que ele quer saber.
#[test]
fn under_a_safety_car_the_window_is_only_on_the_screen() {
    let f = |sc| Facts {
        lap: 5,
        pit_window: Some((12, 16)),
        more: More {
            safety_car: Some(sc),
            ..More::default()
        },
        ..Facts::default()
    };
    let l = Lingua::PtPt;
    let sem = responde(Subject::StopNow, &f(0), l);
    assert_eq!(sem.say, "Paramos na volta 12.");
    for (sc, diz) in [(1, "Safety Car em pista."), (2, "Virtual Safety Car.")] {
        let a = responde(Subject::StopNow, &f(sc), l);
        assert_eq!(a.say, VER_PAINEL);
        assert!(
            a.screen.starts_with(diz) && a.screen.contains("12"),
            "{a:?}"
        );
        // A ordem de parar nesta volta, do engenheiro ou a que ele pediu, não é a janela: ouve-se. Já tarde, não.
        for (box_now, asked_stop) in [(true, None), (false, Some(5))] {
            for late_in_lap in [false, true] {
                let ordem = Facts {
                    box_now,
                    asked_stop,
                    late_in_lap,
                    ..f(sc)
                };
                let quer = if late_in_lap {
                    VER_PAINEL
                } else {
                    BOX_NESTA_VOLTA
                };
                assert_eq!(responde(Subject::StopNow, &ordem, l).say, quer);
            }
        }
    }
}

#[test]
fn the_screen_shows_the_fact_and_never_an_order() {
    let danos = Damage {
        front_wing: [12, 0],
        floor: 7,
        drs_fault: true,
        ..Damage::default()
    };
    let casos = [
        (
            Subject::Damage,
            More {
                damage: Some(Damage::default()),
                ..More::default()
            },
            "Sem danos na asa da frente nem no resto do carro.",
        ),
        (
            Subject::Damage,
            More {
                damage: Some(danos),
                ..More::default()
            },
            "Dano na asa da frente: 12 % (esquerda), 0 % (direita). Avaria: DRS. Outros danos: fundo do carro 7 %.",
        ),
        (
            Subject::Damage,
            More {
                damage: Some(Damage {
                    floor: 7,
                    ..Damage::default()
                }),
                ..More::default()
            },
            "Sem danos na asa da frente. Outros danos: fundo do carro 7 %.",
        ),
        (
            Subject::Engine,
            More {
                damage: Some(Damage {
                    engine: 21,
                    gearbox: 9,
                    ..Damage::default()
                }),
                ..More::default()
            },
            "Dano no motor: 21 %. Na caixa de velocidades: 9 %.",
        ),
        (
            Subject::Rain,
            previsao(Forecast {
                until_min: 30,
                max_pct: 10,
                ..Forecast::default()
            }),
            "Sem chuva prevista nos próximos 30 minutos (até 10 % de probabilidade).",
        ),
        (
            Subject::Rain,
            More {
                weather: Some(Weather::default()),
                ..More::default()
            },
            "Não está a chover. O jogo não deu a previsão.",
        ),
        (
            Subject::Rain,
            More {
                weather: Some(Weather {
                    raining: true,
                    forecast: Some(Forecast {
                        until_min: 30,
                        dry_min: Some(15),
                        ..Forecast::default()
                    }),
                    ..Weather::default()
                }),
                ..More::default()
            },
            "Está a chover. Pela previsão do jogo, para daqui a 15 minutos.",
        ),
        (
            Subject::Penalties,
            More {
                penalties: Some(Penalties::default()),
                ..More::default()
            },
            "Sem penalizações.",
        ),
        (
            Subject::Penalties,
            More {
                penalties: Some(Penalties {
                    seconds: 8,
                    drive_throughs: 1,
                    ..Penalties::default()
                }),
                ..More::default()
            },
            "Penalização de tempo: 8 s. Passagens pelas boxes por cumprir: 1.",
        ),
        (
            Subject::TrackLimits,
            More {
                penalties: Some(Penalties {
                    warnings: 2,
                    ..Penalties::default()
                }),
                ..More::default()
            },
            "Avisos de limites de pista: 2.",
        ),
        (
            Subject::Rejoin,
            More {
                rejoin: Some(9),
                ..More::default()
            },
            "O jogo prevê que voltes à pista em 9.º lugar.",
        ),
        (
            Subject::TrackTemp,
            More {
                track_c: Some(34),
                air_c: Some(22),
                ..More::default()
            },
            "Pista: 34 °C. Ar: 22 °C.",
        ),
        (
            Subject::Brakes,
            More {
                brakes_c: Some([610, 620, 480, 490]),
                ..More::default()
            },
            "Travões (esquerda / direita): frente 610 / 620 °C, trás 480 / 490 °C.",
        ),
        (
            Subject::Sectors,
            More {
                sectors_last: Some([28_123, 35_040, 62_007]),
                sectors_now: [27_999, 0],
                ..More::default()
            },
            "Setores desta volta: 27,999. Última volta: 28,123 / 35,040 / 1:02,007.",
        ),
        (
            Subject::FastestLap,
            More {
                fastest: Some((81_234, true)),
                ..More::default()
            },
            "Volta mais rápida até agora: 1:21,234. É tua.",
        ),
        (
            Subject::Pace,
            More {
                laps: [83_456, 83_900, 0],
                ahead_last: Some(83_100),
                ..More::default()
            },
            "As tuas últimas voltas: 1:23,456, 1:23,900. A última do carro da frente: 1:23,100.",
        ),
        (
            Subject::TyresNow,
            More {
                tyres: Some(TyreSet {
                    name: "medio",
                    c: Some(4),
                    laps: Some(6),
                }),
                used: [Some("medio"), None, None, None],
                ..More::default()
            },
            "Pneus: médio (C4), com 6 voltas. Já usaste: médio.",
        ),
        (
            Subject::WingSetup,
            More {
                front_wing: Some(25),
                next_front_wing: Some(27.0),
                rear_wing: Some(20),
                ..More::default()
            },
            "Asa da frente agora: 25. Na próxima paragem fica: 27. Asa de trás: 20.",
        ),
        (
            Subject::EnergyMode,
            More {
                energy_mode: Some(2),
                ..More::default()
            },
            "Modo de energia agora: volta rápida.",
        ),
        (
            Subject::SafetyCar,
            More {
                safety_car: Some(0),
                ..More::default()
            },
            "Não há Safety Car.",
        ),
        (
            Subject::BrakeBias,
            More {
                brake_bias: Some(56),
                ..More::default()
            },
            "Repartição de travagem agora: 56 % à frente.",
        ),
        (
            Subject::Differential,
            More {
                differential: Some((55, 40)),
                ..More::default()
            },
            "Diferencial agora: 55 % com acelerador, 40 % sem acelerador.",
        ),
        (
            Subject::OthersStop,
            More {
                stops_ahead: Some(OtherStops {
                    stops: 1,
                    in_pits: false,
                }),
                stops_behind: Some(OtherStops {
                    stops: 0,
                    in_pits: true,
                }),
                ..More::default()
            },
            "Carro da frente: 1 paragem. Carro de trás: ainda não parou, está nas boxes agora. Quando vão parar, o jogo não diz.",
        ),
        (
            Subject::Corner(Some(4)),
            More {
                has_reference: true,
                corner: Some(CornerRef {
                    official: true,
                    number: 4,
                    brake_before_m: Some(84.6),
                    gear: Some(3),
                    speed_kmh: 121.4,
                }),
                ..More::default()
            },
            "Curva 4: na tua volta de referência travas 85 m antes do ponto mais lento e passas nele em 3.ª, a 121 km/h.",
        ),
        (
            Subject::Corner(Some(4)),
            More {
                has_reference: true,
                ..More::default()
            },
            "Curva 4: não está na tua volta de referência.",
        ),
    ];
    for (s, more, quer) in casos {
        let (say, screen) = ouve_e_ve(s, more);
        assert_eq!(screen, quer, "{s:?}");
        // Um conselho começava por uma ordem: "passa", "mete", "para".
        for ordem in ["Passa ", "Mete ", "Põe ", "Muda ", "Para "] {
            assert!(!screen.contains(ordem) && !say.contains(ordem), "{screen}");
        }
    }
}

/// O ponto da situação só junta o que se sabe, e o que está mal.
#[test]
fn the_report_has_only_what_is_known() {
    let mut f = Facts {
        lap: 9,
        position: 5,
        laps_to_go: Some(11),
        ahead_ms: Some(1_230),
        ..Facts::default()
    };
    let l = Lingua::PtPt;
    let antes = responde(Subject::Report, &f, l);
    assert_eq!(antes.say, VER_PAINEL);
    for falta in [
        "Combustível",
        "Dano",
        "danos",
        "Chuva",
        "chuva",
        "Penaliza",
        "penaliza",
    ] {
        assert!(!antes.screen.contains(falta), "{antes:?}");
    }
    f.more = previsao(Forecast {
        until_min: 60,
        rain: Some((10, 60)),
        ..Forecast::default()
    });
    f.more.damage = Some(Damage {
        front_wing: [30, 0],
        ..Damage::default()
    });
    f.more.penalties = Some(Penalties {
        seconds: 5,
        ..Penalties::default()
    });
    let depois = responde(Subject::Report, &f, l).screen;
    assert!(depois.starts_with(&antes.screen));
    for diz in [
        "30 % (esquerda)",
        "Penalização de tempo: 5 s.",
        "daqui a 10 min",
    ] {
        assert!(depois.contains(diz), "{depois}");
    }
}
