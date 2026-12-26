# Como construímos o DrivingAI

## Regras

> Duas contas a trabalhar ao mesmo tempo: ver [`DUAS-CONTAS.md`](DUAS-CONTAS.md).
0. **Tudo no GitHub (decidido):** cada passo é enviado para o GitHub (commit + push) logo que existe, e `docs/ESTADO.md` é atualizado no fim de cada passo, para se poder continuar com outra conta Claude a qualquer momento. Fontes dos artefactos em `docs/artefactos/`.
   - **Duas contas Claude, alternadas (decidido, 19/12/2026):** o Diogo desenvolve com duas contas; quando uma fica sem tokens, continua na outra. Por isso:
     - a única fonte de verdade é o GitHub: nada fica só numa sessão, num artefacto ou no scratchpad;
     - ao começar numa conta, ler `docs/ESTADO.md` e fazer `git fetch` de todos os branches (o trabalho da outra conta pode estar num branch ainda não juntado);
     - antes de parar (ou quando os tokens estão a acabar), commit + push do que houver, mesmo a meio, e uma linha no `docs/ESTADO.md` a dizer onde ficou;
     - as duas contas não mexem no mesmo branch ao mesmo tempo; cada sessão diz em `docs/ESTADO.md` que branch tem;
     - o progresso vive em `docs/PROGRESSO.md` (gerado de `docs/artefactos/progresso/progresso.csv` por `scripts/progresso.py`): cada PR que muda o estado de um passo atualiza o CSV e corre o script;
     - artefactos (maquetes) e tarefas agendadas existem por conta: os links de cada conta ficam em `docs/ESTADO.md` e as fontes em `docs/artefactos/`;
     - chaves (MuAPI e outras) configuradas nas duas contas, nunca no repositório.
1. **Um passo de cada vez.** Cada passo é pequeno, tem um objetivo claro e um "está feito quando…".
2. **Um branch por passo**, a partir do `main` (ex.: `passo/02-parser-f1-25`).
3. **Testes locais primeiro** (rápidos, nesta sessão):
   - Rust: `cargo fmt --check`, `cargo clippy -- -D warnings`, `cargo test`.
   - Web: `npm run lint`, `npm run build`, testes e verificação visual com Playwright (Chromium já instalado).
   - Telemetria: testes com pacotes gravados (fixtures) — sem precisar do jogo.
   - **Windows no GitHub Actions** (`.github/workflows/windows.yml`): em cada PR para `main` que mexa no agente, compila e testa em Windows; mais tarde também gera o instalador. Só o que precisa mesmo de Windows, para gastar poucos minutos.
4. **Revisão por outra IA antes do `main` (só Claude, sem outros fornecedores):** um revisor independente — um agente Claude novo, sem o contexto de quem escreveu, e/ou a skill `/code-review` — lê o diff e procura erros; corrijo o que for confirmado e volto a correr os testes.
5. **Pull request para o `main`** com: o que mudou, como foi testado, resultado da revisão. O `main` só recebe passos testados e revistos. **Merge automático (decidido, 19/12/2026):** quando os testes passam e a revisão independente está tratada, o Claude junta o PR ao `main` sem perguntar (para desenvolver depressa). O Diogo é avisado no fim, com o link do PR.
6. **Teste final com o jogo (decidido):** construímos tudo primeiro, testado com sessões simuladas e revisto; no fim o Diogo corre no F1 25 para testar tudo de uma vez (telemetria real, voz, FPS) e afinamos.
7. **O que só dá para testar com o jogo** (telemetria real, voz, FPS): o Diogo instala o build gerado pelo GitHub Actions no PC e grava/testa com instruções curtas.

## Migrações em produção (decidido, 21/12/2026)
- **Nunca `supabase db push` (nem `supabase migration repair`) em produção.** O histórico de migrações de produção não corresponde aos ficheiros (versões = hora de aplicação, registos que juntam vários ficheiros, 9 ficheiros aplicados no SQL Editor sem registo — ver [`auditoria/2026-12-21-producao.md`](auditoria/2026-12-21-producao.md)); a CLI tentaria reaplicar tudo.
- **As migrações aplicam-se uma a uma pela coordenadora**, depois do PR no `main`, e conferem-se logo a seguir pelo md5 das funções face ao ficheiro (e RLS/grants quando mudam).
- Quem escreve a migração não a aplica: diz no PR o número, o que muda e se precisa de cópia de segurança antes.
- Não colar migrações no SQL Editor a partir de cópias com fins de linha do Windows (ficam funções com CRLF diferentes do repositório). Acontece também a quem copia do GitHub num PC com Windows. Se tiver de ser, comparar o md5 depois de trocar CRLF por LF e ver que nenhum texto entre plicas tem mudanças de linha; e escrever no `ESTADO.md` que a migração não consta no histórico.

## Segurança (em todos os passos)
Os dados dos clientes têm de estar bem protegidos. Cada passo é revisto também para segurança.
- **Segredos:** nunca no repositório nem no browser. Só em variáveis de ambiente do servidor (Vercel/Supabase) e no Super Admin cifrados. `.env` está no `.gitignore`.
- **Base de dados:** RLS ligado em todas as tabelas; cada utilizador só vê os seus dados; operações de admin só no servidor com a service role; nada de SQL montado com texto do utilizador.
- **Autenticação:** Supabase Auth; 2FA obrigatório no Super Admin; sessões com expiração; limite de tentativas.
- **Pagamentos:** estado da subscrição só a partir de webhooks assinados do Stripe ou, no Multibanco e MB WAY, depois de perguntar ao fornecedor (ifthenpay/Eupago) se o pedido foi pago; nunca confiar no browser nem num aviso por si só.
- **Agente no PC:** sem `unsafe` (proibido no workspace); nunca ler a memória dos jogos; o servidor do ecrã ao vivo escuta **só em `127.0.0.1`** por defeito; o modo tablet/telemóvel (rede local) exige ativação explícita e um código de emparelhamento (QR) por sessão; validar o tamanho e o formato de cada pacote UDP antes de o ler (pacotes malformados não podem fazer a app falhar).
- **Envio para a cloud:** HTTPS sempre; token do utilizador com âmbito mínimo; voltas comprimidas com tamanho máximo.
- **Dependências:** poucas e conhecidas; verificar vulnerabilidades (`cargo audit`/`cargo deny`, `npm audit`) antes de cada PR que as altere.
- **Web:** cabeçalhos de segurança (CSP, HSTS), proteção CSRF, validação de todos os dados de entrada no servidor, sem dados pessoais nos logs.
- **Revisão:** o revisor independente procura sempre falhas de segurança, além de bugs.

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
