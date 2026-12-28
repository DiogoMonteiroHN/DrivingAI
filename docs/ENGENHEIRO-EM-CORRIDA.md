# Engenheiro útil em corrida: desenho dos passos P0 a P6

Data: 26/12/2026. Feito a partir do código do `main` (#484) e dos dois ramos que entram antes: `passo/clips-ultrapassagens` e `passo/travagem-sem-placas`
(este já traz o dos clips dentro). Os contratos deste documento contam com os dois já no `main`.
Nada foi mudado no repositório e nenhum teste do projeto foi corrido para este desenho. Correu-se uma simulação à parte (secção 5).

**Donde vem cada número** (aparece entre parênteses retos):

- **[código]** já está assim no código
- **[EA]** especificação oficial da telemetria ou guia da EA
- **[sim]** medido numa simulação inventada; serve para comparar regras, não para prometer resultados
- **[calc]** conta feita com as durações reais dos ficheiros gravados
- **[fora]** comunidade ou análise de terceiros; só serve para saber o que procurar
- **[nosso]** escolha nossa, por afinar com corridas reais

---

## 1. Decisões principais

1. **Primeiro uma base comum (P0), partida em duas.** Quase todos os passos precisavam de mexer no árbitro, em `speech.rs` e em `pipeline/src/lib.rs`. Com a base feita,
   cada passo trabalha em ficheiros próprios e ao mesmo tempo que os outros.
2. **A correção da queixa que cala temas não espera por nada.** É um PR pequeno, já.
3. **Em corrida, o conselho de curva por acaso acaba.** Falam as prioridades (P1). Em treino e qualificação fica como hoje.
4. **Máximo de 3 frases por volta** para todos os temas juntos, no nível normal. Segurança, regras e respostas ao piloto não contam.
5. **Em corrida, uma frase só começa se acabar antes da próxima travagem.** Hoje só se vê se o carro está numa curva quando a frase começa.
6. **"Dito" conta quando se ouve**, não quando se cria. O que sai da fila sem se ouvir volta a quem o criou.
7. **Uma curva tem uma só instrução por volta.** Se se mandou poupar combustível ou pneus, os conselhos de ritmo que gastam mais calam-se.
8. **Regra exigente nas prioridades:** 3 das 4 últimas passagens com o mesmo erro, a perder 150 ms ou mais. Fala menos e acerta mais (89 % contra 69 % na simulação).
   Um erro que anda à volta do limite também serve, se as 3 perderam tempo e a curva custa 250 ms ou mais (secção 5). Para pedir outra mudança, não.
9. **Falam já:** prioridades, pedidos por voz, Overtake, modo esquecido, pneus e combustível com contas certas.
   **Ficam em sombra** (mede, guarda no PC, não fala): levantar para recarregar, bateria baixa ou cheia, "modo de energia máximo", asa ativa, bloqueio, patinagem,
   subviragem, repartição, diferencial e asa. "Ficou sem bateria numa reta" também, até a análise das voltas guardadas o confirmar (secção 7).
10. **A paragem nunca parece pedida.** A resposta certa é "Entendido. A paragem pede-se no jogo.". Nunca se responde só "Entendido.".

---

## 2. Orçamento de voz (todos os temas juntos)

Vale **em corrida**: sessão de corrida com qualquer modo menos o de Qualificação. Uma só função, `em_corrida()`, decide isto para tudo o que está neste documento.
Treino em modo Corrida e corrida em modo Qualificação ficam como hoje.

| Nível escolhido pelo piloto | Frases por volta | Curvas | Bateria | Pneus e combustível | Distâncias | Outros |
|---|---|---|---|---|---|---|
| Só o essencial | 1 | 1 | 1 | 1 | 0 | 0 |
| Normal | 3 | 2 | 1 | 1 | 1 | 1 |
| Mais detalhe | 5 | 3 | 1 | 2 | 1 | 1 |

- **Não contam:** segurança (`Critical`), regras, penalizações, chuva e asa partida (`High`), e respostas ao piloto. Nem o que só serve nesse momento e se diz uma vez: "Paramos na volta doze." e "Janela de paragem aberta."
  (a primeira uma vez por janela, a segunda uma por corrida) e "Volta de saída, aquece os pneus." (uma por paragem: o combustível já podia ter gasto a vez do tema na meta).
- **Um só limite.** Em corrida manda este orçamento; `max_corner_calls_per_lap` fica só para treino e qualificação.
- **A última vaga da volta fica para conselhos.** Uma informação que pode esperar (`Low`: distâncias, elogios, leitura de combustível) nunca a gasta.
- **Quem passa à frente:** prioridade da mensagem, depois a mais antiga (regra de hoje).
- **Conta-se uma vez.** Uma frase cortada por um aviso e dita outra vez conta como uma. Uma frase que o piloto corta ao carregar no botão conta como ouvida, a não ser que seja um aviso:
- **Um aviso que o piloto corta ao carregar no botão não foi ouvido:** segurança, regras e o que é importante (`High`) voltam a dizer-se do princípio quando ele acabar de falar, se ainda forem verdade. O que é
  crítico nem se cala. (Fora das regras de corrida fica como sempre.)
- **Primeiro percebe-se o que ele disse.** O que ele cortou só volta depois de reconhecida a frase dele, ou 4 s depois de largar o botão [nosso] (`HEAR_OUT_MS`); os outros avisos não esperam por isso. Se a frase era sobre
  a paragem, o que se lhe dizia dela já não volta (secção 6). Se foi "repete", ouve-a uma vez, e não duas.
- **Só o essencial:** salta-se o anúncio da prioridade e diz-se logo o conselho.
- **Porquê 3:** as frases gravadas duram 1 a 3,9 s [calc]. Três são cerca de 9 s, perto de 10 % de uma volta de 90 s. O número é [nosso].

---

## 3. P0, a base comum

O que o piloto nota: em corrida as frases deixam de invadir a travagem, e a resposta a um pedido sai logo na reta. Mais nada muda.

### Regras

| Regra | Número | Donde vem |
|---|---|---|
| Em corrida, uma frase `Normal` ou `Low` só começa se `duração + 300 ms` for menor do que o tempo até à próxima travagem | 300 ms | [nosso] |
| Um conselho para antes de uma curva acaba 1,5 s antes da travagem dela | 1 500 ms | [nosso] |
| Se o carro vai mais depressa do que a referência (Overtake, boost, reboque) ou se mudaram a pista ou os pneus, a margem sobe | mais 400 ms | [nosso] |
| O conselho antes da curva procura lugar a partir de 600 m (hoje 350 m) | 600 m | [calc]: a 310 km/h, 3,8 s de frase e 1,5 s de margem são 456 m |
| Se a primeira frase da fila não cabe, tenta-se a seguinte | | hoje a primeira tapa as outras |
| Resposta ao piloto: sem os 2,5 s de intervalo, numa reta onde caiba | até 20 s à espera | [código] `MIN_GAP_MS`; 20 s [nosso] |
| Ao fim desses 20 s, a resposta sai na reta mais comprida da volta, mesmo que não caiba inteira | validade 90 s | [nosso]; depois disso fica só no ecrã |

- O tempo até à travagem lê-se na volta de referência do piloto (`tempo(travagem) - tempo(aqui)`), não com a velocidade do momento. Sem referência, fica como hoje.
- **Penalização, chuva e dano (`High`) passam sem esta regra**, como hoje. `Critical` também, sempre.
- Em treino e qualificação a regra não se liga: um conselho de velocidade dura 5 a 6,4 s [calc] e deixava de se ouvir. Conta-se em sombra quantas frases invadem a travagem e
  decide-se depois.
- `speak_in_corners` ligado desliga a regra, como hoje desliga a espera.

### Quem pode falar com carros à volta

Cada texto gravado ganha na tabela uma marca: **não manda nada**, **manda conduzir** (travar, acelerar, mudança, volante, modo de energia) ou **manda levantar o pé**.
A marca vem da tabela, por isso nenhum passo se pode esquecer dela. Julga-se no momento de dizer, não ao criar:

| Marca | Cala-se com carro ao lado | Cala-se com carro atrás a menos de 1 s |
|---|---|---|
| Não manda nada | não | não |
| Manda conduzir | sim | não |
| Manda levantar o pé | sim | sim |

"Trava mais tarde" continua a calar-se também com carro logo à frente (regra do ramo da travagem).

### Ordem em vigor

Um estado comum guarda o que já se mandou fazer e ainda vale. Ganha por esta ordem: **combustível que não chega, pneus, ritmo.**

| Ordem | Começa | Acaba | Efeito nos conselhos de ritmo (P1) |
|---|---|---|---|
| Poupar combustível | quando a frase se ouve | quando se ouve que já chega | Os filtros do modo Poupar combustível: nada de "trava mais tarde" nem de mudança |
| Poupar pneus | quando a frase se ouve (também como resposta, se o engenheiro a ia dar: secção 6) | na paragem, ou quando os pneus passam a ser outros | Os filtros do modo Poupar pneus: nada de "trava mais tarde" nem de "acelera mais cedo" |
| Curvas onde levantar | com a ordem de combustível | com ela | O P1 não fala dessas curvas, e as passagens lá não contam |

**Uma ordem à espera na fila já conta** para o P1: uma frase que a contrariasse saía segundos antes dela. Só passa a estar em vigor quando se ouve.

### Contratos

`engineer/src/speech.rs`
```rust
impl Recorded {
    pub fn new(has: ...) -> Self;                                    // igual
    /// Quanto dura esta frase, na voz e velocidade de agora (ms).
    pub fn with_ms(self, ms: impl Fn(&str) -> Option<u32> + Send + Sync + 'static) -> Self;
    pub fn ms(&self, text: &str) -> u32;                             // sem medida: 65 ms por letra
}
```
`engineer/src/speech/corrida.rs` (novo): **todas** as combinações novas da secção 12 numa só tabela `texto -> (ids, marca)`, com `pieces(text)`, `in_catalog(id)` e
`marca(text) -> Manda`. `speech.rs` ganha uma linha em cada função que já existe. Os outros passos não voltam a tocar em `speech.rs`.
```rust
pub enum Manda { Nada, Conduzir, LevantarOPe }
```
`engineer/src/live.rs`
```rust
impl LiveCoach {
    pub fn ms_until(&self, d: f32, to_m: f32) -> Option<u32>;        // dá a volta à meta se for preciso
    pub fn ms_to_next_brake(&self, d: f32) -> Option<u32>;           // usa braking_zones()
}
pub(crate) fn before_phrase(..); pub(crate) fn to_call(..); pub(crate) fn fair(..);   // só passam a ser visíveis no crate
```
`engineer/src/arbiter.rs`
```rust
/// Onde uma mensagem de curva se pode dizer: de `from_m` em diante, e só enquanto acabar antes de `brake_m`.
pub struct SayWindow { pub from_m: f32, pub brake_m: f32 }
pub struct Message { /* como hoje, com before_m e later_m */ pub window: Option<SayWindow>, pub manda: Manda, pub ms: u32, reply: bool }
impl Message { pub fn within(self, w: SayWindow) -> Self; pub fn reply(self) -> Self; }
pub struct DrivingState { /* como hoje */ pub racing: bool, pub close_behind: bool, pub hurried: bool }     // hurried: margem maior
impl Arbiter {
    pub fn poll_at(&mut self, s: DrivingState, ms_to: &dyn Fn(Option<f32>) -> Option<u32>, prefs: &DriverPrefs) -> Option<Decision>;   // None = próxima travagem
    pub fn poll(&mut self, s: DrivingState, prefs: &DriverPrefs) -> Option<Decision>;    // igual a hoje: chama poll_at sem medidas
    pub fn on_lap(&mut self, n: u8);                                 // passa ao Budget
    pub fn take_unheard(&mut self) -> Vec<Message>;                  // saíram da fila sem se ouvirem (no máximo 32 guardadas)
}
```
- `ms` e `manda` preenchem-se uma vez no `push`; se a velocidade da voz mudar, refazem-se para o que está na fila. Assim `poll` não volta a procurar os pedaços.
- **Duas janelas, sem se misturarem:** `too_late_for` (100 a 400 m) continua a valer só para mensagens com `before_m` e sem `window`, ou seja, o treinador antigo. As que têm
  `window` saem da fila quando já não cabem.
- `take_unheard` cobre o que expirou, o que foi retirado e o que saiu por falta de lugar. Uma mensagem substituída por outra com a mesma chave não conta.

`engineer/src/budget.rs` (novo, puro)
```rust
pub enum Theme { Corner, Energy, TyresFuel, Gaps, Other }            // Theme::of(Topic)
#[derive(Default)] pub struct Budget { lap: u8, said: [u8; 5] }
impl Budget {
    pub fn on_lap(&mut self, n: u8);
    pub fn allows(&self, m: &Message, prefs: &DriverPrefs) -> bool;
    pub fn heard(&mut self, m: &Message);                            // ignora m.is_repeat()
}
```
`engineer/src/orders.rs` (novo, puro)
```rust
#[derive(Default)] pub struct Orders { pub fuel: bool, pub tyres: bool, pub lift: Vec<u8> }
impl Orders {
    pub fn wants(&self, mode: DrivingMode, f: &Finding) -> bool;     // o modo do piloto e as ordens em vigor
    pub fn corner_taken(&self, corner: u8) -> bool;
}
```
`engineer/src/shadow.rs` (novo)
```rust
/// Uma coisa que o engenheiro diria. Vai para um ficheiro no PC, não para a voz.
pub struct ShadowLine { pub lap: u8, pub rule: &'static str, pub corner: Option<u8>, pub values: Vec<(&'static str, f32)>, pub would_say: String }
pub enum Voice { Speaks, Shadow }                                    // cada regra tem uma constante com isto
```
`engineer/src/prefs.rs`: `race_timing: CallTiming`, por omissão antes da curva. O pedido "diz-me à saída" feito em corrida muda este valor, e o conselho passa a sair logo depois
da curva, para a volta seguinte ("Curva oito, trava quinze metros mais cedo."). Assim a resposta "Entendido, digo-te à saída da curva." é verdade.

`pipeline/src/conselheiros.rs` (novo) e quatro ficheiros quase vazios `conselheiros/{prioridades,energia,pneus,aderencia}.rs`
```rust
impl Pipeline {
    pub(crate) fn em_corrida(&self) -> bool;                                     // a única definição
    pub(crate) fn conselheiros_pacote(&mut self, p: &Packet, now_ms: u64);       // depois de tracker.push
    pub(crate) fn conselheiros_progresso(&mut self, now_ms: u64);                // só com LapData, depois de coach.on_progress
    pub(crate) fn conselheiros_volta(&mut self, lap: &Lap, now_ms: u64);         // em lap_closed, depois de coach.on_lap_closed
    pub(crate) fn conselheiros_ouvida(&mut self, m: &Message, now_ms: u64);      // a seguir ao poll; não se chama se m.is_repeat()
    pub(crate) fn conselheiros_por_ouvir(&mut self, m: &Message);                // cada mensagem de take_unheard
    pub(crate) fn conselheiros_ainda_serve(&self, chave: &str) -> Option<bool>;  // None = chave de outro; usada por ja_nao_serve e repetida_mentia
    pub(crate) fn conselheiros_flashback(&mut self, volta: u8, d: f32);          // em undo_until
    pub(crate) fn conselheiros_sessao_nova(&mut self);                           // em new_session
    pub fn take_shadow(&mut self) -> Vec<ShadowLine>;                            // no máximo 256 à espera
}
```
- Cada função chama os conselheiros sempre na mesma ordem. Assim P1, P3, P4 e P5 não tocam em `lib.rs`. Hoje são seis: os quatro ficheiros, a chamada às boxes (`conselheiros/boxes.rs`) e os
  pedidos por voz (`pedidos.rs`).
- **Um conselheiro que rebenta não cala o engenheiro** (`conselheiros/rede.rs`). Cada chamada apanha o erro (`catch_unwind`), como já se fazia nos extras da volta. Desliga-se só esse, até à sessão seguinte: o estado dele, as
  ordens em vigor que deu e as frases dele que esperavam na fila deitam-se fora; os outros, o carro ao lado, as bandeiras e o diretor continuam. Fica uma linha no registo que o "Reportar problema" leva
  (`take_advisor_errors`): que conselheiro foi e o que estava a fazer, nada do piloto.
  - **O que pode ficar a meio.** O conselheiro corre fora do `Pipeline` e recebe-o por `&mut`: o estado dele perde-se inteiro, mas o que já tinha mudado no `Pipeline` fica. Aceita-se porque só lá mexe por chamadas que acabam o
    que começam: uma frase entrou na fila ou não entrou, uma marca de "já dito" pode ficar a mais ou a menos (no pior caso uma frase diz-se uma vez a mais, ou cala-se uma vez), e as ordens refazem-se logo.
  - **Os pedidos por voz** não podem ficar mudos: quem fala ouve "Tens os detalhes no painel.", e o ecrã diz, na língua dele, que os pedidos pararam até à próxima sessão e que uma paragem que tivesse pedido já não se lhe
    lembra: volta a chamá-lo o engenheiro. "Fala menos" e as outras preferências continuam a funcionar. "Fico em pista" também, dito antes ou depois do erro, até à paragem ou à sessão seguinte: sem isso ele não podia calar o engenheiro.
  - "Poupa os pneus" vem do stint, e não do conselheiro dos pneus: se este rebentar, essa ordem continua.
  - **O que um conselheiro lê de outro** também passa pela rede (`Rede::le`): em que volta o engenheiro manda parar, e onde ele perde tempo. Se essa conta rebentar, desliga-se quem a faz, e não quem perguntou.
  - **O que a rede não cobre:** o código comum a todos (o árbitro, as contas da volta, o que junta as respostas) e, dos outros conselheiros, as leituras que são só um valor guardado (por exemplo, a bateria da última volta).
  - Custa 11 ns por chamada, seis chamadas por pacote e mais umas poucas leituras (medido a 28/12/2026 no ambiente de desenvolvimento, e não no PC do piloto).
- `conselheiros_por_ouvir` trata também do que já existe: `CarHealth::unheard`, `TyreWatch`, `RaceFollow`, `Praise` e `Stint` voltam a poder dizer o que não se ouviu.
- O filtro que já existe antes de `coach.on_progress` e em `lap_closed` ganha `&& !self.prioridades_mandam()`. O P0 devolve `false`; o P1 passa a devolver `em_corrida()`.
  O treinador continua a ser chamado, porque é ele que escolhe a referência.
- Guarda-se por pacote o que hoje se lê e se perde: `next_front_wing` (é do pacote de setups, não de cada carro) para o P2.

`app/src/sombra.rs` (novo): `take_shadow` entrega as linhas a um canal com limite; **outra thread** escreve e apaga. Nunca se escreve no disco com o pipeline trancado. JSON, uma
linha de cada vez, na pasta de dados da app. Limites [nosso]: 2 MB por sessão, 20 MB ao todo, apaga os mais antigos. Nunca sai do PC.
Os botões na janela ("Guardar medições para afinar o engenheiro (só neste PC)" e "Apagar") podem vir com o P5.

`app/src/agent.rs`: ao arrancar e ao mudar de língua faz-se uma tabela `id -> duração` a partir da biblioteca; `gravadas()` junta `with_ms`, que soma os pedaços, as pausas e a velocidade.
`gravadas()` conta como "calada" cada pergunta com resposta negativa: as perguntas novas usam uma versão que não conta.

### Divisão do P0

| Parte | O que leva | Depende de |
|---|---|---|
| **P0a, contratos e voz a tempo** | tipos novos, módulos vazios já declarados em `engineer/src/lib.rs`, durações, `poll_at`, respostas, tabela de frases, marcas | os dois ramos no `main` |
| **P0b, ganchos** | `conselheiros.rs`, orçamento, ordem em vigor, `take_unheard`, sombra em ficheiro | P0a |
| **P0c, simulador** | opções novas em `corrida_24/simulador.rs` e o teste da corrida inteira (secção 11) | nada; faz-se ao lado do P0a |

O primeiro ato do P0a é conferir `Message`, `DrivingState` e `poll` no `main` e publicar os tipos. A partir daí as partes puras dos outros passos podem começar.

### Testes
- `pipeline/src/tests/rede.rs`: cada um dos seis a rebentar em cada momento em que é chamado, e a regra das boxes a rebentar enquanto outro a lê. Os avisos (carro ao lado, amarela, vermelha) são os mesmos, na mesma volta; só esse se cala, nada do que mandou continua, e volta na sessão
  seguinte. Nos outros testes a rede não apanha nada: um conselheiro que rebente deita o teste abaixo.
- `corrida_inteira/estragada.rs`: corridas inteiras com pacotes trocados, repetidos, perdidos, cortados e com valores absurdos, e o piloto a falar pelo meio. Nada rebenta.
- Frase de 3,4 s com 3,0 s até à travagem não começa; a de 1,2 s que está atrás na fila começa.
- Um conselho criado a 600 m da travagem ouve-se, e outro criado na reta anterior também. O treinador antigo continua a não falar a mais de 400 m.
- "Entendido." sai no primeiro momento de reta, sem 2,5 s; um carro ao lado continua a passar à frente. Uma resposta comprida sai, o mais tardar, na reta mais comprida.
- Penalização e chuva saem ao mesmo tempo que hoje.
- "Levanta o pé" entra na fila sem ninguém atrás, chega um carro a 0,6 s: não se diz.
- Orçamento: 10 mensagens numa volta dão 3; as 2 críticas e a penalização saem todas; uma `Low` não gasta a última vaga; volta nova recomeça; a cortada e repetida conta uma vez.
- Uma mensagem que expira na fila volta a quem a criou, uma vez, para cada um dos cinco que já existem.
- Treino em modo Corrida e corrida em modo Qualificação: tudo igual a hoje.
- Conselheiros vazios: a corrida de 24 carros diz exatamente o mesmo que antes, tirando as frases que não cabiam.
- Cada chave nova, com Safety Car, boxes e "repete": não diz nada que já não seja verdade.
- Tabela nova: cada id existe no manifesto das 4 línguas, cada texto volta a dar os mesmos ids e todos têm marca.
- Disco lento (escrita que demora 2 s): nenhum aviso se atrasa.

---

## 4. Já, sem esperar pela base

| Trabalho | O que é | Onde |
|---|---|---|
| **A queixa nunca cala um tema** | Secção 6, "Defeito a corrigir": a regra em `prefs.rs` e os temas calados na janela | `engineer/src/prefs.rs`; a janela só depois de os clips entrarem, porque mexem em `app/ui` e `agent.rs` |
| **Análise das voltas guardadas** | Correr as regras da bateria sobre as voltas que já existem e ver 20 a 30 casos à mão (secção 7) | fora do repositório, só leitura |
| **Gravação de 10 minutos** | O gravador já guarda todos os pacotes, também o MotionEx: não precisa de código novo (secção 17) | o piloto |
| **Lote de frases** | Secção 12, depois do sim do Diogo | Conta B, pedido em `EM-CURSO.md` |

---

## 5. P1, prioridades do stint

### O que o piloto ouve

| Situação | Frase (ids) | Quando | Quando se cala |
|---|---|---|---|
| Uma curva custa-lhe tempo de forma repetida **e é a que mais custa** | "Onde perdeste mais tempo foi na curva oito." `summary.lost_most` + `corner.end.8` | Logo a seguir à meta, uma vez por prioridade | Não é a de maior perda; não há onde dizer o que fazer lá; é a primeira curva depois da meta; "só o essencial"; carro perto; amarela, Safety Car, boxes; 2 últimas voltas |
| O que fazer lá | "A seguir, curva oito, acelera a fundo quinze metros mais cedo." `corner.next.8` + `throttle.earlier.15` | Na reta antes, a acabar 1,5 s antes da travagem | Se a frase não couber ou com carro ao lado |
| O mesmo, noutros erros | `corner.next.8` + `brake.earlier.15` ("trava quinze metros mais cedo"), + `gear.do.3` ("faz a curva em terceira"), + `brake.later.15` | Igual | "Mais tarde" tem regras próprias, em baixo |
| Passa devagar a meio da curva | "A seguir, curva oito, leva mais velocidade." `corner.next.8` + `speed.more` | Igual | Sem áudio, este erro não fazia prioridade |
| A reta antes da curva é curta | "Curva oito, trava quinze metros mais cedo." `corner.8` + `brake.earlier.15` | Na reta mais próxima antes dela onde caiba, com **três curvas pelo meio no máximo** e números oficiais | Se não couber em lado nenhum, nem se anuncia: a vez é da curva seguinte |
| Não melhorou, ou só um bocado | Só mais uma vez, com os metros que ainda faltam | Na volta seguinte | Depois disso larga a curva, calado |
| Fez o que se pediu e está igual à melhor passagem dele | "Curva oito, muito bem, igual à referência." `corner.8` + `corner.good` | À saída dessa curva | Nunca diz que piorou. Ainda com o erro que se lhe pediu para corrigir, também não elogia |
| Fez o que se pediu e já perde pouco (menos de 150 ms) | "Boa travagem." `praise.good_braking` se o erro era travar; senão "Isso mesmo." `praise.thats_it` | À saída dessa curva | Igual |
| Uma curva acabou de lhe custar claramente mais do que costuma, **mesmo que não se repita** | "Curva oito: mais três décimas. Travaste tarde." `corner.8` + `delta.plus.3` + `pass.late` | À saída dessa curva | "O que uma curva acabou de custar", em baixo |
| O mesmo, sem se ver uma causa clara | "Curva oito: mais quatro décimas." `corner.8` + `delta.plus.4` (já gravada) | Igual, **só a partir de três décimas** | Igual, e com qualquer ordem de poupar |
| Melhor volta com uma prioridade de travagem aberta | "Boa volta! Mas ainda há tempo na travagem da curva oito." `praise.good_lap` + `praise.more_in_braking` + `corner.end.8` | Na meta, no lugar do elogio simples | Carros perto |

**Acertos depois de duas revisões do código** (onde o resto desta secção for diferente, vale isto):
- **À chuva só "trava mais cedo".** Com a pista a molhar-se, um piloto sem erros passa mais devagar de volta para volta.
- **Sem o estado do carro** (iRacing, ACC e LMU) não há "leva mais velocidade" nem mudança. Nem para quem trava depois do alvo: passa devagar por isso.
- **Não cabe na reta antes:** diz-se à saída dessa curva, para a volta seguinte. "Trava mais tarde" não. Sem haver onde dizer o que fazer, cala-se também o anúncio: saber só a curva não
  ajuda, e gastava uma das duas do stint.
- **Depois de se ouvir a primeira vez**, o alvo volta a contar-se a cada volta que fecha, e a segunda vez pede só o que falta nas passagens feitas desde aí. Quem corrigiu metade não ouve
  outra vez os metros todos, nem ouve "Boa travagem." com o erro ainda feito.
- **Ouviu "leva mais velocidade" (ou a mudança) e na passagem seguinte travou mais de 5 m depois do sítio:** foi por isso que passou devagar, e pedir-lho outra vez era o remédio contrário. Espera-se: se
  na volta a seguir travar no sítio e continuar devagar, diz-se a segunda vez. À saída da curva em que travou tarde também não se pede, nem da primeira vez. À terceira passagem má larga-se, como em baixo.
- **Já se mandou parar nesta volta** ("Última volta da janela: para nesta volta."): não se dá nenhum conselho para a volta seguinte, que é com outros pneus. Os desta volta ainda se dizem.
- **Já não se pode dizer a segunda vez:** se a curva já se ouviu uma vez e o tema se calou, chegou uma ordem de poupar que a proíbe, custa pouco para quem está em ritmo, deixou de
  caber, o pneu escorrega lá, ou correu mal três vezes sem haver ocasião, larga-se e na mesma volta escolhe-se outra. Senão ficava aberta e calava as outras todas. Se a última
  passagem correu bem, fica: ainda pode haver elogio. Um carro perto só numa volta não conta.
- **"Repete"** fora de corrida é o mesmo texto outra vez, também com um carro à frente. Em corrida tira-se o "A seguir", e "mais tarde" não se diz com um carro colado.
- **Já fez o pedido e não ganhou tempo:** não se repete, larga-se calado. Ao julgar se melhorou também se tira a perda comum.
- **Elogio:** duas voltas seguidas, ou três se pelo meio houve uma que não conta (trânsito, anulada). Uma volta anulada nunca se julga. **Conta o que se pediu:** com os pneus a gastarem-se o alvo muda, e quem ainda
  tinha o erro podia parecer igual a ele. Se ainda o tem, não se elogia.
- **O alvo gasta-se com os pneus.** Só se escolhe uma curva se, ao desgaste de agora, o alvo dela ainda servir quando se disser o que fazer lá, na volta seguinte. Quando deixa de servir, antes ou
  depois da primeira vez, procura-se a melhor passagem com pneus como estes que não tenha o erro. Só se larga a curva se não houver nenhuma. Antes, a gastar 4 a 6 % por volta, ouvia-se
  "Onde perdeste mais tempo foi na curva N." e nunca o que fazer lá.
- **Uma passagem muito fora do costume não se julga.** Quem ouviu "trava mais tarde" e logo a seguir passou 6 km/h mais devagar do que em qualquer das passagens de antes, ou perdeu mais de 1 s (e o dobro do costume), teve outro
  problema: não se lhe pede outra vez por causa dela [nosso]. Com "trava mais cedo" conta na mesma, porque é mais uma razão para o pedir; e passar ainda mais devagar conta para quem se pediu mais velocidade.
- **O anúncio espera pelo estado do carro da volta nova**, meio segundo no máximo: é com ele que nasce uma ordem de poupar. Se essa ordem, em vigor ou na fila, calava o conselho dessa curva, cala-se também o anúncio.
- **Em ritmo**, o mínimo sobe de 150 para 200 ms.
- **"Cuidado com a traseira na saída das curvas lentas"** é uma ordem até à paragem, como "Poupa os pneus".
- **"Boa volta! Mas…"** segue as regras dos conselhos (ordens, 2 últimas voltas, Safety Car, amarela, boxes, carro perto). Se já não se pode pedir, fica "Boa volta!".
  Como já diz a curva, cala o anúncio dela, na fila ou ainda à espera do estado do carro: na mesma volta ouve-se só o elogio e o conselho.
- **Um aviso de segurança, regras ou chuva corta** uma frase que podia esperar. Com um carro lento ou parado à frente não se diz "trava mais tarde".
- **As travagens são também as dele:** a zona calada começa onde ele trava ou onde a referência trava, o que vier primeiro. Quando o tempo muda e ainda não há referência, servem as de antes, com mais folga.

As frases de velocidade que já existem (`speed.carry.N` + `speed.insteadof.N`) duram 5 a 6,4 s [calc]: não cabem antes de uma curva em corrida.

### Regras e números

| Regra | Número | Donde vem |
|---|---|---|
| Contam as 4 últimas passagens limpas nessa curva, dentro das últimas 6 voltas | 4 em 6 | [sim] |
| **Prova forte:** o mesmo erro em pelo menos | 3 das 4 | [sim] |
| Perda mediana mínima, com a prova forte | 150 ms | [sim], igual ao `min_loss_ms` de corrida [código] |
| **Prova no conjunto:** 3 das 4 perderam tempo, e o erro vê-se ao meio delas e em pelo menos | 2 | [sim] |
| Perda mediana mínima, com a prova no conjunto | 250 ms | [sim] |
| Outra mudança de caixa | só com a prova forte: uma mudança não tem meio | [nosso] |
| Dois erros na mesma curva | primeiro o da prova forte; entre iguais, a travagem, depois a velocidade, o acelerador e a mudança | [nosso] |
| Quando não se sabe onde andam os outros carros | 4 das 5, dentro de 7 voltas, para todos os erros | [sim] |
| Passagem com erro | 60 ms ou mais perdidos | [nosso] |
| Prioridades por stint | 2, uma de cada vez | [nosso] |
| Vezes que se diz a mesma | 2 | [nosso]; igual a `LATER_TRIES` [código] |
| "Igual à referência" | menos de 60 ms | [nosso] |
| "Melhorou" | menos 80 ms do que a mediana, e já abaixo dos 150 ms que fazem uma prioridade | [código] `MIN_LOSS_MS`, [sim] |
| Elogio | o pedido foi feito e a curva melhorou em 2 passagens limpas seguidas | [sim] |
| Curvas pelo meio, entre a reta onde se diz e a curva | 3 no máximo | [sim] |
| Passagens más sem se conseguir dizer a segunda vez | 3, e larga-se a curva | [nosso] |
| Cala no fim da corrida | 2 últimas voltas, se se souber quantas faltam | [nosso] |

**Com o que se compara.** Não é a melhor volta: é a **melhor passagem limpa do piloto nessa curva**, nesta corrida, nesta condição da pista **e com um carro parecido**. Se ele
trava sempre cedo na curva 8, a melhor volta também tem esse erro e a comparação dá zero.

**O que se pede ao piloto** depende do erro. O que ele "costuma fazer bem" é o meio das duas melhores passagens limpas, de voltas diferentes e com um carro igual: uma só pode ter sido sorte.
(Havendo só uma, usa-se essa; e também se numa travou e na outra só levantou o pé.) Mas quem só acertou a curva uma vez já traz o erro na segunda melhor, e o meio pedia-lhe só metade.
A perda conta-se sempre contra a melhor.

| Erro | Vê-se contra | Os metros são até |
|---|---|---|
| Trava tarde | a melhor passagem: é o lado seguro | à melhor |
| Trava cedo | o costume | ao costume, nunca depois de onde travou na melhor, e 15 m no máximo |
| Acelera tarde | o costume | à melhor |
| Passa devagar, ou com outra mudança | o costume, e só se não travou mais de 5 m depois do costume **nem da melhor**: quem trava tarde passa devagar por isso | (não se dizem números) |

Ver a velocidade e o acelerador só contra a melhor passagem foi pior na simulação: em corridas sem vícios os enganos subiam, no caso da velocidade para o dobro. O preço é este: quem acertou uma só vez e perde
até 10 km/h, ou acelera até 40 m tarde, ainda não ouve nada. Ouve quando acertar a segunda.

**Carro parecido.** Cada passagem guarda o `CarForm` da volta (composto, desgaste, danos). Só se comparam passagens em que `change_since` dá `Same`. Depois de uma paragem com outro
composto começa-se do zero: 4 passagens limpas antes de voltar a falar.

**"Trava mais tarde" só com tudo isto:** mesmo composto e desgaste parecido, 2 ou mais passagens limpas em que ele já travou aí, sem carro à frente a menos de 1 s, sem ordem de poupar,
e sempre 15 m (é o que o código permite: diferença mínima e máxima de 15 m). Usa-se `LiveCoach::fair`, para haver uma só regra e um só limite de insistência.

**Não culpar o piloto pelo pneu nem pelo peso.** De cada volta tira-se a **perda comum**: a mediana das diferenças de todas as curvas limpas. Se todas pioram 60 ms, nenhuma é prioridade.

**O que suja uma passagem** (só essa curva, não a volta toda): carro à frente a menos de 1 s (vê também dobrados); carro atrás a menos de 1 s, porque se
defende; carro ao lado; amarela no troço; flashback; curva onde se pediu para levantar.
O carro da frente conta-se **em tempo**, pela volta de referência (`spotter::close_ahead_in_time`): quando os dois travam os metros encolhem, e um carro a 1,3 s parecia estar a menos de
um segundo. É só para isto. A regra que cala "trava mais tarde" com um carro perto continua a contar em metros (`close_ahead`), que é o lado seguro.
**O que suja a volta toda:** Safety Car, bandeira vermelha, volta de entrada ou de saída das boxes, primeira volta.

**As curvas são sempre as da sessão, já renumeradas** (`curvas_da_sessao`). As passagens guardam-se pelo sítio do ápice, não pelo número: se a referência mudar a meio, nada se troca.
**Numa chicane** cada curva fica com o sítio guardado que tem o ponto mais lento mais perto (até 50 m), e só depois com o troço que se sobrepõe. Um troço que passou a ter duas curvas
dentro não é de nenhuma: cada uma ganha o seu. (Se esse troço ainda é o de uma das curvas de agora, e só apanha o princípio da seguinte, continua a ser dela.) Enquanto a app lê a
chicane como uma curva só, o número é o do ponto mais lento.

**Quando se diz que ele fez o pedido:** travou a menos de 5 m do alvo, ou o acelerador, a mudança ou a velocidade já não acusam esse erro.

### Quanto se ganha, medido na simulação

400 corridas inventadas com uma paragem a meio e 12 curvas, duas delas com um vício em 3 de cada 4 voltas. O trânsito suja só as curvas onde está. "Falsas" são prioridades
em corridas sem vício nenhum, só com o azar normal de quem conduz.

| Regra | Corridas com prioridade: trânsito em 20 % / 50 % das voltas | Na curva certa | Prioridades por corrida | 1.ª, em média | Corridas sem vícios com prioridade |
|---|---|---|---|---|---|
| 2 de 3, 200 ms | 78 % / 61 % | 69 % | 1,2 | volta 7,6 | 45 % |
| **Escolhida: 3 de 4, 150 ms** | **58 % / 39 %** | **89 %** | **0,7** | **volta 7,9** | **14 %** |
| **A mesma, com "leva mais velocidade" gravada** | **87 % / 59 %** | **86 %** | **1,2** | **volta 7,4** | **35 %** |
| 4 de 5, 150 ms | 35 % / 20 % | 97 % | 0,4 | volta 8,0 | 3 % |

- **A frase que falta é a que mais ajuda:** uma só gravação leva as corridas com prioridade de 58 % para 87 %, quase com o mesmo acerto.
- Sem essa frase, 80 % dos conselhos são "acelera a fundo mais cedo".
- **Elogiar à primeira passagem boa seria mentira muitas vezes:** com um piloto que não mudou nada, 40 % das passagens seguintes pareciam melhores por sorte. Com a regra das 2 seguidas são 11 %.
- A regra de hoje (primeira curva que falha) deu 14,8 conselhos por corrida e 29 % na curva certa, numa simulação parecida.

### Afinação de 27/12/2026

Outra simulação, com o agente inteiro (o mesmo código, da telemetria à voz). As corridas são inventadas e as mesmas antes e depois, com sorteios que não serviram para escolher as regras: 22 voltas
com uma paragem, trânsito em 20 % das voltas e dois vícios em 3 de cada 4 voltas, salvo onde se diz outra coisa. São 400 corridas por linha, salvo as que dizem 1000 ou 2000. **"Ouve o que fazer"** é
ouvir até ao fim pelo menos um conselho; **"certo"** é ser na curva e do erro que lá se pôs; **"errado"** é ouvir algum que não era. Os números são corridas em cada 100, antes → agora; entre parênteses vai
a diferença e a margem dela (um erro-padrão): menos do dobro da margem pode ser sorte. Todos os números são [sim]: servem para comparar regras, não para prometer resultados.

| Corridas | Ouve o que fazer | Algum certo | Algum errado |
|---|---|---|---|
| Dois vícios (2000) | 37,3 → 49,4 (+12,1 ± 1,0) | 28,5 → 39,7 (+11,2 ± 0,9) | 11,0 → 13,0 (+2,0 ± 0,8) |
| Metade das voltas em trânsito (2000) | 21,1 → 29,6 (+8,6 ± 0,9) | 15,2 → 23,9 (+8,6 ± 0,8) | 6,7 → 7,0 (+0,3 ± 0,6) |
| Sem trânsito | 45,5 → 55,5 (+10,0 ± 2,4) | 34,8 → 47,8 (+13,0 ± 2,1) | 14,2 → 13,8 (−0,5 ± 2,1) |
| Um só vício | 25,2 → 32,8 (+7,5 ± 1,9) | 17,5 → 24,0 (+6,5 ± 1,6) | 8,8 → 10,5 (+1,8 ± 1,6) |
| Vícios grandes, 0,4 a 0,7 s (1000) | 67,1 → 83,3 (+16,2 ± 1,3) | 61,9 → 79,3 (+17,4 ± 1,3) | 10,5 → 10,1 (−0,4 ± 1,1) |
| Vícios pequenos | 14,0 → 14,8 (+0,8 ± 1,8) | 7,0 → 6,8 (−0,2 ± 1,1) | 7,0 → 8,0 (+1,0 ± 1,5) |
| Falta combustível | 37,2 → 46,8 (+9,5 ± 2,2) | 27,3 → 37,8 (+10,5 ± 1,9) | 13,5 → 12,8 (−0,8 ± 1,9) |
| Começa a molhar-se | 15,8 → 24,2 (+8,5 ± 1,9) | 10,8 → 20,8 (+10,0 ± 1,7) | 5,2 → 3,8 (−1,5 ± 1,3) |
| Jogo que não diz onde andam os outros nem como está o carro | 16,8 → 14,0 (−2,8 ± 1,2) | 11,0 → 11,8 (+0,8 ± 0,4) | 6,0 → 2,8 (−3,2 ± 1,2) |
| 35 voltas, duas paragens | 55,2 → 69,0 (+13,8 ± 2,4) | 40,0 → 54,5 (+14,5 ± 2,1) | 22,8 → 24,8 (+2,0 ± 2,3) |
| 35 voltas, uma paragem, quatro vícios de 0,25 a 0,6 s | 88,2 → 98,0 (+9,8 ± 1,6) | 84,8 → 96,0 (+11,2 ± 1,7) | 24,8 → 34,5 (+9,8 ± 2,7) |
| 12 voltas | 2,5 → 3,5 (+1,0 ± 0,6) | 1,5 → 2,2 (+0,8 ± 0,4) | 1,0 → 1,2 (+0,2 ± 0,6) |
| Piloto irregular (1000) | 40,2 → 53,6 (+13,4 ± 1,6) | 23,3 → 35,8 (+12,5 ± 1,3) | 19,3 → 23,2 (+3,9 ± 1,5) |
| Piloto irregular, sem vícios (1000) | | | 17,2 → 21,6 (+4,4 ± 1,3) |
| Sem vícios (2000) | | | 7,4 → 9,4 (+2,1 ± 0,7) |
| Sem vícios nem trânsito | | | 4,8 → 7,8 (+3,0 ± 1,4) |
| 35 voltas, sem vícios | | | 15,0 → 17,8 (+2,8 ± 2,0) |

**O que se tinha combinado, e o que deu:**

| Combinado | Deu | |
|---|---|---|
| Ouve o que fazer: mais 3 em 100 | +12 ± 1 | cumpre |
| Algum certo: mais 4 em 100 | +11 ± 1 | cumpre |
| Algum errado, com dois vícios: 14 % no máximo | 13,0 % | cumpre |
| Metade das voltas em trânsito: certo não desce, errado 8 % no máximo | +9 ± 1 e 7,0 % | cumpre |
| Piloto irregular sem vícios: errado 22 % no máximo | 21,6 % aqui, 25 % noutro sorteio | **no limite, não se pode dar por cumprido** |
| **Sem vícios: errado 8 % no máximo** | **9,4 %** (era 7,4 %) | **não cumpre** |
| Jogo que diz pouco: igual | certo igual, errado desce | cumpre |
| Nenhum aviso de segurança mais tarde | nenhum em 9208 | cumpre |
| Nunca mais de 3 frases não obrigatórias por volta, nem 2 curvas por stint | nunca, em 14 600 corridas | cumpre |

**O que custa.** Quem não tem vícios ouve mais vezes um conselho que não era preciso. Vem quase todo de contar em tempo o carro da frente: há mais passagens com que julgar, e mais ocasiões de ter azar.
Medido à parte (700 corridas), isso traz 5,3 ± 0,9 corridas em 100 com um conselho certo, e 1,1 ± 0,6 de enganos a quem não tem vícios (5,7 ± 0,9 no piloto irregular). Ficou assim porque ajuda mais do que
engana. Também se engana mais quem tem muitos vícios numa corrida longa: 1 em cada 3 ouve algum conselho errado. Com vícios pequenos não se ganha nada.

**Os metros.** Os que se pedem, a dividir pelos que faltam, dão 1,0 ao meio, em "trava mais cedo" e em "acelera mais cedo" (0,9 com vícios grandes no acelerador e com um piloto irregular
na travagem). Se o piloto corrigir só os metros que ouve, ganha mais 0,11 ± 0,04 s
por corrida do que antes com dois vícios, e mais 0,72 ± 0,08 s com vícios grandes (400 corridas de cada).

**Os elogios.** Com dois vícios, 8 em 125 saíram com o erro ainda feito ou numa curva sem vício (eram 9 em 89). **Os anúncios** sem nunca vir o que fazer desceram de 39 % para 16 %.
**"Leva mais velocidade" a quem trava tarde** ainda sai em 14 de 837 dessas curvas (eram 3): são quase todas travagens 18 m tarde, o mais pequeno que lá se põe.
Isto é a escolha da curva. **A segunda vez** tinha outro defeito, já corrigido: repetia o conselho a quem, depois de o ouvir, travou tarde.

| 1000 corridas de cada, com outros sorteios (500 nas de 35 voltas) | Repetia a velocidade ou a mudança a quem acabou de travar tarde | Segundas vezes de velocidade ou mudança, ao todo |
|---|---|---|
| Dois vícios | 12 → 0 | 166 → 159 |
| Vícios grandes | 32 → 0 | 399 → 366 |
| Piloto irregular | 17 → 0 | 217 → 202 |
| 35 voltas, uma paragem, quatro vícios | 21 → 0 | 440 → 418 |
| Sem vícios | 4 → 0 | 26 → 22 |

O resto fica igual: as corridas com conselho, certo ou errado, mudam 0,2 em 100 no máximo. Com vícios grandes a outra curva às vezes espera mais, e perdem-se 0,025 ± 0,010 s por corrida (o
simulador só conta o que se ganha com a primeira vez). Largar a curva logo à primeira travagem tarde não perdia esse tempo, mas calava 13 segundas vezes certas e 8 elogios em 1000 dessas corridas. Uma só
travagem tarde pode ser azar: ficou a esperar.

**Com os pneus a gastarem-se muito.** Num ensaio só das prioridades (400 corridas de 12 voltas por linha, uma curva com o mesmo erro da 3.ª volta em diante), a gastar de 4 a 5 % por volta 106 corridas ouviam o anúncio e nunca o que fazer, e 2 um
elogio com o erro ainda feito; de 5 a 6 %, 71 e 13. Agora é zero nas duas. Ouvem o que fazer 400 em 400 de 4 a 5 % (eram 294), e 264 de 5 a 6 % (eram 329): aí os pneus mudam depressa demais para comparar, e quando já não se vai a tempo não se
fala da curva [sim].

**A segurança.** Em 770 corridas pôs-se um incidente por cima ou perto de cada frase das prioridades (bandeira, carro ao lado, carro lento, chuva). Os 9208 avisos saíram no mesmo instante com e sem prioridades; 341
deles cortaram uma frase a meio, como se quer. Das outras frases (distâncias, combustível, janela), 267 em 7195 mudaram de hora ou perderam-se.

**Com o ruído de voltas verdadeiras** (vícios inventados de "passa devagar" e "trava cedo", postos por cima dos desvios de um piloto a sério): há cerca de metade a mais de stints com um conselho certo do que
antes, quando o vício custa 0,25 s ou mais e se sabe onde andam os outros carros. Quando não se sabe, só se ganha nos vícios maiores, e nos de 0,15 s ouve-se menos do que antes. Os enganos sobem pouco,
e sem vícios postos são os mesmos.

**Nas corridas gravadas, sem erros postos à mão, a mudança ainda não se ouve:** ao todo é o mesmo número de frases, e numa delas não há nenhum conselho de curva. Nessas gravações não se sabe
onde iam os outros carros, por isso a contagem em tempo não se mediu lá. Só uma corrida nova, com esta versão, diz se o piloto a sente.

**O que se experimentou e se recusou:**
- subir ou baixar o mínimo de 150 ms, e a prova no conjunto com os mesmos 150 ou com 200 ms;
- 2 de 3 voltas; três ou mais prioridades por stint; escolher a curva onde a frase cabe em vez da que mais custa; um anúncio que não conta; menos folga antes da travagem;
- medir a perda também nos 200 m de reta a seguir à curva;
- "acelera mais cedo" ou "trava mais tarde" noutra reta, e "trava mais tarde" à saída: na curva errada são perigosos;
- contar passagens em trânsito, ou deixar de sujar as que só têm um carro atrás: primeiro mede-se, com a linha da sombra (`so_carro_atras`: as que contavam se não fosse só ele);
- medir a velocidade só contra a melhor passagem (os enganos em corridas sem vícios duplicavam), ou o acelerador (subiam 1 a 3 em 100);
- pedir a prova forte também para "leva mais velocidade": na simulação eram menos enganos, mas com o ruído de voltas verdadeiras calava 1 em cada 5 conselhos certos, e mais de metade quando não se sabe
  dos outros carros;
- contar também em tempo o carro de trás: não ajudou;
- levar para o stint o que se aprendeu no anterior; pedir mais velocidade a quem trava tarde; dizer só "perdes tempo na curva N" sem se ver o erro; calar o acelerador com ordem de
  combustível.

**Limites que ficam:**
- **Em corridas curtas quase não há conselhos de curva.** Em 12 voltas só 3,5 % das corridas com dois vícios ouvem o que fazer: não há passagens que cheguem.
- Metade das corridas de 22 voltas continua sem ouvir o que fazer; com metade das voltas em trânsito, 7 em cada 10.
- **Num jogo que diz pouco** (iRacing, ACC e LMU) só 14 % ouvem o que fazer. Os enganos descem, mas os conselhos certos ficam iguais.
- O simulador não faz o ar sujo de um carro a pouco mais de um segundo. Falta ver em pista se essas passagens servem mesmo para medir.
- Os conselhos para a volta a seguir à paragem calam-se só depois de "Última volta da janela: para nesta volta.". Quem para antes disso ainda os pode ouvir, porque a app não sabe que ele vai parar.
- Largar a curva que já não se pode dizer não mexeu nos números da simulação, onde esses casos quase não aparecem. Fica porque sem isso o engenheiro calava-se o resto do stint.
- Não se mediram na simulação o Safety Car, os flashbacks, as outras línguas, nem o iRacing, o ACC e o LMU em separado.
- Um erro que o piloto faz em **todas** as voltas não se vê, porque só há a condução dele para comparar.
- Com trânsito quase sempre (70 % das voltas), só havia prioridade em 26 % das corridas (medido antes desta afinação). É de propósito: atrás de outro carro não há conselho justo.
- **Quem não repete os mesmos erros quase não ouve conselhos de curva.** É a regra das 3 em 4. O que já tem é o que uma curva acabou de lhe custar (em baixo) e a pergunta: "onde estou a perder tempo?" responde com a curva
  em que mais perdeu, mesmo sem um erro que se repita (secção 6). Falta decidir, **antes de publicar**, duas coisas que mudam o que se diz sozinho: não sujar com um carro só atrás os conselhos de saída (acelerar mais cedo ou com suavidade), depois de ver
  `so_carro_atras` em corridas verdadeiras; e procurar o mesmo tipo de erro em várias curvas ("aceleras tarde em quatro curvas"), que precisa de frases novas.

### O que uma curva acabou de custar

**Porquê.** As prioridades só falam de erros que se repetem. Quem conduz de forma irregular quase não repete nenhum de uma volta para a outra, e ficava sem ajuda.

**O que o piloto ouve**, à saída da curva: "Curva oito: mais três décimas. Travaste tarde." É um facto do que aconteceu. Não pede metros nem manda fazer nada (marca **nada**). Dura cerca de 3,4 s, e 4,1 a 4,4 s em pt-BR [calc].

**Sem uma causa clara**, e só a partir de três décimas [nosso], diz-se só o tempo: "Curva oito: mais quatro décimas." O piloto fica a saber que aquela lhe custou, sem se lhe inventar um porquê. Usa áudio que já existe, por isso já se pode ouvir. **É raro:** em 200 corridas inventadas não saiu nenhuma vez, porque lá cada erro tem uma causa só [sim]. Numa corrida a sério os erros misturam-se, e só lá se vê quanto ajuda.
**Com uma causa clara e o fim por gravar** cala-se: a frase não sai, nem metade. As quatro causas estão gravadas nas 4 línguas desde 28/12/2026.

**Quando se diz**
- Logo à saída da curva, se couber antes da travagem seguinte. Se não couber, espera até 15 s por uma reta; depois disso cala-se.
- As curvas que acabam nos últimos 800 m da volta esperam pela meta: antes dela o carro ainda pode ir às boxes. Se entrar, não se diz nada. Passada a meta, espera pelos primeiros metros que o jogo der da
  volta nova: sem eles não se sabe quanto falta para travar, e a frase podia acabar em cima da primeira travagem.
- Uma por volta, tanto na volta do erro como na volta em que se ouve; a mesma curva só passadas cinco voltas; oito por corrida. Só conta como dita se se ouvir.
- Cede a tudo: nunca gasta o último lugar das frases da volta, e sai depois dos conselhos das prioridades. O que elas escolhem é exatamente o mesmo, com e sem ela.

| Regra | Número | Donde vem |
|---|---|---|
| Perda contra a melhor passagem limpa dele nessa curva, com um carro parecido, sem a perda comum | 200 ms ou mais | [sim], em baixo |
| Grande demais para ser um erro de condução normal | mais de 1 s: cala-se | [nosso] |
| E pior do que o meio das passagens dele nessa curva | sempre | [sim] |
| Passagens limpas com que comparar | 3 ou mais | [sim] |
| Perda comum | a maior de duas: o meio das outras curvas já feitas nesta volta (três ou mais), ou o da última volta fechada | [sim] |
| Chegou à curva mais devagar do que na melhor passagem | 10 km/h ou mais: cala-se, o erro foi antes. Só se lá passou o dobro disso mais devagar é que a curva também custou, e diz-se só o tempo | [sim]; o dobro é [nosso] |

**O tempo que se diz** conta-se contra o meio das duas melhores passagens, porque uma só pode ter sido sorte, e arredonda-se para baixo. Menos de uma décima não se diz (com o piloto em ritmo, menos de duas).

**A causa** é a primeira que se vir. Sem nenhuma clara, fica só o tempo, a partir de três décimas:

| Causa | Quando |
|---|---|
| "Travaste tarde." | travou mais de 15 m depois da melhor passagem, e passou mais de 5 km/h mais devagar. E também pior do que ele costuma lá (o meio das passagens dele): travou pelo menos 8 m depois, e passou pelo menos 8 km/h mais devagar [sim] |
| "Travaste cedo." | travou mais de 15 m antes, e pelo menos 60 % da perda foi antes do ponto mais lento |
| "Passaste devagar." | mais de 5 km/h a menos no ponto mais lento, sem ter travado mais tarde |
| "Aceleraste tarde." | a fundo mais de 20 m depois, com 60 % da perda depois do ponto mais lento. Só se o resto da curva foi igual (travagem até 8 m depois, velocidade até 3 km/h a menos): acelerar tarde é muitas vezes o fim de outro erro |

**Cala-se** com um carro à frente, atrás ou ao lado nessa curva; se viu um carro parado ou lento mais à frente ao fazê-la, ou nos 400 m antes dela (abrandou por ele, talvez porque o engenheiro o avisou);
com amarela, Safety Car, boxes ou volta de saída, e no resto da volta em que o Safety Car recolhe (os pneus e os travões estão frios); com a volta anulada, chuva, dano, ou sem se saber como está o carro (iRacing, ACC e LMU); onde se
mandou levantar o pé, e nas causas que uma ordem de poupar explica (em vigor ou na fila); do "box" até às boxes, e na última volta da janela; num pneu que escorrega lá (menos "Travaste tarde."); com o tema calado, em "só o essencial" e nas duas
últimas voltas. Também na curva da prioridade em curso, se já se ouviu ou se a causa é outra, e nas curvas que as prioridades já fecharam. **Sem causa clara vale o lado seguro:** pode ser qualquer uma delas, e por isso cala-se com qualquer ordem de
poupar, num pneu que escorrega e na curva da prioridade em curso. Enquanto espera pela vez, tudo isto se volta a ver; um flashback tira-a da fila.

**Quantas vezes engana**, no simulador da afinação de 27/12, com o código final e 400 corridas por linha [sim]. "Causa errada" é a que se diz explicar menos de um quarto do tempo perdido; "tempo a mais" é dizer
mais do dobro do verdadeiro.

| Corridas (22 voltas, salvo onde se diz) | Frases por corrida | Corridas com alguma, em 100 | Causa errada, % das frases | Tempo a mais, % das frases |
|---|---|---|---|---|
| Piloto irregular, sem vícios | 2,0 | 88 | 0,9 | 0,0 |
| Piloto irregular, com erros soltos | 2,1 | 88 | 0,8 | 0,0 |
| Piloto irregular, com erros soltos e uma curva em que varia mais | 2,5 | 95 | 4,3 | 0,0 |
| Piloto irregular, com erros soltos e dois vícios | 2,4 | 93 | 2,9 | 0,0 |
| Piloto irregular, com erros soltos, metade das voltas em trânsito | 1,5 | 79 | 1,0 | 0,0 |
| Sem vícios | 1,1 | 70 | 0,0 | 0,0 |
| Dois vícios | 1,7 | 82 | 2,3 | 0,0 |
| Dois vícios, metade das voltas em trânsito | 1,2 | 70 | 2,4 | 0,0 |
| Dois vícios grandes, 0,4 a 0,7 s | 1,7 | 84 | 4,1 | 0,1 |
| Dois vícios, pista a molhar-se | 0,7 | 52 | 3,2 | 0,0 |
| 12 voltas, dois vícios | 0,3 | 24 | 1,9 | 0,0 |
| 35 voltas, piloto irregular com erros soltos | 4,2 | 99 | 1,0 | 0,0 |
| 35 voltas, uma paragem, quatro vícios | 4,2 | 98 | 3,4 | 0,0 |
| Jogo que não diz como está o carro | 0 | 0 | | |

**Porque são 200 ms.** Combinou-se que só servia com a causa errada abaixo de 7 % em todas as corridas inventadas, e o tempo a mais em 1 % das frases no máximo. Nos 27 tipos de corrida medidos, o pior deu 4,3 % e
0,1 %. Com 250 ms ouviam-se menos e o acerto era o mesmo (no pior caso 5,9 % com 250 e 5,1 % com 200). Esta comparação é de antes dos últimos acertos (carro parado à frente, volta em que o Safety Car recolhe, uma por
volta também para quem ouve, "Travaste tarde." mais exigente) e não se repetiu.

Por causa, nos 27 tipos juntos: "Travaste cedo." falha 0,4 %, "Travaste tarde." 1,2 %, "Passaste devagar." 2,2 % e "Aceleraste tarde." 2,9 %. O tempo que se diz fica, ao meio, 0,12 a 0,18 s abaixo do verdadeiro.

**"Travaste tarde." é a que mais engana onde o piloto varia muito numa curva: 17 em 64.** São quase todas passagens em que ele travou mesmo mais tarde mas perdeu o tempo à saída; no simulador uma coisa não puxa a
outra, numa pista costuma puxar. Foi por isso que passou a pedir também que seja pior do que ele costuma. Erradas em todas as que se ouviram, em 600 corridas de cada tipo, com outras sementes [sim]:

| Piloto irregular, com erros soltos | Só contra a melhor passagem | E 8 m depois do costume | E 8 km/h mais devagar do que o costume (ficou) |
|---|---|---|---|
| e uma curva em que varia mais | 42 em 119 | 31 em 107 | 19 em 95 |
| sem mais nada | 12 em 109 | 8 em 104 | 3 em 98 |
| e dois vícios | 12 em 175 | 8 em 111 | 4 em 94 |

O preço está na última linha: quem trava tarde por hábito ouve menos esta frase (as certas passam de 163 a 90). Esse erro fica para as prioridades, que são quem fala dos que se repetem.

**A segurança**, com o código final: em 360 corridas pôs-se um incidente por cima ou perto de cada uma destas frases (428). Os 3820 avisos de segurança, de regras e de chuva saíram no mesmo instante com e sem elas; 97
começaram a meio de uma, que se cala. Das outras 3226 frases, 15 mudaram de hora ou perderam-se: 14 distâncias e uma de combustível. Em quatro tipos de corrida medidos com e sem estas frases, ouve-se no máximo cerca de
2 em cada 100 conselhos a menos (com quatro vícios: 4,05 por corrida em vez de 4,09).

**O que se experimentou e se recusou:**
- dizê-la na meta (ouvia-se cerca de 50 s depois da curva) ou na reta antes da mesma curva (soa a instrução para um erro que quase nunca volta);
- só o tempo quando a causa se viu mas ainda não tem áudio: soava a quem não sabe porquê. (Só o tempo sem causa clara também se tinha recusado; passou a dizer-se a partir de três décimas, para quem é irregular não ficar sem nada.)
- "Onde mais varias é na curva N.": a meio da corrida ainda não se sabe, e estaria errada 40 a 82 vezes em 100 quando nenhuma curva se destaca [sim]. Fica para o debrief.

**Limites que ficam:**
- É informação, não tempo ganho: o erro quase nunca volta na volta seguinte, por isso não se medem nem se prometem segundos.
- Pode ouvir-se com atraso: ao meio 3 a 4 s depois da curva, e numa em cada dez vezes 12 s ou mais [sim]. Diz sempre o número da curva, mas o piloto pode já ir noutra.
- Se a entrada das boxes ficar a mais de 800 m da meta, só vale o jogo dizer a tempo que o carro lá está.
- Quem trava mais de 50 m antes do costume não ouve nada: já vai mais devagar no princípio do troço, e parece que o erro foi na curva anterior.
- O piloto do simulador faz erros independentes uns dos outros. Num a sério, travar tarde e passar devagar andam juntos.
- Muito raramente a prioridade seguinte pede o contrário na mesma curva: "Travaste tarde." e, duas voltas depois, "trava 15 metros mais tarde". Foram 4 vezes em 10 800 corridas. As duas são verdade, uma sobre essa volta
  e a outra sobre o costume, mas pode baralhar.

### Melhores passagens de outras sessões (em sombra na 0.2.4)
Guarda-se no PC a melhor passagem por curva: pista, jogo, carro, condição, composto e combustível. Serve para apanhar o erro de todas as voltas e para falar mais cedo na corrida.
Na 0.2.4 só escreve: "à volta 3 escolhia a curva X; à volta 8 escolheu a Y". Quando falar, será só para acelerador, mudança e "trava mais cedo", **nunca "mais tarde"**.
Limite [nosso]: 200 KB por pista e carro, apaga as mais antigas, e o botão "Apagar" da sombra apaga também isto.

### Contratos

`engineer/src/priorities.rs` (novo, puro)
```rust
pub const PASSES: usize = 4;          pub const SAME_FINDING: usize = 3;   pub const WITHIN_LAPS: u8 = 6;
pub const BLIND_PASSES: usize = 5;    pub const BLIND_SAME: usize = 4;     pub const BLIND_WITHIN: u8 = 7;     // sem se saber dos outros carros
pub const MIN_MEDIAN_MS: f32 = 150.0; pub const PASS_LOSS_MS: f32 = 60.0;
pub const SEEN_IN: usize = 2;         pub const WEAK_MEDIAN_MS: f32 = 250.0;                                    // a prova no conjunto
pub const CORNERS_BETWEEN: usize = 3; pub const BAD_UNSAID: usize = 3;
pub const MAX_PER_STINT: u8 = 2;      pub const MAX_TOLD: u8 = 2;          pub const GOOD_IN_A_ROW: u8 = 2;
pub const EQUAL_MS: f32 = 60.0;       pub const BETTER_MS: f32 = 80.0;     pub const QUIET_LAST_LAPS: u8 = 2;

pub struct LapEnd<'a> { pub lap: &'a Lap, pub corners: &'a [Corner], pub clean: bool, pub laps_left: Option<u8>, pub car: CarForm }
pub struct Here<'a> { pub d: f32, pub lap: u8, pub car_near: Option<bool>, pub laps_left: Option<u8>, pub box_now: bool, pub orders: &'a Orders }
pub enum PriorityCall { Announce { corner: u8 }, Tip { call: Call, window: SayWindow }, Equal { corner: u8 }, Better { braking: bool } }

impl Priorities {
    pub fn set_recorded(&mut self, r: Recorded);                     // decide se "leva mais velocidade" conta
    pub fn new_stint(&mut self);                                     // saída das boxes: larga a prioridade, guarda as passagens com o CarForm delas
    pub fn new_condition(&mut self);                                 // chuva ou pista quente: esquece também as passagens
    pub fn dirty(&mut self, lap: u8, d: f32);                        // suja a curva que contém `d`: vai-se devagar por obrigação
    pub fn dirty_by(&mut self, lap: u8, d: f32, why: Why);           // o mesmo, com o motivo: carro à frente, atrás ou ao lado
    pub fn on_lap(&mut self, e: &LapEnd, coach: &LiveCoach, prefs: &DriverPrefs) -> Option<PriorityCall>;
    pub fn on_progress(&mut self, s: &[Sample], h: &Here, coach: &LiveCoach, prefs: &DriverPrefs) -> Option<PriorityCall>;
    pub fn announce_serves(&self, orders: &Orders, mode: DrivingMode) -> bool;   // o anúncio ainda leva ao conselho, com estas ordens?
    pub fn heard(&mut self, key: &str, lap: u8);                     // só aqui conta como dito
    pub fn unheard(&mut self, key: &str);
    pub fn on_flashback(&mut self, lap: u8, d: f32);                 // apaga o que veio depois deste ponto
    pub fn drop_corner(&mut self, corner: Option<u8>, topic: Topic) -> bool;   // o piloto queixou-se do conselho (P2)
    pub fn set_slipping(&mut self, corner: u8, on: bool);            // P5
    pub fn current(&self) -> Option<u8>;
    pub fn take_shadow(&mut self) -> Vec<ShadowLine>;
    pub fn uncounted(&self, e: &LapEnd) -> ShadowLine;               // a seguir a `on_lap`: as passagens que não contaram, e porquê
}
/// O último sítio numa reta que deixa acabar a tempo. `true` = é a reta dessa curva ("A seguir").
pub fn say_slot(coach: &LiveCoach, corner: &Corner, need_ms: u32) -> Option<(SayWindow, bool)>;
```

`engineer/src/priorities/slip.rs` (novo, puro): o que uma curva acabou de custar
```rust
pub const SLIP_KEY: &str = "prioridade.passagem";   pub const SLIP_WAIT_MS: u64 = 15_000;   pub const SLIP_LAST_M: f32 = 800.0;
pub enum Slipped { Late, Early, Slow, Throttle }
pub struct Slip { pub corner: u8, pub apex_m: f32, pub from_m: f32, pub end_m: f32, pub lap: u8, pub said_ms: f32, pub why: Option<Slipped> }   // `None`: só o tempo
pub fn slip_text(s: &Slip) -> String;                            // "Curva 8: mais três décimas. Travaste tarde." ou "Curva 8: mais três décimas."

impl Priorities {
    pub fn slip(&mut self, s: &[Sample], h: &Here, coach: &LiveCoach, prefs: &DriverPrefs) -> Option<Slip>;   // a seguir a cada `on_progress`
    pub fn slip_can_go(&self, s: &Slip, h: &Here, coach: &LiveCoach, prefs: &DriverPrefs) -> bool;            // os limites e o que se passa
    pub fn slip_serves(&self, s: &Slip, h: &Here, coach: &LiveCoach, prefs: &DriverPrefs) -> bool;            // só o que se passa, enquanto espera
    pub fn slip_heard(&mut self, s: &Slip, lap: u8, d: f32);     // só aqui conta para os limites
    pub fn slip_unheard(&mut self, s: &Slip);                    // cortada a meio e já não se repete
    pub fn just_lost(&self, lap: u8, d: f32) -> Option<(u8, f32)>;   // a que ouviu há menos de uma volta: a curva e os ms
    pub fn drop_slip(&mut self, corner: Option<u8>, topic: Topic, lap: u8, d: f32) -> bool;   // queixou-se dela: larga-se a curva, também como prioridade
}
```
- **`Option` quer dizer "não se sabe".** Sem número de voltas, não se cala no fim. Sem saber de carros perto (iRacing, ACC e LMU só publicam o carro do piloto), pedem-se 4 das 5
  passagens para todos os erros e nunca se diz "mais tarde".
- "Mais tarde" e "acelera a fundo mais cedo" só saem com "A seguir", nunca com uma curva pelo meio. Os outros podem ter até três.
- Guarda no máximo 8 voltas inteiras (as que são a melhor passagem de alguma curva), cerca de 130 KB cada [calc].
- Chaves: `prioridade.anuncio` e `prioridade.confirma` (`Normal`), `corner.N` para o conselho, `prioridade.passagem` (`Low`) para o que uma curva acabou de custar.

### Ficheiros
Novos: `engineer/src/priorities.rs`, `engineer/src/priorities/slip.rs`, `engineer/src/priorities/tests.rs`, `app/src/passagens.rs` (as melhores passagens no disco). Muda: `pipeline/src/conselheiros/prioridades.rs`,
`engineer/src/praise.rs` (texto composto da melhor volta).

### Testes
- Erro em 3 das 4 voltas na curva 8 e uma falha isolada maior na curva 3: escolhe a 8. Se a 3 perde mais no total, não há anúncio: vai direto ao conselho.
- Vício também na melhor volta: continua a ser encontrado.
- Todas as curvas 150 ms piores em 4 voltas (pneu): silêncio.
- Perda só nas passagens atrás de um carro, também um dobrado, ou com um carro colado atrás: silêncio.
- Macios e depois duros: zero "trava mais tarde" até haver 4 passagens limpas com os duros. Asa partida: nenhum "mais tarde", "mais velocidade" ou "acelera mais cedo".
- O conselho saiu da fila sem se ouvir: não gasta nenhuma das 2 vezes.
- Uma passagem boa: calado. Duas seguidas com o pedido feito: um elogio. Duas boas sem ele ter mudado nada: calado.
- Flashback antes da curva, depois dela e a passar a meta para trás: a passagem apagada não conta e o conselho volta a poder sair.
- A referência muda a meio e os números das curvas mudam: a prioridade continua na mesma curva.
- `total_laps` a 0: fala na mesma.
- Uma curva já dita uma vez e tema calado, ordem de pneus, ordem de combustível, ritmo, sem lugar, pneu a escorregar ou três passagens más: a vez passa a outra. Última passagem boa: fica, e
  o elogio sai.
- Duas curvas a 130 m, lidas primeiro como uma e depois como duas: o erro à saída da segunda leva sempre o número dela.
- Três curvas pelo meio: diz-se. Quatro, ou sem números oficiais: não. "Trava mais tarde" e "acelera" nunca noutra reta. A frase acaba sempre antes da travagem seguinte.
- Erro visto em 2 de 3 passagens más, com 300 ms: diz. Com 200 ms, ou visto só numa: calado. Visto nas 3, com 160 ms: diz. Outra mudança só vista nas 3.
- Duas melhores passagens diferentes: a velocidade mede-se ao meio delas. Com a asa partida, muito mais gasta, suja ou da mesma volta, a segunda não entra. A perda é contra a melhor.
- Só uma passagem boa e quatro más, com 30 m tarde na travagem ou 50 m no acelerador: pedem-se 30 e 50 metros, não metade. Com 8 km/h a menos, ou 35 m: calado; com duas boas, diz.
- A segunda melhor passagem travou 18 m tarde e nas más trava 14 m tarde e passa devagar: nunca "leva mais velocidade".
- Pediram-se 60 metros e corrigiu 35: a segunda vez pede 25. Um flashback desfaz isso. Corrigiu tudo e ainda perde 300 ms: nem elogio, nem outra vez.
- Ouviu "leva mais velocidade", ou a mudança, e depois trava 10 ou 30 m tarde: não se repete, nem à saída. Trava 3 m tarde: é o mesmo sítio, repete-se. Volta a travar no sítio e continua devagar: repete-se
  aí. A segunda melhor passagem travou 18 m tarde: conta o sítio da melhor. Nas voltas boas só levantava o pé: não se compara com onde trava.
- Um erro visto nas três más passagens sai antes de outro visto em duas.
- Uma chicane lida como uma curva custou 900 ms e depois passou a ler-se como duas: não se diz que se perdeu mais noutra curva que só custou 600.
- Um carro a 1,3 s na travagem não suja a passagem; a 0,7 s suja.
- Na última volta da janela de paragem não se dá conselho para a volta seguinte.
- Duas voltas anuladas seguidas: a linha da sombra diz "anulada" nas duas.
- "Repete" com um carro à frente: em treino e em qualificação ouve-se o mesmo texto; em corrida, "mais tarde" não.
- Falta combustível e há um vício na mesma curva: só se ouve levantar o pé. **Nunca duas instruções opostas na mesma curva em 2 voltas seguidas.**
- O que uma curva acabou de custar: um erro solto ouve-se uma vez, com o tempo e a causa certos, e acaba antes da travagem seguinte. 197 ms, mais de 1 s, a volta toda mais lenta, menos de três passagens (ou com outros
  pneus), 10 km/h a menos à entrada ou sem causa clara: calado. Uma passagem com sorte não aumenta o que se diz. Travou onde costuma e só a melhor passagem é que travou antes: não é "Travaste tarde.".
- Um carro parado ou lento à frente antes da curva, ao fazê-la ou logo a seguir a ela, também do outro lado da meta: calado. Se só o viu depois: diz-se. O Safety Car (ou o virtual) recolhe a meio da volta, ou é a
  volta de saída das boxes: calado até à volta seguinte.
- Os primeiros pacotes da volta ainda trazem a distância da anterior, e a primeira travagem é logo ali: a frase sai no mesmo sítio, depois da curva.
- Última curva e boxes a seguir: nada. Sem boxes: diz-se depois da meta. Amarela, Safety Car, volta anulada, asa partida ou chuva com ela à espera: não se ouve. Mais de 15 s à espera: não se ouve, nem conta.
- Um flashback tira-a da fila. Cortada a meio por um aviso, diz-se outra vez se ainda servir; se não, não conta como dita.
- Uma por volta (também para quem ouve: a da última curva diz-se já na volta seguinte), a mesma curva só passadas cinco (a quatro cala-se), oito por corrida, nunca o último lugar da volta, nunca um tema calado. Sem os quatro áudios não sai nada, nem no painel da equipa.
- Quem pergunta onde perde tempo a seguir: a conta inclui esta volta, e fechada a volta não conta duas vezes. Um flashback desfaz isso.
- As mesmas voltas com e sem ela: as prioridades dizem exatamente o mesmo, no mesmo sítio, e os avisos de segurança, regras e chuva saem no mesmo instante.
- **Testes que mudam:** `pipeline/src/tests/justo.rs` e os outros que esperam conselhos do treinador antigo numa sessão de corrida passam para sessão de treino; os mesmos cenários
  repetem-se em corrida contra `Priorities`.

### Sombra
Cada prioridade escreve a perda antes e depois, e a da segunda candidata, que não foi dita. A diferença entre as duas é o que o conselho valeu; sem a segunda, uma descida pode ser só sorte.
Conta também o conselho que se ouve numa volta para a seguinte (a primeira curva, antes da meta, ou à saída). Antes perdia-se: em 1000 corridas simuladas com dois vícios, os conselhos medidos passaram de 329 para 379.

Cada volta escreve também uma linha (`prioridade.passagens`), só com contagens: quantas curvas havia e quantas contaram; quantas tiveram um carro à frente, atrás ou ao lado, foram devagar por obrigação
ou com ordem de levantar; quantas contavam se não fosse só um carro atrás; se a volta foi anulada ou posta de parte (a primeira, boxes, Safety Car, um toque, a pista a mudar); e se faltou saber como estava o carro ou onde andavam os outros. É com ela
que se decide se um carro só atrás deve continuar a sujar a passagem.

---

## 6. P2, pedidos por voz

### O que o piloto ouve

A um pedido percebido responde-se **sempre com voz**. Quando falta a frase certa, diz-se "Tens os detalhes no painel." (`summary.see_panel`, já gravada nas 4 línguas) e a resposta
está escrita na janela e no ecrã ao vivo, **logo que ele pergunta**: a voz pode ter de esperar por uma reta. Nunca se diz um número que não se mediu.

| O piloto diz (exemplos) | Frase (ids) | Se não há dado, ou falta a frase |
|---|---|---|
| **Já nesta volta:** "box", "vou às boxes agora" | "Entendido. A paragem pede-se no jogo." `pit.ask_in_game` | "Tens os detalhes no painel." e lá "A paragem pede-se no jogo." |
| **Na próxima volta:** "box na próxima volta" | A mesma | Igual. No painel, a volta |
| **Noutra volta:** "vou parar na volta doze", "daqui a duas voltas", "na última volta da janela" | A mesma | Igual. No painel, a volta, se ainda dá |
| **Quer parar:** "vou parar", "quero parar", "vamos às boxes", "os pneus estão gastos, vou às boxes" | A mesma | Igual. A janela mostra a volta da janela de paragem e "Diz box se for já nesta volta" |
| "posso pedir a paragem a partir de ti?" | A mesma: a app não mexe no jogo, e não fica nada pedido | Igual |
| (lembrete do engenheiro) | "Box nesta volta." `pit.box_this_lap` | Regras em baixo |
| "afinal não", "fico em pista", "ainda não vou parar"; "cancela" ou "esquece" com uma paragem pedida | "Fica fora." `pit.stay_out` | |
| "não paro nesta volta", "mais uma volta" | A mesma | No painel, a volta em que para, se já a tinha pedido |
| "quanto combustível tenho?" | "Tens combustível para mais doze voltas." `fuel.laps.12`: voltas inteiras a contar do sítio onde vai, arredondadas para baixo. Se não chega, ou só chega por ele estar a poupar, `mode.save_fuel` | Painel: "Ainda sem medida. Precisa de duas voltas normais." Fora de uma corrida do F1 25: "Sem medida nesta sessão." Se falta tão pouco que pode ser o erro da medida, ou se o número é o das voltas que faltam e sobra menos do que esse erro: "Tens combustível à justa." (**por gravar**; até lá painel), e lá "À justa para chegar ao fim." |
| "preciso de poupar?", "preciso de poupar combustível?" | A mesma resposta (com "a bateria" ou "os pneus", a resposta deles) | Igual |
| "onde estou a perder tempo?", "onde posso ganhar tempo?", "o que posso melhorar?" | "Onde perdeste mais tempo foi na curva oito." `summary.lost_most` + `corner.end.8` | Painel, e lá porquê: ainda não há 3 voltas limpas para comparar, perde pouco em todas, a pior zona não tem um número de curva certo (e as outras curvas), ou não é uma corrida |
| A mesma, a quem ouviu há menos de uma volta o que uma curva lhe custou (secção 5) | A conta inclui essa passagem, e só essa (as outras curvas já feitas nesta volta não: só elas levavam uma passagem a mais), e diz-se a pior mesmo que por volta custe pouco | O ecrã começa por "Há pouco perdeste 0,2 s na curva 8." |
| "quantas voltas faltam?", "em que lugar estou?", "como estou?" | "Tens os detalhes no painel." | Painel: "Vais em 5.º lugar. Faltam 12 voltas, a contar com esta." |
| "a quanto está o da frente?" / "o de trás?" | "Estás a um segundo e duas décimas do carro da frente." `gap.start` + `gap.ahead.12` (ou `gap.behind.12`, `gap.ahead.many`) | Painel. A quem vai à frente, "Vais em primeiro." (**por gravar**) |
| "última volta" | "A tua última volta foi de…" `voice.last_lap` + `time.*` | "Ainda não tens nenhuma volta válida." `voice.no_valid_lap`, só se a app viu todas as voltas da sessão e nenhuma é válida; se não viu todas, painel |
| "melhor volta" | `summary.best_lap.N` + `time.*` | O mesmo |
| "quando paramos?", "quantas voltas faltam para o pit?" | "Paramos na volta doze." `pit.on_lap` + `lap.end.12`; com a janela aberta, `plan.pit_window_open` | Painel. Depois da primeira paragem, "Já paraste." (**por gravar**). Se parou só por um dano e ainda falta usar outro composto (a mesma regra da janela, em baixo), painel: "Já paraste. Falta usar outro composto." |
| "como estão os pneus?" | "Os pneus estão bem." `tyres.ok`; com 60 % ou mais, ou a 2 voltas disso, `tyres.worn`; se a ordem de os poupar vale, `mode.save_tyres`; se a que vale é a da traseira, `tyres.rear_exit` | Painel com os 4 desgastes e com quanto chegam à paragem e ao fim |
| "os pneus aguentam até ao fim?", "aguento até ao fim com estes pneus?" | "Os pneus estão bem." só se, ao ritmo medido, acabam a corrida com menos de 45 %; "Os pneus não aguentam até ao fim." (**por gravar**) se acabavam com 80 % ou mais [nosso] (`NOT_TO_END_PCT`, ⚠️ por confirmar no jogo) | Painel com os 4 desgastes e com quanto chegam à paragem e ao fim, ou "Ainda não se sabe se chegam ao fim." |
| "como está a bateria?" | `energy.battery_low`, `energy.battery_full` ou "Bateria a meio." `energy.battery_half`; onde nenhuma serve, "Volta ao modo de energia médio." `energy.medium`, se o deixou esquecido (P3); senão "Ainda tens mais de metade da bateria." ou "Tens menos de metade da bateria." (**as duas por gravar**) | Painel com a percentagem. O ecrã diz também o gasto e o recuperado na última volta |
| os pneus, o combustível, a bateria ou os tempos de outro carro | "Tens os detalhes no painel." | Painel: "Dos outros carros só sei a distância e as paragens." |
| danos, chuva, penalizações, travões, setup, Safety Car e o resto | Ver "As outras perguntas", em baixo | O painel diz o que se sabe, ou que não se sabe |
| "repete" | A última frase, se ainda for verdade ("Não percebi, podes repetir?" não conta: é a de antes dela). Se foi a resposta a uma pergunta, responde-se outra vez com o que há agora | Painel: "Não há nada para repetir agora." |
| Um pedido que não se percebe | `prefs.not_understood` (como hoje) | Se falou de parar e não se sabe se para, o ecrã diz «Não percebi se paras. Diz «box» ou «fico em pista».» |

- As três primeiras frases que faltavam já estão gravadas nas 4 línguas; as cinco marcadas em cima ainda não (secção 12), e até lá essas perguntas têm a resposta de sempre, no painel. Uma pergunta sem a sua frase na biblioteca funciona, mas **não se anuncia** na lista de coisas que se podem dizer.
- **A duas perguntas seguidas responde-se às duas.** Enquanto a resposta espera por uma reta, os factos continuam a ler-se: o que se ouve é o de agora. Um flashback não a apaga; refaz-se com o que há nesse momento.
- "Paramos na volta doze." é a volta ideal que o jogo publica (`m_pitStopWindowIdealLap`): só antes da primeira paragem e enquanto essa volta não passou. Se ele já pediu para parar, é a volta que
  pediu; na própria volta, "Box nesta volta." até aos 85 % dela, e depois painel.
- **A resposta nunca vai contra a ordem do engenheiro, nem a promete em vão.** Na volta em que ele manda parar, "quando paramos?" e "há Safety Car, paro?" dão "Box nesta volta." até aos 85 %, mesmo que o jogo já
  tenha mudado a janela, também na segunda paragem e com Safety Car. A quem disse que fica em pista não se diz "Paramos na volta doze." (ninguém o vai chamar): painel, com a janela e "Disseste que ficas em pista.".
  Com bandeira vermelha, painel, com a janela e "Bandeira vermelha: corrida parada.".
- **"Os pneus estão bem" só com dados e nada contra:** menos de 45 % gastos, sem furo, bolhas, pneus frios ou quentes, chuva ou pneus de chuva, e só com pneus da F1. Na dúvida, painel. Se se sabe em que volta para
  e a este ritmo lá chegam com 45 % ou mais, também não se diz: a leitura a meio ia pedir para os poupar. **Sem se saber onde para, estão bem agora:** é o que se responde se não chegam aos 60 % nas próximas 5 voltas [nosso] (`FINE_LAPS`), ou até ao fim da corrida se é antes; e o ecrã mostra com quanto acabam. (Sem
  isto, quem gastava 7 % por volta ouvia que estavam bem e, duas voltas depois, "Pneus gastos".)
  (Antes, quase toda a gente ouvia só "Tens os detalhes no painel." com pneus quase novos.)
- **Um ponto não muda a resposta.** Quem já ouviu que estão bem só deixa de o ouvir com 50 % previstos [nosso]: a conta mexe de volta para volta, e dizia uma coisa numa e o contrário na outra.
- **Os pneus são os que lá estão agora.** O ritmo de desgaste lê-se na meta. Quem os troca depois dela ouve a resposta pelo desgaste de agora, e nunca pela conta dos outros; e "Pneus gastos" só conta como dito se for
  verdade destes: o aviso do segundo jogo continua por dizer.
- **Onde perde tempo** é a curva em que perdeu mais ao todo nas últimas 6 voltas deste stint, contra a melhor passagem limpa dele. Só conta as passagens limpas: o que perdeu com uma amarela,
  atrás de um carro ou onde se lhe mandou levantar o pé não é culpa dele. Não pede um erro que se repita, e por isso também
  serve a quem erra em curvas diferentes. O anúncio da secção 5 só sai se a curva também for a pior por esta conta, e nunca no fim da volta em que ele perguntou: não ouve duas curvas diferentes com um minuto de intervalo. Se a pior zona afinal são duas curvas, não se diz a seguinte como se fosse a pior: o painel diz que essa não tem número certo, e mostra as outras. O número de cada curva é a média por volta, e abaixo de 0,06 s não se diz [nosso]. O ecrã mostra as três piores (a partir de 0,05 s: com menos lia-se "0,0 s") e, se há uma prioridade, o que fazer nela. Quem o
  ouviu não ouve o anúncio dessa curva; o conselho sai na mesma.
- **"Poupa os pneus" é uma ordem, e não uma resposta.** Só se responde com ela se já está em vigor ou se a regra dos pneus a dava agora: sabe-se onde o stint acaba, faltam 3 voltas ou mais, e ele não vai
  parar nesta volta nem vai atrás do Safety Car. Senão, painel. O mesmo para "Cuidado com a traseira". E só uma ordem tira os conselhos de travar mais tarde: quem só perguntou não os perde.
- Bateria baixa é 15 % ou menos, com a mesma conta que o ecrã ao vivo já mostra; cheia é 90 % ou mais dessa mesma percentagem (o máximo visto na sessão não conta: 70 % dizia-se cheia); a meio é de 30 a
  70 % [nosso]. Entre estas, diz-se se tem mais ou menos de metade.
- "Quero saber **como** estão os pneus" é uma pergunta. Com o tema dos pneus calado, é querer voltar a ouvir falar deles, como "quero saber dos pneus".

### As outras perguntas

Quem pergunta uma coisa que se percebe nunca ouve "Não percebi, podes repetir?". Ouve uma frase inteira já gravada, se diz mesmo o que ele perguntou e o jogo dá esse facto **agora**; senão, "Tens os detalhes no painel.", e o ecrã diz o que
se sabe. Se o jogo não o diz, o ecrã diz "O jogo não me dá esse dado."; se é a app que não sabe fazer essa conta, "Ainda não sei responder a isso.".

| O piloto pergunta (exemplos) | Ouve (ids), e quando | Vê, na língua dele |
|---|---|---|
| "Tenho danos?", "Como está o carro?" | "Dano na asa da frente." `damage.front_wing`, a partir de 20 %, como no aviso | Os dois lados da asa e o resto do carro. "Sem danos…" só com o pacote dos danos inteiro |
| "Como está o motor?" | Painel | O dano do motor e da caixa, ou que avariou |
| "Vai chover?" | "Chuva dentro de N minutos." `rain.in.*`, até 30 min; "Chuva forte." `rain.heavy`, se já chove com força | Quando, e a probabilidade. "Sem chuva prevista nos próximos N minutos" só com a previsão **desta** sessão; sem ela, "O jogo não deu a previsão." |
| "Tenho alguma penalização?" | `penalty.5s`, `penalty.10s` ou `penalty.drive_through`, só se é a única e exatamente essa | Os segundos e o que falta cumprir |
| "Quantos avisos tenho?" | `limits.count.1` a `limits.count.5` | O número |
| "Qual é a temperatura da pista?" | "Pista a N graus." `track.temp.*`, de 10 a 60 | A da pista e a do ar |
| "Tenho Overtake?" | `energy.overtake_available` ou `energy.overtake_unavailable`: o dado do motor da bateria (P3), sem o que a direção de prova desligou. "Disponível" só quando esse conselheiro também o podia dizer (com Safety Car, por exemplo, painel); "indisponível" não convida a atacar e não tem esse limite | O mesmo. Num carro de 2025, o DRS |
| "Há Safety Car, paro?", "Compensa parar agora?" | "Safety Car: boa altura para parar." `plan.sc_pit`, se a regra do conselheiro (`RaceFollow`) o dizia agora. Se é para parar nesta volta (por ordem do engenheiro ou a pedido dele), "Box nesta volta.". Sem Safety Car, a volta da janela | Se há Safety Car, e a janela do jogo |
| "Estás a ouvir-me?" | "Entendido." `prefs.ok`, e não a `radio.check`, que é a frase do início da sessão | "Estou a ouvir-te." |
| "Se parar agora, em que lugar saio?" | Painel | O lugar que o jogo prevê (`m_pitStopRejoinPosition`) e o de agora |
| "Como está o meu ritmo?" | Painel | As últimas três voltas dele, e a última do carro da frente |
| "Como estão os travões?" | Painel | Temperatura dos quatro e o dano |
| "Quanto fiz no primeiro setor?" | Painel | Os setores da última volta, da melhor e desta |
| "Quem tem a volta mais rápida?" | Painel | O tempo, e se é dele. Só depois de o jogo ter mandado as voltas de todos os que correm |
| "Que pneus tenho?" / "Que pneus ponho?" | Painel | O composto e as voltas dele. Na segunda, os que já usou, se falta usar outro, e que o jogo não diz quais pôr |
| "Quanta asa tenho?", "Mudo a asa na paragem?" | Painel | A de agora e a que está marcada para a paragem |
| "Que repartição de travagem uso?", "Mexo no diferencial?" | Painel | O valor de agora, e mais nada: nunca "passa para trás" (P5) |
| "Em que modo de energia estou?" | Painel; com o modo forte esquecido, `energy.medium`, como a "como está a bateria?" | O modo que o jogo diz |
| "Onde travo na curva 4?", "Em que mudança a faço?" | Painel | O que ele fez na volta de referência, com o número da curva. Sem número oficial, di-lo |
| "O da frente já parou?", "Quem vai parar com o Safety Car?" | Painel | As paragens dos dois carros à volta, e se estão nas boxes. Quando vão parar, o jogo não diz |
| "Como estamos?" | Painel | Lugar, voltas, distâncias, combustível, pneus e, se os há, danos, penalizações e chuva |
| "O Hamilton tem danos?", "Quem foi penalizado?", "Que pneus tem o da frente?" | Painel | "Dos outros carros só sei a distância e as paragens." |
| "O undercut funciona?", "Quem ganha?", "Quando sai o Safety Car?", "Isso dá penalização?" | Painel | "Ainda não sei responder a isso." |

- **Nunca "sem danos", "sem penalizações" ou "sem chuva" por falta de dado.** Os outros jogos traduzem-se com zeros onde não dizem nada: quase tudo isto é só do F1 25. Neles responde-se com as voltas dele, a chuva, o piso, as
  temperaturas e a volta de referência. O que deixou de chegar há 5 s já não se sabe (também os danos, o setup, a repartição e o modo de energia), e a ver outro carro também não. As voltas já feitas não envelhecem.
- **O que é de outro carro nunca se responde com o que é do piloto.** Um nome com maiúscula, "quem", "alguém", "ele", "o da frente" ou "o carro atrás de mim" são de outro. "Tenho danos por causa do Hamilton?" é dele. Sem a maiúscula não se
  sabe se é um nome, e nessa dúvida pede-se para repetir.
- **"A minha melhor volta da corrida"** é a dele; "a melhor volta da corrida" é a de todos. **"Quantas voltas ainda têm os pneus?"** é quanto duram; "quantas voltas têm os pneus?" é a idade. **"Desliga os avisos"** não pergunta pelos
  limites de pista.
- **As penalizações e os avisos contam com dois pacotes seguidos iguais**, como no diretor desportivo.
- **A mesma frase não se ouve duas vezes.** Se o engenheiro ia dizer sozinho o que ele perguntou, o aviso sai da fila; e o contrário também. Se cortou uma frase para perguntar por ela, ouve-a
  do princípio e a resposta igual sai da fila.
- **Uma ordem é sempre uma ordem.** "Paro com o Safety Car?" é uma pergunta, "vou parar se chover" não pergunta pela chuva. Uma frase que manda e pergunta ("vou às boxes, que pneus ponho?") continua a pedir para repetir: não se
  faz metade do que ele disse. O reconhecimento nem sempre escreve a vírgula, por isso vale o mesmo com "e", com "mas" ou sem nada ("vou às boxes que pneus ponho"), e por qualquer ordem (`voice_request/juntas.rs`). A dúvida
  também fica: "I will box, will it rain?" e "¿Entro si llueve?" continuam a perguntar se para.
- Nos assuntos novos não há "a pergunta mais parecida pelo som": ou se percebe à letra, ou se pede para repetir.
- "Quanto fiz no primeiro setor?" ouvia o tempo da última volta, e "Que pneus devo pôr na paragem?" ouvia quando parar. Já não.

### A pergunta e a leitura do P4: a mesma verdade, uma só vez

As duas usam as mesmas contas (`Stint::asks`) e a mesma dúvida (`pneus_por_ver`). Quem pergunta ouve **sempre** a resposta; o que muda é o que o engenheiro diz depois por si.

| O que ele ouviu como resposta | O que acontece à leitura |
|---|---|
| "Os pneus estão bem." | A que esperava pela vez sai da fila. Não se diz outra vez neste jogo de pneus, enquanto for verdade |
| "Poupa os pneus" ou "Cuidado com a traseira", quando o engenheiro o ia dizer agora | Sai da fila, e a ordem fica em vigor como se ele a tivesse ouvido por si |
| O mesmo, com os pneus calados, ou a leitura a meio em "só o essencial" | Só respondeu: não é uma ordem, e não conta como dita |
| "Pneus gastos" | Não se diz outra vez neste jogo de pneus |
| "Tens combustível para mais N voltas." | A leitura que esperava sai da fila, e a seguinte conta 4 voltas a partir daí. Não gasta a leitura a meio da corrida nem adia "Poupa combustível" |
| "Poupa combustível" | A ordem fica em vigor, a que esperava sai da fila, e a seguinte conta 3 voltas a partir daí |
| A distância para um carro | A leitura que esperava sai da fila, e conta como uma: a seguinte para esse carro só com outro carro, meio segundo de diferença, ou se ele se aproxima. A do outro carro não espera por esta |

- **Um número de voltas quer sempre dizer que chega ao fim.** Se não chega, a resposta é a ordem e o painel diz quanto falta ("Combustível para mais 12,3 voltas. Falta para 1,4 voltas."); e nem a leitura a meio
  da corrida o diz.
- **A resposta do combustível nunca o faz deixar de poupar.** Enquanto só chega por estar a poupar, a resposta é a ordem ("Poupa combustível, levanta o pé antes das travagens.") e o painel diz "Combustível: só chega se
  continuares a poupar.". Se nunca se mediu quanto gasta sem poupar com a pista assim, o painel não diz "só": diz que a poupar chega, e que sem poupar ainda não se mediu. Quando já chega, ouve o mesmo número de "já chega" (o que dá a quem deixar de poupar) e isso conta como dito, se dá para as voltas que faltam. Nessa volta e nas duas seguintes, o número continua a contar
  com o que ele gastava antes de poupar: a média medida ainda é a de quem poupava.
- **Respondeu sobre a paragem:** com "box", "fico em pista" ou "mais uma volta" saem da fila, sem voltar, "Última volta da janela", o lembrete "Box nesta volta." e tudo o que ele cortou para responder. O que ele ainda não ouviu
  diz-se na mesma: "Está a chover: paramos para intermédios." sempre, e "Safety Car: boa altura para parar." se não disse "box". Se só disse que para noutra volta, sai só o que ele cortou.
- **Um furo enquanto as duas esperam:** a leitura sai da fila e a resposta passa a painel.
- **Um flashback** para antes do pedido de paragem e da leitura desfaz os dois: a leitura volta a contar com a janela do jogo e diz-se uma vez, na volta certa. Para depois do pedido, este fica.

### O pedido de paragem

1. "Box" vale para esta volta. "Vou parar" guarda a intenção e espera pela volta ideal da janela (se o jogo a mudar, muda com ela); se a janela não se sabe ou já abriu, vale para a volta seguinte. **Na volta em que o engenheiro o manda
   parar** (em baixo), "vou parar" é a resposta a isso, antes ou depois de ouvir a ordem: vale para essa volta (depois dos 85 %, para a seguinte). Sem volta em que parar (fora de corrida, ou depois da última), responde-se na mesma e não há
   lembrete.
2. **Enquanto a intenção vale, calam-se** os conselhos de ritmo e de pneus na volta da paragem, e "levanta o pé antes da curva N". A frase geral do combustível fica: é sobre chegar ao fim. Depois da paragem ouve-se
   "Volta de saída, aquece os pneus.". **Os pneus contam-se até à volta que ele disse**, e não até à do jogo: a uma ou duas voltas dela não se diz "Os pneus estão bem." nem "Poupa os pneus", e o que esperava
   pela vez sai da fila. Se afinal não para, volta-se a dizer o que for verdade.
3. **Lembrete "Box nesta volta.":** só na volta certa, entre 60 % e 85 % da volta [nosso], pelo menos 20 s depois do pedido, uma vez por volta e no máximo em 2 voltas: a que ele pediu e,
   se não parou, a seguinte. Se o pedido chegar depois dos 85 %, passa para a volta seguinte. Nunca com o carro já nas boxes.
4. Se nessa volta já se disse "Última volta da janela: para nesta volta.", não há lembrete, e ao contrário também não.
5. **A intenção apaga-se** ao entrar nas boxes, com "afinal não", em sessão nova, com bandeira vermelha, ao cortar a meta no fim e num flashback para antes do pedido. Um flashback desfaz só o que veio
   depois desse ponto: se ele tinha pedido antes e o que apagou o pedido foi depois, o pedido volta a valer.
6. **Conta o que ele quer, e não a primeira palavra.** Em "não paro nesta, paro na próxima" e "afinal não, vou parar agora" há um pedido. Dizer porque para ("os pneus estão gastos, vou às boxes") não é
   perguntar pelos pneus.
7. **Insistir não muda a volta.** "Vou parar" depois de "box" fica com a volta que ele já tinha pedido. Só a mudam dizer outra volta, "box" ou "afinal não".
8. **"Mais uma volta"** e "não paro nesta volta" passam para a volta seguinte uma paragem pedida para esta (ou para antes). Sem nada pedido, só calam "Última volta da janela" nessa volta.
9. **Quem disse que fica em pista** não ouve "Última volta da janela: para nesta volta.", até voltar a pedir uma paragem. Quem pediu uma volta que ainda está para vir também não: era mandá-lo parar contra o que escolheu. As outras frases do plano (janela aberta, Safety Car, chuva) continuam.
   **Quem já pediu uma paragem** não ouve "Janela de paragem aberta."; se afinal não para, ouve-a.
   Também não ouve as ordens do engenheiro (em baixo).
10. A resposta a um pedido de paragem tem a sua chave (`voice_reply.box`): uma pergunta ou uma frase que não se percebeu não a substituem. Só outra frase sobre a paragem. Ao entrar nas boxes retira-se,
   mas ao que ele pede já lá dentro responde-se.

### A ordem de parar, por iniciativa do engenheiro

Só em corrida, no F1 25 (é quem dá a janela), e só com frases já gravadas nas 4 línguas. Em que volta, decide `engineer/src/stop_orders.rs`; onde se diz, `pipeline/src/conselheiros/boxes.rs`. Antes disto, com uma janela
de uma volta só ouvia-se "Janela de paragem aberta." e mais nada até ao fim.

1. **Duas voltas antes da volta ideal** do jogo: "Paramos na volta doze.". Uma vez por janela. Se o jogo mudar a volta depois de ele o ouvir, só se diz outra vez se mudou 2 voltas ou mais e ainda faltam pelo menos 2.
   Mudou só uma: vale a que ele ouviu. **Se perguntou antes** "quando paramos?", ouve-a na mesma duas voltas antes; se perguntou já nessas duas voltas, não se repete. **Nos primeiros 30 s depois de as luzes se apagarem** [nosso] não se diz,
   e na volta 1 espera-se pela meta: ainda não se sabe onde ele trava, e a frase podia calhar em cima disso. Só se a ideal for a 2 é que se diz na volta 1.
2. **Na volta ideal, entre 60 % e 85 %:** "Box nesta volta.". Vale para uma janela de uma volta e para uma larga: a volta ideal é a que o jogo recomenda. Se não couber nessa volta, diz-se numa das
   seguintes, enquanto a janela estiver aberta (ou só na seguinte, se era de uma volta).
3. **Quem vai ouvir a ordem, ou já a ouviu, não ouve "Janela de paragem aberta.":** eram duas frases a dizer o mesmo. Essa fica para quem não a pode ouvir (disse que fica em pista numa volta de antes) e para quem está em modo Qualificação.
   Quem ia ouvir a ordem e diz que fica em pista já decidiu, e também não a ouve. Com a corrida parada (bandeira vermelha) não se diz nem ela nem "Última volta da janela".
4. **"Última volta da janela: para nesta volta."** continua, só para a primeira paragem, a quem não parou nem pediu uma volta mais à frente.
5. **Não parou e os pneus já passaram os 60 %** ("gastos"): "Box nesta volta." outra vez, de duas em duas voltas, no máximo 3 vezes, e nunca nas últimas 3 da corrida.
6. **O que ele diz manda mais.** "Fico em pista", "afinal não paro" ou outra volta calam logo estas ordens, e tiram-nas da fila. Só "fico em pista" e "afinal não paro" as calam até ele voltar a pedir. Quem pediu uma volta ouve o lembrete
   dela, e não a ordem, nessa volta e na seguinte; se não parou e tem os pneus gastos, o engenheiro volta a chamá-lo duas voltas depois do último lembrete. "Não paro nesta volta", na volta da ordem, passa a paragem para a seguinte.
7. **Nunca duas vezes na mesma volta**, venha de onde vier. Só a ouve outra vez se perguntar "quando paramos?": é uma resposta. Nunca com o carro nas boxes, nem a quem terminou, abandonou, foi desclassificado ou está a ver outro carro
   (a esses também não se fala da janela). Com o Safety Car em pista não se anuncia uma volta que está para vir:
   vale "Safety Car: aproveita para parar.".
8. **É do plano, não é segurança.** O carro ao lado, as bandeiras e as penalizações passam à frente. Espera até 10 s por um sítio onde caiba antes da travagem, depois diz-se fora de uma curva, e caduca nos 85 % da volta. Um flashback
   para antes repõe o que houver a repor.
9. **Na volta da ordem** calam-se os conselhos de ritmo e de pneus e "levanta o pé antes da curva N", como na volta que ele pediu (regra 2 de cima). "Poupa os pneus" e "Os pneus estão bem." contam os pneus até essa volta.
10. **Segunda paragem.** Valem as mesmas regras se o jogo der uma janela nova: a volta ideal tem de vir 5 voltas ou mais depois da última paragem **e** da volta ideal que valia antes, antes das 3 últimas, e já ser a mesma na volta anterior.
    Cinco voltas [nosso] é o que já se trata como uma paragem recente: menos do que isso é a mesma janela a andar um pouco, ou a de quem parou antes dela. Na dúvida não se diz nada.
    ⚠️ **Por confirmar no jogo** o que a janela passa a ser depois da primeira paragem. Para se saber, a sombra guarda em cada volta depois de parar a janela que o jogo dá (`paragem.janela_depois`: `ideal`, `ultima`,
    `paragens`, `parou_na`, e `vale`, 1 se as ordens contavam com ela).
11. **Pneus novos sem o jogo contar uma paragem** (pode ser o caso com a bandeira vermelha, ⚠️ por confirmar no jogo) valem como uma paragem para tudo isto, e também para as respostas e para as contas dos pneus: não se manda parar quem
    acabou de receber pneus novos. Vê-se pelo desgaste do pior, que desce mais de 1 ponto com o carro em pista. Não conta antes da partida (ainda se escolhem os pneus) nem a meio de um flashback, e um flashback para antes da troca desfá-la. Se o
    jogo contar a paragem logo a seguir, é a mesma. Fica na sombra em `paragem.pneus_sem_paragem` (`antes_pct`, `agora_pct`, `paragens` e `vermelha`, 1 se houve bandeira vermelha nesta corrida). Com os mesmos pneus, a paragem continua por fazer
    e a ordem que não se ouviu diz-se na volta do recomeço.

O que se ouve sobre parar, em 22 voltas com os pneus a perder 4 % por volta, sem ele parar [sim]:

| Janela do jogo | Volta 10 | Volta 12 | Depois |
|---|---|---|---|
| (12, 12) | "Paramos na volta doze." | "Box nesta volta." | "Box nesta volta." na 16 e na 18 |
| (12, 15) | o mesmo | o mesmo | "Última volta da janela: para nesta volta." na 15, "Box nesta volta." na 17 |
| (12, 22) | o mesmo | o mesmo | "Box nesta volta." na 16 e na 18 |

### Antes de parares

**O que se vê antes de parar (só factos do jogo, sem conselho; F1 25, em corrida):** a volta que ele pediu, a janela de paragem, os compostos já usados e "Falta usar outro composto" quando a regra dos dois
compostos se aplica, o pneu mais gasto, o dano na asa, e a asa de agora ao lado da asa escolhida para a paragem. O jogo não diz se aplica essa regra: conta-se com ela só a seco, com pneus da F1 e se
o jogo deu uma janela de paragem nesta corrida. ⚠️ Por confirmar no jogo. "Mais asa" ou "menos asa" só depois de a subviragem do P5 estar confirmada.

### Defeito a corrigir: uma queixa nunca cala um tema (PR à parte, já)

Hoje, "Os pneus não têm aderência" desliga os avisos de pneus e fica guardado no ficheiro. A regra nova: só se cala um tema com **negação e verbo de falar**
("não me fales de", "não me digas nada de", "não quero saber de", "para de falar de", "deixa de falar de", "chega de avisos de"). Mais nada cala.

Se a frase tem um tema e uma negação sem verbo de falar, é uma **queixa**. Se houver um conselho aberto desse tema (e da curva dita, se disser o número), larga-se e responde-se
"Entendido.". O mesmo se ele ouviu há menos de uma volta o que essa curva lhe custou (se só ouviu o tempo, sem a causa, serve uma queixa da travagem, da velocidade ou do acelerador): até ao fim da corrida só se fala dela se ele perguntar (`voice_request::complaint`, só em corrida); senão, "Não percebi, podes repetir?". Nunca se promete o que não se fez.

Os temas já calados por engano não se ligam sozinhos: mostram-se na janela ("Temas calados: Pneus, Travagem", com um botão "Voltar a ligar" em cada um).

### O que o reconhecimento escreve mal
O texto lê-se primeiro à letra. Em palavras com menos de 10 letras não se aceita nenhum erro de letra. Só o que assim não se percebe passa por isto:
1. **Lista fechada de trocas por língua** (`voice_request/trocas.rs`): "fox" por "box", por exemplo. Tirada de gravações de teste com vozes sintéticas, nunca inventada à secretária. É a única
via que vale para ordens, e só se a frase inteira ficar um pedido de paragem. Não muda o modo nem aceita o número de uma volta.
2. **A pergunta mais parecida pelo som** (`voice_request/parecido.rs`), com um limite e uma margem para a segunda. Só dá perguntas: "passo na próxima volta" está quase colado a "paro na próxima volta".

Na dúvida não é uma ordem, e o engenheiro pede para repetir. Também isto saiu de gravações de teste:
- **Pode ser o contrário do que ele disse** (`falas/paragem.rs`, listas `talvez_…`): "I won't box" ouve-se "I will box" ou "I want box", "don't box" ouve-se "the box", "nã vou parar" ouve-se "na vou parar",
"nem vou parar" ouve-se "e vou parar". Quem quer parar diz "I'll box" ou "vou parar", e isso percebe-se.
- **Só para se acontecer alguma coisa:** "vou parar se chover", também mal escrito ("vou parar de chover", "vou às boxes chover", "voy a boxes y llueve"), e "só vou às boxes com chuva" ("solo… con", "only… in the rain"). "Vou às boxes com danos" é um pedido.
- **Um "não" colado ao pedido:** "no need to box", "no reason to stop" e "no pit stop" são recusas. Outro "no" sem pausa antes de um pedido para parar ("no going to box") não dá ordem; "no, box!", com pausa, dá.
- **Um "não" que é do motivo:** em "vou às boxes, não tenho aderência" ou "box this lap, no grip", para. Sem a pausa ("box não tem aderência") tanto pode ser uma coisa como a outra: nunca se responde "Fica fora.".
- **Fala de outro carro** (`sobre_ele`): "o da frente está em modo atacar" não muda o modo, e "ele vai mais depressa" não muda a voz. O que ele pedir antes, ou noutra parte da frase, vale.

Quando se sabe que ele falou de parar, e não se sabe se para, é `VoiceRequest::UnsureStop`: ouve "Não percebi, podes repetir?" e o ecrã diz-lhe com que palavras se percebe, sem escrever o que ele disse.

"Não percebi, podes repetir?" não diz nada da corrida, e por isso cede (`Message::yields`): um aviso de segurança ou de regras corta-a e não espera pelo intervalo depois dela. Cortada, volta a dizer-se: ele tem de saber que não foi
ouvido. Se entretanto ele repetiu e já se percebeu, sai da fila.

### Uma frase sem o princípio
"Não vou às boxes" sem os primeiros 100 ms é "Vou às boxes". Se já se falava quando o som começou (`stt/src/onset.rs`; um estalo do botão ou uma respiração, com silêncio a seguir, não contam), ou se o som parou a meio, a frase pode vir cortada:
- **O que decide a paragem não se aceita** (box, vou parar, na volta 12, fico em pista, nesta volta não, cancela; `VoiceRequest::decides_stop`). Ouve "Não percebi, podes repetir?", e o que já estava combinado fica como estava.
- **O resto faz-se na mesma:** perguntas, "repete", queixas e preferências.

O sinal vem com o texto (`Heard::cut`) e entra por `Pipeline::on_driver_said_cut`.

Para a voz do engenheiro, nas colunas, não parecer a do piloto, a frase que se está a dizer cala-se no instante em que ele carrega no botão (`Pipeline::take_hush`), sem esperar os 350 ms de um toque. Um aviso crítico acaba de ser dito. Se afinal
era um toque, a frase diz-se outra vez do princípio.

### Ainda não há quem o ouça
O modelo da voz pode estar a descarregar (415 MB; com o jogo ligado vai a 0,5 MB/s e leva uns 14 minutos), a descarga pode ter parado ou falhado, ou o PC pode não servir. Até 28/12/2026 quem falava ouvia silêncio, por regra. **A regra mudou:** calado, ele fica sem saber se o "box" dele valeu.
- Da **primeira vez em cada sessão** que fala, ouve "Tens os detalhes no painel." (`summary.see_panel`). Só conta se a ouvir até ao fim: se ele insistir no botão a meio, a voz cala-se e a frase diz-se da próxima vez que ele falar. Depois disso já sabe, e o botão só cala e repete.
- O **ecrã ao vivo** escreve o porquê por cima do rádio, logo que ele começa a falar e até haver quem o ouça (ou começar outra sessão): "Ainda não te ouço: falta descarregar 60 %.", ou a razão certa (descarga parada, internet, servidor, disco cheio, ficheiro estragado, processador). A percentagem anda com a descarga. A janela da app diz o mesmo no cimo, enquanto durar, mesmo que ele não fale.
- **As duas coisas ou nenhuma.** Sem o porquê no ecrã (o ecrã ao vivo não arrancou, ou só falta 1 ou 2 segundos para o modelo estar pronto), a frase não se diz. Se o modelo ficar pronto antes de ela sair, também não.
- Cede como "Não percebi, podes repetir?": um aviso de segurança ou de regras corta-a e não espera por ela. "Repete" depois dela é a frase de antes.
- **Nunca "podes repetir?"**, porque também não se ouvia, e nunca "🎙 A ouvir-te…" no ecrã (`Pipeline::set_listener`).

Código: `on_driver_with_no_listener` (pipeline), `Vista::porque` (`app/src/ouvido.rs`), `falou_para_ninguem` e `avisar` (`app/src/agent.rs`), evento `aviso` do ecrã ao vivo (`live/src/aviso.rs`), textos `aviso.*` em `docs/localizacao/textos-app.md`.

### Uma frase que não é dele
As frases do próprio engenheiro, apanhadas das colunas, não são pedidos (`voice_request/eco.rs`). "Box, box" e "Modo corrida" são iguais às do piloto e não se distinguem pelo texto. Às vezes, numa
palavra só, o reconhecimento escreve noutro alfabeto ("Бокс" por "box"): o texto chega como veio, e a lista sabe lê-lo.

### Contratos

`engineer/src/voice_request.rs`
```rust
pub enum Question { Fuel, GapAhead, GapBehind, LastLap, BestLap, PitWindow, Tyres, TyresLast, Battery, WhereLosing, Race, Other(Subject) }
/// Danos, chuva, penalizações, setup… (`voice_request/assuntos.rs`; as palavras em `assuntos/{pt,es,en}.rs`). `Question::ALL` são só as onze primeiras.
pub enum Subject { Pace, Damage, Engine, Rain, Penalties, TrackLimits, Rejoin, TrackTemp, Track, Brakes, Sectors, FastestLap, TyresNow, TyresNext, WingSetup, Overtake,
    EnergyMode, SafetyCar, StopNow, Report, Corner(Option<u8>), BrakeBias, Differential, OthersStop, Radio, NotYet }
pub enum StopLap { Lap(u8), In(u8), WindowEnd }
pub enum VoiceRequest { Repeat, BoxNow, BoxNextLap, BoxOn(StopLap), WantsStop, StayOut, NotThisLap, Cancel, HowToStop, Ask(Question), AskOtherCar, Complaint { topic: Topic, corner: Option<u8> }, Command(&'static str), Free(String), UnsureStop, Unknown }
```
As perguntas estão em `voice_request/falas.rs`, os pedidos de paragem em `falas/paragem.rs` e as palavras das 4 línguas em `falas/palavras.rs`. "quero parar", "vou parar", "quiero parar" e "I want to box" têm de ser vistos **antes** da lista de palavras que bloqueiam
(`BLOCK_PT` tem "para", "pare" e "parar"; `BLOCK_ES` tem "parar").

`engineer/src/answers.rs` (novo, puro)
```rust
#[derive(Default)] pub struct Facts { pub lap: u8, pub measures_fuel: bool, pub fuel_laps: Option<f32>, pub position: u8, pub ahead_ms: Option<u32>, pub behind_ms: Option<u32>,
    pub last: Option<u32>, pub best: Option<(u8, u32)>, pub no_valid_lap: bool, pub pit_window: Option<(u8, u8)>, pub pit_stops: u8, pub asked_stop: Option<u8>, pub late_in_lap: bool,
    pub fuel_only_saving: bool, pub fuel_unmeasured: bool, pub fuel_short: bool, pub fuel_to_go: Option<f32>, pub laps_to_go: Option<u8>,   // só chega por estar a poupar; não chega; o que falta
    pub tyres_said_fine: bool, pub compares_corners: bool, pub losses: Option<Losses>,                          // `Losses { worst: [Option<(curva, ms por volta)>; 3], unnamed: Option<ms> }`: a pior zona não tem número
    pub wear: Option<[f32; 4]>, pub tyres_worn: bool, pub save_tyres: bool, pub rear_tyres: bool, pub tyres_doubt: bool, pub tyres_end: Option<(Option<f32>, f32)>, pub tyres_soon: Option<f32>, pub battery_pct: Option<f32>,
    pub battery_lap: Option<(f32, f32)>, pub mode_left_on: bool,         // da bateria (P3): gasto e recuperado (MJ) na volta que acabou; modo forte esquecido
    pub just_lost: Option<(u8, f32)> }                                   // a curva que ouviu há pouco que lhe custou tempo, e os ms
pub struct Answer { pub say: String, pub screen: String }             // `say` tem sempre áudio: o pior caso é "Tens os detalhes no painel."
pub fn answer(q: Question, f: &Facts, recorded: &Recorded, lingua: Lingua) -> Answer;
pub enum Stop { Now, OnLap(u8), WaitsFor(u8), NoReminder }
pub fn stop(when: Stop, f: &Facts, recorded: &Recorded, lingua: Lingua) -> Answer;      // e `stay_out`, `not_this_lap`, `other_car`, `nothing_to_repeat`, `unsure_stop`
/// Perguntas que se podem anunciar nesta língua, com o que está gravado.
pub fn announced(recorded: &Recorded) -> Vec<Question>;
```
`Facts.more: More` (`answers/assuntos.rs`) leva os factos das outras perguntas: cada um é `None` se o jogo não o deu. Quem os junta é `pipeline/src/pedidos/assuntos.rs`.
Uma distância a 0 quer dizer "não se sabe" (é o que chega nos outros jogos), nunca "colado".

`pipeline/src/pedidos.rs` (novo): recebe `on_driver_said` e guarda a intenção (a volta em que vale) e as últimas 16 mudanças dela, com o sítio de cada uma, para um flashback as desfazer. É o último dos seis conselheiros: o que ele pediu vale mais do que o que os outros iam dizer. Em `lib.rs` ficam as
ligações. As respostas usam `Message::reply()`, cada pergunta com a sua chave (`voice_reply.fuel`…), e as da paragem com a delas (`voice_reply.box`).
`Pipeline::escrito(&Message)` dá o texto do ecrã de uma frase; `ultima_resposta()` dá-o logo que ele pergunta; `paragem()` dá os factos de antes de parar.
`stt`: o modelo é o Parakeet (`model.rs`), num ficheiro nosso de 415 MB (release `modelo-voz-1`), num processo à parte (`helper.rs`) de cerca de 110 MB de memória, carregado durante a corrida. Não leva lista de palavras a favorecer: com ela percebia-se menos em es e en e havia mais trocas.
O microfone (`mic.rs`) tem uma thread própria, com a mesma regra do modelo: com o jogo a enviar dados (também em treinos e na qualificação) e até 1 minuto depois, e com o botão ligado (ou depois de ele já ter falado), fica preparado, **parado**; o botão só o liga. Cada pergunta tem a sua captura, que nasce vazia, e
fecha-se 200 ms depois de largar o botão, ou logo que o engenheiro vá falar. Só fica preparado o que se sabe ligado por USB ou à placa do PC: uns auscultadores Bluetooth, ou um microfone que não se saiba como está ligado, nunca ficam abertos fora do botão. Sem conseguir preparar, abre-se com o botão, como antes.
O que se perceber mais de 4 s depois de ele largar o botão deita-se fora (`listener.rs`, `TOO_LATE`), e um pedido sem resposta não se tenta outra vez. Não se espera por ela: passados os 4 s, `try_heard` diz que não se ouviu, e de
quem é a culpa (do microfone, se ainda não tinha entregado som nenhum; senão, do reconhecimento). As respostas leem-se também sem pacotes do jogo. Sempre que não se percebe nada, `on_driver_not_heard` responde
"Não percebi, podes repetir?"; à terceira vez seguida, a janela diz o que ver.
App: `ouvido_descarregar(bool)` pára ou continua a descarga do modelo, e a escolha fica guardada. `Status.sem_ouvido` diz porque é que ainda não há quem o ouça, e `Status.formato` que o jogo envia um formato que a app não lê, ou é um F1 anterior ao F1 25 (aí `jogo_ligado` é falso; fica assim com o jogo em pausa, até chegarem pacotes que se percebem). `Status.calados: Vec<Tema>`, comando `ligar_tema(id)`, `Status.paragem` com os factos de cima (cartão "Antes de parares", escondido quando não há nada).

### Ficheiros
`engineer/{voice_request,voice_request/{falas,falas/paragem,falas/palavras,formas,trocas,parecido,eco,juntas,assuntos,assuntos/{pt,es,en}},answers,answers/assuntos,stint}.rs`, `pipeline/src/pedidos.rs`, `pipeline/src/pedidos/assuntos.rs`, `pipeline/src/{lib,conselheiros,especialistas}.rs` (as ligações), `stt/src/{model,helper,recognizer,mic,listener,onset}.rs`, `app/src/{main,agent,ouvido}.rs`,
`app/ui/{index.html,app.js,textos.js}`, `docs/localizacao/textos-app.md`. A correção da queixa: `engineer/src/prefs.rs`.

### Testes
- As três queixas provadas não calam nada, nas formas de pt-PT e pt-BR. As frases que hoje calam de propósito (testes atuais de `prefs.rs`) continuam a calar.
- Frases com duas partes, com o motivo, com outra volta e com outro carro, nas 4 línguas, e o que não é nada disto (`OUTRAS` e `NADA` nos testes das falas).
- 15 falas por língua para cada pedido novo. 10 falas que **não** são "box": "não quero parar", "não dá para parar aqui", "para de falar".
- **Nenhuma resposta a um pedido de paragem é só "Entendido."**, nem contém `pit.box`, `pit.box_this_lap` ou `pit.on_lap`.
- `say` tem áudio em todas as perguntas, nas 4 línguas, com dado e sem dado, com e sem as frases novas.
- "Box" aos 90 % da volta: lembrete só na volta seguinte. Na última volta da janela: uma das duas frases, nunca as duas.
- Duas corridas seguidas: a intenção da primeira não passa para a segunda. O mesmo com bandeira vermelha e flashback.
- Depois de parar, "quando paramos?" nunca responde com a volta ideal da primeira paragem.
- Quem erra cada volta numa curva diferente não ouve conselhos, e ouve onde perdeu mais quando pergunta. Um aviso cortado pelo botão volta a dizer-se; um conselho não.
- Uma frase que pode vir cortada nunca muda a paragem combinada, e as perguntas têm resposta na mesma.
- "Não percebi, podes repetir?" e um aviso ao mesmo tempo: o aviso sai como se ela não existisse, e ela diz-se depois. Com o microfone preso a abrir, ouve-se aos 4 s, uma vez por pergunta.
- Sem quem o ouça: "Tens os detalhes no painel." uma vez inteira por sessão (cortada pelo botão, volta quando ele falar outra vez), só com o porquê no ecrã, sem atrasar um aviso, e nunca "podes repetir?".
- Se o volante se desligar logo a seguir a calar um aviso, o aviso volta a dizer-se.
- O microfone, com um falso: não guarda nada antes do botão nem depois do fim, larga tudo no fim da corrida, abre-se na hora se o que estava preparado falhar, e nunca ficam dois ligados.
- A voz cala-se ao carregar no botão, menos num aviso crítico; depois de um toque a mesma frase diz-se do princípio, uma vez.
- Cortado o aviso da paragem e respondido "box" ou "fico em pista", com o reconhecimento a demorar de 0,3 a 3 s: o aviso não se diz outra vez, e a frase a seguir é a resposta. Cortado e "repete": uma vez.
- `engineer/src/stop_orders.rs` e `pipeline/src/tests/boxes.rs`: a ordem de parar, regra a regra; `corrida_inteira/paragens.rs`: as janelas de uma volta, estreita e até ao fim, nas 4 línguas e nos três níveis de conversa, duas paragens, 5 voltas sem
  janela e com ela logo na 3, "fico em pista" antes e depois da ordem, e "vou às boxes" como resposta a ela.
- `pipeline/src/tests/pedidos_e_pneus.rs`: tudo o que se cruza com o P4 (a mesma frase uma só vez, a ordem em vigor, o combustível a poupar, a volta da paragem, a paragem daqui a poucas voltas e o flashback que desfaz as duas coisas).

- `engineer/src/voice_request/testes_perguntas.rs`: as 102 perguntas fixas em pt-PT e 64 em cada uma das outras línguas, com o assunto de cada uma, mais 335 formas de as dizer, e as frases que **não** são perguntas destas (ordens,
  conversa, comentários). Escritas por nós: nenhuma é de um piloto.
- `engineer/src/voice_request/testes_de_quem.rs`: de quem se fala (o piloto ou outro carro), o que se manda e se pergunta na mesma frase, e as perguntas com as palavras umas das outras.
- `pipeline/src/tests/assuntos.rs`: sem dado, com outro jogo e a ver outro carro nada se afirma, nos 26 assuntos; o que cada frase gravada exige; o que deixou de chegar já não se diz; o que é de outro carro não se responde com o dele; e nenhuma pergunta mexe na paragem.

### O que confirma no jogo
O que a janela de paragem passa a ser depois da primeira paragem (a sombra `paragem.janela_depois` guarda-o). Se o jogo conta como paragem a troca de pneus com a bandeira vermelha (se não contar, fica uma linha em
`paragem.pneus_sem_paragem`).
Das outras perguntas: se o lugar previsto (`m_pitStopRejoinPosition`) acerta, se é para quem pare já ou na volta ideal, e quando vem a 0; se a chuva começa no minuto da previsão; se o histórico das voltas de quem desistiu continua a chegar; e se as temperaturas dos travões fazem sentido.
Quantos ms passam entre o botão e o primeiro som (está no registo que vai em "Reportar problema"), e o acerto com um piloto a falar e o jogo a correr (os testes usam vozes sintéticas); se `next_front_wing` muda quando ele mexe na asa no
menu das boxes; e se a regra dos dois compostos se aplica nas corridas em que o jogo dá uma janela de paragem.

---

## 7. P3, bateria

### Antes de construir: a análise das voltas guardadas
Desde a 0.2.3 a app grava em cada volta, de 5 em 5 metros, a energia (canal 3), o modo (4), a potência elétrica (6), a asa ativa (8) e o Overtake ativo (9), além da velocidade e dos pedais.
**Não é preciso esperar por corridas novas:** corre-se a regra "ficou sem bateria numa reta" sobre essas voltas, fora do repositório e só em leitura, e veem-se 20 a 30 casos à mão.

- Se 8 em cada 10 casos estiverem certos e nenhum disser uma coisa falsa, a frase passa a falar (`RAN_OUT`).
- Se não, fica em sombra, e o resumo do fim diz só o facto.
- A mesma análise responde a: quanto recupera ele por volta, e em que retas acaba a bateria. Os valores de repartição e de diferencial ficam para o P5: a ferramenta não os mostra.

**Por fazer (27/12/2026):** faltam os ficheiros das voltas guardadas do piloto, e só ele os pode dar. Por isso a frase continua em sombra. A ferramenta está pronta e só foi vista com voltas inventadas:
`cargo run --release -p drivingai-pipeline --example bateria_nas_voltas -- <pasta> [números das sessões]` (dentro de `agent/`).
Lê a pasta da fila da app ou uma cópia dos ficheiros do servidor, sem rede e sem escrever nada. Diz, reta a reta e volta a volta, onde ficou sem bateria e se a regra falaria. É a mesma regra da corrida (`RanOut`), e não outra igual.
As voltas são dados pessoais do piloto: corre-se fora do repositório, e o que sai dela não se junta a ele.

- **Só contam corridas com carros de 2026**, que é onde a regra vale: num treino ou na qualificação gasta-se a bateria de propósito. Na fila da app é o `sessao.json` que o diz; as outras sessões mostram-se à parte.
- **As cópias do servidor não dizem que sessão foi.** Mostram-se, mas ficam fora do total até o piloto as confirmar: escrevem-se os números delas depois da pasta.
- **Um ficheiro estragado pode não se notar**, porque os formatos não têm soma de controlo. Recusa-se uma volta com os canais de outra (número, pista ou tempo diferentes),
  e fica de fora, com aviso, a volta em que a carga salta mais do que é possível entre dois pontos (mais de 500 kW e 150 kJ de folga [nosso]; o regulamento de 2026 fica nos 350 kW).

O que não está gravado, e por isso não se pode confirmar assim: o limite de recuperação da volta, quando o Overtake fica disponível, as distâncias que o jogo publica, os pneus de cada volta, onde iam os outros carros,
e se havia Safety Car ou bandeira amarela.
Na ferramenta, uma volta "parecida" é só a que saiu da curva à mesma velocidade: um caso com carros à volta tem de se ver à mão. As curvas têm lá o número da ordem das travagens, que pode não ser o oficial: valem os metros.

### O que o piloto ouve já

| Situação | Frase (ids) | Quando | Quando se cala |
|---|---|---|---|
| O Overtake ficou disponível e há bateria para o usar | "Overtake disponível." `energy.overtake_available`. Com o sítio certo: + `energy.overtake_use_exit` + `corner.end.8` | Na primeira reta, uma vez por abertura e no máximo de 2 em 2 voltas | Já ativo; carro ao lado; bandeira amarela; Safety Car; qualificação; menos de 15 % de bateria; Overtake desligado pela direção de prova (`OVDI`); ele usou-o sozinho nas 2 últimas aberturas |
| Modo forte esquecido | "Volta ao modo de energia médio." `energy.medium` | Regra em baixo | Overtake ativo, ou disponível e por usar; piloto em modo Atacar ou Defender; carro a menos de 1,5 s, ou não se sabe onde andam; carro ao lado; bandeira amarela; 2 últimas voltas; ajuda de ERS ligada. Repete só ao fim de 3 voltas |
| Ficou sem bateria numa reta (**em sombra até a análise o confirmar**) | "Guarda energia na reta para a saída da curva oito." `energy.save_for` + `corner.end.8` | Na meta ou na reta antes, uma vez por volta e 2 vezes por corrida em cada reta | Carro a menos de 1,5 s; ajuda de ERS ligada; não perdeu tempo com isso |

- **O sítio do Overtake** só se diz se a energia de agora, com o que ele costuma gastar e recuperar até lá, chegar para o gasto normal dele nessa reta. Senão sai só "Overtake disponível.".
  A saída sugerida é a da curva que abre a reta onde ele mais ganhou nas próprias voltas; sem 2 passagens parecidas, a que abre a reta mais comprida. Contam as que faltam nesta volta: se a melhor é a reta em que já vai, sai só a primeira parte.
  Também sai só a primeira parte numa pista sem números oficiais, sem 1 volta limpa para saber o gasto dele, ou se a frase não acabar antes da travagem dessa curva.
- **"Overtake indisponível." não se diz sozinho.** Gasta uma frase por volta e o piloto não faz nada com ela. Só o ouve quem pergunta (secção 6).
- **Modo esquecido:** modo 2 ou 3 ligado em 2 travagens seguidas, com uma **reta inteira de 300 m ou mais entre as duas** e energia a descer. Duas travagens a 150 m uma da outra
  não contam. Diz-se quando a velocidade já subiu menos de 5 km/h no último segundo, ou quando a potência elétrica está a zero: nunca no meio de uma reta em que o boost ainda ajuda.
  **Isto vale onde a frase se ouve, e não só onde nasce.** Se já não cabe antes da travagem, sai da fila e tenta-se na reta seguinte em que caiba: não se guarda para a saída da curva.
  A potência ainda desce até 3,5 s depois de largar o botão [EA]. Um zero só conta como "sem potência" depois de o jogo já ter dado potência nessa sessão: um canal em falta não é o mesmo.
- **Quem está a lutar com um carro gasta a bateria de propósito** [nosso]. Por isso a frase do modo cala-se com o Overtake disponível (o engenheiro acabou de o anunciar) e nos modos Atacar e Defender.
  No Defender também, porque é nas retas que se defende, e com o modo forte. Com o Overtake desligado pela direção de prova, a disponibilidade não conta.
- **Quem conduz de forma irregular ouve o mesmo.** Nem o Overtake nem o modo esquecido precisam de voltas iguais. "Ficou sem bateria" também não: além da passagem parecida, conta o mínimo que perdeu
  na própria passagem, que é o tempo a mais por andar mais devagar do que ia quando a potência acabou.

### O que fica em sombra, por ordem de interesse

| Regra | Frase que diria | Sinal | O que a confirma |
|---|---|---|---|
| Asa ativa por usar | sem frase; facto no resumo | Metros a fundo com o modo de reta disponível e fechado, por reta | Uma corrida. Não se culpa quem usa a ajuda automática |
| Levantar para recarregar | `energy.harvest_before` + `corner.end.N` | Menos de 15 % em 3 metas seguidas, recuperado abaixo do limite da volta, e carro que já não ganha velocidade no fim da reta | Quanto se recupera em 50 m e quanto tempo custa (gravação de 3 voltas mais 3) |
| Fim da corrida com bateria a mais | `energy.max_from` + `corner.end.N` | 2 últimas voltas, energia acima do gasto normal dele | O piloto dizer que percebe "modo de energia máximo" como o boost |
| O de trás tem Overtake e está a menos de 1 s | "Defende o interior." `mode.defend` | À entrada de uma reta de 600 m ou mais | Que `overtake_available` dos outros carros é de confiança |
| Bateria baixa | `energy.battery_low` | 15 % ou menos na meta | Que andar perto do vazio custa mesmo tempo |
| Bateria cheia | `energy.battery_full` | No máximo visto e sem subir em 2 travagens fortes seguidas | O que faz o contador do recuperado com a bateria cheia |
| Boost que não rende | `energy.save_for` + `corner.end.N` | Gastou mais e não foi mais rápido, 2 vezes, contra voltas parecidas | 2 corridas com a ficha por reta |
| Distância até ao Overtake (`overtake_distance_m`) | sem frase | Valor do jogo | Ver o que o número quer dizer |

No resumo do fim entram os factos medidos, sem conselho: "Passaste N de M metas com menos de 15 % da bateria." e "Ficaste sem bateria no fim da reta para a curva N em X voltas."
O primeiro só com a corrida vista desde a volta 1, com 2 metas ou mais e pelo menos 1 em cada 5; o segundo a partir de 2 voltas, e só a reta onde aconteceu mais vezes [nosso]. São texto na janela, nas 4 línguas.

### Regras comuns
- Uma frase de bateria por volta, por esta ordem: Overtake, ficou sem bateria, modo esquecido.
- Com a ajuda de ERS ligada (`m_ERSAssist`) só fica a frase do Overtake. Na sombra ficam os factos (bateria baixa, sem bateria, asa) sem conselho.
- Só F1 25 e carros de 2026. Cala na volta 1, com bandeira amarela, em Safety Car, nas boxes, depois de acabar a corrida, a ver outro carro (`is_spectating`) e depois de um flashback até fechar uma volta limpa.
  Um flashback também desfaz o que a direção de prova disse do Overtake depois desse ponto.
  Uma volta anulada pelos limites da pista conta como limpa: gastou a mesma bateria.
- **Uma só percentagem:** o ecrã ao vivo, a resposta por voz, o resumo e estas regras usam a mesma função, `energy::battery_pct` (4 MJ [código]). O máximo visto na sessão não serve para dizer que está cheia (P2).
  Antes de se ver carga na sessão não há percentagem: o ecrã não a mostra, e o resumo não conta metas nem retas.
- **"Na última volta gastaste…" é da volta que acabou agora.** Se essa não se mediu, não se mostra a de antes.
- **Uma frase que sai da fila volta sempre a quem a criou**, também se o piloto entretanto passou para o modo Qualificação: sem isso, o conselheiro esperava por ela e calava-se até ao fim da corrida.
- **A resposta e a frase são a mesma verdade, uma só vez.** Quem pergunta pela bateria com o modo esquecido, e ouve "Volta ao modo de energia médio.", não o ouve outra vez do engenheiro antes de passarem 3 voltas.
- **"Bateria cheia, podes gastar." e "Volta ao modo de energia médio." nunca se seguem.** Com 90 % ou mais (o mesmo limite da resposta) o modo forte não é um esquecimento; e quem perguntou e ouviu que pode gastar não ouve
  o contrário durante uma volta inteira, também se passar a meta pelo meio.
- **Na volta em que ele para (pediu-o, ou é a última da janela), o Overtake diz-se sem o sítio:** a melhor saída podia ser a da reta das boxes. Se a frase com o sítio já esperava pela vez quando ele disse "box", sai da fila e fica só "Overtake disponível.".
- Nunca se diz "hotlap" em corrida.

### Contratos

`engineer/src/energy.rs` (puro)
```rust
pub const BATTERY_J: f32 = 4.0e6;
pub fn battery_pct(store_j: f32) -> Option<f32>;                     // a única conta da percentagem
pub struct EnergyNow { pub lap: u8, pub laps_left: Option<u8>, pub d: f32, pub t_ms: f32, pub speed_kmh: f32, pub throttle: f32, pub brake: f32, pub store_j: f32, pub mode: u8,
    pub deployed_j: f32, pub harvested_j: f32, pub harvest_limit_j: f32, pub mguk_w: f32, pub wing_closed: bool, pub compound: u8,  // store_j e mguk_w a NaN: não se sabe
    pub hold: bool,                                                  // carro ao lado ou bandeira amarela
    pub traffic: bool,                                               // carro a menos de 1,5 s, ou não se sabe onde andam
    pub fighting: bool,                                              // modo Atacar ou Defender
    pub chased: bool, pub ers_assist: bool, pub racing: bool }
pub struct Overtake { pub available: bool, pub active: bool, pub disabled: bool, pub distance_m: u16 }  // só com regulations_2026; disabled vem de OVDI/OVEN
pub enum EnergyCall { OvertakeAvailable { exit: Option<u8> }, SaveFor { exit: u8 }, ForgotMode }
impl EnergyCall { pub fn text(self) -> String; pub fn key(self) -> &'static str; }
pub const RAN_OUT: Voice = Voice::Shadow;                            // passa a Speaks num PR próprio, se a análise o confirmar
/// "Ficou sem bateria numa reta": a mesma regra na corrida e na ferramenta. `sheets`: as passagens dessa reta, por ordem.
pub struct RanOut { pub straight: Straight, pub laps: usize, pub lost_like_ms: Option<f32>, pub lost_alone_ms: f32 }
impl RanOut { pub fn of(sheets: &[&StraightSheet]) -> Option<Self>;  pub fn speaks(&self) -> bool; }
impl EnergyCoach {
    pub fn set_track(&mut self, zones: &[Corner], named: &[Corner], track_m: f32);   // as retas da volta de referência
    pub fn on_overtake(&mut self, o: Option<Overtake>);              // uma vez por pacote 16; None: não o tem
    pub fn on_now(&mut self, n: &EnergyNow) -> Option<EnergyCall>;
    pub fn on_lap(&mut self, lap: u8, clean: bool) -> Vec<ShadowLine>;  // pode chegar já na volta seguinte, com o tempo oficial
    pub fn heard(&mut self, key: &str, lap: u8);  pub fn unheard(&mut self, key: &str);
    pub fn still_true(&self, key: &str) -> bool;                     // a frase que espera pela vez: ainda é verdade, e ainda é altura
    pub fn forgot_mode(&self) -> bool;                               // para a resposta por voz
    pub fn told_to_spend(&mut self, lap: u8);                        // ouviu "Bateria cheia, podes gastar."
    pub fn on_flashback(&mut self, lap: u8, d: f32);  pub fn away(&mut self);  pub fn new_session(&mut self);
    pub fn facts(&self) -> EnergyFacts;                              // para o resumo
    pub fn last_lap(&self, now: u8) -> Option<(f32, f32)>;           // gasto e recuperado (J) na volta antes da `now`, para o ecrã
}
```
`engineer/src/energy/sheet.rs` (puro): as retas e a ficha de cada passagem
```rust
/// Da saída a fundo de uma curva até à travagem da seguinte (300 m ou mais [nosso]). Pode atravessar a meta.
pub struct Straight { pub from_m: f32, pub to_m: f32, pub exit: Option<u8>, pub to: Option<u8> }
pub fn straights(zones: &[Corner], named: &[Corner], track_m: f32) -> Vec<Straight>;
impl StraightSheet {   // velocidades, tempo, carga à entrada e à saída, gasto, recuperado, onde acabou a potência, metros com a asa fechada, carros à volta
    pub fn of(straight: Straight, lap: u8, compound: u8, points: &[Point]) -> Option<Self>;  // None: falta um bocado, ou não foi uma reta como as outras
    pub fn without_power_m(&self) -> f32;  pub fn ran_out(&self) -> bool;
}
```
- "Ficou sem bateria": potência elétrica a zero **e carga no fundo (5 % ou menos)**, acelerador a fundo, 150 m ou mais antes da travagem, em 2 de 3 voltas, e 80 ms ou mais perdidos: contra uma passagem parecida em que chegou, ou só nessa passagem.
  A carga entra porque em 2026 o regulamento também corta a potência elétrica a velocidades altas, com bateria. ⚠️ Os 5 % são [nosso], por confirmar no jogo. Um tremer do pedal ou da potência até 10 m não interrompe a conta.
- "Passagens parecidas": mesmo composto, saída da curva com 3 km/h de diferença no máximo, as duas a fundo, sem carro a menos de 1,5 s.
- "Overtake disponível" exige o sinal em 2 pacotes seguidos e sai da fila se deixar de ser verdade. Sem o pacote 16 há mais de 2 s, já não se sabe se está disponível. Chaves `energia.overtake`, `energia.reta`, `energia.modo`.
- Na sombra: `energia.reta`, `.baixa`, `.cheia`, `.recarregar`, `.sobra`, `.boost`, `.asa`, `.defende` e `.distancia`, no máximo 24 linhas por volta.
- A reta que passa a meta mede-se com o relógio das duas voltas: a duração da que acabou vê-se no último ponto dela, sem esperar pelo tempo oficial, que pode chegar segundos depois.
- A ficha por reta usa as mesmas unidades e regras de validade que os canais guardados em `extras`: **um teste corre as duas sobre a mesma volta e compara.**
  As duas não são iguais ao joule: em pista a velocidade e a carga podem ser as do pacote de antes, e os canais guardados são de 5 em 5 metros.
- `telemetry-f1/src/packets/session.rs`: `pub ers_assist: bool` no lugar de `_ers_assist`.

### Ficheiros
`engineer/src/energy.rs`, `energy/{sheet,tests}.rs`, `pipeline/src/conselheiros/energia.rs`, `pipeline/src/painel.rs` (a função da percentagem passa a ser partilhada), `telemetry-f1/src/packets/session.rs`,
`engineer/src/summary.rs` (duas linhas do resumo), `engineer/src/answers.rs` e `pipeline/src/pedidos.rs` (a resposta da bateria), `pipeline/examples/bateria_nas_voltas/` (a ferramenta).

### Testes
- Overtake 0, 1, 1: uma frase. 0, 1, 0: nenhuma. Aberto 5 voltas seguidas: 3 frases no máximo. Com `OVDI`: nenhuma.
- Bateria a 5 %: nenhuma frase de Overtake. A 30 % com a melhor reta longe: "Overtake disponível." sem sítio.
- Modo 3 num toque de 2 s: silêncio. Em 2 travagens com 150 m entre elas: silêncio. Em 2 travagens com uma reta de 500 m: uma frase, e não no meio da reta em que ainda acelera.
- Onde a frase do modo se **ouve**: com retas curtas entre curvas nunca à saída de uma curva, também quando o jogo não dá a potência elétrica.
- Modo forte com o Overtake disponível, nos modos Atacar e Defender, ou a 1,2 s do carro da frente: silêncio. A 2 s: uma frase. Com amarela: silêncio.
- Frase à espera e passagem pelo modo Qualificação, ou por ver outro carro: volta a ouvir-se. O pacote 16 parou a meio: a frase do Overtake não sai.
- Tempo oficial da volta 5 e 60 pacotes depois da meta: as mesmas fichas da reta da meta.
- Flashback: deita fora as fichas das retas que desfez, e o que a direção de prova disse depois.
- Carro de 2025 e F2: nada de Overtake. Pacote 16 em falta: nada, sem erro. A ver outro carro: nada.
- A percentagem do resumo, da resposta por voz e do ecrã ao vivo é a mesma.
- Bateria sempre quase vazia na meta: zero frases de "bateria baixa", uma linha de sombra por volta, e o facto no resumo.
- Quem perguntou pela bateria e ouviu para voltar ao modo médio não o ouve outra vez a seguir. Quem ouviu que pode gastar não ouve o contrário durante uma volta inteira, mesmo que ela já não esteja cheia.
- "Box" na volta em que o Overtake abre: a resposta, "Overtake disponível." sem o sítio, e o lembrete, por esta ordem.
- Uma frase cortada por um aviso, e que já não se repetiu, não conta como ouvida: diz-se outra vez, se ainda for verdade.
- A ferramenta, com voltas inventadas: diz as mesmas retas e as mesmas voltas que o resumo; fala à segunda vez e nunca com carga na bateria; não junta a volta de uma sessão aos canais de outra, nem de outra tentativa; não segue atalhos nem escreve na pasta;
  só soma as corridas com carros de 2026 e as que o piloto confirmar; deixa de fora a volta em que a carga salta mais do que é possível.

---

## 8. P4, pneus e combustível

### O que o piloto ouve

| Situação | Frase (ids) | Quando | Quando se cala |
|---|---|---|---|
| Ao ritmo de agora, os pneus acabam o stint com 60 % ou mais | "Poupa os pneus, saídas suaves." `mode.save_tyres` | Na meta, uma vez por jogo de pneus; também em "só o essencial" | Menos de 3 voltas até parar ou acabar; Safety Car; não se sabe se há outra paragem (em baixo) |
| A meio do stint, entre 45 % e 60 % previstos no fim | A mesma frase (a leitura a meio que já existe) | Uma vez por jogo | Menos de 3 voltas limpas; já se disse |
| A meio do stint, abaixo de 45 % | "Os pneus estão bem." `tyres.ok` | Uma vez por jogo | Menos de 3 voltas até parar ou acabar; furo, bolhas, pneus frios, quentes ou errados para o tempo; ele perguntou e já ouviu isso mesmo |
| Os de trás gastam bem mais | "Cuidado com a traseira na saída das curvas lentas." `tyres.rear_exit` | A meio do stint, uma vez por jogo | Diferença pequena, menos de 3 voltas limpas |
| A 2 voltas do limite | "Pneus gastos, estamos a perder aderência." `tyres.worn` | Como hoje | Como hoje |
| Pneus novos depois da paragem, em corrida | "Volta de saída, aquece os pneus." `session.out_lap` | De 3 a 25 s depois de sair das boxes, em **cada** paragem | Pneus já a 70 °C ou sem temperatura, chuva, carro ao lado, carros que não são de F1 |
| O combustível não chega | "Poupa combustível, levanta o pé antes das travagens." `mode.save_fuel` | Assim que se sabe, e de 3 em 3 voltas enquanto não chegar | Como hoje |
| Já ouviu a ordem e continua a não chegar | "Assim não chegas ao fim. Poupa mais combustível." `fuel.still_short` (**por gravar**; até lá repete-se a de cima) | Nas mesmas voltas, da segunda vez em diante, e só se não chega ao que ele gastou **depois** de a ouvir (duas voltas medidas ou mais). Senão, repete-se a de cima | Como em cima |
| Reforço, nas voltas pelo meio | "Levanta o pé antes da curva oito." `energy.harvest_before` + `corner.end.8` | Antes da curva, uma por volta. Cada curva **uma vez** enquanto faltar combustível, até 3 | Já chega; nessa curva ouviu-se "leva mais velocidade" ou "trava mais tarde" nesta volta ou na anterior; carro ao lado, à frente ou atrás a menos de 1 s; amarela, Safety Car, boxes; última volta, ou aquela em que ele disse que para; "só o essencial" |
| Passou a chegar | "Tens combustível para mais doze voltas." `fuel.laps.12` | Uma vez, quando chega também ao que se gastava **antes** de poupar, **com 0,2 voltas de sobra** (até 0,3 com sete ou mais voltas por fazer). Com as voltas contadas da meta: se não se ouve logo e o número já não é esse, espera pela meta seguinte e diz-se o novo | Só chega por se estar a poupar: a ordem continua, calada |
| A meio da corrida | `fuel.laps.N`, com o **número verdadeiro** | Uma vez. As leituras à justa (menos de 1 volta de folga) calam-se enquanto se poupa | Não chega, ou só chega por se estar a poupar: quem ouvisse o número deixava de poupar, e voltava a faltar. E se o número é o das voltas que faltam com menos sobra do que o erro da medida: prometia o fim sem certeza |
| Sobrou combustível | Nunca em pista. No resumo da app: "Sobraram 2,4 voltas de combustível. Numa corrida igual podes levar menos 1 volta." (no site, no passo da web) | No fim | Regras em baixo |

### Regras e números

| Regra | Número | Donde vem |
|---|---|---|
| Poupar pneus: desgaste previsto no fim do stint | 60 % | [código] `WORN_PCT`, por confirmar no jogo |
| Leitura a meio | a partir de 45 % previstos | [código] `READING_PCT`, fica como está |
| Traseira: mais 20 % do que a frente **e** 1,5 pontos (antes 3) | 1,2 e 1,5 | [código] e [nosso] |
| Ritmo de desgaste | média de 3 voltas limpas deste jogo | [código] |
| Sem janela de paragem e sem ter parado: um só jogo chega ao fim? | previsão abaixo de 75 % (a poupar um quinto do desgaste, acabava com 60 %) | [nosso], por confirmar |
| Falta combustível | menos do que as voltas que faltam, para lá do erro da medida: 3 % delas, no máximo 0,3 voltas (a 0,3 fixos, na última volta calava-se com um terço de volta a menos) | [nosso] |
| Já chega: quanto tem de sobrar para o dizer | 0,2 voltas, e nunca menos do que o erro da medida: a quem perguntasse a seguir respondia-se "à justa" | [nosso] `FUEL_SPARE_LAPS` e `fuel_too_close`, medido em corridas inventadas (em baixo) |
| Dizer um número de voltas igual ou maior do que as que faltam | sobra pelo menos o erro da medida, e nunca menos de 0,2 voltas | [nosso] `fuel_too_close` |
| Repetir a frase geral | de 3 em 3 voltas | [código] `FUEL_REPEAT_LAPS` |
| A mesma distância outra vez | só com outro carro, ou 0,5 s de diferença; de quem se aproxima, 0,2 s mais perto ou ter passado para baixo de 1 s (se o número que se diz for outro) | [nosso] `GAP_NEWS_MS`, `CLOSING_MS`, `GAP_CLOSE_MS` |
| Descanso entre duas distâncias | 3 voltas para o mesmo lado (frente ou trás); a leitura das voltas calmas, 5 voltas depois de qualquer uma | [código], por lado [nosso] |
| Sem medida do que gasta sem poupar (a corrida começou à chuva e secou) | conta-se com 1,2 vezes a volta que gastou mais desde que a pista mudou | [nosso] `UNSAVED_FACTOR`, medido em corridas inventadas (em baixo) |
| Onde levantar | as 3 travagens com mais velocidade à chegada e 450 m ou mais de reta | [calc] |
| Levantar 50 m a 320 km/h | poupa 12 a 17 g e custa cerca de 0,03 s | [calc], conta genérica: **por medir no jogo** |
| Combustível a mais no resumo | desconta-se 1 volta de segurança | [nosso] |

**Com pouco desgaste, o silêncio está certo.** O que muda: a leitura volta a valer depois de cada paragem, a traseira avisa mais cedo, e a janela mostra sempre
"Pneus: gastos a 30 %, a este ritmo acabam o stint com 50 %" (medido na última passagem pela meta; desaparece quando se trocam os pneus, até à meta seguinte).
A diferença entre o lado esquerdo e o direito vai só para a janela, a partir de 3 pontos, e para o debrief: costuma vir das curvas da pista.
"Pneus frios, primeira volta com cuidado." (`tyres.cold`) fica para treino e qualificação; em corrida, depois da paragem, sai a volta de saída.

**Sem o jogo dizer onde se para, não se sabe.** Depois da paragem, com a janela já passada, pode haver outra. Antes dela, sem janela, só se pede para poupar se um jogo ainda pode chegar ao fim (menos de 75 % previstos): acima disso há de haver uma paragem que não se conhece. "Pneus gastos" diz-se sempre: é medido. O jogo não o publica de forma certa. Conta-se até ao fim da corrida na janela e na sombra (`pneus.sem_certeza`); a voz só pede para poupar depois de confirmado.
"Os pneus estão bem." pode dizer-se: se aguentam até ao fim, aguentam até outra paragem.

**Se o piloto disse em que volta para, o stint acaba aí** (P2): manda mais do que a janela do jogo, e sabe-se até onde os pneus têm de ir. A janela da app mostra a mesma conta.

**O combustível conta-se com a mesma pista e o mesmo tipo de pneu.** Se começa ou para de chover, ou se troca de seco para chuva, o consumo mede-se outra vez, com duas voltas inteiras.
**Mas quem já está a poupar por ordem continua a poupar.** O que gasta daí em diante é a poupar, e não diz o que gastava antes: a ordem só acaba quando chega ao maior consumo que se mediu sem ele poupar numa pista igual ou
mais seca. À chuva gasta-se menos: contar com o consumo a seco é o lado seguro.
**Se não se mediu nenhum** (a corrida começou à chuva, e secou), conta-se por cima: a volta que gastou mais desde que a pista mudou, e mais um quinto. Se chega assim, com a mesma sobra, já chega. Até lá a ordem continua, e o ecrã e a janela
dizem que a poupar chega e que sem poupar ainda não se mediu. (Antes não acabava nunca: poupava até ao fim, por mais que sobrasse.) Em 8 000 corridas inventadas que começam à chuva e secam, com
pilotos que poupam de 3 a 15 %, ouviram a seco que já chegava 3 799, e nenhum desses ficou sem combustível nem voltou a ouvir para poupar; a poupar de 15 a 20 %, dos 2 834 que o ouviram
3 ficaram sem ele e 40 voltaram a ouvir; a poupar de 20 a 25 %, dos 2 822, 55 e 537 [sim]. Falta ver no jogo quanto se poupa mesmo.
**Nunca se diz "já chega" sem sobra.** Ninguém gasta o mesmo em todas as voltas. Em 160 corridas inventadas com o consumo a variar 3 %, sem
margem 131 pilotos ouviam que já chegava, 12 deles acabavam sem combustível e 16 voltavam a ouvir para poupar. Com 0,2 voltas de sobra ouvem-no 115, e nenhum desses 115 fica sem combustível nem volta a ouvir para poupar [sim]. Com chuva pelo meio (60 corridas) era pior: dos 54 que o ouviam, 16 acabavam sem
combustível; agora ouvem-no 41, e nenhum desses acaba sem ele [sim].
Um flashback não faz esquecer que o piloto está a poupar: se já chega, diz-se a seguir.
**"Assim não chegas ao fim" só se diz de voltas feitas depois do pedido.** As voltas atrás do Safety Car não se medem, e a média das três últimas ainda pode levar voltas de antes: quem já poupava o que era preciso ouvia
que não chegava.

**A ordem de poupar pneus é para os pneus que lá estão.** Acaba na paragem, e também quando o desgaste desce sem o jogo contar uma paragem (bandeira vermelha: ⚠️ por confirmar no jogo).

**Uma corrida em modo de qualificação fica como antes** (secção 2): sem "Os pneus estão bem.", sem onde levantar o pé, sem "já chega", e o combustível nunca para mais voltas do que as que faltam.

**A janela só diz "faltam N voltas" quando a voz também o diz** (o mesmo erro da medida). Enquanto só chega por ele estar a poupar, diz também "Só chega se continuares a poupar.": o número que mostra é a esse ritmo. Sem a medida do que gasta sem poupar, diz "A poupar, chega. Sem poupar, com a pista assim, ainda não se mediu.".

**Um tema calado conta uma vez** no resumo da equipa por paragem e por fecho da conta, e não uma vez por pacote.

**Quanto demora a recuperar combustível.** Exemplo inventado: a gastar 1,3 kg por volta, 0,3 voltas são cerca de 400 g. Uma levantada de 50 m por volta dava 23 a 33 voltas; três dão 8 a 11.
Por isso a frase que conta é a geral (todas as travagens) e a curva concreta é só um reforço. Se nem com as três se chega ao fim, não se finge: a janela diz quanto falta.
Por isso também **não se roda pelas curvas até ao fim da corrida**: medido na corrida inteira, eram 17 frases de combustível em 22 voltas. Cada curva diz-se uma vez; depois fica a frase geral, de 3 em 3 voltas.

**Combustível a mais, uma só função** para a frase, a resposta por voz e o resumo, sem cortar o número às voltas que faltam. O resumo não o diz com chuva, Safety Car, bandeira vermelha
ou uma corrida feita mais de metade atrás de outro carro, nem se a app não a viu da primeira à última volta, nem fora do F1 25. Usa o último pacote antes de o piloto acabar (`m_resultStatus`).

### Contratos

`engineer/src/stint.rs`: `REAR_MORE_PCT` passa a 1,5; `Stint::unheard(StintCall)` (chega: o que não volta foi ouvido); `Stint::view() -> Option<StintView { worst_now, worst_at_end: Option, left_right_diff }>`; `Stint::asks(&LapStart) -> Option<StintCall>` (o que se pede agora, dito ou não; `None` se os pneus já não são os que se leram na meta) e `answered(texto)` / `fuel_answered(volta)` / `gap_answered(volta, à frente?, distância)` (ouviu-o por perguntar).
`StintCall::SaveTyres` (60 %, prioridade normal) e `EaseTyres` (45 a 60 %, baixa) têm a mesma frase.
`engineer/src/car_health.rs`: fica o dono do aviso de falta de combustível; ganha `fuel_state() -> Enough, Saving ou Short`, `fuel_laps_now(volta)` (o que o depósito dá neste momento a quem deixar de poupar), `fuel_laps_using(volta, kg)` (o mesmo, a gastar isso por volta), `unsaved_unknown()` (o gasto sem poupar nunca se mediu com a pista assim), `enough_told()` (o piloto já o sabe: até lá guarda-se o que se gastava antes), `fuel_too_close(voltas, faltam)` (o número prometia o fim com menos sobra do que o erro da medida) e `asks_to_save_fuel(texto)` (as duas frases que pedem para poupar são a mesma ordem).
`FuelNow` leva a chuva e o tipo de pneu (`grip`); `FuelNow` e `LapStart` levam `race_rules`.
`engineer/src/fuel_lift.rs` (novo, puro)
```rust
pub struct LiftPlan { corners: Vec<Corner>, said: Vec<u8> }
impl LiftPlan {
    pub fn set(&mut self, reference: &Lap, zones: &[Corner], corners: &[Corner]);  // até 3, da travagem mais rápida para a menos
    pub fn next(&self) -> impl Iterator<Item = &Corner>;             // as que faltam dizer
    pub fn heard(&mut self, corner: u8);                             // só as ouvidas vão para Orders.lift
    pub fn over(&mut self);                                          // já chega: se voltar a faltar, do princípio
}
/// Onde é que o piloto levantou o pé antes de travar (para a sombra).
pub fn lifted_before(samples: &[Sample], brake_m: f32) -> Option<(f32, f32)>;
/// Voltas a mais no depósito, com o consumo medido nesta corrida. É a única conta de combustível que se mostra ou se diz.
pub fn fuel_laps(tank_kg: f32, per_lap: &[f32]) -> Option<f32>;
pub struct FuelRace { pub rain: bool, pub safety_car: bool, pub red_flag: bool, pub laps_behind: u8, pub laps: u8 }
pub fn fuel_too_much(left_laps: f32, r: &FuelRace) -> Option<(f32, u8)>;   // (sobraram, podes levar menos)
```
`engineer/src/tyres.rs`: `OUT_LAP` em cada saída das boxes em corrida (`OutLap`); `COLD` só fora dela.
`engineer/src/summary.rs`: a linha do combustível a mais nas 4 línguas. `pipeline`: `carro_na_janela()` para a janela da app. `ResumoCorrida { fuel_left_laps }`, para o site, fica para o passo da web.
Chaves: as de hoje, mais `pneus.saida`, `combustivel.levantar` e `combustivel.chega`. Na sombra: `pneus.sem_certeza` e `combustivel.levantou`.

### Ficheiros
`engineer/{stint,tyres,car_health,fuel_lift,summary}.rs`, `pipeline/src/{especialistas.rs,conselheiros/pneus.rs}`. No site, uma coluna opcional e uma linha no debrief, num passo da web à parte.

### Testes
- 2 % por volta num stint de 12 voltas: zero avisos de pneus e a janela com a previsão certa. 6 % por volta em 12 voltas: um "Poupa os pneus".
- `the_reading_at_half_stint_depends_on_the_tyres` e `worn_tyres_are_not_said_on_the_lap_of_the_stop` atualizam-se de propósito, com a razão escrita no teste.
- Traseira 1,25 vezes a frente com 2 pontos: uma frase; com 1 ponto: nenhuma. Depois da paragem, volta a poder sair.
- Corrida de uma paragem: à saída das boxes sai a volta de saída, não "Pneus frios, primeira volta".
- Falta de 0,5 voltas: a frase geral de 3 em 3 voltas e, pelo meio, três curvas, uma vez cada; quando chega, uma frase com o número e depois silêncio.
- Um piloto que deixa de poupar quando ouve que chega acaba a corrida com combustível, e cada número é verdade no momento em que se ouve (também se a frase esperou, passou a meta ou houve um flashback, se o consumo varia, se
  começa a chover ou se troca de tipo de pneu).
- Curva lenta com falta de combustível: nunca "leva mais velocidade" e "levanta o pé" na mesma curva em duas voltas seguidas.
- Sem janela: 6 % por volta em 12 voltas, "Poupa os pneus"; 3 % em 30 voltas, nada até "Pneus gastos".
- 12 voltas de combustível a 10 do fim: diz doze, não dez. `total_laps` a 0: a conta e a resposta continuam a sair.
- Sobram 2,4 voltas numa corrida inteira: aparece no resumo nas 4 línguas e nunca em pista. Com chuva, Safety Car, bandeira vermelha ou jogo fechado a meio: não aparece.

### Sombra e confirmação
Quantos gramas se pouparam mesmo em cada volta que já começou com a ordem em vigor (diferença do depósito), quanto tempo custou, e se a asa ativa se fecha ao levantar: diz-se por aí que fecha abaixo de 90 %
do acelerador [fora], e nesse caso levantar custa mais do que a conta diz.

---

## 9. P5, bloqueio, patinagem e subviragem (tudo em sombra)

O piloto não ouve nada novo neste passo. A app passa a ler o pacote MotionEx (13) e guarda, por curva, o que diria.

### Deteção (valores iniciais, a afinar com a gravação)

| Sinal | Regra inicial | Donde vem |
|---|---|---|
| Bloqueio à frente | Travão a 30 % ou mais, acima de 40 km/h, `wheel_slip_ratio` de uma roda da frente em -0,20 ou menos durante 100 ms | -0,20 é [fora]; resto [nosso] |
| Bloqueio atrás | O mesmo nas rodas de trás | igual |
| Patinagem | Do ponto mais lento até ao acelerador a fundo, acelerador a 50 % ou mais, roda de trás em +0,20 ou mais durante 150 ms | +0,20 é [fora]; resto [nosso] |
| Subviragem | Da entrada ao ponto mais lento, deslizamento lateral da frente acima do de trás, 30 % mais do que a mediana dele nessa curva | [nosso]: só compara com ele próprio |
| Repetição para contar | 2 de 3 voltas limpas na mesma curva | [nosso] |

Só conta com as 4 rodas em asfalto (`surface_type`), sem carro ao lado e sem Safety Car. Com ABS ligado não há bloqueio; com controlo de tração total não há patinagem.
Ordem das rodas no pacote: trás-esquerda, trás-direita, frente-esquerda, frente-direita [EA]. Unidades e sinais: **por confirmar na gravação**.

### O que diria (guardado, não dito)

| Sinal | Frase com áudio que já existe |
|---|---|
| Bloqueio à frente na curva 8 | `corner.next.8` + `brake.earlier.15` |
| Patinagem à saída da curva 8 | `corner.next.8` + `rain.smooth_throttle` ("Acelera com suavidade à saída.") |
| Patinagem repetida | `corner.next.8` + `limits.tip_throttle_later` |
| Frente a escorregar na curva 8 | `corner.next.8` + `limits.tip_less_steer` ("Menos volante na entrada.") |

### Repartição, diferencial e asa
O jogo publica em direto a repartição e o diferencial quando o piloto os muda em corrida. Por agora só se **guarda**: em cada volta o valor da repartição (`CarStatus.front_brake_bias`) e do
diferencial a acelerar (`CarSetup.on_throttle`) e, quando ele muda um deles, quantos bloqueios ou patinagens houve nas 2 voltas antes e nas 2 depois.
Os conselhos ("Passa a travagem um ponto para trás.") são um passo a seguir, com três condições: limites da deteção confirmados, frases gravadas, e mínimo, máximo e passo vistos no jogo.
A asa só se aconselha antes de uma paragem que ele pediu (P2) e depois de a subviragem estar confirmada.
Diferencial sem acelerar e travão-motor nunca se aconselham em corrida: nada indica que se mexam em pista. A regra `diferencial` de `f1-25.yaml` separa-se nessa altura.

### Contratos

`telemetry-f1/src/packets/motion_ex.rs` (novo): 273 bytes certos, 29 de cabeçalho e 61 números de 4 bytes [EA]. Um valor que não seja número finito recusa o pacote.
```rust
pub struct PacketMotionEx { pub header: PacketHeader, pub wheel_speed: [f32; 4], pub wheel_slip_ratio: [f32; 4], pub wheel_slip_angle: [f32; 4], pub wheel_lat_force: [f32; 4],
    pub wheel_long_force: [f32; 4], pub local_velocity: [f32; 3], pub angular_velocity: [f32; 3], pub front_wheels_angle: f32, pub wheel_vert_force: [f32; 4], pub chassis_yaw: f32 }
```
`Packet::MotionEx(Box<PacketMotionEx>)`.
`engineer/src/grip.rs` (novo, puro)
```rust
pub struct GripSample { pub d: f32, pub speed_kmh: f32, pub throttle: f32, pub brake: f32, pub slip_ratio: [f32; 4], pub slip_angle: [f32; 4], pub asphalt: bool }
#[derive(Default)] pub struct GripMarks { pub front_lock: u8, pub rear_lock: u8, pub wheelspin: u8, pub understeer: u8 }
impl GripWatch {
    pub fn on_sample(&mut self, s: &GripSample, corners: &[Corner], abs: bool, tc: u8);
    pub fn on_lap(&mut self, lap: u8, clean: bool, bias: u8, diff: u8) -> Vec<ShadowLine>;
    pub fn slipping(&self, corner: u8) -> bool;                      // 2 das 3 últimas passagens
    pub fn on_flashback(&mut self, lap: u8, d: f32);
}
```
**Juntar pacotes:** pelo `overall_frame_identifier`, porque o `frame_identifier` volta atrás num flashback. Guarda-se só o último de cada tipo; se um faltar, essa amostra não conta.
MotionEx e CarTelemetry2 entram na verificação de pacotes fora de ordem (`fora_de_ordem`), que hoje não os cobre.

### Ficheiros
`telemetry-f1/src/{lib.rs,packets/mod.rs,packets/motion_ex.rs}`, `engineer/src/grip.rs`, `pipeline/src/conselheiros/aderencia.rs`, `pipeline/src/lib.rs` (só a lista de `fora_de_ordem`),
`docs/GRAVAR-SESSAO.md` (o guião da secção 17), e na app os botões da sombra.

### Testes
- Pacote com 272 e 274 bytes recusado; os 61 campos na ordem certa; `NaN` recusado.
- Bloqueio inventado de 120 ms à frente na curva 3: marca só `front_lock` na 3. De 60 ms: nada. No corretor: nada. Com ABS: nada.
- MotionEx de outra imagem do jogo: não se mistura. Flashback a meio de um bloqueio: não fica marcado.
- Corrida inteira com bloqueios: **zero frases ditas** e as linhas de sombra certas.

### O que passa da sombra à voz, e por que ordem
1.º, o travão nos conselhos (`Priorities::set_slipping`): onde o pneu já escorrega não se pede "mais tarde", "mais velocidade" nem "acelera mais cedo". Um erro aí só faz calar.
2.º, as frases da tabela acima. 3.º, repartição e diferencial.

---

## 10. P6, voz gerada na hora, em pista

**Condição para ligar:** a voz gerada tem de ser **a mesma** das frases gravadas. O piloto ouve 10 pares e não distingue. Se distinguir, o P6 espera pela escolha da voz.

### O que o piloto ouve

| Situação | Primeira escolha (gerada) | Se não estiver pronta |
|---|---|---|
| Prioridade do P1 com dois erros na mesma curva | "Curva oito, trava quinze metros antes e faz em terceira." | `corner.next.8` + `brake.earlier.15` |
| "Como estão os pneus?" | "Gastos a 30 por cento. A este ritmo acabam o stint com 50." | "Os pneus estão bem." ou o painel |
| Qualquer aviso de segurança ou de regras | **Nunca** se gera | Sempre a gravada |

- Uma frase gerada só se pede quando diz **mais** do que a gravada: junta duas coisas ou um número que não está gravado. Se disser o mesmo, usa-se a gravada e poupa-se.
- Só se prepara o conselho da prioridade. Para as perguntas não se adivinha: respondem as frases gravadas. Quando a resposta gerada valer a pena, diz-se "Um momento."
  (`prefs.one_moment`), só numa reta, e se ao fim de 6 s não houver som sai a gravada.
- Diz-se o que se mede e "a este ritmo". Nunca se promete que os pneus chegam.

### Regras e números

| Regra | Número | Donde vem |
|---|---|---|
| Tamanho antes de uma curva | até 60 letras, e tem de caber como as outras | [nosso] |
| Tamanho das respostas | até 130 letras | [nosso] |
| Por volta e por corrida | 2 frases e 4 000 letras | [nosso]; a 0,04 $ por mil letras são 0,16 $ no máximo por corrida |
| Limite por dia já existente | 10 000 letras | [PLANO 6]; ficam 6 000 para o resumo e a conversa |
| Memória e disco | 16 MB e 50 MB | [nosso] |
| Prazo de cada pedido | 6 s | [código] `PRAZO` |
| Depois de falhar | 60 s de pausa; 30 min se for limite | [código] `voz_cloud.rs` |
| Recusado por causa do plano | não se volta a pedir nessa sessão | [nosso] |

O pedido faz-se **uma volta antes** (na meta, quando a prioridade se decide). Se entretanto mudar a chuva, os pneus, o Safety Car ou houver flashback, a frase deita-se fora.

### Contratos

`engineer/src/arbiter.rs`: `Message::better(self, text: String) -> Self`. Quando a mensagem já foi **escolhida** para se dizer, e só então, pergunta-se se a versão melhor está pronta e se cabe;
senão usa-se `text`. `Critical` e `High` ignoram-no (com teste).
`pipeline`: `pub fn take_to_prepare(&mut self) -> Vec<String>`. O pipeline não sabe de rede nem de fornecedores.
`audio`: o contrato `Synth` ganha um método que **só** devolve som da nuvem e que falha quando ela falha. O de hoje (`synth_conversation`) troca pela voz do Windows sem avisar, e essa nunca se ouve em
pista quando há biblioteca gravada.
```rust
pub trait Synth { /* como hoje */ fn synth_cloud(&mut self, text: &str, speed: f32, volume: f32) -> Result<Pcm, String>; }   // por omissão: Err
```
`audio/src/prontas.rs` (novo)
```rust
/// Gera noutra thread e guarda o som. Quem pergunta nunca espera.
pub struct Prontas { /* canal para a thread, memória com limite */ }
impl Prontas {
    pub fn start(make: impl FnOnce() -> Box<dyn Synth> + Send + 'static, limits: Limits) -> Self;
    pub fn pedir(&self, texto: &str);                                // repetido ou acima do teto: não faz nada
    pub fn pronta(&self, texto: &str) -> Option<Arc<Pcm>>;           // só olha para a memória; não conta como frase calada
    pub fn nova_corrida(&self);
}
```
Trocar de fornecedor é trocar o que `make` devolve.
`audio/src/speaker.rs`: `Speech::Ready { pcm, volume }`, que só toca. **A thread que toca deixa de gerar em pista**: hoje, se gerar demorar 3 s, um aviso de carro ao lado espera 3 s.

### Ficheiros
`audio/src/{prontas.rs,speaker.rs,lib.rs}`, `app/src/{agent.rs,voz_cloud.rs}`, `engineer/src/arbiter.rs`, `pipeline/src/conselheiros/prioridades.rs`.

### Testes
- **O obrigatório:** fornecedor de teste que demora 3 s; a meio, "Carro do lado esquerdo." começa em menos de 50 ms.
- Fornecedor que cai e devolve a voz do Windows: a memória fica vazia e ouve-se a gravada.
- Não chegou a tempo: sai a gravada, uma só vez, e a gerada não aparece depois.
- Sem internet, plano grátis ou teto gasto: a corrida diz o mesmo que com gravadas. No plano grátis sai um só pedido por sessão.
- Teto por volta e por corrida; memória cheia apaga a mais antiga; texto com mais de 130 letras recusado; o contador de frases caladas não sobe.
- Nenhuma mensagem `Critical` ou `High` chega a `pedir`.

Todos com um fornecedor falso: **não se gastam créditos**.

### O que confirma
Medir no PC do piloto, com autorização para gastar: 20 frases de 40 letras e 20 de 130, do pedido ao som pronto. Hoje só há uma medida, de 330 letras.

---

## 11. Teste da corrida inteira

`pipeline/src/tests/corrida_inteira.rs`, com o simulador que já existe (`examples/corrida_24/simulador.rs`). O P0c acrescenta-lhe opções, todas desligadas por omissão:
`janela: (u8, u8)`, `vicios: Vec<(u8, Vicio)>`, `ers: PerfilErs`, `overtake_nas_voltas: Vec<u8>`, `combustivel_kg: f32`, `gasto_kg: f32`, `desgaste: [f32; 4]`, `transito: f32`.
O volante também tem de seguir a pista (hoje é só ruído). Todos os valores são inventados.

O teste conta as frases **ouvidas** por especialista (`team_summary`) e por volta. Os intervalos são os do conjunto P1 a P4, já com o que uma curva acabou de custar; entre parênteses, o que se mediu em 27/12/2026 na conversa normal, com tudo junto:

| Cena (22 voltas) | Performance | Energia | Pneus | Estratega | Total sem segurança |
|---|---|---|---|---|---|
| **Cheia:** 2 vícios, Overtake em 4 voltas, modo esquecido 1 vez, falta combustível, traseira a gastar mais | 2 a 10 (2) | 10 a 17 (13: 9 de combustível, 3 de Overtake e o modo esquecido) | 2 a 5 (3 e 4) | 2 a 6 (3) | 14 a 28 (21 e 22) |
| **Limpa:** sem vícios, tudo em ordem | 0 a 3 (1) | 1 a 3 (1) | 2 a 4 (3) | 2 a 6 (3) | 6 a 14 (8) |
| **Trânsito:** sempre com carro a 0,7 s, falta combustível | 0 (0) | 7 a 12 (9: a frase geral de combustível, 6, e 3 de Overtake; nunca onde levantar nem quantas voltas tem) | 2 a 4 (3) | 3 a 7 (4) | 14 a 22 (16) |
| **Bateria vazia e combustível a mais** | 0 a 3 (1) | 1 a 3 (1), nenhuma de Overtake | 2 a 4 (3) | 2 a 6 (3) | 6 a 14 (8), e o resumo com os 2 factos |
| **Erros soltos:** um por volta, da 5 à 19, cada vez noutra curva; tudo o resto em ordem | 4 a 10 (6: 5 do que uma curva custou) | 1 a 3 (1) | 2 a 4 (3) | 2 a 6 (3) | 9 a 20 (13) |
| **Os mesmos erros soltos** com o que há na cena cheia, menos os vícios | 1 a 6 (2: 1 do que uma curva custou) | 10 a 17 (13) | 2 a 5 (3 e 4) | 2 a 6 (3) | 14 a 28 (21 e 22) |
| **Safety Car a meio** | 2 a 10 (6), 0 durante | 0 durante (1) | 0 durante (3) | `plan.sc_pit` (4) | (14) |

Na cena cheia há dois números porque se corre em duas línguas, com frases de durações diferentes. "Só o essencial" fica em 14 e "mais detalhe" em 22. O Overtake abre em 4 voltas e ouve-se 3 vezes: a que falta é a da volta de saída das boxes. O modo esquecido ouve-se uma vez.

**O que uma curva acabou de custar** mediu-se com um tempo a fingir de 0,95 s para os quatro fins; desde 28/12/2026 o teste usa as gravações, e os intervalos mantêm-se. Sem eles não se ouvia nenhuma: a cena dos erros soltos ficava em 8 frases, como a limpa. Quando falta
combustível ouve-se quase só até à ordem: depois de "levanta o pé antes das travagens", travar cedo é o que se lhe pediu, e as três curvas onde levanta ficam de fora até ao fim. Em "só o essencial" nunca se diz.

**Pedidos do piloto (P2), em todas as cenas de 22 voltas:** 3 perguntas, "box" na volta da paragem e um lembrete: 5 respostas, nem mais nem menos. As respostas são do Engenheiro e não entram nas colunas; o
lembrete é do Estratega e conta na dele. Do "box" até às boxes, zero conselhos de curva e de pneus, e nada de "levanta o pé"; na volta seguinte, com os pneus novos frios, um "Volta de saída".

O combustível é hoje da voz da Energia e continua a ser. O P5 volta a medir quando entrar.

Em todas as cenas, em todas as línguas:
1. Nunca mais de 3 frases não obrigatórias numa volta (1 em "só o essencial", 5 em "mais detalhe").
2. Nenhuma frase `Normal`, `Low` ou resposta está a tocar quando começa uma travagem. Exceção escrita no teste: a resposta que esperou 20 s.
3. Nenhum aviso de segurança é adiado: os mesmos avisos críticos, no mesmo instante, com e sem conselheiros. O mesmo para penalização e para o aviso de chuva. **Uma exceção, de propósito:** "Com esta chuva, trava mais cedo." dá a vez a uma ordem de parar que também esteja à espera, e sai uns 4,7 s mais tarde (10,3 s no pior caso, em 60 corridas inventadas à chuva [sim]). O aviso de que chove e a ordem dizem-se antes dela, e quem perde a entrada das boxes faz uma volta inteira com os pneus errados.
4. Nenhuma regra em sombra foi dita.
5. Toda a frase dita tem todos os pedaços gravados.
6. Cada frase repetida respeita o seu intervalo.
7. Nunca duas instruções opostas na mesma curva em 2 voltas seguidas.
8. Em cada jogo de pneus, conselhos de duas curvas no máximo, e nada nas duas últimas voltas.
9. O que uma curva acabou de custar: no máximo oito por corrida e uma por volta, nunca no último lugar da volta, nunca nas duas últimas voltas, e nunca numa curva onde se mandou levantar o pé.

### Onde as partes se cruzam
Cada linha tem o seu teste (`pipeline/src/tests/juntas.rs` e `energia.rs`):

| Quando | O que se ouve |
|---|---|
| A ordem dos pneus, o Overtake e o que a curva custou querem a mesma reta | Nesta ordem. "Os pneus estão bem." é só uma leitura e fica depois do Overtake. A da curva nunca leva o último lugar da volta: cala-se, não conta como dita, e o mesmo erro mais tarde ainda se ouve. Em "mais detalhe" cabem as três |
| Perdem a reta e passam 15 s | O Overtake volta a dizer-se se ainda o tiver, e os pneus também. A da curva não: já ninguém sabia de que curva era |
| Pergunta pela bateria e ouve "Bateria cheia, podes gastar." | Durante uma volta inteira não ouve "Volta ao modo de energia médio.", também depois da meta |
| "Box" na volta em que o Overtake abre | A resposta, "Overtake disponível." sem o sítio, e o lembrete |
| "Box" (nesta volta, ou na próxima) com o que a curva custou por dizer ou já à espera | Não se diz, nem conta como dita |
| Falta combustível: ouviu a ordem na meta, ou como resposta à pergunta com a frase já à espera | "Travaste cedo." não se diz. "Passaste devagar." só numa curva onde não se mandou levantar o pé |
| Mandou-se poupar os pneus | O mesmo com "Travaste cedo." e "Aceleraste tarde." |
| A ordem de poupar nasce na mesma meta do anúncio de uma curva | Só a ordem, se ela calava o conselho dessa curva. Se não calava, as duas |
| Última volta da janela, ou a volta em que o engenheiro manda parar | "Overtake disponível." sem o sítio, e nada do que uma curva custou |
| O engenheiro anunciou a 12 e ele disse "vou parar na treze" | "Box nesta volta." só na 13: é o lembrete dele. Nem "Última volta da janela: para nesta volta." antes dela |
| "Box nesta volta." e ele responde "vou às boxes" | É nesta volta, e não na seguinte |
| Na volta da ordem, antes de a ouvir, diz "fico em pista" | "Fica fora.", e mais nada: nem a ordem, nem "Janela de paragem aberta." |
| "Última volta da janela: para nesta volta." e "Com esta chuva, trava mais cedo." à espera ao mesmo tempo | Primeiro a ordem de parar. O conselho de chuva só passa à frente quando corta uma frase ou o intervalo a seguir a ela, que a ordem respeita. **É o único que dá a vez:** carro lento, bandeira azul, penalização, limites de pista ou dano saem antes da ordem de parar, mesmo que ela tenha chegado primeiro |
| "Onde estou a perder tempo?" logo a seguir ao que uma curva custou | A resposta conta com essa passagem. Antes disto podia ouvir "Tens os detalhes no painel.", com o ecrã a dizer que perdia pouco em todas |
| "Não dá para travar mais tarde na curva 1", a seguir a ouvir que travou cedo lá | "Entendido.", e até ao fim da corrida não se fala dessa curva, a não ser que ele pergunte |
| Um flashback desfaz as três, ditas ou à espera | A da curva não se diz, não se repete a pedido e não entra na resposta. Da bateria nada até fechar essa volta; depois, só se tiver o Overtake outra vez, e passadas duas voltas se já o tinha ouvido |

**Os acertos de 27/12/2026**, nas mesmas 200 corridas inventadas de 22 voltas, com perguntas, antes e depois [sim]:

| | Antes | Depois |
|---|---|---|
| Anúncios de uma curva que ficaram sem o conselho dela | 7 em 27 | 1 em 23: nessa volta ele pediu a paragem |
| "Tens combustível para mais N voltas." a prometer o fim quando não chegava | 24 em 393 | 7 em 345: o consumo mudou depois de se medir |
| Respostas que só mandam ver o painel | 261 em 961 | 94 em 961 **com as sete frases novas gravadas**; até lá, 263 |
| "Está a chover: paramos para intermédios." | | 4,6 s mais cedo, ao meio, em 31 corridas com chuva |
| "Poupa combustível…" sempre igual | 271 vezes | 122, e 150 vezes "Assim não chegas ao fim. Poupa mais combustível." (com ela gravada) |

**Os quatro fins da secção 12, gravados a 28/12/2026, são o que mais faz falar de curvas.** Com os carros afastados, 72 em cada 100 dessas corridas não ouviam nada de curvas sem eles, e 40 com eles [sim] (medido antes da gravação, com um tempo a fingir de 0,95 s para cada um; os verdadeiros têm entre 0,94 e 1,70 s, conforme a língua).

**Uma cena curta por jogo:** iRacing, ACC, LMU, F2 e carro de 2025. No iRacing, no ACC e no LMU, zero frases do P3 ao P5; no F2 e no carro de 2025, nada de Overtake. Nenhuma pergunta sem resposta (combustível, distâncias, voltas, paragem, pneus e bateria, e a "melhor volta" antes de haver uma), e distância 0 tratada
como "não se sabe". Nos três primeiros nunca se diz "trava mais tarde", porque a app não sabe se há um carro à frente.

---

## 12. Frases

### Combinações novas a ligar no P0a (áudio que já existe)

| Texto em pt-PT | Ids | Manda |
|---|---|---|
| Onde perdeste mais tempo foi na curva N. | `summary.lost_most` + `corner.end.N` | nada |
| Curva N, muito bem, igual à referência. | `corner.N` + `corner.good` | nada |
| Boa travagem. / Isso mesmo. | `praise.good_braking` / `praise.thats_it` | nada |
| Boa volta! Mas ainda há tempo na travagem da curva N. | `praise.good_lap` + `praise.more_in_braking` + `corner.end.N` | nada |
| Overtake disponível. (Usa-o à saída da curva N.) | `energy.overtake_available` (+ `energy.overtake_use_exit` + `corner.end.N`) | conduzir |
| Volta ao modo de energia médio. | `energy.medium` | conduzir |
| Guarda energia na reta para a saída da curva N. | `energy.save_for` + `corner.end.N` | conduzir |
| Modo de energia máximo a partir da curva N. | `energy.max_from` + `corner.end.N` | conduzir |
| Levanta o pé antes da curva N. | `energy.harvest_before` + `corner.end.N` | levantar o pé |
| Bateria baixa, recupera energia. / Bateria cheia, podes gastar. | `energy.battery_low` / `energy.battery_full` | nada |
| Volta de saída, aquece os pneus. | `session.out_lap` | nada |
| Box nesta volta. / Fica fora. / Paramos na volta N. | `pit.box_this_lap` / `pit.stay_out` / `pit.on_lap` + `lap.end.N` | nada |
| A tua última volta foi de T. / Ainda não tens nenhuma volta válida. | `voice.last_lap` + `time.*` / `voice.no_valid_lap` | nada |
| Estás a mais de dez segundos do carro da frente (de trás). | `gap.start` + `gap.ahead.many` (`gap.behind.many`) | nada |
| Tens os detalhes no painel. | `summary.see_panel` | nada |
| Curva N: mais X décima(s). Travaste tarde. / Travaste cedo. / Passaste devagar. / Aceleraste tarde. | `corner.N` + `delta.plus.X` + `pass.late` / `pass.early` / `pass.slow` / `pass.throttle`. N de 1 a 30, X de 1 a 9 | nada |
| Curva N: mais X décimas. (sem causa clara, X de 3 a 9) | `corner.N` + `delta.plus.X` | nada |
| A seguir, curva N, acelera com suavidade à saída. / menos volante na entrada. / acelera um pouco mais tarde. | `corner.next.N` + `rain.smooth_throttle` / `limits.tip_less_steer` / `limits.tip_throttle_later` | conduzir |

"Poupa combustível, levanta o pé antes das travagens." já existe e leva a marca **nada**: é um pedido geral, para cumprir quando puder.

**Antes de ligar:** alguém ouve as junções nas 4 línguas. Nunca foram ouvidas juntas, e as da última linha foram gravadas como frases inteiras, não como fim de outras.

### Faltam gravar (pedir à Conta B em `EM-CURSO.md`; nada disto se grava sem o sim do Diogo)

| Ordem | Frase | Para quê |
|---|---|---|
| 1 | "Entendido. A paragem pede-se no jogo." (**gravada e ligada**) | P2: sem ela, a resposta a "box" é só o painel |
| 2 | "leva mais velocidade." (fim de frase, junta-se a "A seguir, curva N,") (**gravada e ligada**) | P1: de 58 % para 87 % das corridas com um conselho [sim] |
| 3 | "Os pneus estão bem." (**gravada e ligada**) | P2 e P4 |
| 4 | "Bateria a meio." (**gravada e ligada**) | P2 |
| 5 | "Asa da frente mais um." e "Asa da frente menos um." | Conselho da asa, mais tarde |
| 6 | Os quatro fins de "Curva N: mais X décimas.", na tabela em baixo (**gravados, 28/12**) | P1: o que uma curva acabou de custar, com a causa. Cada um serve a sua causa |
| 7 | As sete frases da segunda tabela em baixo | P2 e P4: uma resposta em vez do painel, e não repetir o mesmo a quem já está a poupar. Cada uma funciona sozinha |
| 8 | As da última tabela em baixo (**por decidir**) | P2: responder com voz ao que hoje só se lê no painel. Não estão no catálogo |

**As da ordem 1 a 6 já estão gravadas nas 4 línguas** (estão nos manifestos; as duas da asa ainda não se usam). **Faltam as da ordem 7:** 7 frases curtas em 4 línguas, 28 gravações. A 28/12 o Diogo só mandou gravar os quatro fins.

| Id (`tipo: fim`) | pt-PT | pt-BR | en-GB | es-ES |
|---|---|---|---|---|
| `pass.late` | Travaste tarde. | Você freou tarde. | You braked late. | Has frenado tarde. |
| `pass.early` | Travaste cedo. | Você freou cedo. | You braked early. | Has frenado pronto. |
| `pass.slow` | Passaste devagar. | Você passou devagar. | You were slow mid-corner. | Has pasado despacio. |
| `pass.throttle` | Aceleraste tarde. | Você acelerou tarde. | You were late on the throttle. | Has acelerado tarde. |

| Id (`tipo: fim`) | pt-PT | pt-BR | en-GB | es-ES |
|---|---|---|---|---|
| `fuel.still_short` | Assim não chegas ao fim. Poupa mais combustível. | Assim você não chega ao fim. Poupe mais combustível. | You won't make the finish like this. Save more fuel. | Así no llegas al final. Ahorra más combustible. |
| `fuel.just_enough` | Tens combustível à justa. | Você tem combustível no limite. | You have only just enough fuel. | Tienes el combustible muy justo. |
| `tyres.not_to_end` | Os pneus não aguentam até ao fim. | Os pneus não aguentam até o fim. | The tyres won't last to the end. | Los neumáticos no aguantan hasta el final. |
| `pit.already` | Já paraste. | Você já parou. | You have already stopped. | Ya has parado. |
| `gap.leading` | Vais em primeiro. | Você está em primeiro. | You are leading. | Vas primero. |
| `energy.above_half` | Ainda tens mais de metade da bateria. | Você ainda tem mais da metade da bateria. | You still have over half the battery. | Aún tienes más de la mitad de la batería. |
| `energy.below_half` | Tens menos de metade da bateria. | Você tem menos da metade da bateria. | You have less than half the battery. | Tienes menos de la mitad de la batería. |

As sete da segunda tabela já estão no catálogo (`agent/voice/catalog/`), sem áudio; as traduções das onze estão por rever. Enquanto faltarem, a prontidão das línguas diz "faltam 7" em cada uma, e nenhuma pode subir de estado no Super
Admin. Depois de gravar: `scripts/voz/frases_web.py`, `scripts/prontidao-linguas.py`, e alguém ouve as junções nas 4 línguas. No código não muda nada: a frase passa a ouvir-se sozinha.

**Para o Diogo decidir** (P2, as outras perguntas). Nenhuma está no catálogo nem no código, e as traduções estão por rever. Por ordem de utilidade:

| Id | pt-PT | pt-BR | en-GB | es-ES |
|---|---|---|---|---|
| `damage.none` | Não tens danos. | Você não tem danos. | No damage. | No tienes daños. |
| `rain.none_forecast` | Não há chuva prevista. | Não há previsão de chuva. | No rain in the forecast. | No hay lluvia prevista. |
| `penalty.none` | Não tens penalizações. | Você não tem punições. | No penalties. | No tienes sanciones. |
| `answer.game_does_not_say` | O jogo não me dá esse dado. | O jogo não me dá esse dado. | The game doesn't give me that. | El juego no me da ese dato. |
| `answer.not_yet` | Ainda não sei responder a isso. | Ainda não sei responder a isso. | I can't answer that yet. | Todavía no sé responder a eso. |
| `pit.rejoin.1` a `pit.rejoin.22` (só depois de confirmado no jogo) | Se parares agora, voltas em nono. | Se parar agora, você volta em nono. | Box now and you're out in P9. | Si paras ahora, sales noveno. |
| `limits.none` | Ainda não tens avisos de limites. | Você ainda não tem avisos de limites. | No track limits warnings yet. | Aún no tienes avisos de límites. |
| `flag.no_safety_car` | Não há Safety Car. | Não há Safety Car. | No Safety Car. | No hay Safety Car. |
| `radio.hear_you` | Estou a ouvir-te. | Estou te ouvindo. | I can hear you. | Te oigo. |

São 30 frases em 4 línguas (as 22 do lugar, uma por lugar), 120 gravações; sem as do lugar, 8 frases e 32 gravações.

Só depois do P5 confirmado: "Estás a bloquear as rodas da frente.", "Passa a travagem um ponto para trás." e "para a frente.", "Diferencial menos cinco.".

---

## 13. O que se pode fazer ao mesmo tempo, e a ordem de junção

| Vaga | Trabalhos ao mesmo tempo | Começa quando |
|---|---|---|
| **0** | Queixa em `prefs.rs`; análise das voltas guardadas; P0c (simulador); gravação de 10 minutos; lote de frases | já |
| **1** | **P0a**, sozinho nos ficheiros do árbitro | os dois ramos no `main` |
| **2** | **P0b**; e as partes puras de P1 (`priorities.rs`), P2 (`voice_request.rs`, `answers.rs`), P3 (`energy.rs`), P4 (`stint.rs`, `fuel_lift.rs`) e P5 (`motion_ex.rs`, `grip.rs`) | os tipos do P0a no `main` |
| **3** | Ligar P1, P2, P3, P4 e P5 à app, cada um no seu ficheiro de `conselheiros/` | P0b no `main` |
| **4** | **P6** | P1 e P2 no `main`, voz e fornecedor escolhidos |

| Ficheiro | P0 | P1 | P2 | P3 | P4 | P5 | P6 |
|---|---|---|---|---|---|---|---|
| `engineer/arbiter.rs` | a | | | | | | x |
| `engineer/budget.rs`, `orders.rs`, `shadow.rs` | b | | | | | | |
| `engineer/speech.rs`, `speech/corrida.rs`, `live.rs` | a | | | | | | |
| `engineer/prefs.rs` | a (`race_timing`) | | queixa, na vaga 0 | | | | |
| `engineer/priorities.rs`, `praise.rs` | vazio | x | | | | | |
| `engineer/voice_request.rs`, `answers.rs` | vazio | | x | a resposta da bateria | | | |
| `engineer/energy.rs`, `energy/sheet.rs` | vazio | | | x | | | |
| `engineer/stint.rs`, `tyres.rs`, `car_health.rs`, `fuel_lift.rs`, `pipeline/especialistas.rs` | vazio | | | | x | | |
| `engineer/summary.rs` | | | | 2 linhas | 1 linha | | |
| `engineer/grip.rs` | vazio | | | | | x | |
| `pipeline/lib.rs` | b: os ganchos | | `on_driver_said` | | | `fora_de_ordem` | |
| `pipeline/conselheiros/*.rs` | b: vazios | prioridades | | energia | pneus | aderencia | prioridades |
| `pipeline/tests/justo.rs` | | x | | | | | |
| `telemetry-f1` | | | | `session.rs` | | `motion_ex.rs`, `lib.rs` | |
| `app/agent.rs` | a: durações | | `Status` | | | | envio |
| `app/ui/*` | | | x | | janela dos pneus | botões da sombra | |
| `audio/*` | | | | | | | x |
| `corrida_24/simulador.rs` | c | | | | | | |

**Choques que restam:** `summary.rs` (P3 e P4, funções diferentes), `app/ui` (P2, P4 e P5) e a cena da corrida inteira, onde cada passo acrescenta os seus intervalos.

**Junção sugerida na vaga 3:** P2, P1, P4, P3, P5. Cada um junta o `main` antes do PR e volta a correr a corrida inteira. O P5 pode entrar em qualquer altura, porque não fala.

**Versões** (mudado a 26/12, para o piloto ter mais cedo o que já está pronto): 0.2.4 com a queixa, a travagem sem placas e os clips. 0.2.5 com P0 e P1, e com o que dos passos P2 a P5 estiver pronto. Depois, o P6 e as regras que a gravação e 3 corridas tiverem confirmado. O P0 não sai numa versão sem o P1.

---

## 14. Da sombra à voz

Uma regra só passa a falar com um PR próprio que muda a constante dela de `Voice::Shadow` para `Voice::Speaks` e mostra:
1. O sinal visto numa gravação do jogo, com o valor medido.
2. Três corridas reais, novas ou já guardadas, em que 8 em cada 10 linhas estavam certas quando se vê a volta [nosso].
3. Nenhum caso em que a frase teria dito uma coisa falsa.
4. A cena correspondente na corrida inteira.

**O piloto tem de saber o que ainda não fala.** Nas novidades da versão e na janela: "O engenheiro já mede a bateria e a aderência em cada curva, mas ainda só fala do que confirmámos no jogo." E também: "Com um carro colado a ti, à frente ou atrás, não comenta as tuas curvas: o tempo é o da luta, e não o teu."

---

## 15. Riscos

- **Pode parecer calado.** Com as frases de hoje, 4 em cada 10 corridas simuladas ficam sem nenhuma prioridade, e quando há sai em média perto da volta 8. Até lá falam o Overtake, as distâncias e as
  respostas. O que mais melhora isto é a frase "leva mais velocidade." e, depois, as melhores passagens de outras sessões.
- **No meio de um pelotão quase não há conselhos de curva, e é de propósito.** Atrás ou à frente de um carro colado, o tempo de uma curva é o da luta, e não o do piloto: boa parte do que se dissesse dela era engano (secção 16). Em
  200 corridas inventadas, já com os quatro fins da secção 12 a fingir de gravados, 99 em cada 100 das de pelotão não ouviram nada de curvas, contra 75 a seguir sempre o mesmo carro e 40 com os carros afastados [sim]. Em luta fala-se do que é certo com carros à volta: onde eles
  estão, as distâncias, o Overtake, os pneus, o combustível, a paragem e as respostas ao que ele pergunta.
- **A simulação é inventada.** O acerto numa corrida real só se sabe com a sombra do P1.
- **"Modo de energia máximo"** não é o nome que o jogo usa (médio, hotlap, boost). Fica em sombra até o piloto dizer que o percebe.
- **`overtake_available`:** por ver se fica a 1 enquanto está ativo. A regra dos 2 pacotes e o "já ativo" protegem, mas confirma-se na primeira corrida.
- **O tempo até à travagem vem da referência.** Com o carro mais lento sobra tempo; com reboque, Overtake ou pneus novos falta, e por isso a margem sobe.
- **Regras de ajustes por curva** (repartição diferente em cada curva) ficam de fora. Ninguém mediu quanto um piloto consegue ouvir e mexer por volta.
- **O gravador e a app usam a mesma porta.** Pelo código, só um a pode abrir de cada vez; no Windows não foi experimentado. O guião pede a app fechada.

---

## 16. Decisões do Diogo

| N.º | Pergunta | Recomendação |
|---|---|---|
| 1 | **Gravar já as 6 frases em falta** (secção 12), nas 4 línguas? Custa 1 a 7 cêntimos de dólar no total. | **Sim, e as duas primeiras antes de tudo:** "Entendido. A paragem pede-se no jogo." e "leva mais velocidade.". Se a voz do engenheiro mudar mais tarde, regravam-se com as outras. |
| 2 | **Falar menos e acertar mais?** Só dá um conselho de curva quando o erro aparece em 3 das 4 últimas passagens, e no máximo 3 frases por volta. | **Sim.** Quem quiser mais escolhe "mais detalhe" (5 por volta). Se nas corridas reais parecer calado, mudam-se duas constantes. |
| 3 | **Medições e melhores passagens guardadas no PC do piloto:** ligado por omissão para todos? | **Sim, com um interruptor e um botão "Apagar".** Nunca saem do PC. São elas que dizem quando a bateria e a aderência podem passar a falar. |
| 4 | **Voz gerada na hora (P6):** que fornecedor, e autorizar o teste de tempos? São 40 pedidos, cerca de 14 cêntimos a 0,04 $ por mil letras. | **Autorizar o teste, mas só ligar o P6 se a voz for igual à das frases gravadas** (10 pares ouvidos sem distinguir). Até lá, só frases gravadas em pista. |
| 5 | **Mais conselhos de curva a quem não repete os mesmos erros?** Duas mudanças: não deitar fora a passagem só por haver um carro atrás, quando o conselho é de saída; e dizer o erro que se repete em várias curvas. Por agora ouve onde perde tempo se perguntar e o que uma curva acabou de lhe custar. | **Decidir antes de publicar.** A primeira depois de ver `so_carro_atras` em corridas verdadeiras. A segunda precisa de frases novas, gravadas nas 4 línguas. **O carro só atrás já se mediu em simulação** (em baixo): a recomendação passou a ser deixar como está. |

### O carro só atrás: o que se mediu (27/12/2026)

Nada mudou no código. Hoje uma passagem com um carro atrás a menos de 1 s não conta, porque o piloto pode estar a defender-se. Compararam-se três regras no agente inteiro, com 200 corridas inventadas por linha e por regra [sim]:
**(a)** como está; **(b)** deixa de sujar os conselhos de curva e, no que uma curva custou, a saída e a velocidade; **(c)** não suja nada. Cada casa tem os conselhos certos / errados por corrida e, a seguir, quantas vezes por corrida se diz o que uma curva
custou, com a percentagem em que a causa estava errada.

| Corridas | (a) como está | (b) | (c) |
|---|---|---|---|
| Só um carro atrás, dois vícios, defende-se | 0,29 / 0,07; 1,01 (1 %) | 0,58 / 0,96; 3,29 (53 %) | 0,69 / 0,85; 3,85 (53 %) |
| Só um carro atrás, dois vícios, não se defende | 0,30 / 0,07; 0,97 (2 %) | 0,66 / 0,26; 1,65 (5 %) | 0,85 / 0,23; 1,98 (4 %) |
| Só um carro atrás, piloto irregular, defende-se | 0 / 0,12; 1,27 (1 %) | 0 / 1,38; 3,63 (39 %) | 0 / 1,23; 4,11 (39 %) |
| Pelotão, piloto irregular, defende-se | 0 / 0,07; 0,96 (1 %) | 0 / 0,51; 1,91 (32 %) | 0 / 0,41; 2,12 (34 %) |
| Pelotão, dois vícios, defende-se | 0,17 / 0,06; 0,75 (3 %) | 0,27 / 0,38; 1,61 (44 %) | 0,33 / 0,30; 1,83 (43 %) |

- Com o piloto a defender-se, as corridas com pelo menos um conselho errado passam de 3 a 12 em cada 100 para 27 a 73 com (b) e 22 a 66 com (c).
- As outras regras dão cerca do dobro dos conselhos certos a quem tem vícios, e nenhum ao piloto irregular. Os errados sobem 5 a 14 vezes quando ele se defende, e 3 a 4 quando não. Quase todo o engano é dizer "Passaste devagar." a quem
  fechou a porta.
- Deixar passar só "Aceleraste tarde.", quando travou e passou como sempre, não deu nem mais uma frase.

**Recomendação: (a), deixar como está.** Só vale a pena voltar a isto com uma forma de saber que ele se está a defender. Continua a ser uma decisão do Diogo.

**O que não se mediu:** o jogo a sério (a linha `so_carro_atras` da sombra continua a servir para isso), nem um limite mais curto do que 1 s para o carro de trás. O piloto que se defende é inventado: trava 10 a 35 m mais cedo, passa 5 a 12 % mais
devagar e acelera 5 a 35 m mais tarde. As contas são de antes de se dizer só o tempo sem causa clara.

---

## 17. O que ver no jogo (10 minutos)

Serve para afinar a bateria, os bloqueios, a patinagem, a repartição, o diferencial e a asa. Não precisa de nenhuma versão nova da app: o gravador já guarda tudo.

**Preparar (não conta para os 10 minutos)**
1. **Fecha a LapsMate.** A app e o gravador usam a mesma porta.
2. No jogo, Definições de telemetria: UDP ligado, 127.0.0.1, porta 20777, **60 Hz**, formato **2026**.
3. Ajudas: **ABS, controlo de tração e ajuda de ERS desligados.**
4. Grande Prémio com treino livre: **Áustria** (volta curta), seco, carro de 2026, pneus médios.
5. Na pasta do gravador: `drivingai-gravador gravar --minutos 15`. Tem de aparecer "A gravar em sessao-….dai".

**Em pista (8 voltas, contando que cada uma dá pouco mais de 1 minuto)**

| Volta | O que fazer |
|---|---|
| 1, saída | Numa reta, leva a repartição ao mínimo e ao máximo, ponto a ponto. Depois o diferencial. Deixa como estava. |
| 2 | Volta normal e limpa, em modo médio. |
| 3 | Repartição toda para a **frente**. Boost em toda a reta da meta. Trava com muita força na curva 3: as rodas da frente têm de bloquear. |
| 4 | Repartição toda para **trás**. Reta da meta em médio. Trava com força na curva 3, ainda a direito: bloqueiam as de trás. |
| 5 | Repartição normal, diferencial no **mínimo**. Sai da curva 3 a acelerar cedo de mais: tem de patinar. Entra depressa de mais na curva 4: a frente alarga. |
| 6 | Diferencial no **máximo**. Faz a mesma saída da curva 3. Antes da curva 4, levanta o pé uns 50 metros antes de travar. |
| 7 | Diferencial normal. No menu das boxes muda a asa da frente um ponto, **sem parar**. Levanta outra vez 50 metros antes da curva 4. |
| 8 | Volta normal e limpa. No fim, Ctrl+C na janela do gravador. |

Se uma coisa não sair (não bloqueou, não patinou), segue em frente: não faz mal.

**No fim, três perguntas**
1. Qual foi o mínimo, o máximo e o salto de cada ponto na repartição e no diferencial?
2. Em que voltas viste fumo ou sentiste o carro a escorregar?
3. Se o engenheiro disser "Modo de energia máximo a partir da curva oito", percebes que é o boost?

Depois comprime o ficheiro `.dai` em zip e envia-o. São 300 a 400 MB antes de comprimir.

**Fica para outro dia, porque não cabe em 10 minutos**
- Uma corrida de 5 voltas com carros: é a única forma de ver o Overtake a ficar disponível.
- Uma corrida com duas paragens, com a app aberta: mostra que janela dá o jogo depois da primeira. Fica na sombra, em `paragem.janela_depois`.
- Uma corrida com bandeira vermelha e troca de pneus: mostra se o jogo conta essa troca como uma paragem. Se não contar, fica na sombra, em `paragem.pneus_sem_paragem`.
- 3 voltas a fundo e 3 a levantar 50 metros em todas as travagens fortes: mede quanto combustível e bateria se poupam, quanto tempo custa e se a asa ativa se fecha.
