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
   subviragem, repartição, diferencial e asa. "Ficou sem bateria numa reta" pode falar já na 0.2.4 se a análise das voltas guardadas o confirmar (secção 7).
10. **A paragem nunca parece pedida.** A resposta certa é "Entendido. A paragem pede-se no jogo.", por gravar. Nunca se responde só "Entendido.".

---

## 2. Orçamento de voz (todos os temas juntos)

Vale **em corrida**: sessão de corrida com qualquer modo menos o de Qualificação. Uma só função, `em_corrida()`, decide isto para tudo o que está neste documento.
Treino em modo Corrida e corrida em modo Qualificação ficam como hoje.

| Nível escolhido pelo piloto | Frases por volta | Curvas | Bateria | Pneus e combustível | Distâncias | Outros |
|---|---|---|---|---|---|---|
| Só o essencial | 1 | 1 | 1 | 1 | 0 | 0 |
| Normal | 3 | 2 | 1 | 1 | 1 | 1 |
| Mais detalhe | 5 | 3 | 1 | 2 | 1 | 1 |

- **Não contam:** segurança (`Critical`), regras, penalizações, chuva e asa partida (`High`), e respostas ao piloto.
- **Um só limite.** Em corrida manda este orçamento; `max_corner_calls_per_lap` fica só para treino e qualificação.
- **A última vaga da volta fica para conselhos.** Uma informação que pode esperar (`Low`: distâncias, elogios, leitura de combustível) nunca a gasta.
- **Quem passa à frente:** prioridade da mensagem, depois a mais antiga (regra de hoje).
- **Conta-se uma vez.** Uma frase cortada por um aviso e dita outra vez conta como uma. Uma frase que o piloto corta ao carregar no botão conta como ouvida.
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
| Poupar combustível | quando a frase se ouve | quando o combustível chega | Os filtros do modo Poupar combustível: nada de "trava mais tarde" nem de mudança |
| Poupar pneus | quando a frase se ouve | na paragem | Os filtros do modo Poupar pneus: nada de "trava mais tarde" nem de "acelera mais cedo" |
| Curvas onde levantar | com a ordem de combustível | com ela | O P1 não fala dessas curvas, e as passagens lá não contam |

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
- Cada função chama os quatro ficheiros sempre na mesma ordem. Assim P1, P3, P4 e P5 não tocam em `lib.rs`.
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
| Uma curva custa-lhe tempo de forma repetida **e é a que mais custa** | "Onde perdeste mais tempo foi na curva oito." `summary.lost_most` + `corner.end.8` | Ao passar na meta, uma vez por prioridade | Não é a de maior perda; não há onde dizer o que fazer lá; é a primeira curva depois da meta; "só o essencial"; carro perto; amarela, Safety Car, boxes; 2 últimas voltas |
| O que fazer lá | "A seguir, curva oito, acelera a fundo quinze metros mais cedo." `corner.next.8` + `throttle.earlier.15` | Na reta antes, a acabar 1,5 s antes da travagem | Se a frase não couber ou com carro ao lado |
| O mesmo, noutros erros | `corner.next.8` + `brake.earlier.15` ("trava quinze metros mais cedo"), + `gear.do.3` ("faz a curva em terceira"), + `brake.later.15` | Igual | "Mais tarde" tem regras próprias, em baixo |
| Passa devagar a meio da curva | "A seguir, curva oito, leva mais velocidade." `corner.next.8` + **por gravar** | Igual | Enquanto não houver áudio, este erro não faz prioridade |
| A reta antes da curva é curta | "Curva oito, trava quinze metros mais cedo." `corner.8` + `brake.earlier.15` | Na reta mais próxima antes dela onde caiba, com **três curvas pelo meio no máximo** e números oficiais | Se não couber em lado nenhum, nem se anuncia: a vez é da curva seguinte |
| Não melhorou, ou só um bocado | Só mais uma vez, com os metros que ainda faltam | Na volta seguinte | Depois disso larga a curva, calado |
| Fez o que se pediu e está igual à melhor passagem dele | "Curva oito, muito bem, igual à referência." `corner.8` + `corner.good` | À saída dessa curva | Nunca diz que piorou |
| Fez o que se pediu e já perde pouco (menos de 150 ms) | "Boa travagem." `praise.good_braking` se o erro era travar; senão "Isso mesmo." `praise.thats_it` | À saída dessa curva | Igual |
| Uma curva acabou de lhe custar claramente mais do que costuma, **mesmo que não se repita** | "Curva oito: mais três décimas. Travaste tarde." `corner.8` + `delta.plus.3` + `pass.late` (**por gravar**) | À saída dessa curva | "O que uma curva acabou de custar", em baixo |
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
- **Elogio:** duas voltas seguidas, ou três se pelo meio houve uma que não conta (trânsito, anulada). Uma volta anulada nunca se julga.
- **Em ritmo**, o mínimo sobe de 150 para 200 ms.
- **"Cuidado com a traseira na saída das curvas lentas"** é uma ordem até à paragem, como "Poupa os pneus".
- **"Boa volta! Mas…"** segue as regras dos conselhos (ordens, 2 últimas voltas, Safety Car, amarela, boxes, carro perto). Se já não se pode pedir, fica "Boa volta!".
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
- contar passagens em trânsito, ou deixar de sujar as que só têm um carro atrás: primeiro mede-se, com a linha da sombra;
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

### O que uma curva acabou de custar

**Porquê.** As prioridades só falam de erros que se repetem. Quem conduz de forma irregular quase não repete nenhum de uma volta para a outra, e ficava sem ajuda.

**O que o piloto ouve**, à saída da curva: "Curva oito: mais três décimas. Travaste tarde." É um facto do que aconteceu. Não pede metros nem manda fazer nada (marca **nada**). Dura cerca de 3 s [calc]. As quatro
causas ainda não têm áudio (secção 12): **até lá a frase não sai, nem metade.**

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
| Chegou à curva mais devagar do que na melhor passagem | 10 km/h ou mais: cala-se, o erro foi antes | [sim] |

**O tempo que se diz** conta-se contra o meio das duas melhores passagens, porque uma só pode ter sido sorte, e arredonda-se para baixo. Menos de uma décima não se diz (com o piloto em ritmo, menos de duas).

**A causa** é a primeira que se vir. Sem nenhuma clara, cala-se:

| Causa | Quando |
|---|---|
| "Travaste tarde." | travou mais de 15 m depois da melhor passagem, e passou mais de 5 km/h mais devagar. E também pior do que ele costuma lá (o meio das passagens dele): travou pelo menos 8 m depois, e passou pelo menos 8 km/h mais devagar [sim] |
| "Travaste cedo." | travou mais de 15 m antes, e pelo menos 60 % da perda foi antes do ponto mais lento |
| "Passaste devagar." | mais de 5 km/h a menos no ponto mais lento, sem ter travado mais tarde |
| "Aceleraste tarde." | a fundo mais de 20 m depois, com 60 % da perda depois do ponto mais lento. Só se o resto da curva foi igual (travagem até 8 m depois, velocidade até 3 km/h a menos): acelerar tarde é muitas vezes o fim de outro erro |

**Cala-se** com um carro à frente, atrás ou ao lado nessa curva; se viu um carro parado ou lento mais à frente ao fazê-la, ou nos 400 m antes dela (abrandou por ele, talvez porque o engenheiro o avisou);
com amarela, Safety Car, boxes ou volta de saída, e no resto da volta em que o Safety Car recolhe (os pneus e os travões estão frios); com a volta anulada, chuva, dano, ou sem se saber como está o carro (iRacing, ACC e LMU); onde se
mandou levantar o pé, e nas causas que uma ordem de poupar explica; num pneu que escorrega lá (menos "Travaste tarde."); com o tema calado, em "só o essencial" e nas duas últimas voltas. Também na curva da prioridade
em curso, se já se ouviu ou se a causa é outra, e nas curvas que as prioridades já fecharam. Enquanto espera pela vez, tudo isto se volta a ver; um flashback tira-a da fila.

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
- só o tempo, sem a causa: não diz o que fazer com ele;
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
pub struct Slip { pub corner: u8, pub apex_m: f32, pub from_m: f32, pub end_m: f32, pub lap: u8, pub said_ms: f32, pub why: Slipped }
pub fn slip_text(s: &Slip) -> String;                            // "Curva 8: mais três décimas. Travaste tarde."

impl Priorities {
    pub fn slip(&mut self, s: &[Sample], h: &Here, coach: &LiveCoach, prefs: &DriverPrefs) -> Option<Slip>;   // a seguir a cada `on_progress`
    pub fn slip_can_go(&self, s: &Slip, h: &Here, coach: &LiveCoach, prefs: &DriverPrefs) -> bool;            // os limites e o que se passa
    pub fn slip_serves(&self, s: &Slip, h: &Here, coach: &LiveCoach, prefs: &DriverPrefs) -> bool;            // só o que se passa, enquanto espera
    pub fn slip_heard(&mut self, s: &Slip, lap: u8, d: f32);     // só aqui conta para os limites
    pub fn slip_unheard(&mut self, s: &Slip);                    // cortada a meio e já não se repete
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
- As mesmas voltas com e sem ela: as prioridades dizem exatamente o mesmo, no mesmo sítio, e os avisos de segurança, regras e chuva saem no mesmo instante.
- **Testes que mudam:** `pipeline/src/tests/justo.rs` e os outros que esperam conselhos do treinador antigo numa sessão de corrida passam para sessão de treino; os mesmos cenários
  repetem-se em corrida contra `Priorities`.

### Sombra
Cada prioridade escreve a perda antes e depois, e a da segunda candidata, que não foi dita. A diferença entre as duas é o que o conselho valeu; sem a segunda, uma descida pode ser só sorte.
Conta também o conselho que se ouve numa volta para a seguinte (a primeira curva, antes da meta, ou à saída). Antes perdia-se: em 1000 corridas simuladas com dois vícios, os conselhos medidos passaram de 329 para 379.

Cada volta escreve também uma linha (`prioridade.passagens`), só com contagens: quantas curvas havia e quantas contaram; quantas tiveram um carro à frente, atrás ou ao lado, foram devagar por obrigação
ou com ordem de levantar; se a volta foi anulada ou posta de parte (a primeira, boxes, Safety Car, um toque, a pista a mudar); e se faltou saber como estava o carro ou onde andavam os outros. É com ela
que se decide se um carro só atrás deve continuar a sujar a passagem.

---

## 6. P2, pedidos por voz

### O que o piloto ouve

A um pedido percebido responde-se **sempre com voz**. Quando falta a frase certa, diz-se "Tens os detalhes no painel." (`summary.see_panel`, já gravada nas 4 línguas) e a resposta
está escrita na janela e no ecrã ao vivo. Nunca se diz um número que não se mediu.

| O piloto diz (exemplos) | Frase (ids) | Se não há dado, ou falta a frase |
|---|---|---|
| **Já nesta volta:** "box", "vou às boxes agora" | "Entendido. A paragem pede-se no jogo." **por gravar** | Até haver áudio: "Tens os detalhes no painel." e lá "A paragem pede-se no jogo." |
| **Quer parar:** "vou parar", "quero parar", "quero ir às boxes" | A mesma | Igual. A janela mostra a volta da janela de paragem e "Diz box se for já nesta volta" |
| (lembrete do engenheiro) | "Box nesta volta." `pit.box_this_lap` | Regras em baixo |
| "afinal não", "fico em pista" | "Fica fora." `pit.stay_out` | |
| "quanto combustível tenho?" | "Tens combustível para mais doze voltas." `fuel.laps.12` | Painel: "Ainda sem duas voltas medidas" |
| "a quanto está o da frente?" / "o de trás?" | "Estás a um segundo e duas décimas do carro da frente." `gap.start` + `gap.ahead.12` (ou `gap.behind.12`, `gap.ahead.many`) | Painel |
| "última volta" | "A tua última volta foi de…" `voice.last_lap` + `time.*` | "Ainda não tens nenhuma volta válida." `voice.no_valid_lap` |
| "melhor volta" | `summary.best_lap.N` + `time.*` | `voice.no_valid_lap` (hoje fica calado) |
| "quando paramos?" | "Paramos na volta doze." `pit.on_lap` + `lap.end.12`; com a janela aberta, `plan.pit_window_open` | Painel, também depois da primeira paragem |
| "como estão os pneus?" | "Os pneus estão bem." **por gravar**; se estiverem mal, `tyres.worn` ou `mode.save_tyres` | Painel com os 4 desgastes |
| "como está a bateria?" | `energy.battery_low`, `energy.battery_full` ou "Bateria a meio." **por gravar** | Painel com a percentagem |
| Um pedido que não se percebe | `prefs.not_understood` (como hoje) | |

- Enquanto uma frase "por gravar" não existir, essa pergunta funciona mas **não se anuncia** na lista de coisas que se podem dizer.
- "Paramos na volta doze." é a volta ideal que o jogo publica (`m_pitStopWindowIdealLap`): só antes da primeira paragem e enquanto essa volta não passou.
- Bateria baixa é 15 % ou menos, com a mesma conta que o ecrã ao vivo já mostra; cheia é 90 % ou mais do máximo visto na sessão [nosso].

### O pedido de paragem

1. "Box" vale para esta volta. "Vou parar" guarda a intenção e espera pela janela de paragem; se a janela não se sabe ou já abriu, vale para a volta seguinte.
2. **Enquanto a intenção vale, calam-se** os conselhos de ritmo e de pneus na volta da paragem.
3. **Lembrete "Box nesta volta.":** só na volta certa, entre 60 % e 85 % da volta [nosso], pelo menos 20 s depois do pedido, uma vez por volta e no máximo em 2 voltas. Se o pedido chegar
   depois dos 85 %, passa para a volta seguinte. Nunca com o carro já nas boxes.
4. Se nessa volta já se disse "Última volta da janela: para nesta volta.", não há lembrete, e ao contrário também não.
5. **A intenção apaga-se** ao entrar nas boxes, com "afinal não", em sessão nova, com bandeira vermelha, ao cortar a meta no fim e num flashback para antes do pedido.

**O que se vê antes de parar (só factos do jogo, sem conselho):** os compostos já usados e "Falta usar outro composto" quando a regra dos dois compostos se aplica, o pneu mais gasto, o dano na
asa, e a asa de agora ao lado da asa escolhida para a paragem. "Mais asa" ou "menos asa" só depois de a subviragem do P5 estar confirmada.

### Defeito a corrigir: uma queixa nunca cala um tema (PR à parte, já)

Hoje, "Os pneus não têm aderência" desliga os avisos de pneus e fica guardado no ficheiro. A regra nova: só se cala um tema com **negação e verbo de falar**
("não me fales de", "não me digas nada de", "não quero saber de", "para de falar de", "deixa de falar de", "chega de avisos de"). Mais nada cala.

Se a frase tem um tema e uma negação sem verbo de falar, é uma **queixa**. Se houver um conselho aberto desse tema (e da curva dita, se disser o número), larga-se e responde-se
"Entendido."; senão, "Não percebi, podes repetir?". Nunca se promete o que não se fez.

Os temas já calados por engano não se ligam sozinhos: mostram-se na janela ("Temas calados: Pneus, Travagem", com um botão "Voltar a ligar" em cada um).

### Palavras curtas
Em palavras com menos de 10 letras não se aceita nenhum erro de letra, como hoje. O que o reconhecimento costuma ouvir em vez de "box" entra numa **lista fechada por língua**, tirada de
gravações de teste e nunca inventada à secretária.

### Contratos

`engineer/src/voice_request.rs`
```rust
pub enum Question { Fuel, GapAhead, GapBehind, LastLap, BestLap, PitWindow, Tyres, Battery }
pub enum VoiceRequest { Repeat, BoxNow, WantsStop, StayOut, Ask(Question), Complaint { topic: Topic, corner: Option<u8> }, Command(&'static str), Free(String), Unknown }
```
As tabelas das 4 línguas ganham as falas novas. "quero parar", "vou parar", "quiero parar" e "I want to box" têm de ser vistos **antes** da lista de palavras que bloqueiam
(`BLOCK_PT` tem "para", "pare" e "parar"; `BLOCK_ES` tem "parar").

`engineer/src/answers.rs` (novo, puro)
```rust
#[derive(Default)] pub struct Facts { pub lap: u8, pub fuel_laps: Option<f32>, pub ahead_ms: Option<u32>, pub behind_ms: Option<u32>, pub last: Option<u32>,
    pub best: Option<(u8, u32)>, pub pit_window: Option<(u8, u8)>, pub pit_stops: u8, pub wear: Option<[f32; 4]>, pub battery_pct: Option<f32>, pub battery_of_max: Option<f32> }
pub struct Answer { pub say: String, pub screen: String }             // `say` tem sempre áudio: o pior caso é "Tens os detalhes no painel."
pub fn answer(q: Question, f: &Facts, recorded: &Recorded, lingua: Lingua) -> Answer;
/// Perguntas que se podem anunciar nesta língua, com o que está gravado.
pub fn announced(recorded: &Recorded) -> Vec<Question>;
```
Uma distância a 0 quer dizer "não se sabe" (é o que chega nos outros jogos), nunca "colado".

`pipeline/src/pedidos.rs` (novo): recebe o corpo de `on_driver_said` e guarda a intenção (`Parar { ja: bool, desde_volta: u8, desde_ms: u64, lembretes: u8 }`). Em `lib.rs` fica só a chamada.
As respostas usam `Message::reply()`.
`stt/src/recognizer.rs::vocabulary`: "box, boxes, parar, combustível, pneus, bateria, última volta, carro da frente, carro de trás" e o equivalente nas outras 3 línguas.
App: `Status.calados: Vec<Tema>`, comando `ligar_tema(id)`, `Status.paragem` com os factos de cima.

### Ficheiros
`engineer/{voice_request,answers}.rs`, `pipeline/src/pedidos.rs`, `pipeline/src/lib.rs` (só `on_driver_said`), `stt/src/recognizer.rs`, `app/src/{main,agent}.rs`,
`app/ui/{index.html,app.js,textos.js}`, `docs/localizacao/textos-app.md`. A correção da queixa: `engineer/src/prefs.rs`.

### Testes
- As três queixas provadas não calam nada, nas formas de pt-PT e pt-BR. As frases que hoje calam de propósito (testes atuais de `prefs.rs`) continuam a calar.
- 15 falas por língua para cada pedido novo. 10 falas que **não** são "box": "não quero parar", "não dá para parar aqui", "para de falar".
- **Nenhuma resposta a um pedido de paragem é só "Entendido."**, nem contém `pit.box`, `pit.box_this_lap` ou `pit.on_lap`.
- `say` tem áudio em todas as perguntas, nas 4 línguas, com dado e sem dado, com e sem as frases novas.
- "Box" aos 90 % da volta: lembrete só na volta seguinte. Na última volta da janela: uma das duas frases, nunca as duas.
- Duas corridas seguidas: a intenção da primeira não passa para a segunda. O mesmo com bandeira vermelha e flashback.
- Depois de parar, "quando paramos?" nunca responde com a volta ideal da primeira paragem.

### O que confirma no jogo
O tempo do microfone e o acerto com o jogo a correr; e se `next_front_wing` muda quando ele mexe na asa no menu das boxes.

---

## 7. P3, bateria

### Antes de construir: a análise das voltas guardadas
Desde a 0.2.3 a app grava em cada volta, de 5 em 5 metros, a energia (canal 3), o modo (4), a potência elétrica (6), a asa ativa (8) e o Overtake ativo (9), além da velocidade e dos pedais.
**Não é preciso esperar por corridas novas:** corre-se a regra "ficou sem bateria numa reta" sobre essas voltas, fora do repositório e só em leitura, e veem-se 20 a 30 casos à mão.

- Se 8 em cada 10 casos estiverem certos e nenhum disser uma coisa falsa, a frase fala já na 0.2.4.
- Se não, fica em sombra, e o resumo do fim diz só o facto.
- A mesma análise responde a: quanto recupera ele por volta, em que retas acaba a bateria, e que valores de repartição e de diferencial aparecem (mínimo, máximo e passo).

O que não está gravado, e por isso não se pode confirmar assim: o limite de recuperação da volta, quando o Overtake fica disponível, e as distâncias que o jogo publica.

### O que o piloto ouve já

| Situação | Frase (ids) | Quando | Quando se cala |
|---|---|---|---|
| O Overtake ficou disponível e há bateria para o usar | "Overtake disponível." `energy.overtake_available`. Com o sítio certo: + `energy.overtake_use_exit` + `corner.end.8` | Na primeira reta, uma vez por abertura e no máximo de 2 em 2 voltas | Já ativo; carro ao lado; Safety Car; qualificação; menos de 15 % de bateria; Overtake desligado pela direção de prova (`OVDI`); ele usou-o sozinho nas 2 últimas aberturas |
| Modo forte esquecido | "Volta ao modo de energia médio." `energy.medium` | Regra em baixo | Overtake ativo; carro a menos de 1 s; 2 últimas voltas; ajuda de ERS ligada. Repete só ao fim de 3 voltas |
| Ficou sem bateria numa reta (**se a análise o confirmar**) | "Guarda energia na reta para a saída da curva oito." `energy.save_for` + `corner.end.8` | Na meta ou na reta antes, uma vez por volta e 2 vezes por corrida em cada reta | Carro a menos de 1,5 s; ajuda de ERS ligada; não perdeu tempo com isso |

- **O sítio do Overtake** só se diz se a energia de agora, mais o que ele costuma recuperar até lá, chegar para o gasto normal dele nessa reta. Senão sai só "Overtake disponível.".
  A saída sugerida é a da curva que abre a reta onde ele mais ganhou nas próprias voltas; sem 2 voltas parecidas, a que abre a reta mais comprida; sem número certo, só a primeira parte.
- **"Overtake indisponível." não se diz.** Gasta uma frase por volta e o piloto não faz nada com ela.
- **Modo esquecido:** modo 2 ou 3 ligado em 2 travagens seguidas, com uma **reta inteira de 300 m ou mais entre as duas** e energia a descer. Duas travagens a 150 m uma da outra
  não contam. Diz-se quando a velocidade já subiu menos de 5 km/h no último segundo, ou quando a potência elétrica está a zero: nunca no meio de uma reta em que o boost ainda ajuda.
  A potência ainda desce até 3,5 s depois de largar o botão [EA].

### O que fica em sombra, por ordem de interesse

| Regra | Frase que diria | Sinal | O que a confirma |
|---|---|---|---|
| Asa ativa por usar | sem frase; facto no resumo | Metros a fundo com o modo de reta disponível e fechado, por reta | Uma corrida. Não se culpa quem usa a ajuda automática |
| Levantar para recarregar | `energy.harvest_before` + `corner.end.N` | Menos de 15 % em 3 metas seguidas, recuperado abaixo do limite da volta, e carro que já não ganha velocidade no fim da reta | Quanto se recupera em 50 m e quanto tempo custa (gravação de 3 voltas mais 3) |
| Fim da corrida com bateria a mais | `energy.max_from` + `corner.end.N` | 2 últimas voltas, energia acima do gasto normal dele | O piloto dizer que percebe "modo de energia máximo" como o boost |
| O de trás tem Overtake e está a menos de 1 s | "Defende o interior." `mode.defend` | À entrada de uma reta de 600 m ou mais | Que `overtake_available` dos outros carros é de confiança |
| Bateria baixa | `energy.battery_low` | 15 % ou menos na meta | Que andar perto do vazio custa mesmo tempo |
| Bateria cheia | `energy.battery_full` | No máximo visto e sem subir em 2 travagens fortes | O que faz o contador do recuperado com a bateria cheia |
| Boost que não rende | `energy.save_for` + `corner.end.N` | Gastou mais e não foi mais rápido, 2 vezes, contra voltas parecidas | 2 corridas com a ficha por reta |
| Distância até ao Overtake (`overtake_distance_m`) | sem frase | Valor do jogo | Ver o que o número quer dizer |

No resumo do fim entram os factos medidos, sem conselho: "Passaste N de M metas com menos de 15 % da bateria." e "Ficaste sem bateria no fim da reta para a curva N em X voltas."

### Regras comuns
- Uma frase de bateria por volta, por esta ordem: Overtake, ficou sem bateria, modo esquecido.
- Com a ajuda de ERS ligada (`m_ERSAssist`, que hoje se lê e deita fora) só fica a frase do Overtake.
- Só F1 25 e carros de 2026. Cala na volta 1, em Safety Car, nas boxes, a ver outro carro (`is_spectating`) e depois de um flashback até fechar uma volta limpa.
- **Uma só percentagem:** a que se mostra e a que decide "baixa" saem da mesma função que o ecrã ao vivo já usa (`BATERIA_J`, 4 MJ [código]). O máximo visto na sessão serve só para "cheia".
- Nunca se diz "hotlap" em corrida.

### Contratos

`engineer/src/energy.rs` (novo, puro)
```rust
pub struct EnergyNow { pub lap: u8, pub laps_left: Option<u8>, pub d: f32, pub speed_kmh: f32, pub throttle: f32, pub brake: f32, pub store_j: f32, pub mode: u8,
    pub deployed_j: f32, pub harvested_j: f32, pub harvest_limit_j: f32, pub mguk_w: f32, pub overtake: Option<Overtake>, pub car_near: Option<bool>, pub ers_assist: bool, pub racing: bool }
pub struct Overtake { pub available: bool, pub active: bool, pub disabled: bool }     // só com regulations_2026; disabled vem de OVDI/OVEN
/// Uma reta: da saída a fundo de uma curva até à travagem da seguinte (300 m ou mais [nosso]).
pub struct StraightSheet { pub lap: u8, pub from: u8, pub to: u8, pub exit_kmh: f32, pub max_kmh: f32, pub time_ms: u32, pub store_in_j: f32, pub store_out_j: f32,
    pub spent_j: f32, pub harvested_j: f32, pub mode: u8, pub no_power_from_m: Option<f32>, pub wing_closed_m: f32, pub traffic: bool }
pub enum EnergyCall { OvertakeAvailable { exit: Option<u8> }, SaveFor { exit: u8 }, ForgotMode }
impl EnergyCall { pub fn text(self) -> String; }
pub const RAN_OUT: Voice = Voice::Shadow;                            // passa a Speaks no mesmo passo, se a análise o confirmar
impl EnergyCoach {
    pub fn on_now(&mut self, n: &EnergyNow, corners: &[Corner]) -> Option<EnergyCall>;
    pub fn on_lap(&mut self, lap: u8, clean: bool) -> Vec<ShadowLine>;
    pub fn heard(&mut self, key: &str, lap: u8);  pub fn unheard(&mut self, key: &str);
    pub fn on_flashback(&mut self, lap: u8, d: f32);  pub fn new_session(&mut self);
    pub fn battery_of_max(&self) -> Option<f32>;                     // para o P2
    pub fn facts(&self) -> EnergyFacts;                              // para o resumo
}
```
- "Ficou sem bateria": potência elétrica a zero, acelerador a fundo, 150 m ou mais antes da travagem, em 2 de 3 voltas, e 80 ms ou mais perdidos contra uma volta parecida dele em que chegou.
- "Voltas parecidas": mesmo composto, saída da curva com 3 km/h de diferença no máximo, sem carro a menos de 1,5 s.
- "Overtake disponível" exige o sinal em 2 pacotes seguidos e sai da fila se deixar de ser verdade. Chaves `energia.overtake`, `energia.reta`, `energia.modo`.
- A ficha por reta usa as mesmas unidades e regras de validade que os canais guardados em `extras`: **um teste corre as duas sobre a mesma volta e compara.**
- `telemetry-f1/src/packets/session.rs`: `pub ers_assist: bool` no lugar de `_ers_assist`.

### Ficheiros
`engineer/src/energy.rs` e testes, `pipeline/src/conselheiros/energia.rs`, `pipeline/src/painel.rs` (a função da percentagem passa a ser partilhada), `telemetry-f1/src/packets/session.rs`,
`engineer/src/summary.rs` (duas linhas do resumo).

### Testes
- Overtake 0, 1, 1: uma frase. 0, 1, 0: nenhuma. Aberto 5 voltas seguidas: 3 frases no máximo. Com `OVDI`: nenhuma.
- Bateria a 5 %: nenhuma frase de Overtake. A 30 % com a melhor reta longe: "Overtake disponível." sem sítio.
- Modo 3 num toque de 2 s: silêncio. Em 2 travagens com 150 m entre elas: silêncio. Em 2 travagens com uma reta de 500 m: uma frase, e não no meio da reta em que ainda acelera.
- Carro de 2025 e F2: nada de Overtake. Pacote 16 em falta: nada, sem erro. A ver outro carro: nada.
- A percentagem do resumo, da resposta por voz e do ecrã ao vivo é a mesma.
- Bateria sempre quase vazia na meta: zero frases de "bateria baixa", uma linha de sombra por volta, e o facto no resumo.

---

## 8. P4, pneus e combustível

### O que o piloto ouve

| Situação | Frase (ids) | Quando | Quando se cala |
|---|---|---|---|
| Ao ritmo de agora, os pneus acabam o stint com 60 % ou mais | "Poupa os pneus, saídas suaves." `mode.save_tyres` | Na meta, uma vez por jogo de pneus | Menos de 3 voltas até parar ou acabar; Safety Car |
| A meio do stint, entre 45 % e 60 % previstos no fim | A mesma frase (a leitura a meio que já existe) | Uma vez por jogo | Menos de 3 voltas limpas; já se disse |
| A meio do stint, abaixo de 45 % | "Os pneus estão bem." **por gravar** | Uma vez por jogo | Enquanto não houver áudio: só na janela |
| Os de trás gastam bem mais | "Cuidado com a traseira na saída das curvas lentas." `tyres.rear_exit` | A meio do stint, uma vez por jogo | Diferença pequena, menos de 3 voltas limpas |
| A 2 voltas do limite | "Pneus gastos, estamos a perder aderência." `tyres.worn` | Como hoje | Como hoje |
| Pneus novos depois da paragem, em corrida | "Volta de saída, aquece os pneus." `session.out_lap` | Na primeira reta depois das boxes, em **cada** paragem | Pneus já quentes, chuva, carro ao lado |
| O combustível não chega | "Poupa combustível, levanta o pé antes das travagens." `mode.save_fuel` | Assim que se sabe, e de 3 em 3 voltas enquanto não chegar | Como hoje |
| Reforço, nas voltas pelo meio | "Levanta o pé antes da curva oito." `energy.harvest_before` + `corner.end.8` | Antes da curva, uma por volta, a rodar por 2 ou 3 curvas | Já chega; carro ao lado, à frente ou atrás a menos de 1 s |
| Passou a chegar | "Tens combustível para mais doze voltas." `fuel.laps.12` | Uma vez, quando a conta fecha | |
| A meio da corrida | `fuel.laps.N`, com o **número verdadeiro** | Uma vez | Como hoje |
| Sobrou combustível | Sem voz. No resumo e no site: "Sobraram 2,4 voltas de combustível. Numa corrida igual podes levar menos 1." | No fim | Regras em baixo |

### Regras e números

| Regra | Número | Donde vem |
|---|---|---|
| Poupar pneus: desgaste previsto no fim do stint | 60 % | [código] `WORN_PCT`, por confirmar no jogo |
| Leitura a meio | a partir de 45 % previstos | [código] `READING_PCT`, fica como está |
| Traseira: mais 20 % do que a frente **e** 1,5 pontos (hoje 3 pontos) | 1,2 e 1,5 | [código] e [nosso] |
| Ritmo de desgaste | média de 3 voltas limpas deste jogo | [código] |
| Falta combustível | menos do que as voltas que faltam mais 0,3 | [código] |
| Repetir a frase geral | de 3 em 3 voltas | [código] `FUEL_REPEAT_LAPS` |
| Onde levantar | as 3 travagens com mais velocidade à chegada e 450 m ou mais de reta | [calc] |
| Levantar 50 m a 320 km/h | poupa 12 a 17 g e custa cerca de 0,03 s | [calc], conta genérica: **por medir no jogo** |
| Combustível a mais no resumo | desconta-se 1 volta de segurança | [nosso] |

**Com pouco desgaste, o silêncio está certo.** O que muda: a leitura volta a valer depois de cada paragem, a traseira avisa mais cedo, e a janela mostra sempre
"Pneus: gastos a 30 %, a este ritmo acabam o stint com 50 %". A diferença entre o lado esquerdo e o direito vai só para a janela e o debrief: costuma vir das curvas da pista.
"Pneus frios, primeira volta com cuidado." (`tyres.cold`) fica para treino e qualificação; em corrida, depois da paragem, sai a volta de saída.

**Depois da paragem, com a janela já passada, não se sabe se há outra.** O jogo não o publica de forma certa. Conta-se até ao fim da corrida na janela e na sombra; a voz só depois de confirmado.

**Quanto demora a recuperar combustível.** Exemplo inventado: a gastar 1,3 kg por volta, 0,3 voltas são cerca de 400 g. Uma levantada de 50 m por volta dava 23 a 33 voltas; três dão 8 a 11.
Por isso a frase que conta é a geral (todas as travagens) e a curva concreta é só um reforço. Se nem com as três se chega ao fim, não se finge: a janela diz quanto falta.

**Combustível a mais, uma só função** para a frase, a resposta por voz e o resumo, sem cortar o número às voltas que faltam. O resumo não o diz com chuva, Safety Car, bandeira vermelha
ou uma corrida feita mais de metade atrás de outro carro. Usa o último pacote antes de a volta mudar ou da classificação final.

### Contratos

`engineer/src/stint.rs`: `REAR_MORE_PCT` passa a 1,5; `Stint::heard(StintCall)` e `Stint::unheard(StintCall)`; `Stint::view() -> StintView { worst_now, worst_at_end, left_right_diff }`.
`engineer/src/car_health.rs`: fica o dono do aviso de falta de combustível; ganha `fuel_closed() -> bool` (a conta fechou agora) e escreve `Orders.fuel`.
`engineer/src/fuel_lift.rs` (novo, puro)
```rust
pub struct LiftPlan { corners: Vec<u8>, next: usize }
impl LiftPlan {
    pub fn new(reference: &Lap, corners: &[Corner]) -> Self;         // até 3, da travagem mais rápida para a menos
    pub fn corners(&self) -> &[u8];                                  // vai para Orders.lift
    pub fn on_lap(&mut self, short_laps: f32, general_said: bool, laps_left: Option<u8>) -> Option<u8>;
}
/// Voltas a mais no depósito, com o consumo medido nesta corrida. É a única conta de combustível que se mostra ou se diz.
pub fn fuel_laps(tank_kg: f32, per_lap: &[f32]) -> Option<f32>;
pub struct FuelRace { pub rain: bool, pub safety_car: bool, pub red_flag: bool, pub laps_behind: u8, pub laps: u8 }
pub fn fuel_too_much(left_laps: f32, r: &FuelRace) -> Option<(f32, u8)>;   // (sobraram, podes levar menos)
```
`engineer/src/tyres.rs`: `OUT_LAP` em cada saída das boxes em corrida; `COLD` só fora dela.
`engineer/src/summary.rs`: a linha do combustível a mais nas 4 línguas. `pipeline`: `ResumoCorrida { fuel_left_laps }` junto da última volta, para o site.
Chaves: as de hoje, mais `pneus.saida`, `combustivel.levantar` e `combustivel.chega`.

### Ficheiros
`engineer/{stint,tyres,car_health,fuel_lift,summary}.rs`, `pipeline/src/{especialistas.rs,conselheiros/pneus.rs}`. No site, uma coluna opcional e uma linha no debrief, num passo da web à parte.

### Testes
- 2 % por volta num stint de 12 voltas: zero avisos de pneus e a janela com a previsão certa. 6 % por volta em 12 voltas: um "Poupa os pneus".
- `the_reading_at_half_stint_depends_on_the_tyres` e `worn_tyres_are_not_said_on_the_lap_of_the_stop` atualizam-se de propósito, com a razão escrita no teste.
- Traseira 1,25 vezes a frente com 2 pontos: uma frase; com 1 ponto: nenhuma. Depois da paragem, volta a poder sair.
- Corrida de uma paragem: à saída das boxes sai a volta de saída, não "Pneus frios, primeira volta".
- Falta de 0,5 voltas: a frase geral de 3 em 3 voltas, uma curva nas outras; quando chega, uma frase com o número e depois silêncio.
- 12 voltas de combustível a 10 do fim: diz doze, não dez. `total_laps` a 0: a conta e a resposta continuam a sair.
- Sobram 2,4 voltas numa corrida inteira: aparece no resumo nas 4 línguas e nunca em pista. Com chuva, Safety Car, bandeira vermelha ou jogo fechado a meio: não aparece.

### Sombra e confirmação
Quantos gramas se pouparam mesmo em cada volta com o pé levantado (diferença do depósito), quanto tempo custou, e se a asa ativa se fecha ao levantar: diz-se por aí que fecha abaixo de 90 %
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

O teste conta as frases **ouvidas** por especialista (`team_summary`) e por volta:

| Cena (22 voltas) | Performance | Energia | Pneus | Estratega | Total sem segurança |
|---|---|---|---|---|---|
| **Cheia:** 2 vícios, Overtake em 4 voltas, modo esquecido 1 vez, falta combustível, traseira a gastar mais | 2 a 10 | 3 a 12 | 1 a 5 | 1 a 6 | 10 a 32 |
| **Limpa:** sem vícios, tudo em ordem | 0 a 3 | 0 a 3 | 0 a 3 | 1 a 6 | 2 a 14 |
| **Trânsito:** sempre com carro a 0,7 s | 0 | 0 a 6 (Overtake e a frase geral de combustível) | 0 a 3 | 0 a 6 | até 14 |
| **Bateria vazia e combustível a mais** | 0 a 3 | 0 a 3, nenhuma de Overtake | 0 a 2 | 1 a 6 | até 13, e o resumo com os 2 factos |
| **Safety Car a meio** | 0 durante | 0 durante | 0 durante | `plan.sc_pit` | |

O combustível é hoje da voz da Energia e continua a ser. Os intervalos são a primeira proposta: afinam-se na primeira execução e depois ficam fixos.

Em todas as cenas, em todas as línguas:
1. Nunca mais de 3 frases não obrigatórias numa volta (1 em "só o essencial", 5 em "mais detalhe").
2. Nenhuma frase `Normal`, `Low` ou resposta está a tocar quando começa uma travagem. Exceção escrita no teste: a resposta que esperou 20 s.
3. Nenhum aviso de segurança é adiado: os mesmos avisos críticos, no mesmo instante, com e sem conselheiros. O mesmo para penalização e chuva.
4. Nenhuma regra em sombra foi dita.
5. Toda a frase dita tem todos os pedaços gravados.
6. Cada frase repetida respeita o seu intervalo.
7. Nunca duas instruções opostas na mesma curva em 2 voltas seguidas.

**Uma cena curta por jogo:** iRacing, ACC, LMU, F2 e carro de 2025. No iRacing, no ACC e no LMU, zero frases do P3 ao P5; no F2 e no carro de 2025, nada de Overtake. Nenhuma pergunta sem resposta, e distância 0 tratada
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
| Curva N: mais X décima(s). Travaste tarde. / Travaste cedo. / Passaste devagar. / Aceleraste tarde. | `corner.N` + `delta.plus.X` + `pass.late` / `pass.early` / `pass.slow` / `pass.throttle` (**os quatro por gravar**). N de 1 a 30, X de 1 a 9 | nada |
| A seguir, curva N, acelera com suavidade à saída. / menos volante na entrada. / acelera um pouco mais tarde. | `corner.next.N` + `rain.smooth_throttle` / `limits.tip_less_steer` / `limits.tip_throttle_later` | conduzir |

"Poupa combustível, levanta o pé antes das travagens." já existe e leva a marca **nada**: é um pedido geral, para cumprir quando puder.

**Antes de ligar:** alguém ouve as junções nas 4 línguas. Nunca foram ouvidas juntas, e as da última linha foram gravadas como frases inteiras, não como fim de outras.

### Faltam gravar (pedir à Conta B em `EM-CURSO.md`; nada disto se grava sem o sim do Diogo)

| Ordem | Frase | Para quê |
|---|---|---|
| 1 | "Entendido. A paragem pede-se no jogo." | P2: sem ela, a resposta a "box" é só o painel |
| 2 | "leva mais velocidade." (fim de frase, junta-se a "A seguir, curva N,") | P1: de 58 % para 87 % das corridas com um conselho [sim] |
| 3 | "Os pneus estão bem." | P2 e P4 |
| 4 | "Bateria a meio." | P2 |
| 5 | "Asa da frente mais um." e "Asa da frente menos um." | Conselho da asa, mais tarde |
| 6 | Os quatro fins de "Curva N: mais X décimas.", na tabela em baixo | P1: o que uma curva acabou de custar. Só funciona com os quatro |

**As da ordem 1 a 5 já estão gravadas nas 4 línguas** (estão nos manifestos). **Só faltam as da ordem 6:** 4 frases curtas em 4 línguas, 16 gravações.

| Id (`tipo: fim`) | pt-PT | pt-BR | en-GB | es-ES |
|---|---|---|---|---|
| `pass.late` | Travaste tarde. | Você freou tarde. | You braked late. | Frenaste tarde. |
| `pass.early` | Travaste cedo. | Você freou cedo. | You braked early. | Frenaste pronto. |
| `pass.slow` | Passaste devagar. | Você passou devagar. | You were slow mid-corner. | Pasaste despacio. |
| `pass.throttle` | Aceleraste tarde. | Você acelerou tarde. | You were late on the throttle. | Aceleraste tarde. |

Estes quatro já estão no catálogo (`agent/voice/catalog/`), sem áudio; as traduções estão por rever. Enquanto faltarem, a prontidão das línguas diz "faltam 4" em cada uma, e nenhuma pode subir de estado no Super
Admin. Depois de gravar: `scripts/voz/frases_web.py`, `scripts/prontidao-linguas.py`, e alguém ouve as junções nas 4 línguas. No código não muda nada: a frase passa a ouvir-se sozinha.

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
| `engineer/voice_request.rs`, `answers.rs` | vazio | | x | | | | |
| `engineer/energy.rs` | vazio | | | x | | | |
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

**O piloto tem de saber o que ainda não fala.** Nas novidades da versão e na janela: "O engenheiro já mede a bateria e a aderência em cada curva, mas ainda só fala do que confirmámos no jogo."

---

## 15. Riscos

- **Pode parecer calado.** Com as frases de hoje, 4 em cada 10 corridas simuladas ficam sem nenhuma prioridade, e quando há sai em média perto da volta 8. Até lá falam o Overtake, as distâncias e as
  respostas. O que mais melhora isto é a frase "leva mais velocidade." e, depois, as melhores passagens de outras sessões.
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
- 3 voltas a fundo e 3 a levantar 50 metros em todas as travagens fortes: mede quanto combustível e bateria se poupam, quanto tempo custa e se a asa ativa se fecha.
