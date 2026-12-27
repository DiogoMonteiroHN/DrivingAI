# Textos do motor que não são de tempo real (4 línguas)

O motor do engenheiro (`agent/crates/engineer/src/summary.rs`) escreve em **português** o resumo
do fim da sessão, o "resumo até agora", o briefing do desafio e o plano de corrida. Estes textos
não vão para pedaços gravados: vão para a voz da conversa (ElevenLabs nos planos pagos, Windows
no grátis). Desde o #206, com a voz em espanhol ou inglês, ficam por dizer.

Este ficheiro tem esses textos nas 4 línguas, com os mesmos marcadores, para quem ligar a tradução
ao motor (código da Conta A). Escritos pela Conta B a 20/12/2026 e alinhados com o
[glossário](glossario-corrida.md) e com as frases gravadas do plano (`plan.*` nas fontes do
catálogo). A naturalidade em pt-BR, es-ES e en-GB foi revista por um revisor que não é nativo:
falta a revisão por nativos, como no resto das línguas.

## Como ligar (proposta)

- **Esqueleto:** as frases das tabelas abaixo, escolhidas pela língua da voz (`pt-PT`, `pt-BR`,
  `es-ES`, `en-GB`).
- **A língua chega ao motor:** hoje `summary.rs` não recebe a língua e `reads_portuguese_text`
  (`agent/crates/voice/src/lib.rs`) só deixa as vozes PT lerem estas frases. É preciso passar a
  língua da voz a `session_summary`, `challenge_briefing` e `race_plan`, e deixar de calar estas
  frases nas vozes ES/EN.
- **Conselhos de cada curva** ("Duas coisas a melhorar." seguido dos conselhos): o texto PT de cada
  conselho já passa por `speech::pieces`, que devolve ids. O texto de cada id na língua da voz está
  no `manifest.json` da biblioteca carregada: `Library::get(id).text` (`agent/crates/voice/src/lib.rs`).
  Os 4 catálogos têm os mesmos 1200 ids. Basta juntar esses textos, sem traduzir nada à mão. Se um
  conselho não der ids, ou se faltar o `.ogg` de um id (o `Library::load` deixa-o de fora), não se
  diz nessa língua (a mesma regra do #206). **A contagem** ("Uma/Duas/Três coisas a melhorar")
  escolhe-se **depois** de filtrar, para nunca dizer "Duas" e sair só um conselho.
- **Números:** décimas com vírgula em PT/BR/ES ("1,2") e ponto em EN ("1.2"). Tempo de volta:
  ver a última tabela. Os números vão em algarismos, como hoje no original. O glossário prefere
  números por extenso para a voz; se a ElevenLabs ler "16" à brasileira na voz de Portugal, passar
  a extenso com `scripts/voz/numeros.py` como referência.

Marcadores: `{total}` voltas da sessão, `{v}` voltas que contam, `{n}` número da volta,
`{tempo}` tempo de volta dito (última tabela), `{d}` e `{d2}` décimas ditas ("1,2" / "1.2"), `{c}` número
da curva, `{perto}` número de voltas, `{m}` minutos, `{p}` percentagem, `{t}` graus,
`{ideal}` e `{ultima}` números de volta, `{cabeca}`, `{desde}` e `{pneus}` frases das linhas
indicadas.

## Resumo da sessão

| Uso | pt-PT | pt-BR | es-ES | en-GB |
|---|---|---|---|---|
| `{cabeca}` no fim | Sessão terminada | Sessão encerrada | Sesión terminada | Session over |
| `{cabeca}` ao fim de 1 min sem dados | Resumo até agora | Resumo até agora | Resumen hasta ahora | Summary so far |
| voltas, 0 contam | {cabeca}: {total} voltas, nenhuma conta para a melhor volta. | {cabeca}: {total} voltas, nenhuma conta para a melhor volta. | {cabeca}: {total} vueltas, ninguna cuenta para la mejor vuelta. | {cabeca}: {total} laps, none count towards your best lap. |
| voltas, 1 conta | {cabeca}: {total} voltas, 1 conta para a melhor volta. | {cabeca}: {total} voltas, 1 conta para a melhor volta. | {cabeca}: {total} vueltas, 1 cuenta para la mejor vuelta. | {cabeca}: {total} laps, 1 counts towards your best lap. |
| voltas, várias contam | {cabeca}: {total} voltas, {v} contam para a melhor volta. | {cabeca}: {total} voltas, {v} contam para a melhor volta. | {cabeca}: {total} vueltas, {v} cuentan para la mejor vuelta. | {cabeca}: {total} laps, {v} count towards your best lap. |
| "voltas" com `{total}` = 1 | volta | volta | vuelta | lap |
| melhor volta | A tua melhor volta foi a volta {n}: {tempo}. | Sua melhor volta foi a volta {n}: {tempo}. | Tu mejor vuelta ha sido la vuelta {n}: {tempo}. | Your best lap was lap {n}: {tempo}. |
| volta ideal | A volta ideal seria {tempo}: ainda há {d} segundos a ganhar. | A volta ideal seria {tempo}: ainda dá para ganhar {d} segundos. | La vuelta ideal sería {tempo}: aún hay {d} segundos por ganar. | Your ideal lap would be {tempo}: there's still {d} seconds to find. |
| correu bem (melhoria) | Correu bem: melhoraste {d} segundos {desde}. | Foi bem: você melhorou {d} segundos {desde}. | Ha ido bien: has mejorado {d} segundos {desde}. | What went well: you improved by {d} seconds {desde}. |
| `{desde}` com a condição a mudar | desde a primeira volta nestas condições | desde a primeira volta nessas condições | desde la primera vuelta en estas condiciones | since your first lap in these conditions |
| `{desde}` normal | desde a primeira volta que contou | desde a primeira volta que contou | desde la primera vuelta que ha contado | since your first valid lap |
| correu bem (regularidade) | Correu bem: {perto} voltas a menos de meio segundo da tua melhor. | Foi bem: {perto} voltas a menos de meio segundo da sua melhor. | Ha ido bien: {perto} vueltas a menos de medio segundo de tu mejor vuelta. | What went well: {perto} laps within half a second of your best. |
| 1 conselho | Uma coisa a melhorar. | Uma coisa para melhorar. | Una cosa que mejorar. | One thing to work on. |
| 2 conselhos | Duas coisas a melhorar. | Duas coisas para melhorar. | Dos cosas que mejorar. | Two things to work on. |
| 3 conselhos | Três coisas a melhorar. | Três coisas para melhorar. | Tres cosas que mejorar. | Three things to work on. |
| combustível que sobrou na corrida | Sobraram {n} voltas de combustível. Numa corrida igual podes levar menos {m} voltas. | Sobraram {n} voltas de combustível. Numa corrida igual, você pode levar {m} voltas a menos. | Han sobrado {n} vueltas de combustible. En una carrera igual puedes llevar {m} vueltas menos. | You finished with {n} laps of fuel left. For a race like this you can carry {m} laps less. |
| "voltas" com `{m}` = 1 | volta | volta | vuelta | lap |
| metas com menos de 15 % da bateria, no fim de uma corrida | Passaste {n} de {de} metas com menos de 15 % da bateria. | Você passou {n} de {de} vezes na linha com menos de 15 % da bateria. | Pasaste {n} de {de} veces por meta con menos del 15 % de la batería. | You crossed the line with less than 15% battery on {n} of {de} laps. |
| reta onde ficou sem bateria, no fim de uma corrida | Ficaste sem bateria no fim da reta para a curva {n} em {v} voltas. | Você ficou sem bateria no fim da reta para a curva {n} em {v} voltas. | Te quedaste sin batería al final de la recta hacia la curva {n} en {v} vueltas. | You ran out of battery at the end of the straight into Turn {n} on {v} laps. |
| objetivo | Objetivo para a próxima sessão: {tempo}. | Meta para a próxima sessão: {tempo}. | Objetivo para la próxima sesión: {tempo}. | Target for your next session: {tempo}. |

## Briefing do desafio (parado nas boxes)

| Uso | pt-PT | pt-BR | es-ES | en-GB |
|---|---|---|---|---|
| só volta ideal | Desafio nesta pista: a tua volta ideal está {d} segundos abaixo da tua melhor. | Desafio nesta pista: sua volta ideal está {d} segundos abaixo da sua melhor. | Reto en este circuito: tu vuelta ideal está {d} segundos por debajo de tu mejor vuelta. | Challenge at this track: your ideal lap is {d} seconds quicker than your best. |
| só curva | Desafio nesta pista: onde mais perdes é a curva {c}, cerca de {d} segundos por volta. | Desafio nesta pista: onde você mais perde é a curva {c}, cerca de {d} segundos por volta. | Reto en este circuito: donde más pierdes es la curva {c}, unos {d} segundos por vuelta. | Challenge at this track: where you lose most is Turn {c}, about {d} seconds a lap. |
| as duas | Desafio nesta pista: a tua volta ideal está {d} segundos abaixo da tua melhor. Onde mais perdes é a curva {c}, cerca de {d2} segundos por volta. | Desafio nesta pista: sua volta ideal está {d} segundos abaixo da sua melhor. Onde você mais perde é a curva {c}, cerca de {d2} segundos por volta. | Reto en este circuito: tu vuelta ideal está {d} segundos por debajo de tu mejor vuelta. Donde más pierdes es la curva {c}, unos {d2} segundos por vuelta. | Challenge at this track: your ideal lap is {d} seconds quicker than your best. Where you lose most is Turn {c}, about {d2} seconds a lap. |

## Plano de corrida (na grelha, antes dos semáforos)

| Uso | pt-PT | pt-BR | es-ES | en-GB |
|---|---|---|---|---|
| voltas | Plano de corrida: {total} voltas. | Estratégia: {total} voltas. | Plan de carrera: {total} vueltas. | Race plan: {total} laps. |
| janela com limite | Janela de paragem: o ideal é na volta {ideal}, o mais tardar na volta {ultima}. | Janela de parada: o ideal é na volta {ideal}, no máximo na volta {ultima}. | Ventana de parada: lo ideal es en la vuelta {ideal}, como muy tarde en la vuelta {ultima}. | Pit window: ideally lap {ideal}, lap {ultima} at the latest. |
| janela sem limite | Janela de paragem: na volta {ideal}. | Janela de parada: na volta {ideal}. | Ventana de parada: en la vuelta {ideal}. | Pit window: lap {ideal}. |
| começa com chuva | Começamos com chuva: atenção à aderência nas primeiras voltas. | A gente larga com chuva: atenção à aderência nas primeiras voltas. | Salimos con lluvia: cuidado con el agarre en las primeras vueltas. | We start in the wet: watch the grip in the first few laps. |
| chuva prevista | A previsão dá chuva daqui a {m} minutos, {p} por cento. Plano B: se começar a chover, paramos para {pneus}. | A previsão indica chuva daqui a {m} minutos, {p} por cento. Plano B: se começar a chover, a gente para e coloca {pneus}. | La previsión da lluvia dentro de {m} minutos, {p} por ciento. Plan B: si empieza a llover, paramos para poner {pneus}. | The forecast shows rain in {m} minutes, {p} per cent. Plan B: if it starts raining, we box for {pneus}. |
| `{pneus}` chuva fraca | intermédios | intermediários | intermedios | inters |
| `{pneus}` chuva forte | pneus de chuva | pneus de chuva | neumáticos de lluvia | full wets |
| só probabilidade | Há {p} por cento de probabilidade de chuva: se começar, paramos para intermédios. | Há {p} por cento de chance de chuva: se começar, a gente para e coloca intermediários. | Hay un {p} por ciento de probabilidad de lluvia: si empieza, paramos para poner intermedios. | There's a {p} per cent chance of rain: if it starts, we box for inters. |
| sem chuva | Sem chuva prevista. | Sem previsão de chuva. | No se espera lluvia. | No rain forecast. |
| pista quente | Pista quente, {t} graus: poupa os pneus traseiros nas saídas de curva. | Pista quente, {t} graus: economiza os pneus traseiros nas saídas de curva. | Pista caliente, {t} grados: cuida los neumáticos traseros a la salida de las curvas. | Hot track, {t} degrees: look after the rear tyres on corner exits. |
| pista fria | Pista fria, {t} graus: os pneus vão demorar a aquecer, cuidado nas primeiras voltas. | Pista fria, {t} graus: os pneus vão demorar a esquentar, cuidado nas primeiras voltas. | Pista fría, {t} grados: los neumáticos tardarán en calentarse, cuidado en las primeras vueltas. | Cold track, {t} degrees: the tyres will take a while to warm up, careful in the first few laps. |
| pneus novos | Partimos com {pneus} novos. | A gente larga com {pneus} novos. | Salimos con {pneus} nuevos. | We start on new {pneus}. |
| pneus usados | Partimos com {pneus} com {n} voltas. | A gente larga com {pneus} com {n} voltas. | Salimos con {pneus} con {n} vueltas. | We start on {pneus} with {n} laps on them. |
| pneus usados, 1 volta | Partimos com {pneus} com 1 volta. | A gente larga com {pneus} com 1 volta. | Salimos con {pneus} con 1 vuelta. | We start on {pneus} with 1 lap on them. |
| desgaste até à janela | Nos treinos, {os_pneus} gastaram {d} por cento por volta: na volta {n}, a ideal da janela, devem estar perto de {p} por cento. | Nos treinos, {os_pneus} gastaram {d} por cento por volta: na volta {n}, a ideal da janela, devem estar perto de {p} por cento. | En los entrenamientos, {os_pneus} se desgastaron un {d} por ciento por vuelta: en la vuelta {n}, la ideal de la ventana, deberían rondar el {p} por ciento de desgaste. | From our running so far, {os_pneus} were wearing {d} per cent a lap: on lap {n}, the ideal point in the window, they should be around {p} per cent worn. |
| desgaste até ao fim (sem janela) | Nos treinos, {os_pneus} gastaram {d} por cento por volta: no fim da corrida devem estar perto de {p} por cento. | Nos treinos, {os_pneus} gastaram {d} por cento por volta: no fim da corrida devem estar perto de {p} por cento. | En los entrenamientos, {os_pneus} se desgastaron un {d} por ciento por vuelta: al final de la carrera deberían rondar el {p} por ciento de desgaste. | From our running so far, {os_pneus} were wearing {d} per cent a lap: by the end of the race they should be around {p} per cent worn. |
| desgaste chega a 100 | Nos treinos, {os_pneus} gastaram {d} por cento por volta: a esse ritmo chegam aos 100 por cento na volta {n}. | Nos treinos, {os_pneus} gastaram {d} por cento por volta: nesse ritmo chegam a 100 por cento na volta {n}. | En los entrenamientos, {os_pneus} se desgastaron un {d} por ciento por vuelta: a ese ritmo llegan al 100 por ciento en la vuelta {n}. | From our running so far, {os_pneus} were wearing {d} per cent a lap: at that rate they hit 100 per cent on lap {n}. |
| combustível a mais | Combustível: chega para a corrida, com {d} voltas de margem. | Combustível: dá para a corrida, com {d} voltas de folga. | Combustible: suficiente para la carrera, con {d} vueltas de margen. | Fuel: enough for the race, with {d} laps in hand. |
| combustível à justa | Combustível: à justa para a corrida. | Combustível: no limite para a corrida. | Combustible: justo para la carrera. | Fuel: tight for the race. |
| combustível a menos | Combustível: faltam {d} voltas para chegar ao fim: vamos ter de poupar ao longo da corrida. | Combustível: faltam {d} voltas para chegar ao fim: a gente vai ter que economizar durante a corrida. | Combustible: faltan {d} vueltas para llegar al final: tendremos que ahorrar durante la carrera. | Fuel: we're {d} laps short: we'll have to save fuel through the race. |
| `{pneus}` macios | macios | macios | blandos | softs |
| `{pneus}` médios | médios | médios | medios | mediums |
| `{pneus}` duros | duros | duros | duros | hards |
| `{pneus}` intermédios | intermédios | intermediários | intermedios | inters |
| `{pneus}` chuva | pneus de chuva | pneus de chuva | neumáticos de lluvia | full wets |
| `{os_pneus}` macios | os macios | os macios | los blandos | the softs |
| `{os_pneus}` médios | os médios | os médios | los medios | the mediums |
| `{os_pneus}` duros | os duros | os duros | los duros | the hards |
| `{os_pneus}` intermédios | os intermédios | os intermediários | los intermedios | the inters |
| `{os_pneus}` chuva | os pneus de chuva | os pneus de chuva | los neumáticos de lluvia | the full wets |

Pneus e combustível no plano (3.13, pedido pelo A9 a 21/12; regras de quando se dizem
actualizadas pelo A9 depois da revisão do código): `{pneus}` é o composto no plural sem artigo
e `{os_pneus}` o mesmo com artigo (tabelas acima); `{n}` voltas; `{d}` com uma casa decimal
("1,8" em pt/es, "1.8" em en); `{p}` percentagem inteira.
- **Pneus novos/usados:** só se o jogo der o composto (F1 moderno, visual 16/17/18/7/8); com
  mais de 60 voltas de idade não se diz.
- **Desgaste:** só com ≥3 voltas medidas (não precisam de ser seguidas) em treinos ou
  qualificação nesta pista com esse composto; nunca aprendido em corrida.
- **Combustível:** não usa o valor do MFD (`m_fuelRemainingLaps`: não está confirmado se é a
  margem ou as voltas totais). Margem = combustível no depósito na grelha ÷ consumo por volta
  medido nos treinos/qualificação nesta pista − voltas da corrida. Sem ≥3 voltas medidas, não
  se diz nada de combustível. "A mais" com margem ≥ +0,5; "à justa" entre −0,05 e +0,5; "a
  menos" com ≤ −0,05 (uma margem negativa já não se diz "à justa").

Em es/en junta-se "de desgaste"/"worn" a {p} para não soar a percentagem solta; em pt fica como
o A9 escreveu (o contexto "gastaram" já o diz).

## Briefing do desafio semanal (`agent/crates/engineer/src/weekly.rs`, passo 4.9)

Dito parado na garagem ou nas boxes, pela voz da conversa. `{tempo}` e `{lider}` como em "Tempo de volta dito".

| Uso | pt-PT | pt-BR | es-ES | en-GB |
|---|---|---|---|---|
| não entrou no desafio | Esta pista é a do desafio da semana. Entra no desafio no painel para as tuas voltas contarem. | Esta pista é a do desafio da semana. Entre no desafio no painel para suas voltas contarem. | Este circuito es el del desafío de la semana. Únete al desafío en el panel para que tus vueltas cuenten. | This is the weekly challenge track. Join the challenge in the dashboard so your laps count. |
| em primeiro | Desafio da semana: estás em primeiro, com {tempo}. Defende o lugar. | Desafio da semana: você está em primeiro, com {tempo}. Defenda a posição. | Desafío de la semana: vas primero, con {tempo}. Defiende la posición. | Weekly challenge: you're first, with {tempo}. Defend it. |
| noutro lugar | Desafio da semana: estás no lugar {p} de {total}, com {tempo}. O primeiro tem {lider}. | Desafio da semana: você está no lugar {p} de {total}, com {tempo}. O primeiro tem {lider}. | Desafío de la semana: vas en el puesto {p} de {total}, con {tempo}. El primero tiene {lider}. | Weekly challenge: you're in position {p} of {total}, with {tempo}. The leader has {lider}. |
| sem volta, com primeiro | Desafio da semana: ainda não tens volta. O primeiro tem {lider}. | Desafio da semana: você ainda não tem volta. O primeiro tem {lider}. | Desafío de la semana: aún no tienes vuelta. El primero tiene {lider}. | Weekly challenge: you don't have a lap yet. The leader has {lider}. |
| ninguém tem volta | Desafio da semana: ainda ninguém tem volta. Podes ser o primeiro. | Desafio da semana: ninguém tem volta ainda. Você pode ser o primeiro. | Desafío de la semana: todavía nadie tiene vuelta. Puedes ser el primero. | Weekly challenge: nobody has a lap yet. You could be the first. |

Sem ordinais falados ("3.º"): a voz podia lê-los mal; por isso "no lugar {p} de {total}".

## Tempo de volta dito (`{tempo}`)

`{s}` segundos com milésimos ("23,456" / "23.456"), `{min}` minutos.

| Uso | pt-PT | pt-BR | es-ES | en-GB |
|---|---|---|---|---|
| menos de 1 minuto | {s} segundos | {s} segundos | {s} segundos | {s} seconds |
| 1 minuto | 1 minuto e {s} segundos | 1 minuto e {s} segundos | 1 minuto y {s} segundos | 1 minute {s} |
| vários minutos | {min} minutos e {s} segundos | {min} minutos e {s} segundos | {min} minutos y {s} segundos | {min} minutes {s} |

Isto é o que se **escreve** (no ecrã ficam as milésimas). A voz da app diz os tempos por
extenso e às décimas ("um minuto e vinte e três vírgula cinco", "quatro décimas"): faz a troca
`para_voz` (`agent/crates/engineer/src/para_voz.rs`), com os exemplos das 4 línguas em
[`tempos-ditos.json`](tempos-ditos.json). Por causa disso a volta ideal em es-ES usa "hay" e
não "quedan" ("aún hay una décima por ganar"). O servidor
(`supabase/functions/voz/falado.ts`) não muda os tempos que já chegam por extenso; o que lhe
chega em algarismos (o debrief do site) di-lo por palavras com o valor exato, às milésimas.

Nota EN: na rádio britânica diz-se "one minute twenty-three point four" sem "seconds" a seguir
aos minutos. Abaixo de 1 minuto fica "seconds" para não soar a um número solto.

## Programa de treino do dia: travagem, setup A/B e chuva (passo 3.4, Conta A, 21/12/2026)

Frases **gravadas** (como as outras `programa.*` em `agent/voice/catalog/fontes/`), ditas parado nas boxes no início de um treino livre. Só PT-PT; a Conta B traduz e grava nas 4 línguas. Os critérios estão em `supabase/migrations/20261220031000_programas_travagem_ab_chuva.sql`.

| Id | pt-PT | pt-BR | es-ES | en-GB |
|---|---|---|---|---|
| `programa.travagem` | Programa de hoje: calibração da travagem. Escolhe uma curva e trava um pouco mais tarde em cada volta: cinco voltas válidas seguidas, pelo menos dez metros mais tarde no fim. | ⚠️ pendente | ⚠️ pendente | ⚠️ pendente |
| `programa.setup_ab` | Programa de hoje: teste de setup. Três voltas válidas com o teu setup; depois muda só uma coisa, por exemplo um ponto de asa da frente, e faz mais três. | ⚠️ pendente | ⚠️ pendente | ⚠️ pendente |
| `programa.chuva` | Programa de hoje: treino à chuva. Escolhe uma sessão com chuva e faz cinco voltas válidas seguidas com pneus intermédios ou de chuva. | ⚠️ pendente | ⚠️ pendente | ⚠️ pendente |

O id do site e da cloud para o setup A/B é `setupAB`; a frase gravada fica `programa.setup_ab` (o catálogo só usa minúsculas).
