# Estado do projeto — para continuar noutra conta/sessão

> Atualizado no fim de cada passo. Última atualização: **19/12/2026** (conta nova: código nesta sessão; vídeo, vozes e painel de progresso em sessões próprias).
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

## Em curso
| O quê | Branch | Estado |
|---|---|---|
| Passo 7 — voz | `hnferramentas/peaceful-fermi-ww2ek8` | Parte 1: `engineer::speech` (frase → ids dos pedaços; teste garante que todas as frases do engenheiro têm pedaços), crate `voice` (lê `agent/voice/<língua>/manifest.json`, junta com pausas, velocidade 0,8–1,5×, volume; falta um pedaço → frase toda em voz gerada + registo), `--voz` no gravador. Com a biblioteca PT-PT atual (50 de 670 pedaços), a 1.ª frase da sessão simulada sai gravada e a 2.ª em voz gerada. |
| Passo 12 — verificação do sistema | `hnferramentas/peaceful-fermi-ww2ek8` | Parte 1: crate `syscheck` + `drivingai-gravador verificar` (Windows 11, CPU, RAM, disco, porta UDP, dados do jogo e formato 2026, porta do ecrã, voz). Falta: placa gráfica/codificador, áudio, WebView2, volante e firewall (APIs do Windows, com a app do passo 10); a ligação à cloud está escrita mas só se usa na fase 2. Os nomes exatos do menu de telemetria do F1 25 estão por confirmar no jogo. |
| Passo 13 — registos e relatórios de erro | `hnferramentas/peaceful-fermi-ww2ek8` | Parte 1: crate `diag` (memória circular ≤ 200 KB de memória real, disco só com erro, rotação, modo diagnóstico, relatório sem dados pessoais — nomes de utilizador e de PC nos caminhos, e-mails —, id anónimo, registo quando encrava sem nunca esperar por bloqueios, no máximo 10 relatórios por enviar e 5 encravamentos por execução), ligado ao `drivingai-gravador ao-vivo` (enganos nas opções não geram relatório). Relatórios ainda não comprimidos. Falta o envio para a cloud/Super Admin (fase 2) e o botão "Reportar problema" na app (passo 10). |
| Passo 8 — botão do volante para falar | `hnferramentas/peaceful-fermi-ww2ek8` | Parte 1 feita: UDP Action lida (`--botao N`), segurar = falar (o engenheiro cala-se; só críticas passam), toque = repete, botão preso > 20 s ignorado, "A ouvir-te…" no ecrã. Falta a parte 2 (microfone + resposta, com o passo 7) e o teste no PC. |
| Biblioteca de vozes (Gemini TTS via MuAPI, 4 línguas) | `passo/voz-biblioteca` | Continua na sessão "LapsMate — vozes do engenheiro" (conta nova, 19/12). Amostra PT-PT para o Diogo aprovar; regravar cortadas; originais em ZIP numa release do GitHub. Glossário por país em `docs/localizacao/`. |
| Vídeo de lançamento | `marketing/video-lancamento` | Sessão "LapsMate — vídeo de lançamento". Decidido pelo Diogo (19/12): sem texto, só voz de rádio e do piloto; versões PT-PT, ES-ES e EN (sem PT-BR); "Liga o som" em texto no início (única exceção); sem ecrã da app; com avisos legais. |
| Página de progresso | — | **No GitHub:** `docs/PROGRESSO.md`, gerada por `python3 scripts/progresso.py` a partir de `docs/artefactos/progresso/progresso.csv` (substitui o painel/artefacto, que só existia numa conta). Quem muda o estado de um passo atualiza o CSV e corre o script no mesmo PR. |
| Tarefa semanal (segunda 10:51, Lisboa) | — | Procura frases novas e grava o que falta (< 5 $). Pertence a esta conta: recriar na outra conta se for preciso (texto do pedido em `docs/ESTADO.md` → anexo). |

## A seguir (fase 1, agente no Windows)
- Passo 7 (parte 2): tocar o som no Windows (Ogg/Opus → WASAPI), voz gerada na hora (Piper) quando faltam pedaços, duração real da fala no árbitro, teste no PC.
- Passo 8 (parte 2): gravar a pergunta (microfone) e responder, junto com a voz do passo 7; teste no PC.
- Passo 10: app Tauri mínima (atualizações só com aviso e nunca durante o jogo).
- Passo 11: medir CPU/GPU/FPS (no PC do Diogo).
- Passos 12–14: verificação do sistema antes de jogar; relatórios de erros e registos leves; clips 720p.
- **Teste final com o jogo real no PC do Diogo**, no fim (decidido).

## Pendente do Diogo
- Registar os domínios (lapsmate.com, .app, .pt, .com.br).
- Aprovar a amostra de vozes PT-PT (sotaque e pedaços).
- Confirmar termos de uso comercial do áudio (Google/MuAPI) e da voz Piper.
- Preços dos planos; software de faturação certificado; dados da empresa.

## Como continuar numa conta nova
1. Abrir uma sessão Claude Code com o repositório `DiogoMonteiroHN/DrivingAI`.
2. Ler `CLAUDE.md`, este ficheiro, `docs/COMO-TRABALHAMOS.md` e `docs/PLANO.md`.
3. Para as vozes: a chave do MuAPI tem de estar na variável de ambiente `MUAPI_API_KEY` do ambiente da conta nova.
4. Continuar pelo "Em curso" acima; atualizar este ficheiro no fim de cada passo.

## Anexo — pedido da tarefa semanal das vozes
Ver `docs/artefactos/tarefa-semanal-vozes.md`.
