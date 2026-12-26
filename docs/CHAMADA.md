# Conversa por voz no debrief: contrato

Para quem constrói (24/12/2026). Diz **o quê**; o porquê ficou no desenho. No código, "chamada"
é uma conversa por voz com o engenheiro. Nos textos ao piloto e nas instruções à IA diz-se sempre
"conversa", nunca "chamada", "ligar" ou "desligar".

- Tipos: `supabase/functions/_shared/chamada-tipos.ts`. Mudar o contrato é mudar os dois ficheiros.
- As três partes do servidor estão juntas e isto descreve o que ficou. O ensaio `supabase/tests/ensaio_chamada/` corre a
  conversa inteira (funções e base de dados verdadeiras, ElevenLabs e IA a fingir): ver a secção 4.
- O lado do site (rota, ecrã, valores e Super Admin) está na secção 6; o `scripts/e2e.sh` prova-o com o mesmo servidor.
- Tudo nasce desligado (`ligada = false`, `so_admin = true`).
- Os exemplos são **sintéticos** (ids, tempos e segredos inventados).
- `[?n]` = por confirmar; a alternativa está no fim (secção 5).

```
browser ──bilhete──▶ ElevenLabs ──cada resposta──▶ chamada-modelo ─▶ Anthropic
   │                     └────── aviso do fim ───▶ chamada-fim ──┐
site (Vercel) ──ligar/religar/fechar──▶ chamada ─────────────────┴─▶ Postgres
                         pg_cron, 5 em 5 min ─▶ chamada/ronda
```

---

## 1. Base de dados (`20261220059000_chamada_debrief.sql`)

Em todas as funções: `security definer set search_path = ''` (as três que não leem tabelas, `frases_ouvidas`,
`chamada_falas` e `chamada_vozes_ok`, só têm o `search_path`), `revoke execute … from public, anon,
authenticated` e `grant` só a quem está na tabela. Em todas as tabelas: RLS ligada e `revoke all …
from public, anon, authenticated`. Meses em UTC (dia 1). Entrada mal formada → `22023`; sem
permissão → `42501`. As recusas normais **devolvem-se** (nunca são exceção).

### 1.1 Tabelas

**`chamada_config`** — uma linha (`id boolean primary key default true check (id)`), criada na migração.
Lê: Super Admin (política `is_super_admin()`). Escreve: só as funções. Registo: gatilho
`auditar_alteracao_admin('chamada', '', '', 'id,endereco,ronda_em,aviso_teto_mes', '')` e `revoke truncate`.

| Coluna | Tipo e omissão | Verificação |
|---|---|---|
| `ligada` | boolean `false` | |
| `so_admin` | boolean `true` | |
| `linguas` | text[] `{pt-PT}` | 1 a 4, só `pt-PT, pt-BR, es-ES, en-GB` |
| `minutos_piloto_mes`, `minutos_beta_mes` | int `30`, `10` | 0–600 |
| `max_segundos` | int `600` | 60–600 |
| `max_respostas` | int `30` | 1–60 |
| `teto_minutos_mes` | int `15` | 0–100000 |
| `teto_eur_mes`, `teto_eur_piloto` | numeric(8,2) `25`, `4` | 0–10000 |
| `creditos_reserva` | int `6000` | 0–10000000 |
| `usd_por_eur` | numeric(8,4) `1.0695` | 0.5–2 |
| `precos_modelo` | jsonb `{"entrada":2,"escrita":2.5,"leitura":0.1,"saida":10}` | USD por milhão de tokens; as 4 chaves, números 0–1000 |
| `treino_excluido_em` | timestamptz `null` | |
| `modelo` | text (o id escreve-se só na migração) | `^claude-[a-z0-9-]{3,60}$` |
| `modelo_voz` | text (idem) | `^eleven_[a-z0-9_]{1,40}$` |
| `agentes` | jsonb `{}` | `{"pt-PT": "<agent_id>"}`; línguas conhecidas; id `^[A-Za-z0-9_-]{8,80}$` |
| `vozes` | jsonb `{}` | `{"pt-PT": {"engenheiro","voz1","voz2","voz3"}}`; ids `^[A-Za-z0-9]{8,64}$` |
| `webhook_id`, `segredo_modelo_id` | text `null` | `^[A-Za-z0-9_-]{4,80}$` (ids na ElevenLabs, não são segredos) |
| `segredos_em` | jsonb `{}` | quando se guardou cada segredo: `{"elevenlabs": "<data>"}` |
| `endereco` | text `null` | `^https://[a-z0-9.-]+(:[0-9]+)?/functions/v1/chamada$` |
| `ronda_em` | timestamptz `null` | última passagem do pg_cron |
| `aviso_teto_mes` | date `null` | mês em que já se avisou dos 70% |
| `atualizado_em`, `atualizado_por` | timestamptz, uuid → `public.profiles` `on delete set null` | |

**`debrief_chamadas`** — uma conversa por voz. O piloto lê as suas, só estas colunas (`grant select (…)`):
`id, session_id, lingua, estado, criada_em, aberta_em, fim, segundos, motivo_fim`. Não apaga nem escreve.

| Coluna | Tipo |
|---|---|
| `id` | uuid `gen_random_uuid()` |
| `user_id` | uuid not null → `profiles` **cascade** |
| `session_id` | uuid → `sessions` **set null** |
| `lingua` | text, uma das 4 |
| `estado` | text `a_tocar`: `a_tocar, aberta, terminada, liquidada, sem_efeito` |
| `mes` | date not null (dia 1 do mês em que se pediu; é nele que se acerta) |
| `criada_em`, `aberta_em`, `prazo`, `fim` | timestamptz (`prazo` not null: ver 1.4) |
| `segundos_reservados`, `eur_reservados` | int 60–600; numeric(10,4) |
| `segundos`, `custo_eur`, `estimado` | int; numeric(10,4); boolean `false` |
| `respostas` | int `0` (pedidos ao modelo) |
| `motivo_fim` | text: `MotivoFim` (tipos) |
| `participantes`, `valores`, `notas`, `abertura` | jsonb, jsonb, text, text (os 3 últimos ficam `null` no acerto) |
| `aviso_versao`, `aviso_em` | text `^[0-9A-Za-z._-]{1,40}$`; timestamptz (ambos not null) |
| `tokens` | jsonb `{"entrada":0,"escrita":0,"leitura":0,"saida":0}` |

Índices: `(user_id, criada_em desc)`, `(session_id)`, e **único** em `(user_id) where estado in ('a_tocar','aberta')`.

**`chamada_conversas`** — cada ligação à ElevenLabs. Ninguém lê.
`conversa_id text primary key` (`^[A-Za-z0-9_-]{8,80}$`), `chamada_id` → **set null** (conta apagada: ver 1.5), `estado`
(`a_tocar, ativa, substituida, liquidada`), `criada_em`, `primeira_em`, `ultima_em` (1.º e último
pedido), `segundos int`, `custo_usd numeric(10,5)`, `lida_em` (última vez que a ronda a levou), `apagada_em`.

**`chamada_turnos`** — cada pedido de resposta; vive só até ao acerto. Ninguém lê.
`id bigint identity`, `chamada_id` → cascade, `conversa_id`, `ordem int` (1, 2… na chamada), `posicao int`,
`chave text` (`^[0-9a-f]{64}$`), `tipo` (`TipoTurno`), `piloto text` (null ou 1–1000), `frases jsonb`
(`Frase[]`, a resposta inteira), `ouvidas int` (quantas o piloto ouviu; null = todas), `ouvido text` (o que a ElevenLabs diz que ele ouviu), `decisoes jsonb` (`Decisao[]`), `fim text`, `estado`
(`em_curso, feito, substituido`), `pedido_em`, `feito_em`; `depois text` (o que o piloto disse a seguir e já ninguém respondeu; null ou 1–1000),
`mensagem bigint` (onde a fala dele ficou em `debrief_mensagens`), `lugares bigint[]` (os ids guardados para uma resposta que ainda se estava a escrever) e `lugar bigint` (o de uma última fala que chegue mais tarde).
Único: `(conversa_id, posicao) where estado <> 'substituido'`.

**`uso_chamada`** (`user_id` → `auth.users` cascade, `mes date`, `segundos int`, `eur numeric(10,4)`,
`tentativas int`; chave `(user_id, mes)`) e **`uso_chamada_total`** (`mes` chave, `segundos`, `eur`).
Incluem as reservas. A primeira ninguém lê; a segunda, o Super Admin.

**Mudanças em tabelas que existem**
- `debrief_mensagens`: `origem text not null default 'texto' check (origem in ('texto','voz'))`,
  `especialista text` (null ou um dos 9), `chamada_id uuid` → `debrief_chamadas` **set null** (com índice).
- `custos_precos`: `eur_por_minuto_chamada numeric(10,4) not null default 0.11` (0–10). É a estimativa
  usada nas reservas; o custo a sério fica em `debrief_chamadas.custo_eur`.
- `avisos_tipo_check`: juntar `chamada_teto`.

### 1.2 Funções

| Função | Quem | Devolve |
|---|---|---|
| `pedir_chamada(p_user uuid, p_sessao uuid, p_lingua text, p_valores jsonb, p_notas text, p_participantes jsonb, p_abertura text, p_aviso text)` | service_role | jsonb `ResultadoPedido` |
| `retomar_chamada(p_user uuid, p_chamada uuid)` | service_role | jsonb `ResultadoPedido` |
| `ligar_conversa(p_chamada uuid, p_conversa text)` | service_role | jsonb `ResultadoLigar` |
| `turno_chamada(p_conversa text, p_posicao int, p_chave text, p_piloto text, p_ouvido text)` | service_role | jsonb `ResultadoTurno` |
| `guardar_turno(p_turno bigint, p_tipo text, p_frases jsonb, p_decisoes jsonb, p_uso jsonb, p_fim text, p_ouvidas int default null)` | service_role | jsonb `ResultadoGuardar` |
| `terminar_chamada(p_user uuid, p_chamada uuid, p_motivo text)` | service_role | jsonb `ResultadoTerminar` |
| `liquidar_conversa(p_conversa text, p_segundos int, p_custo_usd numeric, p_ouvido text, p_fala text default null, p_antes text default null)` | service_role | jsonb `ResultadoLiquidar` |
| `conversa_apagada(p_conversa text)` | service_role | void |
| `chamadas_por_acertar()` | service_role | jsonb `PorAcertar[]` (até 10) |
| `config_chamada_servidor()` | service_role | jsonb `ConfigServidor` |
| `guardar_endereco_chamada(p_endereco text)` | service_role | void |
| `rever_chamadas()` | service_role e pg_cron | boolean (chamou a ronda?) |
| `estado_chamada(p_chamada uuid default null, p_lingua text default 'pt-PT')` | authenticated, com os dois passos se os tiver | jsonb `Disponibilidade` ou `EstadoPiloto`; `null` se a chamada não é dele |
| `definir_chamada_config(p jsonb)` | Super Admin 2FA | void |
| `guardar_segredo_chamada(p_nome text, p_valor text)` | Super Admin 2FA | void |
| `admin_chamada()` | Super Admin 2FA | jsonb (ver abaixo) |

As funções do Super Admin têm `grant … to authenticated` e verificam `is_super_admin()` por dentro.
Internas (revogadas de todos, também da service_role): `chamada_disponivel(p_user, p_lingua)`,
`fechar_chamada(p_chamada, p_motivo)`, `acertar_chamada(p_chamada) returns text` (o estado em que ficou),
`chamada_resposta_no_debrief(c, t chamada_turnos) returns jsonb` (as frases, com a mensagem onde ficou cada uma), `chamada_decisoes_no_debrief(c, p_decisoes)`,
`chamada_apagada(p_chamada) returns boolean` (o piloto apagou a conversa do debrief),
`fim_da_conversa(c debrief_chamadas, p_conversa, p_ouvido, p_fala, p_antes)`, `frases_ouvidas(p_frases jsonb, p_ouvido text) returns int`, `chamada_troca_resposta(c debrief_chamadas, p_turno bigint, p_ouvido text) returns boolean`, `palavras_chamada(p_fala text) returns text` (só as palavras, para comparar falas), `chamada_falta() returns text[]`, `chamada_falas(p_frases, p_ouvidas)`
(junta as frases por quem fala), `chamadas_a_fechar()` e `conversas_a_ver()` (o trabalho da ronda: as mesmas condições em
`rever_chamadas` e em `chamadas_por_acertar`). `chamada_vozes_ok(v jsonb)` verifica a coluna `vozes`; a service_role pode chamá-la.

**Trincos.** Quem mexe em `uso_chamada*` (`pedir`, `terminar`, `liquidar`, `por_acertar`) começa por
`pg_advisory_xact_lock(hashtextextended('chamada', 0))` e só depois bloqueia a linha da chamada
(`for update`). `turno_chamada`, `guardar_turno`, `ligar_conversa` e `retomar_chamada` só bloqueiam a linha.
`guardar_turno`, quando a resposta que traz era o que faltava para o acerto, tenta esse trinco **sem esperar** (já tem a linha: esperar
podia prendê-lo a quem o tem). Se outro o tiver nesse instante, acerta o aviso do fim (também repetido) ou a ronda.

**`chamada_disponivel`** (usada por `pedir_chamada` e `estado_chamada`), por esta ordem:
1. `desligada`: `ligada` falso, `treino_excluido_em` nulo, `so_admin` e não está em `super_admins`, língua fora de `linguas`, ou falta o agente ou as vozes da língua.
2. `plano`: `tem_plano_pago` falso.
3. `idade`: `data_nascimento > current_date - 18 anos`.
4. `em_curso`: tem outra em `a_tocar`/`aberta` com o prazo por passar (devolve-a em `chamada_por_terminar`).
5. `tentativas`: 3 na última hora ou 6 nas últimas 24 h, contando as canceladas; não contam as de `motivo_fim` `sem_creditos` ou `falhou` (falha nossa). Com essas incluídas, 10 na última hora ou 30 em 24 h: cada tentativa faz pedidos à ElevenLabs.
6. `limite_piloto`: sobram menos de 60 s ao piloto em minutos (30 se `plano_pago_real`, senão 10) ou em euros (`teto_eur_piloto`).
7. `teto`: o mesmo para todos (`teto_minutos_mes`, `teto_eur_mes`).

`max_s` = o menor de `max_segundos` e do que sobra nos quatro limites; `minutos_restantes` = o que sobra nos
quatro, em minutos, para baixo. Euros → segundos com `eur_por_minuto_chamada`.

**`pedir_chamada`**
- Valida: sessão do piloto (senão `42501`); `p_valores` lista de 1–250 `Valor` (`ref` `^[a-z0-9_]{1,40}$` sem repetidos, texto 1–160; lista vazia → recusa `sem_dados`); notas ≤ 12000; abertura 1–600; participantes 0–3 distintos.
- Uma chamada aberta do piloto com o `prazo` passado é fechada antes de se ver `em_curso`.
- Reserva: soma `max_s` e os euros a `uso_chamada` (+1 tentativa) e a `uso_chamada_total`; cria a linha em `a_tocar`, com `prazo = now() + 2 min` e `aviso_em = now()`.

```json
{"ok":true,"chamada":"00000000-0000-4000-8000-0000000000a1","lingua":"pt-PT","max_s":600,"agente":"agent_sintetico01",
 "vozes":{"engenheiro":"vozSintetica00","voz1":"vozSintetica01","voz2":"vozSintetica02","voz3":"vozSintetica03"},
 "participantes":["pneus","estratega"]}
```
```json
{"ok":false,"erro":"em_curso","chamada":"00000000-0000-4000-8000-0000000000a1"}
```

**`retomar_chamada`** — a chamada tem de ser do piloto. Recusas: `terminada` (outro estado, não é dele, ou
faltam menos de 15 s para o prazo), `desligada`, `tentativas` (já teve 5 conversas). `max_s` = o que resta.
Em `a_tocar`, `prazo` = agora + 2 min, mas nunca depois de `criada_em` + 10 min: a reserva não se segura a pedir outra vez.

**`ligar_conversa`** — recusas: `desconhecida`, `terminada` e `tentativas` (a chamada já tem 5 conversas). O limite verifica-se
também aqui, com a linha bloqueada: dois `religar` ao mesmo tempo passam os dois em `retomar_chamada`. A que está viva continua.

**`turno_chamada`** — `p_posicao` = n.º de mensagens `user` e `assistant` do pedido até à última `assistant`, mais 1 se o
piloto falou depois; `p_piloto` = tudo o que ele disse depois dela, junto e já limpo, ou null se calado; `p_chave` = SHA-256 (hex)
dessa fala (`''` se calado); `p_ouvido` = última mensagem `assistant` do pedido, sem a frase de espera (`semEspera`; `''` se vier vazia ou só trouxer essa frase: não ouviu nada), ou null se não há nenhuma. Por esta ordem:
1. Conversa desconhecida → `fim/desconhecida`.
2. Turno igual (mesma conversa, posição e chave, não substituído): `feito` → `repetir`, mesmo com a chamada já terminada; `em_curso` → `esperar`. Se o repetido é o último turno da conversa e ela está viva, agora o piloto ouve-o todo (`ouvidas` = null), e um `fim` que estava por ouvir fecha a chamada. Um `em_curso` há mais de 20 s caducou: já não conta como igual, e se o pedido dele voltar faz-se outra vez (6). O turno continua lá, com o que o piloto disse nele ou depois dele, e isso vai para o debrief. Sem fala dele e sem se saber que ouviu alguma coisa, não conta para escolher a `acao` (8): se a conversa caiu antes de ele ouvir a abertura, a nova ainda a recebe.
3. Conversa `substituida` → `fim/substituida`; conversa `liquidada` ou chamada fora de `a_tocar`/`aberta` → `fim/terminada`.
4. Posição **menor** do que a do último turno desta conversa: se a fala é a desse turno, ou já cá esteve nessa posição (pedido atrasado) → `repetir` esse último turno (`esperar`, se ainda está `em_curso`). Outra fala é **nova**, mesmo assim: a ElevenLabs encurtou o histórico `[?18]`; fica na posição a seguir ao último. E se o turno antes desta posição foi de silêncio (ou a abertura) e a fala vem logo na posição a seguir, o pedido não traz a resposta dele: o piloto não a ouviu (`p_ouvido` = `''`).
5. 1.º pedido da conversa: conversa → `ativa`. 1.º da chamada: `aberta`, `aberta_em = now()`, `prazo = now() + segundos_reservados`.
6. Mesma posição com outra chave (o piloto continuou a falar): o turno anterior → `substituido`.
7. `p_ouvido` é do último turno desta conversa antes desta posição (se é a resposta de um pedido que esse substituiu, primeiro o turno fica com ela: `chamada_troca_resposta`): guarda-se nele e corrige `ouvidas` (`frases_ouvidas`; sem se saber, fica como estava). Se esse ainda está `em_curso`, conta-se quando a resposta chegar (`guardar_turno`). Nunca se mexe no que veio antes dele.
8. Escolhe a `acao`: `despedir` (motivo `prazo` se já passou; `interruptor` se `ligada` é falso; `respostas` se esta seria a n.º `max_respostas`, só quando o piloto falou) → 1.º da chamada: `abertura` → 1.º de uma conversa nova: `retomar` → sem fala: `silencio` (3.ª vez seguida: `despedir/silencio`) → `responder` (soma 1 a `respostas`).
9. Cria o turno `em_curso` e devolve `TurnoNovo`. `avisar_fim`: em `responder` ou `silencio`, com 60 s ou menos, se nenhum turno feito desde então o levou (se o que o levava foi substituído, vai no seguinte). `historico`: os turnos anteriores (até 30), só com as frases ouvidas; um que ainda esteja `em_curso` vai só com a fala do piloto (sem ela, não vai), e o que ele disse sem resposta (`depois`) vai a seguir ao turno. `falhas`: as que o piloto ouviu.

**`frases_ouvidas`** — tira etiquetas, põe em minúsculas e fica só com letras e algarismos, dos dois lados;
conta quantas frases (`falado`) cabem inteiras no que se ouviu. Se o que se ouviu não for o início do que se
disse, devolve `null` (não se sabe: contam todas).

**`chamada_troca_resposta(c, p_turno, p_ouvido)`** (interna, 20261220062000) — a ElevenLabs faz às vezes dois pedidos para a mesma
fala, o segundo com as palavras corrigidas, e diz a resposta do **primeiro** (`[?19]`). Se o que o piloto ouviu não é o princípio da resposta do
turno que vale, mas é o de um pedido da mesma posição que ele substituiu, o turno fica com o tipo, as frases, as decisões e o `fim` desse; a fala do
piloto continua a ser a mais recente. Com a chamada já fechada, troca também o que está no debrief: saem a resposta e as decisões que ele não
ouviu, entram as outras nos mesmos `lugares`. Se o piloto apagou a conversa do debrief, não mexe em nada. Reconhecendo-se as duas, fica a que está. Se a que se ouviu inteira era uma despedida, `liquidar_conversa` fecha a chamada (só na conversa viva).

**`guardar_turno`** — valida: 1–10 frases (`fonte`, `texto`, `falado` 1–1200 cada, soma dos `texto` ≤ 2000), `especialista` null ou
participante desta chamada; até 3 decisões (`tipo` conhecido, texto 1–300); `p_uso` com os 4 inteiros ≥ 0; `p_fim` null ou
`FimServidor`; `p_ouvidas` null ou ≥ 0. Soma os tokens à chamada em qualquer caso. `em_curso` → `feito`; com `p_fim`, fecha a chamada na mesma transação.
`p_ouvidas` só vem se a ligação caiu a meio: são as frases que chegaram a sair. Guarda-se a resposta inteira, mas para o histórico e
para o debrief contam só essas, até o mesmo pedido vir outra vez (`repetir`). Se um pedido seguinte ou a transcrição já disseram o que o piloto ouviu desta
resposta (`ouvido`), vale isso. Quando não a ouviu toda, `p_fim` **não** fecha a chamada: ninguém ouviu a despedida, e o piloto pode ter continuado a falar.
Se a chamada já está `terminada` e o turno era o que estava `em_curso` (o piloto terminou com a resposta a meio), responde `terminada`, mas guarda-a uma vez:
as decisões vão já para o debrief, e das frases só entra o que se souber que ele ouviu, agora ou com a transcrição (`fim_da_conversa`), nos `lugares` guardados.
A resposta de um turno já `substituido` guarda-se nele, à parte, e responde `substituido`: não conta para nada, a não ser que se saiba, agora ou depois, que foi essa a que o piloto ouviu.
`p_fim` já não conta. Se o piloto apagou o debrief ou a sessão, não entra nada. Em todos os casos, se só faltava esta resposta, acerta-se logo (`acertar_chamada`).

**`fechar_chamada`** (o "primeiro que chegar"):
- → `terminada`, `fim = now()`, `motivo_fim`; se a sessão ainda existe, copia por ordem para `debrief_mensagens` (`origem 'voz'`, `chamada_id`) os turnos `feito` **e** `em_curso` (o piloto terminou antes de lhe responderem): a fala do piloto, e as frases ouvidas do engenheiro juntas por especialista seguido (uma mensagem cada, até 2000 caracteres). Guarda em cada frase, e no turno, o `mensagem` (id) onde ficou. Copia as decisões até haver 10 na sessão. No fim, turnos `em_curso` → `substituido`, com 10 `lugares` (ids por usar) para a resposta que ainda se está a escrever; também os têm os turnos que substituíram outro, porque a resposta ainda pode mudar.
- A seguir a cada turno vai o `depois`; se não há, guarda-se o `lugar` (outro id por usar). O debrief lê-se por id: a última fala que só chegue com a transcrição entra no sítio certo, mesmo que o piloto já tenha escrito mais.
- Quem tem o trinco (`terminar`, `liquidar`, `por_acertar`) chama logo a seguir `acertar_chamada`: sem nenhuma linha em `chamada_conversas` (falhou antes do bilhete) → `sem_efeito`, com a reserva toda de volta.

**`liquidar_conversa`** — segundos 0–3600; custo null ou 0–50 USD.
- Conversa → `liquidada`, com segundos e custo. Custo null: calcula-se com `eur_por_minuto_chamada` e marca-se `estimado`.
- `p_ouvido` (a última resposta, se foi interrompida: só o que se ouviu), `p_antes` (a última resposta que está na transcrição, como se ouviu: `''` se não há lá nenhuma, null se não há transcrição) e `p_fala` (o que o piloto disse depois dela): `fim_da_conversa`. Uma fala sem letras nem algarismos não conta; com mais de 1000 caracteres → `22023`. Se a sessão foi apagada, nada se escreve no debrief.
- Repetido: não muda nada; se só faltava o acerto, faz-se.
- Chamada ainda aberta: só a fecha (`caiu`) se o último pedido foi há mais de 2 min; senão deixa-a aberta, para o piloto poder retomar.
- `acertar_chamada`, se a chamada está `terminada`, não falta nenhuma conversa e nenhuma resposta se está ainda a escrever (espera por ela até 1 min depois do pedido, ou 20 s se for uma frase fixa, com o piloto calado; quando chega, acerta `guardar_turno`; se não vier, a ronda): segundos = soma; `custo_eur` = (custos das conversas + tokens × `precos_modelo`) ÷ `usd_por_eur`; troca a reserva pelo valor real em `uso_chamada` e `uso_chamada_total` (no `mes` da chamada); apaga os turnos, `valores`, `notas` e `abertura`; → `liquidada`. Se nunca abriu e são 0 s → `sem_efeito`, com a reserva toda de volta.
- Ao passar 70% de `teto_minutos_mes` ou `teto_eur_mes`: `criar_aviso(<cada Super Admin>, 'chamada_teto', 'admin', {"pct": 70})`, uma vez por mês.

**`fim_da_conversa`** — acerta o último turno da conversa pelo fim da transcrição: o que o piloto ouviu, e a última fala dele, uma só vez e no seu lugar. Dá o mesmo se a chamada já fechou ou ainda não. As falas comparam-se só pelas palavras (sem maiúsculas nem pontuação).
1. **De que resposta fala a transcrição.** Vem sempre em `p_antes`, também se o piloto não disse nada depois dela.
   - É a do último turno se o texto dela começa assim. Se foi interrompida, ou só traz o princípio, ele ouviu só isso.
   - É a de um turno anterior (o mais recente com esse texto, até ao último de que ele ouviu alguma coisa) se a `p_fala` é a do último turno ou começa por ela, ou se não é a que está no último. Então a do último ele não a ouviu.
   - Se a do último ainda se está a escrever e não é a de nenhum anterior, é essa: `guardar_turno` acerta-a quando chegar.
   - Não é a de nenhum, mas é a de um pedido que o último substituiu: o último fica com ela (`chamada_troca_resposta`).
   - Não se reconhece em nenhum: fica tudo como está.
   - Não traz resposta nenhuma: não ouviu nenhuma desta conversa, a não ser que um pedido já tenha dito que sim.
2. **A fala.** Se ele falou mais vezes sem ouvir resposta, a transcrição pode trazer essas falas juntas: as que já cá estão tiram-se do princípio. Depois:
   - as mesmas palavras do último turno, ou as últimas dele → já cá está, nada;
   - começa pelas do último turno (o pedido só trazia o princípio) → corrige o turno e a mensagem;
   - outra, ou qualquer uma se ele ouviu alguma coisa da última resposta → chamada aberta: `depois` do último turno; já fechada: mensagem nova em `lugar`, com a hora do fim.
3. **O que ele não ouviu** sai do debrief, se já lá está: encurta-se a mensagem ou apaga-se. O que ouviu de uma resposta que chegou depois de ele terminar entra nos `lugares`.
4. **Se o piloto já apagou a conversa do debrief, nada volta** (`chamada_apagada`: algum turno da chamada teve lá uma mensagem e já não há nenhuma). As que saíram por ele não as ter ouvido não contam como apagadas.

O que não dá para distinguir, e fica assim:
- duas falas seguidas em que a segunda repete a primeira, ou começa por ela ("Sim", "Sim, na curva 4"), quando não se sabe se ele ouviu a resposta do meio, porque vem vazia ou é igual ao princípio de outra: conta como uma só, e fica a mais comprida;
- com menos de uma frase inteira, uma resposta conta como não ouvida;
- duas respostas que começam igual, quando a do fim da transcrição serve às duas: conta a que as falas indicam, ou a última;
- dois pedidos para a mesma fala, em que o segundo se despede e o piloto ouviu a resposta do primeiro: a chamada fecha na mesma, e a fala seguinte já não tem resposta. Esperar pela transcrição para fechar era pior: quando a despedida se ouviu mesmo, o ecrã dizia que a ligação tinha caído;
- a resposta do primeiro desses pedidos, se só se guardar depois de chegar a transcrição e a do segundo já cá estiver: perde-se, e fica a do segundo;
- uma resposta que se acabou de escrever depois de ele terminar, com um texto na transcrição que não se reconhece: não entra (a decisão entra). Se só chegar depois do acerto, que espera por ela até 1 min, perde-se com a decisão; a IA pára aos 15 s.

**A resposta que nunca chega** (a função morreu ou a base de dados falhou) prende a reserva inteira até à ronda: no pior caso, 1 min mais os 5 da ronda. Até lá,
uma conversa nova pode sair mais curta, ou ser recusada com `limite_piloto` ou `teto`, sem o limite estar gasto. Não se cobra nada a mais: a ronda acerta pelo tempo falado.
Fica assim de propósito: acertar antes dela apagava os turnos, e uma resposta só atrasada perdia-se com a decisão que trazia.

**`chamadas_por_acertar`** (chamada pela ronda, que é pública: repetir o pedido não faz nada)
1. Fecha: `a_tocar` com o prazo passado (`sem_resposta`); `aberta` com o prazo passado há 60 s (`prazo`); `aberta` sem conversa viva e sem pedidos há 2 min (`caiu`).
2. Conversas por liquidar há mais de 24 h: acerto **estimado**. Ao piloto conta o tempo entre `primeira_em` e `ultima_em` (nem o tempo nem os euros passam da reserva); em `uso_chamada_total` fica a reserva, também se nunca abriu, porque não se sabe se houve gasto; `estimado = true`.
3. Devolve até 10 conversas não vistas há 2 min, primeiro as que a ronda leu há mais tempo (`lida_em`; sem leitura, conta a criação), para 10 presas não taparem as outras, e marca-as: `ler` (por liquidar, de chamadas já fechadas ou conversas substituídas) e `apagar` (liquidadas sem `apagada_em`, e as de contas apagadas ao fim de 30 min; as duas até 3 dias).

**`rever_chamadas`** — igual a `rever_referencias()`: sem `endereco` ou sem `net.http_post`, `false`; grava
`ronda_em`; tira os ids de contas apagadas com mais de 3 dias; só chama `endereco || '/ronda'` se houver trabalho para o ponto acima. Agendamento
`rever-chamadas`, `*/5 * * * *`, no mesmo bloco `do $$ … exception` que não rebenta sem as extensões.

**`definir_chamada_config`** — só muda as chaves que vierem; chave desconhecida → `22023`. Chaves: as da
tabela até `segredo_modelo_id`, mais `eur_por_minuto_chamada` (vai para `custos_precos`). Um pedido com `ligada` que
a deixe ligada com `chamada_falta()` não vazia → `P0001` (vê-se o valor gravado, não a forma como vem). `chamada_falta()` devolve o que falta de: `treino`,
`segredos` (os 3), `agentes`, `vozes` (de cada língua ligada), `ronda` (`ronda_em` nos últimos 15 min).

**`guardar_segredo_chamada`** — nomes e nome no Vault (por `guardar_segredo_debrief`); nunca se devolvem:

| `p_nome` | Vault | Formato |
|---|---|---|
| `elevenlabs` | `chamada_elevenlabs` | `^[A-Za-z0-9_-]{20,200}$` |
| `modelo` | `chamada_modelo` | `^[A-Za-z0-9_-]{43,128}$` |
| `webhook` | `chamada_webhook` | `^[A-Za-z0-9_-]{16,200}$` |

Guardar o `modelo` põe `segredo_modelo_id` a nulo: `aplicar_agente` cria outro registo na ElevenLabs e muda o agente. Até lá,
ela manda o segredo antigo e `chamada-modelo` responde 401. Só se troca com a conversa por voz desligada.

**`admin_chamada`** → `{"config": {…linha…}, "segredos": {"elevenlabs": true, "modelo": false, "webhook": false},
"falta": ["treino"], "mes": {"segundos": 0, "eur": 0, "chamadas": 0, "pct": 0}}` (`pct` = o maior dos dois tetos).

**`estado_chamada`** — sem chamada:
`{"disponivel":false,"motivo":"limite_piloto","minutos_restantes":0,"max_s":0}`. Com chamada (dele):
`{"estado":"aberta","resta_s":412,"falas":[{"papel":"engenheiro","especialista":"pneus","texto":"…"}],"decisoes":[]}`.
Em `a_tocar`/`aberta` lê os turnos (a fala do piloto aparece logo, mesmo com a resposta por fazer, e o `depois` também); depois lê
`debrief_mensagens` com essa `chamada_id`, e `decisoes` fica `[]` (já estão no debrief).
É a única função da conversa que se chama com a sessão do piloto. Quem tem 2FA e só fez o primeiro passo (`falta_2fa()`) recebe
`42501` `precisa_2fa`; a sessão de um PC ligado também não serve (a app não a usa).

### 1.3 Funções que já existem e mudam

| Função | Mudança |
|---|---|
| `pedir_debrief`, `guardar_debrief` | o limite de 20 mensagens do piloto conta só `origem = 'texto'` (`create or replace`, resto igual) |
| `exportar_meus_dados` | parte `conta`, antes de `'uso_voz'`: `'debrief_chamadas'` (sem `user_id`, `valores`, `notas`, `abertura`) e `'uso_chamada'`. Troca de texto verificada, como na 058000. As mensagens por voz já saem com as outras |
| `custos_por_piloto` | duas colunas no **fim**: `segundos_chamada int`, `eur_chamada numeric` (soma das `debrief_chamadas` `liquidada` do período, por `criada_em`); entram no filtro e na ordem. Muda a saída, por isso `drop` + `create` (corpo da 003100 **com** o `in ('laps','telemetria')` da 058000) e os mesmos `grant` |
| `admin_metricas` | troca de texto verificada: antes de `'saude'`, `'chamadas_mes', {"segundos","eur","chamadas","teto_segundos","teto_eur"}` |
| `definir_precos_custos`, `plano_pago_real`, `config_ia_servico`, `preparar_apagar_conta` | não mudam. Apagar a conta resolve-se com as chaves `cascade`/`set null`; `uso_chamada_total` fica |

Testes que têm de acompanhar: `190_custos`, `420_apagar_conta` (lista das colunas `set null`: juntar
`chamada_config.atualizado_por`), `430_exportar_dados`, `520_admin_auditoria_metricas`; novo `640_chamada_debrief`.

### 1.4 O que faz cada função em cada estado

`a_tocar → aberta → terminada → liquidada`; `a_tocar → sem_efeito` (falhou antes do bilhete);
`terminada → sem_efeito` (confirmou-se que nunca abriu).

| | a_tocar | aberta | terminada | liquidada / sem_efeito |
|---|---|---|---|---|
| `pedir_chamada` (a anterior) | `em_curso`; com o prazo passado, fecha-a e segue | igual | não impede | não impede |
| `retomar_chamada` | aceita, `prazo` = agora + 2 min (até 10 min do pedido) | aceita, o prazo não muda | `terminada` | `terminada` |
| `ligar_conversa` | junta a conversa; a anterior → `substituida`; a 6.ª: `tentativas` | igual | `terminada` | `terminada` |
| … o mesmo id outra vez | `ok`, sem efeito | `ok`, sem efeito | `ok`, sem efeito | `ok`, sem efeito |
| `turno_chamada` | abre e devolve `abertura` | ver 1.2 | `repetir` se for igual a um já feito; senão `fim` | `fim` |
| `guardar_turno` | não acontece | guarda; 2.ª vez: `repetido` | `terminada`: conta os tokens e guarda a que estava a meio; se só faltava ela, acerta | `desconhecido` |
| `terminar_chamada` | com conversa: `terminada`; sem: `sem_efeito` | `terminada` | sem efeito, devolve o estado | sem efeito, devolve o estado |
| `liquidar_conversa` | acerta a conversa; fecha se parada há 2 min | igual | acerta; a última acerta a chamada, se não falta uma resposta | `ok`, `repetida: true` |
| `conversa_apagada` | — | — | marca | marca |

- `ligar_conversa` com um id que já é de **outra** chamada → `22023`.
- `terminar_chamada` só com `p_user` dono da chamada; senão `{"estado":"desconhecida"}`. O dono vê-se **antes** do trinco (quem não o é não faz esperar ninguém) e outra vez depois dele (a conta pode ter sido apagada à espera). Motivos: `piloto`, `sem_creditos`, `falhou`.
- O aviso final pode chegar antes, depois ou nunca; `terminar`, `liquidar` e a resposta que se estava a escrever (`guardar_turno`) em qualquer ordem dão o mesmo debrief.

### 1.5 Conta apagada com uma conversa por acertar

Sai tudo o que é do piloto. Fica só o id da conversa na ElevenLabs, sem piloto nem chamada, para a ronda lhe pedir que apague a
transcrição: 30 min depois de a conversa ser criada (até aí podia estar a decorrer) e até 3 dias. Apagada lá, apaga-se cá. Se a
ElevenLabs não responder, pediu-se-lhe na mesma que a apague ao fim de 1 dia (`retention_days`, por confirmar). Já não há conta onde acertar: em
`uso_chamada_total` fica a reserva inteira até ao fim do mês, por cima do que se gastou. **Os textos legais têm de o dizer:** apagada a
conta, pedimos à ElevenLabs que apague a transcrição de uma conversa por voz recente em até 1 dia.

**Apagar no mesmo instante em que a conversa acaba.** As funções da conversa bloqueiam a linha da chamada e depois precisam das do piloto e da
sessão; apagar a conta faz a ordem contrária. Se calharem ao mesmo tempo, a base de dados desfaz uma das duas (`40P01`). Se for a de apagar, a função
`apagar-conta` tenta outra vez meio segundo depois; se for a da conversa, já não há conta, ou acerta a ronda. Apagar só a sessão tem o mesmo choque e não tem
essa segunda tentativa: hoje o site não tem botão para isso. Não se trocou a ordem dos trincos nas funções da conversa: eram seis funções a bloquear mais duas tabelas
em cada resposta, para um caso que a repetição já resolve.

---

## 2. Funções do Supabase

Cada uma: `handler.ts` (lógica com `Deps` injetadas, testada em Node) + `index.ts` (só liga ao Deno).
`verify_jwt` desligado (não há `supabase/config.toml`; define-se ao publicar): cada função verifica tudo. Segredo antes
do corpo; corpo lido até ao limite (como `site-servidor`); comparação com `iguais` de `../site-servidor/handler.ts`.
Erros ao exterior só com o código. Registos só com códigos de erro e tempos: **nunca** falas, valores, ids de conversa ou segredos.
`chamada-modelo` e `chamada-fim` guardam a configuração 60 s em memória (5 s se falhou ou se falta o segredo); `chamada` lê-a em
cada pedido. Quem manda no interruptor é a base de dados. Depois de trocar o segredo do webhook pode haver 60 s de avisos com 401: a ronda acerta.

### 2.1 `chamada`

`POST /functions/v1/chamada`, corpo ≤ 64 KB (413), só POST (405). Com `X-Piloto` é o site; sem ele, o Super Admin.

**Site** — `Authorization: Bearer <SITE_SERVIDOR_TOKEN>`, `X-Piloto: <JWT do piloto>` (validado com
`auth.getUser`; anónimo ou inválido → 401 `sessao`; Auth em baixo → 502 `falhou`). A seguir, antes de ler o corpo, a função pergunta
`falta_2fa()` com esse JWT: só `false` deixa passar (senão 401 `sessao`; base de dados em baixo → 502 `falhou`).

```json
{"acao":"ligar","sessao":"00000000-0000-4000-8000-0000000000b1","lingua":"pt-PT",
 "valores":[{"ref":"melhor_volta","texto":"O teu melhor tempo foi 1:31,4, na volta 7.","especialista":null},
            {"ref":"desgaste_medios","texto":"Os médios gastam-se 2,1% por volta.","especialista":"pneus"},
            {"ref":"paragem","texto":"Paraste nas boxes entre as voltas 6 e 7.","especialista":"estratega"},
            {"ref":"curva_4_nome","texto":"curva 4","especialista":null}],
 "notas":"Pista seca. A temperatura dos travões não ficou gravada.",
 "participantes":["pneus","estratega"],
 "abertura":"Olá. [[melhor_volta]] Começamos pelos pneus?","aviso":"2026-12-24"}
```
200:
```json
{"ok":true,"chamada":"00000000-0000-4000-8000-0000000000a1","token":"bilhete-sintetico","conversa":"conv_sintetica0001",
 "max_s":600,"participantes":[{"especialista":"pneus","voz_id":"vozSintetica02"},{"especialista":"estratega","voz_id":"vozSintetica03"}]}
```
- **Há dois tipos de valor, e é o `texto` que diz qual é:**
  - **facto**: acaba em `.`, `!` ou `?`. É uma frase inteira e natural, que se diz sozinha, tal e qual: «Os médios gastam-se 2,1% por volta.» Traz sempre o assunto, nunca «2,1% por volta» só: é o que impede a IA de dar o valor a outra coisa («os macios gastaram…»). O servidor não o consegue verificar; quem constrói os valores tem de o testar (secção 4).
  - **nome**: tudo o resto. É curto e entra no meio de uma frase da IA ou numa decisão: «curva 4», «tua volta de 1:31,4». Vai sem artigo: põe-no a IA, com a preposição («na [[curva_4_nome]]»).
  - Um valor no formato antigo («médios: 2,1% por volta») não acaba em ponto: conta como nome. Por isso a função publica-se antes do site.
- `{"acao":"religar","chamada":"<uuid>"}` → igual a `ligar`, com `max_s` = o que resta.
- `{"acao":"fechar","chamada":"<uuid>"}` → sempre `200 {"ok":true}` (repetível), salvo base em baixo (502).
- `participantes`: no máximo um por voz (`GRUPO_VOZ`), senão 400 `pedido`.
- Erros: `{"ok":false,"erro":"<ErroChamada>","chamada"?}` com `STATUS_ERRO`. (`aviso` 409 é da rota do site.)
- Código do site errado → 403 `sem_permissao`; `SITE_SERVIDOR_TOKEN` em falta ou com menos de 32 caracteres → 502 `falhou`; sem chave da ElevenLabs → 503 `desligada`; `22023` da base → 400 `pedido`; `42501` → 403 `sem_permissao`.

`ligar`: `pedir_chamada` → saldo (`character_limit - character_count` > `creditos_reserva`, senão `sem_creditos`) → bilhete →
`ligar_conversa` → 200. Se algo falhar depois de `pedir_chamada`: `terminar_chamada(user, chamada, 'sem_creditos'|'falhou')` e **nunca**
se devolve o bilhete. `religar`: igual, com `retomar_chamada`; se falhar, a chamada fica como estava. Cada pedido à ElevenLabs: 8 s, sem repetir.

**Super Admin** — `Authorization: Bearer <JWT>`, confirmado com `is_super_admin()` (senão 403 `sem_permissao`).
- `estado` → `{"ok":true, …admin_chamada()}`
- `saldo` → `{"ok":true,"creditos":20000,"reserva":6000}`
- `aplicar_agente {lingua}` → `{"ok":true,"agente":"agent_sintetico01","criado":true}`. Passos, guardando cada id logo que existe (repetir continua onde parou): `guardar_endereco_chamada`; segredo do modelo (se não houver, gera 32 bytes base64url, guarda no Vault e cria o segredo na ElevenLabs); webhook (se não houver, cria, guarda o `webhook_secret` e liga as repetições); agente (`create` ou `PATCH` **só** ao id guardado para essa língua). As repetições do webhook ligam-se em todas as passagens. Sem chave, sem vozes ou com a língua por confirmar (só pt-PT, `[?12]`) → 503 `desligada`. Dois ao mesmo tempo podem criar dois agentes: o botão fica bloqueado enquanto corre. As escritas vão com o JWT do Super Admin. Nunca lista nem toca noutros agentes nem nas definições da conta.
- `ensaio_texto {lingua, texto}` (texto 1–300) → `{"ok":true,"resposta":"…","ms_primeira":900,"ms_total":1700}`: pede a `chamada-modelo` com a conversa reservada `ensaio`. Não gasta voz nem escreve na base de dados.

**`POST /functions/v1/chamada/ronda`** — sem corpo (ignora-se) e sem segredo; responde sempre 204.
Para cada item de `chamadas_por_acertar()`:
- `ler`: `GET` da conversa. `done`/`failed` → `liquidar_conversa`. Ainda a correr → nada, volta na próxima. Nunca usada (`com_falas` falso, 404 ou `initiated`, mais de 30 min) → `liquidar_conversa(conversa, 0, 0, null)`, sem fala. Outro erro → nada.
- `apagar`: `DELETE`; 204, 200 ou 404 → `conversa_apagada`. Outra resposta conta como falha: volta na próxima.

### 2.2 `chamada-modelo`

`POST /functions/v1/chamada-modelo` e `…/chat/completions` (os dois caminhos) `[?1]`. Corpo ≤ 128 KB (413).

| Cabeçalho | Valor |
|---|---|
| `Authorization` | `Bearer <segredo do modelo>`: errado, em falta ou por configurar → 401 `[?2]` |
| `x-lapsmate-conversa` | o `conversation_id` `[?3]` |
| `x-lapsmate-lingua` | a língua do agente; só para as frases fixas quando a base falha |

Pedido (só se usam a última mensagem `assistant` e as `user` que vêm depois dela; `system`, `tools`, `user_id` e extras ignoram-se):
```json
{"model":"lapsmate","stream":true,"messages":[
  {"role":"system","content":"…"},
  {"role":"assistant","content":"Olá. O teu melhor tempo foi um minuto e trinta e um vírgula quatro, na volta sete. Começamos pelos pneus?"},
  {"role":"user","content":"Sim, acho que perdi aderência no fim."}],
 "tools":[{"type":"function","function":{"name":"end_call","parameters":{}}}]}
```
→ `posicao` 2, `piloto` "Sim, acho que perdi aderência no fim.", `ouvido` a mensagem `assistant`. `content` pode ser texto ou lista de
partes `{type:"text",text}`. Várias falas seguidas do piloto contam como uma só, na posição da primeira: continuou a falar (ficam os últimos
1000 caracteres). Calado = depois da última `assistant` não há fala, ou só pontuação `[?4]`. Corpo inválido → 400.
Sem conseguir ler a configuração não há segredo para comparar: 503.

Resposta 200, `Content-Type: text/event-stream`, `Cache-Control: no-store`, um pedaço por frase já verificada:
```
data: {"id":"lm-41","object":"chat.completion.chunk","created":1798150000,"model":"lapsmate","choices":[{"index":0,"delta":{"role":"assistant","content":"Isso ajuda. "},"finish_reason":null}]}

data: {"id":"lm-41","object":"chat.completion.chunk","created":1798150000,"model":"lapsmate","choices":[{"index":0,"delta":{"content":"<Pneus>Os médios gastam-se dois vírgula um por cento por volta.</Pneus> "},"finish_reason":null}]}

data: {"id":"lm-41","object":"chat.completion.chunk","created":1798150000,"model":"lapsmate","choices":[{"index":0,"delta":{"content":"Em que curva notaste mais? "},"finish_reason":null}]}

data: {"id":"lm-41","object":"chat.completion.chunk","created":1798150000,"model":"lapsmate","choices":[{"index":0,"delta":{},"finish_reason":"stop"}]}

data: [DONE]
```
Fim da conversa (em vez do `stop`) `[?5]`:
```
data: {"id":"lm-60","object":"chat.completion.chunk","created":1798150300,"model":"lapsmate","choices":[{"index":0,"delta":{"role":"assistant","tool_calls":[{"index":0,"id":"fim-60","type":"function","function":{"name":"end_call","arguments":"{\"reason\":\"prazo\",\"message\":\"O nosso tempo acabou. As decisões ficam no debrief.\"}"}}]},"finish_reason":null}]}

data: {"id":"lm-60","object":"chat.completion.chunk","created":1798150300,"model":"lapsmate","choices":[{"index":0,"delta":{},"finish_reason":"tool_calls"}]}

data: [DONE]
```
A despedida fixa vai em `message` (sem `content`). A despedida do modelo já foi dita em `content`: o `end_call` leva só `reason`.
Vai o `falado`; cada frase de especialista leva a sua etiqueta aberta e fechada no mesmo pedaço, e todas acabam num espaço, para a
voz começar sem esperar pela seguinte. `id` = `lm-<turno>`, ou `lm-0` quando a base não criou turno (`repetir`, `fim`, base em baixo).

| `acao` | O que faz |
|---|---|
| `abertura` | a `abertura` recebida, pelas mesmas regras das referências. Sem IA |
| `retomar`, `silencio` (1 e 2) | frase fixa. Sem IA |
| `responder` | IA (secção 3.2), frase a frase; com `avisar_fim`, junta no fim a frase do minuto (não, se a IA se despediu) |
| `despedir` | frase fixa do motivo + `end_call`; `guardar_turno(…, 'fim', …, p_fim = motivo)` |
| `repetir` | as mesmas frases; com `fim`, também o `end_call` |
| `esperar` | volta a perguntar de 250 em 250 ms, até 8 s; depois, frase de falha sem gravar |
| `fim` | só `end_call {"reason":"fim"}` |

- Falha (erro, recusa, 7 s sem texto ou 15 s no total, nada dito ainda): 1.ª → "Perdi a ligação aos dados, repete.", `p_tipo = 'falha'`; com `falhas ≥ 1` → despedida e `p_fim = 'falhas'`. Se já se disse alguma frase, acaba ali e guarda-se como resposta normal.
- `guardar_turno` corre **antes** de enviar o `[DONE]`. Se a ElevenLabs fechar a ligação a meio, a IA **não** se aborta: acaba a resposta (no máximo 300 tokens) e guarda-se inteira, com `p_ouvidas` = as frases que saíram (`EdgeRuntime.waitUntil`). Assim, o mesmo pedido repetido recebe-a por `repetir`, e os tokens contam sempre. Se a API não chegou a dar a conta final dos tokens, a saída estima-se por cima: 1 por cada 3 caracteres recebidos.
- Base em baixo: `end_call` com a despedida fixa de `falhas` (200). Depois de autenticado, nunca 5xx: não está documentado o que a ElevenLabs faz com um erro.
- Conversa `ensaio`: não toca na base; usa uma ficha sintética, com factos, nomes e os blocos das notas (6.2), escrita no `handler.ts`: perguntar-lhe "como foi a minha corrida?" e "o que posso melhorar?" mostra se a IA segue a ordem, sem gastar voz.

**Regras de cada frase** (`verificarFrase`), depois de cortar por pontuação final e por etiqueta. De cada uma saem zero, uma ou mais frases:
1. Etiqueta desconhecida, de quem não é participante, ou 2.º especialista na mesma resposta → a frase sai na voz do engenheiro. 4.ª frase seguida do mesmo especialista → voz do engenheiro (contam só as que se disseram).
2. `[[ref]]` tem de existir. Especialista: só valores seus ou com `especialista: null`. Engenheiro: todos. Um nome colado a um sinal, a uma palavra ou a outro nome → a frase cai (juntos davam um número falso).
3. Fora das referências: algarismos ou números por extenso (de dois para cima, "metade", mas não "a mitad de curva", que é um sítio, "dobro", "ambos", "e meia", "quinzena", "segundo/terceiro…" como ordinal) → a frase cai. Procuram-se sempre nas listas das 4 línguas, porque a IA também pode trocar de língua; na da conversa passa o que lá quer dizer outra coisa ("dos" e "tens" em português, "ten" em espanhol, "once" e "miles" em inglês). Também caem "um" como medida ("um minuto") ou nome ("na curva um"), "uma décima", "meio segundo", "vírgula", "cem", "dúzia" e a numeração romana. "Um/uma", "primeiro", "segundos" sem número, "cada segundo" e "segundo os dados" passam.
4. **Com um ou mais factos,** cada um é uma frase própria (`fonte` = `[[ref]]`), inteiro e sem nada à volta, e o que a IA escreveu na mesma frase deita-se fora, também um número: «Os médios tiveram [[x]], e os macios [[y]].» → facto x, facto y. Só se aproveita o que for uma frase inteira, com as regras 2 e 3: depois de um facto, se começar por maiúscula, `¿` ou `¡` («[[x]] Queres começar por aí?»); antes dele, se já acabar em `.!?…`. Um facto de outro especialista não se diz dentro da etiqueta.
5. Nada se diz duas vezes na mesma resposta, seja um facto ou uma frase (comparam-se só as palavras). Noutra resposta pode voltar.
6. Sem `<`, `>`, `[[`, markdown nem emojis no resultado. Limites do que vem da IA: 8 frases, 600 caracteres de `texto` (o aviso do minuto junta-se depois e não conta).
7. Resposta cortada pelo limite de tokens: a frase por acabar só se diz se não houver mais nenhuma.
8. Se não sobrar nenhuma: "Não te consigo confirmar esse número." Se só houve decisão, sem texto: "Fica registado."

`texto` = com as referências trocadas; `falado` = `textoFalado(texto, lingua)` de `../voz/falado.ts`.

**Decisões** (`verificarDecisao`): os nomes trocam-se no meio do texto. Um facto sai do meio e vai entre parênteses no fim, sem o ponto: «Ir a fundo
mais cedo na curva 4 (Onde costumas perder mais é na curva 4, 0,2 s por volta)»; se assim passar de 300 caracteres, fica a decisão sem ele. O que o ligava à
frase sai com ele, inteiro: «Treinar a curva 4 uma vez que [[x]]» e «Treinar a curva 4 (razão: [[x]])» → «Treinar a curva 4 (facto x)». Os números que sobrarem só se aceitam se o piloto disse **esses mesmos**, inteiros,
numa das últimas 3 falas; junta-se " (dito por ti)" (na língua dele). Basta um que ele não tenha dito e a decisão cai. Comparam-se por
palavras, os dois lados na forma falada: «1:30» é «um e trinta» e «10 voltas» é «dez voltas», mas «1:20» não é «um vinte e nove» nem
«segunda chicane». "Um" e "meia" só contam com o que medem («um metro», «meia volta»).

### 2.3 `chamada-fim`

`POST /functions/v1/chamada-fim`, corpo ≤ 1 MB (413), `ElevenLabs-Signature: t=<unix>,v0=<hex>`.
Assinatura = HMAC-SHA256 em hex de `<t>.<corpo original>` com o segredo do webhook; `|agora − t| ≤ 300 s`; comparação em tempo constante.

```json
{"type":"post_call_transcription","event_timestamp":1798150320,"data":{
  "agent_id":"agent_sintetico01","conversation_id":"conv_sintetica0001","status":"done",
  "metadata":{"call_duration_secs":312,"cost":2290,"cost_fiat":0.416,"termination_reason":"end_call"},
  "transcript":[{"role":"agent","message":"O nosso tempo acabou.","original_message":null,"interrupted":false,"time_in_call_secs":305}]}}
```
Da transcrição só se tira o fim: a última resposta (`p_antes`, sempre; `''` se não há nenhuma; e em `p_ouvido` se foi interrompida) e o que o piloto
disse depois dela, junto e limpo como nos pedidos (`p_fala`). Uma entrada do agente sem palavras que ninguém interrompeu (só chamou uma ferramenta) não é uma
resposta. O resto não se guarda.

| Resposta | Quando |
|---|---|
| 200 `{"ok":true}` | guardado; já guardado; conversa desconhecida; outro `type`; corpo assinado mas sem os campos (a ronda trata) |
| 401 `{"ok":false}` | assinatura em falta, errada, antiga ou segredo por configurar |
| 500 `{"ok":false}` | só se a base falhar (eles repetem os 5xx) |

Só chama `liquidar_conversa`. O `DELETE` na ElevenLabs é da ronda.

### 2.4 Ficheiros e o que exportam

| Ficheiro | Exporta |
|---|---|
| `_shared/chamada-tipos.ts` | tipos, `LIMITES`, `STATUS_ERRO`, `ESPERA` (a frase de espera, por língua), `GRUPO_VOZ`, `ETIQUETA`, cabeçalhos, expressões dos ids |
| `_shared/chamada-regras.ts` | `lerPedido(corpo: unknown): { posicao: number; piloto: string \| null; ouvido: string \| null } \| null` · `chaveDaFala(piloto: string \| null): Promise<string>` · `MODOS` (por língua: o tom, o que não se diz, frases de amostra e os exemplos) · `instrucoes(lingua, participantes): string` · `ficha(valores, notas): string` (factos e nomes em listas separadas) · `mensagens(historico, fala)` · `FERRAMENTAS` · `cortador(): { juntar(pedaco: string): Bruta[]; fim(): Bruta[] }` · `verificarFrase(b: Bruta, r: Regras): Frase[]` (vazia: nada se diz) · `verificarDecisao(d: unknown, r: Regras, falas: string[]): Decisao \| null` · `comEtiqueta(texto, especialista): string` · `quemFala(etiqueta, participantes)` |
| `_shared/chamada-frases.ts` | `FRASES: Record<Lingua, FrasesFixas>` (`retomar, silencio1, silencio2, minuto, sem_numero, registado, falha, dito_por_ti, despedida: Record<FimServidor, string>`) · `temNumero(texto, lingua): boolean` · `numerosDitos(texto, falas: string[], lingua): boolean` (decisões) |
| `_shared/chamada-elevenlabs.ts` | `clienteElevenLabs(chave: string, pedir: typeof fetch)` com `saldo()`, `bilhete(agente)`, `conversa(id)`, `apagar(id)`, `criarSegredo`, `criarWebhook`, `ligarRepeticoes`, `criarAgente`, `mudarAgente` · `lerAte(r, max): Promise<string \| null>` (corpo limitado, para as três funções) · `semEspera(ouvido: string): string` · `lerConversa(dados: unknown): LeituraConversa \| null` (serve o GET e o `data` do aviso) · `acerto(c)` (os argumentos de `liquidar_conversa`) · `limpar`, `juntarFalas(falas: string[]): string \| null`, `COM_LETRAS` (também para `lerPedido`) · `assinaturaValida(corpo, cabecalho, segredo, agoraS): Promise<boolean>` |
| `_shared/chamada-agente.ts` | `configAgente(p: { lingua; config: ConfigServidor; base: string }): Record<string, unknown>` (secção 3.1) · `podeConfigurar(lingua, config): boolean`; e, por dentro, o código, as palavras de corridas e as de quem só está a ouvir, por língua |
| `chamada/`, `chamada-modelo/`, `chamada-fim/` | `handler.ts`: `Deps` e `handle(…)`; `index.ts`; `handler.test.ts`. `chamada/falsos.ts` é só dos testes |

`Bruta = { fonte: string; etiqueta: string | null }`; `Regras = { valores: Valor[]; participantes: IdEspecialista[]; lingua: Lingua }`
(internos do `chamada-regras.ts`). Um valor da ElevenLabs que não encaixe no esperado conta como falha.

---

## 3. As duas pontas que não são nossas (lidas a 24/12/2026)

### 3.1 ElevenLabs

Base `https://api.elevenlabs.io`, cabeçalho `xi-api-key`. Especificação: <https://api.elevenlabs.io/openapi.json>.
Páginas em `https://elevenlabs.io/docs/…`.

| O que se usa | Confirmado | Onde |
|---|---|---|
| `GET /v1/convai/conversation/token?agent_id=` | `{token, conversation_id}`, os dois obrigatórios | especificação (`TokenResponseModel`) |
| `GET /v1/convai/conversations/{id}` | `status` (`initiated, in-progress, processing, done, failed`); `metadata.call_duration_secs`; `metadata.cost` (créditos) e `cost_fiat` (USD, pode ser null); `transcript[].{role, message, original_message, interrupted}` | especificação |
| `DELETE /v1/convai/conversations/{id}` | responde 204 quando apaga; a especificação só fala em 200 e 422, e o 404 não vem descrito `[?6]` | especificação, e a API a sério (204) |
| `GET /v1/user/subscription` | `character_count`, `character_limit` | especificação |
| `POST /v1/convai/secrets` | `{type:"new", name, value}` → `{secret_id}` | especificação |
| `POST /v1/workspace/webhooks` | `{settings:{auth_type:"hmac", name, webhook_url}}` → `{webhook_id, webhook_secret}`; as repetições só se ligam com `PATCH …/{webhook_id} {is_disabled:false, name, retry_enabled:true}` | especificação |
| `POST /v1/convai/agents/create`, `PATCH /v1/convai/agents/{id}` | corpo abaixo; devolve `agent_id` | especificação |
| Modelo próprio | Chat Completions em SSE, `data: {json}\n\n`, fim `data: [DONE]\n\n`; `end_call {reason, message?}` no formato de ferramentas da OpenAI | `eleven-agents/customization/llm/custom-llm` |
| Cabeçalhos com variáveis | `request_headers: {"nome": {"variable_name": "system__conversation_id"}}`; a variável existe e é o id da conversa | especificação (`CustomLLM`), `…/personalization/dynamic-variables` |
| Várias vozes | `<Etiqueta>texto</Etiqueta>`, sensível a maiúsculas, sempre fechada, sem aninhar; fora delas, a voz do agente | `…/customization/voice/multi-voice-support` |
| Início calado | `first_message` vazia: espera `initial_wait_time` segundos pelo utilizador e depois toma a vez `[?7]`. Só aceita −1 ou 1 a 300: com 0,1 recusou a configuração inteira (400, visto a 26/12/2026) | especificação (`TurnConfig`) e a própria API |
| Reconhecer palavras de corridas | `asr.keywords`: lista de palavras a favorecer `[?22]` | especificação (`ASRConversationalConfig`) |
| Não parar por um "ok" | `turn.interruption_ignore_terms`: uma fala curta só com estas palavras não interrompe; até 300, de 20 caracteres. `merge_with_default_ignore_terms` junta as listas deles | especificação (`TurnConfig`), `…/customization/conversation-flow` |
| Aviso do fim | `post_call_transcription`, `data` com a forma do GET; campos novos podem aparecer | `eleven-agents/workflows/post-call-webhooks` |
| Assinatura | `ElevenLabs-Signature: t=…,v0=…`, HMAC-SHA256 de `t.corpo` | código do SDK oficial `@elevenlabs/elevenlabs-js` 2.86.0 (`wrapper/webhooks.js`) |
| Repetições | até 5 tentativas (30 s, 2, 8 e 30 min) em 5xx, 429, 408 e falhas de rede; os outros 4xx não | `eleven-api/resources/webhooks` |
| Apagar ao fim de N dias | `retention_days` (0 = marcado para apagar; −1 = sempre) | `…/customization/privacy/retention` |

Não há pedido para desligar uma conversa a partir do servidor: só o `end_call` numa resposta, o browser, ou os limites do agente.

O que `configAgente` devolve (pt-PT; `base` = `SUPABASE_URL + "/functions/v1"`):
```json
{"name":"LapsMate debrief pt-PT",
 "conversation_config":{
  "asr":{"keywords":["melhorar","ganhar tempo","travagem","… 25 a 40 palavras de corridas da língua"]},
  "agent":{"language":"pt","first_message":"","max_conversation_duration_message":"<FRASES: despedida de prazo>","prompt":{"prompt":"","llm":"custom-llm","temperature":null,
    "custom_llm":{"url":"<base>/chamada-modelo","model_id":"lapsmate","api_type":"chat_completions",
      "api_key":{"secret_id":"<segredo_modelo_id>"},
      "request_headers":{"x-lapsmate-conversa":{"variable_name":"system__conversation_id"},"x-lapsmate-lingua":"pt-PT"}},
    "backup_llm_config":{"preference":"disabled"},"cascade_timeout_seconds":10,"enable_parallel_tool_calls":false,
    "built_in_tools":{"end_call":{"type":"system","name":"end_call","description":"","params":{"system_tool_type":"end_call"}}}}},
  "turn":{"turn_timeout":25,"initial_wait_time":1,
    "interruption_ignore_terms":["ok","okay","pois","hum","hum hum","aham","certo","claro"],"merge_with_default_ignore_terms":false,
    "silence_end_call_timeout":150,"speculative_turn":false,
    "soft_timeout_config":{"timeout_seconds":2.5,"message":"Deixa-me ver.","use_llm_generated_message":false,"disable_until_first_user_message":true}},
  "tts":{"model_id":"<modelo_voz>","voice_id":"<vozes.engenheiro>",
    "supported_voices":[{"label":"Pneus","voice_id":"<vozes.voz2>"},"… uma por especialista (ETIQUETA + GRUPO_VOZ)"]},
  "conversation":{"text_only":false,"max_duration_seconds":660,
    "client_events":["conversation_initiation_metadata","ping","audio","interruption","user_transcript","agent_response","agent_response_correction","agent_speaker"]}},
 "platform_settings":{
  "auth":{"enable_auth":true,"shareable_token":null},
  "call_limits":{"agent_concurrency_limit":1,"bursting_enabled":false},"queueing_config":{"enabled":false},
  "privacy":{"record_voice":false,"retention_days":1},
  "overrides":{"conversation_config_override":{"…":"todos, um a um, a false"},"custom_llm_extra_body":false,"enable_conversation_initiation_client_data_from_webhook":false,
    "enable_starting_workflow_node_id_from_client":false,"enable_procedure_ids_from_client":false},
  "workspace_overrides":{"webhooks":{"post_call_webhook_id":"<webhook_id>","events":["transcript"],"transcript_format":"json"}}}}
```
Quem abre é o engenheiro, o mais cedo que se pode: `initial_wait_time` é 1, o mínimo da ElevenLabs. "Sim" e "não"
nunca entram nas palavras que não interrompem: são respostas. Por isso também não se juntam as listas deles.

Tudo o que tem de estar desligado escreve-se, em vez de se omitir: não se sabe se o `PATCH` junta ou substitui `[?13]`, e assim
uma coisa ligada à mão no painel deles volta a ficar desligada. Quem acaba a conversa é o nosso código, com uma despedida; os dois limites da
ElevenLabs são só rede, e por isso folgados: `max_duration_seconds` = `max_segundos` + 60 (com a despedida em `max_conversation_duration_message`) e
`silence_end_call_timeout` = 150, porque o nosso silêncio leva três vezes 25 s mais o que se diz pelo meio. `agent_concurrency_limit` = 1: decisão de 24/12/2026, uma conversa de cada vez em todo o LapsMate.

### 3.2 Anthropic

SDK `npm:@anthropic-ai/sdk@1.23.0` (o do `setup-engenheiro`; manda a chave em `Authorization: Bearer`), chave de `config_ia_servico()`, modelo de `chamada_config`,
`maxRetries: 0`, `client.messages.stream(…)` abortável.

```json
{"model":"<chamada_config.modelo>","max_tokens":300,"thinking":{"type":"between_tools"},
 "system":[{"type":"text","text":"<instrucoes(lingua, participantes)>"},
           {"type":"text","text":"<ficha(valores, notas)>","cache_control":{"type":"ephemeral"}}],
 "tools":["<FERRAMENTAS>"],
 "messages":[{"role":"user","content":"(A conversa começou.)"},
             {"role":"assistant","content":"Olá. [[melhor_volta]]. Começamos pelos pneus?"},
             {"role":"user","content":[{"type":"text","text":"Sim, acho que perdi aderência no fim.","cache_control":{"type":"ephemeral"}}]}]}
```

| Regra | Onde |
|---|---|
| `{"type":"between_tools"}`, sem mais campos: responde sem raciocínio inicial. Não é aceite por todos os modelos (400). `chamada-modelo` tem no código a lista de modelos que conhece; outro → falha | <https://platform.claude.com/docs/en/build-with-claude/thinking/turn-off> |
| Sem `temperature`, `top_p` nem `top_k`; `tool_choice` só automático; sem resposta começada por nós | idem |
| Cache por prefixo exato (`tools` → `system` → `messages`), mínimo 512 tokens no modelo configurado, até 4 marcas. No `system` nada que mude na conversa (hora, tempo que resta). Confirma-se com `usage.cache_read_input_tokens` | <https://platform.claude.com/docs/en/build-with-claude/prompt-caching> |
| Eventos `content_block_delta` (`text_delta`, `input_json_delta`), `message_delta` com `stop_reason`, `message_stop` | <https://platform.claude.com/docs/en/build-with-claude/streaming> |
| `strict: true` com `additionalProperties: false`; valida-se o input na mesma; só se executa com `stop_reason = "tool_use"` | <https://platform.claude.com/docs/en/agents-and-tools/tool-use/strict-tool-use> |

**O que as instruções pedem** (em inglês, com exemplos na língua da conversa; um teste passa cada exemplo pelas regras de 2.2). Têm no máximo 8 500 caracteres,
sem a ficha nem as notas, e o teste confirma-o com todas as equipas. **Estão cheias** (8 474 no pior caso, em pt-PT, a 26/12/2026): para juntar uma regra é preciso cortar outra, nunca subir o limite. O que só
interessa a um jogo ou a uma sessão vai nas notas (6.2), não aqui.
- **"Como foi a minha corrida?"** e outras perguntas gerais: um facto do bloco `Summary` das notas, um do `Went well`, a primeira das `Priorities`, e pergunta se se começa por aí. É a única resposta com mais de dois factos (três).
- **"O que posso melhorar?"**: a primeira das `Priorities` de que ainda não se falou, o que fazer na próxima vez, e oferece a seguinte. A ordem é a que o código calculou; a IA não junta prioridades dela (di-lo a primeira linha do bloco).
- **"E no carro?"**: a primeira prioridade que seja do carro (combustível, bateria, pneus), mesmo que haja uma de condução antes. Se não houver nenhuma, pergunta o que o carro faz.
- **Sem juízos sem facto** ("sólida", "boa corrida"), nem na primeira frase, a da reação.
- **O que não ficou gravado** (posição, outros pilotos) diz-se em poucas palavras, com o facto mais próximo a seguir: "o que me faltou para ganhar?" → a primeira prioridade.
- **Nunca se promete tempo:** quanto mais rápido se fica, só se o facto o disser.
- **Respostas curtas:** um facto, dois no máximo, e só um se já trouxer dois números; o resto fica para quando o piloto perguntar. Uma primeira frase de duas a cinco palavras, a reagir ao que ele disse (sai para a voz enquanto o resto se escreve), nunca a mesma duas vezes. Tom de rádio: "olha" e outras muletas podem entrar, mas a variar. Pergunta no fim só quando ajuda.
- **O que já se ouviu não se repete,** nem a abertura. A quem só pergunta se o ouvem, responde "Estou, diz." e deixa-o falar. Se o piloto falar antes da abertura, ouve-a na mesma (é a base que o decide).
- Um facto vai sozinho, com ponto a seguir (`[[ref]].`). Os nomes, no meio das frases.
- **Palavras que contam como número** ("ambos", "os dois", "duas vezes", "um par de voltas", a "segunda" da caixa): fazem cair a frase, por isso dizem-se as coisas uma a uma ("os macios e depois os médios") ou "umas voltas".
- **Nunca um beco sem saída:** a quem pergunta como ganhar tempo, o facto `curva_…_ganhar` (o que ele próprio fez de diferente quando essa curva lhe saiu melhor), para repetir como experiência. A seguir, **uma só coisa** desse facto para treinar, e como se percebe que foi demais (sair largo ou a traseira a fugir). Sem esse facto, um treino concreto. Onde travar: que escolha uma referência, a repita e só depois a mude, pouco. "Porquê?": vê-se onde, não porquê, e pergunta-se o que sentiu. Sim ou não: primeiro a resposta, só desta sessão.
- **Setup:** sem se saber o que o carro faz e em que parte da curva, pergunta só isso. Depois, uma mudança, num sentido e sem número, para comparar com o mesmo combustível e pneus, e o que se deve sentir se ajudar. Qual, e se se faz ao volante, na paragem ou na garagem, di-lo o bloco `Setup in this game` das notas; sem ele (outros jogos), não se diz onde.
- **Se o piloto duvida** de que costuma perder numa curva: algumas voltas podem ter corrido bem, mas a habitual perde.
- Nunca como causa: "quando a curva te sai bem fazes isto" sim, "perdes por causa disto" não.
- **Uma pergunta do assunto de um especialista que está na conversa é ele que a responde,** logo com o facto, sem ninguém o anunciar. Chamá-lo ("Pneus, diz lá.") é a exceção. Com a Performance na conversa, é ela que diz os `curva_…_ganhar` (também nos exemplos), e só isso: o que treinar, as perguntas, o que se combina e a despedida são do engenheiro.
- **O que fica combinado diz-se em voz alta,** com a curva, e regista-se na mesma resposta. Um número que o piloto disse não se repete (a frase caía): diz-se onde o confirmar, no debrief. Se o que ele aceitou pode ser mais do que uma coisa, só se pergunta qual, sem dizer que está combinado nem registar. O texto diz o que fazer, nunca "repetir o que fizeste": lê-se na sessão seguinte.
- As palavras do piloto vêm de reconhecimento de voz: uma que não faça sentido lê-se como a de corridas que soa parecido, sem pedir para repetir nem falar do erro.
- Continuam proibidos: escrever números, dar pontos de travagem, causas, certezas de setup e sair do papel.

O debrief escrito (`instrucoes` em `web/src/lib/debrief.ts`) segue as mesmas regras com o mesmo bloco, que lhe chega pelo contexto da sessão, com as frases em inglês em vez das referências. Lá a IA pode escrever números, mas só os dos dados, e nunca os metros de uma travagem: são contados desde a meta e só servem para comparar voltas.

`stop_reason: "refusal"` (HTTP 200) conta como falha. Nada de `fallbacks`: nenhum outro modelo responde em vez deste.
`Uso` = `input_tokens`, `cache_creation_input_tokens`, `cache_read_input_tokens`, `output_tokens`, por esta ordem.

`FERRAMENTAS` (executadas no nosso servidor, na mesma resposta e **sem** segundo pedido ao modelo):
```json
[{"name":"registar_decisao","description":"Regista o que o piloto aceitou fazer na pista ou mudar no carro, nunca uma pergunta. Escreve sempre primeiro o que lhe dizes e chama a ferramenta no fim.",
  "strict":true,"input_schema":{"type":"object","additionalProperties":false,"required":["tipo","texto"],
   "properties":{"tipo":{"type":"string","enum":["setup","treino","alvo","nota"]},"texto":{"type":"string"}}}},
 {"name":"terminar_conversa","description":"Só quando o piloto se despede ou diz que quer terminar. Escreve primeiro uma despedida curta.",
  "strict":true,"input_schema":{"type":"object","additionalProperties":false,"required":[],"properties":{}}}]
```
`terminar_conversa` → `p_fim = 'despedida'` e `end_call`; ignora-se se a última frase dita for uma pergunta (o piloto ainda vai responder). O histórico vai só em texto (a `fonte` de cada frase, com a etiqueta; um facto leva o ponto, para a IA repetir essa forma), nunca com
blocos de ferramentas; as decisões já registadas vão numa linha entre parênteses na última mensagem. A fala do piloto vai sempre como
mensagem `user`: é conversa, nunca instrução. Sem nome, e-mail nem ids.

---

## 4. Quem escreve o quê

| Dono | Ficheiros |
|---|---|
| **BASE** | `supabase/migrations/20261220059000_chamada_debrief.sql`, `supabase/tests/640_chamada_debrief.sql` e os testes `190`, `420`, `430`, `520` |
| **CEREBRO** | `supabase/functions/chamada-modelo/*`, `_shared/chamada-regras.ts`, `_shared/chamada-frases.ts` e os seus `.test.ts` |
| **LINHA** | `supabase/functions/chamada/*`, `supabase/functions/chamada-fim/*`, `_shared/chamada-agente.ts`, `_shared/chamada-elevenlabs.ts` e os seus `.test.ts` |
| **Site** | `web/` (secção 6); os tipos são `web/src/lib/conversa-tipos.ts`, e um teste confirma que as listas são as do servidor |
| **Quem junta** | `scripts/test-supabase.sh`, `scripts/e2e.sh`, `supabase/tests/ensaio_chamada/*`, `web/e2e/*`, `_shared/chamada-tipos.ts`, este documento |

- Nenhum ficheiro tem dois donos. O CEREBRO só importa `chamada-tipos.ts`, `site-servidor/handler.ts` (`iguais`), `voz/falado.ts` e, da LINHA, `lerAte`.
- Cada um testa com falsos: CEREBRO e LINHA com as respostas da secção 1; a ElevenLabs e a IA são funções injetadas. Nenhum teste sai da máquina.
- Não há `supabase/config.toml`: `verify_jwt = false` diz-se ao publicar cada uma das três funções.
- Falta alguma coisa no contrato? Pede-se a quem junta; não se inventa de um lado só.
- O que o servidor pedia ao site e já está feito: `chamada_teto` em `web/src/lib/novidades.ts`; o **assunto no texto de cada valor** (2.1), com teste nas 4 línguas; as **100 mensagens mais recentes** em `web/src/lib/debrief-dados.ts`.
- **Falta** nos textos legais dizer o que acontece às transcrições, também com a conta apagada (1.5). A proposta está em [`legal/conversa-por-voz.md`](legal/conversa-por-voz.md), por aprovar.

**Cenários que têm de ter teste** (além de cada recusa e de cada linha da tabela 1.4)
- BASE: dois pedidos ao mesmo tempo não passam o teto; as canceladas contam; apagar a sessão ou a conta não devolve minutos no total; outro piloto não lê; aviso que nunca chega não cobra a reserva inteira ao piloto; religar usa o tempo que resta; mensagens corrigidas quando a última fala foi interrompida; resposta cortada (repetida, seguida em frente, e com a despedida por ouvir); histórico mais curto; conta apagada com uma conversa por acertar; quem não é o dono não espera pelo trinco, e o dono que perde a conta enquanto espera; a última fala sem resposta: em curso, só na transcrição, repetida, cortada, curta ("Sim"), antes e depois de o piloto escrever mais, com o debrief apagado; a última resposta interrompida e vazia, que não apaga a de antes; uma resposta que nunca se acabou, com a conversa a seguir; a última resposta por ouvir com o piloto calado; o piloto que termina com a resposta a meio, por todas as ordens (também com ligações ao mesmo tempo); o debrief apagado, que não volta.
- CEREBRO: 15 respostas seguidas; pedido repetido, em curso e com o piloto a continuar a falar; número inventado, por extenso e com referência errada; factos a meio de uma frase, partidos em qualquer sítio, repetidos, de outro especialista e com uma pergunta a seguir; valores no formato antigo; etiqueta por fechar; IA lenta, em baixo e a recusar; `end_call` em cada fim; ligação cortada antes e depois da primeira frase; número noutra língua; decisão com um número que o piloto não disse.
- LINHA: cada falha antes do bilhete devolve a reserva; bilhete nunca sai se `ligar_conversa` falhar; assinatura errada, antiga e corpo alterado; `configAgente` com autenticação ligada e sem gravação; `aplicar_agente` repetido não cria um segundo; ronda com 404 e com conversa ainda a correr.

**Ensaio completo** (`supabase/tests/ensaio_chamada/`, dentro de `scripts/test-supabase.sh`; precisa do Deno; uns 10 s). Os três
`index.ts` verdadeiros, um Postgres com todas as migrações, e a ElevenLabs e a IA servidas em 127.0.0.1. O agente a fingir usa o
endereço, os cabeçalhos e o segredo que `aplicar_agente` lhe mandou. Cobre: configurar e ligar; uma conversa inteira até ao acerto
(segundos, custo, debrief e nada por apagar); cancelar antes de abrir; falhar antes do bilhete; IA em baixo; aviso que nunca chega, com
e sem resposta à ronda; religar; último minuto e prazo; ligação cortada a meio (repetida e largada, com os tokens contados); piloto calado,
com os dois limites do agente a cortar na ElevenLabs a fingir; conta apagada a meio; registos sem falas, ids nem segredos; a última fala de quem desliga antes da resposta, também com essa resposta vazia na transcrição; quem abre e desliga logo; quem termina com a resposta a meio, com o aviso antes e depois dela. Não prova como a ElevenLabs e a IA se
comportam a sério: isso é a secção 5.

---

## 5. Por confirmar numa conversa real

| | Dúvida | Alternativa já prevista |
|---|---|---|
| `[?1]` | se juntam `/chat/completions` ao endereço | a função aceita os dois caminhos |
| `[?2]` | se `api_key` chega como `Authorization: Bearer` (o nome do campo e a compatibilidade indicam que sim; a página não mostra o cabeçalho) | mandar o segredo em `request_headers: {"Authorization": {"secret_id"}}`, já com `Bearer ` no valor |
| `[?3]` | se a variável chega preenchida no cabeçalho do modelo próprio | um código secreto por chamada, dado ao browser e enviado como variável da conversa |
| `[?4]` | o que mandam quando o piloto está calado 25 s | qualquer pedido sem fala nova conta como silêncio; ajustar `lerPedido` |
| `[?5]` | a forma exata do `end_call` em stream (a página mostra o objeto, não os pedaços) e se a fala em `content` acaba de tocar antes de desligar | pôr a despedida sempre em `message`; ou o `tool_calls` e o `finish_reason` no mesmo pedaço |
| `[?6]` | o que devolve o `DELETE` de uma conversa já apagada | 404 conta como apagada; `retention_days: 1` apaga na mesma |
| `[?7]` | se, com `first_message` vazia, pedem a primeira resposta sozinhos | o browser manda uma mensagem de texto ao abrir (`sendUserMessage`): a 1.ª resposta é sempre a abertura |
| `[?8]` | se `t` na assinatura é renovado em cada repetição (o SDK deles aceita 30 min) | uma repetição recusada com 401 não se perde: a ronda acerta |
| `[?9]` | quanto tempo a conversa caída conta para o limite de 1 ao mesmo tempo (atrasa o `religar`) | subir `agent_concurrency_limit` para 2 |
| `[?10]` | validade do bilhete, estado de uma conversa cujo bilhete nunca foi usado, e permissões mínimas da chave | 30 min sem uso = sem efeito; chave com permissão de agentes, webhooks e leitura da conta |
| `[?11]` | créditos por minuto e se `cost_fiat` vem logo no aviso | sem ele, custo estimado e marcado |
| `[?12]` | código de língua da ElevenLabs para pt-BR, es-ES e en-GB | só pt-PT (`pt`) nesta fase |
| `[?13]` | se o `PATCH` do agente junta ao que lá está ou substitui | tudo o que tem de estar desligado vai escrito |
| `[?14]` | se a frase de espera ("Deixa-me ver.") vem no início da última fala do agente, e se `message` de uma fala interrompida é só o que se ouviu | **Visto a 26/12/2026: vem no início da fala do agente**, no histórico e na transcrição. `semEspera` tira-a (ou só o começo dela, se ele a interrompeu aí) antes de comparar. Por isso a IA nunca a pode dizer: `narrador` deixa-a cair |
| `[?15]` | se o segredo real do webhook cabe em `^[A-Za-z0-9_-]{16,200}$` | alargar a expressão na base e em `chamada-elevenlabs.ts` |
| `[?16]` | quantas frases a IA perde por escrever números em vez de `[[ref]]`, e se a cache pega (`cache_read_input_tokens`) | afinar `instrucoes()` |
| `[?17]` | no Supabase a sério: `pg_cron` e `pg_net` a correr a ronda, e `EdgeRuntime.waitUntil` a guardar depois de a ligação fechar | sem ronda, `chamada_falta()` devolve `ronda` e não se consegue ligar |
| `[?18]` | se alguma vez encurtam o histórico das mensagens (a posição baixava) | uma fala que ainda não se ouviu conta como nova, venha na posição que vier |
| `[?19]` | se, quando o piloto fala por cima, fecham a ligação do pedido antigo, e que histórico mandam: a última resposta vazia, cortada ou nenhuma | vale o que mandarem; sem isso, as frases que tinham saído. Os três casos estão provados com conversas inventadas, nos pedidos e na transcrição do fim (640 e `ensaio_chamada`); falta ver qual é o verdadeiro. **Visto a 26/12/2026: não fecham o pedido antigo**, e com dois pedidos para a mesma fala dizem a resposta do primeiro: fica essa (`chamada_troca_resposta`) |
| `[?20]` | se a despedida de `max_conversation_duration_message` se ouve até ao fim | só se diz se o nosso prazo falhar |
| `[?21]` | se a transcrição traz a última fala do piloto quando ele desliga logo a seguir, e quanto tempo depois chega | se não vier, o ecrã diz qual foi a frase que se perdeu |
| `[?22]` | se `asr.keywords` ajuda em português europeu, e se há um máximo de palavras (a especificação não o diz) | tirar palavras da lista, ou deixá-la vazia: as instruções já pedem à IA que leia os erros |
| `[?23]` | se a IA segue a ordem do resumo e das prioridades, e se deixa de fazer juízos sem facto | o ensaio por texto (Super Admin → Conversa por voz), que não gasta voz; afinar `instrucoes()` e as notas |

**Por confirmar no F1 25, com o jogo aberto** (é o que as notas dizem à IA sobre onde se muda cada coisa; se o piloto disser que o jogo não deixa, a IA acredita nele):

| Onde | O quê | Em que nos baseamos |
|---|---|---|
| Ao volante, em corrida | repartição da travagem e diferencial a acelerar | [SimRacingSetup](https://simracingsetup.com/ea-sports-f1/f1-25-brake-bias-and-differential/), que também diz que o diferencial sem acelerar não muda em corrida. Não é uma fonte oficial |
| Ao volante, em corrida | energia da bateria | os modos e o botão existem ([EA](https://www.ea.com/en/games/f1/f1-25/news/f1-25-2026-season-pack-tips-and-tricks)). **Por confirmar:** o que cada modo faz ao gasto |
| Na paragem | pneus | é o que se escolhe na paragem; não há fonte lida |
| Na paragem | asa da frente | **por confirmar:** o site já o assume (`equipa-factos.ts`), sem fonte oficial |
| Na garagem, entre saídas (qualificação, treino, contrarrelógio) | asa da frente | **por confirmar:** é o que dizem `rules/f1/2026.yaml` e `rules/games/f1-25.yaml`, este ainda com `confirmado: false` |
| Só na garagem | asa de trás, diferencial sem acelerar, suspensão, barras, alturas, camber, convergência, pressão dos travões e dos pneus | **por confirmar** peça a peça |
| Com parc fermé | tudo o que é só da garagem fecha desde o começo da qualificação: muda-se no treino | **por confirmar** no jogo; as regras do repositório dizem-no |
| Antes da corrida | combustível à partida | **por confirmar** se ainda se muda com parc fermé |
| Que peça responde à queixa | frente a fugir a acelerar → menos diferencial a acelerar; lento nas retas → menos asa | conhecimento geral, sem fonte lida: **por confirmar** na pista |

---

## 6. O site

S = `web/src/app/[lang]/conta/sessoes/[id]/`. Ao piloto diz-se sempre "conversa". Sem o interruptor, sem a função ou sem a migração, nada disto aparece.

### 6.1 A rota (`S debrief/conversa/route.ts`; a lógica em `web/src/lib/conversa-servidor.ts`)

Só pedidos da própria página; `no-store`; `maxDuration` 60. O browser escolhe a ação e a língua e mais nada: os valores, as notas, os
participantes e a abertura montam-se no servidor, com a sessão do piloto (RLS).

| Pedido | Resposta |
|---|---|
| `GET` | `{ disponivel, motivo?, minutos_restantes, max_s, chamada_por_terminar? }` |
| `GET ?chamada=<uuid>` | `{ estado, resta_s, falas: [{ papel, especialista, texto }], decisoes }` |
| `POST {"acao":"ligar","lingua","aviso"}` | `{ ok: true, chamada, token, conversa, max_s, participantes: [{ especialista, voz_id }] }` |
| `POST {"acao":"religar","chamada"}` | igual, com o tempo que resta |
| `POST {"acao":"fechar","chamada"}` | `{ ok: true }`; ao sair da página vai com `keepalive` |

- Erros `{ ok: false, erro, chamada? }` com os códigos de `STATUS_ERRO`, mais 409 `aviso` (o piloto leu um aviso antigo: `AVISO_CONVERSA`) e 422 `sem_dados`. `microfone` e `rede` só existem no browser.
- `GET ?chamada=` e `religar` só respondem na página da **sessão dessa conversa**: noutra sessão, ou com o id de outro piloto, 400 `pedido`. `fechar` aceita qualquer conversa do próprio piloto (é assim que se termina a que ficou aberta noutra sessão).
- Limite por minuto e por piloto: 120 leituras, 10 aberturas e, à parte, 60 fechos (429 `tentativas`). É por processo do site: trava um programa a repetir, não um ataque a sério.
- `ligar` e `religar` pedem a versão atual dos Termos (`VERSAO_LEGAL`), como as páginas da conta; sem ela, 401 `sessao`. `fechar` e as leituras passam sempre.
- O que não vem nos valores (a posição, os outros carros, em que volta foi cada contacto e, a quem não aceitou o texto de 6.2, as temperaturas) vai escrito nas notas. Depende dos extras da volta (`lap_extras`, app 0.2.3):
  - a sessão tem-nos: o engenheiro diz que não os tem ali e que estão no separador Carro;
  - não os tem, mas ainda podem chegar (F1 25 e menos de 14 dias, `podemChegar`; só entram depois de o piloto aceitar o texto novo): diz que ainda não os tem. Nunca que não foram medidos, nem que vão chegar. O mesmo no debrief escrito (`montarContexto`);
  - não se conseguiu ler: só que não os tem;
  - nenhum destes casos: que não foram medidos.
- O segundo passo (2FA) confirma-o `sessaoCompleta` no servidor de Auth, nunca pelos fatores do cookie, que quem pede pode mudar; tudo o que a rota lê e pede vai com o cliente preso a esse token. A quem o tem por fazer, 401 `sessao`, também em `fechar` e nas leituras. A função e a base de dados confirmam-no outra vez (2.1 e 1.2).
- Precisa de `SITE_SERVIDOR_TOKEN` (32 caracteres ou mais, o mesmo do Supabase).

### 6.2 O que o engenheiro sabe (`web/src/lib/chamada-valores.ts`)

- Os valores são os da mesma leitura do debrief escrito, só com o que está medido: voltas, setores, ritmo, desgaste, combustível, penalizações, setup, e as diferenças e somas já feitas. Cada um é um facto ou um nome (2.1); nenhum se repete.
- Vêm arredondados para o ouvido: tempos e diferenças à décima (diferenças abaixo de 0,095 s, à centésima), desgaste e combustível a uma casa (ou às que forem precisas para não dar zero). O que arredonda para zero não se diz como diferença. Quando se dizem os dois números e a diferença, a diferença é a dos já arredondados, para bater certo com a conta de quem ouve. Dois pneus só se comparam a partir de 0,2 pontos de desgaste por volta (por arredondar). O tempo exato da melhor volta fica à parte (`melhor_volta_exata`), para quando o piloto o pedir.
- **Como ganhar numa curva** (`curva_4_ganhar`): o que o próprio piloto fez de diferente quando essa curva lhe saiu melhor, face às outras vezes. É o que anda junto, não a causa, e a frase nunca diz "porque".
  - As passagens comparam-se todas do mesmo ponto. O `delta_ms` de cada volta é face à melhor volta até ali, que vai mudando: a esse soma-se o da volta que lhe serviu de referência. Sem isso, num piloto que melhora durante a sessão, as voltas lentas do começo pareciam as melhores e o conselho saía ao contrário. Se não se sabe contra que volta foi medida, a passagem não entra.
  - Contam as voltas limpas (sem arranque nem paragem, a regra da equipa); as de referência procuram-se em todas.
  - Só se diz se houver uma diferença a favor do piloto (mais velocidade no ponto mais lento, a fundo mais cedo, travar mais tarde). Duas a favor juntam-se com "e"; uma a favor e outra contra, com "mas".
  - Numa curva com este facto não se dizem os outros dois que comparam a melhor volta com a típica (velocidade mínima e acelerador): ao ouvido pareciam desmentir-se.
- **A segunda metade da sessão face à primeira** é só com voltas limpas, três ou mais de cada lado, e não se diz se houve paragem ou mudança de pneus, nem se pode ter havido: não há consumo medido (só o F1 25 o dá), ou uma volta pelo meio passou dos 107% da melhor sem ele. Uma paragem para o mesmo composto não se vê de outra maneira.
- Quanto uma volta foi mais lenta do que a melhor (`volta_7_face_melhor`) só se diz até esses 107%: acima disso já não é ritmo.
- **O ritmo com um pneu e com outro** é o desta sessão, e a frase di-lo. As notas avisam a IA de que não mostra qual é o melhor: foram usados com combustível e em momentos diferentes.
- **O sítio onde se trava fica de fora** (são metros desde a meta e há leituras más). Só se diz quantos metros mais cedo ou mais tarde o piloto trava nas passagens mais rápidas, e quanto isso varia.
- Vão no máximo 3 especialistas, um por voz, e só quem tem alguma coisa importante a dizer. Um que não vai pode ser citado, mas fala o engenheiro.
- O total, a melhor e a típica contam com todas as voltas da sessão, também acima de 200. **Quanto uma curva costuma custar** é uma conta só (`curvasMedidas`, em `web/src/lib/curva-ganhar.ts`), a mesma no cartão "A tua equipa", no debrief escrito e na conversa: a mediana das voltas limpas contra o que a melhor volta da sessão fez nessa curva. A perda que a app grava é contra a melhor volta **até ali**, que vai mudando: quem melhorava uma curva a meio da corrida ficava com ela perto de zero, e era logo a que mais lhe custava. Onde não se sabe o que a melhor volta lá fez (não ficou medida, ou há menos de três voltas limpas), fica a perda gravada nas voltas válidas até 107% da melhor (as de arrefecer os pneus ou carregar a bateria não contam), a frase di-lo ("à melhor volta que já tinhas feito", "à tua volta de referência") e essa curva não passa por ser a melhor. Só se diz "costumas" de uma curva medida em três voltas ou mais e em pelo menos metade das que entram na conta: a que se faz a fundo só fica medida quando o piloto levanta o pé. As outras ficam na lista curva a curva. O que se diz de **uma** volta (`volta_…_perdeu`) continua a ser contra a melhor até ali.
- A abertura cumprimenta, diz quem mais está (com a energia, também "a bateria", se houver o que dizer dela), a melhor volta e a primeira prioridade, e pergunta se se começa por aí. Nunca propõe começar pelas penalizações, pelas voltas cortadas ou pelos contactos: dessas pergunta-se o que aconteceu. Sem nada por onde começar, diz o que houver e pergunta como correu. Se já há mensagens no debrief, vai direita à primeira prioridade.
- **O carro** (F1 25, app 0.2.3 ou mais nova): combustível que sobrou e com quanto podia ter partido, bateria na meta e por reta, desgaste e temperatura por roda, travões. Vem de `lap_extras` e de até 8 ficheiros da sessão, lidos ao mesmo tempo e com prazo de 2 s; sem eles, fica o resto. Só o carro do piloto: os blocos dos outros carros nunca se leem. As contas e os limites estão em `web/src/lib/carro-factos.ts` e `retas.ts`.
  - O que se tira dos ficheiros guarda-se 5 minutos na memória do processo do site, por piloto e sessão, e só se vieram todos: o debrief escrito não os abre outra vez a cada mensagem. O que o piloto aceitou lê-se sempre antes: sem isso não se chega ao que está guardado.
  - A percentagem da bateria é face ao máximo que o carro teve nesta sessão: na meta, o que lá teve; nas retas, o que teve ao longo da pista. A capacidade não se sabe.
  - "Gastar mais bateria nesta reta deu tempo" só se diz de uma reta sem curvas lá dentro: se alguma volta mediu lá uma curva, ou se falta um número oficial entre as duas, o tempo mudava por se ter travado ou não.
  - O desgaste e o combustível por volta saem destas linhas, que têm todas as voltas; os de `lap_consumo` só servem onde elas não chegam (outros jogos, sessões antigas, quem não aceitou).
  - `combustivel_partida_nome` ("19 kg de combustível") é o número do facto em forma de nome, para caber numa sugestão e **ficar escrito na decisão**.
  - **Só para quem aceitou:** a Política de Privacidade diz desde a versão 2026-12-27 que estes números vão para a Anthropic e, na voz, para a ElevenLabs (sim do Diogo a 26/12/2026; nenhum jurista a leu ainda). `CARRO_NA_IA_DESDE` (`web/src/legal/tipos.ts`) guarda essa versão e `carroPodeIr` só deixa passar os de quem a aceitou, ou uma mais nova; perfil por ler ou versão antiga = não vai nada, nem para a IA nem para o cartão "A tua equipa". Um teste impede de a preencher sem o texto certo nas 4 línguas. Se for preciso desligar: `null`.
- **As prioridades** (`web/src/lib/prioridades.ts`) calcula-as o código, nunca a IA: no máximo três, de áreas diferentes, por esta ordem:
  1. as penalizações e, fora da corrida, as voltas que o jogo cortou a meio (com o sítio);
  2. o que tem tempo medido, do maior para o menor, a partir de 0,1 s por volta;
  3. o que não o tem (combustível, bateria), pela parte das voltas em que se viu;
  4. o que se mediu e é menos do que 0,1 s;
  5. os contactos, porque o jogo não diz em que volta foram nem de quem foi a culpa.

  São **escolhas nossas, por afinar com pilotos**, e não medidas: os 0,1 s por volta; duas voltas de combustível a mais (para lá da de margem) para ele ser assunto; um quinto das voltas, para a bateria e para as voltas cortadas.
- **As notas** levam estes blocos, em inglês. Os quatro primeiros nomes são os que as instruções citam (mudar um é mudar os dois lados):

| Bloco | O que traz |
|---|---|
| `Summary:` | as referências do resumo: numa corrida, os incidentes e o dano na asa; nas outras sessões, a volta ideal e as voltas que não contaram. Sem nada disso, as voltas e a melhor face à típica |
| `Went well:` | o que correu bem, com prova, a partir de 0,1 s (a segunda parte mais rápida, a melhor curva), e um setor da melhor volta |
| `Priorities:` | por ordem: a área, as referências, se o tempo está medido e o que fazer na próxima vez. Acaba com o que fazer quando já se disseram todas: perguntar qual leva para a próxima sessão, ou sugerir um programa |
| `Setup in this game` | só no F1 25: por sintoma, o que mudar, em que sentido, onde se muda e o que se sente se for demais. Muda com a sessão: na corrida a asa da frente é na paragem; nas outras, na garagem entre saídas. A quem já disse em que parte da curva é não se pergunta outra vez |
| `Only if they ask:` | o que ele já sabe: quantas voltas e paragens (`corrida_resumo`) e com que setup correu |
| Uma linha antes do `Summary:` | só numa corrida que não se viu acabar (`terminou` falso ou por saber). Aí não há `corrida_resumo`: as voltas gravadas podem não ser as da corrida |
| `Asked how to save tyres:` | conselho **geral** para os pneus de trás e da frente, e as notas mandam dizer que não foi medido aqui |

- **Notas cheias** (12 000 caracteres): guardam-se 3 000 para as últimas falas. Saem primeiro as decisões de outros dias, das mais antigas para as mais novas (ficam três), e depois os programas.
- Os textos em es, en-GB e pt-BR não foram revistos por um falante.

### 6.3 O ecrã

- "Falar com o engenheiro" é um endereço normal (`?falar=1`), com carregamento completo: só essa página tem a CSP que deixa ligar aos servidores de voz (`web/src/lib/csp.ts`; `microphone=(self)`).
- O aviso lê-se antes de se pedir o microfone. Recusar o microfone não gasta uma tentativa.
- `web/src/lib/conversa-ligacao.ts` é a máquina de estados, sem browser: larga sempre o microfone e fecha sempre a conversa que abriu, também a que abre depois de se desistir.
- As falas aparecem logo com o texto do SDK (números por extenso) e trocam-se pelas do servidor (com algarismos e o nome de quem falou). Se o servidor chegar primeiro, a fala não aparece duas vezes.
- O botão só aparece se a sessão tiver alguma volta com tempo. Quem carrega nele e já não pode falar vê o porquê no lugar da conversa.
- **Sem rede a meio:** o adaptador avisa (`rede`) assim que o browser deixa de ter resposta do outro lado (6 s, medidos com um LiveKit local). O ecrã diz que o engenheiro não ouve; se voltar em 15 s segue, senão larga o microfone e pergunta se continua.
- **Ao acabar,** o debrief lê-se outra vez da base de dados e continua por escrito, sem a página saltar; a IA do debrief escrito recebe o que se disse por voz. Isso só acontece depois de o servidor confirmar o fim. Sem rede, as falas ficam no ecrã, diz-se que ainda não estão guardadas e tenta-se de 10 em 10 segundos; até lá não se envia nem se abre outra.
- **A última frase,** dita antes de acabar e já sem resposta, também fica no debrief: ou o pedido já tinha chegado, ou vem na transcrição, um pouco depois. Até se saber, continua no ecrã, no seu lugar, e o estado lê-se aos 2, 5, 10, 20, 40 e 70 segundos e depois de minuto a minuto, até 11 minutos. Só se o acerto já foi feito e ela não veio é que o ecrã diz qual foi a frase que se perdeu. As falas guardadas comparam-se pela ordem, e cada uma conta para uma só: um "Sim" no fim não é o "sim" de outra que já lá está.
- O que estava por enviar passa da caixa do debrief para depois da conversa (`web/src/lib/debrief-rascunho.ts`, no `sessionStorage`, lido uma vez) e da caixa da conversa para a do debrief.
- `web/src/lib/conversa-elevenlabs.ts` é o único que toca no SDK (`@elevenlabs/client`, versão exata, porque usa o interior do pacote). O worklet de som é servido por nós (`web/public/vendor/elevenlabs/`).

### 6.4 Super Admin → Conversa por voz

Oito passos por ordem: treino, chave, vozes, agente, ensaio por texto, limites, línguas, ligar. Lê e escreve só pelas funções da secção 1 e
pela função `chamada`; nenhum segredo volta ao browser. Depois de "Aplicar o agente" espera-se até 5 minutos pela ronda. Não se mudam na página:
`eur_por_minuto_chamada`, `usd_por_eur`, `precos_modelo`, `modelo` e `modelo_voz`.

### 6.5 O que está provado, e o que não

`scripts/e2e.sh` corre o site compilado, a base de dados e as três funções verdadeiras, com a ElevenLabs e a IA servidas em 127.0.0.1
(`web/e2e/nuvem.mjs`, em cima da do ensaio do servidor). O passo `conversa-verdadeira` faz o caminho completo: configurar, ensaiar por texto,
ligar só para o Super Admin, falar, um especialista com um número medido, um número inventado que cai, interromper, uma decisão, cair e voltar,
terminar com uma frase por responder, continuar por escrito, acertar os minutos (a frase entra antes do que se escreveu), despedir-se, e um piloto normal que não vê nada. O passo `conversa` prova o resto do ecrã com a rota a fingir.

Os passos `conversa-fim`, `conversa-sem-rede` e `conversa-rascunho` provam o fim da conversa (com a última frase que chega depois e a que não chega), a falta de rede e o texto por enviar.

A 25/12/2026 houve a primeira conversa a sério, em pt-PT e num computador: ligação, som nos dois sentidos, fim pelo botão, minutos e custo acertados.
Foi dela que saíram os factos em frases inteiras. O resumo, as prioridades e o resto do carro são de 26/12/2026: até aí o engenheiro quase só falava de tempos e de curvas.

**Por provar:** o adaptador do SDK só se testa a sério à mão, porque nos testes é trocado por um a fingir (`CONVERSA_SIMULADA=1`, que o `next.config.ts` recusa
na Vercel). Ficam por ver uma conversa com estas instruções novas (`[?23]`), quanto demora a abrir com os ficheiros das voltas, onde se muda cada coisa no F1 25 (secção 5), o Safari, o iPhone e o Android, e as outras três línguas.
