# DrivingAI — Plano do projeto

> Nome provisório. Estado: planeamento (dezembro de 2026).
> Maquetes: canvas "DrivingAI — maquetes da app e da web" (link no README).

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
| IA (LLM) | Na cloud, só para estratégia, setup e perguntas (latência ~1 s aceitável). Modelo a escolher por custo/qualidade (ex.: Groq, Gemini Flash, DeepSeek, Claude Haiku). |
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

## 5. Regras e regulamentos

Duas camadas; vale a mais restritiva:
1. **Regulamento real** (FIA F1, FIA WEC, SRO GT3…).
2. **Regras do jogo/servidor/liga** (opção de parc fermé do F1 da EA, séries "fixed" do iRacing, regras de liga).

Guardadas como dados (`rules/<categoria>/<ano>.yaml`, `rules/games/<jogo>.yaml`) com fonte oficial e artigo. Resumo da pesquisa e fontes: [`docs/pesquisa/regulamentos.md`](pesquisa/regulamentos.md).

Resumo (fontes oficiais no ficheiro de pesquisa):
- **F1 real (FIA 2026, B3.5 + Apêndice B2):** parc fermé desde a saída das boxes na Q (e na SQ) até à partida. Permitido: flaps da asa dianteira, pressões/troca de rodas, combustível, manutenção de travões, arrefecimento só com mudança climática. Nova regra "Rain Hazard" (B1.5.11). Fim de semana Sprint: setup livre entre a Sprint e a Q.
- **Jogos F1 da EA:** a telemetria indica se o parc fermé está ligado (`m_parcFermeRules`). A lista exata do que o jogo deixa editar não está documentada oficialmente — testar no jogo.
- **WEC 2026 (Art. 10.2.3):** parc fermé após qualificação/Hyperpole até o Race Control o levantar; depois o setup pode mudar. Mínimos de pressão e camber por prova (TPMS), limites de pneus por duração.
- **GT3 / GTWC Europe 2026 (Art. 43.4):** parc fermé no máximo 1 h; sem congelamento de setup. O pneu da qualificação de cada piloto é o do seu stint de corrida.
- **ACC:** sem parc fermé no jogo; paragens e pneus definidos no `eventRules.json` do servidor.
- **iRacing:** séries "fixed" vs "open"; regras de compostos e limites de pneus por série.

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
- iRacing, ACC, depois Le Mans Ultimate / Assetto Corsa EVO; Linux se fizer sentido.

## 7. Modelo de negócio e licença

- **Grátis (open source):** agente, avisos de voz locais, histórico local.
- **Pro (mensal/anual):** painel web, histórico na cloud, engenheiro de setup com IA, voltas de referência, sincronização.
- **Licença recomendada: AGPL-3.0** — qualquer pessoa pode copiar e melhorar, mas quem oferecer o serviço online tem de publicar as alterações. (Alternativa: agente MIT + web AGPL.) **Decisão pendente.**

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
- Não usar "F1", "Formula 1", logótipos da EA/FIA ou nomes de equipas como marca nossa. Só "compatível com EA SPORTS F1® 25" e aviso de não afiliação.
- RGPD: dados de telemetria são do utilizador; exportar e apagar conta.

## 10. Design
- Tema escuro "pit wall"; laranja = tu, azul = referência, roxo = melhor volta. Detalhes na skill `design-web` e nas maquetes.

## 11. Skills do projeto (`.claude/skills/`)
`telemetria-f1-udp`, `telemetria-iracing-acc`, `regulamentos-e-parc-ferme`, `engenheiro-de-corrida`, `engenheiro-de-setup`, `supabase-dados`, `pagamentos-subscricoes`, `design-web`, `release-windows`. Plugin **Superpowers** ativo em `.claude/settings.json`.

## 12. Decisões pendentes
1. Licença (AGPL vs MIT+AGPL).
2. Stripe vs Merchant of Record.
3. Fornecedor de LLM (testar 2–3 com dados reais).
4. Nome e identidade do produto.
5. Layout final (a partir das maquetes).
