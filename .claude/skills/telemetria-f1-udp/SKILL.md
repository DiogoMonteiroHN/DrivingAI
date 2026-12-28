---
name: telemetria-f1-udp
description: Ler e interpretar a telemetria UDP dos jogos EA SPORTS F1 (F1 24, F1 25 e 2026 Season Pack) no agente Rust. Usar ao escrever ou alterar o parser de pacotes, a deteção de sessão/parc fermé, ou o botão "UDP Action" para falar com o engenheiro.
---

# Telemetria UDP dos jogos F1 (EA)

## Fonte de verdade (confirmada)
- **Especificação oficial da EA:** "Data Output from F1 25: 2026 Season Pack" v1.2 — https://forums.ea.com/t5/s/tghpe58374/attachments/tghpe58374/f1-games-game-info-hub-en/61/10/Data%20Output%20from%20F1%2025%202026%20Season%20Pack%20(Season%208).pdf (não copiar o PDF para o repositório).
- Formato usado: `m_packetFormat = 2026`, **24 carros** nos arrays, cabeçalho de 29 bytes, novo pacote 16 (Car Telemetry 2), zonas de asa ativa e DRS na Session, G-forces em int16/1000.
- Tamanhos exatos já implementados e testados: Motion 1325, Session 926, Lap Data 1399, Event 45, Car Telemetry 1448.
- UDP Action 1–12 = `0x00100000 << (n-1)` — confirmado na especificação oficial.

- Nunca adivinhar offsets: ler campo a campo com o `Reader` seguro (sem `unsafe`, sem `repr(packed)`), na ordem da especificação, e testar que o pacote escrito no teste tem o tamanho exato da especificação.

## Regras do agente
- Escutar em `127.0.0.1:20777` (configurável). O jogo escolhe o formato UDP (ex.: 2025) no menu de telemetria: ler `packetFormat` e `gameYear` do cabeçalho e recusar formatos desconhecidos com um aviso claro.
  - "Jogo ligado" (verde) só com pacotes que a app percebe. Se quase tudo o que chega vem noutro formato, a janela fica vermelha e, com o ecrã ao vivo, diz qual é e como mudar (`agent/app/src/formato.rs`; a deteção e o texto são os da verificação do PC, `Heard::wrong_format` e `WrongFormat::text` em `agent/crates/syscheck`). Um pacote solto não muda nada.
  - Com o jogo calado (pausa, menus) as instruções ficam: é aí que o piloto muda o formato. Só saem com pacotes que se percebem, ou com outro jogo ligado.
  - Um F1 23 ou F1 24 (`gameYear` da maioria dos pacotes) não tem o formato 2026: diz-se que o LapsMate não lê esse jogo, e não que mude o formato. Com o ano a 0 ou desconhecido, fala-se do formato. Por confirmar com pacotes a sério de um F1 24.
  - Para não estorvar quem joga (descarga do modelo, clips, atualizações), conta qualquer pacote que chegue, mesmo num formato que não se lê.
- Frequência: o jogo envia até 60 Hz. O parser não pode alocar memória por pacote; reutilizar buffers.
- Pacotes essenciais: Motion, Session, Lap Data, Event, Car Setups, Car Telemetry, Car Status, Car Damage, Session History, Tyre Sets.
- Eventos (`Event`): tratar `BUTN` (botões) — `uint32 buttonStatus` com bit flags, incluindo "UDP Action 1–12" = `0x00100000` … `0x80000000` (cada uma o dobro da anterior; confirmado na especificação oficial). O botão para falar escolhe-se na app e lê-se do volante, como nos outros jogos (skill `telemetria-iracing-acc`, "Botões do volante"); a UDP Action, associada pelo piloto nos controlos do jogo, é a alternativa: só conta sem botão escolhido ou com esse volante desligado (`TalkSource` no pipeline).
- Session: `m_parcFermeRules` (0 desligado, 1 ligado) e `m_ruleSet` dizem se o parc fermé está ativo. Infração ID 49 = "Parc Fermé change".
- Categoria do carro: `m_formula` no pacote Session (0 F1 Modern, 1 Classic, 2 F2, 3 Generic, 4 Beta, 6 Esports, 8 F1 World, 9 Elimination, 13 F1 26). `Formula::car_key` dá a chave do carro (`f1` = regras de 2026, `f1-2025`, `f2`, `formula-<n>`): nunca assumir `f1`, nunca juntar tempos, referências, desgaste ou regras de categorias diferentes, e outra categoria é outra sessão. No site, `web/src/lib/carros.ts` dá o nome.
- Car Setups (ID 5): só o próprio carro em multijogador.
- Bug conhecido (F1 25): pacotes de botão antes do início da corrida podem vir com `gameYear`, `frameIdentifier` e `overallFrameIdentifier` a 0 — não usar esses campos para validar eventos de botão.

## Sessão e regras
- Detetar o tipo de sessão (treinos, qualificação, sprint, corrida, contra-relógio) a partir do pacote Session e entregar ao módulo `regulamentos` para decidir se há parc fermé.
- Gravar cada volta comprimida (ex.: zstd) para envio à cloud; nunca enviar a 60 Hz em tempo real.

## Testes
- Fixtures: ficheiros `.bin` de pacotes reais em `agent/tests/fixtures/f1-25/`.
- Cada tipo de pacote tem um teste de parse com valores conhecidos.
