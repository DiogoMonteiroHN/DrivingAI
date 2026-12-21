---
name: telemetria-iracing-acc
description: Ler telemetria do iRacing (memória partilhada / irsdk) e do Assetto Corsa Competizione (memória partilhada e broadcasting) no agente Rust, e ler botões do volante diretamente. Usar ao adicionar suporte a estes simuladores ou ao push-to-talk fora do F1.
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

## Botões do volante (todos os jogos)
- Ler o volante diretamente (DirectInput/Raw Input, ou SDL2 via crate) em modo partilhado — o jogo continua a receber os botões.
- O utilizador escolhe um botão que não esteja mapeado no jogo. Guardar como `device_guid + button_index` na config.

## Linux / Proton (futuro)
- iRacing e ACC sob Proton só expõem a memória partilhada dentro do mesmo prefixo Wine: o agente teria de correr dentro desse prefixo. Não é prioridade.
