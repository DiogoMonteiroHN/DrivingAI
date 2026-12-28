//! As palavras de [`super`] em espanhol.

use super::Subject::*;
use super::{Assuntos, Lista, Question, regra, sobre};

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
            &[&["mi vuelta mas rapida", "mi vuelta rapida"]],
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
            "como", "hago", "hacer", "consigo", "necesito", "modo", "ultima",
        ])
        .antes(),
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
        .antes(),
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
        .antes(),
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
        .antes(),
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
                    "tengo",
                    "tenemos",
                    "llevo",
                    "llevamos",
                    "voy",
                    "estoy",
                    "puestos",
                    "puestas",
                    "montados",
                    "montadas",
                    "usando",
                    "lleva el de",
                    "tiene el de",
                    "usa el de",
                    "lleva el coche",
                    "tiene el coche",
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
        sobre(
            StopNow,
            &[
                SAFETY,
                &[
                    "paro",
                    "paramos",
                    "parar",
                    "entro",
                    "entramos",
                    "box",
                    "boxes",
                    "pit",
                    "compensa",
                    "aprovecho",
                    "aprovechamos",
                    "aprovechar",
                    "merece la pena",
                    "vale la pena",
                ],
            ],
        )
        .sem(&["cuando", "de delante", "de detras", "de atras"])
        .antes(),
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
        .sem(&["parar de"]),
        sobre(
            SafetyCar,
            &[
                SAFETY,
                &["hay", "esta", "ha salido", "sigue", "todavia", "tenemos"],
            ],
        )
        .sem(&["cuando", "danos"]),
        // --- Regras.
        sobre(
            TrackLimits,
            &[
                &[
                    "avisos",
                    "aviso",
                    "advertencia",
                    "advertencias",
                    "limites",
                    "limite de pista",
                ],
                &[
                    "cuantos", "cuantas", "tengo", "llevo", "como", "algun", "alguna", "que",
                ],
            ],
        )
        .do_carro(),
        sobre(
            TrackLimits,
            &[
                &["cuantas veces"],
                &["salido", "salgo de pista", "ido fuera", "cortado"],
            ],
        ),
        sobre(NotYet, &[&["investigado", "investigando", "investigacion"]]),
        sobre(
            Penalties,
            &[&[
                "sancion",
                "sanciones",
                "sancionado",
                "penalizacion",
                "penalizaciones",
                "penalizado",
                "penalty",
                "penaltis",
            ]],
        )
        .sem(&["si corto", "si salgo", "si me salgo", "por que", "porque"])
        .do_carro(),
        // --- O tempo e a pista.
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
        ]),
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
        .do_carro(),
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
        .do_carro(),
        sobre(
            WingSetup,
            &[
                &["setup", "reglajes", "reglaje"],
                &["que", "cual", "como", "cambio", "cambiar", "toco", "tocar"],
            ],
        )
        .sem(&["curva"])
        .do_carro(),
        sobre(Overtake, &[&["overtake", "drs"]])
            .sem(&["curva"])
            .do_carro(),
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
    de: &["del"],
    faz: &["tiene", "esta", "va", "lleva", "ha"],
    meu: &[
        "el",
        "la",
        "los",
        "las",
        "un",
        "una",
        "mi",
        "mis",
        "nuestro",
        "nuestra",
        "este",
        "esta",
        "esto",
        "eso",
        "todo",
        "que",
        "no",
        "se",
        "ya",
        "todavia",
        "tambem",
        "aun",
        "aqui",
        "me",
        "coche",
        "motor",
        "caja",
        "aleron",
        "alerones",
        "morro",
        "fondo",
        "difusor",
        "delante",
        "delantero",
        "detras",
        "atras",
        "trasero",
        "lado",
        "derecha",
        "izquierda",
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
        "cambios",
        "bien",
        "tal",
    ],
    faz_antes: false,
};
