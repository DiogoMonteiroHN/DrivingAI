# DrivingAI — instruções para o Claude

- Língua do projeto: **português de Portugal** (código e identificadores podem ser em inglês).
- Plano e decisões: `docs/PLANO.md`. Forma de trabalhar: `docs/COMO-TRABALHAMOS.md` — seguir sempre.
- Um passo de cada vez, um branch por passo, testes locais + GitHub Actions só para Windows, revisão por um revisor independente antes do PR para `main`.
- Usar as skills em `.claude/skills/` conforme o tema (telemetria, regras, engenheiro, setup, dados, pagamentos, design, release, equipa virtual).
- Nunca inventar dados de telemetria, números de marketing ou testemunhos; marcar o que não está confirmado.
- Nunca ler a memória dos jogos nem injetar código: só telemetria publicada (UDP/memória partilhada oficial).
- **Segurança acima de tudo:** seguir a secção "Segurança" de `docs/COMO-TRABALHAMOS.md` em cada passo (segredos fora do código, RLS, webhooks assinados, servidor local só em 127.0.0.1, validar todos os dados de entrada).
- **Duas contas em paralelo:** seguir [`docs/DUAS-CONTAS.md`](docs/DUAS-CONTAS.md) — cada conta na sua área, marcar o passo em `docs/EM-CURSO.md` antes de começar, migrações da Conta A acabam em `00` e da Conta B em `50`, nunca mexer nos ramos da outra.
