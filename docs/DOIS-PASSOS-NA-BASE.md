# Dois passos (2FA) na base de dados

**Decisão: foi com migração** — [`20261220060000_dois_passos_na_base.sql`](../supabase/migrations/20261220060000_dois_passos_na_base.sql), com testes em [`650_dois_passos_na_base.sql`](../supabase/tests/650_dois_passos_na_base.sql). **Ainda não está em produção.** Fecha as tabelas e o Storage. As funções da base de dados e as Edge Functions ficam para outro passo (ver "O que fica por fechar").

Porque não só o estudo: a solução é uma regra igual em todas as tabelas, só tira acesso (nunca dá), não obriga a mudar a app nem o site, e desfaz-se com uma instrução por tabela.

## O problema

Quem tem 2FA e só fez o primeiro passo (palavra-passe ou link do e-mail) já recebe um token do Auth, com `aal1`. O site manda-o escrever o código; mas as políticas RLS só perguntavam de quem são os dados. Com esse token, a API REST e o Storage davam e gravavam tudo o que é do piloto e da equipa dele. O Super Admin não abria: `is_super_admin` já exige os dois passos.

## A regra

`falta_segundo_passo()` responde "sim" quando a conta tem um fator confirmado, o token é `aal1` e a sessão não é a de um PC ligado. Se a sessão já não existe no Auth, nem responde: dá 401. Cada tabela com regras "de quem pede" ganhou uma política **restritiva** para `authenticated`: não basta ser o dono, também não pode faltar o segundo passo.

- **32 tabelas**, escolhidas pelo que as políticas delas dizem e não por uma lista escrita à mão: perfil, morada, faturação, sessões, voltas, curvas, setups, debrief, clips, licença, equipas, avisos, desafios, avaliações, preferências. Com as migrações 058000 e 059000 aplicadas antes, são 35 (`lap_extras`, `sessao_concorrentes` e `debrief_chamadas`; medido numa base local com as três).
- **`public_setups`** (a biblioteca, que todos leem): só se fecha a escrita.
- **`storage.objects`**: telemetria, clips e qualquer balde novo.
- **De fora:** as tabelas públicas, as do Super Admin e as que só o servidor lê.
- Uma tabela nova sem a política faz falhar o teste 650.

## Quem nota o quê

| Quem | O que muda |
|---|---|
| Piloto sem 2FA | Nada. |
| Piloto com 2FA, no site | Nada: o site já lhe pede o código, e depois dele o token é `aal2`. |
| App do Windows | Nada com esta migração, enquanto a sessão do PC existir. Mas o Auth acaba com ela quando o piloto volta a escrever o código no site (ver abaixo). |
| Quem só tem o primeiro passo | Não lê nem escreve nas tabelas do piloto e no Storage. As RPC e as Edge Functions ficam por fechar (ver o fim). |

**A app do Windows.** A app nunca faz 2FA: a sessão dela nasce na função `ligar-app` e é sempre `aal1`. Por isso exigir `aal2` a toda a gente partia a app a quem tem 2FA. Mas, com o 2FA ativo, só se liga um PC depois de fazer os dois passos no site (`piloto_pode_ligar`), e essa sessão fica escrita em `app_dispositivos`. É essa linha que a regra aceita, e só enquanto a sessão existir; o piloto não a consegue criar pela API.

**PCs ligados antes de haver 2FA.** Ao ativar o 2FA, o Auth apaga as outras sessões da conta, mas a linha em `app_dispositivos` fica. Por isso a regra vê primeiro se a sessão ainda existe: o token que sobra nesse PC (até 1 hora) deixa logo de servir.

**Voltar a entrar com o código desliga o PC (por resolver).** Quando o piloto escreve o código numa entrada nova, o Auth acaba com todas as outras sessões `aal1` da conta, e a do PC é sempre `aal1`. A app deixa de conseguir renovar e pede para ligar outra vez; as voltas por enviar ficam guardadas. "Os meus PCs" continua a mostrar esse PC como ligado. É o servidor de Auth que faz isto, com ou sem esta migração, por isso já deve acontecer em produção (visto no e2e local, passo `dois-passos-base`; não foi confirmado em produção). Precisa de um passo próprio: pelo menos, tirar da lista os PCs cuja sessão já não existe e avisar o piloto.

**Desligar um PC.** Sem a linha, a sessão volta a contar como só com o primeiro passo, e o token que ficou no PC (dura até 1 hora) deixa logo de servir. A API REST responde **401** e não 403: com 401 a app tenta renovar, percebe que foi desligada e guarda as voltas por enviar; com 403 deitava-as fora. O Storage responde **500** (não passa o código do erro), e nesse caso a app também para e guarda as voltas. Isto só acontece a quem tem 2FA; aos outros o token morre no fim da hora, como até aqui.

**Registo por acabar.** Uma conta com 2FA e sem perfil não conseguia passar o segundo passo no site: o desafio só ficava registado para quem já tem perfil. `sessoes_2fa` e `desafios_2fa` passam a apontar para `auth.users`, como os fatores. O site não espera pela migração: enquanto ela não estiver aplicada, `semPerfilPorRegistar` (`web/src/lib/segundo-passo.ts`) deixa seguir quem ainda não tem perfil depois de o Auth aceitar o código. Tira-se quando ela estiver em produção.

**Edge Functions.** As que usam a chave de serviço não passam pela RLS e não mudam. As que agem com o token do piloto (`corrigir-morada`, `registo`) passam a respeitar a regra.

## Risco

- **Uma tabela a mais ou a menos:** o teste percorre todas e confere as duas direções.
- **Ligar e desligar o 2FA:** a regra vê os fatores no momento. Quem acaba de ativar o 2FA fica com o token `aal2` nesse browser; nos outros, o site pede o código.
- **Aplicar:** `create policy` tranca cada tabela por instantes, e mudar as duas chaves de `sessoes_2fa` e `desafios_2fa` tranca também `auth.users`. Sem dados mexidos.
- **Custo:** uma pergunta por instrução (não por linha).
- **Projeto alojado:** a política em `storage.objects` é criada como as que já lá estão, mas só fica provada depois de aplicada.

**Desfazer:** `drop policy "dois passos: all" on …` em cada tabela, ou, de uma vez, `falta_segundo_passo()` a devolver sempre `false`. A parte do registo por acabar pode ficar.

## Aplicar e conferir

Depois das migrações que criam tabelas do piloto (058000 e 059000 incluídas). Se uma chegar mais tarde, volta-se a correr esta: pode correr-se as vezes que for preciso. Primeiro num ramo do Supabase; a seguir, esta pergunta tem de dar **zero linhas**:

```sql
with regras as (
  select p.polrelid, p.polcmd, p.polpermissive, p.polname, exists (
    select 1 from pg_depend d join pg_proc f on f.oid = d.refobjid
    where d.classid = 'pg_policy'::regclass and d.objid = p.oid and d.refclassid = 'pg_proc'::regclass
      and f.proname <> 'is_super_admin' and (f.oid = 'auth.uid()'::regprocedure or f.prosrc ~ 'auth\.(uid|jwt)\(')) as de_quem
  from pg_policy p join pg_class k on k.oid = p.polrelid where k.relnamespace = 'public'::regnamespace)
select polrelid::regclass from regras where polpermissive group by polrelid having bool_or(de_quem)
except select polrelid::regclass from regras where not polpermissive and polname like 'dois passos: %';
```

E à mão, com uma conta de teste com 2FA:

1. A app envia uma volta; "Desligar" para-a; ligar outra vez envia o que ficou por enviar.
2. Com o PC ligado, sair do site, entrar outra vez e escrever o código. Ver a app: o esperado é pedir para ligar outra vez, sem perder voltas.

## No site

`sessaoDoPedido` (`web/src/lib/conta.ts`) confirma o token no Auth e devolve um cliente preso a esse token (`ClienteConfirmado`). As páginas, rotas e ações usam só esse. O cliente dos cookies volta a ler a sessão em cada pedido e pode renová-la pelo meio, por isso fica para a própria entrada e para as páginas públicas. `segundo-passo-sitios.test.ts` lê o código todo do site, tem a lista de quem o pode usar e falha se ele aparecer noutro sítio, se uma página, rota ou ação não verificar, ou se alguém chamar `sessaoDoPedido` sem olhar para `falta`.

## O que fica por fechar

1. **Funções da base de dados (RPC).** Das 178 funções `security definer` que o piloto pode chamar, 114 usam `auth.uid()` e 85 dessas não olham para os dois passos (`meu_plano`, `minha_equipa`, `guardar_dados_fatura`, `copiar_setup`…). Com um token de primeiro passo ainda se chamam pela API. As mais sensíveis já perguntam: exportar os dados, ligar e desligar PCs e apagar a conta. A da conversa por voz (`estado_chamada`, na 059000) também já pergunta.
2. **Edge Functions com a chave de serviço.** `voz`, `setup-engenheiro`, `pagamentos`, `pagamentos-referencia`, `clips`, `resumo-sessao`, `volta-aberta` e `relatorio` só conferem quem é (a `relatorio` só para dizer de quem é o relatório de erro: não devolve nada da conta). `apagar-conta` e `primeiro-admin` já pedem os dois passos, e a `chamada` (conversa por voz, por publicar) também.

**Próximo passo sugerido:** para as RPC, um só sítio em vez de 85 — a função que o PostgREST corre antes de cada pedido (`pgrst.db_pre_request`), a recusar quando `falta_segundo_passo()`. Mexe em todos os pedidos da API, os da app incluídos, por isso prova-se primeiro num ramo do Supabase. Para as Edge Functions, a mesma pergunta logo a seguir a `getUser`, com a resposta 401 que a app já entende; precisa de as publicar.
