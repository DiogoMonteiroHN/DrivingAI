# Pesquisa: jogos de sim racing, telemetria, regras, concorrência e ideias

> Dezembro de 2026. Vários sites oficiais recusaram acesso (CrewChief, Forza, guia do LMU); parte vem de excertos e documentação da comunidade. **[NÃO CONFIRMADO]** = não verificado.
> Já cobertos noutros ficheiros: regulamentos FIA/SRO, servidor ACC, iRacing fixed/open, parc fermé F1 25, canais das equipas.

## 1. Jogos

| Jogo | Plataforma | Telemetria | Regras no jogo |
|---|---|---|---|
| **Le Mans Ultimate** (motor rF2) | PC | Memória partilhada `LMU_Data` sem plugin (comunidade: TinyPedal, lmu-pitwall); alternativa rF2 Shared Memory Map Plugin (`$rFactor2SMMP_Telemetry$`, `$rFactor2SMMP_Scoring$`). Pneus, combustível, scoring de todos os carros. | Limites de pista por **pontos** (limiar configurável → drive‑through; ≥ 3 pontos numa infração = drive‑through; avisos a 0,25/0,5 [NÃO CONFIRMADO no LMU]). Volta invalidada fora da corrida. Safety Rating por setor, Driver Rating, BoP por pista, clima, pista que evolui, energia virtual nos Hypercar. **Desde nov/2025: rate‑limit e ban de IP a ferramentas que consultam a API online** (a memória partilhada local não é afetada). |
| **Assetto Corsa EVO** | PC (Early Access) | Memória partilhada `Local\acevo_pmf_*` (layout novo). v0.6 (15 abr 2026): **exportação MoTeC oficial**. | Penalizações/limites sem doc oficial [NÃO CONFIRMADO]. |
| **Assetto Corsa** + Content Manager/CSP | PC | `Local\acpmf_physics/graphics/static` (família do ACC); API Python/Lua no jogo. | Regras do servidor: `allowedTyresOut`, multiplicadores de combustível e pneus; AssettoServer/CSP permitem regras próprias. |
| **rFactor 2** | PC | rF2SharedMemoryMapPlugin (open source) + API de plugins C++. Dados de todos os carros. | Limites por pontos, boxes configuráveis, borracha ("real road"), chuva dinâmica. |
| **Automobilista 2** | PC | Memória partilhada formato pCARS2 (header oficial em `Support\SharedMemory\…\SharedMemory.h`); UDP pCARS2 (DRS só na memória partilhada). | Cortes com penalização, bandeiras, LiveTrack 3.0 (borracha, molhado, linha seca), pneus e combustível. |
| **RaceRoom** | PC | Memória partilhada oficial, SDK `sector3studios/r3e-api`. Tempos dos adversários têm de ser calculados. | Reputação/rating, multiplicadores, cortes com penalização. |
| **Gran Turismo 7** | PS5/PS4 | **UDP na LAN**: heartbeat para a porta 33739, receção na 33740, cifra **Salsa20**, ~60 Hz. Engenharia inversa — a Sony pode fechar. Só canais básicos (sem desgaste, pressões ou setup). | Sport Mode com DR/SR; cortes dão tempo e baixam SR; BoP [NÃO CONFIRMADO]. |
| **Forza Motorsport (2023)** | PC/Xbox | **"Data Out" UDP oficial**, 60 Hz, formatos "Sled"/"Dash"; porta configurável. Dash tem TireWear e TrackOrdinal; temperatura 1 valor por roda. | Desgaste, combustível, Safety/Skill Rating, cortes anulam volta. |
| **Forza Horizon 5/6** | PC/Xbox | Data Out; FH6 sem TireWear/TrackOrdinal. | Arcade; mercado de entrada. |
| **EA SPORTS WRC** | PC/consolas | UDP configurável em `Documents\My Games\WRC\telemetry\config.json` — **acrescentar** a nossa entrada, nunca substituir. | Rali: pacenotes, danos, pneus entre serviços. |
| **Dirt Rally 2.0** | PC/consolas | UDP "extradata" Codemasters [comunidade]. | Idem. |
| **BeamNG.drive** | PC | OutGauge, MotionSim UDP ("BNG1"), protocolos Lua. | Sem regras de corrida a sério. |
| **Project Motor Racing** (nov 2025) | PC/PS5/Xbox | UDP (v2.3 também nas consolas); formato provável pCARS [NÃO CONFIRMADO]. | Vigiar. |
| Outros | — | Assetto Corsa Rally usa a memória do ACC [comunidade]; Rennsport, NASCAR 26 (18/09/2026), Endurance Motorsport Series, IndyCar (2027) sem dados. Sem F1 novo em 2026 — só o "2026 Season Pack" do F1 25 com nova spec UDP. | — |

## 2. Anti-cheat e termos
- **F1 25 (EA Javelin):** só UDP (via oficial); **nunca** ler memória do processo nem injetar código. Relatos de problemas em lobbies no PS5 com UDP público [utilizadores]. Sem autorização explícita da EA para apps de terceiros [NÃO CONFIRMADO].
- **iRacing:** irsdk fornecido pela iRacing; MoTeC/Atlas reconhecidos. Sem cláusula explícita sobre coaching comercial, mas Garage 61, Track Titan e Coach Dave existem há anos — rever ToS e pedir confirmação [NÃO CONFIRMADO].
- **LMU:** não fazer scraping da API online (ban de IP).
- **GT7:** protocolo não documentado — risco para produto pago.
- **Regra geral:** ler só memória partilhada ou UDP publicados; nunca escrever no jogo.

## 3. Concorrência

| App | O que faz | Preço aprox. | Lacuna para nós |
|---|---|---|---|
| **CrewChief V4** (open source) | Spotter e engenheiro por voz (gaps, combustível, pneus, bandeiras, penalizações), PTT/palavra de ativação; iRacing, ACC, AC, rF2/LMU, R3E, AMS, pCARS, F1. Frases pré-gravadas. | Grátis | Sem coaching de pilotagem, sem IA, sem setup, só inglês. **Padrão a igualar como spotter.** |
| **Simulator Controller** (open source) | Engenheiro, estratega e spotter com LLM opcional. | Grátis | Configuração complexa, sem cloud. |
| **trophi.ai** | Coach de voz ao vivo curva a curva, overlays, muitas línguas. | ~$7,50–12,99/mês | **Concorrente mais direto.** Sem setup validado por regras, sem limites de pista, sem estratégia. |
| **Track Titan** | Análise IA na cloud, "TimeKiller", voltas pro. ACC, iRacing, LMU, AC EVO. | Grátis; Plus ~$7,99/mês | Pós-sessão; pouca voz ao vivo; sem regras. |
| **Coach Dave Delta** | Setups, coaching IA, telemetria. Vários jogos. | ~$11,99–12,99/mês ou $109/ano | Setups estáticos, não validados por regras. |
| **Garage 61** | Telemetria, ghosts, setups partilhados. Só iRacing. | Free + pago [NÃO CONFIRMADO] | Sem IA. |
| **VRS** | Academia de dados iRacing. | Subscrição [NÃO CONFIRMADO] | Sem voz ao vivo. |
| **Racelab, SimHub** | Overlays, dashboards, export MoTeC. | Freemium | Sem coaching. |
| **Apex Pro** | Hardware para corridas reais (GPS+IMU, volta ideal). | $199 + $9,99/mês | Mercado sim→real. |

## 4. Implicações para a arquitetura
- Trait de leitor em Rust com 4 tipos de fonte: **memória partilhada** (iRacing, ACC, AC, AC EVO, LMU, rF2, AMS2, R3E), **UDP passivo** (F1, Forza, WRC, PMR, BeamNG), **UDP com handshake/cifra** (GT7), **ficheiros** (MoTeC .ld, iRacing .ibt).
- Modelo canónico de canais + **matriz de capacidades por jogo**, para a IA nunca inventar dados que o jogo não dá.
- **Pacote de regras por jogo e sessão:** sistema de limites (pontos LMU/rF2, `allowedTyresOut` AC, SR GT7), multiplicadores, BoP, setup permitido.
- Avaliar a crate Rust `kerb` (structs para LMU, AC EVO e outros) como referência.

## 5. Ideias para diferenciar
1. **Coach de limites de pista** — mapa de zonas de infração, avisos antes da curva, contagem de pontos/avisos por jogo.
2. **Spotter completo** ao nível do CrewChief (carro ao lado, 3-wide, bandeiras, carro lento).
3. **Voz multilíngue** (PT-PT de raiz), modos silencioso / essencial / coach, perguntas por PTT.
4. **Volta-alvo adaptativa** por piloto: a melhor volta dele + um delta realista que sobe quando o atinge.
5. **Chuva e evolução da pista:** linha de chuva, borracha, quando trocar de pneus.
6. **Estratégia ao vivo:** undercut/overcut, janela de paragem, energia virtual (LMU), combustível com margem, lift-and-coast guiado.
7. **Setup com validação de regras** (fixo, parc fermé, BoP) — também para setups partilhados.
8. **Análise de inputs e hardware:** suavidade, sobreposição travão/acelerador, trail braking, pedal mal calibrado, FFB em clipping.
9. **Progressão:** consistência, incidentes por 100 km, evolução por pista/carro, "lição da semana".
10. **Ligas:** SimGrid e ligas F1, regulamentos da liga, relatórios de incidentes.
11. **Biblioteca de pistas:** pontos de travagem, zebras "proibidas", notas por curva, voltas da comunidade.
12. **Consolas:** GT7, Forza e PMR via UDP na LAN, telemóvel como ecrã/áudio.
13. **Importar MoTeC/.ibt** e, mais tarde, dados de track days reais.
14. **VR:** só voz, sem overlay.

## Fontes principais
- LMU limites: https://guide.lemansultimate.com/hc/en-gb/articles/13210916162703-Understanding-track-limits · API online: https://traxion.gg/le-mans-ultimate-cracks-down-on-third-party-stat-tracking-tools-following-legal-and-stability-concerns/ · https://github.com/Swizzjack/lmu-pitwall · https://docs.racelab.app/docs/first-steps/lmu
- rF2 plugin: https://github.com/SeriousOldMan/rF2SharedMemoryMapPlugin · crate kerb: https://docs.rs/crate/kerb/0.1.2/source/README.md
- AC EVO 0.6: https://support.505games.com/support/solutions/articles/150000225211-assetto-corsa-evo-0-6-changelog-15-apr-2026 · CSP: https://www.github.com/ac-custom-shaders-patch/acc-extension-config/wiki
- RaceRoom: https://github.com/sector3studios/r3e-api · AMS2: https://forum.reizastudios.com/threads/telemetry-in-raspberry-pi-read-telemetry-via-python.35493
- GT7: https://github.com/MacManley/gt7-udp · https://gran-turismo.com/gb/gt7/manual/sportmode/02
- Forza: https://support.forza.net/hc/en-us/articles/21742934024211-Forza-Motorsport-Data-Out-Documentation · https://support.forza.net/hc/en-us/articles/51744149102611-Forza-Horizon-6-Data-Out-Documentation
- WRC: https://docs.simucube.com/Tuner/games/EA%20Sports%20WRC.html · BeamNG: https://documentation.beamng.com/modding/protocols · PMR: https://www.bsimracing.com/project-motor-racing-frequently-asked-questions/
- EA Javelin: https://www.ea.com/ea-studios/ea-sports/news/introducing-ea-javelin-anticheat · bug PS5: https://forums.ea.com/idea/f1-25-bug-reports-en/udp-telemetry-causes-connection-problems-for-ps5/12905243
- iRacing ToS: https://ir-core-sites.iracing.com/members/pdfs/20221118-iRacing_Terms_of_Use_and_EULA_dated_Nov_18_2022.pdf
- CrewChief: https://gitlab.com/mr_belowski/CrewChiefV4 · Simulator Controller: https://github.com/SeriousOldMan/Simulator-Controller/wiki/Plugins-&-Modes
- trophi.ai: https://www.trophi.ai/pricing · Track Titan: https://intercom.help/track-titan/en/articles/11847935-pricing-and-subscription · Coach Dave vs Garage 61: https://coachdaveacademy.com/tutorials/coach-dave-delta-vs-garage-61-which-is-best-for-you/ · SimHub: https://www.simhubdash.com/supported-games/
- Lançamentos 2026: https://traxion.gg/every-racing-game-releasing-in-2026
