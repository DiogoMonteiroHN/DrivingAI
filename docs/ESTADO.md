# Estado do projeto — para continuar noutra conta/sessão

> Atualizado no fim de cada passo. Última atualização: **20/12/2026** (conta nova: código nesta sessão; vídeo e vozes em sessões próprias).
> Regra do Diogo: **tudo fica no GitHub**. O projeto é desenvolvido em **duas contas Claude alternadas** (quando uma acaba os tokens, continua-se na outra) — ver `docs/COMO-TRABALHAMOS.md`, regra 0.

## Onde está tudo
- **Plano e decisões:** `docs/PLANO.md` (§4.1–4.33) · forma de trabalhar: `docs/COMO-TRABALHAMOS.md` · marca: `docs/marca/BRAND-BOOK.md` · vozes: `docs/pesquisa/vozes.md` · histórico: `CHANGELOG.md` e `docs/novidades/`.
- **Artefactos (maquetes, apresentação, painel de progresso):** fontes em `docs/artefactos/` (ver o README de lá para os recriar noutra conta).
- **Skills do projeto:** `.claude/skills/`.

## Produção (20/12/2026)

- **Supabase:** projeto `lapsmate` (ref `qudkjkowzydkkswdezxt`, Paris, plano grátis) na organização pessoal DMCAD. As 25 migrações estão aplicadas e conferidas contra a base de testes local (funções, tabelas, políticas, permissões, triggers e buckets iguais). Vault e `config_voz_servidor()` fechados a `anon`/`authenticated`, todas as tabelas com RLS, pg_cron com `apagar-relatorios`.
- **Funções no ar:** `primeiro-admin`, `voz-admin`, `voz`, `registo`, `ligar-app`, `relatorio`, `resumo-sessao`, `pagamentos` e `stripe-webhook` (todas com `verify_jwt = false`: cada uma verifica a sessão, ou a assinatura do Stripe, por dentro). As duas dos pagamentos foram republicadas pela Conta A a 20/12 com o Plano Equipa (#250; versão 2 de cada, primeiro a `stripe-webhook`); conferidos byte a byte (md5) os 3 ficheiros da `stripe-webhook` e os 2 próprios da `pagamentos` (o `_shared/stripe.ts` desta foi enviado do mesmo texto). Antes: os 5 ficheiros próprios foram conferidos byte a byte (md5) contra o `main`, e o `_shared/stripe.ts` na cópia da `pagamentos` (a da `stripe-webhook` foi enviada do mesmo texto). A `pagamentos` foi republicada a 21/12 (versão 3, #267: recusa o Pro a quem tem lugar pago numa equipa); os 3 ficheiros publicados, lidos de volta do Supabase, são iguais byte a byte ao `main` (md5), incluindo o `_shared/stripe.ts`. Sem os segredos do Stripe respondem "em preparação". Não testadas por pedido HTTP (esta sessão não chega ao endereço do Supabase).
- **Faltam os segredos das funções** (o Diogo põe no painel → Edge Functions → Secrets): `IP_HASH_SECRET` (aleatório), `ORIGENS_PERMITIDAS` (`https://lapsmate.vercel.app`) e `PRIMEIRO_ADMIN_CODIGO` (só até criar o primeiro Super Admin).
- **Biblioteca de setups (2.8, 20/12):** migrações `20261220003500_setup_da_volta`, `20261220003600_biblioteca_lista` e `20261220003700_partilhar_setup` aplicadas pelo Diogo no SQL Editor (dito pela sessão "Tarefas para a Conta B"; não verificado pela Conta A, que não tem acesso ao projeto nem ao site a partir da sessão). Falta confirmar no site: `/pt/biblioteca` e "Partilhar este setup" na página de uma sessão com voltas enviadas depois do #168.
- **Desafio semanal, campeonatos e avaliação (Conta A, 20/12, sessão "4.9, 4.8, 4.10"):**
  - **4.9 no `main` (#221).** Migração `20261220009000_desafio_semanal` aplicada pela sessão coordenadora (23:05) e conferida pela Conta A no conector do Supabase: `laps.criado_em`, `laps.mudada_em` e `sessions.mudada_em` existem, os triggers `laps_mudada` e `sessions_mudada` também, `authenticated` não tem grant de escrita nessas colunas, e `desafios_semanais`/`desafio_participantes` têm RLS. Ainda não há nenhum desafio criado: o Super Admin escolhe-os em `/admin/desafios`.
  - **4.8 no `main` (#235).** Migração `20261220009100_campeonatos` aplicada pela sessão coordenadora, que conferiu: as 19 funções iguais ao ficheiro (md5), o job `fechar-rondas-campeonato` (`*/15 * * * *`) agendado, RLS nas 5 tabelas e as funções internas fechadas. Se o pg_cron parar, o Super Admin vê as rondas por fechar e pode fechá-las à mão.
  - **4.10 no `main` (#236).** Migração `20261220009200_avaliacoes` aplicada pela sessão coordenadora (Conta B), que conferiu: as 7 funções iguais ao ficheiro (md5), RLS nas 2 tabelas, `authenticated` só com SELECT em `avaliacoes`, ninguém executa `avaliacao_melhoria`, `anon` não executa `guardar_avaliacao`.
  - **Decisões tomadas pelo Claude** (o PLANO não as cobria; escolhida a mais conservadora; o Diogo pode mudar):
    - classificações do desafio e dos campeonatos só no painel, para quem tem sessão, e só de quem entra;
      - no desafio, o país só aparece se o piloto o escolher; nos campeonatos, aparece sempre, porque faz parte do resultado;
      - a licença só aparece se for pública;
    - o Super Admin escolhe o desafio de cada semana e o calendário de cada campeonato; depois de começar, não mudam;
    - contam só voltas válidas, com o caminho do ficheiro da telemetria preenchido, chegadas dentro da semana ou da ronda e nunca mudadas depois do fim;
      - voltas abaixo do tempo mínimo ficam de fora e o Super Admin vê-as;
      - ⚠️ as voltas são escritas pela app com o token do piloto: quem usar a API à mão consegue escrever voltas falsas plausíveis. Por isso não há prémios (além de o 4.1 ainda não existir);
    - campeonatos: o país fica guardado ao entrar e sair não o apaga; quem tiver a morada noutro país ou a segurança da licença abaixo da mínima não pontua nas rondas abertas;
      - cada ronda fecha e guarda o resultado e os pontos das seleções;
      - mais apertado do que o §4.21: quem muda de país a meio da época deixa de pontuar;
      - a morada continua a ser só declarada;
    - avaliação: pedida a todos 30 dias depois da primeira sessão; "agora não" adia 3 dias; negativas contam na média; sem vantagens;
      - os números de melhoria são calculados pela base de dados, mas não estão verificados (vêm das voltas da app; apagar voltas antigas pode aumentar a melhoria até 10 %; acima de 10 % não se mostram);
      - mostrar no site é uma caixa à parte, só com o nome público, e pode sempre ser retirada;
  - **Em preparação:**
    - briefing por voz antes do desafio;
    - prémios;
    - campeonatos por região;
    - o ecrã da avaliação na app do Windows;
    - publicar avaliações no site. Antes disso, a política de privacidade tem de falar de avaliações e o Super Admin tem de rever os números.
  - **Por verificar:** as páginas no browser com dados reais e o PNG do cartão do desafio.
- **Vercel:** projeto `lapsmate` (conta pessoal) com `SUPABASE_URL`, `SUPABASE_ANON_KEY` e `SITE_URL=https://lapsmate.vercel.app`.
- **Páginas legais (Conta A, 20/12, #193, #195):** `/termos`, `/privacidade` e `/cookies` nas 4 línguas, aceitação no registo e Super Admin → Dados da empresa.
  - **Migrações aplicadas e conferidas pelo Diogo** (20/12, 22:04; consulta no SQL Editor: 2 colunas, 1 tabela, 2 funções): `20261220005200_aceitar_termos` e `20261220005300_empresa`.
  - **Quem já tem conta tem de aceitar os textos na próxima entrada no painel**, por ser uma versão nova.
- **Debrief e programas de treino (Conta A, 20/12, #176, #179, #181, #182):**
  - **Migrações aplicadas pelo Diogo:**
    - `20261220005000_debrief`: conferida pelo Diogo no SQL Editor (3 tabelas e 3 funções);
    - `20261220005100_debrief_config`: aplicada, segundo o Diogo. Conferida só indiretamente: a página gerou o código do servidor, o que usa `gerar_token_debrief`.
    - `20261220007000_convites`: aplicada pela Conta A pelo conector do Supabase (20/12) e conferida: 2 tabelas com RLS e sem acesso direto, 3 funções só para quem tem sessão. Também conferido: a `20261220006000_setups_sem_ids` já estava aplicada.
    - `20261220008000_pagina_publica`: aplicada pela Conta A pelo conector (20/12) e conferida: licenças só com a política do próprio, anon sem acesso à tabela, authenticated sem `atualizado_em`; funções públicas abertas e as internas fechadas; `cartao_licenca` continua a responder.
    - `20261220011000_pagamentos`: aplicada pela Conta A pelo conector (20/12) e conferida: 5 colunas novas em `subscriptions`, 3 tabelas com RLS sem acesso de anon/authenticated, funções só para o service_role (as do Super Admin para authenticated com `is_super_admin`); o código das 9 funções é igual ao do repositório (md5; a `aplicar_subscricao_stripe` sem os comentários, que se tiraram ao colar).
    - `20261220011500_equipas`: aplicada pela Conta A pelo conector (20/12), com o ficheiro inteiro, e conferida: o código das 10 funções é igual byte a byte ao da base local criada a partir do repositório (md5); `lugares` passa a 3 por omissão; `convites_equipa` com RLS e sem acesso de anon/authenticated. Não havia equipas em produção.
    - `20261220016000_plano_pela_equipa`: aplicada pela Conta A pelo conector (21/12), com o ficheiro inteiro, e conferida: o código de `meu_lugar_pago_equipa` é igual byte a byte ao local (md5); anon sem execução, authenticated com execução.
    - `20261220016100_beta` (4.7, #264): aplicada pela Conta A pelo conector (21/12), com o ficheiro inteiro, e conferida: o código das 11 funções (incluindo a `tem_plano_pago` nova) é igual byte a byte ao local (md5); 3 tabelas com RLS e sem acesso de anon/authenticated; `na_beta`, `texto_limpo` e `tem_plano_pago` fechadas aos pilotos; avisos aceitam `beta_decisao` no módulo `plano`. Antes, a `tem_plano_pago` em produção tinha o código do repositório sem os comentários (colada à mão).
    - `20261220016200_lugar_pago_servidor` (#267): aplicada pela Conta A pelo conector (21/12) e conferida: `tem_lugar_pago_equipa` igual byte a byte à local (md5), só o service_role a executa.
    - `20261220017000_setups_regras` (2.8, #273): aplicada pela coordenadora (Conta B) pelo conector (21/12), com o ficheiro do main, e conferida: as 3 funções com md5 igual ao main; `regras_parametros` com 23 linhas de f1-25 e só SELECT; `setup_conferir` sem execute para anon/authenticated; trigger `public_setups_regras`; `setup_conferir('f1-25','{"turbo":1}')` levanta SR001. `public_setups` tinha 0 linhas.
    - `20261220017200_programa_do_dia` (3.4, #286): aplicada pela coordenadora pelo conector (21/12) e conferida: as 3 funções com md5 igual ao main e `search_path` vazio; `meu_programa_do_dia` só para authenticated; com o JWT do único perfil (sem voltas), numa transação desfeita, devolve 'reconhecimento'.
    - `20261220018000_plano_real` (#287): aplicada pela Conta A pelo conector (21/12), com o ficheiro inteiro, e conferida: `tem_plano_pago`, `linguas_pedidas`, `plano_pago_real` e `meu_plano` iguais byte a byte às locais (md5); `plano_pago_real` e `tem_plano_pago` fechadas aos pilotos, `meu_plano` só para quem tem sessão. Antes, as versões em produção eram as do repositório.
    - `20261220018100_classificacao_nivel_evolucao` (#291): aplicada pela coordenadora (Conta B) com o OK do Diogo, a 21/12, com o texto do ramo; conferida também pela Conta A: `classificacao` (agora com `p_nivel`) e `evolucao_piloto` iguais byte a byte às locais (md5); a versão antiga de 4 argumentos já não existe.
    - `20261220018200_meus_feitos` (#301): aplicada pela Conta A pelo conector (21/12), com o ficheiro inteiro, e conferida: `meus_primeiros_lugares` igual byte a byte à local (md5); só para quem tem sessão.
  - **IA do debrief configurada, segundo o Diogo (20/12, noite):**
    - a chave da Anthropic e o código do servidor estão no Super Admin;
    - `DEBRIEF_SERVIDOR_TOKEN` está na Vercel, com novo deploy.
  - **"Estado no site" confirmado pelo Diogo** (a IA do debrief está ligada em produção).
  - **Por testar em produção (decisão do Diogo, 21:50: fica para o fim, com as voltas de reconhecimento; não bloqueia):** um primeiro debrief com resposta do engenheiro.
  - Se der erro, os registos da Vercel têm uma linha começada por `debrief:`.
  - A voz do debrief precisa também da chave e das vozes da ElevenLabs no Super Admin → Voz.
  - **Para experimentar:** o debrief é só dos planos pagos e ainda não há Stripe; dá para pôr uma subscrição `teste` à mão em `public.subscriptions`.
- **Por fazer no Auth (painel):** Site URL e Redirect URLs para `https://lapsmate.vercel.app`; os modelos de e-mail **Magic Link e Confirm signup** com o mesmo link (`{{ .RedirectTo }}&token_hash={{ .TokenHash }}&type=email`) — sem o segundo, criar conta falha sempre; limite de verificações.
- **Antes de abrir ao público (registo):** SMTP próprio (o do Supabase só manda ~2 e-mails por hora para o projeto todo) e limpar contas por confirmar antigas — ainda por fazer. Os 429 do Auth ficam registados no Vercel ("limite de e-mails do Auth").
- **CAPTCHA e limites no envio do link (passo `passo/registo-captcha-limites`, 20/12):** código feito (Turnstile em `/entrar` e `/registo`, token como `captchaToken` do Supabase; limites na base de dados com `limite_link`: IP 10/h e 30/dia, e-mail+IP 5/h e 10/dia, e-mail 10/h; só HMAC). **Em produção, sem a configuração abaixo, o envio do link responde "indisponível" (falha fechada).** Falta o Diogo:
  1. Cloudflare → Turnstile → criar widget (modo "Managed", domínio `lapsmate.vercel.app`): dá a *site key* e a *secret key*.
  2. Supabase → Authentication → Attack Protection → ligar CAPTCHA, fornecedor Turnstile, colar a *secret key*. Sem isto, quem chamar a API do Auth diretamente com a chave anon contorna o CAPTCHA.
  3. Vercel → projeto `lapsmate` → Settings → Environment Variables (Production): `TURNSTILE_SITE_KEY` = a *site key*; `IP_HASH_SECRET` = texto aleatório com 32+ caracteres (pode ser diferente do das funções). Previews que usem o mesmo Supabase também precisam da `TURNSTILE_SITE_KEY`, senão o link nunca chega.
  4. Aplicar a migração `20261220003000_limite_link.sql` antes do deploy (sem ela, em produção, o envio dá "indisponível").
  - A confirmar em produção: o widget real (aqui não há rede para a Cloudflare) e o IP visto pelo site (`x-real-ip` da Vercel). Fora da Vercel é preciso um proxy que reescreva o `x-forwarded-for`.
  - Riscos aceites: a função `limite_link` está aberta à chave anon (só hashes; alguém pode encher a tabela até à limpeza diária — passar a credencial de servidor quando houver); quem pedir links para o e-mail de outra pessoa consegue bloqueá-lo no máximo até ao fim da hora (o contador sobe antes de o Auth conferir o CAPTCHA); um token recusado pelo Auth (expirado) mostra "enviado" sem e-mail chegar.

## Duelo, pedais e estilo (Conta A, 20/12, noite; decisões do Claude, o Diogo pode mudar)
- **3.12 Duelo curva a curva (#232):** página Equipa → Duelo. Migração `20261220010000_duelo.sql` aplicada e conferida em produção pela coordenadora. Decisões: partilha explícita por equipa, desligada por omissão (só vê quem também partilha; sair e voltar desliga); condição desconhecida fica fora. A RLS que já existe continua a deixar os colegas lerem as sessões, voltas e ficheiros feitos em equipa (como diz a Privacidade): apertar isso é decisão do Diogo. **Em pista (#265, #284, no `main`):** no início de cada sessão do F1 25 (e quando a condição muda), a app vai buscar a volta do colega mais rápido que partilha (`duelo_volta_app`, migração `20261220010100_duelo_app.sql`, aplicada e conferida em produção pela coordenadora) e o engenheiro diz, só com voz gravada, "Curva N: o teu colega ganha-te D,d segundos." (nunca em corrida nem em ritmo, uma vez a cada 3 voltas). Decisão: uma volta nova do colega a meio da sessão só conta na sessão seguinte. Por verificar: com o jogo e a cloud reais; se o Storage responde 400 a um token expirado (perde-se o duelo nessa sessão).
- **3.14 Pedais e volante (#239, empilhado no #232):** cartão na página da sessão. Limites provisórios (na página). Calibração por marca: em preparação.
- **3.6 Estilo e volta-alvo (#240, empilhado no #239):** página Sessões → O meu estilo. Volta-alvo = melhor volta menos uma parte do caminho até à volta ideal (Kart 40 % … Elite 100 %), em vez do "ganho realista nas curvas onde perde mais" do §4.6. Usa as 50 sessões mais recentes (o alvo pode descer quando sessões antigas saem; os Desafios usam 90 dias). Comparação com pilotos parecidos: em preparação.
- **Os três leem os ficheiros das voltas no servidor com o zstd do Node (22.15+).** Não verificado: a versão do Node na Vercel. Sem ele, as páginas dizem que não leram a telemetria e registam um aviso.
- Nesta sessão o merge pela API foi recusado pelo classificador de permissões: os merges ficam com a sessão coordenadora.

## 3.5 Equipa virtual e spotter (Conta A, 20–21/12)
- **No `main`:** #254 (papéis e painel "Ver equipa" no ecrã ao vivo, fechado por defeito), #266 (spotter) e #268 (diretor desportivo). Sem frases de voz novas: todas as frases são pedaços já gravados nas 4 línguas (`spot.*`, `flag.*`, `limits.count.1–5`, `penalty.*`), com teste contra `agent/voice/catalog/pt-PT.yaml`. Sem migrações.
- **Spotter:** carro do lado esquerdo/direito, três lado a lado, livre, ainda lá está (posições e direções de todos os carros no pacote de movimento); carro parado (um aviso por acidente) ou lento face à volta de referência do piloto no mesmo ponto; amarela por setor (setores aprendidos na primeira volta), pista livre, vermelha e xadrez. Calado na grelha, na volta de formação, no contrarrelógio, nas boxes e abaixo de ~40 km/h.
- **Diretor desportivo:** 1.º a 5.º aviso de limites de pista e penalizações de 5 s, 10 s e passagem pelas boxes (contadores do pacote das voltas); o resto fica calado.
- **Decisões do Claude (o PLANO não as cobria; a mais conservadora):** o painel mostra a última observação de cada especialista mesmo não dita ("não dito"); amarelo durante 30 s depois de uma observação importante ou crítica; spotter e diretor não se podem silenciar (segurança e limites de pista); "Livre." e os carros ao lado interrompem outras mensagens, "Ainda lá está." não; uma sessão nova apaga o painel, um flashback não.
- **⚠️ Por confirmar no PC com o F1 25:** sentido de `right_dir`, os 5,6 m e as larguras do "ao lado", carros na garagem com `m_driverStatus` 0, se o jogo zera os avisos de limites depois de uma penalização e se baixa `m_penalties` quando é cumprida.
- **Em preparação:** pneus, dano e energia (precisam de ler os pacotes de estado do carro e de danos, que o leitor ainda não lê); "A tua equipa" no site (a app não envia esses dados); especialista "Colegas" (o duelo em pista, 3.12 parte 2, é da sessão do 3.12).

## Registo de línguas (6.7, Conta A, 20/12; decisões do Claude, o Diogo pode mudar)
- **No `main` (#260).** Migração `20261220013000_linguas.sql` aplicada em produção pela coordenadora (21/12, 00:0x), com cópia de segurança das regras antigas e dos valores antes (profiles: 1 linha pt-PT; voz_config: 4; language_requests: 0). Conferido também pela Conta A no conector: as 4 línguas ativas, `profiles_lingua_fkey` e `voz_config_lingua_fkey` criadas, as 3 regras antigas retiradas, os 2 triggers criados, `authenticated` sem `execute` em `lingua_disponivel` nem `select` em `atualizado_por`, o perfil continua pt-PT.
- **Funções `voz` (versão 5) e `registo` (versão 7) publicadas pela Conta A pelo conector (21/12, a pedido do Diogo)**, com `verify_jwt = false` como antes. Conferido com `get_edge_function`: os 5 ficheiros publicados têm o mesmo md5 que o `main` (`voz/index.ts`, `voz/handler.ts`, `registo/index.ts`, `registo/handler.ts`, `_shared/morada.ts`). A `registo` antes publicada era uma cópia resumida, sem comentários; o `_shared/morada.ts` não muda no repositório desde o #26, por isso a validação da morada continua igual. **Não testadas por pedido HTTP** (esta sessão não chega ao endereço do Supabase): falta um registo de teste e um pedido à voz com sessão.
- **Regras da base de dados:** `profiles.lingua` e `voz_config.lingua` deixam a lista fixa e passam a chave estrangeira para `linguas`; um trigger impede escolher uma língua em preparação no registo e ao mudar o perfil, e impede pedir uma em beta/ativa. Os dados existentes não mudaram (testes em `supabase/tests/500_linguas.sql`).
- **Site:** a lista técnica está só em `web/src/i18n/linguas.ts` (caminho, código, nome, estado, fuso, separador decimal); `config.ts`, `debrief.ts`, `voz-admin.ts`, `linguas-pedidas.ts` e os dicionários leem daí. O estilo do engenheiro do debrief e a frase da amostra da voz ficam em `debrief.ts` e `voz-admin.ts` (o ficheiro do registo vai para o browser); sem eles uma língua nova não compila. O teste `web/src/lib/linguas.test.ts` confirma que é igual às linhas da migração e que cada língua tem dicionário com as mesmas chaves e páginas legais. O seletor, o hreflang, o registo e os pedidos seguem o estado da base de dados (lido no máximo a cada 60 s; sem resposta, vale o do ficheiro).
- **Funções:** `registo` valida a língua na base de dados (`lingua_disponivel`; sem língua no pedido, a do país em `countries`, ou en-GB); `voz` aceita as línguas em beta/ativas que `config_voz_servidor()` devolve e lê as vozes de reserva de `ELEVENLABS_VOZ_<XX>_<YY>`. Publicadas a 21/12 (ver acima).
- **Decisões:**
  - sem língua no pedido, o registo usa a língua do país em `countries` (hoje igual ao de antes em todos os países abertos; Angola e Moçambique passariam a pt-PT e a Argentina a es-ES quando abrirem, em vez de en-GB);
  - uma língua em preparação ainda se pode pedir (conta como voto) e já pode ter voz configurada;
  - quem já tem uma língua que volta a "em preparação" fica com ela (nada se muda nos dados); só não a pode escolher de novo;
  - o endereço `/<caminho>` de uma língua em preparação continua a abrir (para a preparar), mas não aparece no seletor nem no hreflang, e o browser só a escolhe automaticamente pelo estado do ficheiro: a escolha pelo Accept-Language (`src/proxy.ts`) não lê a tabela, por isso mudar o estado só na tabela não a muda;
  - as páginas legais continuam importadas uma a uma em `web/src/legal/index.ts`: uma língua sem termos não compila.
- **Língua nova no site, o que ainda é preciso:** a entrada em `linguas.ts`, o dicionário, as páginas legais com uma linha em `legal/index.ts`, o estilo em `debrief.ts` e a frase em `voz-admin.ts`.
- **Ainda com as 4 línguas escritas à mão (fora deste passo):**
  - `agent/` (área do 5.1/5.2 e do instalador): `agent/app/src/main.rs` (`LINGUAS`, `lingua_da_voz`), `agent/app/ui/app.js`, `agent/crates/cloud/src/voz.rs` — a app devia ler a lista de `agent/voice/locales.yaml`;
  - `supabase/functions/pagamentos/handler.ts` (aceita só `pt/br/es/en`: uma 5.ª língua em beta dá 400 no checkout e no portal; zona de faturação, por isso fica para um passo próprio), `supabase/functions/setup-engenheiro/handler.ts` (uma 5.ª dá 400 no setup com IA) e `supabase/functions/_shared/stripe.ts` (língua do checkout; outra cai em "auto", não parte);
  - `countries.lingua` (`20261220000200_paises.sql`): a língua de cada país é um dado, não uma regra; não tem chave estrangeira para `linguas`;
  - `scripts/textos-app.py` e `scripts/voz/numeros.py` (Conta B).
- **Por verificar:** a página Super Admin → Línguas no browser (precisa de Super Admin com 2FA); as funções `registo` e `voz` novas com um pedido real (registo de teste; voz com sessão de um plano pago).

## 1.14 Clips dos melhores momentos (Conta A, 21/12; plano — decisões do Claude, o Diogo pode mudar)
Pedido pela sessão coordenadora (PLANO §4.27; quotas na linha 1.14 do progresso). Três partes, cada uma no seu ramo e PR:
1. **Captura e codificação no Windows** (`passo/1.14-clips-captura`, crate novo `agent/crates/clips`): só a janela do jogo, pela API oficial de captura de ecrã do Windows (Windows.Graphics.Capture, através do crate `windows-capture`, sem `unsafe` no nosso código; nunca se lê a memória do jogo). H.264 720p/30 pelo codificador da placa, através do Windows (Media Foundation: o próprio Windows reduz a imagem para 720p e escolhe o codificador da placa, ou o de software se não houver). O anel em memória guarda **pedaços já codificados de ~5 s** (nunca imagens soltas: 30 s de imagens 720p seriam ~2,7 GB), até 30 s e com limite de memória; um clip junta os pedaços num MP4 só, em Rust puro. Lógica (anel, junção, nomes, limites) testada em Linux; o que é Windows fica atrás de `cfg(windows)` e compila no CI do Windows.
2. **Quando gravar** (`passo/1.14-clips-momentos`): só momentos que a telemetria já deteta (volta recorde da sessão, melhor curva da volta, desafio semanal); nunca a corrida toda. **Desligado por defeito** até o piloto ligar nas preferências; sem codificador na placa não se pode ligar; PC fraco só em modo leve (§4.27). Custo de CPU/RAM medido no orçamento do 1.11; o FPS fica para o PC.
3. **Cloud e site** (`passo/1.14-clips-cloud`): bucket `clips` (já existe, privado, só o dono lê e apaga) + tabela dos clips com RLS; envio só depois da sessão, por link de envio assinado criado por uma função do servidor que verifica a quota (`tem_plano_pago` / lugar de equipa): Grátis 1 GB e clips até 10 MB, Pro 40 GB, Equipa 100 GB + 10 GB por lugar. Página no site para ver, descarregar e apagar. Política de Privacidade nas 4 línguas.
- **Decisões (a mais conservadora):** quando o espaço enche, **nesta versão recusa-se em todos os planos** (no Grátis é a regra; nos pagos o PLANO manda apagar sozinho o clip mais antigo que não seja favorito, com aviso — fica para uma parte à parte, depois de os favoritos e os avisos existirem, porque apaga dados do piloto). Partilhar fica para depois: só o próprio vê. Sem áudio nos clips (nem do jogo nem do rádio). Os clips ainda não enviados ficam numa pasta do PC e apagam-se do PC depois de enviados.

## Feito (no `main`)
1. Passo 1 — esqueleto e verificações em Windows (#1)
2. Passo 2 — leitura da telemetria UDP do F1 25 / 2026 Season Pack (#2)
3. Passo 3 — gravador/reprodutor de sessões (#3)
4. Passo 4 — voltas por distância, microsetores, volta ideal, tracker F1 (#8)
5. Passo 5 — motor de regras por curva (placas), treinador ao vivo, preferências do piloto, referência por condição (#10)
6. Passo 6 — árbitro de mensagens (uma só voz) + decisões do plano (#11)
7. Marca LapsMate (#6, #9)
8. Passo 9 — ecrã ao vivo no browser: servidor seguro (127.0.0.1; tablet/telemóvel com código), página Canvas sem GPU, mapa da pista, agente ligado de ponta a ponta (`drivingai-gravador ao-vivo`), duas revisões independentes (#13). Falta só o teste no PC com o jogo real. **Desvio ao §4.5 por decidir:** SSE/JSON em vez de WebSocket binário; página em `/` em vez de `/ao-vivo`.
9. Design do site (sessão de design, 20/12): **Hub** em `/<língua>/conta` (pesquisa com `/`, um quadrado por módulo, contadores) e **módulos** com barra lateral só com as páginas do módulo (#113); página inicial sem o molde genérico (#116); tempos com vírgula em pt/br/es (#119); contadores e sino ligados a `minhas_novidades()` (#121, #126); número e região opcionais no registo, região obrigatória no BR (#123). Regras na skill `design-web`; módulos e páginas em `web/src/lib/modulos.ts`.

## Onde ficou (20/12/2026, madrugada — conta nova, sessão do Claude Code)
- `main` tem os PRs #1–#51 (exceto os de outras sessões): passos 1–6 e 9; voz na app (#19, #20) e biblioteca PT-PT (#32, outra conta); verificação do PC com GPU e WebView2 (#21, #46); CPU/RAM (#22, #31); Supabase (#23–#30); site (#33); relatórios de erro completos (#34, #36, #44); ligar o PC à conta — servidor, site, app, 2FA, Os meus PCs (#37, #39–#41, #43); envio das voltas (#48); painel: As minhas sessões, página de cada sessão e curva a curva (#47, #49–#51).
- **À espera do CI do Windows:** #52 `passo/2.3-metricas-curvas` — medidas por curva enviadas pela app (só medidas reais, numeração fixa na sessão).
- **Regra dos PRs:** os PRs de código não mexem em `docs/PROGRESSO.md` nem em `progresso.csv`; o progresso vai num PR só de docs.
- **Configuração para o primeiro deploy** (nada criado na cloud ainda):
  - Supabase: aplicar `supabase/migrations`; funções `registo`, `relatorio`, `ligar-app` com os segredos `SUPABASE_*`, `ORIGENS_PERMITIDAS` e `IP_HASH_SECRET` (aleatório); função `primeiro-admin` (criar o primeiro Super Admin: pôr o segredo `PRIMEIRO_ADMIN_CODIGO` gerado com `openssl rand -base64 32` (a conta tem de estar registada, com perfil), abrir `/pt/admin/primeiro`, entrar, ativar o 2FA, escrever o código; depois apagar o segredo — a página fecha-se sozinha quando já há um Super Admin); funções `voz` e `voz-admin` (a chave da ElevenLabs, o modelo e a voz de cada língua configuram-se no Super Admin → Voz, com a chave cifrada no Vault; as variáveis `ELEVENLABS_*` ficam só como reserva); depois do deploy confirmar no SQL editor que `has_schema_privilege('authenticated','vault','USAGE')`, o mesmo para `anon`, e `has_function_privilege` de `public.config_voz_servidor()` para `authenticated`/`anon` dão todos `false`, guardar uma chave pelo painel e ver que os logs da base de dados não registam parâmetros das instruções); modelo do e-mail de entrada (Magic Link) = link para `{{ .RedirectTo }}&token_hash={{ .TokenHash }}&type=email`; subir o limite de verificações do Auth; pg_cron ativo.
  - Site (Vercel, só do servidor, lidas em execução): `SITE_URL`, `SUPABASE_URL`, `SUPABASE_ANON_KEY`; no Supabase, pôr `<SITE_URL>/*/auth/confirmar` na lista de endereços de regresso permitidos.
  - App (compilação): `LAPSMATE_SUPABASE_URL`, `LAPSMATE_SUPABASE_ANON_KEY`, `LAPSMATE_SITE_URL` (chave pública: pode ir na app).
  - **Bloqueia o lançamento:** confirmar com contas de teste o passo de 2FA no site (`/entrar/2fa`); confirmar de onde vem o IP do cliente nas funções, a criação da sessão da app (link mágico do admin) com contas com 2FA, e se o `postgres` pode apagar `auth.sessions` (PLANO §4.35).
- **Línguas e vozes — na OUTRA CONTA** (sessão "LapsMate — vozes do engenheiro", branch `passo/voz-biblioteca`). Esta conta não mexe nisso para não haver trabalho a dobrar:
  - PT-PT completa e ativa no `main` (670/670, #32; Ogg/Opus; a app lê-a).
  - EN-GB 662/670 gravadas (8 por repetir); ES-ES 250/670; PT-BR com catálogo pronto, por gravar.
  - Glossário de corrida por país em `docs/localizacao/glossario-corrida.md`.
  - Textos da app (Windows) por língua: com a outra conta. O site já está nas 4 línguas (esta conta).
  - As 4 bibliotecas (só `manifest.json` e `.ogg`) vão no instalador desde o #276 (21/12), em `voice/<língua>/` ao lado do `LapsMate.exe`. O job `app` do CI falha se faltar uma língua ou um som (`scripts/verificar-voz-instalador.py`). O instalador passa de ~4 MB para ~31 MB. O `manifest.json` leva também os custos e os ids dos pedidos ao fornecedor de voz (já públicos no repositório). Falta confirmar no PC que a pasta fica ao lado do exe e que a voz ES/EN fala em pista.
- **Voz gerada na hora:** ElevenLabs através do nosso servidor (chave só no servidor; PLANO §4.32); a voz do Windows fica de reserva sem internet.
- **Notas para depois:** biblioteca da comunidade — limite de setups por utilizador e links de download curtos; licença parte 2 — resumos validados no servidor; e-mail "novo PC ligado" quando houver serviço de e-mail; TLS da app com ring (rever quando tiver algoritmos pós-quânticos).
- Sessões noutras frentes: vídeo e teaser de lançamento (`marketing/…`, `diogomonteiro/friendly-fermi-x2m4ka`) e línguas/vozes (`passo/voz-biblioteca`). Não mexer nesses branches.

## Em curso
| O quê | Branch | Estado |
|---|---|---|
| Passo 7 — voz | `hnferramentas/peaceful-fermi-ww2ek8` | Parte 1 no `main` (#17): frase → ids dos pedaços, biblioteca, plano. Parte 2 no branch (commit 737f6f2, **sem revisão independente nem PR**): `voice::stretch` (velocidade sem mudar o tom, medido 115–117 Hz a 0,8/1,0/1,3×) e crate `audio` (rodio: descodifica Ogg/Vorbis, junta, velocidade, volume, toca e pára). **Decisão (planeamento): biblioteca em Ogg/Opus**; a app lê Opus desde o PR #20 (a conversão para Vorbis foi anulada). Falta: ligar a voz à app, voz gerada na hora (Piper/SAPI), ouvir no PC. |
| Passo 10 — app LapsMate (Tauri) | `hnferramentas/peaceful-fermi-ww2ek8` | Parte 1 em `agent/app/` (projeto à parte do workspace), **sem revisão independente nem PR** (a revisão começou na conta nova e não chegou ao fim: repetir). Janela com estado do jogo, voz (velocidade/volume), botão do volante, "Verificar agora" e link do ecrã ao vivo; bandeja (fechar esconde); o agente corre numa thread própria. Testado aqui: arranca (xvfb), recebe a sessão simulada, o ecrã ao vivo mostra os dados. Job `app` novo em `.github/workflows/windows.yml` (compila no Windows e gera o instalador NSIS, artefacto `lapsmate-instalador`) — ainda não correu. Regra das atualizações em `crates/update` (só a decisão; falta servidor e chave de assinatura). Falta: ligar a voz (`crates/audio`), modos de condução, atualizações a sério, prioridade baixa do processo, instalar/testar no PC. |
| Passo 12 — verificação do sistema | `hnferramentas/peaceful-fermi-ww2ek8` | Parte 1: crate `syscheck` + `drivingai-gravador verificar` (Windows 11, CPU, RAM, disco, porta UDP, dados do jogo e formato 2026, porta do ecrã, voz). Falta: placa gráfica/codificador, áudio, WebView2, volante e firewall (APIs do Windows, com a app do passo 10); a ligação à cloud está escrita mas só se usa na fase 2. Os nomes exatos do menu de telemetria do F1 25 estão por confirmar no jogo. |
| Passo 13 — registos e relatórios de erro | `hnferramentas/peaceful-fermi-ww2ek8` | Parte 1: crate `diag` (memória circular ≤ 200 KB de memória real, disco só com erro, rotação, modo diagnóstico, relatório sem dados pessoais — nomes de utilizador e de PC nos caminhos, e-mails —, id anónimo, registo quando encrava sem nunca esperar por bloqueios, no máximo 10 relatórios por enviar e 5 encravamentos por execução), ligado ao `drivingai-gravador ao-vivo` (enganos nas opções não geram relatório). Relatórios ainda não comprimidos. Falta o envio para a cloud/Super Admin (fase 2) e o botão "Reportar problema" na app (passo 10). |
| Passo 8 — botão do volante para falar | `hnferramentas/peaceful-fermi-ww2ek8` | Parte 1 feita: UDP Action lida (`--botao N`), segurar = falar (o engenheiro cala-se; só críticas passam), toque = repete, botão preso > 20 s ignorado, "A ouvir-te…" no ecrã. Falta a parte 2 (microfone + resposta, com o passo 7) e o teste no PC. |
| Biblioteca de vozes (Gemini TTS via MuAPI, 4 línguas) | no `main` (#62); frases do resumo de fim de sessão em `voz/resumo-sessao` (texto feito, áudio por gravar) | **4 línguas ativas (20/12):** PT-PT, PT-BR, ES-ES e EN-GB com 670/670 frases cada, em Ogg/Opus, verificadas com Whisper large-v3 + números; suspeitas regravadas. Amostras PT-BR, ES-ES e EN-GB e as frases marcadas (`pt-PT/speed.carry.60`, `pt-BR/speed.insteadof.100`) **ouvidas e aprovadas pelo Diogo (20/12)**. Falta: revisão por um nativo de cada país. Custo: PT-PT ≈ 1,25 $; PT-BR, ES-ES e EN-GB ≈ 3,78 $ no total. Originais (`agent/voice/.bruto/`, fora do git) das 4 línguas guardados em ZIP no repositório **privado** `DiogoMonteiroHN/drivingai-voz-originais` (20/12; 12 partes de ≤ 90 MB, SHA-256 e LEIA-ME com como restaurar); faltam só os de 46 pedaços PT-PT, perdidos antes. **Atenção: o repositório DrivingAI é público** (não privado, como se dizia). Glossário por país em `docs/localizacao/`. |
| Vídeo de lançamento | `marketing/video-lancamento` | Sessão "LapsMate — vídeo de lançamento". Decidido pelo Diogo (19/12): sem texto, só voz de rádio e do piloto; versões PT-PT, ES-ES e EN (sem PT-BR); "Liga o som" em texto no início (única exceção); sem ecrã da app; com avisos legais. |
| Página de progresso | — | **No GitHub:** `docs/PROGRESSO.md`, gerada por `python3 scripts/progresso.py` a partir de `docs/artefactos/progresso/progresso.csv` (substitui o painel/artefacto, que só existia numa conta). Quem muda o estado de um passo atualiza o CSV e corre o script no mesmo PR. |
| Tarefa semanal (segunda 10:51, Lisboa) | — | Recriada a 20/12 (conta nova, sessão das vozes), id `trig_01ELzwJnzBPUeyFRJyeMeySd`; primeira execução 21/12. Sessão nova em cada execução, aviso no telemóvel, limite 5 $. Texto do pedido em `docs/artefactos/tarefa-semanal-vozes.md`. |

## Fase 5 — mais jogos (Conta A, 20/12/2026)
- **5.1 iRacing — no `main` (#229).** Crate `agent/crates/telemetry-iracing` (memória partilhada oficial do iRacing SDK) e `agent/crates/shm` (abre a memória só para leitura, com o `winsafe`, sem `unsafe`).
  - **Decisão de arquitetura (tomada sem o Diogo, por ser a mais conservadora):** cada jogo novo traduz os dados para os mesmos `Packet` do `telemetry-f1`; o pipeline ganhou só `on_packet` e a `Source` (jogo, pista, carro). Voltas, microssetores, regras e voz não se duplicam. Explicado na skill `telemetria-iracing-acc`.
  - **Decisões conservadoras registadas aqui:**
    - no iRacing a licença do piloto não se conta (não há ainda os eventos de contacto/penalização; zeros diriam "sessão limpa");
    - os desafios por pista continuam só no F1 25;
    - a pista e o carro vão para a cloud como `pista:<TrackID>` e `carro:<CarID>`;
    - o `ano_regras` do iRacing é o ano em curso;
    - "volta que não conta" = fora de pista ou incidente do piloto.
  - **Só com dados de teste (construídos a partir da documentação do SDK, conferidos com duas transcrições independentes do `irsdk_defines.h`).** A confirmar nas voltas de reconhecimento:
    - o atraso do tempo oficial da volta;
    - o sinal do volante;
    - a regra da volta que não conta;
    - a chuva (`TrackWetness`);
    - o reboque para as boxes;
    - o resumo no fim da sessão (`CoolDown`).
  - **Não há no iRacing ao vivo:** mapa da pista (sem posição no mundo), setups, botão para falar (precisa de ler o volante: por fazer).
  - Textos novos da verificação do PC em `docs/localizacao/textos-app.md`, em PT-PT, "por traduzir" (Conta B).
- **5.2 ACC — no `main` (#243; número da migração corrigido no #270).** Crate `agent/crates/telemetry-acc`: lê as três páginas da memória partilhada oficial da Kunos e traduz para os mesmos pacotes do F1, como o iRacing.
  - **Há mapa da pista**, porque o ACC dá a posição do carro.
  - **Migrações:** `20261220017100_jogo_acc.sql` aplicada em produção pela sessão coordenadora (21/12). `20261220017300_campeonatos_acc.sql` (#280), que junta `acc` também aos campeonatos, aplicada e validada em produção pela coordenadora (21/12, 08:04). Mesmo assim o Super Admin só cria campeonatos de F1 25 (`web/src/lib/campeonatos.ts:90`): abrir a outros jogos é decisão de produto. Só junta `acc` à lista de jogos aceites em `sessions`, `public_setups` e `desafios_semanais`.
    - Sem ela, as voltas do ACC são recusadas pela base de dados ao chegar à cloud.
    - Não a apliquei: mexe em produção e não foi pedido explicitamente.
  - **Decisões conservadoras registadas aqui:**
    - a licença não se conta;
    - `sessionTimeLeft` não se usa (a unidade não está confirmada);
    - um Assetto Corsa original (mesmos nomes de memória, outra estrutura) é tratado como "ACC fechado" ou "versão desconhecida", nunca lido como ACC;
    - com o iRacing e o ACC abertos ao mesmo tempo, só o primeiro alimenta o engenheiro;
    - cada saída do menu para a pista é uma sessão nova.
  - **Só com dados de teste:** os deslocamentos foram conferidos com duas transcrições independentes da documentação v1.8.12 e com `offset_of!` pelo revisor.
  - **A confirmar no jogo:**
    - o sinal do volante;
    - a mudança 0 = marcha atrás;
    - os eixos do mapa;
    - a ordem entre a posição na volta e o contador de voltas na meta;
    - o atraso do `iLastTime` e do `isValidLap`;
    - o `status` ao sair para o menu;
    - o `packetId` em pausa;
    - o tamanho com que o ACC cria as páginas.
  - **Não há na memória do ACC:** Safety Car, semáforos, setups, botão para falar. A Broadcasting API (UDP, outros carros) ainda não é usada.
  - **Risco conhecido:** sem o ACC aberto, a página `static` é criada e largada de 2 em 2 s. Se o ACC arrancar nesse microssegundo, fica com a nossa (criada como ele a cria, com o mesmo tamanho).
  - Textos novos da verificação do PC: em `docs/localizacao/textos-app.md`, "Ainda por traduzir" (o gerador só aceita linhas com as 4 línguas).
- **5.4 Mapa real das pistas — no `main` (#256).** Decisões tomadas pelo Claude (o PLANO não as cobria; a mais conservadora; o Diogo pode mudar):
  - **Nenhuma pista tem ainda traçado real.** A rede deste ambiente recusa o OpenStreetMap e o Overpass (`overpass-api.de`, `overpass.kumi.systems`, `www.openstreetmap.org`, `nominatim.openstreetmap.org`: 403 do proxy, 20/12). Não se inventou nenhuma coordenada.
  - **`overpass-api.de` foi juntado ao ambiente (Diogo, 20/12, ~23:55)**, mas às 21/12 ~00:00–00:10 as 6 tentativas desta sessão foram cortadas no túnel de saída (`ws_closed_mid_exchange`, sem 403). Por isso as 7 pistas continuam em preparação.
  - **Para as preparar** (numa sessão onde o `overpass-api.de` responda, ou no PC do Diogo): escolher no mapa do OSM a relação ou as vias do traçado de GP de cada pista, pôr os ids em `PISTAS` em `scripts/pistas_osm.py` e correr `python3 scripts/pistas_osm.py gerar <id>`; rever o resultado e fazer PR. Ordem: as pistas do F1 25 com voltas na base de testes — Monaco (5), Spa (10), Silverstone (7), Monza (11), Montreal (6), Singapura (12), Hungaroring (9). `python3 scripts/pistas_osm.py estado` mostra o que falta.
  - **Formato:** `web/public/dados/pistas-osm.json` (contorno em longitude/latitude, simplificado a 1,5 m, 10 a 2000 pontos; curvas só se o OSM as numerar por nome, "Turn 3", "Curva 3"…). O site lê-o no build e nunca pede nada ao OSM.
  - **No site, já hoje:** o mapa da sessão mostra as **zonas de travagem** da volta do mapa (de `corner_metrics.travagem_m` até à curva, medidas ao longo do contorno, aproximadas) e, só nas 7 pistas da lista do script (campo `em_preparacao` do ficheiro), a frase "Traçado real desta pista (OpenStreetMap): em preparação". Nas outras pistas e jogos não se promete nada. A zona vai da travagem (ou de onde larga o acelerador, se só levanta o pé) até à curva; fica mais curta o desvio do primeiro ponto do mapa depois da meta (normalmente < 5 m, até 80 m).
  - **Quando houver traçado:** aparece por baixo do traçado do jogo, alinhado automaticamente (rotação, escala perto de 1, espelho, partida e sentido); se não encaixar (erro > 4 % do tamanho ou escala fora de 0,8–1,25, p. ex. outra configuração da pista), mostra-se só o do jogo e diz-se porquê. Sessões sem nenhuma volta com mapa passam a mostrar o traçado real sozinho.
  - **Numeração das curvas:** a do jogo continua a ser a única nas tabelas, no mapa e na voz. Quando o OSM numerar curvas, o título de cada curva no mapa diz também a real ("Curva 3 (no traçado real: curva 4)"), só com par único a menos de 60 m. Mudar a numeração das tabelas e da voz para a real fica por decidir.
  - **Licença (ODbL 1.0):** atribuição "© contribuidores do OpenStreetMap" visível sempre que o traçado real aparece; o ficheiro derivado é público em `/dados/pistas-osm.json` e fica sob a ODbL (não sob a FSL); parágrafo novo na §10 dos Termos nas 4 línguas e em `docs/legal/marcas-e-licencas.md`. **A versão dos textos legais não mudou** (é informação sobre dados de terceiros; não obriga a aceitar de novo). **O texto da ODbL não foi lido** (a rede não chega a opendatacommons.org): as citações de secções feitas de memória foram trocadas por ligações para a licença (https://opendatacommons.org/licenses/odbl/1-0/); confirmar o resumo antes de vender.
  - **Espelho dos eixos:** aceita-se o traçado do jogo espelhado ou não (não está confirmado como o F1 25 orienta x/z face ao norte). Fixar por jogo quando houver dados reais: numa pista quase simétrica o espelho errado trocaria a numeração real.
  - **Por fazer:** o ecrã ao vivo da app (`agent/crates/live`) com o traçado real; o mapa do Duelo também com o traçado real; ver o mapa com dados reais no tema escuro (verificado só no claro, com uma forma sintética, a 1280 e 390 px).
  - **Chaves novas** (4 dicionários, para a Conta B rever): `conta.sessoes.mapa.travagem`, `.curvaReal`, `.descricaoReal`, `.real.{sobreposto, naoAlinha, emPreparacao, semVoltas, numeracaoOsm, contribuidores, dados}`.

## A seguir (fase 1, agente no Windows)
- Passo 7 (parte 2): tocar o som no Windows (Ogg/Opus → WASAPI), voz gerada na hora (Piper) quando faltam pedaços, duração real da fala no árbitro, teste no PC.
- Passo 8 (parte 2): gravar a pergunta (microfone) e responder, junto com a voz do passo 7; teste no PC.
- Passo 11: medir CPU/GPU/FPS (no PC do Diogo).
- Passos 12–14: verificação do sistema antes de jogar; relatórios de erros e registos leves; clips 720p.
- **Teste final com o jogo real no PC do Diogo**, no fim (decidido).

## Pendente do Diogo
- Registar os domínios (lapsmate.com, .app, .pt, .com.br).
- Confirmar termos de uso comercial do áudio (Google/MuAPI) e da voz Piper.
- Preços dos planos; software de faturação certificado; dados da empresa.
- **Idade mínima para registar:** 16 anos em todo o lado (#159: formulário, função `registo` e restrição na base de dados). Baixar por país (ex.: 13 em Portugal) só depois de confirmado juridicamente.
- Confirmar a regra da equipa (proposta já no esquema): os colegas veem as sessões e voltas feitas **enquanto equipa** (depois de os dois entrarem), nunca o histórico de antes nem o rádio.
- Domínio do site: definir `SITE_URL` (hoje o site assume https://lapsmate.com) e `ORIGENS_PERMITIDAS` da função `registar`.
- **Engenheiro de setup (3.2):** a migração `20261220007600_setup_engenheiro.sql` está aplicada em produção (Conta B, 20/12 23:14). Falta publicar a função quando os pagamentos estiverem ativos (hoje precisa de plano pago): `supabase functions deploy setup-engenheiro --no-verify-jwt` (verifica o JWT por dentro, como as outras). Usa a chave e o modelo do Super Admin → IA do debrief. Depois, testar com a IA real e no F1 25.

- **Beta fechada (4.7), decisões do Claude que o Diogo pode mudar:** inscrição em O meu plano → Beta fechada (com conta, consentimento, jogos e uma frase opcional); o Super Admin aceita até uma data (no máximo um ano), recusa, prolonga ou termina em Super Admin → Beta, e cada decisão fica registada com quem decidiu. Quem está na beta tem as funções pagas (as do Pro, não criar equipa) até ao fim desse dia (hora UTC), sem subscrição no Stripe. Cada decisão chega ao piloto como aviso no sino do painel (não há email). Feedback até 10 por dia; ao sair da beta, a inscrição e o feedback apagam-se. Quem foi recusado pode sair e voltar a inscrever-se. **Falta decidir:** quantos pilotos e até quando; como os convidar (há a página pública `/<língua>/beta`, ligada no rodapé da página inicial, que leva à inscrição na conta; não há email automático); se o feedback pode virar testemunho (pede outro consentimento, não está feito).
- **Pagar duas vezes (Pro + lugar pago numa equipa):** quem tem lugar pago não consegue abrir o Checkout do Pro (a função `pagamentos` recusa com `lugar_equipa`). No caso inverso (já paga o Pro e entra num lugar pago), o site só avisa, ao entrar e em O meu plano, que pode cancelar o Pro no portal. **Para o Diogo decidir:** cancelar ou reembolsar o Pro automaticamente nesse caso (hoje nunca se faz sozinho).
- **Cookies e pixels (4.2):** desligados até haver ids. Para ligar: na Vercel, `META_PIXEL_ID` (só algarismos), `GOOGLE_TAG_ID` (`G-…` ou `AW-…`) e/ou `TIKTOK_PIXEL_ID` (o código do pixel, letras maiúsculas e algarismos), e **novo deploy** (na Vercel, uma variável nova só vale depois de um deploy). Com ids, aparece o banner (Aceitar/Recusar com o mesmo peso), a CSP abre-se só para esses fornecedores e os scripts só carregam depois de aceitar; a escolha vale 6 meses (e quem aceitou volta a ver o banner quando se liga um pixel novo) e muda-se na Política de Cookies. Hoje só se conta a visita a cada página pública (início, registo, textos legais); nunca na conta, no Super Admin, em convites ou páginas de pilotos. Recusar depois de aceitar revoga logo nos três fornecedores. No Events Manager da Meta e do TikTok, desligar a correspondência avançada automática e a deteção automática de eventos (senão os pixels podem ler formulários, como o e-mail do registo). No Google Analytics, desligar na "medição melhorada" a opção das mudanças de página por histórico do browser (o site já envia cada visita, sem parâmetros; com ela ligada, iam visitas a dobrar e com o endereço completo). **Falta decidir/fazer:** eventos de conversão (descarregar, conta criada, subscrição) e Conversions API da Meta (precisa de um token no servidor); confirmar com o jurista os prazos dos cookies e as transferências para fora da UE; subir `VERSAO_LEGAL` quando os textos legais saírem de rascunho.
- **Plano Equipa (4.4):** quem abre um convite de equipa sem conta tem de voltar a abrir o link depois de se registar (o registo não guarda o convite).
- **Pagamentos (4.1), só em modo de teste:** sem isto a página "O meu plano" diz "em preparação" e nada se cobra.
  1. No Stripe (modo de teste): criar os produtos Pro e Equipa, cada um com dois preços (mensal e anual) em euros (o Equipa inclui 3 lugares, quantidade 1); ligar o Stripe Tax e o Adaptive Pricing; configurar o portal do cliente só com cancelar, mudar cartão e ver faturas (**não** ligar "mudar de plano" nem "mudar quantidade": o site não os trata). O cancelamento no portal tem de ser **no fim do período** e **sem reembolso automático** (proporcional ou não): os textos do site ("podes cancelá-lo… sem perder nada até ao fim do período", e só poder assinar o Equipa quando o Pro acabar) assumem isso.
  2. Webhook no Stripe para `https://qudkjkowzydkkswdezxt.supabase.co/functions/v1/stripe-webhook` com os eventos `checkout.session.completed`, `customer.subscription.created`, `customer.subscription.updated`, `customer.subscription.deleted`, `customer.subscription.paused`, `customer.subscription.resumed`, `invoice.paid`, `invoice.payment_failed`, `charge.refunded` e `charge.dispute.created`.
  Quando estas funções mudam, publica-se **primeiro a `stripe-webhook`** e só depois a `pagamentos` (senão um pagamento de um plano novo chega ao webhook antigo e fica como preço desconhecido).
  3. As funções `pagamentos` e `stripe-webhook` vão para o ar com `verify_jwt = false` (o Stripe não manda JWT; a `pagamentos` verifica a sessão por dentro). A Conta A publica-as pelo conector.
  3. Nos segredos das funções do Supabase (Edge Functions → Secrets): `STRIPE_SECRET_KEY` (só `sk_test_…` ou `rk_test_…`: uma chave real é recusada), `STRIPE_WEBHOOK_SECRET` (`whsec_…`), `STRIPE_PRECO_PRO_MENSAL`, `STRIPE_PRECO_PRO_ANUAL`, `STRIPE_PRECO_EQUIPA_MENSAL` e `STRIPE_PRECO_EQUIPA_ANUAL` (`price_…`) e `SITE_URL` (ex.: `https://lapsmate.vercel.app`). Na Vercel não é preciso nada.
  Preços: criar com **IVA incluído** ("tax behavior: inclusive") para o piloto ver o preço final; o Stripe Tax separa o IVA de cada país.
  4. Decidir: preços; dias de teste grátis; se um pagamento em falta tira logo o Pro (hoje tira: só "ativa" e "em teste" contam) ou dá uns dias; faturação certificada (InvoiceXpress/Moloni/Vendus); tratamento fiscal no Brasil (contabilista). Antes de abrir a sério: atualizar os Termos §5 (preços, renovação, cancelamento, livre resolução).
  5. Casos que o sistema não resolve sozinho (duas subscrições da mesma conta, cliente de outra conta, país de faturação de fora — a subscrição é cancelada mas o reembolso é à mão —, cartão de outro país, preço desconhecido, reembolsos e disputas) aparecem em **Super Admin → Pagamentos**. Um reembolso ou uma disputa não tira o plano sozinho.
  6. Decidir (marcado como decisão do Diogo): o **país do cartão** fora da lista bloqueia ou não? O PLANO diz as duas coisas (§4.21 "tem de estar na lista" e "nunca se bloqueia só por isso"); por agora regista-se como caso a ver e não se bloqueia.
  7. **Antes do modo real (bloqueante):** Termos §5 atualizados; decisões do ponto 4; a página Super Admin → Pagamentos vista e testada com eventos de teste; e mudar o código para aceitar a chave real (hoje recusa-a).
- **Páginas legais (4.6):**
  - preencher Super Admin → Dados da empresa: nome legal, NIF, morada da sede, e-mail de contacto, e-mail de privacidade e entidade de resolução alternativa de litígios. Até lá, as páginas mostram `[NOME DA EMPRESA]`, etc.;
  - revisão por um jurista dos Termos, da Privacidade e dos Cookies (as páginas dizem que são rascunho);
  - contratos de tratamento de dados com cada prestador: Supabase, Vercel, Cloudflare, komoot, ViaCEP, Anthropic e ElevenLabs;
  - prazo dos registos técnicos com IP de cada prestador;
  - fornecedor de envio de e-mails, se passar a ser um próprio;
  - revisão dos textos PT-BR, ES e EN por um nativo.
  - para o jurista decidir (marcado nos textos com [A CONFIRMAR]): para que serve pedirmos a morada completa (rua e número) se só usamos o país; quem é o titular dos direitos de autor do código (o `LICENSE.md` diz "Copyright 2026 Diogo Monteiro" e o repositório é público); prazo da cache da voz;
  - quem aceitou os Termos na versão de 2026-12-20 antes desta correção (mesmo dia) não volta a ser pedido para aceitar; se quiseres, muda-se a versão e todos aceitam de novo.
- **Encontrado ao escrever a privacidade (por corrigir no produto, Conta A):**
  - **a pista e o carro das sessões são texto livre** escrito pela conta do piloto (`20261220000100_base.sql:236-237`); por isso a página pública e as classificações só mostram o F1 25 com pistas `pista:N` e sem o carro. A biblioteca de setups mostra o carro e a pista tal como vieram: decidir lista fechada ou moderação;
  - **os tempos das voltas não são verificados:** qualquer conta pode enviar voltas pela API com o tempo que quiser (`20261220000100_base.sql:395`), e isso entra nas classificações (4.5) e no tempo dos setups da biblioteca. As páginas avisam "ainda não são verificados". Decidir: verificação pela telemetria (ficheiro da volta e microsetores), moderação no Super Admin, ou ambas;
  - não há botão para apagar a conta, exportar os dados nem corrigir o perfil (hoje é por e-mail);
  - apagar um perfil não apaga os ficheiros das voltas no Storage nem o utilizador do Auth;
  - a cache da voz (`voz-cache`) não tem prazo;
  - os relatórios de erro da app não têm opção para os desligar;
  - `public_setups` mostrava o `user_id`: corrigido pela migração `20261220006000_setups_sem_ids.sql` (#200), confirmada em produção a 20/12 (grants de `public_setups` sem `user_id`/`lap_id`; `nome_publico` sem execução para anon/authenticated);
  - a licença pública dá o `user_id` a quem não tem conta, e a quem tem sessão dá a linha inteira (inclui `atualizado_em`, que mostra quando o piloto conduziu pela última vez): falta tirar por grants de colunas — a Privacidade promete "estamos a retirá-los";
  - `laps.partilhada` pode ser posta a verdadeiro pelo próprio através da API (sem botão no site) e abre a volta e as curvas a qualquer conta: retirar essa permissão ou fazer o botão com texto na Privacidade.
## Como continuar numa conta nova
1. Abrir uma sessão Claude Code com o repositório `DiogoMonteiroHN/DrivingAI`.
2. Ler `CLAUDE.md`, este ficheiro, `docs/COMO-TRABALHAMOS.md` e `docs/PLANO.md`.
3. Para as vozes: a chave do MuAPI tem de estar na variável de ambiente `MUAPI_API_KEY` do ambiente da conta nova.
4. Continuar pelo "Em curso" acima; atualizar este ficheiro no fim de cada passo.

## Anexo — pedido da tarefa semanal das vozes
Ver `docs/artefactos/tarefa-semanal-vozes.md`.
