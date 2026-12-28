//! As palavras de [`super`] em espanhol.

use super::Subject::*;
use super::{Assuntos, Lista, Question, nada, regra, sobre};

/// "¿**Qué neumáticos** pongo?" ("¿tengo **que** cuidar los **neumáticos**?" é outra coisa.)
const QUE_GOMAS: Lista = &[
    "que neumatico",
    "que neumaticos",
    "cual neumatico",
    "cuales neumaticos",
    "cuales son los neumaticos",
    "que goma",
    "que gomas",
    "que compuesto",
    "que compuestos",
    "cual es el compuesto",
    "que tipo de neumatico",
    "que tipo de neumaticos",
    "que juego de neumaticos",
    "que ruedas",
];
const GOMAS: Lista = &[
    "neumatico",
    "neumaticos",
    "goma",
    "gomas",
    "compuesto",
    "compuestos",
    "ruedas",
];
const FRENOS: Lista = &["freno", "frenos"];
const SAFETY: Lista = &["safety", "sc", "vsc", "coche de seguridad"];
/// É ele que para, ou pergunta se vale a pena. ("Paró" e "entró" chegam aqui como "ha parado" e "ha entrado".)
const PARO: Lista = &[
    "paro",
    "paramos",
    "entro",
    "entramos",
    "debo parar",
    "debo entrar",
    "debo ir",
    "deberia parar",
    "debemos parar",
    "puedo parar",
    "puedo entrar",
    "podemos parar",
    "voy a parar",
    "voy a entrar",
    "voy a boxes",
    "vamos a parar",
    "vamos a entrar",
    "vamos a boxes",
    "tengo que parar",
    "hay que parar",
    "toca parar",
    "compensa",
    "aprovecho",
    "aprovechamos",
    "aprovechar",
    "merece la pena",
    "vale la pena",
    "es buen momento",
    "es un buen momento",
    "es buena idea",
    "tiene sentido",
    "conviene",
];
/// O Safety Car é que entra ou sai, e quando o faz o jogo não diz.
const SAI_O_SAFETY: Lista = &[
    "safety car entra",
    "safety car va",
    "safety car sale",
    "safety car se va",
    "safety car se retira",
    "safety car ya se va",
    "safety car ya se retira",
    "safety car ya va",
    "safety car acaba",
    "safety car termina",
    "safety car entrar",
    "safety car salir",
    "entra el safety",
    "entrar el safety",
    "sale el safety",
    "salir el safety",
    "se va el safety",
    "va el safety",
    "irse el safety",
    "acaba el safety",
    "termina el safety",
    "retira el safety",
    "sc entra",
    "sc va",
    "sc se va",
    "entra el sc",
    "se va el sc",
    "acaba el sc",
    "acaba el vsc",
    "vsc acaba",
    "car virtual acaba",
    "acaba el virtual",
];
/// "**Si hay** Safety Car…": ainda não há, e a resposta não é a de agora.
const SE_HOUVER: Lista = &[
    "si sale safety",
    "si sale el safety",
    "si sale un safety",
    "si entra el safety",
    "si entra un safety",
    "si el safety",
    "si hubiera safety",
    "si viene el safety",
];
/// Outro carro parou, para ou vai parar.
const ELE_PARA: Lista = &[
    "ha parado",
    "han parado",
    "va a parar",
    "van a parar",
    "quien para",
    "alguien para",
    "ha aprovechado",
    "han aprovechado",
    "va a boxes",
    "van a boxes",
    "ha ido a boxes",
    "han ido a boxes",
    "va a entrar",
    "van a entrar",
    "ha entrado",
    "han entrado",
    "en boxes",
    "en el box",
    "ha cambiado",
    "han cambiado",
];
const SANCION: Lista = &[
    "sancion",
    "sanciones",
    "sancionado",
    "sancionada",
    "sancionar",
    "sancionan",
    "penalizacion",
    "penalizaciones",
    "penalizado",
    "penalizar",
    "penalty",
    "penaltis",
];
const SI_LLUEVE: Lista = &[
    "si llueve",
    "si empieza a llover",
    "si llega la lluvia",
    "si viene lluvia",
    "si cae agua",
];
/// O que se faz aos avisos do próprio engenheiro.
const CALAR_AVISOS: Lista = &[
    "quito",
    "quitar",
    "apago",
    "apagar",
    "desactiv*",
    "silenci*",
    "callo",
    "callar",
    "activo",
    "activar",
    "pongo",
    "cambio",
    "cambiar",
    "baj*",
    "sub*",
    "configur*",
    "tuyos",
    "me das",
    "por que",
    "porque",
];
/// Quem mexe no carro é ele.
const MEXO: Lista = &[
    "uso", "meto", "pongo", "cambio", "toco", "quito", "necesito", "debo", "tengo", "subo", "bajo",
    "llevo",
];
/// Do que é de cada carro.
const PNEUS_E_ENERGIA: Lista = &[
    "neumatico",
    "neumaticos",
    "goma",
    "gomas",
    "compuesto",
    "compuestos",
    "ruedas",
    "combustible",
    "gasolina",
    "bateria",
    "energia",
];
const DO_CARRO: Lista = &[
    "neumatico",
    "neumaticos",
    "goma",
    "gomas",
    "compuesto",
    "compuestos",
    "ruedas",
    "blando",
    "blandos",
    "medio",
    "medios",
    "duro",
    "duros",
    "combustible",
    "gasolina",
    "bateria",
    "energia",
    "dano",
    "danos",
    "aleron",
    "morro",
    "motor",
    "caja",
    "freno",
    "frenos",
    "setup",
    "reglajes",
    "diferencial",
    "reparto",
    "overtake",
    "drs",
    "ritmo",
    "sector",
    "sectores",
    "avisos",
    "sancion",
    "sanciones",
    "penalizacion",
];
const BOXES: Lista = &["parada", "boxes", "box", "pit", "parar", "parando"];
const VIZINHO: Lista = &["de delante", "de adelante", "de detras", "de atras"];
const DOS_OUTROS: Lista = &[
    "de delante",
    "de adelante",
    "de detras",
    "de atras",
    "ellos",
    "otro",
    "otros",
    "alguien",
    "quien",
    "companero",
    "rival",
    "lider",
];

pub(super) const ES: Assuntos = Assuntos {
    regras: &[
        // --- O que as perguntas de sempre percebiam mal.
        regra(
            Question::BestLap,
            &[&[
                "mi vuelta mas rapida",
                "mi vuelta rapida",
                "mi mejor vuelta de todas",
                "mi tiempo mas rapido",
            ]],
        )
        .antes()
        .do_carro(),
        sobre(
            FastestLap,
            &[&[
                "vuelta mas rapida",
                "vuelta rapida",
                "mejor vuelta de la carrera",
                "mejor vuelta de todos",
                "mejor tiempo de la carrera",
            ]],
        )
        .sem(&[
            "como",
            "hago",
            "hacer",
            "consigo",
            "necesito",
            "modo",
            "ultima",
            "mi mejor",
            "mi vuelta",
            "mi tiempo",
            "que he hecho",
            "que hice",
        ])
        .antes()
        .de_todos(&[
            "suya",
            "del de delante",
            "del de detras",
            "del de atras",
            "del lider",
        ]),
        sobre(NotYet, &[&["undercut", "overcut"]]).antes(),
        sobre(
            NotYet,
            &[
                &[
                    "pasar",
                    "paso",
                    "adelantar",
                    "adelanto",
                    "ganar",
                    "gano",
                    "escapar",
                    "superar",
                ],
                VIZINHO,
                BOXES,
            ],
        )
        .antes(),
        sobre(
            NotYet,
            &[
                &["cuanto", "cuantos"],
                &["pierdo", "pierde", "perdemos", "perder", "tarda", "cuesta"],
                BOXES,
            ],
        )
        .sem(&["puestos", "posiciones"])
        .antes(),
        sobre(
            NotYet,
            &[&[
                "quien va primero",
                "quien va en cabeza",
                "quien va delante",
                "quien lidera",
                "quien es el lider",
            ]],
        )
        .sem(&["de mi"])
        .antes(),
        // "Si paro ahora, ¿en qué posición salgo?"
        sobre(
            Rejoin,
            &[
                &[
                    "si paro",
                    "si paramos",
                    "si entro",
                    "si entramos",
                    "si voy a boxes",
                    "si hago la parada",
                    "despues de parar",
                    "despues de la parada",
                    "tras la parada",
                    "al salir de boxes",
                    "saliendo de boxes",
                ],
                &[
                    "posicion",
                    "posiciones",
                    "puesto",
                    "puestos",
                    "lugar",
                    "donde",
                    "trafico",
                    "salgo",
                    "vuelvo",
                    "salir",
                    "quedo",
                    "salimos",
                ],
            ],
        )
        .sem(&["neumaticos", "gomas", "combustible"])
        .antes()
        .do_carro()
        .dele(&[
            "salgo",
            "vuelvo",
            "quedo",
            "salimos",
            "volvemos",
            "quedamos",
            "si paro",
            "si entro",
            "si paramos",
            "si entramos",
        ]),
        sobre(
            Rejoin,
            &[
                &["que posicion", "que puesto", "que lugar", "donde"],
                &["salgo", "vuelvo", "salimos", "volvemos"],
            ],
        )
        .sem(&["curva", "frenada", "acelerador"])
        .antes(),
        // "¿Paramos a medios o a duros?"
        sobre(
            TyresNext,
            &[
                &["o"],
                &["duro", "duros", "lluvia", "intermedio", "intermedios"],
                &[
                    "medio", "medios", "blando", "blandos", "slicks", "seco", "secos", "lluvia",
                ],
            ],
        )
        .sem(&["aguant*", "dura", "duran", "tengo", "llevo"])
        .antes()
        .do_carro(),
        sobre(
            TyresNext,
            &[&[
                "medio o blando",
                "medios o blandos",
                "blando o medio",
                "blandos o medios",
                "medios o a blandos",
                "blandos o a medios",
            ]],
        )
        .antes()
        .do_carro(),
        sobre(
            TyresNext,
            &[
                QUE_GOMAS,
                &[
                    "pongo",
                    "ponemos",
                    "poner",
                    "meto",
                    "metemos",
                    "monto",
                    "montamos",
                    "montar",
                    "elijo",
                    "uso",
                    "usar",
                    "usamos",
                    "cambio",
                    "siguiente",
                    "siguientes",
                    "proximo",
                    "proximos",
                    "proxima parada",
                    "a continuacion",
                ],
            ],
        )
        .sem(&["desgaste", "aguant*", "presion", "temperatura", "usando"])
        .antes()
        .do_carro(),
        sobre(
            TyresNext,
            &[
                &["paro", "paramos", "pongo", "meto", "ponemos"],
                &[
                    "neumaticos de lluvia",
                    "gomas de lluvia",
                    "intermedios",
                    "slicks",
                ],
            ],
        )
        .sem(&["cuando"])
        .antes(),
        sobre(
            TyresNow,
            &[
                QUE_GOMAS,
                &[
                    "tengo", "tenemos", "llevo", "llevamos", "voy", "estoy", "puestos", "puestas",
                    "montados", "montadas", "usando",
                ],
            ],
        )
        .sem(&[
            "desgaste",
            "estado",
            "gastados",
            "gastadas",
            "presion",
            "temperatura",
            "perder",
            "pierdo",
        ])
        .antes()
        .do_carro(),
        // "¿Cuántas vueltas tienen **todavía** estos neumáticos?": as que faltam, e não as que já fizeram.
        regra(
            Question::TyresLast,
            &[
                &["cuantas vueltas"],
                GOMAS,
                &[
                    "todavia",
                    "aun",
                    "hasta el final",
                    "de vida",
                    "les queda",
                    "les quedan",
                    "le quedan",
                    "mas",
                ],
            ],
        )
        .sem(&[
            "he hecho",
            "hice",
            "han hecho",
            "cambiar",
            "cambio",
            "parada",
            "parar",
            "paro",
            "box",
            "boxes",
            "ventana",
        ])
        .antes()
        .do_carro(),
        sobre(
            TyresNow,
            &[
                &["cuantas vueltas"],
                &["neumatico", "neumaticos", "gomas"],
                &["tienen", "llevan", "tiene"],
            ],
        )
        .sem(&["aguant*", "durar", "duran", "tengo", "faltan", "quedan"])
        .antes()
        .do_carro(),
        sobre(Sectors, &[&["sector", "sectores", "parciales"]])
            .sem(&["bandera", "amarilla", "accidente", "parado"])
            .antes()
            .do_carro(),
        // --- A paragem.
        sobre(NotYet, &[SE_HOUVER]).antes(),
        sobre(StopNow, &[SAFETY, PARO])
            .sem(&["cuando"])
            .antes()
            .do_carro(),
        sobre(
            StopNow,
            &[
                &[
                    "compensa",
                    "merece la pena",
                    "vale la pena",
                    "es buen momento",
                    "es un buen momento",
                    "es buena idea",
                    "tiene sentido",
                    "conviene",
                ],
                &[
                    "parar",
                    "parada",
                    "entrar en boxes",
                    "entrar a boxes",
                    "ir a boxes",
                ],
            ],
        )
        .sem(&["parar de"])
        .do_carro(),
        sobre(NotYet, &[SAI_O_SAFETY]),
        sobre(
            NotYet,
            &[
                SAFETY,
                &["cuantas vueltas", "cuanto tiempo", "cuanto queda"],
            ],
        ),
        sobre(OthersStop, &[SAFETY, ELE_PARA]).sem(&[
            "safety car ha entrado",
            "safety car ya ha entrado",
            "ha entrado el safety",
        ]),
        sobre(
            SafetyCar,
            &[
                SAFETY,
                &[
                    "hay",
                    "esta",
                    "ha salido",
                    "ha entrado",
                    "sigue",
                    "todavia",
                    "tenemos",
                ],
            ],
        )
        .sem(&["cuando", "danos"]),
        // --- Regras.
        // (Os avisos do engenheiro são outros: "¿cómo quito los avisos?".)
        sobre(
            TrackLimits,
            &[
                &["avisos", "aviso", "advertencia", "advertencias"],
                &[
                    "cuantos",
                    "cuantas",
                    "tengo",
                    "tenemos",
                    "llevo",
                    "me quedan",
                    "como voy",
                    "como estoy",
                    "como vamos",
                    "limite",
                    "limites",
                ],
            ],
        )
        .sem(CALAR_AVISOS)
        .do_carro(),
        sobre(
            TrackLimits,
            &[
                &["limites", "limite de pista"],
                &[
                    "cuantos", "cuantas", "tengo", "llevo", "como", "algun", "alguna", "que",
                ],
            ],
        )
        .sem(CALAR_AVISOS)
        .do_carro(),
        sobre(
            TrackLimits,
            &[
                &["cuantas veces"],
                &["salido", "salgo de pista", "ido fuera", "cortado"],
            ],
        ),
        sobre(NotYet, &[&["investigado", "investigando", "investigacion"]]),
        // "¿Eso es sanción?": quem o decide é a direção de prova, e "sin sanciones" não o responde.
        sobre(
            NotYet,
            &[
                SANCION,
                &[
                    "eso",
                    "esto",
                    "aquello",
                    "me van a",
                    "van a sancionar",
                    "van a penalizar",
                    "van a poner",
                    "va a haber",
                    "va a ser",
                    "voy a tener",
                    "voy a recibir",
                    "puede ser",
                    "si corto",
                    "si salgo",
                    "si me salgo",
                    "merece",
                    "merecia",
                ],
            ],
        )
        .sem(&["tengo", "cuantos", "cuantas", "cuanto", "por que", "porque"])
        .do_carro(),
        sobre(Penalties, &[SANCION])
            .sem(&["por que", "porque"])
            .do_carro()
            .dele(&[
                "me han",
                "tengo sancion",
                "tengo una sancion",
                "tengo alguna sancion",
                "tengo penalizacion",
                "tengo una penalizacion",
                "tengo alguna penalizacion",
            ]),
        // --- O tempo e a pista.
        // "¿Paro si llueve?" não pergunta se vai chover.
        nada(&[
            SI_LLUEVE,
            &[
                "paro", "paramos", "parar", "entro", "entramos", "box", "boxes", "quedo",
                "quedamos",
            ],
        ]),
        sobre(
            Rain,
            &[&[
                "lluvia",
                "llueve",
                "llover",
                "lloviendo",
                "llueva",
                "llovera",
                "cae agua",
                "viene agua",
                "caer agua",
            ]],
        )
        .sem(&["neumatico", "neumaticos", "gomas", "setup", "reglajes"]),
        sobre(
            Rain,
            &[&[
                "que tiempo hace",
                "que tiempo va a hacer",
                "que tiempo hara",
                "como esta el tiempo",
                "como va a estar el tiempo",
                "como va el tiempo",
                "prevision",
                "pronostico",
                "el cielo",
            ]],
        )
        .sem(&["vuelta", "parada", "combustible"]),
        sobre(
            TrackTemp,
            &[
                &["temperatura", "grados", "caliente", "fria"],
                &["pista", "asfalto"],
            ],
        )
        .sem(&["neumaticos", "gomas", "freno", "frenos"]),
        sobre(
            Track,
            &[
                &["pista"],
                &[
                    "como esta",
                    "como va",
                    "secar",
                    "secado",
                    "secando",
                    "seca",
                    "mojada",
                    "humeda",
                    "resbala",
                    "resbaladiza",
                    "estado",
                    "condiciones",
                    "agarre",
                ],
            ],
        )
        .sem(&[
            "neumaticos",
            "gomas",
            "limites",
            "bandera",
            "libre",
            "fuera",
        ]),
        // --- Uma curva.
        sobre(
            Corner(None),
            &[
                &["curva"],
                &[
                    "freno",
                    "frenar",
                    "frena",
                    "frenada",
                    "marcha",
                    "en segunda",
                    "en tercera",
                    "en cuarta",
                    "en quinta",
                    "en sexta",
                    "en septima",
                    "en primera",
                ],
            ],
        )
        .sem(&[
            "pierdo",
            "perdido",
            "perder",
            "perdiendo",
            "ganar",
            "tiempo",
            "modo",
            "sector",
            "bandera",
            "de delante",
            "de detras",
            "de atras",
            "reparto",
        ])
        .do_carro()
        .dele(&["yo", "hago", "uso", "debo", "tengo que"]),
        sobre(
            Corner(None),
            &[&[
                "donde freno",
                "donde debo frenar",
                "donde tengo que frenar",
                "donde hay que frenar",
                "cuando freno",
                "cuando debo frenar",
                "que marcha uso",
                "que marcha debo",
                "que marcha pongo",
                "que marcha meto",
            ]],
        )
        .sem(&["tiempo"]),
        // --- O carro.
        sobre(
            BrakeBias,
            &[&[
                "reparto",
                "balance de frenada",
                "balance de frenos",
                "balance de los frenos",
                "brake bias",
                "bias",
                "distribucion de frenada",
                "distribucion de la frenada",
            ]],
        )
        .do_carro(),
        sobre(
            BrakeBias,
            &[
                &["frenada", "freno", "frenos"],
                &[
                    "atras",
                    "hacia atras",
                    "adelante",
                    "hacia delante",
                    "delante",
                ],
                &[
                    "paso", "pasar", "pasamos", "meto", "meter", "cambio", "cambiar", "toco",
                    "pongo", "muevo", "mover", "llevo", "echo", "quito",
                ],
            ],
        )
        .sem(&["curva"]),
        sobre(Differential, &[&["diferencial*", "diff"]]).do_carro(),
        sobre(
            Brakes,
            &[
                FRENOS,
                &[
                    "como",
                    "temperatura",
                    "temperaturas",
                    "grados",
                    "caliente",
                    "calientes",
                    "calent*",
                    "sobrecalent*",
                    "frio",
                    "frios",
                    "estado",
                    "desgaste",
                    "gastados",
                    "aguantan",
                    "bien",
                    "mal",
                    "danados",
                    "problema",
                    "problemas",
                ],
            ],
        )
        .sem(&["tiempo", "parada"])
        .do_carro(),
        sobre(
            Engine,
            &[
                &["motor", "caja de cambios", "caja"],
                &[
                    "como",
                    "bien",
                    "mal",
                    "temperatura",
                    "caliente",
                    "calent*",
                    "sobrecalent*",
                    "desgaste",
                    "gastado",
                    "estado",
                    "problema",
                    "problemas",
                    "dano",
                    "danos",
                    "danado",
                    "aguanta",
                ],
            ],
        )
        .sem(&["mapa", "modo", "freno"])
        .do_carro(),
        sobre(
            Damage,
            &[&[
                "dano",
                "danos",
                "danado",
                "danada",
                "averia",
                "averias",
                "roto algo",
                "roto alguna cosa",
                "roto el aleron",
                "algo roto",
            ]],
        )
        .sem(&["curva"])
        .do_carro()
        .dele(&[
            "tengo dano",
            "tengo danos",
            "tengo algun dano",
            "tengo algo roto",
            "he roto",
        ]),
        sobre(
            Damage,
            &[
                &["aleron", "morro", "fondo", "difusor"],
                &[
                    "como esta",
                    "como va",
                    "como ha quedado",
                    "bien",
                    "entero",
                    "estado",
                    "roto",
                    "tocado",
                ],
            ],
        )
        .sem(&["pierdo", "perdido", "curva"])
        .do_carro(),
        sobre(
            WingSetup,
            &[
                &["aleron", "alerones", "ala"],
                &[
                    "mas",
                    "menos",
                    "cambio",
                    "cambiamos",
                    "cambiar",
                    "toco",
                    "tocar",
                    "cuanto",
                    "cuanta",
                    "que",
                    "cual",
                    "meto",
                    "pongo",
                    "quito",
                    "quitar",
                    "poner",
                    "necesito",
                    "bajo",
                    "subo",
                    "llevo",
                ],
            ],
        )
        .sem(&[
            "pierdo", "perdido", "perder", "activo", "abierto", "abro", "abrir", "movil", "curva",
        ])
        .do_carro()
        .dele(MEXO),
        sobre(
            WingSetup,
            &[
                &["setup", "reglajes", "reglaje"],
                &["que", "cual", "como", "cambio", "cambiar", "toco", "tocar"],
            ],
        )
        .sem(&["curva"])
        .do_carro()
        .dele(MEXO),
        sobre(Overtake, &[&["overtake", "drs"]])
            .sem(&["curva"])
            .do_carro()
            .dele(&[
                "tengo overtake",
                "tengo el overtake",
                "tengo drs",
                "tengo el drs",
                "puedo usar",
                "puedo abrir",
            ]),
        sobre(
            EnergyMode,
            &[
                &[
                    "modo de energia",
                    "modo de bateria",
                    "modo del ers",
                    "modo de ers",
                    "modo ers",
                    "modo del motor",
                    "modo de motor",
                    "mapa de motor",
                    "mapa motor",
                ],
                &["que", "cual", "estoy", "llevo", "voy"],
            ],
        )
        .do_carro(),
        sobre(
            Damage,
            &[
                &["coche"],
                &[
                    "como esta",
                    "como va",
                    "todo bien",
                    "le pasa",
                    "esta bien",
                    "entero",
                    "problema",
                    "problemas",
                    "estado",
                ],
            ],
        )
        .sem(&["coche de", "coche del"])
        .do_carro(),
        // --- O ritmo e os outros.
        sobre(
            Pace,
            &[
                &["estoy", "soy", "voy", "ando"],
                &[
                    "mas rapido",
                    "mas lento",
                    "yendo bien",
                    "rapido",
                    "lento",
                    "bien de ritmo",
                ],
            ],
        )
        .sem(&["curva", "curvas"]),
        sobre(Pace, &[&["ritmo"]]).do_carro(),
        regra(
            Question::GapAhead,
            &[&[
                "quien va delante de mi",
                "quien esta delante de mi",
                "quien tengo delante",
                "quien llevo delante",
                "a quien tengo delante",
            ]],
        ),
        regra(
            Question::GapAhead,
            &[
                &["estoy", "voy", "me"],
                &[
                    "acercando",
                    "acercandome",
                    "acerco",
                    "alcanzando",
                    "alcanzo",
                    "pillando",
                    "pillo",
                    "recortando",
                    "ganando",
                    "perdiendo",
                ],
                &["de delante", "de adelante"],
            ],
        )
        .sem(BOXES),
        regra(
            Question::GapBehind,
            &[
                &["de detras", "de atras"],
                &[
                    "acercando",
                    "acerca",
                    "pillando",
                    "pilla",
                    "alcanzando",
                    "recortando",
                ],
            ],
        )
        .sem(BOXES),
        regra(
            Question::Race,
            &[&["queda mucho", "falta mucho", "queda poco", "falta poco"]],
        )
        .sem(&[
            "parada",
            "parar",
            "ventana",
            "lluvia",
            "llover",
            "combustible",
        ]),
        regra(
            Question::Tyres,
            &[
                GOMAS,
                &["temperatura", "temperaturas", "calientes", "frios", "frias"],
                &["tengo", "ya", "todavia", "estan"],
            ],
        )
        .do_carro(),
        sobre(
            OthersStop,
            &[
                DOS_OUTROS,
                &[
                    "ha parado",
                    "han parado",
                    "paro ya",
                    "va a parar",
                    "van a parar",
                    "va a boxes",
                    "va a entrar",
                    "ha entrado",
                    "han entrado",
                    "paradas",
                    "ha cambiado",
                    "han cambiado",
                    "en boxes",
                ],
            ],
        )
        .sem(&["parar de", "safety", "accidente"]),
        sobre(
            OthersStop,
            &[
                &["cuando"],
                &["va a parar", "va a boxes", "va a entrar en boxes"],
            ],
        )
        .sem(&["parar de", "safety", "sc"]),
        // "¿Alonso ya ha parado?"
        sobre(
            OthersStop,
            &[&[
                "ya ha parado",
                "ha parado ya",
                "ya ha entrado en boxes",
                "ya ha ido a boxes",
                "ha ido a boxes",
                "ha entrado en boxes",
            ]],
        )
        .sem(&["parado de", "llover", "lluvia"]),
        sobre(Radio, &[&["estas ahi", "sigues ahi"]]),
        // --- Pedidos, mesmo sem perguntar.
        sobre(
            Report,
            &[&[
                "resumen de la carrera",
                "resumen de la situacion",
                "un resumen",
                "cual es la situacion",
                "que situacion tenemos",
                "informe",
            ]],
        )
        .sem(&["vuelta", "neumaticos", "combustible", "bateria"])
        .livre(),
        // --- De outro carro: percebe-se, e não se sabe. (Do dele responderam as de cima.)
        nada(&[PNEUS_E_ENERGIA])
            .sem(&[
                "cambiar",
                "cambiado",
                "ha parado",
                "han parado",
                "parar",
                "para",
                "boxes",
                "box",
                "parada",
            ])
            .antes()
            .do_carro()
            .dele(&[
                "tengo",
                "tenemos",
                "estoy",
                "llevo",
                "mis neumaticos",
                "mis gomas",
                "mi coche",
                "mi bateria",
                "mi combustible",
            ]),
        nada(&[DO_CARRO]).do_carro().dele(&[
            "tengo",
            "tenemos",
            "estoy",
            "llevo",
            "mis neumaticos",
            "mis gomas",
            "mi coche",
            "mi bateria",
            "mi combustible",
        ]),
    ],
    inteiras: &[
        (
            Question::Other(Report),
            &[
                "como vamos",
                "como va todo",
                "como estamos",
                "como van las cosas",
                "que tal vamos",
                "como lo llevamos",
                "como va la cosa",
                "como esta la cosa",
                "como esta la situacion",
                "ponme al dia",
            ],
        ),
        (
            Question::Other(Radio),
            &[
                "oyes",
                "escuchas",
                "estas oyendo",
                "estas escuchando",
                "puedes oir",
                "prueba de radio",
                "prueba radio",
                "comprobacion de radio",
                "radio check",
                "recibes",
            ],
        ),
    ],
    curtas: &[
        (Question::Other(Brakes), &["frenos", "los frenos"]),
        (Question::Other(Engine), &["motor", "el motor"]),
        (
            Question::Other(Report),
            &["vamos bien", "todo bien", "va todo bien"],
        ),
    ],
    paro_com_ele: &[
        "safety car box",
        "safety car boxes",
        "hay safety car box",
        "hay safety car boxes",
        "box con el safety car",
        "box con safety car",
        "boxes con el safety car",
        "sc box",
        "box con el sc",
        "vsc box",
        "box con el vsc",
        "virtual safety car box",
        "box con el virtual safety car",
    ],
    enche: &[
        "ok",
        "vale",
        "ingeniero",
        "oye",
        "entonces",
        "y",
        "a",
        "dime",
        "me",
        "di",
        "ahora",
        "ey",
        "eh",
        "pero",
        "favor",
        "quiero",
        "queria",
        "saber",
        "tio",
        "ya",
        "yo",
        "bueno",
        "oiga",
    ],
    negam: &["no", "nunca", "jamas", "tampoco", "ni", "sin"],
    nao_negam: &["o no", "no va a llover", "no llueve"],
    conversa: &[
        "que mas da",
        "a quien le importa",
        "callate",
        "deja de hablar",
        "para de hablar",
    ],
    comeca: &[
        "como", "cual", "cuales", "cuanto", "cuanta", "cuantos", "cuantas", "cuando", "donde",
        "adonde", "quien",
    ],
    preposicoes: &["en", "a", "con", "de", "para", "hasta"],
    curva: &["curva"],
    ordinais: &[
        "primera|primer",
        "segunda",
        "tercera",
        "cuarta",
        "quinta",
        "sexta",
        "septima",
        "octava",
        "novena",
        "decima",
    ],
    de_outro: &[
        "quien",
        "quienes",
        "alguien",
        "nadie",
        "todo el mundo",
        "delante de mi",
        "delante mio",
        "tengo delante",
        "llevo delante",
        "detras de mi",
        "detras mio",
        "atras de mi",
        "tengo detras",
        "llevo detras",
        "sancionado a",
        "sancionar a",
        "penalizado a",
        "penalizar a",
        "sancion a",
        "penalizacion a",
    ],
    eu: &[
        "tengo", "tenemos", "estoy", "estamos", "voy", "vamos", "llevo", "llevamos", "uso",
        "puedo", "he", "hemos", "pongo", "meto", "cambio", "conmigo",
    ],
    meus: &["mi", "mis", "nuestro", "nuestra"],
    de: &["del", "de"],
    artigos: &["el", "la", "los", "las"],
    faz: &[
        "tiene", "tienen", "tuvo", "esta", "estan", "va", "van", "lleva", "llevan", "ha", "han",
        "usa", "usan", "frena", "recibio", "rompio", "sufrio",
    ],
    meu: &[
        "un",
        "una",
        "este",
        "esta",
        "estos",
        "estas",
        "ese",
        "esa",
        "esto",
        "eso",
        "todo",
        "que",
        "no",
        "se",
        "todavia",
        "tambien",
        "aun",
        "aqui",
        "le",
        "les",
        "coche",
        "motor",
        "caja",
        "cambios",
        "aleron",
        "alerones",
        "ala",
        "morro",
        "nariz",
        "fondo",
        "difusor",
        "suspension",
        "direccion",
        "rueda",
        "ruedas",
        "escape",
        "radiador",
        "chasis",
        "lateral",
        "ponton",
        "delante",
        "delantero",
        "delanteros",
        "detras",
        "atras",
        "trasero",
        "traseros",
        "lado",
        "derecha",
        "derecho",
        "izquierda",
        "izquierdo",
        "neumatico",
        "neumaticos",
        "goma",
        "gomas",
        "freno",
        "frenos",
        "frenada",
        "pista",
        "asfalto",
        "carrera",
        "sesion",
        "vuelta",
        "vueltas",
        "curva",
        "sector",
        "sectores",
        "juego",
        "tiempo",
        "tiempos",
        "ritmo",
        "energia",
        "bateria",
        "ers",
        "overtake",
        "drs",
        "diferencial",
        "reparto",
        "balance",
        "setup",
        "reglajes",
        "parada",
        "box",
        "boxes",
        "limites",
        "limite",
        "sancion",
        "penalizacion",
        "momento",
        "temperatura",
        "temperaturas",
        "desgaste",
        "estado",
        "lluvia",
        "stint",
        "safety",
        "car",
        "sc",
        "vsc",
        "virtual",
        "toque",
        "accidente",
        "golpe",
        "fin",
        "final",
        "principio",
        "equipo",
        "ingeniero",
        "alguna",
        "algun",
        "algo",
        "cosa",
        "impacto",
        "choque",
        "halo",
        "volante",
        "turbo",
        "primer",
        "primero",
        "segundo",
        "tercer",
        "tercero",
        "ultimo",
        "ultima",
        "proximo",
        "proxima",
        "mejor",
        "peor",
        "otra",
        "nuevo",
        "nueva",
        "actual",
        "bien",
        "mal",
        "tal",
        "mismo",
        "misma",
        "mas",
        "menos",
        "par",
        "nivel",
        "valor",
        "numero",
    ],
    faz_antes: false,
};
