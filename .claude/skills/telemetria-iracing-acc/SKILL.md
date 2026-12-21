---
name: telemetria-iracing-acc
description: Ler telemetria do iRacing (memória partilhada / irsdk), do Assetto Corsa Competizione (memória partilhada e broadcasting) e do Le Mans Ultimate (memória partilhada oficial LMU_Data) no agente Rust, e ler botões do volante diretamente. Usar ao adicionar suporte a estes simuladores ou ao push-to-talk fora do F1.
---

# Telemetria iRacing e ACC

## Como se liga ao resto do agente (decidido, passo 5.1)
- Cada jogo tem um crate (`agent/crates/telemetry-iracing`, `telemetry-acc`…) que **traduz** os dados do jogo para os mesmos `Packet` do `telemetry-f1` (`LapData`, `CarTelemetry`, `Session`, `Event`), com o carro do piloto no índice 0. O pipeline recebe-os por `Pipeline::on_packet`; voltas, microssetores, regras e voz não se duplicam.
- O jogo, a pista e o carro para a cloud vão em `pipeline::Source` (`pista:<id do jogo>`, `carro:<id do jogo>`; nunca nomes). O `track_id` do pacote de sessão só vale no F1 25.
- A memória partilhada abre-se com o crate `agent/crates/shm` (só leitura, `winsafe`, sem `unsafe`). Antes de a abrir, confirmar que o jogo está aberto (ex.: o evento do SDK), para nunca a criar com o jogo fechado.
- O formato, o YAML e a tradução correm em qualquer sistema e testam-se com bytes construídos a partir da documentação oficial (`testutil.rs`); só a abertura da memória é `cfg(windows)`.

## iRacing (feito em código, por confirmar no jogo)
- Dados via memória partilhada do SDK oficial (irsdk, `Local\IRSDKMemMapFileName`, evento `Local\IRSDKDataValidEvent`): cabeçalho de 112 bytes, descrições de variáveis de 144 bytes, buffers rotativos. Ler o nome/tipo/offset das variáveis em runtime — não fixar offsets. Escolher o buffer com o `tickCount` mais alto, copiar e confirmar que o `tickCount` não mudou.
- Sessão (`SessionInfo`) vem em YAML (ISO-8859-1); lê-se com um leitor mínimo por indentação (os nomes de equipas trazem `:` e `#` sem aspas). Daí: `TrackID`, `TrackLength`, sessões (`SessionType`, `SessionLaps`), `DriverCarIdx` e o `CarID` do piloto, pace car. "Fixed/open setup": ainda não lido.
- Frequência típica 60 Hz; a app lê a memória a cada 10 ms com o iRacing aberto e procura-o de 2 em 2 s quando está fechado.
- **A confirmar com o jogo real (voltas de reconhecimento):** quanto tempo depois de cruzar a meta o `LapLastLapTime` muda (o tracker espera 60 pacotes; depois estima e marca `time_estimated`); o sinal do `SteeringWheelAngle` (assumido positivo = esquerda); que `PlayerTrackSurface = OffTrack` e um incidente do piloto (`PlayerCarMyIncidentCount`) servem para "volta que não conta"; `TrackWetness` → chuva fraca/forte; o que acontece com "reset" para as boxes em treinos (parece um flashback ao tracker); se `SessionState` passa por `CoolDown` no fim de cada sessão (é aí que sai o resumo).
- **Não há no iRacing ao vivo:** posição no mundo (sem mapa da pista: `Lat`/`Lon` só no ficheiro `.ibt`), pacotes de setup, botões "UDP Action" (o botão para falar precisa de ler o volante diretamente — por fazer).

## Assetto Corsa Competizione (feito em código, passo 5.2; por confirmar no jogo)
- Memória partilhada: páginas `Local\acpmf_physics` (800 bytes), `Local\acpmf_graphics` (1588) e `Local\acpmf_static` (820), structs da documentação oficial da Kunos ("ACC Shared Memory Documentation" v1.8.12) com `#pragma pack(4)` e textos `wchar_t` (UTF-16, 2 bytes). Os deslocamentos estão em `agent/crates/telemetry-acc/src/layout.rs`; um teste recalcula-os a partir da lista completa de campos e compara. Conferidos com duas transcrições independentes da mesma documentação (crates `simetry` e `acc_shared_memory_rs`, só lidas).
- `smVersion` vazio = o jogo ainda está a arrancar. Cada página tem `packetId` no início: copiar e confirmar que não mudou durante a cópia; o mesmo `packetId` da página `graphics` = nenhuma amostra nova.
- Daqui: pedais, mudança (0 = R, 1 = N, 2 = 1.ª), velocidade, volta (`completedLaps + 1`), `normalizedCarPosition × trackSPlineLength` (distância), `iCurrentTime`/`iLastTime` (ms; `INT_MAX` sem volta), `isValidLap`, boxes, bandeira de xadrez, chuva (`rainIntensity`), coordenadas do carro do piloto (**há mapa da pista**), pista e carro (ids de texto do jogo, ex.: `monza`).
- **A confirmar com o jogo real:** a unidade de `sessionTimeLeft` (assumida ms); o sinal de `steerAngle`; a ordem entre a posição voltar a 0 e `completedLaps` subir (o tradutor aguenta as duas); o atraso do `iLastTime`; se `status` passa a `OFF` ao sair para o menu (é aí que sai o resumo).
- **Não há na memória partilhada:** Safety Car/semáforos da partida, setups, botões "UDP Action". Informação dos outros carros também pode vir da Broadcasting API (UDP): ainda não usada.
- A memória do ACC não tem um evento para saber se o jogo está aberto: abre-se a página `static` (se não existia, o `shm` larga-a logo; é criada leitura/escrita com o tamanho do jogo, para lhe servir se o jogo arrancar nesse instante).

## Le Mans Ultimate (feito em código, passo 5.3; por confirmar no jogo)
- **Só a memória partilhada oficial do próprio jogo**, `LMU_Data` (desde o LMU 1.2, dez/2025: "Added SharedMemory Header file to support folder for new shared memory implementation"; o 1.3 juntou campos). Formato no `SharedMemoryInterface.hpp` + `InternalsPlugin.hpp` da Studio 397, em `Support\SharedMemoryInterface` na pasta do jogo. **Nunca** o `rFactor2SharedMemoryMapPlugin` (DLL de terceiros carregada pelo jogo).
- A licença do header não deixa redistribuí-lo: não entra no repositório. Os deslocamentos estão em `agent/crates/telemetry-lmu/src/layout.rs`; um teste recalcula-os com a lista completa dos campos (pack 4) e confere a `TelemInfoV01` com uma terceira fonte. Transcrições usadas (só lidas, nunca copiadas): `pyLMUSharedMemory` (TinyPedal, MIT) e os deslocamentos citados pelo `lmu-rpm-leds`.
- Estrutura: `generic` (332) + `paths` (1300) + `scoring` (`scoringInfo` 548, 12 bytes, `vehScoringInfo[104]` de 584, stream de 64 KiB) + `telemetry` (3 bytes + enchimento, `telemInfo[104]` de 1888) = 324 820 bytes pela nossa conta. **Há quem conte 324 824** (4 bytes num sítio desconhecido): por isso cada amostra é validada (o carro do piloto tem o mesmo id na pontuação e na telemetria, a pista é a mesma, textos terminados, números finitos); se não bater durante ~2 s, o estado é "versão desconhecida" — nunca se lê lixo como telemetria.
- Leitura: copia só a pontuação, o cabeçalho da telemetria e a telemetria do piloto, e confere com uma segunda leitura (não há contador de versão confirmado). Amostra nova = o tempo da sessão mudou. No máximo 50 amostras/s para o pipeline (uma volta a Le Mans a 100 Hz passaria `MAX_SAMPLES_PER_LAP`).
- Daqui: pedais sem filtro, mudança (-1/0/1..), rotações, velocidade (|`mLocalVel`|), posição no mundo (**há mapa da pista**), voltas (`mTotalLaps + 1`), distância na volta (da pontuação, ~5 Hz, avançada com a velocidade entre atualizações), tempos (`mLastLapTime`; volta atual = `mElapsedTime − mLapStartET`), boxes (`mInPits`, `mPitState`, `mNumPitstops`), posição, chuva e água na pista (0–1), temperaturas, fases (FCY/Safety Car, formação, fim da sessão). Volta que não conta: `mCountLapFlag ≠ 2` ou `mLapInvalidated` (1.3+). Pista = nome do jogo normalizado (`pista:circuit_de_la_sarthe`); carro = `mVehicleModel` (1.3+; antes, sem carro).
- **A confirmar com o jogo real:** se é preciso ligar "Enable Plugins" nas definições para o jogo criar a `LMU_Data` (dito pela comunidade); o tamanho real (324 820 ou 324 824); a frequência da telemetria e da pontuação; o sinal de `mUnfilteredSteering`; os valores de `mSession` e `mGamePhase` no LMU (vêm do rF2); se a FCY deve contar como Safety Car; `mCountLapFlag`/`mLapInvalidated` logo depois da meta; os limiares de chuva/pista molhada (nossos); se `mInRealtime` passa a falso ao voltar à garagem (é aí que sai o resumo); se os nomes das pistas mudam com a língua do jogo.
- **Não há na memória:** setups (o engenheiro não sugere setup no LMU), botões "UDP Action", semáforos da partida.
- Regras: o regulamento WEC está resumido em `docs/pesquisa/regulamentos.md`, mas ainda não em `rules/` (falha fechada: sem pneus por classe nem mínimos de pressão/camber no esquema).

## Botões do volante (todos os jogos)
- Ler o volante diretamente (DirectInput/Raw Input, ou SDL2 via crate) em modo partilhado — o jogo continua a receber os botões.
- O utilizador escolhe um botão que não esteja mapeado no jogo. Guardar como `device_guid + button_index` na config.

## Linux / Proton (futuro)
- iRacing e ACC sob Proton só expõem a memória partilhada dentro do mesmo prefixo Wine: o agente teria de correr dentro desse prefixo. Não é prioridade.
