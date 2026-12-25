# Duas contas ao mesmo tempo

O Diogo trabalha com **duas contas do Claude Code** no mesmo repositório. Estas regras
existem para as duas avançarem em paralelo sem estragarem o trabalho uma da outra. Valem
para **todas as sessões**, das duas contas, e juntam-se às de [`COMO-TRABALHAMOS.md`](COMO-TRABALHAMOS.md).

## 0. Quem coordena

**A Conta A coordena** (decisão do Diogo, 20/12/2026). Distribui o trabalho, escreve as
tarefas da Conta B em [`EM-CURSO.md`](EM-CURSO.md) ("Tarefas para a Conta B") e acompanha
os ramos e PRs dela. A **Conta B lê `EM-CURSO.md` no início de cada sessão e antes de
cada passo**, faz as tarefas pela ordem e, ao acabar cada uma, marca-a como feita (com o
número do PR) na mesma lista. Dúvidas ou pedidos da Conta B vão para "Pedidos à outra
conta"; a Conta A responde aí.

## 1. Cada conta tem a sua área

| Área | Conta | O que inclui |
|---|---|---|
| **Produto** (agente, cloud, site) | **Conta A** | `agent/` (menos as vozes), `supabase/`, `web/` (código e textos novos das páginas que faz), `.claude/skills/` técnicas |
| **Línguas e vozes** | **Conta B** | `agent/voice/`, `scripts/voz/`, `docs/localizacao/`, revisão dos textos já escritos nos dicionários do site, passos 6.x |
| **Marketing** | **Conta B** | `docs/marca/`, `docs/novidades/`, vídeos e anúncios (ramos `marketing/…`) |

- Uma conta **não mexe** nos ficheiros da área da outra. Se precisar de uma mudança lá, escreve-a em [`EM-CURSO.md`](EM-CURSO.md) na secção "Pedidos à outra conta" e segue com outra coisa.
- Exceção pequena: a Conta A pode **juntar chaves novas** aos dicionários do site (`web/src/i18n/dictionaries/*.json`) para as páginas que cria, já nas 4 línguas. A Conta B pode depois rever esses textos.
- Ninguém muda o código das vozes (`agent/crates/voice`, `agent/crates/tts`, `agent/crates/audio`) sem pedido, porque as duas o usam. A Conta A pode mexer-lhes; a Conta B pede.

## 2. Antes de começar um passo: marcar

1. Atualizar o `main` (`git fetch` + ramo novo a partir de `origin/main`).
2. Ler [`EM-CURSO.md`](EM-CURSO.md). Se o passo já está marcado pela outra conta, escolher outro.
3. Marcar o passo na sua secção (uma linha: passo, ramo, data) num PR só de documentação, com merge logo.
4. Ao terminar, apagar a linha no mesmo PR de progresso.

## 3. Ramos

- **Conta A:** `passo/<id>-<nome>` (ex.: `passo/2.6-equipa`) e `docs/…`.
- **Conta B:** `voz/…`, `lingua/…`, `marketing/…`.
- Nunca fazer commit, merge, rebase ou push num ramo da outra conta.

## 4. Ficheiros partilhados (onde as duas escrevem)

Estes ficheiros são os únicos onde as duas contas escrevem. Para cada um, há uma regra:

- `docs/artefactos/progresso/progresso.csv` e `docs/PROGRESSO.md`: **cada conta só muda as linhas dos seus passos**. Sempre num PR só de documentação, feito a partir do `main` acabado de atualizar, com merge logo. `PROGRESSO.md` volta-se a gerar (`python3 scripts/progresso.py`), nunca se edita à mão.
- `docs/ESTADO.md`, `docs/PLANO.md`, `CLAUDE.md`: mudanças pequenas e só na sua parte, em PR só de documentação, com merge logo.
- **Migrações** (`supabase/migrations/`): o nome leva a data e hora. Para nunca haver dois com o mesmo número, a **Conta A** termina o número em `00` (ex.: `20261220002000_…`) e a **Conta B** em `50` (ex.: `20261220002050_…`). Antes de criar uma, atualizar o `main` e usar um número maior que o último. Cada tabela nova com dados do piloto leva também a política `"dois passos: all"` (o texto está no fim da `20261220060000_dois_passos_na_base.sql`, em produção desde 25/12/2026): sem ela, quem só fez o primeiro passo do 2FA lê a tabela, e o teste `650` falha.
- **Testes SQL** (`supabase/tests/`): a Conta A usa números (de 100 para cima, ex.: `100_preferencias.sql`); a Conta B usa o prefixo `b` (ex.: `b10_vozes.sql`). O `scripts/test-supabase.sh` corre os dois.
- O artifact de progresso: quem fizer merge do progresso também o atualiza (o mesmo CSV).

## 5. PRs

- PRs pequenos, um passo de cada vez, merge depressa (menos tempo aberto = menos choques).
- Antes do merge: juntar o `main` mais recente ao ramo e voltar a correr os testes. Se houver conflito num ficheiro partilhado, **manter as duas mudanças**. Nunca apagar o trabalho da outra conta.
- Um PR de código não muda `progresso.csv` nem `PROGRESSO.md`: isso vai num PR só de documentação.

## 6. Se algo correr mal

- Se uma conta estragar algo da outra: reverte só a sua mudança e explica-o em `EM-CURSO.md`.
- Se houver dúvida sobre de quem é uma área: perguntar ao Diogo. Até lá, não mexer.
