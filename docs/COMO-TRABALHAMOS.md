# Como construímos o DrivingAI

## Regras
1. **Um passo de cada vez.** Cada passo é pequeno, tem um objetivo claro e um "está feito quando…".
2. **Um branch por passo**, a partir do `main` (ex.: `passo/02-parser-f1-25`).
3. **Testes locais, sem GitHub Actions** (são lentos):
   - Rust: `cargo fmt --check`, `cargo clippy -- -D warnings`, `cargo test`.
   - Web: `npm run lint`, `npm run build`, testes e verificação visual com Playwright (Chromium já instalado).
   - Telemetria: testes com pacotes gravados (fixtures) — sem precisar do jogo.
4. **Revisão por outra IA antes do `main` (só Claude, sem outros fornecedores):** um revisor independente — um agente Claude novo, sem o contexto de quem escreveu, e/ou a skill `/code-review` — lê o diff e procura erros; corrijo o que for confirmado e volto a correr os testes.
5. **Pull request para o `main`** com: o que mudou, como foi testado, resultado da revisão. O `main` só recebe passos testados e revistos.
6. **O que só dá para testar no Windows** (jogo real, voz, Tauri, desempenho/FPS): o Diogo corre no PC dele com instruções curtas, ou liga o PC a esta sessão (Remote Control) para eu correr lá diretamente.

## Estrutura do repositório
```
agent/            Rust (workspace)
  crates/
    telemetry-f1/   parser UDP F1 25 (+ gravação/reprodução de sessões)
    core/           modelo canónico: volta por distância, microsetores, volta ideal
    engineer/       motor de regras, equipa virtual, árbitro de mensagens
    voice/          TTS/STT locais (Windows)
    live/           servidor localhost (WebSocket + página ao vivo)
  app/              Tauri (janela + bandeja)
web/              Next.js (site, painel, debrief, Super Admin)
supabase/         migrações e políticas
rules/            regras por categoria, jogo e pista (YAML)
docs/             plano, pesquisa, legal
```

## Fase 1 — passos (agente F1 25)
| # | Passo | Está feito quando… | Onde se testa |
|---|---|---|---|
| 1 | Esqueleto do repositório e do workspace Rust | `cargo test` corre vazio, lint configurado | aqui |
| 2 | Parser do cabeçalho e dos pacotes principais do F1 25 (Session, Lap Data, Car Telemetry, Motion, Event/BUTN) | testes com pacotes de exemplo passam | aqui |
| 3 | Gravador e reprodutor de sessões UDP | gravar no PC do Diogo uma sessão real e reproduzi-la aqui nos testes | PC + aqui |
| 4 | Modelo da volta por distância, microsetores, melhor volta e volta ideal | testes com a sessão gravada | aqui |
| 5 | Motor de regras: travagem, velocidade mínima, aceleração por curva → mensagens | mensagens certas na sessão gravada | aqui |
| 6 | Árbitro de mensagens (uma só voz, nas retas, prioridades) | testes de prioridade/tempo | aqui |
| 7 | Voz local (Piper, masculina PT-PT) + velocidade/volume | ouvir no PC | PC |
| 8 | Botão do volante (UDP Action) para falar | carregar e ouvir resposta | PC |
| 9 | Servidor localhost + ecrã ao vivo (Canvas sem GPU) | página a mexer com a sessão reproduzida; Playwright | aqui + PC |
| 10 | App Tauri mínima (estado, modo, voz, links) | instalar e correr no Windows 11 | PC |
| 11 | Medição de desempenho (CPU, RAM, GPU, FPS) | < 1% CPU, ~0% GPU, sem perda de FPS | PC |

Depois: Fase 2 (cloud e painel), Fase 3 (IA de setup e debrief), Fase 4 (venda) — ver `PLANO.md`.
