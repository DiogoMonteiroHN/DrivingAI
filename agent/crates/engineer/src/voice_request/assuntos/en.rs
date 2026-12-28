//! As palavras de [`super`] em inglês (as do Reino Unido; "tires" já chega aqui como "tyres").

use super::Subject::*;
use super::{Assuntos, Lista, Question, regra, sobre};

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
        .sem(&["how can", "how do", "mode", "last"])
        .antes(),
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
        .antes(),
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
        .antes(),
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
        .antes(),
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
                    "is he on",
                    "are they on",
                    "is the car",
                    "is the guy",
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
        sobre(
            StopNow,
            &[
                SAFETY,
                &[
                    "stop",
                    "stopping",
                    "pit",
                    "pitting",
                    "box",
                    "boxing",
                    "come in",
                    "worth",
                    "advantage",
                ],
            ],
        )
        .sem(&["when", "ahead", "behind", "will the"])
        .antes(),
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
        ),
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
        sobre(
            TrackLimits,
            &[
                &[
                    "warning",
                    "warnings",
                    "strike",
                    "strikes",
                    "track limits",
                    "limits",
                ],
                &[
                    "how", "hows", "many", "any", "do i", "have i", "am i", "what", "whats",
                ],
            ],
        )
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
        sobre(
            Penalties,
            &[&["penalty", "penalties", "penalised", "penalized"]],
        )
        .sem(&["if i cut", "if i go", "why"])
        .do_carro(),
        // --- O tempo e a pista.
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
        ]),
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
        .do_carro(),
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
        .do_carro(),
        sobre(
            WingSetup,
            &[
                &["setup", "set up"],
                &["what", "whats", "which", "how", "change", "should"],
            ],
        )
        .sem(&["turn", "corner"])
        .do_carro(),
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
        .do_carro(),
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
    de: &["of"],
    faz: &[
        "is", "has", "does", "did", "will", "hows", "whats", "wheres",
    ],
    meu: &[
        "i",
        "the",
        "a",
        "an",
        "my",
        "our",
        "mine",
        "these",
        "those",
        "this",
        "that",
        "it",
        "there",
        "they",
        "we",
        "you",
        "me",
        "anything",
        "something",
        "everything",
        "all",
        "car",
        "engine",
        "gearbox",
        "wing",
        "nose",
        "floor",
        "diffuser",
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
    ],
    faz_antes: true,
};
