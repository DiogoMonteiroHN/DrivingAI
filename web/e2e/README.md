# Testes ponta a ponta do site (`scripts/e2e.sh`)

Testam o site como um piloto o usa — browser a sério (Chromium), site em modo produção,
Supabase a sério (Postgres + Auth + REST + Storage) com as migrações do repositório — tudo
local. Nada toca na cloud e não há dados reais: as contas são criadas na hora
(`@e2e.lapsmate.test`) e as sessões/voltas são **sintéticas** (carro `E2E sintético`,
`condicoes.sintetico = true`).

```bash
./scripts/e2e.sh            # monta tudo, corre os testes, desliga (≈ 2 min; a 1.ª vez demora mais)
./scripts/e2e.sh --manter   # igual, mas deixa ligado para ver à mão
./scripts/e2e.sh --testes   # volta a correr só os testes no ambiente ligado (precisa de base limpa para o passo do Super Admin)
./scripts/e2e.sh --parar    # desliga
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
| `sessao` | sessão sintética enviada como a app (REST com o token do piloto): lista, detalhe (melhor volta, mapa, curva a curva), progresso |
| `partilhar` | "Partilhar este setup" na sessão → página do setup na biblioteca |
| `registo-b` | segundo piloto |
| `biblioteca` | lista, filtros (pista/condição/tipo, chuva forte vazio, temperatura fora, "do meu nível"), copiar, avaliar |
| `biblioteca-autor` | o autor não tem o formulário para avaliar o próprio setup |
| `plano` | O meu plano sem Stripe: "em preparação" |
| `equipa` | sem plano; com plano Equipa (escrito na base de dados, ver limites); criar equipa, convite, o piloto B entra; comparação da equipa com sessões novas dos dois |
| `pcs` | Os meus PCs e `/ligar` (sem PC ligado) |
| `exportar` | descarrega a conta em JSON e as voltas em CSV e confere o conteúdo |
| `legais` | início, termos, privacidade e cookies em pt, br, es, en (título, `lang` do HTML, sem texto por preencher) |
| `admin` | `/admin/primeiro`: ativar o 2FA (TOTP calculado no teste), código de arranque → Super Admin; entrar outra vez: Super Admin escondido (404) sem 2FA, código errado recusado, código certo entra; 11 páginas do Super Admin; o piloto B recebe 404 |
| `telemovel` | 4 páginas a 390 px sem scroll horizontal |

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
- **App do Windows, PCs ligados, clips, telemetria no Storage, voz, debrief com IA,
  campeonatos/desafios com dados:** fora destes testes.
- O passo `admin` cria o primeiro Super Admin: só passa numa base limpa (corrida completa).
