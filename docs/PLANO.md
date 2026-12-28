# DrivingAI — Plano do projeto

> **Nome do produto: LapsMate** (decidido a 19/12/2026; logótipo e decisão em `docs/nome/proposta-de-nomes.md` e `docs/marca/`). O repositório e o código continuam a chamar-se DrivingAI (nome interno, que se decidiu manter). Estado: planeamento (dezembro de 2026).
> Maquetes: canvas "LapsMate — maquetes da app e da web" (link no README). Marca: `docs/marca/BRAND-BOOK.md`.

## 1. Objetivo

Um **engenheiro de corrida com IA** para sim racing (EA SPORTS F1® 25/26, iRacing, Assetto Corsa Competizione e outros) que ajuda o piloto a melhorar em cada pista, com cada carro e em cada condição (seco, chuva, temperatura):

- **Em tempo real, por voz:** pontos de travagem, velocidade mínima, saídas de curva, pneus.
- **Depois da sessão, na web:** análise volta a volta, onde se perde tempo, evolução.
- **Setup:** sugestões de asa, travões, diferencial, pressões… que respeitam as regras reais (parc fermé) da categoria e do jogo.

O código é **open source**; a versão alojada (cloud + IA) é **paga por subscrição**.

## 2. Decisões tomadas

| Tema | Decisão |
|---|---|
| Plataforma do PC | **Windows 11** primeiro (e versões futuras). Sem Windows 10. |
| macOS | Só pela web (os jogos alvo não correm nativamente em macOS). |
| Linux | Mais tarde. Anti-cheat da EA e memória partilhada via Proton complicam. |
| Arquitetura | **Híbrida**: agente leve no PC + painel web na cloud. |
| Agente | **Rust** (captura, regras, voz). UI pequena com **Tauri 2** + ícone na bandeja. |
| Tempo real | Regras locais, sem LLM. Voz local (Piper/Kokoro) ou frases em cache. |
| IA | **Duas camadas (decidido):** ao vivo = regras locais instantâneas + modelo muito rápido só para perguntas por voz (curto e assertivo); cloud = modelo mais inteligente para debrief, setup e estratégia (calmo, explica, assertivo). Fornecedores a testar por latência/custo/qualidade; configuráveis no Super Admin. |
| Falar com o engenheiro | Push-to-talk num botão do volante, escolhido na app da mesma maneira em todos os jogos (lê-se o volante diretamente). No F1 a **"UDP Action"** (evento `BUTN`) fica como alternativa, para quem a app não consiga ler o volante. Nunca o botão de rádio do próprio jogo. |
| Web | **Next.js** na **Vercel**; **Supabase** (Auth, Postgres, Storage). |
| Dados | Telemetria bruta comprimida por volta no Storage; só resumos no Postgres. |
| Pagamentos | Subscrição mensal/anual. Stripe ou Merchant of Record (ver §8). |

## 3. Arquitetura

```
┌───────────── PC do piloto (Windows 11) ─────────────┐        ┌──────────── Cloud ────────────┐
│ Jogo ──UDP/memória partilhada──► Agente Rust        │        │ Vercel: Next.js (site+painel) │
│                                  ├ parser por jogo  │ HTTPS  │   + funções: IA de setup      │
│ Volante ──botão PTT────────────► ├ motor de regras ─┼──────► │ Supabase: Auth, Postgres,     │
│                                  ├ TTS/STT local    │ voltas │   Storage (voltas .zst)       │
│ Auscultadores ◄──voz──────────── └ UI Tauri/bandeja │ resumo │ Fornecedor LLM (barato)       │
└─────────────────────────────────────────────────────┘        └───────────────────────────────┘
```

**Orçamento do agente (bloqueia releases):** CPU médio < 1%, RAM < 100 MB, GPU 0%, sem overlay por defeito.

- **O processo que percebe os pedidos por voz mede-se à parte (aceite pelo Diogo a 28/12/2026).** Gasta cerca de 110 MB de memória própria; antes eram cerca de 410 MB. Passa por pouco os 100 MB, que são o limite do agente. A isto juntam-se os 415 MB do ficheiro do modelo, que fica mapeado e que o sistema pode recuperar se precisar. Só corre durante a corrida e só para quem fala com o engenheiro. A janela mostra-o numa linha à parte.
  - Desceu porque o modelo passou a ser um ficheiro nosso: 48 tabelas em Q8_0 em vez de F16 (`agent/crates/stt/src/model.rs`). O que se percebe e o tempo por frase ficaram iguais.
  - **Falta confirmar no Windows:** os números são de Linux. Ao perceber uma fala muito longa (20 s) sobe por momentos até perto de 190 MB.

## 4. O engenheiro

### 4.1 Tempo real (local)
- Compara a volta atual com a melhor do piloto e com uma referência, **por distância**.
- Métricas por curva: ponto de travagem, velocidade mínima, ponto de aceleração, delta.
- **Travagem dita em metros, pelas placas da pista** (200/150/100/50 m): "Curva 1: estás a travar na placa dos 150. Trava nos 100." Cada pista guarda a posição das placas.
  - **À espera das posições reais das placas (26/12/2026):** enquanto uma pista não as tiver medidas e confirmadas (hoje nenhuma tem), o engenheiro não fala de placas nem de distância até à curva. Diz só a diferença para a melhor volta do piloto ("Curva 1: trava 15 metros mais tarde."), e mais tarde no máximo 15 metros de cada vez, nunca com o carro a travar pior do que nessa volta (dano, travões, chuva, pista ainda a secar; com outro composto ou pneus mais gastos, só se travar 30 metros ou mais antes) nem com outro logo à frente ou ao lado. Na volta de saída das boxes e nas curvas com bandeira amarela não há conselhos de curva.
- **Mudança por curva:** em que mudança fazer cada curva ("Curva 1 em 3.ª"), a partir da melhor volta do piloto, dos colegas e dos pilotos do mesmo nível.
- **Energia e bateria (híbridos, regras de 2026):** o especialista de energia acompanha a carga da bateria, onde se recupera e onde se gasta energia por microsetor, e o modo de utilização. Dicas como "guarda energia na reta da meta para usar à saída da curva 6" ou "levanta o pé antes da curva 1 para recarregar". Usa os modos de asa ativa/Overtake da pista quando o jogo os tiver. **Ao vivo, como um engenheiro real:** "a partir da curva 5 liga o modo de energia máximo", "volta ao modo médio na reta da meta", "**Overtake disponível** — usa-o na saída da 9" (eventos de Overtake da telemetria e zonas da pista). No F1 25 a telemetria dá a energia da bateria, o modo de utilização, o recuperado e o gasto por volta (pacote Car Status).
  - **O que já fala em corrida (F1 25, carros de 2026):** "Overtake disponível.", com a saída da curva onde usar quando há número oficial e bateria para lá chegar; e "Volta ao modo de energia médio.", a quem deixou o modo forte ligado sem razão. Uma frase de bateria por volta, no máximo.
  - **O que ainda só se mede, sem falar:** ficar sem bateria numa reta, levantar o pé para recarregar, bateria baixa ou cheia, o modo de energia máximo, o boost que não rende, a asa ativa por usar e o Overtake do carro de trás. Passam a falar quando as voltas do piloto o confirmarem.
  - **No resumo do fim da corrida, só factos:** em quantas metas passou com menos de 15 % da bateria, e em que reta ficou sem ela.
- **Velocidade indicada por curva (sobretudo para iniciantes):** a velocidade a que deve chegar ao meio da curva ("Curva 1: 118 km/h no meio"), ajustada ao nível e à volta-alvo. No modo "A começar" o briefing e o mapa mostram, por curva: placa de travagem, mudança e velocidade.
- **Por defeito** fala nas retas, no máximo uma mensagem por setor (exceto alertas críticos). É uma **preferência do piloto, não uma regra**: quem quiser pode receber avisos também nas curvas ("podes falar nas curvas"), mais ou menos mensagens (4.15). Frases curtas com números.
- **Em corrida a voz tem regras próprias** (sessão de corrida, com qualquer modo menos o de qualificação; treinos e qualificação ficam como estavam):
  - Uma frase que não é urgente só começa se acabar antes da próxima travagem: a da melhor volta ou a dele, a que vier primeiro.
  - Um aviso de segurança, uma regra, uma penalização ou a chuva cortam uma frase que podia esperar: saem no mesmo instante, com ou sem ela.
  - A resposta a um pedido do piloto sai na primeira reta onde caiba, sem esperar pelo intervalo entre frases, mas nunca à frente de segurança, regras, penalizações, chuva ou um dano.
  - A uma pergunta (combustível, distâncias, última e melhor volta, paragem, pneus, bateria) responde-se sempre com voz e com o que há no momento em que se ouve. Sem dado, "Tens os detalhes no painel." e o painel diz porquê.
  - A resposta e o que o engenheiro diz por si são a mesma verdade, e não se ouve duas vezes seguidas: o que ele ia dizer e o piloto acabou de ouvir por perguntar já não se diz.
  - "Box" ou "vou parar": a paragem pede-a o piloto no jogo, e o engenheiro diz-lho. Lembra-o com "Box nesta volta." entre 60 e 85 % da volta certa, no máximo em duas voltas.
  - **O engenheiro também o chama por si** (F1 25), com a janela que o jogo dá: "Paramos na volta doze." duas voltas antes, "Box nesta volta." na volta ideal e, a quem não parou e já tem os pneus gastos, outra vez de duas em duas voltas, no máximo três. "Fico em pista" ou outra volta calam-no. ⚠️ Por confirmar no jogo a janela da segunda paragem, e se a troca de pneus com a bandeira vermelha conta como uma.
  - Se uma parte do engenheiro falhar por um erro interno, cala-se só essa até à sessão seguinte. Os avisos de segurança continuam.
  - Se o piloto se queixa de um conselho que está aberto, larga-se esse conselho e responde-se "Entendido.".
  - Um conselho de condução não se diz com um carro ao lado. "Levanta o pé" também não, com um carro a menos de um segundo atrás ou se o jogo não diz onde andam os outros.
  - **Frases por volta, todos os temas juntos:** 1 em "só o essencial", 3 no normal, 5 em "mais detalhe". Os conselhos de curva são no máximo 1, 2 e 3 delas.
  - Não contam, e nunca se calam por isto: segurança, regras, penalizações, chuva, asa partida, respostas ao piloto, "Paramos na volta doze." (uma vez por janela), "Janela de paragem aberta." (uma vez por corrida) e "Volta de saída, aquece os pneus." (uma por paragem).
  - Entre conselhos, pneus e combustível saem antes das dicas de curva.
  - A última vaga da volta é de um conselho: distâncias, elogios e leituras não a gastam, nem calam um conselho do mesmo tema.
  - O que não se chegou a ouvir não conta como dito: volta a dizer-se, se ainda for verdade.
  - Depois de "poupa combustível" não se pede para travar mais tarde nem outra mudança, até o combustível chegar.
  - Depois de "poupa os pneus", ou de "cuidado com a traseira na saída das curvas lentas", não se pede para travar mais tarde nem para acelerar mais cedo, até à paragem.
- **Prioridades do stint, em corrida** (em vez de um conselho por cada curva que corre mal; em treinos e qualificação fica como estava):
  - Uma curva de cada vez, no máximo duas por stint, e só onde se perde tempo de forma repetida: o mesmo erro em 3 das últimas 4 passagens limpas, em 6 voltas, a perder 150 ms ou mais.
  - Se 3 das 4 perderam tempo mas o erro anda à volta do limite, também serve: tem de se ver ao meio delas e em pelo menos duas, e a curva tem de custar 250 ms ou mais. Outra mudança só com o erro visto nas três.
  - Se o jogo não diz onde andam os outros carros, são precisas 4 das 5, em 7 voltas, para todos os erros, e nunca se diz "trava mais tarde".
  - A perda conta-se contra a melhor passagem limpa do piloto nessa curva, nesta corrida, com a mesma pista e um carro parecido (pneus, desgaste, danos). "Trava mais cedo" mede-se até essa. A velocidade, a mudança e "trava mais tarde" medem-se ao meio das duas melhores, porque uma só pode ter sido sorte; o acelerador também, mas os metros são até à melhor. Tira-se o que todas as curvas perderam nessa volta: é dos pneus ou do peso.
  - Não contam as passagens com um carro a menos de um segundo (à frente conta-se em tempo, não em metros) ou ao lado, com amarela lá, nem as voltas com Safety Car, bandeira vermelha, boxes, a primeira, uma anulada pelo jogo ou com a pista a mudar.
  - "Trava mais tarde" só onde ele já travou duas vezes com um carro igual, 15 metros, na reta antes dessa curva, e nunca com um carro perto, um carro lento ou parado mais à frente, dano, chuva ou ordem de poupar.
  - À chuva só se diz "trava mais cedo": a pista pode ir a pior de volta para volta, e passar mais devagar não é erro.
  - Sem se saber como está o carro não se pede mais velocidade nem outra mudança. Nem a quem trava depois do sítio: passa devagar por isso. Vale também para a segunda vez: se depois de ouvir o conselho travou tarde, não se repete até voltar a travar no sítio.
  - Com o piloto em ritmo, só se fala do que custa 200 ms ou mais.
  - Na meta diz-se em que curva se perdeu mais; na reta antes dela, o que fazer. Se não cabe, diz-se na reta mais próxima onde caiba, até três curvas antes e com o número oficial (nunca "trava mais tarde" nem "acelera mais cedo", que na curva errada são perigosos). Se não cabe em nenhuma, diz-se à saída dessa curva, para a volta seguinte; "trava mais tarde" nunca se diz lá. Se não há onde dizer o que fazer, também não se anuncia a curva. Nem quando uma ordem de poupar, já dita ou à espera de vez, o ia calar.
  - Com os pneus a gastarem-se, o alvo passa a ser a melhor passagem com pneus como os de agora que não tenha o erro. Se não houver nenhuma, larga-se a curva; e só se anuncia uma cujo alvo ainda sirva na volta seguinte.
  - Depois de "Última volta da janela: para nesta volta." não se dão conselhos para a volta seguinte. Na volta em que o piloto pediu para parar também não se fala de curvas nem de pneus, nem de onde levantar o pé.
  - Se já se disse uma vez e a segunda já não se pode dizer (tema calado, ordem de poupar, não cabe, três passagens más sem ocasião), larga-se a curva e a vez passa a outra.
  - Se não melhorou, ou só um bocado, diz-se mais uma vez com os metros que faltam e larga-se a curva, sem dizer que piorou. Se já fez o pedido e mesmo assim perde tempo, não se repete.
  - Elogia-se quem faz o pedido, ganha tempo e já perde menos de 150 ms, em duas voltas seguidas (três, se pelo meio houve alguma que não conta). Quem ainda tem o erro não ouve elogio.
  - Uma passagem muito mais lenta do que qualquer das de antes não serve para repetir o conselho ("trava mais cedo" à parte): aconteceu outra coisa.
  - "Boa volta! Mas ainda há tempo na travagem da curva N." segue as regras dos conselhos: quando já não se pode pedir, diz-se só "Boa volta!".
  - Nas duas últimas voltas não se fala de curvas. Um flashback desfaz o que veio depois dele.
  - **O que uma curva acabou de custar**, mesmo que não se repita: "Curva 8: mais três décimas. Travaste tarde.", à saída dela. É um facto, não um pedido. Só com 200 ms ou mais perdidos para a melhor passagem dele (e menos de 1 s), já sem o que se perde em todas, e com uma causa clara: travou tarde, travou cedo, passou devagar ou acelerou tarde. Sem causa clara diz-se só o tempo, e só a partir de três décimas. O tempo conta-se contra o meio das duas melhores e arredonda-se para baixo.
  - Essa frase sai no máximo uma vez por volta e oito por corrida, a mesma curva só passadas cinco voltas, e cede a tudo o resto. As últimas curvas da volta esperam pela meta, porque antes dela ainda se pode ir às boxes. Cala-se quando ele pode ter abrandado por obrigação: com um carro perto, com um carro parado ou lento mais à frente, e na volta em que o Safety Car recolhe. Só no F1 25: os outros jogos não dizem como está o carro. Os quatro fins de frase estão gravados nas 4 línguas desde 28/12/2026.
  - Na curva onde se mandou levantar o pé não se dá outra ordem nessa volta nem na seguinte.
  - "Diz-me à saída da curva", em corrida, vale só para a corrida.
- **Pneus e combustível, em corrida** (só o que o jogo publica; o que não se mediu não se diz):
  - A meio do stint, "Os pneus estão bem." (acabam abaixo de 45 %) ou "Poupa os pneus" (acima). Se não chegam ao fim abaixo de 60 %, diz-se logo. Sem se saber onde se para (depois da paragem, ou sem janela numa corrida longa demais para um jogo), não se pede para poupar.
  - Em cada paragem, com os pneus frios: "Volta de saída, aquece os pneus."
  - Se falta combustível: "poupa combustível" de 3 em 3 voltas e, pelo meio, onde levantar o pé: no máximo três curvas, uma vez cada, e só sem carros por perto. Quando passa a chegar, mesmo que ele deixe de poupar, diz-se uma vez, com o número verdadeiro de voltas; até lá não se lhe diz quantas tem. Se pergunta, a resposta é que continue a poupar. Um número igual ao das voltas que faltam só se diz se sobrar mais do que o erro da medida.
  - Se sobrou mais de uma volta de segurança, o resumo diz quantas voltas a menos se podem levar. Só depois de uma corrida normal, vista do princípio ao fim.
  - A janela da app mostra o desgaste de agora e o do fim do stint, e quantas voltas o depósito dá.
- **Regras em sombra:** uma regra nova pode medir sem falar. O que diria fica num ficheiro só no PC do piloto (2 MB por sessão, 20 MB ao todo, apagam-se os mais antigos) e nunca se envia. A primeira conta, em treinos e qualificação, as frases que ainda se ouvem ao travar. Outra, em corrida, conta em cada volta as passagens que não serviram para as prioridades e porquê.

### 4.2 Modos de condução
| Modo | O que pede ao piloto |
|---|---|
| Qualificação | Volta no limite: travagem tardia, rotação, zebras, pouco combustível. |
| Corrida | Consistência e gestão de pneus; sem picos de temperatura. |
| Poupar pneus | Sem patinagem/deslizamento; curvas em U, aceleração suave. |
| Poupar combustível | Lift-and-coast, mudanças mais cedo. |
| Atacar / Defender | Linhas de ultrapassagem / proteger o interior. |

Curvas em **V** (travagem tardia, rotação rápida, aceleração cedo — curvas lentas antes de retas) vs em **U** (mais velocidade a meio — curvas rápidas).

### 4.3 Setup (cloud)
- Entrada: resumo da sessão + setup atual + condições + **regras do momento**.
- Saída JSON validada; o servidor rejeita qualquer alteração a parâmetros bloqueados.
- Com parc fermé, o setup é um compromisso qualificação/corrida e o engenheiro avisa **antes da Q1**.

### 4.4 Equipa virtual (uma só voz)
Como na F1 real, só o **engenheiro de corrida** fala com o piloto. Por trás dele há especialistas virtuais que trabalham em silêncio: performance/treinador, spotter, diretor desportivo (regras e limites de pista), pneus, energia/combustível, estratega, meteorologia, setup e sistemas. O engenheiro escolhe o que dizer e quando (uma mensagem de cada vez, nas retas, segurança primeiro). Detalhes na skill `equipa-virtual`.
**Exceção: o debrief por voz (§4.8).** Em pista fala só o engenheiro. No debrief por voz, depois da sessão, quem conduz a conversa é ele, mas os especialistas têm voz própria: cada um responde às perguntas do seu assunto, sem ninguém o anunciar. Detalhes em [`CHAMADA.md`](CHAMADA.md).
Fontes: [F1 — pit wall](https://www.formula1.com/en/latest/article/the-insiders-guide-to-the-pit-wall.CFwHwjTcLNO5Gf4B3Dy4o), [Mercedes — engenheiros de pista](https://mercedesamgf1.com/news/insight-the-trackside-engineers), [Red Bull — sala de operações](https://www.redbull.com/int-en/red-bull-racing-inside-top-secret-ops-room).

### 4.5 Ecrã ao vivo (segundo monitor, tablet ou telemóvel)
Para quem gosta de ver gráficos enquanto conduz: mapa com o carro, velocidade, acelerador, travão, mudança, delta para a volta-alvo, pneus e os avisos do engenheiro. **Duas opções, o utilizador escolhe:**
1. **No mesmo PC (`localhost`, só CPU):** o agente serve a página `http://localhost:<porta>/ao-vivo` e envia os dados por WebSocket local. Sem cloud, sem custos, latência de milissegundos.
2. **Noutro dispositivo (tablet/telemóvel):** a mesma página pela rede de casa (`http://<IP-do-PC>:<porta>`, com QR code na app). Mais tarde, opcional: relay pela cloud para ver fora de casa.

**Para não usar a placa gráfica (o jogo precisa dela toda):**
- O agente reduz os dados antes de enviar: **20–30 atualizações por segundo** (configurável), mensagens binárias pequenas.
- Gráficos em **Canvas 2D por software**: `getContext('2d', { willReadFrequently: true })` faz o Chrome/Edge desenhar no CPU; nada de WebGL.
- Sem animações CSS, sombras, `blur`, `backdrop-filter` ou vídeo; desenhar só o que mudou; parar tudo quando o separador não está visível.
- Opcional: abrir a página numa janela do browser com aceleração por hardware desligada (afeta só esse perfil do browser) — a medir.
- **Critério:** com o ecrã ao vivo aberto, o jogo não pode perder FPS de forma mensurável e a placa gráfica não pode subir mais de ~1% — testar na Fase 1.
- O ecrã mostra primeiro o essencial (onde ganhas/perdes, microsetores, volta ideal, alvo). A equipa virtual fica num painel fechado por defeito, uma linha por engenheiro.
- A voz continua a ser o canal principal; o ecrã ao vivo nunca pode atrasar o loop de tempo real.

### 4.6 Perfil e nível do piloto
- Na conta: nível de partida (iniciante, intermédio, avançado, profissional/piloto real) e ajudas usadas.
- Confirmado pelos dados: ajudas ligadas na telemetria (ex.: controlo de tração e ABS no F1 — confirmar campos), consistência, tempos face à referência.
- O engenheiro adapta conteúdo e quantidade: iniciante (linha, travar a tempo, uma dica por volta, linguagem simples) → avançado (trail braking, pneus, estratégia) → profissional (dados completos, décimas, setup fino).
- **Volta-alvo adaptativa:** melhor volta do piloto + um ganho realista nas curvas onde perde mais; quando a atinge, o alvo sobe.
- **Ao vivo e a aprender:** o alvo é recalculado a cada volta durante a sessão (e entre sessões), por microsetor, conforme o piloto melhora; o ritmo de subida depende do nível (iniciante sobe devagar e com folga, profissional aperta até às décimas). O ecrã ao vivo mostra o alvo atual e quanto subiu.

### 4.7 Mapa real da pista
- **Primeiro (Fase 1–2): mapa desenhado a partir do próprio jogo** — a posição do carro na telemetria dá o traçado exato, à escala, com os pontos de travagem no sítio certo.
- **Depois:** contorno real do OpenStreetMap (ODbL — gratuito, atribuição obrigatória no ecrã) por baixo do traçado do jogo.
- Trajetória, pontos de travagem e zonas por cima, a partir da posição do carro na telemetria; alinhar escala e rotação uma vez por pista.
- Nunca usar desenhos oficiais da F1/FIA ou dos jogos.

### 4.8 Debrief com o engenheiro (agente na cloud, por voz ou texto)
Depois da sessão ou da corrida, o piloto abre o site e **fala com o engenheiro de corrida** sobre os seus dados — como o debrief de uma equipa real.
- **Formato de debrief real:** o engenheiro começa (resumo: ritmo, onde se perdeu, pneus, limites de pista, estratégia), depois o piloto conta o que sentiu ("o carro saía de traseira na T6"), e a conversa termina com **decisões** (setup para a próxima, programa de treino, alvo).
- **Voz ou texto, no browser:** microfone → reconhecimento de fala → agente → voz; nas 4 línguas. Funciona também no telemóvel.
- **Mostra enquanto fala:** quando refere uma curva, o mapa destaca-a e abre o gráfico desse microsetor; o piloto pode tocar numa curva e perguntar "o que fiz aqui?".
- **Ferramentas do agente (só leitura, com RLS):** sessões, voltas, microsetores, métricas por curva, pneus/combustível, setups, regras da sessão e da pista, perfil e programas de treino do piloto, colegas de equipa (plano Equipa, se partilharem). Escreve apenas notas, decisões e o próximo programa de treino.
- **Memória:** guarda o que o piloto disse e decidiu, para o próximo briefing ("da última vez disseste que a traseira fugia na T6 — hoje testamos −5% de diferencial").
- **Opções técnicas (a avaliar por custo e latência):** agente de voz gerido (ex.: ElevenLabs Agents), ou pipeline próprio (STT + LLM com ferramentas + TTS) numa função da Vercel. Mesmo LLM e regras do engenheiro de setup.
- **Plano e custos:** Pro e Equipa, com limite de minutos de voz por mês (texto sem limite apertado); medir custo por minuto na Fase 2.
- **Privacidade:** coberto pelos Termos e pela Política de Privacidade aceites no registo (ver `docs/legal/privacidade.md`); o browser pede sempre a permissão técnica do microfone; gravações de voz não guardadas por defeito.
- **Como ficou feito (decidido pelo Claude, 20/12 — o Diogo pode mudar):**
  - **Onde:** um bloco "Debrief com o engenheiro" na página de cada sessão do site.
  - **Modelo:** Claude, da Anthropic (`claude-opus-5-5` por omissão, esforço baixo), chamado pelo servidor da Vercel. **A chave e o modelo escolhem-se no Super Admin → IA do debrief** (pedido do Diogo): a chave fica cifrada no Vault, e a Vercel lê-a com um código do servidor gerado nessa página (`DEBRIEF_SERVIDOR_TOKEN`; a base de dados só guarda o SHA-256). `ANTHROPIC_API_KEY` e `DEBRIEF_MODELO` ficam como reserva. Uma chave do painel recusada pela Anthropic não passa para a reserva.
  - **Dados:** os dados da sessão vão em texto, já resumidos, em vez de ferramentas de leitura: voltas, setores, volta ideal, curva a curva e as decisões dos debriefs anteriores na mesma pista. É mais barato, e o engenheiro só pode usar esses números.
  - **Decisões:** cada resposta traz no máximo 3 decisões (setup, treino, alvo ou nota), com no máximo 10 por sessão.
  - **Planos e limites:** só nos planos pagos, como a voz da ElevenLabs. Limites (proposta, a afinar no beta): 6 respostas por minuto e 30 por dia por piloto, 20 mensagens do piloto por sessão, e um teto de 2 000 respostas por hora para todos.
  - **Voz (feita depois do texto):** cada resposta pode ouvir-se na voz da ElevenLabs (pela função `voz`: planos pagos, limites e cache lá) e há a opção "ler em voz alta". O microfone usa o reconhecimento de voz do próprio browser, quando existe (não existe no Firefox); o texto fica na caixa para rever. O browser pode enviar a voz ao seu fornecedor (ex.: Google no Chrome) — a página diz isso. Alternativa mais tarde: a conversão de voz para texto da ElevenLabs.

### 4.9 Voz à medida do piloto
- **Velocidade da fala** (ex.: 0,8× a 1,5×), **volume** (independente do jogo) e **quantidade de conversa** (silencioso · só essencial · treinador) — nas definições da app e **por voz**, a qualquer momento: "fala mais depressa", "mais devagar", "mais alto", "mais baixo", "só o essencial".
- Para já, **só voz masculina**, uma por língua/variante: PT-PT, PT-BR, ES, EN (outras vozes mais tarde).
- Saída de áudio configurável (auscultadores/colunas) e baixar o som do jogo enquanto o engenheiro fala (opcional, se o Windows o permitir sem afetar o jogo).
- As preferências ficam no perfil do piloto e valem também no debrief da cloud.
- Técnico: o TTS local (Piper) suporta velocidade (`length_scale`); volume aplicado na mistura de áudio do agente; frases em cache geradas por velocidade.

### 4.10 Aprender com todos os pilotos (sem expor ninguém)
- O sistema aprende com os dados de **todos** os pilotos (agregados e anónimos): por pista, carro, condições e nível — onde se trava, que linhas e setups funcionam, como evoluem os pilotos parecidos.
- O engenheiro usa isso para sugerir ("pilotos com o teu estilo ganham tempo aqui travando mais cedo e saindo mais rápido") mas **nunca identifica outro piloto** nem mostra dados individuais de ninguém (exceto colegas de equipa que aceitaram partilhar).
- **Na equipa (decidido pelo Claude, 20/12 — o Diogo pode mudar):** os colegas atuais veem o **nome público**, as **melhores voltas** e a **média** uns dos outros (página "A minha equipa"), só do que fizeram desde que estão os dois na equipa. O nome real nunca. O ecrã de entrar numa equipa tem de o dizer antes de o piloto aceitar.
- Só agregados com pilotos suficientes (ex.: mínimo de 20) para não ser possível identificar ninguém. Sem pedidos de consentimento à parte: explicado na Política de Privacidade aceite no registo (base: interesse legítimo + dados anonimizados), com opção de oposição nas definições da conta (ver `docs/legal/privacidade.md`).

### 4.11 Perfil e Licença do piloto (a "carteira")
O perfil vive **na conta da cloud** (Supabase) e aparece no site (página "A minha licença"), num resumo na app do PC e nos cartões de partilha.
- **Escada de licenças (nomes nossos, sem usar marcas da FIA):** Kart → Iniciação → Nacional → Internacional C → B → A → **Licença Elite** (o topo, equivalente à "superlicença"). Começa-se onde se quiser (kart, GT, fórmulas), e sobe-se por pontos e requisitos.
- **Indicadores (cada um de 0 a 100, com histórico):**
  - **Segurança:** incidentes por 100 km, contactos, saídas de pista, **se causa acidentes ou tira outros pilotos da corrida** (pesa mais), penalizações.
  - **Ritmo:** tempo face à referência e a pilotos do mesmo nível, por pista e carro.
  - **Consistência:** variação volta a volta, erros.
  - **Racecraft / estilo:** limpo · agressivo · defensivo · respeitador de limites de pista (medido pelos dados, não por opinião).
- **Sobe e desce:** corridas limpas e treinos cumpridos dão pontos; acidentes causados, voltas apagadas e penalizações tiram. Requisitos para subir (ex.: segurança mínima + N corridas limpas + programas de treino feitos).
- **Ver quem está à volta (com privacidade):**
  - Só utilizadores da app têm licença, e só é **visível a outros se o piloto aceitar** (perfil público). Em ligas e no plano Equipa pode ser obrigatório.
  - Em corrida, o spotter pode avisar: "carro atrás: licença B, estilo agressivo — dá espaço na travagem" (só para quem tem perfil público).
  - Para pilotos que **não** usam a app: apenas o comportamento **nesta corrida** ("o carro 23 já tocou em 2 carros"), sem guardar nem rotular ninguém — evita problemas de RGPD e de difamação.
    - ⚠️ **Por decidir (Diogo):** a app 0.2.3 sabe guardar, só para o próprio piloto e sem nomes nem números de pessoas, os tempos, pneus e paragens dos outros carros da sessão e o traçado de até 4 deles ([`formatos/EXTRAS-DA-VOLTA.md`](formatos/EXTRAS-DA-VOLTA.md), «Por decidir»). **Sai desligado:** só se guarda se o Diogo o ligar no Super Admin, sem ser preciso outra versão da app. Continua a não haver rótulos nem perfis de quem não usa a app.
- **Partilhável:** cartão da licença para as redes sociais (com convite).
- Os sistemas próprios dos jogos (Safety Rating do iRacing, etc.) continuam a existir; a nossa licença é transversal a todos os jogos.

### 4.12 Página pública: classificações e biblioteca de setups
Uma área pública no site (também ótima para SEO e para o tráfego pago):
- **Classificações** por **jogo → categoria/carro → pista → condições**, filtradas por **nível de licença** (Kart, Iniciação, Nacional, C, B, A, Elite): melhores voltas, mais consistentes, mais limpos, quem mais evoluiu no mês. Só aparecem perfis públicos (o piloto pode pô-lo privado nas definições).
- **Página própria do piloto** (`lapsmate.com/p/<nome>`), **privada por defeito**. O piloto escolhe, item a item, o que mostra:
  - por pista: a **melhor volta** e/ou a **última volta**, com a data e as condições;
  - a **licença** e os indicadores (ritmo, consistência, condução limpa);
  - os setups que partilhou, os cartões e o progresso (ex.: "−1,9 s em Spa este mês");
  - a data das voltas, o país (bandeira) e o jogo/plataforma.
  - Nunca mostra: idade/data de nascimento, morada, e-mail ou NIF.
- **Biblioteca da comunidade: setups e voltas por carro, pista e condições.** Cada setup (e a volta feita com ele) mostra jogo, carro, pista, **condições (seco/chuva fraca/chuva forte e temperatura da pista)**, tipo (qualificação/corrida), a licença e o tempo de quem o fez, e avaliações de quem o usou.
  - **Voltas abertas para estudar:** quem partilha uma volta deixa os outros compará-la curva a curva com a sua (travagens, velocidades, mudanças), como no duelo da equipa (4.20), mas com a comunidade. Só voltas que o piloto escolheu partilhar.
  - Filtros por temperatura ("pista entre 35 e 45 °C") e por condição, porque um setup bom com calor pode ser mau com frio.
  - **Para quem está a começar:** filtrar por "setups de pilotos do meu nível" ou "fáceis de conduzir" e **copiar** com um clique.
  - **Copiar conforme o jogo:** iRacing (ficheiro `.sto`) e ACC (ficheiro `.json`) por ficheiro; no F1 25 os setups não se importam por ficheiro — mostramos os valores para pôr na garagem do jogo (a confirmar se há forma de importar).
  - **Validado pelas regras:** cada setup indica se é válido para a sessão (setup fixo, parc fermé, BoP do momento).
  - O engenheiro pode recomendar um setup da biblioteca que combine com o estilo e o nível do piloto.
- **Partilhar** classificações e setups nas redes com o link de convite.

- **Primeira versão (passo 4.5, decidido pelo Claude a 20/12/2026 — o Diogo pode mudar):** a página do piloto fica em `/<língua>/piloto/<nome>` (não em `/p/<nome>`, para ficar ao lado do cartão da licença que já existia). O piloto escolhe em "Página pública" (módulo Licença): melhor volta, última volta, datas, licença, país e as pistas visíveis (ou "todas as pistas", opção à parte; nenhuma marcada = nenhuma). **Só o F1 25** e sem o carro: a pista e o carro são texto escrito pela app com a conta do piloto, por isso em público só aparecem identificadores de pista conhecidos (`pista:N`); o iRacing entra quando houver uma lista de pistas. **Fora dos motores de busca:** a página do piloto e o cartão da licença têm `noindex` (partilhar um link não é o mesmo que aparecer numa pesquisa pelo nome); as classificações e a biblioteca ficam indexáveis. Classificações em `/<língua>/classificacoes` por jogo, pista e condição, com a melhor volta válida de quem mostra a melhor volta; nível só de quem mostra a licença. **Os tempos não são verificados** (a app envia-os com a conta do piloto e a API aceita-os): as páginas dizem-no. **Um carro de cada vez (24/12/2026):** no F1 25 a app envia a categoria (F1 2026, F1 2025, F2…), por isso as classificações, a página do piloto e a comparação por nível separam-na e mostram-na (só as chaves conhecidas, nunca texto livre; migração `20261220056000`). Ficam para depois: filtros por nível de licença, "quem mais evoluiu no mês", progresso e cartões na página do piloto.

### 4.13 Transcrição na cloud
- Tudo o que é dito fica escrito e guardado na sessão: as mensagens do engenheiro durante a condução (com volta, curva, microsetor e hora), as perguntas do piloto pelo botão do volante (convertidas em texto) e as respostas, e a conversa do debrief.
- No site: separador "Rádio" em cada sessão, com a transcrição em linha do tempo; tocar numa mensagem leva ao ponto do mapa e ao gráfico daquele momento; pesquisa por palavra ("curva 4", "pneus").
- **Cada sessão tem a sua transcrição** (treino livre, qualificação, corrida).
- **A IA usa-a como contexto:** quando o piloto faz uma pergunta ao engenheiro (ao vivo ou no debrief), a IA lê o que já foi dito nessa sessão e nas anteriores do fim de semana — ex.: "na qualificação disseste que a traseira fugia na curva 6; na corrida já melhorou?". No briefing seguinte lembra-se do que ficou combinado.
- O áudio não é guardado por defeito — só o texto. O agente no PC envia a transcrição com as voltas; sem internet, guarda e envia depois.

### 4.14 Histórico e comparação no tempo
- **Tudo fica guardado enquanto a conta estiver ativa** (finalidade: comparar a evolução do piloto e da equipa): sessões, voltas, microsetores, setups, transcrição do rádio, licença e progresso — **de cada piloto e de cada equipa**.
- **Contas inativas:** sem login há 2 anos, aviso por e-mail; sem resposta em 60 dias, os dados são apagados (valor configurável no Super Admin; texto a refletir na política de privacidade). O piloto pode também ligar a eliminação automática das transcrições do rádio (ex.: ao fim de 12 meses).
- **Comparar com o passado:** filtros "há 1 semana", "há 1 mês", "há 1 ano" ou uma data à escolha, na mesma pista, carro e condições (seco/chuva). Mostra a diferença e onde se ganhou ou perdeu tempo (curvas, travagens, consistência).
- **Vistas por período:** semana, mês e ano, com a melhor volta, a consistência e as competências dominadas em cada período.
- **Equipa:** a mesma comparação para a equipa inteira (média e melhor de cada piloto) e por piloto, só visível para os membros atuais da equipa. A **transcrição do rádio de cada piloto é privada** por defeito (os colegas não a leem). Ao entrar numa equipa, o piloto vê o que os colegas vão poder ver.
- **Dados:** voltas guardadas comprimidas; resumos por semana/mês/ano pré-calculados para os filtros serem rápidos. O piloto pode exportar e apagar o seu histórico (RGPD). Quando um piloto sai de uma equipa, os dados pessoais deixam de ser visíveis para ela e os resumos da equipa são **recalculados sem ele** (em equipas pequenas um agregado não é anónimo).
- Maquete: "Web — o meu progresso".

### 4.15 O engenheiro adapta-se ao piloto (preferências com memória)
- **O piloto manda no estilo**, por voz ou no painel: quando ouvir (à saída da curva ou antes dela na volta seguinte), quanto detalhe (só o essencial / normal / tudo), de que temas falar (travagem, velocidade, energia, pneus, combustível, diferenças), velocidade e volume da voz. Ex.: "diz-me antes da curva", "não me fales dos pneus", "fala menos".
- **Fica guardado na memória do perfil**, como tudo o resto, e vale em todas as sessões e jogos.
- **Aprende sozinho, com cuidado:** repara no que o piloto pede, no que ignora ou corta, e nos conselhos que resultam (ele melhorou naquela curva depois do aviso?). Propõe mudanças ("queres que te diga as travagens antes da curva?") em vez de mudar às escondidas; o piloto pode ver e repor tudo no painel.
- **O que não muda:** segurança e regras (bandeiras, penalizações, limites de pista, perigo na pista) não se desligam; o engenheiro diz só o essencial, mas diz.
- Feito no agente (passo 5): `DriverPrefs` e `LiveCoach` respeitam o momento, o detalhe e os temas silenciados.

### 4.16 Desafios: ir mais além
- O engenheiro procura **onde o piloto tem mais margem**: pistas onde está mais longe da sua volta ideal, da volta-alvo do seu nível ou dos pilotos parecidos, e curvas que repetem o mesmo erro.
- **Sugere desafios** no painel e no briefing: "Em Spa estás a 1,2 s do teu ideal — o maior espaço para melhorar de todas as tuas pistas. Hoje um programa de 20 minutos na curva 1 e na Pouhon?"
- **Mesmo numa boa volta, incentiva a ir além:** "Boa volta! Mas ainda há 0,4 s na travagem da 1 — vamos buscá-los?" Tom positivo, sem pressão; o piloto pode desligar as sugestões.
- Liga-se aos programas de treino (4.5), à volta-alvo adaptável (4.6), ao histórico (4.14) e à licença (4.11).

### 4.17 Condições: chuva, sol e temperatura
O engenheiro adapta tudo às condições do momento, como um engenheiro real. O F1 25 envia o tempo (limpo, pouco nublado, nublado, chuva fraca, chuva forte, tempestade), a temperatura da pista e do ar e a previsão para os próximos minutos.
- **Referências por condição:** a volta de referência, as placas de travagem, a mudança e a velocidade por curva são guardadas **por condição** (seco quente, seco fresco, chuva fraca, chuva forte). Nunca se compara a condução numa volta à chuva com uma volta em seco. (Só para avisar de um carro muito lento à frente, enquanto não há volta de referência para o tempo de agora, serve a mais rápida da sessão.) À chuva, a primeira volta limpa com pneus de chuva toma o lugar de uma feita ainda com pneus de seco, mesmo sendo mais lenta.
- **Chuva forte:** travar mais cedo (ex.: "Curva 1: com esta chuva trava nos 150"), evitar as zebras e a linha pintada, linha de chuva por fora onde há mais aderência, acelerar mais suave à saída, mudança acima nas curvas lentas.
- **Chuva fraca / pista a secar:** avisa onde a pista ainda está molhada e onde já secou, quando há uma linha seca a formar-se e quando compensa trocar de pneus (intermédios ↔ chuva ↔ secos), com a previsão do jogo.
- **Tempo a mudar a meio da sessão** (ex.: começa seco e chove a meio): o engenheiro avisa antes ("chuva dentro de 5 minutos"), muda de referência sozinho e diz o que muda nas travagens.
- **Muito sol e calor:** pneus e travões aquecem mais, cuidado com a patinagem à saída das curvas lentas, gerir a temperatura dos pneus nas voltas de saída e entre voltas rápidas.
- **Pouco sol e frio:** pneus demoram a aquecer, primeira volta com cuidado, travar um pouco mais cedo até os pneus estarem na temperatura.
- O briefing antes de sair já fala das condições: "Pista a 42 °C: cuidado com a traseira na saída da 3."
- No painel e no histórico, filtros por condição (seco/chuva e temperatura da pista).

### 4.18 Resumo por voz no fim da sessão
- Ao parar, o engenheiro faz um resumo curto por voz (e por escrito no painel): o que correu bem, **as 3 coisas a melhorar** (com curva e placa/velocidade) e o objetivo para a próxima sessão.
- Fica na transcrição da sessão (4.13) e é usado no briefing da sessão seguinte.


### 4.19 Cansaço e concentração
- O engenheiro repara quando a **consistência cai** ao longo da sessão: tempos por microsetor a variar mais, travagens a falhar o ponto habitual, mais saídas de pista ou erros nas mesmas curvas.
- Avisa com calma e sugere uma pausa: "As últimas 5 voltas estão 0,6 s mais irregulares. Que tal 5 minutos de pausa e água?" Por defeito só nas retas e nunca a meio de um duelo (o piloto pode mudar nas preferências).
- Também deteta o contrário: quando o piloto está "em ritmo", não interrompe com conselhos pequenos.
- O piloto pode desligar estas sugestões (preferências, 4.15). Não é um aviso médico: só olha para a condução.

### 4.20 Duelo com um colega de equipa (curva a curva)
- No plano Equipa, o piloto escolhe um colega (ou o melhor da equipa) e compara a sua volta com a dele **curva a curva**: onde trava, a velocidade no meio, onde acelera e o tempo ganho ou perdido em cada curva.
- No painel: os dois traços de velocidade e o mapa com as curvas pintadas (verde onde és mais rápido, vermelho onde perdes). Na pista: o colega como "fantasma" de referência ("na curva 6 o Rui ganha-te 0,2 s: trava nos 100 e leva mais 8 km/h").
- Só com colegas da mesma equipa e com voltas nas mesmas condições (4.17). A transcrição do rádio continua privada.

### 4.21 Dados do piloto no registo (decidido)
- **Países onde é possível registar (decidido):** os **27 países da União Europeia** e o **Brasil**. Ninguém fora destes países se pode registar. Línguas: PT-PT (Portugal), ES (Espanha), PT-BR (Brasil) e EN (restantes países da UE).
  - A regra vale pelo **país da morada** (obrigatória e validada): se não estiver na lista, o registo não avança e aparece uma mensagem a explicar que ainda não estamos disponíveis nesse país (com opção de deixar o e-mail para ser avisado).
  - O país de acesso também conta: fora da lista mostra-se o mesmo aviso no site. Quem estiver em viagem mas tiver morada num país da lista pode registar-se, porque vale a morada.
  - No pagamento, o país do cartão tem de estar também na lista (Stripe).
  - A morada do registo pode não ter número da porta nem região (moradas rurais; Luxemburgo, Malta), menos no Brasil, onde o estado é obrigatório. A faturação tem de aceitar isso ou pedir a região só aí (ex.: o Stripe Tax pede o estado no Brasil, EUA e Canadá).
  - A lista fica no Super Admin (para abrir novos países mais tarde) e é verificada **no servidor**, nunca só no browser.
  - Dentro da UE não se pode tratar países de forma diferente no acesso ao serviço (regulamento europeu contra o bloqueio geográfico): por isso entram todos os 27, com o mesmo preço em euros.
  - ⚠️ Noruega, Islândia, Liechtenstein, Suíça e Reino Unido ficam de fora (não são UE); confirmar se se querem incluir mais tarde.
- **Abrir países no Super Admin (decidido):** os países nunca abrem sozinhos (nem quando se acrescenta uma língua); é sempre o Super Admin que os abre, à mão.
  - **Super Admin → Países:** lista de todos os países com o estado **Fechado / Lista de espera / Aberto**, a língua por defeito, a moeda, quantas pessoas estão à espera (quem deixou o e-mail, 4.21) e notas fiscais (IVA, faturação).
  - **Por zonas:** os países estão agrupados em zonas (ex.: União Europeia, Lusofonia, América do Sul, América do Norte, Reino Unido e Irlanda, Resto da Europa) e pode abrir-se uma zona inteira de uma vez, ou país a país. As zonas também se podem criar e editar.
  - Antes de abrir, o Super Admin mostra uma lista de verificação: língua pronta? faturação e impostos do país? pagamentos (Stripe) disponíveis? textos legais? Abrir fica registado (quem, quando).
  - ⚠️ Na UE não se podem abrir só alguns países (regulamento contra o bloqueio geográfico): a zona "União Europeia" abre-se e fecha-se inteira.
  - Ao abrir um país, quem estava na lista de espera recebe um e-mail a avisar.
- **Obrigatórios no registo, para todos:** nome e apelido, **data de nascimento**, e-mail, **morada completa** (rua e número, código postal, localidade, distrito/região, **país**). O nome público de piloto é à parte (pode ser um nickname).
- **Para quê (finalidade, escrita na política de privacidade):** campeonatos e classificações por país e por região (4.22), faturação, e envio de prémios dos campeonatos.
- **NIF (para quem quer fatura com contribuinte):** pedido na primeira compra (no checkout) ou na conta; opcional para consumidor final — ⚠️ confirmar com o software de faturação certificado.
- **Confirmar que o número fiscal está certo, sem custos:**
  - **Portugal (NIF):** 9 dígitos com dígito de controlo (fórmula pública, módulo 11) e primeiro dígito válido (1–3 pessoas; 5 empresas; 6 Estado; 7–9 outros). Para **empresas** com IVA intracomunitário, confirmação no **VIES** da Comissão Europeia (gratuito, oficial), que devolve também o nome e a morada registados. Para particulares não há consulta pública gratuita à AT: fica a validação do dígito de controlo.
  - **Espanha (NIF/NIE/CIF):** letra ou dígito de controlo (fórmula pública); empresas também no VIES.
  - **Outros países da UE:** VIES para empresas.
  - O Stripe Tax também guarda e verifica números de IVA da UE no VIES — ⚠️ confirmar se é incluído no preço.
  - Se o nome ou a morada devolvidos pelo VIES não baterem com os da conta, pede-se ao cliente que confirme antes de emitir a fatura.
- **Brasil:**
  - **Morada:** o **CEP** (8 dígitos) preenche sozinho rua, bairro, cidade e estado com o **ViaCEP** ou a **BrasilAPI** (gratuitos, públicos); o piloto só escreve o número e o complemento. ⚠️ Confirmar limites de uso; em grande volume, guardar a base de CEPs localmente.
  - **CPF** (particulares, 11 dígitos) e **CNPJ** (empresas, 14 dígitos): dígitos de controlo (fórmula pública). O CNPJ também se pode confirmar na BrasilAPI (gratuita, dados públicos da Receita Federal: nome e situação). O CPF não tem consulta pública gratuita: fica a validação dos dígitos.
  - **Fatura:** vendendo a partir de Portugal, emite-se a fatura portuguesa com o CPF/CNPJ do cliente; ⚠️ confirmar com o contabilista/software de faturação as regras para clientes no Brasil (impostos do lado do cliente, IOF no cartão).
  - Idade: no Brasil a lei (LGPD/ECA) protege os menores de 18; ⚠️ confirmar as regras de registo para menores.
- **Menores:** abaixo dos 13 anos não se pode registar; idade do consentimento digital varia na UE (Portugal: 13) — ⚠️ confirmar por país; para pagar é preciso ser maior ou ter o pagamento feito por um adulto.
- **Confirmar que a morada está certa, sem custos:**
  1. **Formato por país** (código postal, campos obrigatórios; no Brasil, CEP — ver abaixo) com os dados abertos de moradas do Google *libaddressinput* (licença Apache 2.0, gratuitos): ex. Portugal `NNNN-NNN`, Espanha 5 dígitos, Brasil `NNNNN-NNN`.
  2. **Sugestões ao escrever** com o **Photon** (pesquisa de moradas do OpenStreetMap, gratuito): o piloto escolhe a morada da lista, o que corrige erros de escrita e confirma que a rua existe naquele código postal. No início usa-se o serviço público com moderação; com muitos registos, instala-se o Photon no nosso servidor (sem custo de licença). ⚠️ Confirmar limites de uso do serviço público.
  3. **País coerente:** o país da morada é comparado com o país do acesso (a Vercel dá-o de graça) e, na primeira compra, com o país do cartão no Stripe. Se não bater, pede-se confirmação (pode ser VPN ou viagem) — nunca se bloqueia só por isso.
  4. **Campeonatos com prémios:** antes de entregar um prémio, confirmar a identidade e a morada do vencedor (ex.: documento ou comprovativo), só a quem ganha.
- Tudo editável na conta (mudar de país muda a seleção do campeonato só na época seguinte). Nada disto aparece na página pública (4.12), exceto a bandeira do país se o piloto quiser.

### 4.22 Campeonatos por país e entre países
- **Campeonatos e classificações por país** (ex.: só Portugal), **por região/distrito** e **entre países** (ex.: Portugal vs Espanha, Ibérico, Lusófono PT + BR), sempre por jogo, carro, pista e nível de licença.
- **Seleções nacionais:** os melhores de cada país formam a equipa do país em eventos entre países; pontos por país somados.
- Formato: épocas (ex.: mensais), calendário de pistas, pontos, desqualificação por condução suja (licença, 4.11) e por voltas inválidas. Prémios configuráveis no Super Admin.
- Anti-batota: só contam voltas lidas da telemetria pelo agente, válidas para o jogo e completas; voltas suspeitas (tempos impossíveis, saltos de posição) vão para revisão.

### 4.23 Desafio semanal da comunidade
- Todas as semanas: **a mesma pista, o mesmo carro e as mesmas condições para todos**, com classificação por licença e por país.
- O engenheiro prepara o piloto ("o desafio desta semana é Spa à chuva: trava nos 150 na curva 1") e no fim da semana há um resumo e um cartão para partilhar com o resultado e o link de convite.
- Cria hábito de voltar e dá **conteúdo semanal para as redes** (vencedores, a curva mais difícil, a maior melhoria).

### 4.24 Plano de corrida antes de começar
- Antes da corrida, o estratega (por trás do engenheiro) propõe o plano: **número de paragens, pneus de cada stint, combustível** (ou nível de energia) e a volta de paragem, com a previsão do tempo (4.17) e o desgaste medido nos treinos.
- Plano B pronto: "se chover antes da volta 12, paramos para intermédios".
- Durante a corrida o engenheiro segue o plano e avisa quando mudar ("Safety Car: boa altura para parar").

### 4.25 Pedais e volante (todas as marcas)
- **Análise pela telemetria do jogo**, que funciona com qualquer marca (Fanatec, Logitech, Thrustmaster, Moza, Simucube…): se chegas a 100% de travão, se travas aos solavancos, se largas o travão cedo demais, se tens acelerador a meio na reta, volante com correções a mais.
- **Dicas de calibração e force feedback por marca e modelo:** o piloto escolhe o equipamento no perfil e recebe valores recomendados para o jogo e para o software da marca (Fanatec, Logitech G HUB, Thrustmaster, Moza Pit House…). ⚠️ Valores a recolher e confirmar por modelo.
- **Mais tarde (a confirmar):** ler o equipamento diretamente no Windows (entrada padrão do volante/pedais, só leitura) para verificar a calibração (ex.: o travão não chega a 100%) sem depender do jogo.

### 4.26 Avaliação após um mês (testemunhos verdadeiros)
- Ao fim de **30 dias de utilização**, a app pede uma avaliação de forma insistente: ecrã próprio ao abrir a app, que volta a aparecer até ser respondido (estrelas + frase + quanto melhorou, com os números reais dele).
- **Para usar no site** é preciso uma caixa à parte em que o piloto aceita mostrar o nome (ou nickname), a foto e a frase. Mostramos os números reais (ex.: "−1,2 s em Spa em 30 dias").
- ⚠️ **Regras da UE para avaliações (o que é proibido):** dar vantagens só a quem avalia bem, esconder avaliações negativas ou bloquear a app a quem não avalia. Por isso: pede-se a todos, a resposta pode ser negativa e todas contam para a média publicada; pode haver um botão "agora não" que adia (volta a aparecer), mas não bloqueia o serviço pago; o site diz que as avaliações são de utilizadores verificados.

### 4.27 Clips dos melhores momentos (720p, na cloud do piloto)
- **O que é:** a app no PC guarda sempre os últimos 20–30 s do ecrã do jogo **só na memória** e, quando a telemetria deteta um bom momento, grava um clip curto. Nunca a corrida toda.
- **Que momentos (decidido, 26/12/2026: o piloto quer sobretudo as ultrapassagens e a linha de chegada):**
  - **Corrida e sprint:** as ultrapassagens e a chegada à meta, mais o momento do desafio semanal (4.23). Num jogo em que não se consiga detetar ultrapassagens com certeza, também a volta recorde.
  - **Treinos, qualificação e contrarrelógio:** a volta recorde e a melhor curva, mais o desafio semanal.
  - **Ultrapassagem:** só conta passar um carro em pista e ainda estar à frente dele poucos segundos depois. Não contam boxes, abandonos, carros parados (nem quem bate e pára logo a seguir), acertos de posições nem dobragens, nem o que se passa com Safety Car ou bandeira vermelha. Um flashback que volte atrás desse instante desfaz a que ainda não estava confirmada.
  - **Chegada:** o piloto cruza a meta com a corrida acabada, com uns segundos antes e depois. Tem sempre lugar, mesmo com o teto de clips da sessão cheio.
  - Momentos colados juntam-se num só clip, com o nome do mais importante: chegada, ultrapassagem, desafio, volta recorde, melhor curva.
  - Um salvamento difícil fica para depois.
- **Leve:** **720p a 30 imagens/s** (H.264), feito pelo codificador de vídeo da placa gráfica (NVIDIA, AMD ou Intel, através do Windows), que é uma parte separada da que desenha o jogo: impacto de poucos FPS (⚠️ medir no teste final). Cada clip de 20 s fica com uns 5–10 MB. A captura usa a API oficial de captura de ecrã do Windows: não lê a memória do jogo.
- **Na cloud do piloto:** os clips vão para o espaço do piloto (privado por defeito, só ele vê; na Equipa pode partilhá-los com os colegas).
  - **Espaço (decidido): Pro 40 GB; Equipa 100 GB no total, partilhados pelos pilotos da equipa (cada piloto até 40 GB); Grátis 1 GB**; **cada lugar extra na Equipa acrescenta 10 GB** ao total da equipa (ex.: 5 pilotos = 120 GB) (40 GB ≈ 5 000 clips e 1 GB ≈ 130 clips, de ~7,5 MB; cada clip limitado a 20–30 s em 720p, ≤ 10 MB), guardados **pelo menos 6 meses**. Um piloto muito ativo (5 sessões/semana, 10 clips/sessão) junta ~1 300 clips (~10 GB) em 6 meses, por isso 40 GB chega com folga.
  - **Plano Grátis, quando enche (decidido):** **não apaga nada sozinho**. Deixa de guardar clips novos e avisa o piloto ("O teu espaço de 1 GB está cheio: apaga clips para guardar novos, ou passa ao Pro para teres 40 GB"). É o piloto que escolhe o que apagar.
  - **Planos pagos, quando enche (decidido):** apaga sozinho o clip mais antigo que não seja favorito e **avisa sempre** o piloto (notificação na app e no painel: "Apagámos o clip de Spa de 12/03 para guardar o novo", com a lista dos apagados nos últimos 30 dias). Antes disso, ao chegar perto do limite, avisa para marcar os favoritos ou descarregar os que quer guardar. Os favoritos ficam até o piloto os apagar.
  - **Custo (aproximado, ⚠️ confirmar preços atuais):** armazenamento a ~0,015–0,021 $/GB/mês ⇒ 40 GB cheios ≈ 0,60–0,85 $/mês por piloto; a maioria usa muito menos (≈ 0,15–0,25 $/mês com 10 GB). Partilhar nas redes gasta tráfego de saída: usar um armazenamento sem custo de saída (ex.: Cloudflare R2) ou uma CDN para os clips partilhados. O valor fica no Super Admin, para ajustar se os custos mudarem.

- **Partilhar nas redes:** botão para partilhar com um link e para descarregar. Versão **vertical 9:16** para Reels/TikTok/Shorts com a telemetria por cima (velocidade, mudança, delta, nome da curva), o logótipo LapsMate e o link de convite (4.9).
- Opção que se pode desligar (para quem quer o máximo de FPS) e escolher que momentos gravar.
- **Regras para PCs fracos (decidido; limites ⚠️ a afinar no teste final):** a verificação do sistema (4.29) classifica o PC e os clips ajustam-se sozinhos:
  - **Sem codificador de vídeo na placa** (placas com mais de ~10 anos): clips desligados, sem opção de ligar (seria o processador a codificar e pesaria no jogo).
  - **PC fraco** (ex.: menos de 4 núcleos, menos de 8 GB de memória, placa com menos de 4 GB de memória de vídeo, ou disco quase cheio): clips **desligados por defeito**; o piloto pode ligá-los em modo leve.
  - **Modo leve:** 720p a 30 imagens/s com menos qualidade (≈ 2–3 Mbit/s), buffer mais curto (15 s) e só os momentos principais (ultrapassagens, chegada, volta recorde e desafio semanal; a melhor curva não).
  - **PC normal ou forte:** 720p a 30 imagens/s (≈ 4–5 Mbit/s), buffer de 20–30 s, todos os momentos.
  - **Vigilância durante o jogo:** se a app notar que o PC está a sofrer (processador ou placa gráfica perto do máximo, ou a telemetria do jogo a chegar com atrasos), pausa a gravação sozinha e diz-lho no fim da sessão — nunca a meio da condução.
  - **Envio para a cloud só depois da sessão (decidido), com velocidade que se adapta:**
    - **À internet do piloto:** a app mede a velocidade de envio real da ligação (nos próprios envios, sem testes pesados) e usa só uma parte dela (ex.: até metade), para o resto da casa não sentir.
    - **Ao que o piloto está a fazer:** usa o serviço de transferências em segundo plano do próprio Windows (BITS), que só aproveita a internet que está livre e abranda sozinho quando outra aplicação precisa (jogos online, chamadas, streaming). Se começar outra sessão de jogo, o envio **pausa** e continua no fim.
    - **Ligações limitadas:** em redes com limite de dados (o Windows indica-o, ex.: hotspot do telemóvel) não envia, a não ser que o piloto autorize.
    - Nas definições: "enviar só quando o PC está parado", limite máximo de velocidade, ou enviar já.
    - **No site (página dos clips), enquanto não chegaram todos:** a sessão aparece com o estado **"A receber clips… 3 de 8"** (com barra de progresso e tempo estimado), em vez de parecer vazia; os clips que já chegaram veem-se logo. Outros estados: "À espera do PC" (o PC está desligado ou sem internet — os clips estão guardados no PC e seguem quando ligar), "Em pausa durante o jogo", "Em pausa: internet com limite de dados". Quando acaba: "Todos os clips recebidos".
- ⚠️ Confirmar as regras de vídeo dos jogos (EA, iRacing…) para partilhar imagens do jogo nas redes; para já, uso pessoal e partilha pelo próprio piloto.

### 4.28 Atualizações da app no Windows (decidido)
- **Nunca automáticas sem aviso:** a app avisa "Há uma versão nova" com o que mudou, e o piloto escolhe **Atualizar agora** ou **Mais tarde**.
- **Nunca durante o jogo:** enquanto há telemetria a chegar, não aparece aviso nem se instala nada (para não encravar nem perder dados). O aviso fica para quando o jogo parar ou a app abrir.
- **Sem reinstalar:** ao aceitar, a app descarrega e atualiza-se sozinha em segundos (updater do Tauri, pacote assinado), mantendo definições, preferências e voltas. Se falhar, volta à versão anterior.
- Correções de segurança críticas podem ser marcadas como obrigatórias, mas também só se instalam com o jogo parado e com aviso.

### 4.29 Verificação do sistema antes de jogar (decidido)
Os PCs com Windows têm hardware muito diferente. A app verifica tudo **na primeira vez e antes de cada sessão** (em segundos, sem pesar), e mostra o resultado em verde / amarelo / vermelho, com o que fazer em cada caso:
- **Windows** (versão suportada) e **WebView2** (necessário para a app; se faltar, a app instala-o).
- **Placa gráfica e drivers:** marca, modelo e versão do driver; se tem **codificador de vídeo** (NVIDIA/AMD/Intel) para os clips (4.27). Sem codificador, os clips desligam-se sozinhos em vez de pesar no jogo.
- **Processador, memória e espaço em disco** (para gravações e clips).
- **Áudio:** saída para a voz do engenheiro e microfone para falar; teste de voz com um clique.
- **Volante e pedais:** deteta o equipamento (todas as marcas) e o botão escolhido para falar.
- **Telemetria do jogo:** porta UDP livre (20777 por defeito), firewall do Windows, e **se o jogo está mesmo a enviar dados** — se não, mostra o passo a passo para ligar a telemetria UDP no menu do jogo.
- **Rede:** ligação à cloud (para debrief, setups e clips); sem internet, a app continua a funcionar só com o engenheiro local.
- Se algo estiver vermelho, a app diz o que não vai funcionar e **desliga essa parte** em vez de arriscar encravar durante o jogo.

### 4.30 Relatórios de erros para o Super Admin (decidido)
- Se a app **encravar, fechar sozinha ou der um erro**, envia um relatório para o servidor e ele aparece no **Super Admin → Erros**, agrupado por erro, versão da app, Windows e placa gráfica (para ver logo se é um problema de um tipo de hardware).
- O relatório leva: versão da app, Windows, hardware (placa gráfica, driver, processador, memória), o resultado da verificação do sistema (4.29), o jogo e o passo onde falhou, e o registo técnico dos últimos minutos.
- **Não leva dados pessoais** (nome, e-mail, morada) nem conversas do rádio; cada relatório tem só um identificador anónimo do PC. Na app há uma opção para desligar o envio automático (fica ligada por defeito) e para ver o que foi enviado.
- **Botão "Reportar problema"** na app e no site: o piloto descreve o que aconteceu e junta o relatório técnico com um clique. Aparece no mesmo sítio do Super Admin, com resposta por e-mail.
- No Super Admin: lista de erros com quantos pilotos afetou, alerta por e-mail quando aparece um erro novo ou quando uma versão nova tem muitos erros (para parar essa atualização).
- Guardado no nosso próprio servidor (Supabase), sem serviços pagos de terceiros; apagado ao fim de 90 dias.
- **Registos (logs) leves, para não pesar a app (decidido):**
  - Por defeito só se registam **eventos e erros** (arranque, jogo ligado, sessão, volta fechada, avisos, erros) — **nunca um registo por pacote** de telemetria.
  - Ficam numa **memória circular** pequena (os últimos ~10 minutos, ≈ 200 KB): o mais antigo sai quando entra o novo. Só vão para o disco quando há erro, e o ficheiro em disco tem no máximo 1 MB × 3 (roda sozinho).
  - Escrever um registo custa microssegundos e é feito fora do caminho da telemetria e da voz.
  - **Modo diagnóstico** (desligado por defeito): o piloto liga-o se o suporte pedir, regista mais detalhe durante uma sessão e desliga-se sozinho a seguir.
  - Os relatórios enviados vão comprimidos (poucas dezenas de KB).

### 4.31 Cada país com o seu engenheiro (decidido)
- O engenheiro fala como um engenheiro **do país do piloto**, não como uma tradução: PT-PT ("tu", "travar", "corretor"), PT-BR ("você", "frear", "zebra"), ES de Espanha ("tú", "frenar", "pianos", "coche") e EN britânico ("brake", "kerbs", "box box").
- Cada língua tem o seu catálogo de frases escrito de raiz, com um glossário de corrida por país (`docs/localizacao/glossario-corrida.md`), e a sua voz gravada (biblioteca de frases, Gemini TTS via MuAPI).
- Vale também para o site, o painel, os e-mails e os anúncios.

### 4.32 Línguas: preparado para adicionar mais (decidido)
- **Línguas de arranque:** PT-PT, PT-BR, ES-ES e EN-GB. Cada uma tem o seu progresso (glossário, textos da app e do site, frases do engenheiro, voz gravada, revisão por um nativo) visível no painel de progresso em percentagem.
- **Adicionar uma língua nova sem mexer no código:** um registo de línguas (`agent/voice/locales.yaml` + o equivalente no site) com código (ex.: `fr-FR`), nome, voz escolhida, estado (em preparação / beta / ativa) e língua de reserva. Para uma língua nova basta: glossário do país → catálogo de frases → gerar a voz com o script → textos do site/app → revisão por um nativo → ativar no Super Admin.
- **Reserva:** se faltar uma frase numa língua, usa a voz gerada na hora (com o atraso que isso tem) e regista a falta para a gravar; nunca troca de língua a meio.
- **Regra da voz (decidido pelo Diogo, 20/12/2026):**
  - **Tempo real = frases gravadas, sem latência.** Tudo o que o engenheiro diz com o carro em pista (conselhos de curva, travagens, avisos, bandeiras, pneus, energia, pausa por cansaço, respostas rápidas ao botão) usa **só pedaços já gravados** da biblioteca de cada língua. Uma frase de tempo real nova só entra quando estiver gravada nas 4 línguas.
    - **Mudou por decisão do Diogo (26/12/2026), ainda por construir:** em corrida o engenheiro pode usar tanto as frases gravadas como a voz gerada na hora; as gravadas servem para poupar. Os avisos de segurança (carro ao lado, bandeiras) continuam só com frases gravadas, para nunca esperarem pela internet. Até isto estar feito e testado, a app continua a dizer em pista só o que está gravado.
  - **Tudo o resto = ElevenLabs.** Conversa normal (perguntas e respostas fora da pista), debrief, briefing antes de sair, **resumo do fim da sessão** e qualquer texto livre usam a voz da ElevenLabs na voz do país, através do nosso servidor (regras abaixo). Aqui uns segundos de espera não fazem mal.
  - A voz do Windows fica só como reserva sem internet.
  - **Por plano (decidido pelo Diogo, 20/12/2026):** o **plano grátis** só tem as frases gravadas (e a voz do Windows para o que não estiver gravado); a ElevenLabs é **só dos planos pagos**. No **Pro** e no **Equipa** (cada membro, também os lugares da equipa), **10 000 caracteres por dia por piloto** — chega para quem joga todos os dias (estimativa: ≈ 6 000–9 000 por dia com resumos, briefings, perguntas e debrief). **Por rever (24/12/2026):** para a voz não trocar os algarismos, os números passam a ir por palavras, e o que conta é esse texto (é o que a ElevenLabs cobra): medido, um resumo da sessão conta ≈ 1,5 vezes o que se vê no ecrã e uma resposta do debrief cheia de números ≈ 2 a 2,6 vezes. A estimativa de cima foi feita com o texto do ecrã. Falta o Diogo decidir se o limite sobe ou se os planos dizem que conta o texto falado. Teto de custo para todos: 300 000 caracteres por hora (proposta, a afinar no beta). No Equipa só contam os primeiros `lugares` membros (por ordem de entrada); quando houver convites, a função de convite tem de respeitar os lugares e o número de equipas por dono.
- **Voz gerada na hora com a ElevenLabs (decidido, 19/12/2026):** as vozes do Windows muitas vezes não existem na língua do piloto (PT-PT sobretudo). A voz gerada na hora passa a ser a ElevenLabs, numa voz do país, **sempre através do nosso servidor** (função da Vercel): a chave da ElevenLabs fica só no servidor, nunca na app; o servidor só aceita pilotos com sessão iniciada, limita pedidos por piloto e guarda em cache as frases já geradas (a mesma frase não se paga duas vezes). A voz do Windows fica como reserva sem internet. Os pedaços em falta registados pela app são gravados na biblioteca (tarefa semanal), para a voz gerada na hora ser rara.
- A lista de países onde é possível registar (4.21) é independente das línguas: uma língua nova não abre países novos sozinha.
- **Pedir uma língua nova (decidido):** no painel do piloto há "Pedir uma língua": escolhe a língua e o país (ex.: francês de França, italiano) e pode deixar um comentário. Cada piloto vota uma vez por língua.
  - No **Super Admin → Línguas pedidas**: lista ordenada por número de pedidos, com o país de quem pede e o plano (grátis/pago), para decidir a próxima língua a preparar.
  - Quando uma língua pedida fica em beta ou ativa, quem a pediu recebe um aviso (e pode ser convidado a testar e a rever as frases, como nativo).

### 4.33 Página pública "O que já temos" (progresso para o público, decidido)
- Página no site (`lapsmate.com/progresso`, nas 4 línguas), **simples e sem termos técnicos**, para quem visita ver o que já funciona e o que vem aí.
- Mostra em três colunas: **Já disponível**, **Em preparação** e **A seguir**. Exemplos:
  - **Jogos:** F1 25 (com o 2026 Season Pack) → disponível; iRacing → a seguir; ACC, Le Mans Ultimate → mais tarde.
  - **Línguas:** português de Portugal, português do Brasil, espanhol, inglês (com o estado de cada uma) + botão "Pedir uma língua" (4.32).
  - **O engenheiro:** voz ao vivo, travagens pelas placas, volta ideal, chuva e calor, debrief, setup com IA, campeonatos…
- **Sem datas prometidas** (só "em preparação" / "a seguir") e sem números de clientes inventados.
- Alimentada pelos mesmos dados do painel de progresso interno, mas o Super Admin escolhe o que aparece e com que texto (o interno tem pormenores técnicos que não vão para o público).
- Ligada a partir do site de vendas ("Vê o que já temos e o que vem aí") e boa para SEO e para anúncios ("compatível com F1® 25").
- **Separado por parte do produto (decidido):** filtro no topo — **App para Windows**, **Engenheiro** (o motor que decide o que dizer), **Cloud e painel** (site da conta, análise, setups), **Site** e **Línguas e vozes** — cada uma com o seu estado (ex.: "App para Windows: versão 0.3, beta fechada").
- **Histórico de atualizações ("Novidades"):** lista por data, do mais recente para o mais antigo, com a versão, a parte do produto e 1–3 frases simples do que mudou para o piloto (ex.: "Engenheiro 0.5 — agora diz-te onde travar pelas placas da pista"). Também aparece dentro da app quando ela se atualiza (4.28) e pode ter RSS.
- **De onde vem:** cada pull request juntado ao `main` acrescenta uma linha em `CHANGELOG.md` (por parte do produto, em linguagem técnica) e uma frase simples para o público em `docs/novidades/<data>.md`; o Super Admin aprova o texto público antes de aparecer.

### 4.34 Flashbacks invisíveis (decidido)
- Quando o piloto usa um flashback no jogo, a sessão fica **como se tivesse sido feita sem flashback**: as voltas, os gráficos, o mapa, o histórico, a transcrição do rádio e os clips só guardam o que ficou depois de voltar atrás; o que foi "desfeito" é apagado.
- O engenheiro não comenta o flashback e não dá conselhos sobre o que foi desfeito (o árbitro limpa a fila; o treinador volta à curva certa).
- Internamente fica só um contador por volta (nunca mostrado), para as regras de competição: classificações e campeonatos podem não aceitar voltas com flashback.

### 4.35 Ligar a app à conta com um código (decidido pelo Claude, 20/12 — o Diogo pode mudar)
- A app **nunca pede a palavra-passe**. Mostra um código curto (ex.: `K7QX-3MPA`, sem letras que se confundem) e abre o site; o piloto, com sessão iniciada (e-mail, Google ou 2FA), escreve o código e confirma. A app recebe uma sessão dessa conta.
- O código vale **10 minutos** e serve **uma só vez**; a app pergunta no máximo a cada 5 s; cada piloto tem **10 tentativas por hora** (contra adivinhar códigos). O código secreto da app nunca chega à base de dados em claro (só o SHA-256).
- **Contra enganos** (alguém manda ao piloto um código da app *dele*): antes de confirmar, o site mostra **quando e de que país** veio o pedido e a versão da app, e diz claramente "Vais ligar um PC à tua conta — só confirma se este código está a aparecer agora na TUA app LapsMate". O código escreve-se à mão (nunca vem pré-preenchido num link). Quem tem 2FA tem de o ter usado nessa sessão. A conta mostra a lista de **PCs ligados com "Desligar"** (apaga a sessão desse PC). Falta: e-mail "novo PC ligado" (quando houver serviço de e-mail).
- Limites na base de dados (todas as instâncias), por IP só em hash: 10 pedidos/hora e 3 por usar por IP; 1 pergunta a cada 4 s por ligação; 10 tentativas/hora por piloto.
- A sessão da app guarda-se no Windows (Gestor de Credenciais), nunca num ficheiro de texto.
- Parte 1 (servidor) feita: tabelas `app_links` e `app_dispositivos`, funções `criar_ligacao`, `ver_ligacao`, `confirmar_ligacao`, `levantar_ligacao` → `entregar_ligacao` (duas fases: uma falha a criar a sessão não gasta a ligação), `desligar_dispositivo`, e a função `ligar-app`. Falta: página `/ligar` e lista de PCs no site; o lado da app.
- **Site:** entrar com link por e-mail (sem palavra-passe; a mesma resposta exista a conta ou não; o link só se troca por sessão ao carregar em "Continuar"); cookies da sessão só no servidor (HttpOnly, Secure). Quem tem 2FA (app de autenticação, TOTP) faz a verificação em `/entrar/2fa` antes de ligar um PC (a base de dados exige `aal2`); a confirmar no primeiro deploy com uma conta de teste.
- **Bloqueia o lançamento (confirmar no primeiro deploy, com uma função de teste que regista os cabeçalhos):** de onde vem o IP do cliente (`cf-connecting-ip` ou o último do `x-forwarded-for`) — se for o IP do gateway, todos partilham o mesmo limite; a criação da sessão (link mágico do admin) com contas com 2FA e com recuperação de palavra-passe em curso; subir o limite de verificações do Auth (todas saem do servidor); se o `postgres` pode apagar `auth.sessions`; segredo `IP_HASH_SECRET` (aleatório) nas funções.

### 4.36 Pista e carro das sessões na cloud (decidido pelo Claude, 20/12 — o Diogo pode mudar)
- A app envia a pista como `pista:<id do jogo>` (ex.: `pista:5`; `pista:?` se o jogo não a disser) e o carro como o id do jogo quando houver (hoje `f1`). **Nunca nomes inventados:** os nomes atribuem-se na cloud a partir da tabela oficial de cada jogo, depois de confirmada (EA para o F1 25, iRacing).
- O site mostra "F1 25 · pista n.º 5" até haver nome confirmado. A data das sessões no site é a hora a que chegaram à cloud (a hora real da sessão fica para quando a app a enviar).

## 5. Regras e regulamentos

Duas camadas; vale a mais restritiva:
1. **Regulamento real** (FIA F1, FIA WEC, SRO GT3…).
2. **Regras do jogo/servidor/liga** (opção de parc fermé do F1 da EA, séries "fixed" do iRacing, regras de liga).

Guardadas como dados (`rules/<categoria>/<ano>.yaml`, `rules/games/<jogo>.yaml`) com fonte oficial e artigo. Pesquisa e fontes:
- [`docs/pesquisa/regulamentos.md`](pesquisa/regulamentos.md) — F1, WEC, GT3 e regras dos jogos.
- [`docs/pesquisa/documentos-fia-por-gp.md`](pesquisa/documentos-fia-por-gp.md) — documentos de cada fim de semana (limites de pista por curva, boxes, asa móvel).
- [`docs/pesquisa/dados-das-equipas.md`](pesquisa/dados-das-equipas.md) — dados e análises dos engenheiros profissionais.
- [`docs/pesquisa/jogos-e-concorrencia.md`](pesquisa/jogos-e-concorrencia.md) — todos os jogos, concorrentes e ideias.
- [`docs/pesquisa/comparacao-concorrentes.md`](pesquisa/comparacao-concorrentes.md) — o que fazemos melhor e pior.

Resumo (fontes oficiais no ficheiro de pesquisa):
- **F1 real (FIA 2026, B3.5 + Apêndice B2):** parc fermé desde a saída das boxes na Q (e na SQ) até à partida. Permitido: flaps da asa dianteira, pressões/troca de rodas, combustível, manutenção de travões, arrefecimento só com mudança climática. Nova regra "Rain Hazard" (B1.5.11). Fim de semana Sprint: setup livre entre a Sprint e a Q.
- **Jogos F1 da EA:** a telemetria indica se o parc fermé está ligado (`m_parcFermeRules`). A lista exata do que o jogo deixa editar não está documentada oficialmente — testar no jogo.
- **WEC 2026 (Art. 10.2.3):** parc fermé após qualificação/Hyperpole até o Race Control o levantar; depois o setup pode mudar. Mínimos de pressão e camber por prova (TPMS), limites de pneus por duração.
- **GT3 / GTWC Europe 2026 (Art. 43.4):** parc fermé no máximo 1 h; sem congelamento de setup. O pneu da qualificação de cada piloto é o do seu stint de corrida.
- **ACC:** sem parc fermé no jogo; paragens e pneus definidos no `eventRules.json` do servidor.
- **iRacing:** séries "fixed" vs "open"; regras de compostos e limites de pneus por série.

### 5.1 Regras de cada pista e fim de semana
- Um YAML por pista e época (`rules/f1/<ano>/<pista>.yaml`): limites de pista por curva e consequência, velocidade nas boxes, zonas de asa móvel, linhas do Safety Car, alterações ao circuito, pneus (compostos, pressões mínimas, camber), e `game_mapping` (distância de cada curva na volta de cada jogo).
- **Limites de pista como na F1 real:** o engenheiro avisa mesmo que o jogo não apague a volta ("na T16 a saída conta — perdes esta volta e a seguinte"; "imagina que ali há um muro"). Linhas brancas são pista, zebras não (B1.8.6).
- Três camadas: regra real (FIA) · regra do jogo · histórico (curvas com mais voltas apagadas na F1 real, via OpenF1) → "zonas de risco" no mapa.
- Atualização por job semanal que deteta documentos novos da FIA e abre PR para revisão humana. Nunca copiar PDFs/mapas da FIA (direitos de autor) — só factos nossos + link.

## 5A. Dados e análises (do mais simples ao avançado)
**Primeira versão (os 3 jogos):** mapa da pista colorido pela diferença de tempo; relatório por curva (ponto de travagem, velocidade mínima, quando aceleras, tempo sem pedais, mudança); velocidade e diferença vs referência; volta ideal com os teus melhores troços; consistência; combustível por volta; pneus explicados.
**Depois:** aderência usada (g‑g), sub/sobreviragem, degradação corrigida pelo combustível, undercut, suspensão/plataforma, ERS/DRS, comparação entre pilotos, evolução da pista.
**Regras:** tudo indexado pela distância; matriz de capacidades por jogo (ex.: F1 25 só dá o pedal do travão, não a pressão; temperaturas dos pneus diferem) — a UI e a IA só usam o que o jogo dá.
**Apresentação:** como um debrief real — poucas mensagens, uma curva de cada vez, primeiro "onde perdes", depois "porquê", gráficos só em "ver detalhe".

## 6C. Funcionalidades de maior impacto
1. **Briefing antes de cada sessão (rádio, ~1 min):** as 3 curvas-chave para hoje, limites de pista do fim de semana, tempo e evolução da pista, objetivo da sessão (alvo adaptável). Também em texto no ecrã ao vivo. Faz o piloto sentir-se numa equipa.
2. **Treinos guiados:** em vez de só analisar, o engenheiro propõe exercícios ("5 voltas só a pensar na travagem da T1", "stint de 10 voltas a poupar o traseiro esquerdo"), mede e marca quando a skill está dominada. Planos de treino por nível (iniciante → profissional) e para pilotos reais (preparar um fim de semana, recuperar a forma).
3. **Perfil de estilo de condução:** a app aprende como conduzes (travagem agressiva ou progressiva, curvas em V ou U, uso do acelerador, consistência, gestão de pneus) e adapta os conselhos, a volta-alvo e o setup ao teu estilo. Mostrado num perfil simples, que evolui com o tempo.
4. **Cartões para partilhar nas redes sociais:** imagem pronta para Instagram/TikTok/Facebook/WhatsApp (formatos 4:5 e 9:16) com o feito ("−1,2 s em Monza esta semana", nova melhor volta, skill dominada, subida de nível), o mapa da pista com o troço onde ganhou, e o nosso nome + link de convite com código do piloto.
   - **Publicidade gratuita:** cada partilha leva ao site com UTM próprio; o convite dá benefício aos dois (ex.: dias de Pro grátis) — programa de indicação.
   - Gerado na cloud (imagem) ou no PC; sem dados privados; o piloto escolhe o que aparece.
   - Mesma identidade visual do produto, nas 4 línguas.
5. **Ajuda com o equipamento:** assistentes para calibrar pedais (zona morta, curva do travão), força do force feedback (deteção de "clipping"), campo de visão correto e posição do banco/volante — quem começa perde muito tempo aqui.

## 6D. Programa de treinos livres (o piloto aprende e a IA aprende o piloto)
Como numa equipa real (e na mecânica de "programas de treino" de alguns jogos), o engenheiro pede tarefas concretas nos treinos livres. Cada tarefa tem **dois objetivos**: o piloto evolui e a IA recolhe dados para conhecer o piloto e o carro.

| Programa | O que o piloto faz | O que a IA aprende |
|---|---|---|
| **Reconhecimento da pista** | 3 voltas tranquilas seguindo os pontos de travagem sugeridos | Traçado real, referências, linha base de velocidade |
| **Calibração da travagem** | Travar progressivamente mais tarde numa curva (marcadores 150 → 100 m) | Até onde o piloto consegue travar com confiança; estilo de travagem (agressiva/progressiva, trail braking) |
| **Consistência** | 5 voltas seguidas dentro de ±0,3 s | Variação natural do piloto; quão realista é o alvo |
| **Volta de qualificação** | Pouco combustível, pneus novos, volta no limite | Ritmo máximo atual → volta-alvo adaptável |
| **Simulação de corrida** | Stint longo com combustível de corrida | Degradação dos pneus com o estilo dele; consumo; ritmo de corrida |
| **Gestão de pneus/combustível** | Stint a poupar o pneu mais quente ou com lift-and-coast | Quanto o piloto consegue controlar temperatura e consumo |
| **Teste de setup A/B** | 3 voltas com uma mudança (ex.: +1 asa da frente) e 3 sem | O efeito real dessa mudança neste piloto → o que dá para tirar mais ou menos do carro |
| **Limites de pista** | Volta "limpa" sem tocar além da linha branca nas curvas de risco | Onde o piloto tende a sair; avisos ajustados |
| **Chuva / pista a evoluir** (quando existir) | Voltas em molhado ou com borracha a subir | Adaptação a pouca aderência |

- **Pontos de evolução e níveis:** cada programa cumprido dá pontos e desbloqueia o próximo; o resultado alimenta o perfil de estilo (§6C.3) e o nível do piloto (§4.6).
- **Adaptativo:** o engenheiro escolhe os programas conforme o nível, o objetivo (qualificação ou corrida), o tempo disponível e o que ainda não sabe do piloto ("ainda não te vi em stint longo").
- **Setup:** os testes A/B são a base das sugestões de setup — a IA só recomenda o que viu funcionar com este piloto, dentro das regras da sessão.
- Briefing no início ("hoje: calibração da travagem e uma simulação de corrida") e resumo no fim, por voz e no painel.
- **Como ficou feito no site (decidido pelo Claude, 20/12 — o Diogo pode mudar):**
  - **Onde:** página "Treino" (módulo Sessões), com o estado de cada programa, o que ficou medido e o próximo sugerido. O engenheiro do debrief conhece-os e sugere-os pelo nome.
  - **Só conta o medido:** uma volta conta se for válida, com o tempo oficial e medida por inteiro (microssetores que somam o tempo); as voltas de boxes não contam.
  - **Critérios:**
    - **Reconhecimento:** 3 voltas.
    - **Limites de pista:** 5 seguidas.
    - **Consistência:** 5 seguidas, cada uma a menos de 0,3 s da média delas.
    - **Volta de qualificação:** a melhor a menos de 0,3 s da volta ideal da sessão, com 3 voltas ou mais.
    - **Simulação de corrida:** 10 seguidas, pelo menos 8 que contam.
    - **Pneus e combustível (#335):** 5 seguidas a gastar menos do que as outras da sessão, sem perder mais de 1 s por volta.
    - **Calibração da travagem (21/12):** numa curva, 5 seguidas a travar ≥1 m mais tarde em cada volta, ≥10 m no total (pontos de travagem por curva). Não mede a pressão no pedal nem "até onde trava com confiança".
    - **Setup A/B (21/12):** dois setups na mesma sessão, ≥3 voltas que contam com cada um, a diferirem num só item. Mede que o teste se fez; qual foi melhor fica para o 3.10.
    - **Chuva (21/12):** 5 seguidas em molhado (pneus intermédios ou de chuva, ou sessão que começou com chuva; a app só envia a condição do início).
    - Travagem, setup A/B e chuva medem-se só na base de dados (migração `20261220031000`) e só se sugerem a quem tem esses dados (pontos de travagem, setup; a chuva só com consumo medido, hoje só no F1 25). A travagem exige sair do ruído dessa curva na sessão (ver a migração).
  - **Briefing de pista com o programa do dia:** feito (frase gravada por programa).
  - **Ainda não:**
    - pontos e ligação à licença;
    - guardar a conclusão numa tabela própria (hoje calcula-se sobre as últimas 100 sessões com voltas).

## 6. Funcionalidades por fase

### Fase 0 — Fundações (agora)
- Plano, skills do projeto, maquetes, licença, estrutura do repositório.

### Fase 1 — MVP do agente (F1 25)
- Parser UDP F1 25 com testes por fixtures; deteção de sessão e parc fermé.
- Motor de regras: travagem e velocidade mínima por curva vs melhor volta.
- Voz local (Piper) + push-to-talk via UDP Action.
- UI Tauri: estado do jogo, modo, recursos, rádio (ver maqueta "App Windows").
- Medição de desempenho (CPU/RAM/FPS) — critério de saída da fase.

### Fase 2 — Cloud e painel
- Supabase (Auth, tabelas, RLS, Storage), envio de voltas comprimidas.
- Painel: análise da sessão, voltas, perdas por curva, pneus (maqueta "Web — análise").
- Medir custos reais por utilizador.

### Fase 3 — Engenheiro de setup com IA
- Regras em YAML + validação no servidor.
- Página de setup qualificação → corrida (maqueta "Web — setup").
- Perguntas por voz ao engenheiro (STT local → cloud → TTS).

### Fase 4 — Venda
- Pagamentos, planos, limites; site público com prints reais (maqueta "Site").
- Termos, privacidade (RGPD), aviso de não afiliação.

### Fase 5 — Mais jogos
- **iRacing** primeiro; depois ACC, Le Mans Ultimate, Assetto Corsa EVO, rFactor 2, AMS2, RaceRoom, Assetto Corsa (memória partilhada).
- Consolas pela rede local: Forza Motorsport (Data Out oficial), Project Motor Racing; GT7 só com cautela (protocolo não oficial).
- Leitor em Rust com 4 tipos de fonte: memória partilhada · UDP passivo · UDP com handshake/cifra · ficheiros (MoTeC .ld, iRacing .ibt).
- Regra de ouro: só ler memória partilhada/UDP publicados pelo jogo; nunca ler a memória do processo nem injetar código (anti-cheat).

## 6A. Concorrência e diferenciação
- **CrewChief** (grátis, open source): spotter/engenheiro por voz, sem coaching nem IA — padrão mínimo a igualar.
- **trophi.ai**: coach de voz ao vivo — concorrente mais direto; sem setup validado, sem limites de pista, sem estratégia.
- **Track Titan, Coach Dave Delta, Garage 61, VRS**: análise pós-sessão e setups; sem regras reais.
- **O nosso diferencial:** regras reais (parc fermé, limites de pista por curva) + voz ao vivo em PT-PT + análise simples para iniciantes + volta-alvo adaptativa ao piloto + setup validado.

Backlog de ideias (ver pesquisa): spotter completo; progressão e "lição da semana"; ligas privadas entre amigos; biblioteca de pistas; consolas; importação MoTeC e track days reais; VR só com voz.

## 6B. Melhorias antes de vender
1. Perfil e nível do piloto + volta-alvo adaptativa (§4.6).
2. Mapa real da pista (§4.7).
3. Confirmar a especificação oficial do F1 25 (descarregar do fórum da EA) e os campos não confirmados.
4. Ler os termos de uso do iRacing e da EA sobre apps comerciais.
5. Testar a voz em PT-PT: Piper vs ElevenLabs vs Azure (qualidade, atraso, custo) — ver `docs/pesquisa/vozes.md`; proposta: biblioteca de frases gravada + Azure para frases livres + Piper offline.
6. Grupo de pilotos de teste (iniciantes e rápidos) com métricas: décimas ganhas por semana, "a dica ajudou/atrapalhou".
7. Privacidade (RGPD): Termos e Política de Privacidade aceites no registo (sem pop-ups extra), exportar/apagar dados — ver `docs/legal/privacidade.md`.
8. Ecrã ao vivo no segundo monitor (§4.5).

## 7. Modelo de negócio e licença

| | Grátis | Pro (mensal/anual) | Equipa |
|---|---|---|---|
| Para quem | Experimentar | Piloto individual | Equipas de liga/online, pilotos reais com engenheiro/treinador |
| Jogos | 1 jogo | Todos | Todos |
| Voz ao vivo | Avisos básicos (regras locais) | Engenheiro completo + perguntas por voz | Igual ao Pro, para cada piloto |
| Ecrã ao vivo (localhost) | Sim | Sim | Sim |
| Análise | Mapa com onde perdes, volta ideal; histórico curto (ex.: 7 dias) | Microsetores, volta-alvo adaptável, equipa virtual, histórico ilimitado | Tudo do Pro + comparação entre colegas |
| Setup | — | IA dentro das regras | + setups partilhados na equipa |
| Pilotos | 1 | 1 | **3 incluídos** (dois carros de F1 + reserva, ou um carro de WEC); lugares extra pagos à parte |
| Extra | — | — | Feedback dos colegas, estratégia de stints e trocas de piloto, conta de treinador |

### 7.1 Plano Equipa: aprender com os colegas
- **Primeira versão (passo 4.4, decidido pelo Claude a 20/12/2026 — o Diogo pode mudar):** quem tem o plano Equipa ativo cria **uma** equipa com **3 lugares** (ele e mais dois). Convida com **links de uso único que duram 7 dias** (no máximo 10 por usar); quem abre o link vê o nome da equipa e do dono e confirma. O dono remove membros e apaga a equipa; os membros saem. Só os primeiros 3 membros atuais (por ordem de entrada) têm as funções pagas. Os colegas veem-se só pelo nome público. A compra do Equipa faz-se em O meu plano (Stripe). Ficam para depois: lugares extra pagos, mudar o dono, passar do Pro ao Equipa sem cancelar.
- **Feedback dos colegas, também por voz:** "O teu colega na volta 7 fez a T1 travando 10 m mais tarde e ganhou 0,15 s — experimenta." Por microsetor e por curva, nos dois sentidos (quem está mais rápido em cada troço ensina o outro).
- **Comparação direta** no painel: sobrepor voltas de colegas na mesma pista, carro e condições.
- **Setups partilhados** dentro da equipa, sempre validados pelas regras da sessão (parc fermé, setup fixo, BoP) antes de serem sugeridos.
- **Estratégia de equipa:** stints, trocas de piloto (WEC/endurance), quem para quando.
- **Privacidade:** cada piloto escolhe o que partilha; o administrador da equipa gere os lugares e a subscrição.

- **Licença (decidida): FSL-1.1-ALv2 (Functional Source License)** — ver `LICENSE.md`. Qualquer pessoa pode ver, copiar, alterar e melhorar o código e usá-lo para si, mas **não pode usá-lo num produto ou serviço comercial que concorra com o nosso**. Cada versão passa automaticamente a Apache 2.0 dois anos depois. Juntamente com a **marca registada** (nome e logótipo só nossos), impede que alguém ponha isto online e ganhe dinheiro com o nosso trabalho. Nota: é "fair source" / código disponível, não "open source" no sentido da OSI — dizer assim no site e no README.

## 7A. Línguas (desde o lançamento)
- **PT-PT** (base), **PT-BR**, **espanhol** e **inglês** — no site, no painel, na app e na voz do engenheiro.
- Textos em ficheiros de tradução (i18n), nunca no código; PT-BR revisto por um brasileiro (vocabulário de corrida muda: "frear" vs "travar", "zebra", "box").
- Voz: uma voz por língua/variante (PT-PT e PT-BR soam diferentes); testar qualidade e atraso de cada uma.
- Site com URLs por língua (`/pt`, `/br`, `/es`, `/en`) e `hreflang`, para SEO e para anúncios por país.

## 7B. Site público e tráfego pago (Facebook, Instagram, Google)
O site é uma **página de vendas**: o objetivo principal é converter.
- **Telemóvel primeiro:** a maioria do tráfego do Facebook/Instagram vem do telemóvel, mas a app é para Windows → no telemóvel o botão principal é "Enviar link para o meu PC" (captura o email) e há 7 dias de Pro grátis.
- **Estrutura:** promessa clara + botão acima da dobra; vídeo real de 45 s; prova (números reais, testemunhos de pilotos beta — nunca inventados); "sozinho vs com engenheiro"; níveis; preços com teste grátis; perguntas (FPS, ban, línguas, cancelar); botão final; botão fixo no telemóvel.
- **Páginas por campanha:** uma variante por jogo e por língua (`/f1`, `/iracing`, `/acc`), com o título e o vídeo desse jogo — anúncio e página têm de dizer o mesmo.
- **Medição:** Meta Pixel + Conversions API, Google Ads + GA4, UTMs; eventos: visita, clique em descarregar, email, conta criada, início do teste, subscrição.
- **RGPD:** banner de consentimento de cookies antes de qualquer pixel (Consent Mode v2 do Google); política de privacidade e cookies.
- **Velocidade:** página estática na Vercel, imagens/vídeo otimizados, boa nota nos Core Web Vitals (o custo por clique desce).
- **Regras dos anúncios:** não usar "F1", logótipos da EA/FIA ou imagens do jogo como se fossem nossas nos anúncios; promessas de resultados só com dados medidos.
- **Testes A/B** de título, vídeo e oferta assim que houver tráfego.

## 7C. Pilotos reais e uso profissional
O simulador também é uma ferramenta de treino para quem corre na vida real:
- **Preparar fins de semana:** aprender a pista e os pontos de travagem antes de lá ir; regras e limites de pista do evento real.
- **Manter e recuperar a forma:** fora de época, depois de uma lesão ou de uma paragem — sessões guiadas com objetivos e evolução registada.
- **Desenvolver skills específicas:** trail braking, consistência, gestão de pneus, chuva, arranques; planos de treino por nível.
- **Comparar sim e real:** importar dados de track days/corridas (MoTeC, AiM, ficheiros CSV) e comparar com o simulador na mesma pista.
- **Treinadores e equipas:** conta de treinador para acompanhar vários pilotos, partilhar voltas de referência e notas (plano futuro, preço próprio).
- Usar também informação de fóruns e da comunidade quando reflete a realidade, sempre marcada com a fonte e confirmada com dados ou testes.

## 7D. Programa de convites (código de afiliado)
Cada utilizador tem um **código/link próprio** (aparece nos cartões de partilha e no QR). Quem partilha é recompensado quando outros pilotos **pagam** com o seu código.
- **Regra base (proposta):** **1 € de desconto por cada piloto convidado que pague** — 5 pilotos = 5 €, 10 pilotos = 10 €. O desconto é aplicado na fatura seguinte de quem convidou; pode chegar a pôr a subscrição a 0 € (limite: o valor da subscrição).
- **Quem é convidado** também ganha algo (ex.: [N] dias de Pro grátis ou [X]% no 1.º mês) — aumenta a conversão.
- **Só conta pagamento real:** a recompensa só é atribuída depois de passar o período de reembolso/direito de livre resolução (14 dias na UE) e se o convidado continuar a pagar.
- **Anti-abuso:** não contar contas do próprio (mesmo cartão, dispositivo ou email), limite mensal de recompensas, revisão manual de picos.
- **Painel "Os meus convites":** link, QR, cartões prontos, quantos se registaram, quantos pagam, desconto acumulado.
- **Implementação:** créditos no saldo do cliente / cupões (Stripe) ou o programa de afiliados do Merchant of Record (Lemon Squeezy e Paddle têm), decidido com a escolha de pagamentos (§12). UTM e código guardados desde o 1.º clique.
- **Tudo configurável no Super Admin (§7E):** valor por convidado, uma vez ou mensal, escalões, limites. Por defeito: 1 € por convidado que pague.
- **Primeira versão (passo 4.3, decidido pelo Claude a 20/12/2026 — o Diogo pode mudar):** cada piloto tem um código de 10 caracteres e o link `/<língua>/registo/<código>` (com UTM `utm_source=convite`). **Sem cookies:** o código segue no caminho até a conta estar criada; se a pessoa sair do link, o convite perde-se (evita pedir consentimento para um cookie de convite). Só conta nas primeiras 24 h da conta e uma vez; nunca o próprio. Quem convida vê só **quantos** criaram conta, nunca quem. Página "Convites" (módulo Licença) com o link, a contagem e o cartão da licença para descarregar em 4:5 e 9:16 com o link de convite. **Ainda sem recompensas** (dependem dos pagamentos) nem QR; os cartões de feitos (nova melhor volta, −1,2 s em Monza) ficam para depois.
- **Em aberto (decidir no Super Admin):** uma vez ou **todos os meses** enquanto o convidado pagar? Escalões (ex.: a partir de 20 convidados, Pro grátis para sempre)? Programa para criadores de conteúdo (comissão em dinheiro, com contrato).

## 7D-bis. Pagamentos — primeira versão (passo 4.1, decidido pelo Claude a 20/12/2026 — o Diogo pode mudar)
- **Stripe Checkout + portal do cliente**, chamados por duas funções do Supabase (`pagamentos` e `stripe-webhook`). As chaves ficam só nos segredos das funções; a Vercel não tem nenhuma.
- **Modo da chave:** aceita chave de teste ou real (desde 22/12/2026). Só se aplicam eventos do mesmo modo da chave; com chave de teste só um Super Admin compra.
- **O plano só muda pelo webhook** (assinatura verificada; a subscrição volta a ler-se ao Stripe em cada evento; o evento e a mudança gravam-se na mesma transação, por isso repetir o evento não muda nada; uma leitura mais antiga não sobrepõe uma mais nova).
- **Só se vende onde a loja está aberta** (países abertos no Super Admin): o pagamento só abre com a morada num desses países; se a morada de faturação no Stripe for de fora, a subscrição é cancelada de imediato e fica uma anomalia para o reembolso manual.
- **Casos estranhos não se resolvem sozinhos:** duas subscrições, cliente de outra conta e preço desconhecido ficam em `pagamentos_anomalias`.
- **Pro e Equipa**, mensal e anual (o Equipa com 3 lugares, quantidade 1; lugares extra para depois). Para mudar de plano, cancela-se o atual primeiro (o portal não muda de plano). Preços, teste grátis e período de graça por decidir.

## 7E. Super Admin (back-office na cloud)
Área só para o dono do produto (e quem ele autorizar), para configurar tudo sem mexer no código:
- **Dados da empresa e legal:** nome, NIF, morada, email de contacto e de privacidade, entidade de resolução de litígios, idade mínima, subcontratantes (fornecedores). Estes campos **preenchem automaticamente** os Termos, a Política de Privacidade, a Política de Cookies, o rodapé do site e as faturas, nas 4 línguas; cada alteração gera uma nova versão dos documentos (com data) e, se for importante, aviso aos utilizadores.
- **Pagamentos (Stripe):** chaves, produtos e preços (Grátis/Pro/Equipa, mensal/anual, lugares extra), testes grátis, cupões, reembolsos, **Stripe Tax** para o IVA da UE (regime OSS) e do Brasil.
- **Faturação certificada (Portugal):** ligação a um software certificado pela AT (ex.: InvoiceXpress, Moloni, Vendus — a escolher) para emitir a fatura de cada pagamento automaticamente a partir do webhook do Stripe.
- **Convites/afiliados:** valor por convidado, se é uma vez ou mensal, limites, benefício do convidado, escalões, programa de criadores.
- **Utilizadores e equipas:** pesquisa, planos, lugares, suporte, apagar/exportar dados (RGPD).
- **IA e voz:** fornecedor e modelo por função (tempo real, debrief, setup), limites e custos por utilizador, vozes por língua.
- **Conteúdos:** traduções (PT-PT, PT-BR, ES, EN), textos do site, preços mostrados, avisos legais.
- **Regras:** aprovar as propostas de regras por pista/época vindas do job da FIA antes de ficarem ativas.
- **Marketing:** IDs do Meta Pixel/Conversions API, Google Ads/GA4, banner de cookies, UTMs, testes A/B.
- **Métricas:** utilizadores, conversões, receita, churn, custos de IA, saúde do sistema.
- **Segurança:** papéis (super admin, suporte), 2FA obrigatório, registo de auditoria de cada alteração; chaves e segredos guardados só no servidor (cifrados), nunca no browser.

## 7F. Moeda e conversão
- **Preço base sempre em euros** (empresa em Portugal; recebemos sempre em EUR).
- **Quem paga noutra moeda (Brasil, EUA, …):**
  - **Opção recomendada — Stripe Adaptive Pricing:** o cliente vê e paga na sua moeda, com a taxa de câmbio do momento garantida pelo Stripe durante 24 h; nós recebemos sempre o valor em euros. O Stripe acrescenta 2–4 % de comissão de conversão ao preço do cliente. Só funciona com o Stripe Checkout (não com a API Payment Intents).
  - **Alternativa:** cobrar em euros e o banco do cliente converte (com as taxas do banco dele).
  - Escolha e ativação no Super Admin.
- **Preço aproximado no site** (ex.: "≈ R$ [X]/mês"): taxas de referência do **Banco Central Europeu**, via API gratuita **Frankfurter** (sem chave), guardadas em cache e atualizadas 1×/dia (o BCE publica ~16h CET nos dias úteis). O valor exato é sempre o do checkout.
- No Super Admin: moeda base, ativar/desativar Adaptive Pricing, ver a taxa usada no site e forçar atualização.
- Fontes: [Stripe Adaptive Pricing](https://docs.stripe.com/payments/checkout/localize-prices/adaptive-pricing), [FAQ Stripe](https://support.stripe.com/questions/adaptive-pricing), [Frankfurter](https://www.frankfurter.dev/docs/).

## 8. Custos e preços (a medir antes de fixar)

| Custo | Tipo | Nota |
|---|---|---|
| Vercel | fixo | plano Pro quando houver tráfego (confirmar preço atual) |
| Supabase | fixo | plano Pro quando passar o grátis (confirmar preço atual) |
| LLM | variável | por pedido de setup/pergunta — principal custo por utilizador |
| TTS cloud (ex.: ElevenLabs) | variável, opcional | só para frases pré-gravadas; por defeito voz local grátis |
| Pagamentos | % por transação | Stripe (+ Stripe Tax) ou MoR (Lemon Squeezy/Paddle) com comissão maior mas IVA da UE tratado |
| Assinatura de código Windows | fixo anual | evita avisos do SmartScreen |
| Domínio | fixo anual | |

Preço = custo médio por utilizador Pro × margem, medido na Fase 2. No site fica `[PREÇO]` até lá.

## 9. Marca e aspetos legais
- **Para já só texto** ("compatível com …"), sem logótipos nem capas dos jogos. Contactos de licenciamento e registo de marca: [`docs/legal/marcas-e-licencas.md`](legal/marcas-e-licencas.md).
- Não usar "F1", "Formula 1", logótipos da EA/FIA ou nomes de equipas como marca nossa. Só "compatível com EA SPORTS F1® 25" e aviso de não afiliação.
- RGPD: dados de telemetria são do utilizador; exportar e apagar conta.

## 10. Design
- Fonte da verdade: `docs/marca/BRAND-BOOK.md` (pouca luz azul, nenhum azul; modo claro e escuro escolhidos pelo utilizador; piloto na cor do texto vs referência em cobre; roxo = melhor). Detalhes na skill `design-web` e nas maquetes.

## 11. Skills do projeto (`.claude/skills/`)
`telemetria-f1-udp`, `telemetria-iracing-acc`, `regulamentos-e-parc-ferme`, `engenheiro-de-corrida`, `engenheiro-de-setup`, `supabase-dados`, `pagamentos-subscricoes`, `design-web`, `release-windows`, `equipa-virtual`. Plugin **Superpowers** ativo em `.claude/settings.json`.

## 12. Decisões pendentes
**Decidido:** licença FSL-1.1-ALv2 · Stripe + Stripe Tax + faturação certificada + Super Admin · IA em duas camadas · aprender com todos (anónimo) · voz masculina · PT-PT/PT-BR/ES/EN · euros com Adaptive Pricing · planos Grátis/Pro/Equipa (3 pilotos) · convites configuráveis · aceitação no registo · estilo v3.1.

**Falta definir:**
1. Nome do produto, logótipo e domínio.
2. Empresa que vende (ENI ou Lda), NIF e morada para Termos e faturas; registo de IVA e OSS (UE); impostos no Brasil.
3. Software de faturação (InvoiceXpress, Moloni, Vendus…).
4. Preços, dias de teste grátis, benefício do convidado e convite uma vez vs mensal (depois de medir custos).
5. Fornecedores de IA (rápido e cloud) e voz masculina PT-PT/PT-BR/ES/EN — testar e escolher.
6. ~~Jogos~~ → **1.º EA SPORTS F1® 25 com o 2026 Season Pack** (telemetria no formato UDP do 2026 Season Pack, com o de 2025 como alternativa); **2.º iRacing**; depois ACC e os restantes.
7. Microsetores: 24 iguais ou um por curva/reta.
8. Requisitos e pontos de cada licença (Kart → Elite).
9. Confirmar no jogo o que o F1 25 deixa mudar em parc fermé e descarregar a especificação UDP oficial do F1 25.

## 13. Melhorias ainda não planeadas (ideias)
1. **Assistente de primeira configuração** na app: deteta os jogos instalados e mostra, passo a passo, como ligar a telemetria e associar o botão do volante.
2. **Vídeo sincronizado com a telemetria:** gravar a sessão (ex.: OBS) e, no debrief, ver o vídeo da curva ao mesmo tempo que os dados.
3. **Desafios semanais de volta rápida** por licença (com cartões para partilhar) — retenção e marketing.
4. **Integração com Discord** para equipas e ligas (resultados, setups partilhados, avisos).
5. **Beta fechada** com ~50 pilotos (iniciantes e rápidos) para medir ganhos reais e obter testemunhos verdadeiros para o site.
6. **Modo offline** na app, com sincronização quando houver internet.
7. **Paleta para daltónicos** no site e no ecrã ao vivo.
8. **Métricas do produto** no Super Admin: retenção, décimas ganhas por utilizador, uso por funcionalidade.
