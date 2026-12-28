//! As palavras de [`super`] em português, de Portugal e do Brasil.

use super::Subject::*;
use super::{Assuntos, Lista, Question, regra, sobre};

/// "**Que pneus** ponho?" ("tenho **que** poupar os **pneus**?" é outra coisa.)
const QUE_PNEUS: Lista = &[
    "que pneu",
    "que pneus",
    "qual pneu",
    "quais pneus",
    "quais os pneus",
    "quais sao os pneus",
    "qual e o pneu",
    "que composto",
    "que compostos",
    "qual composto",
    "qual e o composto",
    "qual o composto",
    "que borracha",
    "que borrachas",
    "que tipo de pneu",
    "que tipo de pneus",
    "que jogo de pneus",
];
const TRAVOES: Lista = &["travao", "travoes", "freio", "freios"];
const SAFETY: Lista = &["safety", "sc", "vsc", "carro de seguranca"];
const BOXES: Lista = &["paragem", "parada", "boxes", "box", "pit", "parar"];
/// O carro da frente ou o de trás, sem dizer mais nada dele.
const VIZINHO: Lista = &["da frente", "de tras"];
const DOS_OUTROS: Lista = &[
    "da frente",
    "de tras",
    "ele",
    "eles",
    "outro",
    "outros",
    "alguem",
    "quem",
    "colega",
    "companheiro",
    "rival",
    "lider",
];

pub(super) const PT: Assuntos = Assuntos {
    regras: &[
        // --- O que as perguntas de sempre percebiam mal.
        regra(
            Question::BestLap,
            &[&["minha volta mais rapida", "minha volta rapida"]],
        )
        .antes()
        .do_carro(),
        sobre(
            FastestLap,
            &[&[
                "volta mais rapida",
                "volta rapida",
                "melhor volta da corrida",
                "melhor volta de todos",
                "melhor tempo da corrida",
            ]],
        )
        .sem(&[
            "como", "faco", "fazer", "consigo", "preciso", "modo", "ultima",
        ])
        .antes(),
        sobre(NotYet, &[&["undercut", "overcut"]]).antes(),
        // "Consigo passar o da frente com a paragem?"
        sobre(
            NotYet,
            &[
                &[
                    "passar",
                    "passo",
                    "ultrapass*",
                    "ganhar",
                    "ganho",
                    "escapar",
                    "fugir",
                ],
                VIZINHO,
                BOXES,
            ],
        )
        .antes(),
        sobre(
            NotYet,
            &[
                &["quanto", "quantos"],
                &["perco", "perde", "perdemos", "perder", "demora", "custa"],
                BOXES,
            ],
        )
        .sem(&["lugares", "posicoes"])
        .antes(),
        sobre(
            NotYet,
            &[&[
                "quem vai a frente",
                "quem vai na frente",
                "quem esta a frente",
                "quem ta na frente",
                "quem vai em primeiro",
                "quem esta em primeiro",
                "quem ta em primeiro",
                "quem lidera",
                "quem e o lider",
            ]],
        )
        .antes(),
        // "Se parar agora, em que lugar saio?"
        sobre(
            Rejoin,
            &[
                &[
                    "se parar",
                    "se paro",
                    "se eu parar",
                    "se eu paro",
                    "se pararmos",
                    "se paramos",
                    "se a gente parar",
                    "se for",
                    "se formos",
                    "se eu for",
                    "se entrar",
                    "se eu entrar",
                    "depois de parar",
                    "depois da paragem",
                    "depois da parada",
                    "depois do pit",
                    "a saida das boxes",
                    "ao sair das boxes",
                    "quando sair das boxes",
                    "saindo do box",
                    "na saida do box",
                ],
                &[
                    "lugar", "lugares", "posicao", "posicoes", "onde", "transito", "trafego",
                    "saio", "volto", "fico", "voltar", "sair",
                ],
            ],
        )
        .sem(&["pneu", "pneus", "combustivel"])
        .antes(),
        sobre(
            Rejoin,
            &[
                &[
                    "que lugar",
                    "que posicao",
                    "qual lugar",
                    "qual posicao",
                    "onde",
                ],
                &["saio", "volto", "saimos", "voltamos"],
            ],
        )
        .sem(&["curva", "travagem", "acelerador"])
        .antes(),
        // "Paro para médios ou duros?"
        sobre(
            TyresNext,
            &[
                &["ou"],
                &[
                    "duro",
                    "duros",
                    "chuva",
                    "intermedio",
                    "intermedios",
                    "intermediario",
                    "intermediarios",
                ],
                &[
                    "medio", "medios", "macio", "macios", "slicks", "seco", "secos", "chuva",
                ],
            ],
        )
        .sem(&["aguent*", "dura", "duram", "tenho", "estou", "to"])
        .antes(),
        sobre(
            TyresNext,
            &[&[
                "medio ou macio",
                "medios ou macios",
                "macio ou medio",
                "macios ou medios",
            ]],
        )
        .antes(),
        sobre(
            TyresNext,
            &[
                QUE_PNEUS,
                &[
                    "ponho",
                    "pomos",
                    "devo por",
                    "vou por",
                    "vamos por",
                    "tenho de por",
                    "e para por",
                    "meto",
                    "metemos",
                    "meter",
                    "monto",
                    "montamos",
                    "montar",
                    "coloco",
                    "coloca",
                    "colocamos",
                    "colocar",
                    "botar",
                    "escolho",
                    "uso",
                    "usar",
                    "usamos",
                    "troco",
                    "trocar",
                    "vou para",
                    "vamos para",
                    "vamos pra",
                    "a seguir",
                    "seguinte",
                    "proximo",
                    "proximos",
                    "proxima paragem",
                    "proxima parada",
                ],
            ],
        )
        .sem(&["desgaste", "aguent*", "pressao", "temperatura", "usando"])
        .antes()
        .do_carro(),
        sobre(
            TyresNext,
            &[
                &["paro", "paramos", "ponho", "meto", "coloco"],
                &["pneus de chuva", "intermedios", "intermediarios", "slicks"],
            ],
        )
        .sem(&["quando"])
        .antes(),
        sobre(
            TyresNow,
            &[
                QUE_PNEUS,
                &[
                    "tenho",
                    "temos",
                    "levo",
                    "estou",
                    "to",
                    "vou",
                    "ando",
                    "montados",
                    "postos",
                    "usando",
                    "a usar",
                    "tem o da frente",
                    "tem o de tras",
                    "tem o carro",
                    "usa o da frente",
                    "usa o de tras",
                    "leva o da frente",
                    "leva o de tras",
                ],
            ],
        )
        .sem(&[
            "desgaste",
            "estado",
            "gastos",
            "gasto",
            "pressao",
            "temperatura",
            "perder",
            "perco",
        ])
        .antes()
        .do_carro(),
        sobre(
            TyresNow,
            &[
                &["quantas voltas"],
                &["pneu", "pneus"],
                &["tem", "levam", "ja fizeram", "ja fiz"],
            ],
        )
        .sem(&["aguent*", "durar", "duram", "tenho", "faltam"])
        .antes()
        .do_carro(),
        sobre(
            Sectors,
            &[&["setor", "setores", "sector", "sectores", "parciais"]],
        )
        .sem(&["bandeira", "amarela", "acidente", "parado", "volta 1"])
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
                    "para",
                    "entro",
                    "entramos",
                    "box",
                    "boxes",
                    "pit",
                    "compensa",
                    "aproveito",
                    "aproveitamos",
                    "aproveitar",
                    "vale a pena",
                ],
            ],
        )
        .sem(&["quando", "da frente", "de tras"])
        .antes(),
        sobre(
            StopNow,
            &[
                &[
                    "compensa",
                    "vale a pena",
                    "e boa altura",
                    "e boa hora",
                    "e uma boa altura",
                    "e altura",
                    "e hora",
                    "faz sentido",
                ],
                &[
                    "parar",
                    "paragem",
                    "parada",
                    "ir as boxes",
                    "ir pro box",
                    "ir a box",
                    "o box",
                ],
            ],
        )
        .sem(&["parar de"]),
        sobre(
            SafetyCar,
            &[
                SAFETY,
                &[
                    "ha", "tem", "temos", "esta", "ta", "saiu", "entrou", "ainda",
                ],
            ],
        )
        .sem(&["quando", "danos"]),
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
                    "quantos", "quantas", "perto", "tenho", "levo", "levei", "tomei", "como",
                    "algum", "alguma", "que",
                ],
            ],
        )
        .do_carro(),
        sobre(
            TrackLimits,
            &[
                &["quantas vezes"],
                &[
                    "sai da pista",
                    "sai de pista",
                    "sai fora",
                    "fui fora",
                    "cortei",
                ],
            ],
        ),
        sobre(
            NotYet,
            &[&["investigado", "investigacao", "sob investigacao"]],
        ),
        sobre(
            Penalties,
            &[&[
                "penalizacao",
                "penalizacoes",
                "penalizado",
                "penalizaram",
                "penalti",
                "penaltis",
                "penalty",
                "punicao",
                "punicoes",
                "punido",
                "puniram",
                "sancao",
                "sancoes",
            ]],
        )
        .sem(&["se cortar", "se sair", "se passar", "por que", "porque"])
        .do_carro(),
        // --- O tempo e a pista.
        sobre(
            Rain,
            &[&[
                "chuva",
                "chove",
                "chover",
                "chovendo",
                "chuvisco",
                "chuviscar",
            ]],
        )
        .sem(&["pneu", "pneus", "setup", "acerto", "linha de chuva"]),
        sobre(
            Rain,
            &[&[
                "como esta o tempo",
                "como e que esta o tempo",
                "como ta o tempo",
                "como vai estar o tempo",
                "como vai ficar o tempo",
                "como fica o tempo",
                "como vai ser o tempo",
                "que tal esta o tempo",
                "que tal o tempo",
                "o clima",
                "que tempo vai fazer",
                "que tempo vai estar",
                "que tempo faz",
                "que tempo esta",
                "previsao",
                "meteorologia",
                "o ceu",
            ]],
        )
        .sem(&["volta", "paragem", "parada", "combustivel"]),
        sobre(
            TrackTemp,
            &[
                &["temperatura", "graus", "quente", "fria"],
                &["pista", "asfalto"],
            ],
        )
        .sem(&["pneu", "pneus", "travao", "travoes", "freio", "freios"]),
        sobre(
            Track,
            &[
                &["pista"],
                &[
                    "como esta",
                    "como e que esta",
                    "como ta",
                    "como e que ta",
                    "secar",
                    "secou",
                    "molhou",
                    "secando",
                    "seca",
                    "molhada",
                    "humida",
                    "umida",
                    "encharcada",
                    "escorregadia",
                    "estado",
                    "condicoes",
                    "aderencia",
                ],
            ],
        )
        .sem(&["pneu", "pneus", "limites", "bandeira", "livre", "fora"]),
        // --- Uma curva.
        sobre(
            Corner(None),
            &[
                &["curva"],
                &[
                    "travo",
                    "travar",
                    "trava",
                    "travagem",
                    "freio",
                    "frear",
                    "freada",
                    "frenagem",
                    "mudanca",
                    "marcha",
                    "engreno",
                    "em segunda",
                    "em terceira",
                    "em quarta",
                    "em quinta",
                    "em sexta",
                    "em setima",
                    "em primeira",
                    "de segunda",
                    "de terceira",
                    "de quarta",
                    "de quinta",
                ],
            ],
        )
        .sem(&[
            "perco",
            "perdi",
            "perder",
            "perdendo",
            "ganhar",
            "tempo",
            "modo",
            "setor",
            "bandeira",
            "da frente",
            "de tras",
            "reparticao",
        ]),
        sobre(
            Corner(None),
            &[&[
                "onde travo",
                "onde devo travar",
                "onde e que travo",
                "onde e que devo travar",
                "onde tenho de travar",
                "onde tenho que travar",
                "quando travo",
                "quando devo travar",
                "onde freio",
                "onde eu freio",
                "onde devo frear",
                "onde eu devo frear",
                "onde tenho que frear",
                "onde eu tenho que frear",
                "onde e que eu freio",
                "que mudanca uso",
                "que mudanca devo",
                "que marcha uso",
                "que marcha eu uso",
                "que marcha devo",
            ]],
        )
        .sem(&["tempo"]),
        // --- O carro.
        sobre(
            BrakeBias,
            &[&[
                "reparticao",
                "balanco de freio",
                "balanco de freios",
                "balanco do freio",
                "balanco dos freios",
                "balanco de frenagem",
                "balanco da frenagem",
                "balanco de travagem",
                "balanco da travagem",
                "balanco dos travoes",
                "brake bias",
                "bias",
                "distribuicao de travagem",
                "distribuicao da travagem",
                "distribuicao dos travoes",
                "distribuicao de freio",
                "distribuicao dos freios",
            ]],
        )
        .do_carro(),
        sobre(
            BrakeBias,
            &[
                &[
                    "travagem", "travao", "travoes", "freio", "freios", "frenagem",
                ],
                &[
                    "para tras",
                    "pra tras",
                    "para a frente",
                    "pra frente",
                    "atras",
                    "a frente",
                ],
                &[
                    "passo", "passar", "passamos", "meto", "meter", "mudo", "mudar", "mexo",
                    "ponho", "jogo", "jogar", "puxo", "puxar", "mando", "coloco", "colocar",
                    "tiro",
                ],
            ],
        )
        .sem(&["curva"]),
        sobre(Differential, &[&["diferencial*", "diff"]]).do_carro(),
        sobre(
            Brakes,
            &[
                TRAVOES,
                &[
                    "como",
                    "temperatura",
                    "temperaturas",
                    "graus",
                    "quente",
                    "quentes",
                    "aquec*",
                    "sobreaquec*",
                    "superaquec*",
                    "frio",
                    "frios",
                    "estado",
                    "desgaste",
                    "gasto",
                    "gastos",
                    "aguentam",
                    "bem",
                    "bons",
                    "mal",
                    "danificados",
                    "problema",
                    "problemas",
                ],
            ],
        )
        .sem(&["tempo", "paragem"])
        .do_carro(),
        sobre(
            Engine,
            &[
                &["motor", "caixa", "cambio"],
                &[
                    "como",
                    "bem",
                    "bom",
                    "boa",
                    "mal",
                    "temperatura",
                    "quente",
                    "aquec*",
                    "sobreaquec*",
                    "superaquec*",
                    "desgaste",
                    "gasto",
                    "estado",
                    "problema",
                    "problemas",
                    "dano",
                    "danos",
                    "danificado",
                    "aguenta",
                ],
            ],
        )
        .sem(&["mapa", "modo", "travao"])
        .do_carro(),
        sobre(
            Damage,
            &[&[
                "dano",
                "danos",
                "danific*",
                "estragos",
                "estragado",
                "avaria",
                "avarias",
                "parti alguma coisa",
                "partiu se alguma coisa",
                "parti a asa",
                "parti o bico",
                "quebrei alguma coisa",
                "quebrou alguma coisa",
                "quebrou algo",
                "quebrei a asa",
                "machuc*",
                "tudo inteiro",
            ]],
        )
        .sem(&["curva"])
        .do_carro(),
        sobre(
            Damage,
            &[
                &["asa", "bico", "fundo", "difusor"],
                &[
                    "como esta",
                    "como e que esta",
                    "como ta",
                    "como e que ta",
                    "como ficou",
                    "bem",
                    "inteira",
                    "inteiro",
                    "estado",
                    "partida",
                    "partido",
                    "partiu",
                    "quebrada",
                    "quebrado",
                    "quebrou",
                ],
            ],
        )
        .sem(&["perdi", "perco", "partida para", "curva"])
        .do_carro(),
        sobre(
            WingSetup,
            &[
                &["asa", "asas"],
                &[
                    "mais", "menos", "mudo", "mudamos", "mudar", "mexo", "mexer", "quanta",
                    "quanto", "que", "qual", "meto", "ponho", "tiro", "tirar", "coloco", "colocar",
                    "preciso", "baixo", "subo", "aumento", "troco", "trocar", "trocamos",
                ],
            ],
        )
        .sem(&[
            "perdi", "perco", "perder", "ativa", "aberta", "abro", "abrir", "movel", "curva",
        ])
        .do_carro(),
        sobre(
            WingSetup,
            &[
                &["setup", "acerto"],
                &["que", "qual", "como", "mudo", "mexo", "mudar", "mexer"],
            ],
        )
        .sem(&["curva"])
        .do_carro(),
        sobre(Overtake, &[&["overtake", "drs"]])
            .sem(&["quando a corrida", "curva"])
            .do_carro(),
        sobre(
            EnergyMode,
            &[
                &[
                    "modo de energia",
                    "modo da energia",
                    "modo de bateria",
                    "modo da bateria",
                    "modo do ers",
                    "modo de ers",
                    "modo ers",
                    "modo do motor",
                    "modo de motor",
                    "mapa do motor",
                    "mapa de motor",
                ],
                &["que", "qual", "estou", "to", "vou", "ando"],
            ],
        )
        .do_carro(),
        // "Como está o carro?" (o da frente e o de trás são das distâncias.)
        sobre(
            Damage,
            &[
                &["carro"],
                &[
                    "como esta",
                    "como e que esta",
                    "como ta",
                    "como e que ta",
                    "tudo bem",
                    "tudo certo",
                    "tudo ok",
                    "esta bem",
                    "ta bem",
                    "esta bom",
                    "ta bom",
                    "inteiro",
                    "problema",
                    "problemas",
                    "estado",
                ],
            ],
        )
        .sem(&["carro de", "carro do", "carro da"])
        .do_carro(),
        // --- O ritmo e os outros.
        sobre(
            Pace,
            &[
                &["estou", "to", "sou", "vou", "ando"],
                &[
                    "mais rapido",
                    "mais lento",
                    "mais depressa",
                    "mais devagar",
                    "a andar bem",
                    "a ir bem",
                    "andando bem",
                    "indo bem",
                    "rapido",
                    "lento",
                ],
            ],
        )
        .sem(&["curva", "curvas"]),
        sobre(Pace, &[&["ritmo", "andamento"]]).do_carro(),
        regra(
            Question::GapAhead,
            &[&[
                "quem vai a minha frente",
                "quem e que vai a minha frente",
                "quem esta a minha frente",
                "quem tenho a frente",
                "quem ta na minha frente",
                "quem vai na minha frente",
                "quem esta na minha frente",
            ]],
        ),
        regra(
            Question::GapAhead,
            &[
                &["estou", "to", "vou"],
                &[
                    "aproximar",
                    "aproximando",
                    "apanhar",
                    "alcancar",
                    "alcancando",
                    "chegar",
                    "chegando",
                    "ganhar",
                    "ganhando",
                    "perder",
                    "perdendo",
                ],
                &["da frente", "a frente"],
            ],
        )
        .sem(BOXES),
        regra(
            Question::GapBehind,
            &[
                &["de tras"],
                &[
                    "chegando",
                    "a chegar",
                    "aproximando",
                    "a aproximar",
                    "alcancando",
                    "a apanhar",
                ],
            ],
        )
        .sem(BOXES),
        regra(
            Question::Race,
            &[&["falta muito", "falta pouco", "faltam muitas voltas"]],
        )
        .sem(&["paragem", "parada", "parar", "janela", "chuva"]),
        regra(
            Question::Tyres,
            &[
                &["pneu", "pneus"],
                &[
                    "temperatura",
                    "temperaturas",
                    "quentes",
                    "frios",
                    "aquecidos",
                    "na janela",
                ],
                &["tenho", "ja", "ainda", "estao", "tao"],
            ],
        )
        .do_carro(),
        sobre(
            OthersStop,
            &[
                DOS_OUTROS,
                &[
                    "parou",
                    "pararam",
                    "vai parar",
                    "vao parar",
                    "vai as boxes",
                    "vai ao pit",
                    "vai pro box",
                    "foi pro box",
                    "foi as boxes",
                    "foram as boxes",
                    "entrou",
                    "entraram",
                    "paragens",
                    "paradas",
                    "trocou",
                    "trocaram",
                    "parado",
                    "nas boxes",
                    "no box",
                ],
            ],
        )
        .sem(&["parar de", "safety", "acidente"]),
        sobre(
            OthersStop,
            &[
                &["quando"],
                &[
                    "vai parar",
                    "vai as boxes",
                    "vai pro box",
                    "vai entrar nas boxes",
                ],
            ],
        )
        .sem(&["parar de", "safety", "sc", "gente"]),
        sobre(
            Radio,
            &[&[
                "estas ai",
                "tas ai",
                "voce ta ai",
                "voce esta ai",
                "na escuta",
                "me ouve",
            ]],
        ),
        // --- Pedidos, mesmo sem perguntar.
        sobre(
            Report,
            &[&[
                "ponto da situacao",
                "ponto de situacao",
                "resumo da corrida",
                "resumo da situacao",
                "um resumo",
                "qual e a situacao",
                "qual a situacao",
                "situacao da corrida",
                "relatorio",
            ]],
        )
        .sem(&["volta", "pneus", "combustivel", "bateria"])
        .livre(),
    ],
    inteiras: &[
        (
            Question::Other(Report),
            &[
                "como estamos",
                "como e que estamos",
                "como vamos",
                "como e que vamos",
                "como estao as coisas",
                "como vao as coisas",
                "como a gente ta",
                "como e que a gente ta",
                "como a gente esta",
                "como tamo",
                "como isto esta",
                "como e que isto esta",
                "como esta isto",
                "como e que esta isto",
                "como ta isso",
                "como esta a situacao",
                "como e que esta a situacao",
                "como ta a situacao",
                "como tamos",
                "que tal vamos",
            ],
        ),
        (
            Question::Other(Radio),
            &[
                "estas a ouvir",
                "estas me a ouvir",
                "tas a ouvir",
                "tas me a ouvir",
                "ouves",
                "ouviste",
                "consegues ouvir",
                "teste de radio",
                "teste radio",
                "teste do radio",
                "ta ouvindo",
                "voce ta ouvindo",
                "esta ouvindo",
                "voce ouve",
                "voce esta ouvindo",
                "consegue ouvir",
                "radio check",
            ],
        ),
    ],
    curtas: &[
        (
            Question::Other(Brakes),
            &["travoes", "os travoes", "freios", "os freios"],
        ),
        (Question::Other(Engine), &["motor", "o motor"]),
        (
            Question::Other(Report),
            &["estamos bem", "tudo bem", "esta tudo bem", "ta tudo bem"],
        ),
    ],
    enche: &[
        "ok",
        "engenheiro",
        "olha",
        "entao",
        "e",
        "ora",
        "diz",
        "me",
        "diga",
        "agora",
        "ei",
        "epa",
        "ai",
        "mas",
        "favor",
        "quero",
        "queria",
        "saber",
        "pa",
        "cara",
        "ja",
        "eu",
        "mano",
    ],
    negam: &["nao", "nunca", "jamais", "nem", "sem"],
    nao_negam: &["ou nao", "nao vai chover", "nao chove", "pois nao"],
    conversa: &[
        "quem me dera",
        "cala te",
        "cale se",
        "cala a boca",
        "para de falar",
        "deixa de falar",
    ],
    // (Sem "que": "que ritmo!" não pergunta.)
    comeca: &[
        "como", "qual", "quais", "quanto", "quanta", "quantos", "quantas", "quando", "onde",
        "quem", "sera",
    ],
    preposicoes: &["em", "a", "com", "de", "para", "pra", "ate"],
    curva: &["curva"],
    ordinais: &[
        "primeira", "segunda", "terceira", "quarta", "quinta", "sexta", "setima", "oitava", "nona",
        "decima",
    ],
    de: &["do", "da", "dos", "das"],
    faz: &["tem", "esta", "ta", "vai", "leva", "levou", "tomou"],
    meu: &[
        "o",
        "a",
        "os",
        "as",
        "um",
        "uma",
        "meu",
        "meus",
        "minha",
        "minhas",
        "nosso",
        "nossa",
        "este",
        "esta",
        "isto",
        "isso",
        "tudo",
        "que",
        "nao",
        "ja",
        "ainda",
        "tambem",
        "so",
        "la",
        "aqui",
        "me",
        "se",
        "carro",
        "motor",
        "caixa",
        "cambio",
        "asa",
        "asas",
        "bico",
        "fundo",
        "difusor",
        "frente",
        "tras",
        "dianteira",
        "traseira",
        "lado",
        "direita",
        "esquerda",
        "pneu",
        "pneus",
        "travao",
        "travoes",
        "freio",
        "freios",
        "travagem",
        "frenagem",
        "pista",
        "asfalto",
        "corrida",
        "sessao",
        "volta",
        "voltas",
        "curva",
        "setor",
        "setores",
        "jogo",
        "tempo",
        "ritmo",
        "andamento",
        "energia",
        "bateria",
        "ers",
        "overtake",
        "drs",
        "diferencial",
        "reparticao",
        "balanco",
        "setup",
        "acerto",
        "paragem",
        "parada",
        "box",
        "boxes",
        "limites",
        "limite",
        "penalizacao",
        "punicao",
        "momento",
        "temperatura",
        "temperaturas",
        "desgaste",
        "estado",
        "chuva",
        "stint",
        "velocidades",
        "direcao",
        "prova",
        "gente",
        "bem",
        "voce",
        "tu",
        "tal",
    ],
    faz_antes: false,
};
