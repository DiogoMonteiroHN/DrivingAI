---
name: telemetria-iracing-acc
description: Ler telemetria do iRacing (memória partilhada / irsdk) e do Assetto Corsa Competizione (memória partilhada e broadcasting) no agente Rust, e ler botões do volante diretamente. Usar ao adicionar suporte a estes simuladores ou ao push-to-talk fora do F1.
---

# Telemetria iRacing e ACC

## iRacing
- Dados via memória partilhada do SDK oficial (irsdk): cabeçalho com lista de variáveis e buffers rotativos. Ler o nome/tipo/offset das variáveis em runtime — não fixar offsets.
- Sessão (`SessionInfo`) vem em YAML; daí tirar tipo de sessão, pista, carro, se a série é "fixed setup" ou "open setup".
- Frequência típica 60 Hz; o agente faz amostragem para o que precisa.

## Assetto Corsa Competizione
- Memória partilhada: páginas `physics`, `graphics` e `static`. Respeitar as structs da documentação oficial da Kunos (incluída no SDK/fórum oficial). Versão da struct muda entre atualizações: validar `smVersion`/`acVersion`.
- Informação de sessão e de outros carros também pode vir da Broadcasting API (UDP).

## Botões do volante (todos os jogos)
- Ler o volante diretamente (DirectInput/Raw Input, ou SDL2 via crate) em modo partilhado — o jogo continua a receber os botões.
- O utilizador escolhe um botão que não esteja mapeado no jogo. Guardar como `device_guid + button_index` na config.

## Linux / Proton (futuro)
- iRacing e ACC sob Proton só expõem a memória partilhada dentro do mesmo prefixo Wine: o agente teria de correr dentro desse prefixo. Não é prioridade.
