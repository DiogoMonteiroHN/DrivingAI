# Testes ponta a ponta do site (`scripts/e2e.sh`)

Testam o site como um piloto o usa — browser a sério (Chromium), site em modo produção,
Supabase a sério (Postgres + Auth + REST + Storage) com as migrações do repositório — tudo
local. Nada toca na cloud e não há dados reais: as contas são criadas na hora
(`@e2e.lapsmate.test`) e as sessões/voltas são **sintéticas** (carro `E2E sintético`,
`condicoes.sintetico = true`).

```bash
./scripts/e2e.sh            # monta tudo, corre os testes, desliga (≈ 4 min; a 1.ª vez demora mais)
./scripts/e2e.sh --manter   # igual, mas deixa ligado para ver à mão
./scripts/e2e.sh --testes   # volta a correr só os testes no ambiente ligado (precisa de base limpa para o passo do Super Admin)
./scripts/e2e.sh --parar    # desliga
E2E_MIGRACOES_ATE=20261220057000 ./scripts/e2e.sh   # sem as migrações posteriores: o site publicado antes da base de dados
```

Resultado em `.e2e/resultados/` (fora do git): **`relatorio.html`** com cada passo (ok /
falhou / saltado, erros, notas) e as capturas de ecrã a 2x de cada página; `resultado.json`;
os ficheiros exportados. Com `--manter`: site em `https://localhost:3443` (certificado
local: aceitar o aviso) e os e-mails no Mailpit em `http://127.0.0.1:55424`.

Precisa de Docker, node/npm, openssl e o Playwright com Chromium (`require('playwright')`).
O supabase CLI e o Deno (versões fixas no script) instalam-se em `.e2e/ferramentas`.

## O que cobre

| Passo | O que faz |
|---|---|
| `registo` | `/pt/registo` → link por e-mail (Mailpit) → Continuar → perfil e morada → painel |
| `hub` | Hub e O meu perfil (muda o apelido e confere que ficou guardado) |
| `entrar` | sem sessão o painel manda para `/entrar`; entrar outra vez pelo link |
| `sessao` | sessão sintética enviada como a app (REST com o token do piloto): lista, detalhe (melhor volta 1:22,455 e a volta inválida conferidas; mapa e curva a curva só na captura), progresso |
| `partilhar` | "Partilhar este setup" na sessão → página do setup na biblioteca |
| `registo-b` | segundo piloto, a criar conta numa página aberta antes de o texto legal mudar: a conta fica feita sem versão aceite e o painel pede para aceitar |
| `biblioteca` | lista; cada filtro (pista, condição, tipo, temperatura) mostra o setup quando bate e esconde-o quando não; "do meu nível" sem licença; copiar (texto na área de transferência) e avaliar |
| `biblioteca-autor` | a página reconhece o autor e, mesmo depois de copiar, não o deixa avaliar o próprio setup |
| `plano` | O meu plano sem Stripe: "em preparação" |
| `equipa` | sem plano; com plano Equipa (escrito na base de dados, ver limites); criar equipa, convite, o piloto B entra; comparação da equipa com sessões novas dos dois |
| `pcs` | Os meus PCs e `/ligar` (sem PC ligado) |
| `exportar` | descarrega a conta em JSON (com o e-mail e o nome público do piloto A, sem o do B) e as voltas em CSV (as 12 do piloto A, nenhuma do B) |
| `conversa` | falar com o engenheiro, com a rota do site e a voz a fingir (`CONVERSA_SIMULADA=1`, só nesta compilação): sem botão quando não há função; CSP da voz só na sessão aberta para falar; aviso antes do microfone; falas que se trocam pelo texto do servidor; especialista com o nome aceso; interromper, escrever, silenciar, último minuto, cair e continuar, terminar, sair a meio, conversa aberta noutro separador, recusas, microfone recusado; 390 e 1280 px e as 4 línguas |
| `conversa-fim` | o fim da conversa fica à vista (pelo botão, pela despedida e sem microfone), só diz que ficou escrito o que ficou, e volta a perguntar se se pode falar; a última frase, sem resposta, fica à vista até chegar com a transcrição, e só se diz que se perdeu quando se perdeu; o porquê no lugar da conversa; sem botão numa sessão sem voltas com tempo |
| `conversa-sem-rede` | a rede falha a meio e volta, ou não volta; "Continuar por escrito" e "Terminar conversa" sem rede: a página e as falas ficam, e guarda-se quando a rede volta |
| `conversa-rascunho` | o texto por enviar passa da escrita para a voz e de volta |
| `factos-dos-dados` | corrida simulada em Sakhir: no cartão da equipa, a curva onde o piloto mais variou e quanto se perdeu por volta no mesmo jogo de pneus (nas 4 línguas); no mapa, a travagem mal medida da melhor volta não se desenha e diz-se; 390 e 1280 px |
| `avancado` | modo avançado da sessão com voltas simuladas de Sakhir (`volta-sintetica.mjs`, ficheiros LMLAP no Storage): o ficheiro do modo que não chega (a sessão fica à vista e tenta-se outra vez), a frase da curva 8, ampliar, comparar com a volta aberta do piloto B, pedidos a mais (espera e abre sozinho), a leitura que não faz saltar os gráficos, lembrar ao recarregar, 390 px sem scroll horizontal; outro piloto 404, sem sessão 401, ids errados 400 ou 404 |
| `avancado-oficiais` | o mesmo com uma sessão como a app 0.2.2 a manda: todas as curvas do circuito com o número oficial e a atribuição do OpenStreetMap, "Anulada na curva 12" igual na tabela das voltas e no modo avançado, comparar só com o mesmo carro (F1 com F1, nunca com F2) |
| `aceitar-extras` | o texto de privacidade novo. A quem só aceitou o anterior, o servidor responde «mais tarde» ao ficheiro (500), à linha e ao quadro (429), mesmo com os outros carros desligados, e as voltas normais entram; abrir a sessão leva a `/aceitar-termos`, que diz nas 4 línguas o que mudou; aceitar numa página aberta com o texto anterior não grava nada e volta a mostrar o novo; depois de aceitar, a sessão diz que os dados do carro podem estar a chegar do PC, e os mesmos pedidos, com o mesmo token, já entram |
| `extras` | os extras da volta (app 0.2.3), com ficheiros LMEXT, linhas do carro e quadro **sintéticos** (`extras-sinteticos.mjs`). Sem extras: nenhum separador novo, e numa sessão com menos de 14 dias diz-se que podem estar a chegar. Outros carros desligados: o servidor recusa o quadro (403), não há separador dos concorrentes e o ficheiro sai sem os rivais. Ligados: o quadro de 20 carros, volta a volta, o traçado de dois rivais. Nada se pede antes de abrir o separador; 390 px sem scroll horizontal; o quadro cabe a 1280 px nas 4 línguas; outro piloto recebe 404; a exportação leva a linha, o quadro e o ficheiro |
| `legais` | início, termos, privacidade e cookies em pt, br, es, en (título, `lang` do HTML, sem texto por preencher) |
| `conversa-verdadeira` | falar com o engenheiro com a base de dados e as funções `chamada`, `chamada-modelo` e `chamada-fim` **verdadeiras**; a ElevenLabs e a IA são servidas em 127.0.0.1 (`nuvem.mjs`) e só o som é a fingir. Uma corrida sintética de Monza; o Super Admin configura, ensaia por texto e liga só para ele; fala; um especialista com o número medido e um número inventado que não chega ao ecrã; interromper, uma decisão, cair e continuar; terminar com uma frase por responder, com as falas no debrief e o nome de quem falou; continuar por escrito; o acerto dos minutos, com essa frase no seu lugar; outra conversa, com despedida; o piloto B não vê nada, até se abrir aos pilotos; "Desligar já"; nem nomes nem ids à IA, nem falas nem segredos nos registos |
| `conversa-sem-migracao` | só com `E2E_MIGRACOES_ATE`, no lugar do anterior: sem a migração da conversa, o debrief escrito e o Super Admin funcionam e nada novo aparece |
| `admin` | `/admin/primeiro`: ativar o 2FA (TOTP calculado no teste), código de arranque → Super Admin; entrar outra vez: Super Admin escondido (404) sem 2FA, código errado recusado com mensagem, código certo entra; as páginas do Super Admin; o interruptor dos dados dos outros carros não liga sem confirmar a política de privacidade; o piloto B recebe 404 |
| `admin-2fa-por-fora` | o segundo passo feito diretamente na API do Auth, mesmo com o código certo, não dá Super Admin e fecha o segundo passo no site |
| `dois-passos-…` | a quem tem 2FA, só com o primeiro passo não abre nada da conta (páginas, rotas, a da conversa por voz incluída, ações, tabelas, Storage; as tabelas e o Storage só com a `20261220060000`, por isso esse passo não corre com `E2E_MIGRACOES_ATE` antes dela); a quem não tem 2FA nada muda; uma sessão que muda a meio do pedido não abre a conta de quem os tem; a app do PC lê e envia, e deixa de o fazer quando é desligada; com o registo por acabar, o código deixa continuá-lo |
| `telemovel` | 10 páginas a 390 px sem scroll horizontal; uma sessão com 24 microssetores: a página não anda para o lado e as tabelas deslizam dentro da sua caixa até à última coluna |
| `pc-ligado-2fa` | um PC ligado como a app o faz (função `ligar-app` e API, sem a app): ativar o 2FA tira o que estava ligado antes; com os dois passos, duas entradas novas no site com o código não o desligam, e ele continua a renovar e a enviar voltas e telemetria; "Desligar", esquecer a conta no PC e mudar a palavra-passe desligam-no (401 e sem renovar); um token de renovação antigo usado outra vez invalida a sessão, e a entrada seguinte com o código acaba com ela; pela API, a tabela só dá as quatro colunas que a página mostra; "Os meus PCs" mostra em cada momento quais estão ligados, nas 4 línguas |

## Limites (o que **não** está coberto, e porquê)

- **CAPTCHA (Turnstile):** não há Turnstile local; corre com `PROTECAO_LINK=desligada`. Os
  limites por IP/e-mail (`IP_HASH_SECRET` + função `site-servidor`) estão ligados.
- **Stripe:** sem chaves, os pagamentos ficam "em preparação" (é o que se testa). O plano
  Equipa do passo `equipa` é escrito diretamente na tabela `subscriptions` (o que o webhook
  escreveria); o checkout, o portal e o webhook não são testados.
- **Funções do Supabase:** correm no Deno do PC (não no Edge Runtime em Docker, que aqui não
  chega aos pacotes `npm:`), **sem acesso à internet**: ViaCEP/Photon (morada fica "por
  confirmar"), ElevenLabs, Anthropic (debrief, IA de setup) e GitHub Releases ficam
  indisponíveis. O `verify_jwt` do gateway não existe aqui (as funções verificam a sessão
  por dentro).
- **HTTPS local:** um proxy (`proxy-tls.mjs`) põe HTTPS à frente do `next start`. Como o
  `next start` dá às rotas um `request.url` com a sua porta, o proxy ajusta o `Origin` das
  rotas (não das server actions) e os redirecionamentos absolutos. Na Vercel isto não existe.
- **Conversa por voz:** o som e o SDK da ElevenLabs ficam de fora (`CONVERSA_SIMULADA=1`), e a
  ElevenLabs e a IA são a fingir: não se prova como se comportam a sério
  ([`docs/CHAMADA.md`](../../docs/CHAMADA.md), secção 5). A ronda do pg_cron chama-se à mão.
- **Debrief com IA:** só as respostas a fingir de `conversa-verdadeira` e `conversa-sem-migracao`.
- **App do Windows (os PCs ligam-se pela API, como ela faz), clips, voz,
  campeonatos/desafios com dados:** fora destes testes.
- **Aviso dos 70 % dos extras no Super Admin:** a conta tem testes de unidade e de SQL; encher 210 MB aqui não se faz.
- O passo `admin` cria o primeiro Super Admin (e `conversa-verdadeira` parte de tudo por configurar): só passa numa base limpa (corrida completa).
- **Rede:** o site, o proxy e as funções escutam só em 127.0.0.1, mas o supabase CLI publica
  as portas do Docker em todas as interfaces (Postgres 55422 com a palavra-passe `postgres`,
  API 55421 com as chaves de demonstração do CLI, Mailpit 55424). Os dados são sintéticos;
  ainda assim, num PC numa rede partilhada, correr com a firewall a fechar essas portas ou
  usar `--manter` só o tempo preciso.
- Se o script arrancar o `dockerd` (Linux, como root), deixa-o a correr no fim.
- Recusa-se a correr se existir `web/.env*` e tira do ambiente do site as chaves e os pixels
  (`GOOGLE_TAG_ID`, `META_PIXEL_ID`, …); a chave da IA é inventada e o endereço dela é 127.0.0.1
  (`desvio.mjs` faz o mesmo às funções): nada sai para serviços reais.
