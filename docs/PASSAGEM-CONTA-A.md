# Passagem: continuar o trabalho da Conta A noutra conta

Escrito a 20/12/2026 (fim do dia) pela sessão da Conta A, perto do limite semanal de uso.
Para continuar, abrir uma sessão nova do Claude Code nesta conta (repositório
`DiogoMonteiroHN/DrivingAI`) e colar o prompt abaixo.

## Prompt para colar

> Vais continuar o trabalho da **Conta A** do LapsMate (repositório DrivingAI), sem parar,
> com total autonomia (decisão do Diogo). Responde sempre em português de Portugal.
>
> 1. Lê primeiro: `CLAUDE.md`, `docs/COMO-TRABALHAMOS.md`, `docs/DUAS-CONTAS.md`,
>    `docs/EM-CURSO.md`, `docs/PROGRESSO.md` e este ficheiro (`docs/PASSAGEM-CONTA-A.md`).
> 2. Forma de trabalhar (já combinada):
>    - um passo por ramo (`passo/<n>-<nome>`);
>    - testes locais (`cargo fmt/clippy/test` em `agent/`; `clippy` da app com
>      `--target x86_64-pc-windows-gnu` em `agent/app`; `bash scripts/test-supabase.sh`;
>      em `web/`: `npm test`, `npm run build`, `npx tsc --noEmit`, `npx eslint src`);
>    - revisão por um revisor independente (subagente, com worktree e target próprios);
>    - corrigir os bloqueadores e fazer merge sozinho com
>      `gh api -X PUT repos/DiogoMonteiroHN/DrivingAI/pulls/N/merge -f merge_method=squash`;
>    - o CI do Windows (jobs `agent` e `app`) só corre em mudanças do agente e da app:
>      esperar que fique verde antes do merge. Site e Supabase: verificar localmente e
>      fazer merge.
> 3. Produção (já configurada):
>    - Supabase `lapsmate` (ref `qudkjkowzydkkswdezxt`): depois do merge de uma migração,
>      aplicá-la com `apply_migration`, sem os comentários;
>    - Vercel `lapsmate`: publica sozinha a partir do `main`.
> 4. Migrações da Conta A acabam em `00` (a última é `20261220003600`); testes SQL a
>    partir de `250_`.
> 5. Regras que nunca se quebram:
>    - segurança acima de tudo (RLS, 2FA no Super Admin, validar entradas, segredos fora
>      do código);
>    - em pista, a voz só usa frases gravadas;
>    - nada de dados, números ou testemunhos inventados;
>    - nunca ler a memória dos jogos.
>
> Estado no fim do dia 20/12 (ver também a secção abaixo) e o que fazer a seguir, por esta
> ordem:
> - **PRs abertos:**
>   - #168 (setup da volta): já revisto; faz merge sozinho com o CI verde. Depois do
>     merge, aplicar em produção a migração `20261220003500_setup_da_volta.sql`.
>   - #169 (biblioteca de setups no site): em revisão. Tratar o resultado, fazer merge e
>     aplicar a migração `20261220003600_biblioteca_lista.sql`.
>   - #163 (em ritmo): revisto e corrigido; faz merge sozinho com o CI verde.
> - **A seguir:**
>   - **2.8:** botão "Partilhar este setup" na página de cada sessão (cria uma linha em
>     `public_setups` a partir de `lap_setups` da volta), e "Copiar" e avaliar na página
>     de cada setup (`copiar_setup`, `setup_ratings`).
>   - **3.13:** ligar as frases gravadas que a Conta B vai fazer (`plan.*`, pedido em
>     `EM-CURSO.md`) para seguir o plano de corrida em pista.
>   - **Depois:**
>     - 3.11: cansaço por microsetor e travagens;
>     - 3.3: debrief;
>     - 3.4: programas de treino;
>     - 4.6: páginas legais;
>     - 4.1: Stripe, quando o Diogo der as chaves.
> - Atualizar o progresso (`docs/artefactos/progresso/progresso.csv` →
>   `python3 scripts/progresso.py`) e o artefacto de progresso
>   (slug `c69b8670-6a4d-40ca-b507-2eabdb460b49`, público).
>   - Para atualizar o artefacto: `upload_asset` do CSV e depois
>     `db_write update datasets/passos` com
>     `source: {kind: "file", url, name: "progresso.csv", format: "csv"}`, `updated` e
>     `ifVersion`.
>   - Atenção: o `source` é um objeto, não texto, senão a página fica vazia.

## Estado no fim de 20/12/2026

Feito hoje pela Conta A, já no `main` e, quando há base de dados, aplicado em produção:
- nomes das pistas (2.3);
- licença completa (#139 resumo na app; #158 cartão público);
- custos por piloto no Super Admin (#157);
- idade mínima de 16 anos (#159);
- plano de corrida antes da partida (#151);
- conselhos com chuva (#131) e briefing do desafio (#134);
- verificação do PC nas 4 línguas (#153);
- pedir uma língua e línguas pedidas (#162);
- pedidos da Conta B (#152).
