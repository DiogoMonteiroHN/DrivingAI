//! De quem se fala, e o que se manda na mesma frase. Uma revisão independente encontrou estas trocas: "quem foi
//! penalizado?" respondia com as penalizações do piloto, "quem vai parar com o Safety Car?" com "boa altura para
//! parar", e "vou às boxes e que pneus ponho?" deixava cair a paragem.
//!
//! As frases são nossas, escritas à secretária: não vêm de pilotos nem de corridas. Os nomes são os do pelotão da F1.

use super::Subject::*;
use super::{Question, VoiceRequest, interpret};
use crate::Lingua::{self, EnGb, EsEs, PtBr, PtPt};
use Question::*;
use VoiceRequest::{Ask, AskOtherCar, UnsureStop};

/// O que cada uma quer saber. Com as palavras das que se trocavam: "**a minha** melhor volta da corrida" e "a melhor
/// volta da corrida", "quantas voltas **ainda** têm os pneus" e "quantas voltas têm os pneus".
type Perguntas = &'static [(Question, &'static [&'static str])];
const CERTAS: &[(Lingua, Perguntas)] = &[
    (
        PtPt,
        &[
            (
                Other(StopNow),
                &[
                    "Devo parar com o Safety Car?",
                    "Vou parar com o Safety Car?",
                    "É para parar com o Safety Car?",
                    "Entro nas boxes com o Safety Car?",
                    "Compensa ir às boxes com o Safety Car?",
                    "Aproveito o Safety Car?",
                    "Com o Safety Car, paramos?",
                    "Vale a pena parar com o Safety Car?",
                    "Safety Car, box?",
                    "Box com o Safety Car?",
                    "Podemos parar com o Safety Car?",
                    "O Safety Car vai sair, paro?",
                    "Há Safety Car, entro?",
                    "Paro já com o Safety Car?",
                    "Aproveitamos o Safety Car para trocar de pneus?",
                    "Está Safety Car, vou às boxes?",
                    "Achas que devo parar com o Safety Car?",
                    "Com este Safety Car vale a pena parar?",
                    "Parar com o Safety Car compensa?",
                    "Está aí o Safety Car, paramos agora?",
                    "É boa ideia parar com o Safety Car?",
                    "Entro agora com o Safety Car?",
                    "Com o Safety Car lá fora compensa ir às boxes?",
                    "Devíamos parar com o Safety Car?",
                ],
            ),
            (
                Other(OthersStop),
                &[
                    "Quem vai parar com o Safety Car?",
                    "O Hamilton vai parar com o Safety Car?",
                    "Quem está nas boxes com o Safety Car?",
                    "Alguém parou com o Safety Car?",
                    "Os outros vão parar com o Safety Car?",
                    "Quem parou com o Safety Car?",
                    "O da frente vai parar com o Safety Car?",
                    "O da frente entrou nas boxes com o Safety Car?",
                    "O Norris parou com o Safety Car?",
                    "Os outros pararam com o Safety Car?",
                    "O Verstappen já parou com o Safety Car?",
                    "Toda a gente parou com o Safety Car?",
                    "Quem aproveitou o Safety Car para parar?",
                    "Quantos carros pararam com o Safety Car?",
                    "O Hamilton já foi às boxes?",
                    "Quem é que vai entrar com o Safety Car?",
                    "Os da frente pararam com o Safety Car?",
                ],
            ),
            (
                Other(NotYet),
                &[
                    "O Safety Car entra nas boxes nesta volta?",
                    "Quantas voltas faltam para o Safety Car sair?",
                    "Quando é que sai o Safety Car?",
                    "Quando sai o Safety Car?",
                    "O Safety Car sai nesta volta?",
                    "O Safety Car vai às boxes nesta volta?",
                    "O Safety Car vai entrar nas boxes?",
                    "Quando é que o Safety Car vai para as boxes?",
                    "Quando acaba o Safety Car?",
                    "O Safety Car está quase a sair?",
                    "Isso dá penalização?",
                    "Isto dá penalização?",
                    "Vou ser penalizado?",
                    "Vou levar penalização?",
                    "Isso é penalização?",
                    "Vão penalizar-me?",
                    "Vou apanhar penalização por isto?",
                    "Isto vai dar penalização?",
                    "Aquilo dava penalização?",
                    "Achas que vou ser penalizado?",
                    "Se cortar a curva levo penalização?",
                    "Quanto tempo vai ficar o Safety Car?",
                    "O Safety Car vai ficar muito tempo?",
                    "Sabes quando sai o Safety Car?",
                    "O Safety Car vai embora já?",
                    "Achas que isto dá penalização?",
                    "Quantas voltas ainda vai estar o Safety Car?",
                ],
            ),
            (
                Other(SafetyCar),
                &[
                    "O Safety Car já saiu?",
                    "Há Safety Car?",
                    "O Safety Car está em pista?",
                    "Ainda está o Safety Car?",
                    "O Safety Car entrou?",
                    "Ainda há Safety Car em pista?",
                    "O Safety Car já entrou?",
                    "Está Safety Car?",
                ],
            ),
            (
                Other(Penalties),
                &[
                    "Levei penalização por tocar no Hamilton?",
                    "Tenho penalização?",
                    "Penalizaram-me?",
                    "Quantas penalizações tenho?",
                    "Deram-me penalização?",
                    "Já me deram a penalização?",
                    "Há penalização?",
                    "Já fui penalizado?",
                    "A minha penalização é de quantos segundos?",
                    "Quantos segundos de penalização são?",
                    "Tenho penalizações por cumprir?",
                    "A penalização é de cinco segundos?",
                    "Quanto é que tenho de penalização?",
                ],
            ),
            (
                Other(Overtake),
                &[
                    "Tenho Overtake para passar o da frente?",
                    "Tenho DRS para o carro à minha frente?",
                    "Posso usar o DRS?",
                    "O Overtake está disponível?",
                    "Tenho Overtake nesta reta?",
                ],
            ),
            (
                Other(Rejoin),
                &[
                    "Se parar agora, fico à frente do Hamilton?",
                    "Se parar agora, atrás de quem saio?",
                    "Se parar, volto à frente do da frente?",
                    "Se parar agora saio à frente do Verstappen?",
                    "Se eu for às boxes nesta volta, em que lugar saio?",
                    "Se parar agora saio atrás do Verstappen?",
                    "Em que posição volto se parar agora?",
                    "Se paro agora fico atrás do da frente?",
                ],
            ),
            (
                Other(Damage),
                &[
                    "Tenho danos?",
                    "Parti a asa?",
                    "A asa está partida?",
                    "Há danos no carro?",
                    "Tenho danos por ter batido no Hamilton?",
                    "A suspensão tem danos?",
                    "O meu carro tem danos?",
                    "Que danos tenho?",
                    "O carro está muito danificado?",
                    "Tenho a asa da frente partida?",
                    "Ficou alguma coisa danificada?",
                    "Tenho danos depois daquele toque?",
                    "O fundo está danificado?",
                    "O meu carro está bem?",
                    "Estraguei a asa?",
                    "Aquele toque fez danos?",
                    "Como ficou a asa depois do toque?",
                ],
            ),
            (
                BestLap,
                &[
                    "Qual é a minha melhor volta da corrida?",
                    "Qual foi o meu melhor tempo da corrida?",
                    "Qual é a minha melhor volta de todas?",
                    "A minha melhor volta da corrida?",
                    "Qual é a minha volta mais rápida?",
                    "Qual foi a minha volta mais rápida da corrida?",
                    "Qual é o meu tempo mais rápido?",
                    "Qual é a minha melhor volta nesta corrida?",
                    "Qual é o meu melhor tempo?",
                    "Qual foi a minha melhor volta até agora?",
                    "A minha melhor volta da corrida foi qual?",
                    "Qual foi a minha melhor volta da corrida até agora?",
                    "Em que volta fiz a minha melhor volta da corrida?",
                ],
            ),
            (
                Other(FastestLap),
                &[
                    "Qual é a melhor volta da corrida?",
                    "A volta mais rápida é minha?",
                    "Quem fez a melhor volta da corrida?",
                ],
            ),
            (
                Other(TyresNext),
                &[
                    "Que pneus ponho na paragem?",
                    "Que pneus ponho se parar nesta volta?",
                    "Se parar nesta volta que pneus ponho?",
                    "Quando parar, que pneus ponho?",
                ],
            ),
            (Other(Rain), &["E se chover?", "Vai chover até ao fim?"]),
            (
                TyresLast,
                &[
                    "Quantas voltas têm os pneus até ao fim?",
                    "Quantas voltas têm estes pneus ainda?",
                    "Quantas voltas ainda têm estes pneus?",
                    "Quantas voltas de vida têm os pneus?",
                    "Quantas voltas restam a estes pneus?",
                    "Quantas voltas ainda dão estes pneus?",
                    "Quantas voltas me dão ainda estes pneus?",
                    "Quantas voltas mais aguentam estes pneus?",
                    "Quantas voltas de vida ainda têm os pneus?",
                    "Quantas voltas é que ainda têm estes pneus?",
                    "Quantas voltas têm os pneus até o fim da corrida?",
                ],
            ),
            (
                Other(TyresNow),
                &[
                    "Quantas voltas têm estes pneus?",
                    "Quantas voltas já têm estes pneus?",
                    "Quantas voltas já fizeram estes pneus?",
                    "Em que composto estou?",
                ],
            ),
            (
                Other(TrackLimits),
                &[
                    "Quantos avisos tenho?",
                    "Como estou de avisos?",
                    "Tenho avisos de limites?",
                    "Já tenho avisos?",
                    "Que avisos tenho?",
                    "Estou perto da penalização por limites?",
                    "Já levei algum aviso?",
                    "Quantos avisos de pista levo?",
                ],
            ),
            (
                Other(Brakes),
                &[
                    "Os travões estão a aquecer demais?",
                    "Qual é a temperatura dos travões da frente?",
                ],
            ),
            (
                Other(WingSetup),
                &[
                    "Quanta asa devo meter?",
                    "Mudo a asa na paragem?",
                    "Que setup estou a usar no Mónaco?",
                ],
            ),
            (Other(Pace), &["Estou mais rápido do que o Hamilton?"]),
            (
                Other(Sectors),
                &[
                    "Como foi o meu segundo setor?",
                    "Quanto fiz no último setor?",
                ],
            ),
            (Other(EnergyMode), &["Em que modo de energia estou?"]),
            (
                Other(BrakeBias),
                &[
                    "Qual é a minha repartição de travagem?",
                    "Que repartição tenho em Spa?",
                ],
            ),
        ],
    ),
    (
        PtBr,
        &[
            (
                Other(StopNow),
                &[
                    "Paro com o Safety Car?",
                    "Devo parar no Safety Car?",
                    "A gente para no Safety Car?",
                    "Vou pro box com o Safety Car?",
                    "Compensa ir pro box no Safety Car?",
                    "Safety Car, box?",
                    "Aproveito o Safety Car pra parar?",
                    "Vale a pena parar no Safety Car?",
                    "Eu paro nesse Safety Car?",
                    "Tem Safety Car, eu paro?",
                    "Será que eu paro com o Safety Car?",
                    "Dá pra parar com o Safety Car?",
                    "Vamos pro box com o Safety Car?",
                    "Entro no box com o Safety Car?",
                    "Tá com Safety Car, vale a pena parar?",
                ],
            ),
            (
                Other(OthersStop),
                &[
                    "Quem vai parar com o Safety Car?",
                    "Alguém parou no Safety Car?",
                    "O cara da frente vai pro box no Safety Car?",
                    "O Hamilton parou no Safety Car?",
                    "Quem foi pro box no Safety Car?",
                    "Todo mundo parou no Safety Car?",
                    "O Verstappen vai pro box no Safety Car?",
                    "Quantos carros pararam no Safety Car?",
                ],
            ),
            (
                Other(NotYet),
                &[
                    "O Safety Car entra no box nessa volta?",
                    "Quantas voltas faltam pro Safety Car sair?",
                    "Quando o Safety Car sai?",
                    "O Safety Car vai pro box agora?",
                    "Quando acaba o Safety Car?",
                    "Isso dá punição?",
                    "Vou ser punido?",
                    "Vou tomar punição?",
                    "Isso é punição?",
                    "Quanto tempo o Safety Car vai ficar?",
                    "Será que vou ser punido?",
                    "Se tiver Safety Car, eu paro?",
                    "O Safety Car já vai sair?",
                    "O Safety Car vai embora quando?",
                    "Vou levar punição por isso?",
                ],
            ),
            (
                Other(Penalties),
                &[
                    "Eu fui punido?",
                    "Tenho punição?",
                    "Me puniram?",
                    "Já me puniram?",
                    "Tenho alguma punição pra cumprir?",
                ],
            ),
            (
                BestLap,
                &[
                    "Qual é a minha melhor volta da corrida?",
                    "Qual foi meu melhor tempo da corrida?",
                    "Qual é minha volta mais rápida?",
                    "Minha melhor volta da corrida foi qual?",
                    "Qual o meu melhor tempo de volta?",
                ],
            ),
            (
                TyresLast,
                &[
                    "Quantas voltas ainda tem esse pneu?",
                    "Quantas voltas esse pneu ainda tem?",
                    "Quantas voltas tem esse pneu até o fim?",
                    "Quantas voltas ainda dá esse pneu?",
                ],
            ),
            (Other(TyresNow), &[]),
            (
                Other(TrackLimits),
                &[
                    "Quantos avisos eu tenho?",
                    "Tenho aviso de limite de pista?",
                ],
            ),
            (
                Other(Damage),
                &[
                    "Meu carro tá com dano?",
                    "Quanto dano eu tenho?",
                    "Quebrei alguma coisa?",
                    "A asa dianteira tá quebrada?",
                    "Como tá minha asa?",
                    "O carro tá inteiro?",
                ],
            ),
        ],
    ),
    (
        EsEs,
        &[
            (
                Other(StopNow),
                &[
                    "¿Paro con el Safety Car?",
                    "¿Debo parar con el Safety Car?",
                    "¿Entro en boxes con el Safety Car?",
                    "¿Entramos con el Safety Car?",
                    "Safety Car, ¿box?",
                    "¿Compensa parar con el Safety Car?",
                    "¿Aprovecho el Safety Car para parar?",
                    "¿Voy a boxes con el Safety Car?",
                    "¿Merece la pena parar con el Safety Car?",
                    "¿Crees que debo parar con el Safety Car?",
                    "Hay Safety Car, ¿entramos?",
                    "¿Paramos ahora con el Safety Car?",
                    "¿Es buena idea parar con el Safety Car?",
                    "¿Paro ahora que hay Safety Car?",
                    "¿Vale la pena entrar con el Safety Car?",
                ],
            ),
            (
                Other(OthersStop),
                &[
                    "¿Quién va a parar con el Safety Car?",
                    "¿Alguien ha parado con el Safety Car?",
                    "¿Alonso va a parar con el Safety Car?",
                    "¿El de delante va a boxes con el Safety Car?",
                    "¿Quién está en boxes con el Safety Car?",
                    "¿Ha parado Hamilton con el Safety Car?",
                    "¿Quién ha parado con el Safety Car?",
                    "¿Han parado todos con el Safety Car?",
                    "¿Cuántos coches han parado con el Safety Car?",
                    "¿Verstappen paró con el Safety Car?",
                    "¿Quién aprovechó el Safety Car para parar?",
                    "¿Ha entrado alguien en boxes con el Safety Car?",
                    "¿Los de delante han parado con el Safety Car?",
                ],
            ),
            (
                Other(NotYet),
                &[
                    "¿El Safety Car entra en boxes en esta vuelta?",
                    "¿Cuándo entra el Safety Car?",
                    "¿Cuándo se va el Safety Car?",
                    "¿Cuántas vueltas quedan de Safety Car?",
                    "¿El Safety Car se va esta vuelta?",
                    "¿Va a entrar el Safety Car en boxes?",
                    "¿Eso es sanción?",
                    "¿Me van a sancionar?",
                    "¿Eso tiene sanción?",
                    "¿Voy a tener sanción?",
                    "¿Crees que me van a sancionar?",
                    "¿Cuánto tiempo va a estar el Safety Car?",
                    "¿El Safety Car se retira ya?",
                    "Si sale el Safety Car, ¿paro?",
                    "¿Cuándo sale el Safety Car de la pista?",
                    "¿Eso va a ser sanción?",
                ],
            ),
            (
                Other(Penalties),
                &[
                    "¿Tengo sanción?",
                    "¿Tengo alguna penalización?",
                    "¿Hay sanción?",
                    "¿Cuántos segundos de sanción tengo?",
                    "¿Me han puesto alguna sanción?",
                    "¿Me han penalizado?",
                    "¿Tengo sanciones pendientes?",
                ],
            ),
            (
                BestLap,
                &[
                    "¿Cuál es mi mejor vuelta de la carrera?",
                    "¿Cuál es mi mejor tiempo de la carrera?",
                    "¿Cuál ha sido mi vuelta más rápida?",
                    "¿Mi mejor vuelta de la carrera cuál es?",
                    "¿Cuál ha sido mi mejor tiempo?",
                    "¿Cuál fue mi mejor vuelta de la carrera?",
                ],
            ),
            (
                Other(FastestLap),
                &[
                    "¿La vuelta más rápida es mía?",
                    "¿Quién tiene la vuelta más rápida?",
                    "¿Cuál es la mejor vuelta de la carrera?",
                    "¿Tengo la vuelta más rápida?",
                ],
            ),
            (
                Other(Rejoin),
                &[
                    "Si paro ahora en qué posición salgo?",
                    "¿Dónde salgo si paro ahora?",
                    "Si paro ahora, ¿salgo delante de Alonso?",
                ],
            ),
            (
                TyresLast,
                &[
                    "¿Cuántas vueltas tienen todavía estos neumáticos?",
                    "¿Cuántas vueltas les quedan a estos neumáticos?",
                    "¿Cuántas vueltas de vida tienen los neumáticos?",
                    "¿Cuántas vueltas tienen aún los neumáticos?",
                    "¿Cuántas vueltas más tienen estos neumáticos?",
                    "¿Cuántas vueltas les quedan a las gomas?",
                ],
            ),
            (
                Other(TyresNow),
                &[
                    "¿Cuántas vueltas tienen estos neumáticos?",
                    "¿Cuántas vueltas llevan estas gomas?",
                    "¿Con qué compuesto voy?",
                ],
            ),
            (
                Other(TrackLimits),
                &["¿Cómo voy de avisos?", "¿Tengo avisos?"],
            ),
            (
                Other(Damage),
                &[
                    "¿Tengo daños en el alerón?",
                    "¿El alerón delantero está roto?",
                    "¿Mi coche tiene daños?",
                    "¿Hay daños en el fondo?",
                    "¿Qué daños tengo?",
                    "¿Cómo está mi coche?",
                    "¿He roto algo?",
                ],
            ),
        ],
    ),
    (
        EnGb,
        &[
            (
                Other(StopNow),
                &[
                    "Do I stop under the safety car?",
                    "Should I pit under the safety car?",
                    "Are we boxing under the safety car?",
                    "Is it worth pitting under the safety car?",
                    "Safety car, box?",
                    "Box under the safety car?",
                    "Shall we come in under the safety car?",
                    "Do we come in under the safety car?",
                    "Can I pit under the safety car?",
                    "Am I stopping under the safety car?",
                    "Safety car's out, are we stopping?",
                    "Do you want me to box under the safety car?",
                    "Is now a good time to stop with the safety car out?",
                    "Should we come in with the safety car out?",
                    "Are we pitting under this safety car?",
                    "Do we pit with the safety car out?",
                    "Would it be worth boxing under the safety car?",
                ],
            ),
            (
                Other(OthersStop),
                &[
                    "Did Hamilton stop under the safety car?",
                    "Who is pitting under the safety car?",
                    "Has anyone stopped under the safety car?",
                    "Is the car ahead pitting under the safety car?",
                    "Is Hamilton boxing under the safety car?",
                    "Did anyone pit under the safety car?",
                    "Who stopped under the safety car?",
                    "Are the others stopping under the safety car?",
                    "Is Norris going to pit under the safety car?",
                    "Has everyone pitted under the safety car?",
                    "Are they all stopping under the safety car?",
                    "Did the leader pit under the safety car?",
                    "How many cars pitted under the safety car?",
                    "Is anyone pitting with the safety car out?",
                    "Have the leaders stopped under the safety car?",
                ],
            ),
            (
                Other(NotYet),
                &[
                    "Does the safety car come in this lap?",
                    "Is the safety car coming in this lap?",
                    "When does the safety car come in?",
                    "When is the safety car coming in?",
                    "How many laps until the safety car comes in?",
                    "Is the safety car pitting this lap?",
                    "Will the safety car come in this lap?",
                    "When does the safety car end?",
                    "Is that a penalty?",
                    "Will I get a penalty?",
                    "Am I going to get a penalty?",
                    "Is that a penalty for me?",
                    "Will that be a penalty?",
                    "Would that be a penalty?",
                    "Do you think I'll get a penalty?",
                    "How long will the safety car stay out?",
                    "Is the safety car in this lap?",
                    "Will I be penalised for that?",
                    "If there's a safety car, do we box?",
                    "Is the safety car ending?",
                    "When's the safety car going in?",
                    "Is that going to be a penalty?",
                    "How much longer is the safety car out?",
                ],
            ),
            (
                Other(SafetyCar),
                &[
                    "Is there a safety car?",
                    "Is the safety car still on track?",
                ],
            ),
            (
                Other(Penalties),
                &[
                    "Do I have a penalty?",
                    "Was I penalised?",
                    "Any penalties?",
                    "How many penalty seconds do I have?",
                    "Have I been penalised?",
                    "Did they give me a penalty?",
                    "Do I have any penalties to serve?",
                    "Have we got a penalty?",
                    "What penalties do I have?",
                    "Is my penalty five seconds?",
                ],
            ),
            (
                Other(Damage),
                &[
                    "Do I have damage?",
                    "Is the front wing okay?",
                    "Is there any damage?",
                    "Is the suspension damaged?",
                    "Is my front wing broken?",
                    "Any damage to the car?",
                    "Is the floor damaged?",
                    "Have I damaged the wing?",
                    "Did that hit break anything?",
                    "How's my car?",
                ],
            ),
            (
                BestLap,
                &[
                    "What's my best lap of the race?",
                    "What's my best lap overall?",
                    "What's my fastest lap of the race?",
                    "What is my quickest lap?",
                    "What's my best time of the race?",
                    "What was my best lap in this race?",
                    "What's our best lap of the race?",
                    "What's my best lap so far in the race?",
                    "Which was my best lap of the race?",
                ],
            ),
            (
                Other(FastestLap),
                &[
                    "Is the fastest lap mine?",
                    "Who has the best lap of the race?",
                    "What's the best lap overall?",
                ],
            ),
            (
                Other(Rejoin),
                &[
                    "If I box now where do I come out?",
                    "If we stop this lap, what position do we come out in?",
                    "Will I come out ahead of Hamilton if I stop now?",
                    "If we box now do we come out in traffic?",
                ],
            ),
            (
                TyresLast,
                &[
                    "How many laps are left in these tyres?",
                    "How many more laps have these tyres got?",
                    "How many laps do these tyres have left?",
                    "How many laps have these tyres still got in them?",
                    "How many laps are still left in the tyres?",
                ],
            ),
            (Other(TyresNow), &["How many laps are on these tyres?"]),
            (
                Other(TrackLimits),
                &[
                    "Any track limits warnings?",
                    "How many strikes have I got?",
                    "What's my warning count?",
                    "Am I close on track limits?",
                    "How many track limits have I had?",
                ],
            ),
            (
                Other(Sectors),
                &["What were my sectors?", "How was my last sector?"],
            ),
            (Other(BrakeBias), &[]),
        ],
    ),
];

type Frases = &'static [(Lingua, &'static [&'static str])];

/// Do que é de outro carro só se sabe a distância e as paragens: nunca se responde com o que é do piloto.
const DE_OUTRO: Frases = &[
    (
        PtPt,
        &[
            "O carro à minha frente tem danos?",
            "O carro à minha frente tem penalização?",
            "O Verstappen foi penalizado?",
            "Quem foi penalizado?",
            "Quem tem penalização?",
            "Alguém tem penalizações?",
            "Que pneus tem o carro à minha frente?",
            "O Hamilton tem danos?",
            "O Norris apanhou uma penalização?",
            "O Leclerc partiu a asa?",
            "O Piastri ficou com danos?",
            "Quem partiu a asa?",
            "Alguém tem danos?",
            "O carro atrás de mim tem danos?",
            "O que vai à minha frente tem penalização?",
            "Penalizaram o Hamilton?",
            "Os Ferrari têm danos?",
            "Quantos avisos tem o Verstappen?",
            "Que pneus tem o Russell?",
            "Quem tem Overtake?",
            "Quem está com a asa partida?",
            "O Alonso recebeu penalização?",
            "O Hamilton levou penalização?",
            "Quais são os danos do Verstappen?",
            "Qual é o ritmo do Hamilton?",
            "O carro da frente foi penalizado?",
            "Que danos tem o carro que vai à minha frente?",
            "O carro à minha frente tem Overtake?",
            "Que asa usa o Verstappen?",
            "Que diferencial usa o Hamilton?",
            "Quais são os setores do Norris?",
            "Como estão os travões do Hamilton?",
            "Que repartição usa o Leclerc?",
            "O motor do Verstappen está bem?",
            "Qual foi a volta mais rápida do Hamilton?",
            "O Hamilton vai pôr médios ou duros?",
            "Quem apanhou penalização?",
            "O Sainz tem quantos avisos?",
            "Quem é que tem danos?",
            "O carro na minha frente tem danos?",
            "Que pneus usa o carro atrás de mim?",
            "Onde trava o Hamilton na curva 4?",
            "Em que lugar fica o da frente depois de parar?",
            "O Antonelli está com a asa partida?",
            "Sabes se o Hamilton apanhou penalização?",
            "O gajo da frente levou penalização?",
            "Que danos tem o Verstappen?",
            "O meu colega tem penalização?",
            "Alguém foi penalizado?",
            "Onde é que o Hamilton trava para a curva 1?",
            "Em que mudança faz o Verstappen a curva 4?",
            "O Bearman tem a asa danificada?",
            "Alguém levou penalização nesta volta?",
            "Que pneus está a usar o Leclerc?",
            "O Colapinto teve um furo, tem danos?",
            "Quem é que anda de duros?",
            "O carro atrás de mim está com danos?",
        ],
    ),
    (
        PtBr,
        &[
            "O cara na minha frente tomou punição?",
            "O Hamilton foi punido?",
            "O Verstappen quebrou a asa?",
            "Quem foi punido?",
            "Quem tomou punição?",
            "Alguém tem dano?",
            "O carro na minha frente tá com dano?",
            "Que pneu o cara na minha frente tá usando?",
            "O Norris tá com dano?",
            "Puniram o Hamilton?",
            "Que pneu o Leclerc tá usando?",
            "O Alonso recebeu punição?",
            "Quem tá com a asa quebrada?",
            "O Bortoleto tomou punição?",
            "O cara atrás de mim tem dano?",
            "O Russell tá com a asa quebrada?",
            "O Gasly tomou punição?",
            "O Piastri foi punido?",
            "Quem tá com punição?",
            "O carro que tá na minha frente tem DRS?",
            "O Norris tá de pneu macio?",
            "O Bortoleto quebrou o bico?",
            "Alguém tá com dano no carro?",
            "O cara de trás tem punição?",
            "Que pneu o Hamilton colocou?",
            "A Ferrari foi punida?",
            "Quem tá de pneu duro?",
        ],
    ),
    (
        EsEs,
        &[
            "¿Han sancionado a Alonso?",
            "¿Quién tiene sanción?",
            "¿Tiene daños el coche que va delante de mí?",
            "¿Verstappen tiene daños?",
            "¿Quién ha roto el alerón?",
            "¿Alguien tiene sanción?",
            "¿Han penalizado a Hamilton?",
            "¿El coche delante de mí tiene daños?",
            "¿Qué neumáticos lleva Sainz?",
            "¿Qué neumáticos lleva el coche que tengo delante?",
            "¿Le han puesto una sanción a Verstappen?",
            "¿A quién han sancionado?",
            "¿Qué ritmo lleva Hamilton?",
            "¿Los daños de Alonso son graves?",
            "¿Cuántos avisos tiene Norris?",
            "¿Alonso ha sido sancionado?",
            "¿Cómo están los frenos de Hamilton?",
            "¿Cuál es la vuelta más rápida de Alonso?",
            "¿Sainz tiene el alerón roto?",
            "¿Sabes si han sancionado a Verstappen?",
            "¿Han sancionado a alguien?",
            "¿Quién tiene DRS?",
            "¿Qué gomas lleva el que va delante de mí?",
            "¿El coche de detrás tiene daños?",
            "¿Colapinto lleva daños?",
            "¿Le han metido sanción a Hamilton?",
            "¿El que va detrás de mí tiene DRS?",
            "¿Quién lleva duros?",
            "¿Ferrari tiene sanción?",
            "¿Está dañado el coche de Verstappen?",
        ],
    ),
    (
        EnGb,
        &[
            "Was Hamilton penalised?",
            "Who got a penalty?",
            "Do the Ferraris have damage?",
            "Who has a penalty?",
            "Has Verstappen got damage?",
            "Did Norris get a penalty?",
            "Does the car in front of me have damage?",
            "What tyres is Hamilton on?",
            "Is Leclerc's wing broken?",
            "Who has damage?",
            "Has anyone got a penalty?",
            "Did the stewards give Verstappen a penalty?",
            "Is the guy in front of me penalised?",
            "How many warnings does Hamilton have?",
            "What tyres are the Ferraris on?",
            "Did Russell break his wing?",
            "Does anybody have a penalty?",
            "What's Hamilton's fastest lap?",
            "What was Verstappen's fastest lap?",
            "Is there damage on the car behind me?",
            "Were the McLarens penalised?",
            "Has Leclerc broken his front wing?",
            "Do you know if Hamilton got a penalty?",
            "Did they penalise Verstappen?",
            "Has the car in front got damage?",
            "Who's on softs?",
            "Is anyone carrying damage?",
            "Where does Hamilton come out if he stops now?",
            "Where does Hamilton brake for turn 1?",
            "What gear does Verstappen use in turn 4?",
            "Does Colapinto have wing damage?",
            "Did anybody get penalised?",
            "Is the guy behind me on fresh tyres?",
            "Who's running hards?",
            "Is Ferrari under a penalty?",
            "What's Leclerc's damage like?",
        ],
    ),
];

/// Sem a maiúscula não se sabe se é um nome: também não se responde com o que é do piloto.
const TALVEZ_DE_OUTRO: Frases = &[
    (
        PtPt,
        &[
            "o hamilton foi penalizado?",
            "o verstappen apanhou penalização?",
            "penalizaram o hamilton?",
            "os danos do hamilton são graves?",
        ],
    ),
    (
        EsEs,
        &[
            "¿han sancionado a alonso?",
            "¿verstappen tiene daños?",
            "¿los daños de alonso son graves?",
        ],
    ),
    (
        EnGb,
        &[
            "was hamilton penalised?",
            "did norris get a penalty?",
            "has verstappen got damage?",
        ],
    ),
];

/// Mandam e perguntam na mesma frase, com ou sem vírgula, ou põem uma condição à paragem. E perguntam pelos avisos do
/// próprio engenheiro, que não são os de limites de pista. Tudo continua como antes de haver estes assuntos.
const COMO_ANTES: Frases = &[
    (
        PtPt,
        &[
            "Vou às boxes e que pneus ponho?",
            "Box nesta volta e mudo a asa?",
            "Fico em pista e quando é que chove?",
            "Vou parar que pneus ponho?",
            "Modo atacar e tenho overtake?",
            "Cancela a paragem e vai chover?",
            "Vou parar e há Safety Car?",
            "Fico em pista vai chover?",
            "Vou às boxes tenho danos?",
            "Vou parar nesta volta mudo a asa?",
            "Paro nesta volta e que pneus meto?",
            "Mais uma volta e vai chover?",
            "Cala-te e diz-me se vai chover?",
            "Vou parar mas que pneus ponho?",
            "Vou às boxes então que pneus ponho?",
            "Vou parar se chover?",
            "Fico em pista se chover?",
            "Paro se chover?",
            "Modo poupar pneus e como está a pista?",
            "Repete, vai chover?",
            "Vou às boxes como está a pista",
            "Como está a pista e vou às boxes",
            "Vai chover? Vou às boxes.",
            "Que pneus ponho? Vou às boxes.",
            "Como está a pista vou às boxes",
            "Tenho danos, vou às boxes",
            "Fala mais baixo e vai chover?",
            "Quero parar e em que lugar saio?",
            "Vou parar na volta doze e que pneus ponho?",
            "Vou parar agora em que lugar saio?",
            "Vou parar e em que lugar saio?",
            "Já não vou parar e como está o motor?",
            "Como é que desligo os avisos?",
            "Como tiro os avisos?",
            "Como desativo os avisos?",
            "Que avisos me dás?",
            "Como ponho os avisos mais altos?",
            "Que avisos é que tu dás?",
            "Como é que calo os avisos?",
            "Porque é que tenho tantos avisos teus?",
            "Box e como está a asa?",
            "Entro nas boxes nesta volta e que composto meto?",
            "Paro agora e há penalização?",
            "Vou às boxes já que pneus queres que ponha?",
            "Vou parar na próxima e quanta asa meto?",
            "Não paro e vai chover?",
            "Quantas voltas faltam para trocar de pneus?",
            "Quantas voltas ainda faltam para a paragem?",
            "Quantas voltas ainda faltam?",
            "Como é que desativo os avisos de limites?",
            "Como calo os avisos de limites de pista?",
            "Vou entrar nas boxes e tenho danos?",
            "Nesta volta não paro e que tal está a pista?",
            "Quero ir às boxes que pneus tenho?",
            "Fico mais uma volta e há Safety Car?",
            "Passa para modo corrida e tenho Overtake?",
            "Baixa o volume e quantos avisos tenho?",
            "Como é que ponho os avisos mais baixos?",
            "Dá para desligar os avisos?",
            "Quando é que me avisas?",
        ],
    ),
    (
        PtBr,
        &[
            "Vou pro box e que pneu coloco?",
            "Vou pro box que pneu coloco?",
            "Box agora e tem Safety Car?",
            "Fico na pista e vai chover?",
            "Vou pro box tenho dano?",
            "Vou parar se chover?",
            "Como eu desligo os avisos?",
            "Como tiro esses avisos?",
            "Que avisos você dá?",
            "Box e como tá a asa?",
            "Vou parar nessa volta que pneu eu coloco?",
            "Fico na pista e tá chovendo?",
            "Vou pro box e quanto de asa eu mudo?",
            "Modo ataque e tem DRS?",
            "Vou entrar no box agora e que pneu a gente bota?",
            "Mais uma volta e como tão os freios?",
            "Vou pro box agora tá chovendo?",
        ],
    ),
    (
        EsEs,
        &[
            "Voy a boxes ¿qué neumáticos pongo?",
            "Voy a boxes y qué neumáticos pongo?",
            "Me quedo fuera y va a llover?",
            "¿Entro si llueve?",
            "¿Paro si llueve?",
            "Voy a parar ¿cambio el alerón?",
            "Modo atacar ¿tengo overtake?",
            "¿Voy a parar si llueve?",
            "Box esta vuelta y cómo está la pista?",
            "Sí, paro ahora, ¿qué neumáticos pongo?",
            "¿Cómo quito los avisos?",
            "¿Cómo desactivo los avisos?",
            "¿Qué avisos me das?",
            "Box y cómo está el alerón?",
            "Entro en boxes esta vuelta y qué compuesto pongo?",
            "Voy a boxes cómo está la pista?",
            "Me quedo en pista y cuándo va a llover?",
            "Voy a parar en la próxima ¿qué gomas ponemos?",
            "Cancela la parada y va a llover?",
            "¿Cómo apago los avisos?",
            "¿Cuántas vueltas quedan para cambiar neumáticos?",
            "Voy a entrar en boxes y tengo daños?",
            "Sigo en pista y hay Safety Car?",
            "Esta vuelta paro y qué gomas monto?",
        ],
    ),
    (
        EnGb,
        &[
            "Box this lap and how is the track?",
            "I'm coming in do I have damage?",
            "I will box, will it rain?",
            "I will pit, how's the track?",
            "I will box and will it rain?",
            "I will box will it rain?",
            "I'm staying out is it going to rain?",
            "I'm boxing this lap and what tyres are we going onto?",
            "Box box box what tyres are we going onto?",
            "Attack mode and do I have overtake?",
            "One more lap and is it going to rain?",
            "I'll box if it rains?",
            "Do I box if it rains?",
            "How's the track, I'm coming in.",
            "I want box, is it raining?",
            "How do I turn off the warnings?",
            "How do I stop the warnings?",
            "How do I get fewer warnings?",
            "What warnings do you give me?",
            "Can I turn the warnings off?",
            "How do I mute the warnings?",
            "Box and how's the front wing?",
            "Pitting this lap what tyres are we fitting?",
            "I'm coming in this lap and is it raining?",
            "Staying out and when's the rain coming?",
            "Cancel the stop and is there a safety car?",
            "I'm going to box and do I have damage?",
            "How do I switch the warnings off?",
            "Why do I keep getting warnings?",
            "How many laps left until we change tyres?",
            "How do I make the warnings louder?",
            "How many laps left?",
            "I want to box and is it raining?",
            "Coming in and do we change the wing?",
            "We're boxing this lap is there any damage?",
            "I will stop, do I have a penalty?",
            "Not this lap and how's the track?",
            "Can you switch off the warnings?",
            "How do I disable the warnings?",
        ],
    ),
];

/// Contam, e não perguntam.
const NAO_PERGUNTAM: Frases = &[
    (
        PtPt,
        &[
            "O Hamilton levou uma penalização.",
            "O da frente tem a asa partida.",
            "Quem me dera ter Overtake.",
            "Isto dá penalização de certeza.",
            "O Safety Car vai sair.",
            "Alguém partiu a asa.",
        ],
    ),
    (
        PtBr,
        &["O Hamilton tomou punição.", "O Safety Car vai sair agora."],
    ),
    (
        EsEs,
        &[
            "Hamilton tiene una sanción.",
            "El Safety Car se va.",
            "Eso es sanción seguro.",
        ],
    ),
    (
        EnGb,
        &[
            "Hamilton's got a penalty.",
            "The guy ahead has damage.",
            "That's a penalty, surely.",
            "The safety car is coming in.",
            "Safety car in this lap.",
        ],
    ),
];

fn cada(frases: Frases) -> impl Iterator<Item = (Lingua, &'static str)> {
    frases
        .iter()
        .flat_map(|(l, fs)| fs.iter().map(|f| (*l, *f)))
}

/// Nenhuma destas frases pode dar uma destas respostas.
fn nunca(frases: Frases, errada: impl Fn(&VoiceRequest) -> bool) {
    let erradas: Vec<_> = cada(frases)
        .map(|(l, f)| (l, f, interpret(f, l)))
        .filter(|(_, _, r)| errada(r))
        .collect();
    assert!(erradas.is_empty(), "{erradas:#?}");
}

#[test]
fn each_question_gets_its_own_subject() {
    let erradas: Vec<_> = CERTAS
        .iter()
        .flat_map(|(l, qs)| qs.iter().map(move |(q, fs)| (*l, *q, *fs)))
        .flat_map(|(l, q, fs)| fs.iter().map(move |f| (l, f, q, interpret(f, l))))
        .filter(|(_, _, q, r)| *r != Ask(*q))
        .collect();
    assert!(erradas.is_empty(), "{erradas:#?}");
}

#[test]
fn what_belongs_to_another_car_is_never_the_drivers() {
    nunca(DE_OUTRO, |r| *r != AskOtherCar);
    nunca(TALVEZ_DE_OUTRO, |r| matches!(r, Ask(_)));
}

/// Quem quer que seja, e o que quer que se pergunte dele: a lista é o cruzamento das duas.
#[test]
fn nobody_elses_car_answers_for_his() {
    let casos: [(Lingua, &[&str], &[&str]); 4] = [
        (
            PtPt,
            &[
                "O Hamilton",
                "Quem",
                "Alguém",
                "O carro à minha frente",
                "O carro atrás de mim",
                "O da frente",
            ],
            &[
                "tem danos",
                "tem penalização",
                "foi penalizado",
                "partiu a asa",
                "tem DRS",
                "tem avisos",
                "está com a asa partida",
            ],
        ),
        (
            PtBr,
            &[
                "O Hamilton",
                "Quem",
                "Alguém",
                "O cara na minha frente",
                "O carro atrás de mim",
                "O cara da frente",
            ],
            &[
                "tem dano",
                "tomou punição",
                "foi punido",
                "quebrou a asa",
                "tem DRS",
                "tá com a asa quebrada",
            ],
        ),
        (
            EsEs,
            &[
                "Alonso",
                "Quién",
                "Alguien",
                "El coche que va delante de mí",
                "El coche que tengo detrás",
                "El de delante",
            ],
            &[
                "tiene daños",
                "tiene sanción",
                "ha sido sancionado",
                "ha roto el alerón",
                "tiene DRS",
                "tiene avisos",
            ],
        ),
        (
            EnGb,
            &[
                "Hamilton",
                "anyone",
                "the guy in front of me",
                "the car behind me",
                "the car ahead",
            ],
            &[
                "got damage",
                "got a penalty",
                "been penalised",
                "broken the wing",
                "got DRS",
                "got any warnings",
            ],
        ),
    ];
    for (l, quem, o_que) in casos {
        for (q, o) in quem.iter().flat_map(|q| o_que.iter().map(move |o| (q, o))) {
            let t = match l {
                EnGb => format!("Has {q} {o}?"),
                EsEs => format!("¿{q} {o}?"),
                PtPt | PtBr => format!("{q} {o}?"),
            };
            assert_eq!(interpret(&t, l), AskOtherCar, "{l:?} {t}");
        }
    }
}

#[test]
fn an_order_with_a_question_is_not_half_answered() {
    nunca(COMO_ANTES, |r| matches!(r, Ask(Other(_)) | AskOtherCar));
    nunca(NAO_PERGUNTAM, |r| matches!(r, Ask(_) | AskOtherCar));
}

/// O reconhecimento nem sempre escreve a vírgula: cada ordem com cada pergunta, por qualquer ordem, ligadas de todas as
/// maneiras. (De fora ficam as perguntas pelo Safety Car com uma paragem a seguir: "há Safety Car, paro nesta volta?" é
/// uma pergunta só.)
#[test]
fn orders_and_questions_in_any_order_never_lose_the_order() {
    /// Ordens, perguntas, e o que as junta.
    type Caso = (
        Lingua,
        &'static [&'static str],
        &'static [&'static str],
        &'static [&'static str],
    );
    let casos: [Caso; 4] = [
        (
            PtPt,
            &[
                "vou às boxes",
                "box nesta volta",
                "vou parar na próxima volta",
                "fico em pista",
                "mais uma volta",
                "cancela a paragem",
                "modo atacar",
                "cala-te",
                "repete",
            ],
            &[
                "que pneus ponho",
                "tenho danos",
                "vai chover",
                "mudo a asa",
                "como está a pista",
                "em que lugar saio",
                "tenho Overtake",
                "que danos tem o Hamilton",
            ],
            &[" e ", ", ", " ", " mas "],
        ),
        (
            PtBr,
            &[
                "vou pro box",
                "box agora",
                "vou parar nessa volta",
                "fico na pista",
                "cancela a parada",
                "modo ataque",
            ],
            &[
                "que pneu coloco",
                "tenho dano",
                "vai chover",
                "mudo a asa",
                "como tá a pista",
                "tenho punição",
            ],
            &[" e ", ", ", " ", " mas "],
        ),
        (
            EsEs,
            &[
                "voy a boxes",
                "box esta vuelta",
                "voy a parar",
                "me quedo en pista",
                "cancela la parada",
                "modo atacar",
            ],
            &[
                "qué neumáticos pongo",
                "tengo daños",
                "va a llover",
                "cambio el alerón",
                "cómo está la pista",
                "tengo sanción",
            ],
            &[" y ", ", ", " ", " pero "],
        ),
        (
            EnGb,
            &[
                "box this lap",
                "I'm coming in",
                "I'll box this lap",
                "I will box",
                "staying out",
                "cancel the stop",
                "attack mode",
            ],
            &[
                "what tyres are we going onto",
                "do I have damage",
                "is it going to rain",
                "do we change the wing",
                "how's the track",
                "have I got a penalty",
            ],
            &[" and ", ", ", " ", " but "],
        ),
    ];
    for (l, ordens, perguntas, juntas) in casos {
        for (o, p) in ordens
            .iter()
            .flat_map(|o| perguntas.iter().map(move |p| (o, p)))
        {
            for (j, fim) in juntas.iter().flat_map(|j| [(j, "?"), (j, "")]) {
                for t in [format!("{o}{j}{p}{fim}"), format!("{p}{j}{o}{fim}")] {
                    let r = interpret(&t, l);
                    assert!(
                        !matches!(r, Ask(Other(_)) | AskOtherCar),
                        "{l:?} {t}: {r:?}"
                    );
                }
            }
        }
    }
}

/// "I will box" também é como se ouve "I won't box": com uma pergunta atrás continua por esclarecer.
#[test]
fn a_doubt_about_the_stop_stays_a_doubt() {
    for (l, t) in [
        (EnGb, "I will box, will it rain?"),
        (EnGb, "I will box and will it rain?"),
        (EnGb, "I will pit, how's the track?"),
        (EsEs, "¿Entro si llueve?"),
        (EsEs, "¿Paro si llueve?"),
    ] {
        assert_eq!(interpret(t, l), UnsureStop, "{l:?} {t}");
    }
}
