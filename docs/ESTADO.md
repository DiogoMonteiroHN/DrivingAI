# Estado do projeto — para continuar noutra conta/sessão

> Atualizado no fim de cada passo. Última atualização: **20/12/2026** (conta nova: código nesta sessão; vídeo e vozes em sessões próprias).
> Regra do Diogo: **tudo fica no GitHub**. O projeto é desenvolvido em **duas contas Claude alternadas** (quando uma acaba os tokens, continua-se na outra) — ver `docs/COMO-TRABALHAMOS.md`, regra 0.

## Onde está tudo
- **Plano e decisões:** `docs/PLANO.md` (§4.1–4.33) · forma de trabalhar: `docs/COMO-TRABALHAMOS.md` · marca: `docs/marca/BRAND-BOOK.md` · vozes: `docs/pesquisa/vozes.md` · histórico: `CHANGELOG.md` e `docs/novidades/`.
- **Artefactos (maquetes, apresentação, painel de progresso):** fontes em `docs/artefactos/` (ver o README de lá para os recriar noutra conta).
- **Skills do projeto:** `.claude/skills/`.

## Feito (no `main`)
1. Passo 1 — esqueleto e verificações em Windows (#1)
2. Passo 2 — leitura da telemetria UDP do F1 25 / 2026 Season Pack (#2)
3. Passo 3 — gravador/reprodutor de sessões (#3)
4. Passo 4 — voltas por distância, microsetores, volta ideal, tracker F1 (#8)
5. Passo 5 — motor de regras por curva (placas), treinador ao vivo, preferências do piloto, referência por condição (#10)
6. Passo 6 — árbitro de mensagens (uma só voz) + decisões do plano (#11)
7. Marca LapsMate (#6, #9)
8. Passo 9 — ecrã ao vivo no browser: servidor seguro (127.0.0.1; tablet/telemóvel com código), página Canvas sem GPU, mapa da pista, agente ligado de ponta a ponta (`drivingai-gravador ao-vivo`), duas revisões independentes (#13). Falta só o teste no PC com o jogo real. **Desvio ao §4.5 por decidir:** SSE/JSON em vez de WebSocket binário; página em `/` em vez de `/ao-vivo`.

## Onde ficou (20/12/2026 — conta nova, sessão do Claude Code)
- `main` tem os PRs #1–#30 e #33: passos 1–6 e 9; voz na app com Ogg/Opus, modos de condução e "Reportar problema" (#19, #20); GPU e orçamento de CPU no CI (#21, #22); Supabase — base, países, storage, fiscal, registo, licença, histórico, Super Admin → Países com 2FA, biblioteca da comunidade (#23–#30); esqueleto do site em `web/` (#33).
- **PRs abertos (merge automático quando o CI do Windows passar):**
  - #31 `passo/11-cpu-na-app` — a app mostra quanto o LapsMate gasta (CPU/RAM, média de 5 min).
  - #34 `passo/13-relatorios-cloud` — receção dos relatórios de erro na cloud (limites atómicos na base de dados, segunda limpeza de dados pessoais, 90 dias). Duas revisões feitas. **A confirmar no deploy:** que cabeçalho de IP o Supabase escreve (`ipDoCliente` em `supabase/functions/relatorio/index.ts`).
- **Regra nova dos PRs:** os PRs de código não mexem em `docs/PROGRESSO.md` nem em `progresso.csv`; o progresso vai num PR só de docs (evita conflitos entre PRs).
- **Biblioteca de voz PT-PT:** fica em **Ogg/Opus** (decidido no planeamento; a conversão para Vorbis foi anulada); a app lê os 670 pedaços. 9 pedaços chegam ao pico (1,0): rever o volume na geração. Falta pô-la no instalador.
- **Voz gerada na hora:** ElevenLabs através do nosso servidor (chave só no servidor; PLANO §4.32); a voz do Windows fica de reserva sem internet.
- **Notas para depois:** biblioteca da comunidade — limite de setups por utilizador e links de download curtos pelo servidor; licença parte 2 — usar resumos validados no servidor; o envio dos relatórios na app deve desistir (não repetir) em 400/413/429 e manter o JSON abaixo de 250 KB.
- Sessões noutras frentes: vídeo de lançamento (`marketing/video-lancamento`) e vozes (`passo/voz-biblioteca`, PR #32). Não mexer nesses branches.

## Em curso
| O quê | Branch | Estado |
|---|---|---|
| Passo 7 — voz | `hnferramentas/peaceful-fermi-ww2ek8` | Parte 1 no `main` (#17): frase → ids dos pedaços, biblioteca, plano. Parte 2 no branch (commit 737f6f2, **sem revisão independente nem PR**): `voice::stretch` (velocidade sem mudar o tom, medido 115–117 Hz a 0,8/1,0/1,3×) e crate `audio` (rodio: descodifica Ogg/Vorbis, junta, velocidade, volume, toca e pára). **Decisão (planeamento): biblioteca em Ogg/Opus**; a app lê Opus desde o PR #20 (a conversão para Vorbis foi anulada). Falta: ligar a voz à app, voz gerada na hora (Piper/SAPI), ouvir no PC. |
| Passo 10 — app LapsMate (Tauri) | `hnferramentas/peaceful-fermi-ww2ek8` | Parte 1 em `agent/app/` (projeto à parte do workspace), **sem revisão independente nem PR** (a revisão começou na conta nova e não chegou ao fim: repetir). Janela com estado do jogo, voz (velocidade/volume), botão do volante, "Verificar agora" e link do ecrã ao vivo; bandeja (fechar esconde); o agente corre numa thread própria. Testado aqui: arranca (xvfb), recebe a sessão simulada, o ecrã ao vivo mostra os dados. Job `app` novo em `.github/workflows/windows.yml` (compila no Windows e gera o instalador NSIS, artefacto `lapsmate-instalador`) — ainda não correu. Regra das atualizações em `crates/update` (só a decisão; falta servidor e chave de assinatura). Falta: ligar a voz (`crates/audio`), modos de condução, atualizações a sério, prioridade baixa do processo, instalar/testar no PC. |
| Passo 12 — verificação do sistema | `hnferramentas/peaceful-fermi-ww2ek8` | Parte 1: crate `syscheck` + `drivingai-gravador verificar` (Windows 11, CPU, RAM, disco, porta UDP, dados do jogo e formato 2026, porta do ecrã, voz). Falta: placa gráfica/codificador, áudio, WebView2, volante e firewall (APIs do Windows, com a app do passo 10); a ligação à cloud está escrita mas só se usa na fase 2. Os nomes exatos do menu de telemetria do F1 25 estão por confirmar no jogo. |
| Passo 13 — registos e relatórios de erro | `hnferramentas/peaceful-fermi-ww2ek8` | Parte 1: crate `diag` (memória circular ≤ 200 KB de memória real, disco só com erro, rotação, modo diagnóstico, relatório sem dados pessoais — nomes de utilizador e de PC nos caminhos, e-mails —, id anónimo, registo quando encrava sem nunca esperar por bloqueios, no máximo 10 relatórios por enviar e 5 encravamentos por execução), ligado ao `drivingai-gravador ao-vivo` (enganos nas opções não geram relatório). Relatórios ainda não comprimidos. Falta o envio para a cloud/Super Admin (fase 2) e o botão "Reportar problema" na app (passo 10). |
| Passo 8 — botão do volante para falar | `hnferramentas/peaceful-fermi-ww2ek8` | Parte 1 feita: UDP Action lida (`--botao N`), segurar = falar (o engenheiro cala-se; só críticas passam), toque = repete, botão preso > 20 s ignorado, "A ouvir-te…" no ecrã. Falta a parte 2 (microfone + resposta, com o passo 7) e o teste no PC. |
| Biblioteca de vozes (Gemini TTS via MuAPI, 4 línguas) | `passo/voz-biblioteca` → PR para `main` | **PT-PT ativa (20/12):** amostra aprovada pelo Diogo; 670/670 frases gravadas em Ogg/Opus (decisão do planeamento; a breve conversão para Vorbis foi desfeita sem perda) e verificadas com Whisper large-v3 + verificação de números; só `speed.carry.60` fica marcada (provável falso alarme: "sessenta"/"se senta"), a ouvir pelo Diogo. Custo total PT-PT ≈ 1,25 $. A seguir: amostras PT-BR, ES-ES e EN-GB (catálogos prontos, por gravar). Os áudios originais (`agent/voice/.bruto/`, fora do git) só existem no contentor da sessão das vozes: falta pô-los em ZIP num sítio privado (o repositório é privado, mas uma release pode servir); os das primeiras 46 frases perderam-se. Tarefa semanal: recriar depois do merge (`--limite-usd 5`). Glossário por país em `docs/localizacao/`. |
| Vídeo de lançamento | `marketing/video-lancamento` | Sessão "LapsMate — vídeo de lançamento". Decidido pelo Diogo (19/12): sem texto, só voz de rádio e do piloto; versões PT-PT, ES-ES e EN (sem PT-BR); "Liga o som" em texto no início (única exceção); sem ecrã da app; com avisos legais. |
| Página de progresso | — | **No GitHub:** `docs/PROGRESSO.md`, gerada por `python3 scripts/progresso.py` a partir de `docs/artefactos/progresso/progresso.csv` (substitui o painel/artefacto, que só existia numa conta). Quem muda o estado de um passo atualiza o CSV e corre o script no mesmo PR. |
| Tarefa semanal (segunda 10:51, Lisboa) | — | Recriada a 20/12 (conta nova, sessão das vozes), id `trig_01ELzwJnzBPUeyFRJyeMeySd`; primeira execução 21/12. Sessão nova em cada execução, aviso no telemóvel, limite 5 $. Texto do pedido em `docs/artefactos/tarefa-semanal-vozes.md`. |

## A seguir (fase 1, agente no Windows)
- Passo 7 (parte 2): tocar o som no Windows (Ogg/Opus → WASAPI), voz gerada na hora (Piper) quando faltam pedaços, duração real da fala no árbitro, teste no PC.
- Passo 8 (parte 2): gravar a pergunta (microfone) e responder, junto com a voz do passo 7; teste no PC.
- Passo 11: medir CPU/GPU/FPS (no PC do Diogo).
- Passos 12–14: verificação do sistema antes de jogar; relatórios de erros e registos leves; clips 720p.
- **Teste final com o jogo real no PC do Diogo**, no fim (decidido).

## Pendente do Diogo
- Registar os domínios (lapsmate.com, .app, .pt, .com.br).
- Ouvir `agent/voice/pt-PT/speed.carry.60.ogg` ("sessenta no meio"; o Whisper ouve "se senta").
- Confirmar termos de uso comercial do áudio (Google/MuAPI) e da voz Piper.
- Preços dos planos; software de faturação certificado; dados da empresa.
- **Idade mínima para registar** (RGPD art. 8.º: 13 anos em Portugal, até 16 noutros países da UE): a função `registar` do Supabase ainda não a verifica.
- Confirmar a regra da equipa (proposta já no esquema): os colegas veem as sessões e voltas feitas **enquanto equipa** (depois de os dois entrarem), nunca o histórico de antes nem o rádio.
- Domínio do site: definir `NEXT_PUBLIC_SITE_URL` (hoje o site assume https://lapsmate.com) e `ORIGENS_PERMITIDAS` da função `registar`.

## Como continuar numa conta nova
1. Abrir uma sessão Claude Code com o repositório `DiogoMonteiroHN/DrivingAI`.
2. Ler `CLAUDE.md`, este ficheiro, `docs/COMO-TRABALHAMOS.md` e `docs/PLANO.md`.
3. Para as vozes: a chave do MuAPI tem de estar na variável de ambiente `MUAPI_API_KEY` do ambiente da conta nova.
4. Continuar pelo "Em curso" acima; atualizar este ficheiro no fim de cada passo.

## Anexo — pedido da tarefa semanal das vozes
Ver `docs/artefactos/tarefa-semanal-vozes.md`.
