//! As perguntas que um piloto faz numa corrida, em cada língua, e o que cada uma quer saber.
//!
//! Escritas por nós, à secretária, como um piloto dessa língua falaria: não vêm de pilotos nem de gravações, e não
//! provam o que o reconhecimento de voz ouve.

use super::Subject::*;
use super::{Question, VoiceRequest, interpret};
use crate::Lingua::{self, EnGb, EsEs, PtBr, PtPt};
use Question::*;
use VoiceRequest::{Ask, AskOtherCar};

/// O que se quer saber, e as maneiras de o perguntar.
type Perguntas = &'static [(Question, &'static [&'static str])];

/// O conjunto fixo: 102 em português de Portugal e 64 em cada uma das outras línguas. Só muda se uma pergunta
/// passar a querer dizer outra coisa.
const FIXAS: &[(Lingua, Perguntas)] = &[
    (
        PtPt,
        &[
            (
                Fuel,
                &[
                    "Quanto combustível tenho?",
                    "Chega o combustível até ao fim?",
                    "Como estou de gasolina?",
                ],
            ),
            (
                Tyres,
                &[
                    "Como estão os pneus?",
                    "Quanto desgaste têm os pneus?",
                    "Em que estado está o pneu da frente esquerdo?",
                    "Como estão as temperaturas dos pneus?",
                    "Os pneus estão quentes?",
                    "Já tenho os pneus à temperatura certa?",
                ],
            ),
            (
                TyresLast,
                &[
                    "Os pneus aguentam até ao fim?",
                    "Quantas voltas aguentam estes pneus?",
                    "Quanto tempo duram estes pneus?",
                ],
            ),
            (
                Battery,
                &[
                    "Como está a bateria?",
                    "Quanta bateria tenho?",
                    "Tenho energia para atacar?",
                ],
            ),
            (
                GapAhead,
                &[
                    "A quanto está o da frente?",
                    "Estou a aproximar-me do da frente?",
                    "Quem vai à minha frente?",
                ],
            ),
            (
                GapBehind,
                &[
                    "A quanto está o de trás?",
                    "O de trás está a aproximar-se?",
                    "Quem vem atrás de mim?",
                ],
            ),
            (
                LastLap,
                &[
                    "Qual foi o tempo da última volta?",
                    "Quanto fiz na última volta?",
                    "Como foi a minha última volta?",
                ],
            ),
            (
                BestLap,
                &[
                    "Qual é a minha melhor volta?",
                    "Qual foi o meu melhor tempo?",
                    "Em que volta fiz o melhor tempo?",
                ],
            ),
            (
                Race,
                &[
                    "Em que lugar estou?",
                    "Em que posição vou?",
                    "Estou em que lugar?",
                    "Quantas voltas faltam?",
                    "Falta muito para acabar?",
                    "Quantas voltas faltam para o fim?",
                    "Como está a corrida?",
                ],
            ),
            (
                PitWindow,
                &[
                    "Quando é que paro?",
                    "Em que volta paramos?",
                    "Quando é que abre a janela?",
                ],
            ),
            (
                WhereLosing,
                &[
                    "Onde estou a perder tempo?",
                    "Em que curva perco mais tempo?",
                    "Onde é que posso ganhar tempo?",
                ],
            ),
            (
                Other(Pace),
                &[
                    "Como está o meu ritmo?",
                    "Estou a andar bem?",
                    "Estou mais rápido do que o da frente?",
                ],
            ),
            (
                Other(Damage),
                &[
                    "Tenho danos no carro?",
                    "Como está a asa da frente?",
                    "O carro está danificado?",
                    "Como está o carro?",
                    "Está tudo bem com o carro?",
                ],
            ),
            (Other(Engine), &["Como está o motor?"]),
            (
                Other(Rain),
                &[
                    "Vai chover?",
                    "Quando é que chove?",
                    "Como vai estar o tempo?",
                ],
            ),
            (
                Other(Penalties),
                &[
                    "Tenho alguma penalização?",
                    "Quantos segundos de penalização tenho?",
                ],
            ),
            (
                Other(TrackLimits),
                &["Quantos avisos de limites de pista tenho?"],
            ),
            (
                Other(Rejoin),
                &[
                    "Se parar agora, em que lugar saio?",
                    "Onde é que volto à pista se parar?",
                    "Vou sair no trânsito se parar agora?",
                ],
            ),
            (Other(TrackTemp), &["Qual é a temperatura da pista?"]),
            (
                Other(Track),
                &["Como está a pista?", "A pista está a secar?"],
            ),
            (
                Other(Brakes),
                &[
                    "Como estão os travões?",
                    "Os travões estão quentes?",
                    "Qual é a temperatura dos travões?",
                ],
            ),
            (
                Other(FastestLap),
                &[
                    "Quem tem a volta mais rápida?",
                    "Qual é a volta mais rápida da corrida?",
                    "Tenho a volta mais rápida?",
                ],
            ),
            (
                Other(TyresNext),
                &[
                    "Que pneus ponho?",
                    "Que pneus devo pôr na paragem?",
                    "Paro para médios ou duros?",
                ],
            ),
            (
                Other(Sectors),
                &[
                    "Como estou nos setores?",
                    "Em que setor estou a perder?",
                    "Quanto fiz no primeiro setor?",
                ],
            ),
            (
                Other(Report),
                &["Como estamos?", "Faz-me um ponto da situação."],
            ),
            (Other(Corner(Some(1))), &["Onde é que travo na curva um?"]),
            (Other(Corner(None)), &["Onde devo travar?"]),
            (
                Other(Corner(Some(8))),
                &["Posso travar mais tarde na curva oito?"],
            ),
            (
                Other(Corner(Some(4))),
                &[
                    "Em que mudança faço a curva quatro?",
                    "Que mudança uso na curva quatro?",
                    "Faço a curva quatro em segunda ou em terceira?",
                ],
            ),
            (
                Other(BrakeBias),
                &[
                    "Que repartição de travagem uso?",
                    "Passo a travagem para trás?",
                    "Devo mexer na repartição dos travões?",
                ],
            ),
            (
                Other(Differential),
                &[
                    "Que diferencial devo usar?",
                    "Mexo no diferencial?",
                    "Baixo o diferencial?",
                ],
            ),
            (
                Other(WingSetup),
                &[
                    "Preciso de mais asa?",
                    "Mudo a asa da frente na paragem?",
                    "Quanta asa meto na paragem?",
                ],
            ),
            (
                Other(Overtake),
                &["Posso usar o overtake?", "Tenho overtake?"],
            ),
            (Other(EnergyMode), &["Que modo de energia uso?"]),
            (
                Other(StopNow),
                &[
                    "Paro com o Safety Car?",
                    "Compensa parar agora?",
                    "Aproveitamos o Safety Car para parar?",
                ],
            ),
            (
                Other(OthersStop),
                &["O da frente já parou?", "O de trás vai parar?"],
            ),
            (
                Other(NotYet),
                &["Consigo passar o da frente com a paragem?"],
            ),
            (
                Other(Radio),
                &["Estás a ouvir-me?", "Ouves-me?", "Teste de rádio."],
            ),
        ],
    ),
    (
        PtBr,
        &[
            (
                Fuel,
                &[
                    "Quanto combustível eu tenho?",
                    "Dá pra chegar no fim com esse combustível?",
                ],
            ),
            (Tyres, &["Como é que tão os pneus?"]),
            (TyresLast, &["Esses pneus aguentam até o fim?"]),
            (Battery, &["Quanta bateria eu tenho?"]),
            (
                GapAhead,
                &[
                    "Qual a distância pro cara da frente?",
                    "Quem tá na minha frente?",
                ],
            ),
            (GapBehind, &["O de trás tá chegando?"]),
            (LastLap, &["Quanto eu fiz na última volta?"]),
            (BestLap, &["Qual foi a minha melhor volta?"]),
            (Race, &["Quantas voltas faltam?", "Falta muito pra acabar?"]),
            (PitWindow, &["Quando a gente para?"]),
            (WhereLosing, &["Onde eu tô perdendo tempo?"]),
            (
                Other(Pace),
                &[
                    "Como tá meu ritmo?",
                    "Meu ritmo tá bom?",
                    "Tô mais rápido que o cara da frente?",
                ],
            ),
            (
                Other(Damage),
                &[
                    "O carro tá danificado?",
                    "Como tá a asa dianteira?",
                    "Tá tudo certo com o carro?",
                ],
            ),
            (Other(Engine), &["Como tá o motor?"]),
            (
                Other(Rain),
                &[
                    "Vai chover?",
                    "Daqui a quanto tempo chove?",
                    "Tem chuva vindo?",
                ],
            ),
            (
                Other(Penalties),
                &["Tomei punição?", "Quantos segundos de punição eu tenho?"],
            ),
            (
                Other(TrackLimits),
                &[
                    "Quantos avisos de limite de pista eu tenho?",
                    "Já levei quantas advertências?",
                ],
            ),
            (
                Other(Rejoin),
                &[
                    "Se eu parar agora, volto em que posição?",
                    "Onde é que eu volto se eu parar agora?",
                ],
            ),
            (
                Other(TrackTemp),
                &["Qual a temperatura da pista?", "Quantos graus tá a pista?"],
            ),
            (Other(Track), &["A pista tá secando?", "Como tá a pista?"]),
            (
                Other(Brakes),
                &["Como tão os freios?", "Os freios tão quentes?"],
            ),
            (
                Other(FastestLap),
                &[
                    "De quem é a volta mais rápida?",
                    "A volta mais rápida é minha?",
                ],
            ),
            (Other(TyresNow), &["Com que pneu eu tô?"]),
            (
                Other(TyresNext),
                &[
                    "Que pneu eu coloco no box?",
                    "A gente vai de médio ou de duro?",
                ],
            ),
            (
                Other(Sectors),
                &[
                    "Quanto eu fiz no primeiro setor?",
                    "Em qual setor eu tô perdendo?",
                ],
            ),
            (
                Other(Report),
                &["Como é que a gente tá?", "Me dá um resumo da corrida."],
            ),
            (
                Other(Corner(Some(3))),
                &[
                    "Onde eu freio na curva três?",
                    "Que marcha eu uso na curva três?",
                ],
            ),
            (Other(Corner(None)), &["Onde eu tenho que frear?"]),
            (
                Other(BrakeBias),
                &[
                    "Qual é o balanço de freio?",
                    "Jogo o balanço de freio pra trás?",
                ],
            ),
            (
                Other(Differential),
                &["Como tá o diferencial?", "Que diferencial eu uso?"],
            ),
            (
                Other(WingSetup),
                &["Mudo a asa na parada?", "Quanto de asa eu coloco?"],
            ),
            (
                Other(Overtake),
                &["Tenho overtake?", "O overtake tá liberado?"],
            ),
            (Other(EnergyMode), &["Em que modo de energia eu tô?"]),
            (
                Other(StopNow),
                &["Tem Safety Car, a gente para?", "Vale a pena parar agora?"],
            ),
            (
                Other(OthersStop),
                &["O cara da frente já parou?", "O de trás já foi pro box?"],
            ),
            (Other(NotYet), &["Quanto tempo eu perco no box?"]),
            (Other(Radio), &["Tá me ouvindo?", "Teste de rádio."]),
        ],
    ),
    (
        EsEs,
        &[
            (
                Fuel,
                &[
                    "¿Cuánto combustible me queda?",
                    "¿Llego al final con este combustible?",
                ],
            ),
            (Tyres, &["¿Cómo van los neumáticos?"]),
            (TyresLast, &["¿Aguantan los neumáticos hasta el final?"]),
            (Battery, &["¿Cómo voy de batería?"]),
            (
                GapAhead,
                &["¿A cuánto está el de delante?", "¿Quién va delante de mí?"],
            ),
            (GapBehind, &["¿A cuánto tengo al de atrás?"]),
            (LastLap, &["¿Qué tiempo he hecho en la última vuelta?"]),
            (BestLap, &["¿Cuál es mi mejor vuelta?"]),
            (
                Race,
                &["¿Cuántas vueltas quedan?", "¿Queda mucho para el final?"],
            ),
            (PitWindow, &["¿Cuándo paramos?"]),
            (WhereLosing, &["¿Dónde pierdo más tiempo?"]),
            (
                Other(Pace),
                &[
                    "¿Qué tal mi ritmo?",
                    "¿Voy bien de ritmo?",
                    "¿Voy más rápido que el de delante?",
                ],
            ),
            (
                Other(Damage),
                &[
                    "¿Tengo daños en el coche?",
                    "¿Cómo está el alerón delantero?",
                    "¿Está bien el coche?",
                ],
            ),
            (Other(Engine), &["¿Cómo va el motor?"]),
            (
                Other(Rain),
                &[
                    "¿Va a llover?",
                    "¿Cuándo llega la lluvia?",
                    "¿Qué tiempo hace?",
                ],
            ),
            (
                Other(Penalties),
                &[
                    "¿Tengo alguna sanción?",
                    "¿Cuántos segundos de sanción llevo?",
                ],
            ),
            (
                Other(TrackLimits),
                &[
                    "¿Cuántos avisos llevo por límites de pista?",
                    "¿Cómo voy de límites de pista?",
                ],
            ),
            (
                Other(Rejoin),
                &[
                    "Si paro ahora, ¿en qué posición salgo?",
                    "¿Dónde salgo si paro?",
                ],
            ),
            (
                Other(TrackTemp),
                &[
                    "¿Qué temperatura tiene la pista?",
                    "¿A cuántos grados está la pista?",
                ],
            ),
            (
                Other(Track),
                &["¿Cómo está la pista?", "¿Se está secando la pista?"],
            ),
            (
                Other(Brakes),
                &[
                    "¿Cómo están los frenos?",
                    "¿Qué temperatura tienen los frenos?",
                ],
            ),
            (
                Other(FastestLap),
                &[
                    "¿Quién tiene la vuelta rápida?",
                    "¿Tengo yo la vuelta rápida?",
                ],
            ),
            (Other(TyresNow), &["¿Qué neumáticos llevo?"]),
            (
                Other(TyresNext),
                &["¿Qué neumáticos pongo?", "¿Paramos a medios o a duros?"],
            ),
            (
                Other(Sectors),
                &[
                    "¿Cuánto he hecho en el primer sector?",
                    "¿En qué sector pierdo tiempo?",
                ],
            ),
            (
                Other(Report),
                &["¿Cómo vamos?", "Hazme un resumen de la carrera."],
            ),
            (
                Other(Corner(Some(4))),
                &[
                    "¿Dónde freno en la curva cuatro?",
                    "¿Qué marcha uso en la curva cuatro?",
                ],
            ),
            (Other(Corner(None)), &["¿Dónde tengo que frenar?"]),
            (
                Other(BrakeBias),
                &["¿Qué reparto de frenada llevo?", "¿Paso la frenada atrás?"],
            ),
            (
                Other(Differential),
                &["¿Cómo llevo el diferencial?", "¿Toco el diferencial?"],
            ),
            (
                Other(WingSetup),
                &[
                    "¿Cambiamos el alerón en la parada?",
                    "¿Necesito más alerón?",
                ],
            ),
            (
                Other(Overtake),
                &["¿Tengo overtake?", "¿Puedo usar el overtake?"],
            ),
            (Other(EnergyMode), &["¿Qué modo de energía llevo?"]),
            (
                Other(StopNow),
                &[
                    "¿Paramos con el Safety Car?",
                    "¿Merece la pena parar ahora?",
                ],
            ),
            (
                Other(OthersStop),
                &["¿Ha parado ya el de delante?", "¿Va a parar el de detrás?"],
            ),
            (
                Other(NotYet),
                &["¿Puedo adelantar al de delante en la parada?"],
            ),
            (Other(Radio), &["¿Me oyes?", "Prueba de radio."]),
        ],
    ),
    (
        EnGb,
        &[
            (
                Fuel,
                &[
                    "How much fuel have I got?",
                    "Have I got enough fuel to finish?",
                ],
            ),
            (Tyres, &["How are the tyres looking?"]),
            (TyresLast, &["Will these tyres make it to the end?"]),
            (Battery, &["How's my battery?"]),
            (
                GapAhead,
                &["What's the gap to the car ahead?", "Who's ahead of me?"],
            ),
            (GapBehind, &["How far back is the guy behind?"]),
            (LastLap, &["What did I do on that last lap?"]),
            (BestLap, &["What's my best lap?"]),
            (Race, &["How many laps to go?", "What position am I in?"]),
            (PitWindow, &["When are we stopping?"]),
            (WhereLosing, &["Where am I losing time?"]),
            (
                Other(Pace),
                &[
                    "How's my pace?",
                    "Is my pace okay?",
                    "Am I quicker than the car in front?",
                ],
            ),
            (
                Other(Damage),
                &[
                    "Have I got any damage?",
                    "How's the front wing?",
                    "Is the car okay?",
                ],
            ),
            (Other(Engine), &["How's the engine?"]),
            (
                Other(Rain),
                &[
                    "Is it going to rain?",
                    "When's the rain coming?",
                    "What's the weather doing?",
                ],
            ),
            (
                Other(Penalties),
                &[
                    "Have I got a penalty?",
                    "How many seconds of penalties do I have?",
                ],
            ),
            (
                Other(TrackLimits),
                &[
                    "How many track limits warnings have I got?",
                    "How am I on track limits?",
                ],
            ),
            (
                Other(Rejoin),
                &[
                    "Where do I come out if I box now?",
                    "If we stop now, what position do we come out in?",
                ],
            ),
            (
                Other(TrackTemp),
                &["What's the track temperature?", "How hot is the track?"],
            ),
            (Other(Track), &["How's the track?", "Is the track drying?"]),
            (
                Other(Brakes),
                &["How are the brakes?", "What are my brake temps?"],
            ),
            (
                Other(FastestLap),
                &["Who's got the fastest lap?", "Have I got the fastest lap?"],
            ),
            (Other(TyresNow), &["What tyres am I on?"]),
            (
                Other(TyresNext),
                &[
                    "What tyres are we going to?",
                    "Are we going onto the mediums or the hards?",
                ],
            ),
            (
                Other(Sectors),
                &[
                    "What was my first sector?",
                    "Which sector am I losing time in?",
                ],
            ),
            (
                Other(Report),
                &["How are we looking?", "Give me an update."],
            ),
            (
                Other(Corner(Some(9))),
                &[
                    "Where do I brake for turn nine?",
                    "What gear for turn nine?",
                ],
            ),
            (Other(Corner(None)), &["Where should I brake?"]),
            (
                Other(BrakeBias),
                &[
                    "What's my brake bias?",
                    "Should I move the brake bias rearward?",
                ],
            ),
            (
                Other(Differential),
                &["What's my diff setting?", "Should I change the diff?"],
            ),
            (
                Other(WingSetup),
                &[
                    "Are we changing the front wing at the stop?",
                    "Do I need more wing?",
                ],
            ),
            (
                Other(Overtake),
                &["Have I got overtake?", "Can I use overtake?"],
            ),
            (Other(EnergyMode), &["What energy mode am I in?"]),
            (
                Other(StopNow),
                &[
                    "Do we box under the safety car?",
                    "Is it worth stopping now?",
                ],
            ),
            (
                Other(OthersStop),
                &[
                    "Has the car ahead stopped yet?",
                    "Is the guy behind going to pit?",
                ],
            ),
            (Other(NotYet), &["Can I undercut the car ahead?"]),
            (Other(Radio), &["Can you hear me?", "Radio check."]),
        ],
    ),
];

/// Outras maneiras de o dizer, escritas depois das regras e sem olhar para elas: foi com estas que se viu o que
/// faltava.
const MAIS: &[(Lingua, Perguntas)] = &[
    (
        PtPt,
        &[
            (GapAhead, &["Estou a ganhar ao da frente?"]),
            (Race, &["Ainda falta muito?"]),
            (
                Other(Pace),
                &[
                    "O meu ritmo é bom?",
                    "Estou a perder ritmo?",
                    "Que tal vai o ritmo?",
                    "Estou lento?",
                    "Como é que está o meu andamento?",
                    "Estou a manter o ritmo?",
                    "O meu ritmo caiu?",
                ],
            ),
            (
                Other(Damage),
                &[
                    "Parti alguma coisa?",
                    "A asa ficou danificada?",
                    "Que danos é que tenho?",
                    "Está tudo inteiro?",
                    "Há algum dano na asa?",
                    "Tenho a asa partida?",
                    "O carro tem algum problema?",
                    "Quanto dano tenho?",
                ],
            ),
            (
                Other(Engine),
                &[
                    "O motor está bem?",
                    "O motor está a aquecer demais?",
                    "A caixa está boa?",
                ],
            ),
            (
                Other(Rain),
                &[
                    "Vem aí chuva?",
                    "Está a chover?",
                    "Há previsão de chuva?",
                    "Quanto falta para chover?",
                    "A chuva vem quando?",
                    "Vai haver chuva?",
                    "Quando é que começa a chover?",
                    "Ainda vai chover na corrida?",
                    "Qual é a probabilidade de chuva?",
                    "Que tal está o tempo?",
                    "Vem chuva aí?",
                ],
            ),
            (
                Other(Penalties),
                &[
                    "Apanhei alguma penalização?",
                    "Fui penalizado?",
                    "Deram-me alguma penalização?",
                    "Tenho de cumprir alguma penalização?",
                    "De quanto é a penalização?",
                ],
            ),
            (
                Other(TrackLimits),
                &[
                    "Já tenho quantos avisos?",
                    "Quantas vezes já saí dos limites?",
                    "Quantos avisos é que já levo?",
                    "Como estou de limites de pista?",
                    "Estou perto de levar penalização por limites?",
                ],
            ),
            (
                Other(Rejoin),
                &[
                    "Se for às boxes agora, saio em que posição?",
                    "Com que lugar fico depois de parar?",
                    "Saio onde se parar agora?",
                    "Se parar nesta volta, atrás de quem saio?",
                    "Perco quantos lugares se parar?",
                ],
            ),
            (
                Other(TrackTemp),
                &[
                    "A quantos graus está a pista?",
                    "A pista está quente?",
                    "Qual é a temperatura do asfalto?",
                ],
            ),
            (
                Other(Track),
                &[
                    "A pista ainda está molhada?",
                    "Como estão as condições da pista?",
                    "A pista já está seca?",
                ],
            ),
            (
                Other(Brakes),
                &[
                    "Os travões aguentam até ao fim?",
                    "Tenho os travões muito quentes?",
                    "Como vão os travões?",
                    "Estou a sobreaquecer os travões?",
                ],
            ),
            (
                Other(FastestLap),
                &[
                    "A volta mais rápida é de quem?",
                    "Quem fez a volta mais rápida?",
                    "Bati a volta mais rápida?",
                ],
            ),
            (
                Other(TyresNow),
                &[
                    "Que pneus tenho postos?",
                    "Com que pneus estou?",
                    "Que composto tenho?",
                    "Estes pneus têm quantas voltas?",
                ],
            ),
            (
                Other(TyresNext),
                &[
                    "Meto quais, os duros ou os médios?",
                    "Que composto uso a seguir?",
                    "Vamos para que pneus?",
                    "Que pneus vamos montar?",
                ],
            ),
            (
                Other(Sectors),
                &[
                    "Como foram os meus setores?",
                    "Que tempo fiz no segundo setor?",
                    "Perdi tempo em que setor?",
                    "Qual foi o meu melhor setor?",
                ],
            ),
            (
                Other(Report),
                &[
                    "Qual é o ponto de situação?",
                    "Então, como é que vamos?",
                    "Dá-me um resumo.",
                    "Como é que isto está?",
                    "Situação da corrida?",
                ],
            ),
            (
                Other(Corner(Some(5))),
                &[
                    "A que distância travo para a curva cinco?",
                    "Curva cinco, que mudança é?",
                ],
            ),
            (
                Other(BrakeBias),
                &[
                    "Como tenho a repartição da travagem?",
                    "Meto mais travão atrás?",
                    "A quanto tenho a repartição?",
                    "Que repartição tenho?",
                ],
            ),
            (
                Other(Differential),
                &[
                    "Como está o diferencial?",
                    "Subo o diferencial?",
                    "Em quanto está o diferencial?",
                ],
            ),
            (
                Other(WingSetup),
                &[
                    "Que asa tenho?",
                    "Tiro asa na próxima paragem?",
                    "Que asa vou ter na próxima paragem?",
                    "Meto mais asa à frente?",
                ],
            ),
            (
                Other(Overtake),
                &[
                    "O overtake está disponível?",
                    "Já posso usar o overtake?",
                    "Já tenho o overtake?",
                    "Tenho DRS?",
                ],
            ),
            (
                Other(EnergyMode),
                &[
                    "Em que modo de energia vou?",
                    "Estou em que modo de energia?",
                ],
            ),
            (
                Other(StopNow),
                &[
                    "Há Safety Car, paro?",
                    "Vale a pena parar já?",
                    "Com o Safety Car é para parar?",
                    "É boa altura para parar?",
                ],
            ),
            (
                Other(OthersStop),
                &[
                    "Quantas paragens fez o da frente?",
                    "Os outros já pararam?",
                    "Quem é que já parou?",
                    "O da frente vai às boxes?",
                ],
            ),
            (
                Other(Corner(Some(7))),
                &[
                    "Travo onde na curva sete?",
                    "Qual é a mudança para a curva sete?",
                ],
            ),
            (Other(SafetyCar), &["Ainda há Safety Car?"]),
            (
                Other(NotYet),
                &["Quanto perco se for às boxes?", "O undercut funciona?"],
            ),
            (Other(Radio), &["Estás aí?", "Tás-me a ouvir?"]),
        ],
    ),
    (
        PtBr,
        &[
            (
                Other(Pace),
                &[
                    "Eu tô rápido?",
                    "Tô num ritmo bom?",
                    "Meu ritmo caiu?",
                    "Eu tô lento?",
                ],
            ),
            (
                Other(Damage),
                &[
                    "Quebrou alguma coisa no carro?",
                    "A asa quebrou?",
                    "Tem algum dano no carro?",
                    "Como é que tá o carro?",
                    "Machucou a asa?",
                ],
            ),
            (Other(Engine), &["O motor tá bem?"]),
            (
                Other(Rain),
                &[
                    "Vem chuva aí?",
                    "Tá chovendo?",
                    "Qual a previsão do tempo?",
                    "Vai cair chuva?",
                    "Quando começa a chover?",
                    "Como tá o clima?",
                ],
            ),
            (
                Other(Penalties),
                &[
                    "Tô com alguma punição?",
                    "Fui punido?",
                    "Levei alguma punição?",
                    "Tenho que pagar punição?",
                ],
            ),
            (
                Other(TrackLimits),
                &["Quantos avisos eu já tenho?", "Tô com quantos avisos?"],
            ),
            (
                Other(Rejoin),
                &[
                    "Em que posição eu saio se eu for pro box?",
                    "Se a gente parar agora, eu volto onde?",
                    "Perco quantas posições se parar?",
                ],
            ),
            (Other(TrackTemp), &["Qual que é a temperatura do asfalto?"]),
            (Other(Track), &["A pista tá molhada?", "A pista já secou?"]),
            (
                Other(Brakes),
                &[
                    "Qual a temperatura dos freios?",
                    "Tô superaquecendo os freios?",
                ],
            ),
            (
                Other(FastestLap),
                &[
                    "Quem fez a volta mais rápida?",
                    "Eu tenho a volta mais rápida?",
                ],
            ),
            (
                Other(TyresNow),
                &[
                    "Que pneu eu tô usando?",
                    "Que composto eu tô usando?",
                    "Quantas voltas tem esse pneu?",
                ],
            ),
            (
                Other(TyresNext),
                &["Qual pneu a gente vai colocar?", "Vamos colocar qual pneu?"],
            ),
            (
                Other(Sectors),
                &["Como foram meus setores?", "Qual setor eu perdi tempo?"],
            ),
            (
                Other(Report),
                &[
                    "E aí, como a gente tá?",
                    "Como tá a situação?",
                    "Me passa um resumo.",
                ],
            ),
            (
                Other(Corner(Some(7))),
                &[
                    "Em que marcha eu faço a curva sete?",
                    "Dá pra frear mais tarde na curva sete?",
                ],
            ),
            (
                Other(BrakeBias),
                &["Mexo no balanço de freio?", "Quanto tá o balanço de freio?"],
            ),
            (
                Other(Differential),
                &["Mudo o diferencial?", "Tá quanto o diferencial?"],
            ),
            (Other(WingSetup), &["Preciso de mais asa?"]),
            (
                Other(Overtake),
                &[
                    "Posso usar o overtake?",
                    "Já posso abrir o DRS?",
                    "Já liberou o overtake?",
                ],
            ),
            (Other(EnergyMode), &["Qual modo de energia eu uso?"]),
            (
                Other(StopNow),
                &[
                    "Compensa parar com o Safety Car?",
                    "A gente aproveita o Safety Car?",
                    "É hora de parar?",
                ],
            ),
            (
                Other(OthersStop),
                &[
                    "O cara de trás já parou?",
                    "Alguém já parou?",
                    "Os caras da frente já pararam?",
                ],
            ),
            (Other(Corner(Some(2))), &["Qual marcha na curva dois?"]),
            (Other(Radio), &["Você me ouve?", "Tá na escuta?"]),
            (
                Other(SafetyCar),
                &[
                    "Tem Safety Car na pista?",
                    "O Safety Car ainda tá na pista?",
                ],
            ),
        ],
    ),
    (
        EsEs,
        &[
            (
                Other(Pace),
                &[
                    "¿Cómo está mi ritmo?",
                    "¿Estoy yendo rápido?",
                    "¿Estoy siendo lento?",
                    "¿Llevo buen ritmo?",
                ],
            ),
            (
                Other(Damage),
                &[
                    "¿Se ha roto algo?",
                    "¿Está dañado el alerón?",
                    "¿Tengo algún daño?",
                    "¿He roto el alerón?",
                    "¿Le pasa algo al coche?",
                ],
            ),
            (
                Other(Engine),
                &["¿El motor está bien?", "¿Cómo está la caja de cambios?"],
            ),
            (
                Other(Rain),
                &[
                    "¿Está lloviendo?",
                    "¿Se espera lluvia?",
                    "¿Cuánto falta para que llueva?",
                    "¿Va a caer agua?",
                    "¿Lloverá?",
                    "¿Qué dice la previsión?",
                    "¿Viene lluvia?",
                ],
            ),
            (
                Other(Penalties),
                &[
                    "¿Me han sancionado?",
                    "¿Tengo penalización?",
                    "¿Me ha caído alguna sanción?",
                    "¿Tengo que cumplir alguna sanción?",
                ],
            ),
            (
                Other(TrackLimits),
                &[
                    "¿Cuántos avisos tengo?",
                    "¿Cuántas veces me he salido?",
                    "¿Llevo avisos?",
                ],
            ),
            (
                Other(Rejoin),
                &[
                    "¿En qué puesto vuelvo a pista si paro ahora?",
                    "¿Dónde caigo si paro ahora?",
                    "¿Cuántos puestos pierdo si paro?",
                ],
            ),
            (
                Other(TrackTemp),
                &[
                    "¿Cuál es la temperatura de la pista?",
                    "¿Está caliente el asfalto?",
                ],
            ),
            (
                Other(Track),
                &["¿Está mojada la pista?", "¿Está seca ya la pista?"],
            ),
            (
                Other(Brakes),
                &[
                    "¿Están calientes los frenos?",
                    "¿Voy bien de frenos?",
                    "¿Se me están calentando los frenos?",
                ],
            ),
            (
                Other(FastestLap),
                &[
                    "¿De quién es la vuelta rápida?",
                    "¿Quién ha hecho la vuelta más rápida?",
                ],
            ),
            (
                Other(TyresNow),
                &[
                    "¿Con qué neumáticos voy?",
                    "¿Qué compuesto llevo?",
                    "¿Cuántas vueltas tienen estas gomas?",
                ],
            ),
            (
                Other(TyresNext),
                &[
                    "¿Qué goma ponemos en la parada?",
                    "¿Qué ponemos, medios o duros?",
                ],
            ),
            (
                Other(Sectors),
                &[
                    "¿Qué tal mis sectores?",
                    "¿Cómo han ido los sectores?",
                    "¿Dónde pierdo, en qué sector?",
                ],
            ),
            (
                Other(Report),
                &[
                    "¿Cómo va todo?",
                    "Dime cómo vamos.",
                    "¿Cómo va la cosa?",
                    "Ponme al día.",
                ],
            ),
            (
                Other(Corner(Some(10))),
                &[
                    "¿En qué marcha hago la curva diez?",
                    "¿Puedo frenar más tarde en la curva diez?",
                ],
            ),
            (
                Other(BrakeBias),
                &[
                    "¿Cambio el reparto de frenada?",
                    "¿Cuánto reparto de frenada llevo?",
                ],
            ),
            (
                Other(Differential),
                &["¿Qué diferencial uso?", "¿A cuánto llevo el diferencial?"],
            ),
            (
                Other(WingSetup),
                &[
                    "¿Qué alerón llevo?",
                    "¿Cuánto alerón ponemos?",
                    "¿Subo el alerón?",
                ],
            ),
            (
                Other(Overtake),
                &[
                    "¿Está disponible el overtake?",
                    "¿Tengo DRS?",
                    "¿Tengo ya overtake?",
                ],
            ),
            (
                Other(EnergyMode),
                &["¿Qué modo de energía uso?", "¿En qué modo de energía voy?"],
            ),
            (
                Other(StopNow),
                &[
                    "Hay Safety Car, ¿paro?",
                    "¿Aprovechamos el Safety Car?",
                    "¿Es buen momento para parar?",
                ],
            ),
            (
                Other(OthersStop),
                &[
                    "¿Cuántas paradas lleva el de delante?",
                    "¿Quién ha parado ya?",
                    "¿Han parado los de delante?",
                ],
            ),
            (
                Other(Corner(Some(6))),
                &[
                    "¿A qué distancia freno en la curva seis?",
                    "¿La curva seis en qué marcha?",
                ],
            ),
            (Other(NotYet), &["¿Cuánto se pierde en boxes?"]),
            (Other(Radio), &["¿Me recibes?", "¿Estás ahí?"]),
            (
                Other(SafetyCar),
                &["¿Hay Safety Car?", "¿Sigue el Safety Car en pista?"],
            ),
        ],
    ),
    (
        EnGb,
        &[
            (
                Other(Pace),
                &[
                    "Is my pace good enough?",
                    "Am I on the pace?",
                    "Am I going quick enough?",
                    "What's my pace like?",
                    "Am I slow?",
                ],
            ),
            (
                Other(Damage),
                &[
                    "Is anything broken?",
                    "Is the wing damaged?",
                    "Is there anything wrong with the car?",
                    "Did I break the wing?",
                    "How bad is the damage?",
                ],
            ),
            (
                Other(Engine),
                &[
                    "Is the engine alright?",
                    "Are we okay on the engine?",
                    "How's the gearbox?",
                ],
            ),
            (
                Other(Rain),
                &[
                    "Any rain coming?",
                    "Is it raining?",
                    "What's the forecast?",
                    "Will it rain?",
                    "When does it start raining?",
                    "Are we expecting rain?",
                    "How's the weather?",
                    "What's the chance of rain?",
                ],
            ),
            (
                Other(Penalties),
                &[
                    "Do we have any penalties?",
                    "Did I get a penalty?",
                    "Do I have to serve a penalty?",
                ],
            ),
            (
                Other(TrackLimits),
                &[
                    "How many warnings do I have?",
                    "How many strikes am I on?",
                    "How many times have I gone off?",
                    "Am I close to a track limits penalty?",
                ],
            ),
            (
                Other(Rejoin),
                &[
                    "Where will we rejoin if we pit now?",
                    "Where would I come out?",
                    "How many places do I lose if I stop?",
                    "Will I come out in traffic?",
                ],
            ),
            (
                Other(TrackTemp),
                &["What's the track temp?", "What's the track temp at?"],
            ),
            (
                Other(Track),
                &[
                    "Is the track still wet?",
                    "What are the track conditions?",
                    "Is it dry yet?",
                ],
            ),
            (
                Other(Brakes),
                &[
                    "Are the brakes too hot?",
                    "Am I cooking the brakes?",
                    "How are my brake temperatures?",
                ],
            ),
            (
                Other(FastestLap),
                &[
                    "Who has fastest lap?",
                    "Do I have the fastest lap?",
                    "What's the fastest lap?",
                ],
            ),
            (
                Other(TyresNow),
                &[
                    "Which compound am I on?",
                    "What compound am I on?",
                    "How old are these tyres?",
                ],
            ),
            (
                Other(TyresNext),
                &[
                    "Which tyre are we putting on next?",
                    "What are we putting on, mediums or hards?",
                    "What tyre next?",
                ],
            ),
            (
                Other(Sectors),
                &[
                    "How were my sectors?",
                    "How was my middle sector?",
                    "Where am I losing, which sector?",
                ],
            ),
            (
                Other(Report),
                &[
                    "How's it looking?",
                    "What's the situation?",
                    "What's going on out there?",
                    "Talk to me, how are we doing?",
                ],
            ),
            (
                Other(Corner(Some(12))),
                &[
                    "Which gear should I be in for turn twelve?",
                    "Can I brake later into turn twelve?",
                ],
            ),
            (
                Other(BrakeBias),
                &[
                    "What brake bias should I run?",
                    "What's the brake bias on?",
                    "Where's my brake balance?",
                ],
            ),
            (
                Other(Differential),
                &["Where's my diff at?", "What's the diff on?"],
            ),
            (
                Other(WingSetup),
                &[
                    "What front wing do I have?",
                    "How much front wing are we putting on?",
                    "What wing am I running?",
                ],
            ),
            (
                Other(Overtake),
                &[
                    "Is overtake available?",
                    "Do I have overtake?",
                    "Do I have DRS?",
                ],
            ),
            (
                Other(EnergyMode),
                &[
                    "Which energy mode should I use?",
                    "What mode am I in for the battery?",
                ],
            ),
            (
                Other(StopNow),
                &[
                    "Safety car's out, do we box?",
                    "Should we pit under the safety car?",
                    "Is this a good time to pit?",
                ],
            ),
            (
                Other(OthersStop),
                &[
                    "How many stops has the car ahead made?",
                    "Who's stopped?",
                    "Has anyone pitted yet?",
                ],
            ),
            (
                Other(NotYet),
                &[
                    "Am I under investigation?",
                    "Who's leading?",
                    "How much time do we lose in the pits?",
                ],
            ),
            (
                Other(Corner(Some(4))),
                &[
                    "What gear do I need for turn four?",
                    "How deep can I brake into turn four?",
                ],
            ),
            (Other(SafetyCar), &["Is the safety car still out?"]),
            (Other(Radio), &["Do you read me?", "You there?"]),
        ],
    ),
];

/// Conversa, comentários, queixas e ordens com as mesmas palavras: nada disto pergunta.
const NAO_PERGUNTAM: &[(Lingua, &[&str])] = &[
    (
        PtPt,
        &[
            "Vou parar com o Safety Car.",
            "Vou às boxes, o motor está mau.",
            "Há Safety Car, box!",
            "Paro na próxima volta, vai chover.",
            "Vou parar se chover.",
            "Muda para o modo de energia máximo.",
            "A asa da frente está partida.",
            "Os travões estão muito quentes.",
            "A pista está a secar.",
            "Está a chover.",
            "Vai chover daqui a pouco.",
            "Que chuva!",
            "Isto está uma chuvada.",
            "O carro à direita.",
            "Estou a travar na curva quatro.",
            "Travei tarde na curva oito.",
            "O diferencial está muito fechado.",
            "Passei a travagem para trás.",
            "Levei uma penalização.",
            "O da frente já parou.",
            "Que corrida!",
            "Bom ritmo.",
            "Que ritmo, pá.",
            "Sinto o motor fraco.",
            "Mete mais asa.",
            "Baixa o diferencial.",
            "O setor dois foi mau.",
            "A chuva parou.",
            "Estou em modo de energia médio.",
            "Obrigado, engenheiro.",
            "Como o carro foge de traseira.",
            "Quanto custa um carro destes?",
            "Está a chover!",
            "Começou a chover.",
            "Vem aí chuva.",
            "Os travões estão a ferver.",
            "Parti a asa.",
            "Tenho danos no carro.",
            "Apanhei cinco segundos.",
            "Que ritmo!",
            "Que volta, a mais rápida!",
            "Fiz a volta mais rápida!",
            "O motor está a perder potência.",
            "A pista está molhada.",
            "Há Safety Car.",
            "Safety Car, vou às boxes.",
            "O Safety Car saiu.",
            "Entro nas boxes nesta volta.",
            "Vou entrar agora.",
            "Box, box, box.",
            "Paro já.",
            "Fico em pista, vai parar de chover.",
            "Fico mais uma volta por causa da chuva.",
            "Mete pneus de chuva.",
            "Põe médios.",
            "Quero duros na paragem.",
            "Baixa a asa dois cliques.",
            "Mais asa à frente na paragem.",
            "Passa a repartição para trás.",
            "Tira diferencial.",
            "Travei tarde na curva 4.",
            "Falhei a travagem na curva 4.",
            "Usei quarta na curva 4.",
            "O da frente parou.",
            "O da frente vai às boxes.",
            "O de trás já parou.",
            "Usei o Overtake.",
            "Não tenho Overtake.",
            "Não me fales da chuva.",
            "Não me fales dos travões.",
            "Cala-te com as penalizações.",
            "Deixa de falar dos danos.",
            "Porque é que me penalizaram?",
            "Isto é ridículo, que penalização!",
            "Que pista!",
            "Os setores estão todos roxos.",
            "Perdi no segundo setor.",
            "Obrigado.",
            "Percebido.",
            "Modo corrida.",
            "Modo atacar.",
            "Modo poupar pneus.",
            "Repete.",
            "O carro está bom.",
            "O carro está ótimo.",
            "Está tudo bem com o carro.",
            "Estou rápido.",
            "Estou lento hoje.",
            "Fala mais baixo.",
            "Não vai chover.",
            "Já não chove.",
            "Como disse, vou parar.",
            "Se chover, paro.",
            "Se houver Safety Car, paro.",
            "Quanto barulho faz este motor!",
            "Que é isso?",
            "Avisa-me quando chover.",
            "Avisa-me da chuva.",
            "Diz-me se chover.",
            "Fala-me da travagem.",
            "Avisa-me das travagens.",
            "Para de falar.",
            "Estou nas boxes.",
            "Paramos.",
            "Vou às boxes, que pneus ponho?",
            "Vou parar, há Safety Car?",
            "Box, há Safety Car?",
            "Fico em pista, vai chover?",
            "Mais uma volta, vai chover?",
            "Vou parar agora, em que lugar saio?",
            "Vou parar, mudo a asa?",
            "Cancela a paragem, vai chover?",
            "Fico em pista com o Safety Car?",
            "Modo poupar pneus, vai chover?",
            "Cala-te, vai chover?",
            "Que pneus, cala-te",
            "Cala-te com a chuva?",
            "Modo atacar?",
            "Volume mais baixo?",
            "Os travões estão maus, box!",
        ],
    ),
    (
        PtBr,
        &[
            "Vou parar no Safety Car.",
            "Vou pro box, quebrei a asa.",
            "Vou parar se chover.",
            "O freio tá muito quente.",
            "A asa quebrou.",
            "Tomei punição.",
            "A pista tá secando.",
            "Tá chovendo.",
            "Que chuva!",
            "O motor tá fraco.",
            "Coloca mais asa.",
            "Freei tarde na curva três.",
            "Valeu, engenheiro.",
            "O diferencial tá ruim.",
            "O cara da frente já parou.",
            "Que ritmo bom.",
            "Tá chovendo!",
            "Quebrei a asa.",
            "Os freios tão fritando.",
            "Tô rápido hoje.",
            "O carro tá bom demais.",
            "Box agora.",
            "Vou pro box nessa volta.",
            "Entro no box se chover.",
            "Coloca pneu de chuva.",
            "Bota o médio.",
            "Não me fala da chuva.",
            "Que punição ridícula!",
            "O cara da frente parou.",
            "Joga o freio pra trás.",
            "Fico na pista.",
            "Mais uma volta.",
            "Tem Safety Car.",
            "Que carro bom!",
            "Usei o DRS.",
            "Freei tarde na curva 4.",
            "Vou pro box, que pneu coloco?",
            "Box agora, tem Safety Car?",
            "Fico na pista, vai chover?",
        ],
    ),
    (
        EsEs,
        &[
            "Voy a parar con el Safety Car.",
            "Voy a parar si llueve.",
            "Los frenos están muy calientes.",
            "El alerón está roto.",
            "Me han sancionado.",
            "La pista se está secando.",
            "Está lloviendo.",
            "¡Qué lluvia!",
            "El motor va flojo.",
            "Pon más alerón.",
            "He frenado tarde en la curva cuatro.",
            "Gracias, ingeniero.",
            "El diferencial va mal.",
            "El de delante ya ha parado.",
            "Cambia el reparto de frenada.",
            "¡Está lloviendo!",
            "Se ha puesto a llover.",
            "He roto el alerón.",
            "Tengo daños.",
            "Los frenos están ardiendo.",
            "¡Qué ritmo!",
            "La pista está mojada.",
            "Hay Safety Car.",
            "Voy a boxes, hay Safety Car.",
            "Entro en boxes esta vuelta.",
            "Paro ahora.",
            "Me quedo fuera, va a parar de llover.",
            "Una vuelta más.",
            "Pon neumáticos de lluvia.",
            "Pon medios.",
            "Baja el alerón.",
            "Pasa el reparto hacia atrás.",
            "He frenado tarde en la curva 4.",
            "El de delante ha parado.",
            "He usado el Overtake.",
            "No me hables de la lluvia.",
            "No me hables de los frenos.",
            "Cállate con las sanciones.",
            "Avísame cuando llueva.",
            "Si llueve, paro.",
            "El coche va muy bien.",
            "Voy rápido.",
            "Buen ritmo.",
            "Cuando pare, pon medios.",
            "Qué sanción más ridícula.",
            "Donde freno yo no frena nadie.",
            "Me quedo fuera, ¿va a llover?",
            "Box, ¿hay Safety Car?",
            "Voy a parar, ¿cambio el alerón?",
        ],
    ),
    (
        EnGb,
        &[
            "I'm going to stop under the safety car.",
            "I'm coming in, the front wing's broken.",
            "I'll stop if it rains.",
            "The brakes are really hot.",
            "The front wing is broken.",
            "I got a penalty.",
            "The track is drying.",
            "It's raining.",
            "What a race!",
            "The engine feels weak.",
            "Give me more wing.",
            "I braked late into turn nine.",
            "Thanks mate.",
            "The diff is too tight.",
            "The car ahead has stopped.",
            "Move the brake bias rearward.",
            "Good pace.",
            "It's raining!",
            "It's started raining.",
            "I've got damage.",
            "I broke the wing.",
            "The front wing's gone.",
            "The brakes are cooking.",
            "Five second penalty.",
            "What a lap!",
            "What pace!",
            "I've got the fastest lap.",
            "The track's drying.",
            "The track is wet.",
            "Safety car, safety car!",
            "Box, there's a safety car.",
            "I'm staying out, the rain will stop.",
            "One more lap.",
            "I'm boxing this lap.",
            "I'm coming in.",
            "Put the wets on.",
            "Put mediums on.",
            "Take some front wing out.",
            "I braked late at turn four.",
            "I used fourth in turn four.",
            "The guy ahead has pitted.",
            "The car behind stopped.",
            "I used the overtake.",
            "Don't talk to me about the rain.",
            "Stop talking about the brakes.",
            "Shut up about penalties.",
            "Let me know when it rains.",
            "Tell me if it rains.",
            "If it rains, I'll box.",
            "I'll box if it rains.",
            "I'll stop under the safety car.",
            "The car feels good.",
            "I'm quick today.",
            "When I stop, put mediums on.",
            "What a ridiculous penalty.",
            "Why did I get a penalty?",
            "Are you kidding me?",
            "Have a look at the brakes.",
            "Who cares about the penalty.",
            "How annoying is this rain.",
            "Is what it is.",
            "Can you stop talking?",
            "Can you be quiet?",
            "Will do.",
            "Do it.",
            "Have it your way.",
            "Staying out, is it going to rain?",
            "Box, is there a safety car?",
            "I'm coming in, do I have damage?",
            "One more lap, is it going to rain?",
            "Shut up, is it raining?",
        ],
    ),
];

fn todas() -> impl Iterator<Item = (Lingua, Question, &'static str)> {
    FIXAS.iter().chain(MAIS).flat_map(|(l, perguntas)| {
        let perguntas = perguntas.iter();
        perguntas.flat_map(|(q, frases)| frases.iter().map(|f| (*l, *q, *f)))
    })
}

#[test]
fn the_fixed_set_has_not_shrunk() {
    for (l, n) in [(PtPt, 102), (PtBr, 64), (EsEs, 64), (EnGb, 64)] {
        let (_, perguntas) = FIXAS.iter().find(|x| x.0 == l).unwrap();
        assert_eq!(
            perguntas.iter().map(|p| p.1.len()).sum::<usize>(),
            n,
            "{l:?}"
        );
    }
}

/// Nenhuma ouve "Não percebi, podes repetir?", nem a resposta de outra.
#[test]
fn every_question_is_understood_for_what_it_asks() {
    let erradas: Vec<_> = todas()
        .map(|(l, q, f)| (l, f, q, interpret(f, l)))
        .filter(|(_, _, q, r)| *r != Ask(*q))
        .collect();
    assert!(erradas.is_empty(), "{erradas:#?}");
}

/// Cada assunto pergunta-se em todas as línguas.
#[test]
fn every_subject_is_asked_in_every_language() {
    for l in [PtPt, PtBr, EsEs, EnGb] {
        for s in super::Subject::ALL {
            let ha = todas().any(|(m, q, _)| {
                let q = match q {
                    Other(Corner(_)) => Other(Corner(None)),
                    q => q,
                };
                m == l && q == Other(s)
            });
            assert!(ha, "{s:?} em {l:?}");
        }
    }
}

/// Quem mandava uma coisa continua a mandar a mesma, e quem só conversa não ouve uma resposta.
#[test]
fn talk_and_orders_are_not_questions() {
    for (l, frases) in NAO_PERGUNTAM {
        for f in *frases {
            let r = interpret(f, *l);
            assert!(!matches!(r, Ask(_) | AskOtherCar), "{l:?} {f}: {r:?}");
        }
    }
}
