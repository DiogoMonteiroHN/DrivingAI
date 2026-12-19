# Estado do projeto — para continuar noutra conta/sessão

> Atualizado no fim de cada passo. Última atualização: **19/12/2026** (conta nova: código nesta sessão; vídeo, vozes e painel de progresso em sessões próprias).
> Regra do Diogo: **tudo fica no GitHub**, para poder continuar com outra conta Claude quando esta acabar os tokens.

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

## Em curso
| O quê | Branch | Estado |
|---|---|---|
| Passo 9 — ecrã ao vivo no browser | `passo/09-ao-vivo` → `hnferramentas/peaceful-fermi-ww2ek8` | Feito e revisto: servidor seguro, página Canvas (CPU, para quando o separador está escondido), mapa da pista, pipeline de ponta a ponta. Revisão independente feita e corrigida (modo tablet, sessão nova, flashbacks, limites de ligações e de tentativas do código). 140 testes. Falta: PR para o `main` (à espera do Diogo) e teste no PC com o jogo real. Desvio ao §4.5 a decidir: usa SSE/JSON em vez de WebSocket binário, e a página está em `/` em vez de `/ao-vivo`. |
| Biblioteca de vozes (Gemini TTS via MuAPI, 4 línguas) | `passo/voz-biblioteca` | Continua na sessão "LapsMate — vozes do engenheiro" (conta nova, 19/12). Amostra PT-PT para o Diogo aprovar; regravar cortadas; originais em ZIP numa release do GitHub. Glossário por país em `docs/localizacao/`. |
| Tarefa semanal (segunda 10:51, Lisboa) | — | Procura frases novas e grava o que falta (< 5 $). Pertence a esta conta: recriar na outra conta se for preciso (texto do pedido em `docs/ESTADO.md` → anexo). |

## A seguir (fase 1, agente no Windows)
- Passo 7: voz (juntar os pedaços gravados da biblioteca; reserva: TTS na hora; velocidade/volume).
- Passo 8: botão do volante para falar (UDP Action do F1).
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
