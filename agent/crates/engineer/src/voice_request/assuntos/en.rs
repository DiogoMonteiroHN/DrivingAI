//! As palavras de [`super`] em inglês (as do Reino Unido; "tires" já chega aqui como "tyres").

use super::Subject::*;
use super::{Assuntos, Lista, Question, nada, regra, sobre};

const WHAT: Lista = &["what", "whats", "which"];
const TYRES: Lista = &["tyre", "tyres", "compound", "compounds", "rubber"];
const SAFETY: Lista = &["safety", "sc", "vsc", "pace car"];
const PITS: Lista = &[
    "stop",
    "stops",
    "stopping",
    "pit",
    "pits",
    "pitting",
    "box",
    "boxing",
    "in the stops",
];
/// O que se faz nas boxes, dito de quem quer que seja…
const STOP: Lista = &[
    "stop",
    "stopped",
    "stopping",
    "pit",
    "pitted",
    "pitting",
    "box",
    "boxed",
    "boxing",
    "come in",
    "coming in",
    "go in",
    "going in",
    "in the pits",
];
/// … e é ele que o faz, ou pergunta se vale a pena.
const DO_I: Lista = &[
    "do i",
    "do we",
    "should i",
    "should we",
    "shall i",
    "shall we",
    "can i",
    "can we",
    "could i",
    "could we",
    "must i",
    "must we",
    "am i",
    "are we",
    "i should",
    "we should",
    "want me to",
    "want us to",
    "i stop",
    "we stop",
    "i box",
    "we box",
    "i pit",
    "we pit",
    "worth",
    "advantage",
    "good time",
    "right time",
    "good idea",
    "good moment",
    "make sense",
    "time to",
];
/// O Safety Car é que entra ou sai, e quando o faz o jogo não diz.
const SAFETY_LEAVES: Lista = &[
    "does the safety car",
    "will the safety car",
    "does the sc",
    "will the sc",
    "is the safety car in the pits",
    "safety car come",
    "safety car comes",
    "safety car coming",
    "safety car go",
    "safety car goes",
    "safety car going",
    "safety car in this lap",
    "safety car in next lap",
    "safety car pits",
    "safety car pitting",
    "safety car boxing",
    "safety car stopping",
    "safety car end",
    "safety car ends",
    "safety car ending",
    "safety car finish",
    "safety car leave",
    "safety car leaves",
    "safety car leaving",
    "safety car stay",
    "safety car staying",
    "safety car last",
    "sc come",
    "sc coming",
    "sc end",
    "sc ending",
    "vsc end",
    "vsc ends",
    "vsc ending",
];
/// "**If there's** a safety car…": ainda não há, e a resposta não é a de agora.
const IF_SAFETY: Lista = &[
    "if there is a safety",
    "if theres a safety",
    "if there was a safety",
    "if we get a safety",
    "if a safety",
    "if the safety",
    "if it goes safety",
];
const PENALTY: Lista = &[
    "penalty",
    "penalties",
    "penalised",
    "penalized",
    "penalise",
    "penalize",
];
const IF_IT_RAINS: Lista = &[
    "if it rains",
    "if it starts raining",
    "if it starts to rain",
    "if the rain comes",
    "if rain comes",
];
/// O que se faz aos avisos do próprio engenheiro.
const MUTE: Lista = &[
    "turn", "switch", "mute", "stop", "disable", "silence", "fewer", "less", "quieter", "louder",
    "get rid", "change", "give me", "you give", "why",
];
/// Do que é de cada carro.
const TYRES_AND_ENERGY: Lista = &[
    "tyre", "tyres", "compound", "rubber", "fuel", "battery", "energy",
];
const OF_THE_CAR: Lista = &[
    "tyre",
    "tyres",
    "compound",
    "rubber",
    "softs",
    "mediums",
    "hards",
    "inters",
    "wets",
    "fuel",
    "battery",
    "energy",
    "damage",
    "damaged",
    "wing",
    "nose",
    "floor",
    "engine",
    "gearbox",
    "brake",
    "brakes",
    "setup",
    "diff",
    "differential",
    "bias",
    "overtake",
    "drs",
    "pace",
    "sector",
    "sectors",
    "warnings",
    "penalty",
    "penalties",
    "penalised",
    "penalized",
];
/// "The car ahead", "the guy behind".
const VIZINHO: Lista = &["ahead", "in front", "behind", "guy"];
const DOS_OUTROS: Lista = &[
    "ahead", "in front", "behind", "guy", "he", "hes", "they", "others", "other", "anyone",
    "anybody", "who", "whos", "teammate", "rival", "leader",
];

pub(super) const EN: Assuntos = Assuntos {
    regras: &[
        // --- O que as perguntas de sempre percebiam mal.
        regra(Question::BestLap, &[&["my fastest lap", "my quickest lap"]])
            .antes()
            .do_carro(),
        sobre(
            FastestLap,
            &[&[
                "fastest lap",
                "quickest lap",
                "best lap of the race",
                "best lap of anyone",
                "best lap overall",
            ]],
        )
        .sem(&[
            "how can",
            "how do",
            "mode",
            "last",
            "my best",
            "my fastest",
            "my quickest",
            "our best",
            "ive done",
            "i did",
            "i have done",
        ])
        .antes()
        .de_todos(&["his", "her", "their"]),
        sobre(NotYet, &[&["undercut", "overcut", "undercutting"]]).antes(),
        sobre(
            NotYet,
            &[
                &["pass", "jump", "beat", "overtake", "clear", "get past"],
                VIZINHO,
                PITS,
            ],
        )
        .antes(),
        sobre(
            NotYet,
            &[
                &["how much", "how many", "how long"],
                &["lose", "losing", "lost", "cost", "costs", "take", "takes"],
                PITS,
            ],
        )
        .sem(&["until", "till", "before", "places", "positions"])
        .antes(),
        sobre(
            NotYet,
            &[&[
                "who is leading",
                "whos leading",
                "who is in the lead",
                "whos in the lead",
                "who is first",
                "whos first",
                "who is p1",
                "whos p1",
            ]],
        )
        .antes(),
        // "If we stop now, what position do we come out in?"
        sobre(
            Rejoin,
            &[
                &[
                    "come out",
                    "coming out",
                    "comes out",
                    "rejoin",
                    "end up",
                    "get out",
                    "drop to",
                    "fall to",
                    "be back out",
                    "slot in",
                ],
                &[
                    "where",
                    "wheres",
                    "what position",
                    "which position",
                    "what place",
                    "traffic",
                    "who",
                    "if i",
                    "if we",
                ],
            ],
        )
        .sem(&["turn", "corner", "tyres"])
        .antes()
        .do_carro()
        .dele(&[
            "do i", "do we", "will i", "will we", "would i", "would we", "am i", "are we", "if i",
            "if we", "i end", "we end", "i come", "we come", "i rejoin",
        ]),
        sobre(Rejoin, &[&["how many places", "how many positions"], PITS]).antes(),
        // "Are we going onto the mediums or the hards?"
        sobre(
            TyresNext,
            &[
                &["or"],
                &["hard", "hards", "wets", "inters", "intermediates"],
                &["medium", "mediums", "soft", "softs", "slicks", "wets"],
            ],
        )
        .sem(&["last", "lasting", "am i on", "have i"])
        .antes()
        .do_carro(),
        sobre(
            TyresNext,
            &[&[
                "medium or soft",
                "mediums or softs",
                "soft or medium",
                "softs or mediums",
                "mediums or the softs",
                "softs or the mediums",
            ]],
        )
        .antes()
        .do_carro(),
        sobre(
            TyresNext,
            &[
                WHAT,
                TYRES,
                &[
                    "going to",
                    "going onto",
                    "going on to",
                    "going for",
                    "go to",
                    "go onto",
                    "go for",
                    "fitting",
                    "fit",
                    "putting on",
                    "put on",
                    "switch to",
                    "switching to",
                    "next",
                    "should i use",
                    "should we use",
                    "do i want",
                    "do we want",
                    "should i take",
                    "should we take",
                    "at the stop",
                ],
            ],
        )
        .sem(&[
            "wear",
            "last",
            "pressure",
            "pressures",
            "temperature",
            "temps",
        ])
        .antes()
        .do_carro(),
        sobre(
            TyresNow,
            &[
                WHAT,
                TYRES,
                &[
                    "am i on",
                    "are we on",
                    "do i have",
                    "do we have",
                    "have i got",
                    "have we got",
                    "am i running",
                    "are we running",
                    "are these",
                ],
            ],
        )
        .sem(&[
            "wear",
            "worn",
            "pressure",
            "pressures",
            "temperature",
            "temps",
        ])
        .antes()
        .do_carro(),
        // "How many laps have these tyres **still** got?": as que faltam, e não as que já fizeram.
        regra(
            Question::TyresLast,
            &[
                &["how many laps", "how many more laps"],
                &["tyre", "tyres"],
                &[
                    "left",
                    "still",
                    "more",
                    "remaining",
                    "until the end",
                    "to the end",
                ],
            ],
        )
        .sem(&[
            "have i done",
            "stop",
            "stopping",
            "pit",
            "pitting",
            "box",
            "boxing",
            "change",
            "changing",
            "window",
        ])
        .antes()
        .do_carro()
        .dele(&["these tyres", "my tyres"]),
        sobre(
            TyresNow,
            &[
                &["how old", "how many laps"],
                &["tyre", "tyres"],
                &["old", "are on", "done", "on these", "on them", "on the"],
            ],
        )
        .sem(&["last", "left", "to go", "remaining", "more", "can"])
        .antes()
        .do_carro(),
        sobre(Sectors, &[&["sector", "sectors", "splits"]])
            .sem(&["flag", "yellow", "crash", "accident", "stopped"])
            .antes()
            .do_carro(),
        sobre(
            WingSetup,
            &[
                &["wing"],
                &["at the stop", "change", "changing", "adjust", "adjusting"],
            ],
        )
        .sem(&["ahead", "behind"])
        .antes(),
        // --- A paragem.
        sobre(NotYet, &[IF_SAFETY]).antes(),
        sobre(StopNow, &[SAFETY, STOP, DO_I])
            .sem(&["when", "whens"])
            .antes()
            .do_carro(),
        sobre(
            StopNow,
            &[
                &[
                    "worth",
                    "good time",
                    "good idea",
                    "good moment",
                    "make sense",
                    "right time",
                ],
                &["stop", "stopping", "pit", "pitting", "box", "boxing"],
            ],
        )
        .do_carro(),
        sobre(NotYet, &[SAFETY_LEAVES]),
        sobre(
            NotYet,
            &[
                SAFETY,
                &[
                    "how many laps",
                    "how many more laps",
                    "how long",
                    "how much longer",
                ],
            ],
        ),
        sobre(OthersStop, &[SAFETY, STOP]),
        sobre(
            SafetyCar,
            &[
                SAFETY,
                &[
                    "is there",
                    "is the",
                    "is it",
                    "do we have",
                    "still",
                    "are we under",
                ],
            ],
        )
        .sem(&["when", "damage"]),
        // --- Regras.
        // (Os avisos do engenheiro são outros: "how do I turn off the warnings?".)
        sobre(
            TrackLimits,
            &[
                &["warning", "warnings", "strike", "strikes"],
                &[
                    "how many",
                    "any",
                    "do i have",
                    "do we have",
                    "have i",
                    "have we",
                    "ive",
                    "my",
                    "am i on",
                    "am i at",
                    "limits",
                ],
            ],
        )
        .sem(MUTE)
        .do_carro(),
        sobre(
            TrackLimits,
            &[
                &["track limits", "limits"],
                &[
                    "how", "hows", "many", "any", "do i", "have i", "am i", "what", "whats",
                ],
            ],
        )
        .sem(MUTE)
        .do_carro(),
        sobre(
            TrackLimits,
            &[
                &["how many times"],
                &[
                    "gone off",
                    "gone wide",
                    "off track",
                    "been off",
                    "cut the",
                    "cut a",
                ],
            ],
        ),
        sobre(
            NotYet,
            &[&["investigated", "investigation", "investigating"]],
        ),
        // "Is that a penalty?": quem o decide é a direção de prova, e "no penalties" não o responde.
        sobre(
            NotYet,
            &[
                PENALTY,
                &[
                    "is that a",
                    "is this a",
                    "was that a",
                    "was this a",
                    "thats a",
                    "ill get",
                    "ill be",
                    "will i",
                    "will we",
                    "will that",
                    "will this",
                    "will they",
                    "would that",
                    "would i",
                    "could that",
                    "could i",
                    "going to get",
                    "gonna get",
                    "going to be",
                    "gonna be",
                    "going to give",
                    "be a penalty",
                    "if i cut",
                    "if i go",
                ],
            ],
        )
        .sem(&["why", "how many", "how much"])
        .do_carro(),
        sobre(Penalties, &[PENALTY])
            .sem(&["why"])
            .do_carro()
            .dele(&[
                "give me",
                "gave me",
                "given me",
                "penalised me",
                "penalise me",
                "did i",
                "have i",
                "do i have",
                "was i",
                "am i",
                "did we",
                "have we",
                "i got",
                "ive got",
            ]),
        // --- O tempo e a pista.
        // "Do I box if it rains?" não pergunta se vai chover.
        nada(&[
            IF_IT_RAINS,
            &["i", "ill", "we", "well", "stop", "pit", "box", "stay out"],
        ]),
        sobre(
            Rain,
            &[&[
                "rain", "raining", "rains", "rainy", "shower", "showers", "drizzle",
            ]],
        )
        .sem(&["tyre", "tyres", "setup"]),
        sobre(Rain, &[&["weather", "forecast", "the sky"]]).sem(&["lap", "fuel"]),
        sobre(
            TrackTemp,
            &[
                &[
                    "temperature",
                    "temp",
                    "temps",
                    "degrees",
                    "hot",
                    "cold",
                    "warm",
                ],
                &["track", "asphalt", "tarmac"],
            ],
        )
        .sem(&["tyre", "tyres", "brake", "brakes", "limits"]),
        sobre(
            Track,
            &[
                &["track", "circuit"],
                &[
                    "how is the",
                    "hows the",
                    "drying",
                    "dry",
                    "wet",
                    "damp",
                    "slippery",
                    "conditions",
                    "state",
                    "grip",
                ],
            ],
        )
        .sem(&["tyre", "tyres", "limits", "flag", "clear", "off"]),
        sobre(
            Track,
            &[&[
                "is it dry",
                "is it drying",
                "is it wet",
                "dry enough",
                "is it still wet",
            ]],
        )
        .sem(&["tyre", "tyres"]),
        // --- Uma curva.
        sobre(
            Corner(None),
            &[
                &["turn", "corner"],
                &[
                    "brake",
                    "braking",
                    "gear",
                    "in second",
                    "in third",
                    "in fourth",
                    "in fifth",
                    "in sixth",
                    "in seventh",
                    "in first",
                ],
            ],
        )
        .sem(&[
            "losing", "lose", "lost", "gain", "time", "mode", "sector", "flag", "ahead", "behind",
            "bias", "balance",
        ])
        .do_carro()
        .dele(&["i", "we"]),
        sobre(
            Corner(None),
            &[&[
                "where should i brake",
                "where do i brake",
                "where am i braking",
                "where to brake",
                "when should i brake",
                "when do i brake",
                "what gear should i",
                "what gear do i",
                "which gear should i",
                "which gear do i",
            ]],
        )
        .sem(&["time"]),
        // --- O carro.
        sobre(
            BrakeBias,
            &[&[
                "brake bias",
                "bias",
                "brake balance",
                "brake split",
                "brake distribution",
            ]],
        )
        .do_carro(),
        sobre(
            BrakeBias,
            &[
                &["brakes", "brake", "braking"],
                &[
                    "rearward",
                    "rearwards",
                    "forward",
                    "forwards",
                    "to the rear",
                    "to the front",
                ],
                &["move", "moving", "shift", "go", "put", "bring", "wind"],
            ],
        )
        .sem(&["turn", "corner"]),
        sobre(Differential, &[&["diff", "differential"]]).do_carro(),
        sobre(
            Brakes,
            &[
                &["brake", "brakes"],
                &[
                    "like",
                    "how",
                    "hows",
                    "temperature",
                    "temperatures",
                    "temp",
                    "temps",
                    "hot",
                    "cold",
                    "warm",
                    "wear",
                    "worn",
                    "okay",
                    "ok",
                    "alright",
                    "fine",
                    "good",
                    "last",
                    "overheating",
                    "cooking",
                    "burning",
                    "damaged",
                    "condition",
                    "state",
                    "problem",
                    "wrong",
                ],
            ],
        )
        .sem(&["time", "stop"])
        .do_carro(),
        sobre(
            Engine,
            &[
                &["engine", "gearbox", "power unit"],
                &[
                    "how",
                    "hows",
                    "okay",
                    "ok",
                    "alright",
                    "fine",
                    "good",
                    "temperature",
                    "temps",
                    "hot",
                    "wear",
                    "worn",
                    "problem",
                    "wrong",
                    "damage",
                    "damaged",
                    "last",
                    "condition",
                    "state",
                ],
            ],
        )
        .sem(&["mode", "map", "mapping", "braking"])
        .do_carro(),
        sobre(
            Damage,
            &[&[
                "damage",
                "damaged",
                "broken",
                "broke",
                "break the wing",
                "break my wing",
                "break anything",
                "break something",
            ]],
        )
        .sem(&["turn", "corner"])
        .do_carro()
        .dele(&["do i have", "have i", "did i", "ive got"]),
        sobre(
            Damage,
            &[
                &["wing", "nose", "floor", "diffuser", "car"],
                &[
                    "how is",
                    "hows",
                    "how does",
                    "okay",
                    "ok",
                    "alright",
                    "fine",
                    "intact",
                    "in one piece",
                    "condition",
                    "wrong with",
                    "problem",
                ],
            ],
        )
        .sem(&["lost", "losing", "turn", "corner", "handling"])
        .do_carro(),
        sobre(
            WingSetup,
            &[
                &["wing"],
                &[
                    "more", "less", "change", "changing", "adjust", "how much", "what", "whats",
                    "which", "add", "take", "need", "want", "put",
                ],
            ],
        )
        .sem(&["lost", "losing", "lose", "active", "open", "turn", "corner"])
        .do_carro()
        .dele(&["i", "we", "my", "our"]),
        sobre(
            WingSetup,
            &[
                &["setup", "set up"],
                &["what", "whats", "which", "how", "change", "should"],
            ],
        )
        .sem(&["turn", "corner"])
        .do_carro()
        .dele(&["i", "we", "my", "our"]),
        sobre(
            Overtake,
            &[
                &["overtake", "drs"],
                &[
                    "have",
                    "got",
                    "use",
                    "available",
                    "is",
                    "do",
                    "can",
                    "any",
                    "when",
                    "whens",
                ],
            ],
        )
        .sem(&[
            "turn",
            "corner",
            "can i overtake",
            "how can i",
            "should i overtake",
        ])
        .do_carro()
        .dele(&[
            "do i have",
            "have i got",
            "can i use",
            "do we have",
            "have we got",
        ]),
        sobre(
            EnergyMode,
            &[
                &[
                    "mode am i in",
                    "mode are we in",
                    "energy mode",
                    "ers mode",
                    "battery mode",
                    "engine mode",
                    "deployment mode",
                    "engine map",
                ],
                &["what", "whats", "which", "am i", "are we"],
            ],
        )
        .do_carro(),
        // --- O ritmo e os outros.
        sobre(
            Pace,
            &[
                &["am i", "are we"],
                &[
                    "quicker",
                    "faster",
                    "slower",
                    "quick",
                    "fast",
                    "slow",
                    "quick enough",
                    "fast enough",
                    "on the pace",
                    "on pace",
                ],
            ],
        )
        .sem(&["turn", "corner", "corners"]),
        sobre(Pace, &[&["pace"]]).sem(&["pace car"]).do_carro(),
        regra(
            Question::GapAhead,
            &[&[
                "whos ahead of me",
                "who is ahead of me",
                "whos in front of me",
                "who is in front of me",
                "who am i behind",
                "who am i chasing",
                "whos ahead",
                "who is ahead",
                "whos in front",
                "who is in front",
            ]],
        ),
        regra(
            Question::GapAhead,
            &[
                &["am i", "are we"],
                &[
                    "catching",
                    "gaining on",
                    "closing on",
                    "closing in",
                    "losing",
                ],
                &["ahead", "in front"],
            ],
        )
        .sem(PITS),
        regra(
            Question::GapBehind,
            &[&["behind"], &["catching", "gaining", "closing"]],
        )
        .sem(PITS),
        regra(
            Question::Race,
            &[&[
                "long to go",
                "far to go",
                "much longer",
                "is it nearly over",
                "are we nearly done",
            ]],
        )
        .sem(&["stop", "pit", "box", "window", "rain"]),
        regra(
            Question::Tyres,
            &[
                &["tyre", "tyres"],
                &[
                    "temperature",
                    "temperatures",
                    "temp",
                    "temps",
                    "up to temperature",
                    "warm",
                ],
                &["are", "how", "hows", "what", "do", "have", "is"],
            ],
        )
        .do_carro(),
        sobre(
            OthersStop,
            &[
                DOS_OUTROS,
                &[
                    "stopped",
                    "pitted",
                    "boxed",
                    "stopping",
                    "pitting",
                    "boxing",
                    "going to stop",
                    "going to pit",
                    "going to box",
                    "to stop",
                    "to pit",
                    "to box",
                    "stops",
                    "stop yet",
                    "pit yet",
                    "been in",
                    "in the pits",
                ],
            ],
        )
        .sem(&["safety", "sc", "crash", "accident", "stop talking"]),
        sobre(
            OthersStop,
            &[
                &["when is", "whens", "when does", "when will"],
                &[
                    "stopping",
                    "pitting",
                    "boxing",
                    "going to stop",
                    "going to pit",
                ],
            ],
        )
        .sem(&["safety", "sc", "rain", "raining", "it", "i", "we"]),
        // "Has Hamilton stopped yet?"
        sobre(
            OthersStop,
            &[
                &["has", "have", "did"],
                &["stopped", "pitted", "boxed", "stop yet", "pit yet"],
            ],
        )
        .sem(&["safety", "sc", "rain", "raining", "it", "i", "we"]),
        // --- Pedidos, mesmo sem perguntar.
        sobre(
            Report,
            &[&[
                "give me an update",
                "give me a summary",
                "give me an overview",
                "race update",
                "status update",
                "whats the situation",
                "what is the situation",
                "whats the picture",
                "what is the picture",
                "sum up the race",
                "summary of the race",
            ]],
        )
        .sem(&["lap", "tyres", "fuel", "battery"])
        .livre(),
        // --- De outro carro: percebe-se, e não se sabe. (Do dele responderam as de cima.)
        nada(&[TYRES_AND_ENERGY])
            .sem(STOP)
            .antes()
            .do_carro()
            .dele(&[
                "do i", "do we", "have i", "have we", "am i", "are we", "can i", "should i", "my",
                "our",
            ]),
        nada(&[OF_THE_CAR]).do_carro().dele(&[
            "do i", "have i", "have we", "am i", "are we", "can i", "should i", "my", "our",
        ]),
    ],
    inteiras: &[
        (
            Question::Other(Report),
            &[
                "how are we looking",
                "how is it looking",
                "hows it looking",
                "how are things",
                "how are things looking",
                "how is it going",
                "hows it going",
                "how are we getting on",
                "where are we at",
                "any update",
                "whats going on",
                "what is going on",
                "whats going on out there",
                "whats happening",
                "whats happening out there",
                "talk to me how are we doing",
                "update please",
            ],
        ),
        (
            Question::Other(Radio),
            &[
                "can you hear me",
                "do you hear me",
                "are you hearing me",
                "are you there",
                "do you copy",
                "do you read me",
                "can you read me",
                "are you reading me",
                "you there",
                "radio check",
                "radio test",
                "testing the radio",
            ],
        ),
    ],
    curtas: &[
        (Question::Other(Brakes), &["brakes", "the brakes"]),
        (Question::Other(Engine), &["engine", "the engine"]),
        (
            Question::Other(Report),
            &[
                "are we good",
                "all good",
                "everything good",
                "everything alright",
            ],
        ),
        (
            Question::Tyres,
            &["what are my tyres like", "what are the tyres like"],
        ),
    ],
    paro_com_ele: &[
        "safety car box",
        "safety car pit",
        "safety cars out box",
        "safety cars out pit",
        "box under the safety car",
        "box under safety car",
        "pit under the safety car",
        "pit under safety car",
        "stop under the safety car",
        "stop under safety car",
        "box under the vsc",
        "pit under the vsc",
        "box under vsc",
        "pit under vsc",
        "vsc box",
        "vsc pit",
        "virtual safety car box",
    ],
    enche: &[
        "ok", "okay", "right", "so", "and", "engineer", "please", "mate", "hey", "now", "then",
        "but", "well", "um", "just", "tell", "guys",
    ],
    negam: &[
        "no", "not", "dont", "never", "cant", "cannot", "wont", "isnt", "arent", "wasnt", "doesnt",
        "didnt", "havent", "hasnt", "couldnt", "wouldnt", "shouldnt", "aint", "without",
    ],
    nao_negam: &["or not"],
    conversa: &[
        "what a",
        "who cares",
        "how annoying",
        "what pace",
        "shut up",
        "be quiet",
        "stop talking",
    ],
    comeca: &[
        "how", "hows", "what", "whats", "when", "whens", "where", "wheres", "which", "who", "whos",
        "whose", "is", "are", "am", "do", "does", "did", "have", "has", "can", "could", "should",
        "will", "would", "any",
    ],
    preposicoes: &["in", "at", "on", "for", "me"],
    curva: &["turn", "corner"],
    ordinais: &[
        "first", "second", "third", "fourth", "fifth", "sixth", "seventh", "eighth", "ninth",
        "tenth",
    ],
    de_outro: &[
        "who",
        "whos",
        "whose",
        "anyone",
        "anybody",
        "someone",
        "somebody",
        "nobody",
        "everyone",
        "everybody",
        "in front of me",
        "ahead of me",
        "behind me",
    ],
    eu: &["i", "ive", "im", "mine", "we", "weve"],
    meus: &["my", "our"],
    de: &["of"],
    artigos: &["the"],
    faz: &[
        "is", "are", "was", "were", "has", "have", "had", "does", "do", "did", "will", "got",
        "gave", "give", "hows", "whats", "wheres",
    ],
    meu: &[
        "a",
        "an",
        "these",
        "those",
        "this",
        "that",
        "it",
        "its",
        "there",
        "you",
        "anything",
        "something",
        "everything",
        "all",
        "some",
        "car",
        "engine",
        "gearbox",
        "wing",
        "nose",
        "floor",
        "diffuser",
        "suspension",
        "steering",
        "exhaust",
        "radiator",
        "chassis",
        "sidepod",
        "wheel",
        "wheels",
        "front",
        "rear",
        "left",
        "right",
        "tyre",
        "tyres",
        "brake",
        "brakes",
        "track",
        "race",
        "session",
        "lap",
        "laps",
        "turn",
        "corner",
        "sector",
        "sectors",
        "game",
        "time",
        "times",
        "pace",
        "energy",
        "battery",
        "ers",
        "overtake",
        "drs",
        "diff",
        "differential",
        "bias",
        "balance",
        "setup",
        "stop",
        "pits",
        "limits",
        "penalty",
        "penalties",
        "warnings",
        "damage",
        "moment",
        "temperature",
        "temps",
        "wear",
        "rain",
        "weather",
        "still",
        "available",
        "good",
        "power",
        "fastest",
        "way",
        "safety",
        "sc",
        "vsc",
        "virtual",
        "contact",
        "crash",
        "hit",
        "end",
        "start",
        "team",
        "engineer",
        "stewards",
        "bad",
        "same",
        "more",
        "less",
        "level",
        "value",
        "number",
        "control",
        "halo",
        "turbo",
        "best",
        "worst",
        "last",
        "next",
        "new",
        "other",
        "current",
        "me",
        "really",
        "actually",
        "already",
    ],
    faz_antes: true,
};
