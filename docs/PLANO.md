# LapsMate — Plano do projeto

> Nome: **LapsMate** (marca ainda por verificar e registar). Estado: planeamento (dezembro de 2026).
> Maquetes: canvas "DrivingAI — maquetes da app e da web" (nome antigo do canvas; link no README).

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
| Falar com o engenheiro | Push-to-talk num botão do volante: no F1 via **"UDP Action"** (evento `BUTN`); nos outros jogos lendo o volante diretamente. Nunca o botão de rádio do próprio jogo. |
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

## 4. O engenheiro

### 4.1 Tempo real (local)
- Compara a volta atual com a melhor do piloto e com uma referência, **por distância**.
- Métricas por curva: ponto de travagem, velocidade mínima, ponto de aceleração, delta.
- Fala nas retas, no máximo uma mensagem por setor (exceto alertas críticos). Frases curtas com números.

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
- Contorno real do OpenStreetMap (ODbL — gratuito, atribuição obrigatória no ecrã).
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

### 4.9 Voz à medida do piloto
- **Velocidade da fala** (ex.: 0,8× a 1,5×), **volume** (independente do jogo) e **quantidade de conversa** (silencioso · só essencial · treinador) — nas definições da app e **por voz**, a qualquer momento: "fala mais depressa", "mais devagar", "mais alto", "mais baixo", "só o essencial".
- Para já, **só voz masculina**, uma por língua/variante: PT-PT, PT-BR, ES, EN (outras vozes mais tarde).
- Saída de áudio configurável (auscultadores/colunas) e baixar o som do jogo enquanto o engenheiro fala (opcional, se o Windows o permitir sem afetar o jogo).
- As preferências ficam no perfil do piloto e valem também no debrief da cloud.
- Técnico: volume aplicado na mistura de áudio do agente; velocidade aplicada no PC sem mudar o tom (não gerar um ficheiro por velocidade).
- **Uma só voz, consistente, em todo o lado (decidido a 20/12/2026):** a mesma voz ElevenLabs ao vivo e no debrief. Ao vivo, o agente toca um **pacote de frases gravadas** (catálogo com os valores já preenchidos, números arredondados para valores "falados"); o Piper/Kokoro fica só como último recurso. No debrief, frases do catálogo + **cache partilhada** de cada frase nova gerada. Versão da voz fixa, definições fixas, volume normalizado, dicionário de pronúncia, no máximo 2 variantes por frase. Detalhes e custos: [`pesquisa/voz-cache-e-consistencia.md`](pesquisa/voz-cache-e-consistencia.md).

### 4.10 Aprender com todos os pilotos (sem expor ninguém)
- O sistema aprende com os dados de **todos** os pilotos (agregados e anónimos): por pista, carro, condições e nível — onde se trava, que linhas e setups funcionam, como evoluem os pilotos parecidos.
- O engenheiro usa isso para sugerir ("pilotos com o teu estilo ganham tempo aqui travando mais cedo e saindo mais rápido") mas **nunca identifica outro piloto** nem mostra dados individuais de ninguém (exceto colegas de equipa que aceitaram partilhar).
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
- **Partilhável:** cartão da licença para as redes sociais (com convite).
- Os sistemas próprios dos jogos (Safety Rating do iRacing, etc.) continuam a existir; a nossa licença é transversal a todos os jogos.

### 4.12 Página pública: classificações e biblioteca de setups
Uma área pública no site (também ótima para SEO e para o tráfego pago):
- **Classificações** por **jogo → categoria/carro → pista → condições**, filtradas por **nível de licença** (Kart, Iniciação, Nacional, C, B, A, Elite): melhores voltas, mais consistentes, mais limpos, quem mais evoluiu no mês. Só aparecem perfis públicos (o piloto pode pô-lo privado nas definições).
- **Perfil público do piloto:** licença, indicadores, melhores voltas, setups partilhados, cartões.
- **Biblioteca de setups:** cada setup mostra jogo, carro, pista, condições (seco/chuva), tipo (qualificação/corrida), a licença e o tempo de quem o fez, e avaliações de quem o usou.
  - **Para quem está a começar:** filtrar por "setups de pilotos do meu nível" ou "fáceis de conduzir" e **copiar** com um clique.
  - **Copiar conforme o jogo:** iRacing (ficheiro `.sto`) e ACC (ficheiro `.json`) por ficheiro; no F1 25 os setups não se importam por ficheiro — mostramos os valores para pôr na garagem do jogo (a confirmar se há forma de importar).
  - **Validado pelas regras:** cada setup indica se é válido para a sessão (setup fixo, parc fermé, BoP do momento).
  - O engenheiro pode recomendar um setup da biblioteca que combine com o estilo e o nível do piloto.
- **Partilhar** classificações e setups nas redes com o link de convite.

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
- iRacing e ACC; depois Le Mans Ultimate, Assetto Corsa EVO, rFactor 2, AMS2, RaceRoom, Assetto Corsa (memória partilhada).
- Consolas pela rede local: Forza Motorsport (Data Out oficial), Project Motor Racing; GT7 só com cautela (protocolo não oficial).
- Leitor em Rust com 4 tipos de fonte: memória partilhada · UDP passivo · UDP com handshake/cifra · ficheiros (MoTeC .ld, iRacing .ibt).
- Regra de ouro: só ler memória partilhada/UDP publicados pelo jogo; nunca ler a memória do processo nem injetar código (anti-cheat).

## 6A. Concorrência e diferenciação
- **CrewChief** (grátis, open source): spotter/engenheiro por voz, sem coaching nem IA — padrão mínimo a igualar.
- **trophi.ai**: coach de voz ao vivo — concorrente mais direto; sem setup validado, sem limites de pista, sem estratégia.
- **Track Titan, Coach Dave Delta, Garage 61, VRS**: análise pós-sessão e setups; sem regras reais.
- **O nosso diferencial:** regras reais (parc fermé, limites de pista por curva) + voz ao vivo em PT-PT + análise simples para iniciantes + volta-alvo adaptativa ao piloto + setup validado.

Backlog de ideias (ver pesquisa): spotter completo; chuva e evolução da pista; estratégia ao vivo; análise de inputs/hardware (FFB em clipping, pedais); progressão e "lição da semana"; ligas (SimGrid); biblioteca de pistas; consolas; importação MoTeC e track days reais; VR só com voz.

## 6B. Melhorias antes de vender
1. Perfil e nível do piloto + volta-alvo adaptativa (§4.6).
2. Mapa real da pista (§4.7).
3. Confirmar a especificação oficial do F1 25 (descarregar do fórum da EA) e os campos não confirmados.
4. Ler os termos de uso do iRacing e da EA sobre apps comerciais.
5. Testar a voz em PT-PT: Piper vs Kokoro vs ElevenLabs (qualidade, atraso, custo).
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

**Preços e plano Max (decidido a 20/12/2026, IVA incluído):** Grátis 0 € · **Pro 14,99 €/mês (149,90 €/ano)** · **Max 36,90 €/mês (369,00 €/ano)** — igual ao Pro com 120 min de voz no debrief, 800 mensagens de texto e 100 setups por mês, para quem corre muitas horas · **Equipa 37,90 €/mês (379,00 €/ano)** com 3 lugares Pro, lugar extra 13,90 €, cada lugar pode passar a Max por +24,90 € · anual = 10 meses (2 oferecidos) · fundadores: 50 Pro a 13,99 € e 20 Equipas a 34,90 €, com o preço garantido · pacote de 60 min de voz 9,90 €. Margem: piloto típico 80–95 %; pior caso (8 h/dia) ≥ 39 %. Detalhes, limites e texto para a página pública: [`pesquisa/precos-e-margens.md`](pesquisa/precos-e-margens.md) §1–§1A; valores iniciais para a base de dados: [`pesquisa/precos/planos-iniciais.json`](pesquisa/precos/planos-iniciais.json). Tudo configurável no Super Admin (§7E).

### 7.1 Plano Equipa: aprender com os colegas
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
- **Um domínio por língua (decidido a 20/12/2026):**
  | Domínio | Abre em |
  |---|---|
  | **lapsmate.pt** | Português de Portugal (PT-PT) |
  | **lapsmate.com.br** | Português do Brasil (PT-BR) |
  | **lapsmate.es** | Espanhol |
  | **lapsmate.com** | Inglês |
  | **lapsmate.eu** | Inglês — redireciona (301) para lapsmate.com, para não haver duas cópias do site em inglês a competir no Google |
  - A língua vem do **domínio**, não do país do visitante: nada de redirecionar automaticamente por IP ou pela língua do browser (confunde o Google e quem viaja). Se o browser estiver noutra língua, mostrar só uma faixa discreta ("Este site também existe em português do Brasil →"); a escolha fica guardada.
  - Seletor de língua no topo, que leva à **mesma página** no outro domínio.
  - SEO: cada página com `hreflang` para as quatro versões (`pt-PT` → .pt, `pt-BR` → .com.br, `es` → .es, `en` → .com, `x-default` → .com) e `canonical` para si própria.
  - Técnico (Vercel + Next.js): os cinco domínios no mesmo projeto; um middleware escolhe a língua pelo domínio (`Host`). A mapa domínio → língua fica no Super Admin (§7E), não no código.
  - A ter em conta: a sessão de login não passa de um domínio para outro (cada domínio tem os seus cookies) — o painel do piloto deve ficar num só sítio ou fazer login em cada um; no Supabase Auth e no Stripe (páginas de sucesso/cancelamento) registar os cinco domínios; o Google Analytics e o Meta Pixel configurados para vários domínios; anúncios de cada país apontam para o seu domínio.
  - Os preços são os mesmos em euros em todos os domínios; no .com.br mostra-se também o valor aproximado em reais (§7F).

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
- **Em aberto (decidir no Super Admin):** uma vez ou **todos os meses** enquanto o convidado pagar? Escalões (ex.: a partir de 20 convidados, Pro grátis para sempre)? Programa para criadores de conteúdo (comissão em dinheiro, com contrato).

## 7E. Super Admin (back-office na cloud)
Área só para o dono do produto (e quem ele autorizar), para configurar tudo sem mexer no código:
- **Dados da empresa e legal:** nome, NIF, morada, email de contacto e de privacidade, entidade de resolução de litígios, idade mínima, subcontratantes (fornecedores). Estes campos **preenchem automaticamente** os Termos, a Política de Privacidade, a Política de Cookies, o rodapé do site e as faturas, nas 4 línguas; cada alteração gera uma nova versão dos documentos (com data) e, se for importante, aviso aos utilizadores.
- **Planos e preços (catálogo — nada disto fica no código):**
  - Criar, editar, arquivar e duplicar planos sem deploy: nome e descrição (4 línguas), pilotos incluídos, preço mensal, preço anual ou **meses oferecidos no anual** (hoje 2), preço do lugar extra, dias de teste grátis, visível/oculto no site, ordem.
  - **Funcionalidades e limites por plano:** jogos, dias de histórico, minutos de voz na cloud, turnos de debrief, setups com IA, perguntas por voz ao vivo, comparação entre colegas, setups partilhados, conta de treinador. A app e a cloud leem estes valores da base de dados (`plans`, `plan_limits`); o código só sabe **verificar** limites, nunca os define.
  - **Ofertas limitadas (ex.: fundador):** preço, plano a que se aplica, número de lugares (hoje 50 Pro e 20 Equipas), datas de início/fim, se se mantém enquanto a subscrição estiver ativa; contador real de lugares ocupados (o site só mostra este número).
  - **Sincronização com o Stripe:** ao publicar, o Super Admin cria/atualiza o Product e os Prices no Stripe. Preços no Stripe não se alteram: uma mudança cria um Price novo e arquiva o antigo; **os clientes atuais mantêm o preço que têm** (salvo decisão explícita, com aviso prévio por email, como exigem os Termos).
  - **Calculadora de preços:** antes de publicar, mostra o líquido (sem IVA e comissões), o custo de IA/voz/dados e a margem de cada plano para vários perfis de uso (leve, típico, intenso, 4 h/dia). Pressupostos editáveis: câmbio (BCE), IVA, comissões do Stripe, preço por token/minuto de cada fornecedor, custos fixos. Depois da beta usa os **custos reais medidos** por utilizador. Aviso se a margem de algum perfil ficar abaixo do mínimo definido (ex.: 60 %) ou negativa.
  - Histórico de versões de cada plano e preço, com quem mudou e quando.
- **Pagamentos (Stripe):** chaves, testes grátis, cupões, reembolsos, **Stripe Tax** para o IVA da UE (regime OSS) e do Brasil.
- **Faturação certificada (Portugal):** ligação a um software certificado pela AT (ex.: InvoiceXpress, Moloni, Vendus — a escolher) para emitir a fatura de cada pagamento automaticamente a partir do webhook do Stripe.
- **Convites/afiliados:** valor por convidado, se é uma vez ou mensal, limites, benefício do convidado, escalões, programa de criadores.
- **Utilizadores e equipas:** pesquisa, planos, lugares, suporte, apagar/exportar dados (RGPD).
- **IA e voz:** fornecedor e modelo por função (tempo real, debrief, setup), limites e custos por utilizador, vozes por língua; versão e definições da voz, dicionário de pronúncia, passos de arredondamento dos números, catálogo de frases (gerar, ouvir, aprovar, publicar o pacote de voz) e métricas da cache.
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

Preço = custo por utilizador × margem (pior caso ≥ 39 %, típico 80–95 %); rever com os custos medidos na Fase 2. A página pública lê os preços do Super Admin. **Valores iniciais e contas:** [`pesquisa/precos-e-margens.md`](pesquisa/precos-e-margens.md) (IVA incluído: Pro 14,99 €/mês ou 149,90 €/ano, Max 36,90 €/mês ou 369,00 €/ano, Equipa 37,90 €/mês ou 379,00 €/ano, lugar extra 13,90 € — decididos a 20/12/2026 (piloto típico 80–95 %, pior caso ≥ 39 %); custos ainda por medir). São só os **valores iniciais**: planos, preços, limites e ofertas são todos geridos no Super Admin (§7E), não no código.

## 9. Marca e aspetos legais
- **Para já só texto** ("compatível com …"), sem logótipos nem capas dos jogos. Contactos de licenciamento e registo de marca: [`docs/legal/marcas-e-licencas.md`](legal/marcas-e-licencas.md).
- Não usar "F1", "Formula 1", logótipos da EA/FIA ou nomes de equipas como marca nossa. Só "compatível com EA SPORTS F1® 25" e aviso de não afiliação.
- RGPD: dados de telemetria são do utilizador; exportar e apagar conta.

## 10. Design
- Tema escuro "pit wall"; laranja = tu, azul = referência, roxo = melhor volta. Detalhes na skill `design-web` e nas maquetes.

## 11. Skills do projeto (`.claude/skills/`)
`telemetria-f1-udp`, `telemetria-iracing-acc`, `regulamentos-e-parc-ferme`, `engenheiro-de-corrida`, `engenheiro-de-setup`, `supabase-dados`, `pagamentos-subscricoes`, `design-web`, `release-windows`, `equipa-virtual`. Plugin **Superpowers** ativo em `.claude/settings.json`.

## 12. Decisões pendentes
**Decidido:** licença FSL-1.1-ALv2 · Stripe + Stripe Tax + faturação certificada + Super Admin · IA em duas camadas · aprender com todos (anónimo) · voz masculina · PT-PT/PT-BR/ES/EN · euros com Adaptive Pricing · planos Grátis/Pro/Max/Equipa (3 pilotos, lugares Pro ou Max) e preços (§7) · convites configuráveis · aceitação no registo · estilo v3.1.

**Falta definir:**
1. Nome do produto e logótipo. **Nome: LapsMate** (decidido a 20/12/2026). Domínios: lapsmate.pt, lapsmate.com, lapsmate.eu, lapsmate.es e lapsmate.com.br — confirmar quais estão registados em nosso nome. Falta: logótipo, verificar se a marca está livre e registá-la (EUIPO para a UE, INPI Brasil; ver `legal/marcas-e-licencas.md`). Nome trocado nos documentos a 20/12/2026; o repositório no GitHub continua a chamar-se DrivingAI.
2. Empresa que vende (ENI ou Lda), NIF e morada para Termos e faturas; registo de IVA e OSS (UE); impostos no Brasil.
3. Software de faturação (InvoiceXpress, Moloni, Vendus…).
4. ~~Preços~~ (decididos a 20/12/2026, §7). Falta: dias de teste grátis (proposta: 7), benefício do convidado e convite uma vez vs mensal; rever tudo com os custos medidos na beta.
5. Fornecedores de IA (rápido e cloud) e voz masculina PT-PT/PT-BR/ES/EN — testar e escolher.
6. Próximo jogo depois do F1 25: iRacing ou ACC.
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
