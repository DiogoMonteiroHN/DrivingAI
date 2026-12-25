# Extras da volta (versão 1): telemetria completa e concorrentes

Contrato da 0.2.3 entre a app (`agent/`), o servidor (`supabase/`) e o site (`web/`). Diz o
que a app grava além da volta normal, como o envia, o que o servidor aceita e como o site lê.
Quem faz a app e quem faz o servidor seguem só este documento; se algo aqui estiver errado,
muda-se **primeiro aqui**.

Quem mexe onde: a **app** só em `agent/`; o **servidor** em `supabase/`; o **site** em `web/`, e só lê
(secção 9), menos a exportação dos dados e o interruptor dos outros carros (secção 7).

> **Nada disto toca na volta normal.** O ficheiro da volta (`LMLAP`, bucket `laps`), a tabela
> `laps` e o envio que já existe não mudam. Uma falha nos extras perde só os extras.

## O que há, em três peças

| Peça | Onde fica | Uma por | O que tem |
|---|---|---|---|
| **Ficheiro** `LMEXT` | Storage, bucket `telemetria` | volta | canais do carro do piloto por distância e o traçado de até 4 rivais |
| **Linha do carro** | tabela `lap_extras` | volta | pneus, danos, motor, caixa e combustível no início e no fim da volta, e máximos |
| **Quadro dos concorrentes** | tabela `sessao_concorrentes` | sessão | todos os carros: tempos, setores, posição, pneus, paragens, penalizações por volta |

As três são **só do dono**: nem os colegas de equipa as veem, mesmo com a volta partilhada.
São independentes: qualquer uma pode faltar e o site mostra as outras.

### Só depois de o piloto aceitar o texto de privacidade

Os extras só entram no servidor depois de o piloto aceitar, no site, a versão da Política de Privacidade que
os descreve (`VERSAO_LEGAL` 2026-12-26). A app não sabe nem precisa de saber: grava no PC desde que se
instala e tenta enviar como sempre; enquanto faltar a aceitação, **o servidor** responde «mais tarde» à linha, ao
ficheiro e ao quadro, e a app guarda (secção 6). Nunca responde com uma recusa definitiva: o piloto não perde
dados por ainda não ter aberto o site, dentro dos 14 dias e dos 100 MB que a app guarda. A garantia é a de **não
guardar**: a linha do carro de uma volta chega ao servidor em cada tentativa e é recusada. Para nem sequer sair do PC
era preciso mudar a app.

- **A versão que conta** é a de `extras_versao_minima()`, a única função a mudar (uma migração de uma linha). Vale
  essa ou uma mais nova. Nunca pode ser maior do que a `VERSAO_LEGAL` do site: guarda-o `web/src/legal/legal.test.ts`.
- **Depois de aceitar** não é preciso reabrir a app nem ligar outra vez a conta: o servidor vê a aceitação em cada
  pedido, e a app volta a tentar sozinha em **2 minutos no máximo**, ou uns 2 segundos depois da volta
  seguinte. Se os últimos envios das voltas normais falharam (sem rede), pode demorar até 10 minutos. Com a app
  fechada, segue 10 segundos depois de a abrir.
- **Ler, exportar e apagar** o que já lá está não dependem da aceitação. As voltas normais também não.
- **Quando sair um texto novo que tenha de ser aceite antes** (o dos outros carros, por exemplo), sobe-se a
  `extras_versao_minima()` com ele: até aceitarem outra vez, esperam no PC todos os extras, também os do carro
  do próprio.

### Os outros carros podem estar desligados

A app só junta e envia dados dos outros carros (blocos de rivais no ficheiro e `sessao_concorrentes`) se
`extras_concorrentes()` responder `true`. **Por omissão está desligado.** Desligado: `n_rivais = 0` em todos
os ficheiros e nenhum quadro; os canais do piloto e a linha do carro seguem na mesma. A resposta lê-se ao
arrancar e de 10 em 10 minutos; sem resposta nenhuma ainda, conta como desligado; 404 conta como desligado.
Desligar apaga o quadro à espera no PC e tira os rivais dos ficheiros à espera.

**O que o servidor garante, desligado:** recusa o quadro (403; ou 429 a quem ainda não aceitou o texto novo). **Não** recusa um ficheiro com traçados de rivais:
guarda-o sem o abrir (200). Quem deixa de os mandar é a app, em 10 minutos no máximo, se conseguir perguntar; sem
resposta vale a última que teve. Para o servidor também os recusar, os rivais tinham de ir num ficheiro à parte
(por exemplo `<n>.r.zst`) com uma política própria; só se faz se o Diogo quiser («Por decidir»).

O valor muda-se em **Super Admin → Extras da volta** (com 2FA, fica na auditoria), sem migração nem app nova.
O site segue a mesma regra: desligado, não mostra o separador dos concorrentes e tira os rivais dos ficheiros
antigos antes de os entregar ao browser. O que já estava guardado **não** se apaga: fica fora de vista até se
ligar outra vez.

### Quando saem do servidor

- **Apagar a volta ou a sessão** apaga as linhas (`lap_extras` e o quadro), mas **não os ficheiros `.zst`**: ficam no
  Storage até se apagar a conta, e contam para os 30 MB do piloto e os 300 MB de todos. É o mesmo que já acontece
  com os de `laps`. Só a app apaga o da volta que um flashback desfez. O site não usa um ficheiro sem volta, mas a
  exportação leva-o.
- **Apagar a conta** apaga tudo (função `apagar-conta`).
- Se se decidir **não guardar os outros carros**, uma migração apaga os quadros; os traçados estão dentro dos
  ficheiros e pedem uma limpeza à parte.

Palavras usadas aqui:

- **Ausente** = não se sabe. Nunca se escreve 0 no lugar de ausente.
- **Carro** = o índice do carro nos pacotes do jogo (0 a 23), que não muda durante a sessão.
- **Rodas**, sempre por esta ordem (a do jogo): trás-esquerda, trás-direita, frente-esquerda,
  frente-direita.
- **Volta** = `m_currentLapNum` do jogo, o mesmo número de `laps.numero`.

## 1. O ficheiro `LMEXT`

É comprimido com **zstd** (nível 9, com o tamanho descomprimido declarado, como o `LMLAP`).
O que se segue é o conteúdo descomprimido. Tudo em *little-endian*, sem espaços entre campos.

### Cabeçalho (18 bytes)

| Byte | Tipo | Campo | Regra |
|---|---|---|---|
| 0–4 | 5 bytes | marca | `LMEXT` em ASCII (`4c 4d 45 58 54`) |
| 5 | u8 | versão | `1` |
| 6 | u8 | volta | número da volta |
| 7–10 | u32 | tempo da volta, ms | igual a `laps.tempo_ms`; `0` = não se sabe (`null` em `laps`) |
| 11–12 | u16 | comprimento da pista, m | arredondado para baixo; 1 a 30 000 |
| 13 | u8 | passo rápido, m | 1 a 100; a app escreve **5** |
| 14 | u8 | passo lento, m | 1 a 100; a app escreve **20** |
| 15–16 | u16 | máscara dos canais | bit *n* = o canal *n* vem no ficheiro; o bit 15 é sempre 0 |
| 17 | u8 | número de blocos de rivais | 0 a 4 |

Número de pontos, com divisão inteira: `NR = comprimento / passo rápido + 1` e
`NL = comprimento / passo lento + 1`. O ponto *k* fica a `k × passo` metros da linha de meta.
Limites: `NR ≤ 6001`, `NL ≤ 1501`.

### Canais do piloto

A seguir ao cabeçalho vêm só os canais com o bit a 1, **por ordem do número do canal**. Cada
canal é uma coluna inteira (todos os pontos seguidos). Os de quatro rodas são quatro colunas,
pela ordem das rodas. Limites = depois de converter; fora deles o valor é ausente.

| Bit | Canal | Tipo | Unidade de 1 | Passo | Limites | Campo do jogo (F1 25) |
|---|---|---|---|---|---|---|
| 0 | `rpm` rotações | u16 | 1 rpm | rápido | 1 a 25 000 | CarTelemetry `m_engineRPM` |
| 1 | `g_lat` força G lateral | i16 | 0,01 g | rápido | −50 a 50 g | Motion `m_gForceLateral` |
| 2 | `g_long` força G longitudinal | i16 | 0,01 g | rápido | −50 a 50 g | Motion `m_gForceLongitudinal` |
| 3 | `ers_kj` energia na bateria | u16 | 1 kJ | rápido | 0 a 10 000 | CarStatus `m_ersStoreEnergy` (J ÷ 1000) |
| 4 | `ers_modo` modo do ERS | u8 | id do jogo | rápido | 0 a 3 | CarStatus `m_ersDeployMode` |
| 5 | `ice_kw` potência do motor | i16 | 0,1 kW | rápido | −2000 a 2000 kW | CarStatus `m_enginePowerICE` (W ÷ 100) |
| 6 | `mguk_kw` potência do MGU-K | i16 | 0,1 kW | rápido | −2000 a 2000 kW | CarStatus `m_enginePowerMGUK` (W ÷ 100) |
| 7 | `drs` asa aberta | u8 | 0 ou 1 | rápido | 0 a 1 | CarTelemetry `m_drs` |
| 8 | `aero` asa ativa | u8 | 0 curva, 1 reta | rápido | 0 a 1 | CarTelemetry2 `m_activeAeroMode` |
| 9 | `ultrapassagem` modo ligado | u8 | 0 ou 1 | rápido | 0 a 1 | CarTelemetry2 `m_overtakeActive` |
| 10 | `motor_c` temperatura do motor | u8 | 1 °C | lento | 1 a 250 | CarTelemetry `m_engineTemperature` |
| 11 | `pneu_sup_c` superfície, 4 rodas | u8 | 1 °C | lento | 1 a 250 | CarTelemetry `m_tyresSurfaceTemperature` |
| 12 | `pneu_int_c` interior, 4 rodas | u8 | 1 °C | lento | 1 a 200 | CarTelemetry `m_tyresInnerTemperature` |
| 13 | `travao_c` travões, 4 rodas | u16 | 1 °C | lento | 1 a 2000 | CarTelemetry `m_brakesTemperature` |
| 14 | `pressao_psi` pressão, 4 rodas | u16 | 0,01 psi | lento | 1 a 100 psi | CarTelemetry `m_tyresPressure` |

Velocidade, acelerador, travão, mudança, volante e tempo do piloto **não se repetem**: já estão
no `LMLAP` da mesma volta.

### Blocos dos rivais

Depois dos canais, um bloco por rival, com os blocos por ordem crescente de (carro, volta) e
sem pares repetidos. Cada bloco tem 8 bytes de cabeçalho e cinco colunas de `NR` pontos (passo
rápido): `8 + 9 × NR` bytes.

| Ordem | Tipo | Campo | Regra |
|---|---|---|---|
| 1 | u8 | carro | 0 a 23 |
| 2 | u8 | volta **dele** | pode ser diferente da do piloto |
| 3 | u8 | papéis | soma de 1 = o da frente, 2 = o de trás, 4 = o líder, 8 = o autor da volta mais rápida; 1 a 15 |
| 4 | u8 | estado | soma de 1 = volta anulada pelo jogo, 2 = passou pelas boxes; 0 a 3 |
| 5 | u32 | tempo da volta dele, ms | 0 = não se sabe |
| 6 | u32 × NR | `t` tempo desde o início da volta dele, ms | 0 a 3 600 000 |
| 7 | u16 × NR | `v` velocidade, km/h | 0 a 500 |
| 8 | u8 × NR | `a` acelerador, em 0,5 % | 0 a 200 |
| 9 | u8 × NR | `b` travão, em 0,5 % | 0 a 200 |
| 10 | i8 × NR | `m` mudança | −1 marcha-atrás, 0 ponto-morto, 1 a 8 |

A diferença para o rival em cada ponto da pista é `t do piloto (LMLAP) − t do rival`. (Para os
pedais e a velocidade há um pequeno desvio entre os dois: secção 2.)

### Como se escreve uma coluna

1. Converte-se para a unidade da tabela e arredonda-se ao inteiro mais próximo (metades para
   longe do zero, como o `f32::round` do Rust).
2. **Ausente** é um valor reservado do tipo: `u8` 255, `u16` 65 535, `u32` 4 294 967 295,
   `i8` −128, `i16` −32 768.
3. Colunas de **1 byte**: os valores tal e qual.
4. Colunas de **2 e 4 bytes**: cada valor menos o anterior da mesma coluna, a dar a volta no
   tamanho do tipo (`wrapping_sub`; o primeiro menos 0). O valor de ausente entra nas contas
   como qualquer outro. Cada coluna começa outra vez em 0, incluindo cada roda.

### Quando se recusa um ficheiro

O leitor recusa o ficheiro **inteiro** se:

- o comprimido passar de **512 KB** (524 288 bytes), não for zstd, não declarar o tamanho ou
  declarar mais de **349 627** bytes (o maior possível: 6001 e 1501 pontos, tudo, 4 rivais);
- a marca ou a versão não forem as de cima;
- o comprimento, os passos, `NR`, `NL`, a máscara ou o número de rivais saírem dos limites;
- não houver nenhum canal nem nenhum rival;
- um rival tiver carro, papéis ou estado fora dos limites, ou vier fora de ordem ou repetido;
- o tamanho não for **exatamente** `18 + canais + rivais`, nem um byte a mais.

Um **valor** fora dos limites (por exemplo 251 °C no motor) não recusa o ficheiro: esse ponto lê-se como
ausente. Um tempo de volta acima de 3 600 000 ms lê-se como «não se sabe».

### Exemplo para os testes das duas pontas

Pista a fingir de 20 m, passos 5 e 20 (logo `NR` = 5 e `NL` = 2), volta 3 em 83 456 ms, canais 0,
1, 7, 10, 12 e 14 (máscara `0x5483`) e um rival. **Não são dados reais.** `—` é ausente.

| Desde o byte | Coluna | Valores |
|---|---|---|
| 18 | `rpm` | 11000, 11250, —, 11800, 11750 |
| 28 | `g_lat` | 0; −1,25; −2,40; —; 3,10 |
| 38 | `drs` | 0, 0, 1, 1, — |
| 43 | `motor_c` | 105, 106 |
| 45 | `pneu_int_c` | TE 95, 96 · TD 94, 95 · FE 90, — · FD 91, 92 |
| 53 | `pressao_psi` | TE 21,50, 21,52 · TD 21,48, 21,51 · FE 23,05, — · FD 23,10, 23,12 |
| 69 | rival | carro 6, volta 3, papéis 9 (da frente e volta mais rápida), estado 0, 83 012 ms |
| 77 | `t` | 0, 62, 125, —, 250 |
| 97 | `v` | 288, 289, 290, —, 291 |
| 107 | `a` | 100 %, 100 %, 90 %, —, 0 % (200, 200, 180, 255, 0) |
| 112 | `b` | 0 %, 0 %, 0 %, —, 20 % (0, 0, 0, 255, 40) |
| 117 | `m` | 8, 8, 8, —, 7 |

Descomprimido (122 bytes). O teste tem de dar estes bytes ao escrever e estes valores ao ler:

```text
4c4d45585401030046010014000514835401f82afa000dd4192eceff000083ff
8dfff080368100000101ff696a5f605e5f5aff5b5c66080200640803000109fe
f6060902000603090044440100000000003e0000003f00000082fffffffb0000
00200101000100ddfe2401c8c8b4ff00000000ff280808088007
```

O mesmo, comprimido (131 bytes). Serve para testar a **leitura**; ao comprimir, uma versão
diferente do zstd pode dar outros bytes, por isso não se compara:

```text
28b52ffd207ad103004c4d45585401030046010014000514835401f82afa000d
d4192eceff000083ff8dfff080368100000101ff696a5f605e5f5aff5b5c6608
0200640803000109fef6060902000603090044440100000000003e0000003f00
000082fffffffb000000200101000100ddfe2401c8c8b4ff00000000ff280808
088007
```

Mudanças ao exemplo que têm de ser **recusadas**: qualquer corte (0 a 121 bytes); 1 byte a mais;
byte 0 = `6c`; byte 5 = `02`; bytes 11–12 = `00 00`; byte 13 = `00`; byte 16 = `d4`; byte 17 = `05`
ou `00`; byte 69 = `18`; byte 71 = `00`; byte 72 = `04`. E uma que tem de ser **aceite**, com a
primeira temperatura do motor ausente: byte 43 = `fb`.

## 2. Como a app preenche os pontos

- Cada amostra junta a distância (`m_lapDistance`) aos valores do **mesmo** instante do jogo
  (`m_frameIdentifier`). Do Motion, CarStatus e CarTelemetry2 usa-se o último valor, se tiver
  **até 1 s** de tempo de sessão; mais velho é ausente.
- **Contínuos** (todos menos os de baixo): interpolação linear entre as duas amostras à volta
  do ponto, se estiverem a **20 m** ou menos uma da outra e as duas tiverem valor. Senão, ausente.
- **Estados** (`ers_modo`, `drs`, `aero`, `ultrapassagem`, mudança): o valor da amostra mais
  próxima dessas duas (empate: a de trás).
- Antes da primeira amostra ou depois da última: o valor dela, se estiver a 5 m ou menos.
- **O `LMLAP` anda um pacote atrás.** Na volta normal, a velocidade, os pedais e a mudança são os
  do pacote **anterior** ao da distância (o `LapData` chega antes do `CarTelemetry` do mesmo
  instante); aqui e nos rivais são do mesmo instante. A 300 km/h são perto de 1,4 m a 60 Hz e 4 m a
  20 Hz. O tempo (`t`) não tem este desvio. Alinhar a volta normal é outro passo: muda o que a voz
  e as referências já usam.
- Um canal **sem um único valor** na volta não vai (bit a 0). Sem nenhum canal nem rival, não
  há ficheiro.
- Sem o comprimento da pista, não há ficheiro.

### O que conta como ausente

Em todos: valor não finito, fora dos limites ou de um pacote que deixou de vir. Além disso:

| Dado | É ausente quando |
|---|---|
| `rpm` | ainda não se viu um valor acima de 0 nesta sessão |
| `ers_kj`, `ers_modo`, ERS da linha do carro | a categoria não é F1 (`Formula::f1_tyres`) ou ainda não se viu energia acima de 0 nesta sessão |
| `ice_kw`, `mguk_kw` | ainda não se viu esse canal diferente de 0 nesta sessão |
| `drs` | ainda não se viu `m_drsAllowed` = 1 nem `m_drs` = 1 nesta sessão (um carro de 2026 não tem DRS) |
| `aero`, `ultrapassagem` | não veio o pacote 16 ou o carro tem `m_2026Regulations` = 0 |
| temperaturas e pressões | o valor é 0 (o jogo ainda não as escreveu) |
| desgaste, bolhas | os quatro desgastes são 0 (o jogo não conta, ou ainda não contou) |
| danos, motor e caixa | ainda não se viu desgaste dos pneus acima de 0 nesta sessão; depois disso, 0 é mesmo «sem dano» |
| combustível | é 0 ou menos |
| tudo o que é desgaste, danos, componentes e combustível | **contrarrelógio** (tipo de sessão 18) |
| tudo | sessão com UID 0; piloto a assistir (`m_isSpectating`) |

**Outros jogos** (iRacing, ACC, LMU): a tradução deixa quase tudo a zero, por isso só há `rpm`
no ficheiro e `rpm_max` na linha do carro. Os outros canais ficam **desligados pelo jogo**, não
pelo valor. Sem rivais e sem quadro de concorrentes.

**«Your Telemetry: Restricted»** (é o valor de fábrica do jogo) põe a zero, nos carros dos
**outros** humanos, campos do CarStatus e do CarDamage. Este contrato **não usa nenhum desses
campos dos rivais**, por isso não há zeros para confundir. Tempos, posição, composto, idade dos
pneus, velocidade, pedais e mudança não estão na lista do jogo. Mesmo assim: se a velocidade, o
acelerador ou o travão de um rival forem 0 numa volta completa inteira, essa coluna vai toda
ausente. O carro do próprio piloto vê-se sempre.

## 3. Concorrentes (só F1 25)

### Identificação, sem nomes

- Um carro é o seu **índice** (0 a 23) mais a **equipa** (`m_teamId`). O site escreve
  «Carro 7 · equipa» com **índice + 1**.
- **Humanos:** nunca se lê nem guarda nome, gamertag, id de rede, plataforma, nacionalidade nem
  **número de corrida** (foi a pessoa que o escolheu, e repete-se de sessão em sessão). No pacote
  4 esses bytes saltam-se; não passam por nenhuma variável nem pelo registo da app.
- **IA:** podem guardar-se `m_driverId` (`piloto`) e `m_raceNumber` (`numero`).
- Só é IA quem o pacote 4 disser: `m_aiControlled` = 1 e `m_driverId` ≠ 65 535. Sem pacote 4, é
  humano. Um carro que foi humano **uma vez** na sessão fica humano até ao fim dela.
- Equipa 65 535 ou acima de 999: sem a chave `equipa`.
- Só entram carros com `m_resultStatus` de 2 a 7.

### Que rivais têm traçado

Escolhem-se quando a volta do piloto sai para a app (até 800 m ou 20 s depois da meta, como já é
hoje), com a classificação do momento em que ele cruzou a meta:

| Papel | Quem | Porquê |
|---|---|---|
| 1 | posição do piloto − 1 | quem ele quer passar |
| 2 | posição do piloto + 1 | quem o quer passar |
| 4 | posição 1 | o ritmo da corrida |
| 8 | autor da volta válida mais rápida da sessão | onde há tempo para ganhar |

- **Corrida e sprint:** os quatro papéis. **Treinos e qualificação:** só o 8 (na pista, quem está
  à frente ou atrás não disputa a posição). **Contrarrelógio** e tipo de sessão desconhecido:
  nenhum.
- Para os papéis 1, 2 e 4 vai a **última volta completa** que esse carro tiver quando a volta do
  piloto sai para a app. É por isso que o de trás pode levar a volta anterior: o campo `volta`
  diz qual é.
- Para o papel 8 vai a volta mais rápida, e só se a app tiver o traçado **dessa** volta. Se for do
  próprio piloto, ou de antes de a app abrir, o papel não vai.
- O mesmo carro com a mesma volta em vários papéis é **um** bloco com os papéis somados.
- Uma volta de rival só é completa se tiver amostras a 60 m ou menos das duas pontas e nenhum
  buraco maior do que 20 m, a regra que já vale para as voltas do piloto.

### Quadro da sessão (`sessao_concorrentes.dados`)

```json
{
  "v": 1,
  "final": false,
  "carros": [
    {
      "carro": 0, "ia": false, "eu": true, "equipa": 478, "grelha": 3, "pos": 2, "estado": 2,
      "paragens": 0, "pen_s": 0, "avisos": 1,
      "voltas": {
        "t": [93120, 90514], "s1": [31200, 29880], "s2": [34020, 33344], "s3": [27900, 27290],
        "ok": [1, 1], "meta": [93120, 183634], "pos": [2, 2], "comp": [17, 17],
        "idade": [1, 2], "box": [0, 0], "pen": [0, 0]
      }
    },
    {
      "carro": 6, "ia": false, "equipa": 477, "grelha": 1, "pos": 1, "estado": 2,
      "paragens": 0, "pen_s": 0, "avisos": 0,
      "voltas": {
        "t": [91870, 90122], "s1": [30510, null], "s2": [33660, null], "s3": [27700, null],
        "ok": [1, 1], "meta": [91870, 181992], "pos": [1, 1], "comp": [16, 16],
        "idade": [1, 2], "box": [0, 0], "pen": [0, 0]
      }
    },
    {
      "carro": 11, "ia": true, "equipa": 484, "piloto": 112, "numero": 81, "grelha": 2,
      "pos": 3, "estado": 7, "voltas": { "t": [94055], "pos": [3], "comp": [17] }
    }
  ]
}
```

Chaves de cima, as três obrigatórias: `v` (1), `final` (verdadeiro só depois do pacote 8) e
`carros` (1 a 24, sem carros repetidos). Uma chave desconhecida, em qualquer nível, faz recusar.
**Não há texto nenhum**: só números, verdadeiro/falso e listas. Sem valor = **sem a chave**
(`null` só dentro das listas de `voltas`).

| Chave do carro | Obrigatória | Valor | Campo do jogo |
|---|---|---|---|
| `carro` | sim | inteiro 0 a 23 | índice |
| `ia` | sim | verdadeiro ou falso | Participants `m_aiControlled` |
| `eu` | não | só `true`, e só num carro | `m_playerCarIndex` |
| `equipa` | não | inteiro 0 a 999 | Participants `m_teamId` |
| `piloto` | não; só com `ia` verdadeiro | inteiro 0 a 999 | Participants `m_driverId` |
| `numero` | não; só com `ia` verdadeiro | inteiro 1 a 255 | Participants `m_raceNumber` |
| `grelha` | não; só corridas | inteiro 1 a 24 | LapData `m_gridPosition` |
| `pos` | não | inteiro 1 a 24 | LapData `m_carPosition` |
| `estado` | não | inteiro 2 a 7 (ids do jogo) | LapData `m_resultStatus` |
| `paragens` | não | inteiro 0 a 99 | LapData `m_numPitStops` |
| `pen_s` | não | inteiro 0 a 255, segundos | LapData `m_penalties` |
| `avisos` | não | inteiro 0 a 255 | LapData `m_totalWarnings` |
| `voltas` | não | objeto com as listas de baixo | |

O pacote 8 (classificação final) substitui `grelha`, `pos`, `estado`, `paragens` e `pen_s`.

Em `voltas`, cada lista tem 1 a 100 inteiros ou `null`; a posição *i* é a **volta i + 1**. A app
escreve todas as listas de um carro com o mesmo tamanho e deixa de fora as que só teriam `null`.
Quem lê trata o que falta no fim como `null`.

| Lista | Valor | De onde vem |
|---|---|---|
| `t`, `s1`, `s2`, `s3` | ms, 1 a 3 600 000 | pacote 11 (minutos × 60 000 + ms); 0 = `null` |
| `ok` | 1 válida, 0 anulada | pacote 11, bit `0x01` de `m_lapValidBitFlags`; `null` sem `t` |
| `meta` | ms, 0 a 86 400 000: instante da sessão em que **acabou** a volta | na primeira LapData em que o relógio já é o da volta seguinte, `m_sessionTime` × 1000 − `m_currentLapTimeInMS`; `null` se ele nunca recomeçar |
| `pos` | 1 a 24 | LapData em que o número da volta muda; se faltar, pacote 15 (0 = `null`) |
| `comp` | id visual, 1 a 255 (16 macio, 17 médio, 18 duro, 7 intermédio, 8 chuva) | pacote 11, `m_tyreStintsHistoryData` (`m_endLap` 255 = até agora) |
| `idade` | voltas do jogo de pneus, 0 a 200 | CarStatus `m_tyresAgeLaps` na última amostra dessa volta (o relógio ainda é o dela) com o carro fora das boxes: se o lugar dele for antes da meta, contam os pneus velhos, que fizeram a volta |
| `box` | paragens **até aí**, 0 a 99 | LapData na meta |
| `pen` | segundos de penalização **até aí**, 0 a 255 | LapData na meta |

- Só entram voltas **acabadas** (o pacote 11 conta também a que vai a meio). Uma volta com `t` 0
  é `null`, mesmo com os bits de validade ligados.
- **Na meta, o número da volta, o relógio (`m_currentLapTimeInMS`) e a distância podem não mudar no mesmo
  pacote.** Cada carro espera pelo seu relógio: um relógio que diga que a volta começou mais de 2 s antes de a
  anterior acabar ainda é o da anterior. Até recomeçar não há `meta` nem pontos do traçado dessa volta, e não se
  perde a ordem: se for só o relógio a mudar primeiro, ao pé da linha, também não é um flashback.
- **Diferenças** (só corridas): para o carro *x* na volta *n*, `meta de x − meta do líder`, com o
  líder = quem tem `pos` 1 nessa volta, e `meta de x − meta do piloto`. Fazem-se ao ler; não se
  guardam, para não haver duas verdades.
- O pacote 11 traz a história toda: quem abre a app a meio recebe os tempos desde a volta 1, com
  `meta`, `pos`, `idade`, `box` e `pen` a `null` no que não se viu.

## 4. A linha do carro (`lap_extras.carro`)

```json
{
  "v": 1,
  "boxes": false,
  "ini": {
    "comp": 17, "comp_real": 19, "idade": 4, "comb_kg": 61.42, "ers_mj": 3.91,
    "desg": [5.12, 5.3, 6.01, 5.77], "trav": [0, 0, 1, 1], "bolhas": [0, 0, 0, 0],
    "asa_fe": 0, "asa_fd": 0, "asa_t": 0, "fundo": 0, "difusor": 0, "lateral": 0,
    "caixa": 2, "motor": 1, "ice": 12, "mguh": 8, "mguk": 7, "es": 5, "ce": 6, "tc": 9,
    "avarias": 0
  },
  "fim": {
    "comp": 17, "comp_real": 19, "idade": 5, "comb_kg": 59.98, "ers_mj": 3.2,
    "desg": [6.48, 6.7, 7.52, null], "trav": [0, 0, 1, 1], "bolhas": [0, 0, 0, 0],
    "asa_fe": 4, "asa_fd": 0, "asa_t": 0, "fundo": 0, "difusor": 0, "lateral": 0,
    "caixa": 2, "motor": 1, "ice": 12, "mguh": 8, "mguk": 7, "es": 5, "ce": 6, "tc": 9,
    "avarias": 0
  },
  "ers_gasto_mj": 3.35, "ers_mguk_mj": 2.64, "rpm_max": 12480, "motor_max_c": 118,
  "pneu_max_c": [104, 105, 101, 100], "travao_max_c": [720, 731, 905, 911]
}
```

`v` (1) e `boxes` (esteve na via das boxes nesta volta) são obrigatórias. As outras só vão com
valor; ausente = **sem a chave** (nas listas de quatro rodas, `null` nessa roda). Chave
desconhecida faz recusar. Com só `v` e `boxes`, a app não envia a linha.

| Chave de `ini` e `fim` | Valor | Campo do jogo |
|---|---|---|
| `comp`, `comp_real` | inteiro 1 a 255 | CarStatus `m_visualTyreCompound`, `m_actualTyreCompound` |
| `idade` | inteiro 0 a 200 | CarStatus `m_tyresAgeLaps` |
| `comb_kg` | 0 a 500, 2 casas | CarStatus `m_fuelInTank` |
| `ers_mj` | 0 a 10, 2 casas | CarStatus `m_ersStoreEnergy` |
| `desg` | 4 rodas, 0 a 100 %, 2 casas | CarDamage `m_tyresWear` |
| `trav`, `bolhas` | 4 rodas, inteiro 0 a 100 % | CarDamage `m_brakesDamage`, `m_tyreBlisters` |
| `asa_fe`, `asa_fd`, `asa_t` | inteiro 0 a 100 % | `m_frontLeftWingDamage`, `m_frontRightWingDamage`, `m_rearWingDamage` |
| `fundo`, `difusor`, `lateral` | inteiro 0 a 100 % | `m_floorDamage`, `m_diffuserDamage`, `m_sidepodDamage` |
| `caixa`, `motor` | inteiro 0 a 100 % | `m_gearBoxDamage`, `m_engineDamage` |
| `ice`, `mguh`, `mguk`, `es`, `ce`, `tc` | inteiro 0 a 100 % (desgaste) | `m_engineICEWear`, `…MGUHWear`, `…MGUKWear`, `…ESWear`, `…CEWear`, `…TCWear` |
| `avarias` | soma, 0 a 15 | 1 `m_drsFault`, 2 `m_ersFault`, 4 `m_engineBlown`, 8 `m_engineSeized` |

| Outra chave | Valor | De onde vem |
|---|---|---|
| `ers_gasto_mj`, `ers_mguk_mj`, `ers_mguh_mj` | 0 a 40, 2 casas | último `m_ersDeployedThisLap`, `m_ersHarvestedThisLapMGUK` e `…MGUH` da volta |
| `rpm_max` | inteiro 1 a 25 000 | maior `rpm` das amostras |
| `motor_max_c` | inteiro 1 a 250 | maior `motor_c` |
| `pneu_max_c`, `travao_max_c` | 4 rodas, inteiros 1 a 200 e 1 a 2000 | maior `pneu_int_c` e `travao_c` de cada roda |

- `ini` = primeira leitura do CarStatus e do CarDamage entre 0 e **300 m** da volta. Se não
  chegar até aí, sem `ini`. `fim` = última leitura antes da meta.
- `ers_mguh_mj` só vai depois de se ver o MGU-H a dar energia nesta sessão: o carro de 2026 não o
  tem, e um 0 aí seria inventado.
- `m_tyresDamage` não se guarda: o desgaste já diz o que interessa.
- O gasto na volta é `fim − ini`, e **só com o mesmo jogo de pneus**: se o composto mudar, a idade descer (ou, com
  `boxes`, subir mais de uma volta) ou alguma roda der negativo, o carro trocou de pneus a meio e não há gasto
  que se possa dizer. Não se guarda. A volta já tem
  `combustivel_kg` e `desgaste_pct` (em `lap_consumo`): onde o site já os usa, continuam a ser esses.

## 5. Casos especiais

| Caso | O que acontece |
|---|---|
| **Volta que não fecha** (a app não a guarda hoje) | não há ficheiro nem linha. Os extras só existem para uma volta que segue para a fila |
| **Volta incompleta mas guardada** (a app abriu a meio) | seguem, com ausente nos pontos que faltam e sem `ini` |
| **Volta anulada** | seguem como nas outras; a validade está em `laps.valida` |
| **Volta que volta a sair sem ter sido desfeita** (um flashback que a app não conta como desfazer a que já seguiu) | a segunda vai **sem** extras e tira do disco os da primeira: não se sabe qual das duas fica no servidor |
| **Volta com boxes** | `boxes` verdadeiro. Se entrou nas boxes nesta volta, `fim` é a última leitura **antes** de entrar; se saiu nesta volta, `ini` é a primeira **depois** de sair (`m_pitStatus` volta a 0), sem o limite dos 300 m. Se entrou e saiu na mesma volta: `ini` normal e `fim` no fim da volta |
| **Volta 1** | normal; o `t` do rival conta desde o `m_currentLapTimeInMS` do jogo |
| **Última volta** | sai como a volta normal: ao fim de 20 s ou no fim da sessão. O de trás leva a última completa que tiver |
| **Fim da sessão** | o quadro continua a atualizar-se com os pacotes 11 e 8 até mudar o `m_sessionUID`. O pacote 8 pode vir repetido ou antes do último 11: aplicam-se todos, e o resultado é o mesmo |
| **Sessão reiniciada ou outro UID** | é outra sessão: tudo começa do zero e nada passa de uma para a outra |
| **App fechada a meio** | o que está em disco segue no arranque seguinte. **Ao fechar não se enviam extras** (há 2,5 s, que são para as voltas): um pedido deles que vá a meio larga-se logo, sem esperar pela resposta. Se chegou ao servidor, repeti-lo depois não duplica nada |
| **Mudou o índice do piloto, ou passou a assistir** | deita-se fora a volta em curso dos extras. A assistir, o quadro continua a atualizar-se; canais e traçado não |
| **Contrarrelógio ou tipo de sessão desconhecido** | sem rivais e sem quadro |

### Volta que recebe o tempo oficial mais tarde

Uma volta pode seguir sem tempo (`laps.tempo_ms` null, `tempo` = 0 no ficheiro) e recebê-lo depois. A app
desfá-la e envia-a outra vez, uma só vez, com os mesmos canais e rivais e o tempo oficial.

### Flashback

Vale a mesma ordem das voltas normais: o que o jogo desfez deixa de existir. Usa-se o mesmo
sinal que a app já usa para as voltas. O instante do flashback é o `m_sessionTime` do primeiro
pacote depois dele (`T`).

1. **Volta em curso do piloto:** apagam-se as amostras com distância maior do que a do flashback.
   Os máximos e o `ini` refazem-se do que ficou.
2. **Voltou para antes da meta e a volta anterior ainda não saiu:** essa volta reabre, cortada na
   distância do flashback, como já acontece com a normal.
3. **A volta anterior já saiu:** a normal é desfeita (`desfeita-<n>`) e os extras também: apagam-se
   `extras-<n>.*` do disco e cria-se a marca `extras-desfeita-<n>` (secção 6). O caso em que a
   volta normal **não** é desfeita também não desfaz os extras.
4. **Rivais, traçado:** na volta em curso de cada carro, apagam-se os pontos com
   `início da volta + t > T`. O início (`m_sessionTime` − `m_currentLapTimeInMS`) refaz-se a cada
   pacote que traga o relógio dessa volta: na grelha o relógio da sessão já anda e o da volta 1 ainda está a zero. Se `T` for antes
   do início dessa volta, deitam-se fora as voltas em memória que acabaram depois de `T`, e a que ele
   retoma fica sem traçado (incompleta). Se a volta mais rápida acabou depois de `T`, deita-se fora
   também.
5. **Quadro:** em todos os carros apagam-se as voltas com `meta > T`; o pacote 11 volta a escrever o
   resto (cada carro vem mais ou menos uma vez por segundo). Voltas sem `meta` cujo número seja maior
   do que o da última volta acabada desse carro apagam-se também. `final` volta a falso.

O mesmo carro pode ter ficado mais lento ou ter-se despistado na parte desfeita: nada disso fica.

## 6. A app: disco e envio

### Na fila (`<fila>/<sessão local>/`)

| Ficheiro | O que é |
|---|---|
| `extras-<n>.json` | corpo de `carro` da volta *n* |
| `extras-<n>.zst` | ficheiro `LMEXT` da volta *n* |
| `extras-desfeita-<n>` | marca: apagar do servidor o ficheiro da volta *n* antes de enviar o novo |
| `concorrentes.json` | corpo de `dados`; reescreve-se a cada volta do piloto e no fim (depois do pacote 8, no máximo de 2 em 2 s, enquanto mudar). Nunca antes de sair a primeira volta da sessão: sem ela não há pasta |

Escrevem-se como os outros (`.tmp` e mudar o nome, com o disco trancado), **depois** da volta
normal, e comprimem-se na thread da fila, nunca na da telemetria. A 0.2.2 não conhece estes nomes
e ignora-os. Se a volta *n* for recusada ou apagada, os `extras-<n>.*` saem com ela.

### Quando se envia

Só depois de **toda** a fila normal (voltas, medidas, resumos, equipa de todas as sessões) ter
corrido sem ficar parada nem com a sessão expirada, numa segunda passagem pelas sessões, da mais
antiga para a mais nova. Por ronda, até **10 voltas** de extras; se houver mais, a ronda seguinte
vem logo que o envio o permite (10 s). A ronda acaba antes do pedido seguinte se a app for fechar ou
se durante ela chegar algo à fila normal: uma volta, uma desfeita, medidas por curva, o resumo de
uma sessão acabada ou o da equipa. O que a fila normal já tinha deixado para depois (um resumo acima
do limite do dia, por exemplo) não a prende. Cada pedido tem um prazo de **10 s**: é o máximo que uma
volta normal pode esperar por um pedido dos extras já a caminho, mais os 10 s mínimos entre dois
envios, que já existiam. Em cada sessão que já tenha o id do servidor (`remota`), por esta ordem:

1. **Desfeitas.** `DELETE {url}/storage/v1/object/telemetria/{piloto}/{sessao}/{n}.zst`. A linha
   de `lap_extras` já saiu com a de `laps`.
2. **Linha do carro**, de cada volta *n* sem `volta-<n>.json`, `desfeita-<n>` nem
   `extras-desfeita-<n>` por tratar (a linha tem de se prender à volta certa):

   ```http
   POST {url}/rest/v1/lap_extras?on_conflict=session_id,numero
   Content-Type: application/json
   Prefer: resolution=ignore-duplicates,return=minimal

   {"session_id":"<id da sessão>","numero":12,"carro":{"v":1,"boxes":false,"rpm_max":12480}}
   ```
3. **Ficheiro** da mesma volta, com a mesma condição:

   ```http
   POST {url}/storage/v1/object/telemetria/{piloto}/{sessao}/{n}.zst
   Content-Type: application/zstd
   x-upsert: false
   ```
4. **Quadro**, só com a sessão `fechada` ou `parada` e sem voltas normais por enviar:

   ```http
   POST {url}/rest/v1/sessao_concorrentes?on_conflict=session_id
   Content-Type: application/json
   Prefer: resolution=merge-duplicates,return=minimal

   {"session_id":"<id da sessão>","dados":{"v":1,"final":true,"carros":[{"carro":0,"ia":false,"eu":true}]}}
   ```
   Se a sessão continuar depois de `parada`, volta a ir e fica o mais recente. Só se apaga do
   disco se não mudou durante o envio (como o `equipa.json`).

Todos levam `apikey` e `Authorization: Bearer <token>`, como os que já existem. `{piloto}` é o
`sub` do token. O `user_id` **não** se envia: a base de dados põe-no. Cada ficheiro sai do disco
quando o seu pedido fica feito; a linha e o ficheiro da mesma volta não dependem um do outro.

A pasta da sessão só se apaga quando, além do que já se exige hoje, não houver `extras-*` nem
`concorrentes.json`.

### Respostas e o que a app faz

**Feito** = sai do disco. **Fora** = sai do disco, com uma linha no registo. **Guardar** = fica, e
param os extras **desta ronda**; se foi um pedido ao Storage (enviar ou apagar um ficheiro), param
só os **ficheiros** dela, e as linhas das outras voltas e os quadros seguem: com o bucket cheio, os
números não esperam por ele. Sem rede pára tudo. **Renovar** = o mesmo caminho de sessão expirada
de hoje. Vale a primeira linha que servir:

| Resposta | Tabelas | Storage: enviar | Storage: apagar |
|---|---|---|---|
| 2xx | feito | feito | feito |
| corpo com `limite_envio`, ou 429 | guardar | guardar | guardar |
| 409 (ou corpo com `duplicate` / `already exists`) | feito em `lap_extras`; fora no quadro | feito | — |
| 401 (ou corpo com `jwt`) | renovar | renovar | renovar |
| 404 (tabela `PGRST205`, bucket ou função em falta) | guardar: servidor antigo | guardar: servidor antigo | **feito** (não havia ficheiro) |
| 400 com `PGRST204` (coluna em falta) | guardar: servidor antigo | — | — |
| 402, 408, 5xx, sem rede | guardar | guardar | guardar |
| os outros 4xx: 400 (`23514`), 403 (`42501`), 413, 415, 422 | fora | fora | fora: a marca e os `extras-<n>.*` dessa volta |

- **Política de Privacidade por aceitar:** é a segunda linha nas tabelas (429 com `limite_envio`) e a dos 5xx no
  Storage. Como em cada volta a linha do carro vai primeiro, a ronda pára ali: um só pedido pequeno de 2 em 2
  minutos, recusado sem ficar guardado, e os ficheiros nem se tentam (só os de uma volta sem linha). O quadro leva a
  mesma resposta, mesmo com os outros carros desligados.
- No Storage o código verdadeiro vem muitas vezes em `statusCode`, dentro de um HTTP 400: usa-se
  esse, como o `classificar_storage` já faz.
- O teto do bucket e a falta de aceitação chegam como **HTTP 500** e **sem** a palavra `limite_envio`: o Storage esconde a
  mensagem da base de dados. Vale a linha dos 5xx, que dá o mesmo (guardar). Respostas vistas num
  Supabase local (Storage 1.84.19, PostgREST 16.5, Postgres 17), pedido a pedido:

  | Pedido | HTTP | Corpo |
  |---|---|---|
  | linha ou quadro, novo ou repetido | 201 ou 200 | — |
  | JSON recusado | 400 | `23514` |
  | volta ou sessão que não existe, ou de outro piloto | 403 | `42501` |
  | linha ou quadro, novo ou a mudar, com a Política de Privacidade por aceitar | 429 | `PT429`, `limite_envio` (e `falta aceitar a Política de Privacidade no site` em `details`) |
  | teto por dia das linhas | 429 | `PT429`, `limite diário` |
  | ficheiro repetido | 400 | `statusCode` 409, `The resource already exists` |
  | ficheiro recusado pela política (volta que não existe, pasta de outro, `x-upsert: true` num que existe) | 400 | `statusCode` 403 |
  | ficheiro com outro tipo; grande demais | 400 | `statusCode` 415; 413 |
  | teto do bucket, ou a Política de Privacidade por aceitar | 500 | `statusCode` 500, `database error, code: PT429` |
  | bucket que não existe | 400 | `statusCode` 404, `Bucket not found` |
  | apagar um ficheiro que não existe | 400 | `statusCode` 404 |
  | tabela que não existe | 404 | `PGRST205` |
- Um erro dos extras **nunca** marca `parou`, nem conta como volta recusada, nem muda a espera
  entre envios. O contador deles é à parte, no registo; o mesmo motivo de espera só se escreve uma
  vez (um servidor antigo responde igual a cada ronda).
- **Corrigido na 0.2.3, na volta normal:** o `classificar_storage` tratava um **402** (projeto sem
  quota) e um **408** (tempo esgotado) como recusa e deitava fora a volta. Passam a esperar, como um
  5xx.

### Servidor antigo, app antiga

- **App nova, servidor antigo:** a tabela responde 404 e a app guarda e acaba a ronda, que começa
  pela linha (pequena) e não pelo ficheiro. Ao fim de 14 dias expira com a sessão. As
  voltas normais seguem como sempre.
- **App 0.2.2, servidor novo:** não envia nada disto e nada do que envia mudou.

## 7. O servidor

Migração `supabase/migrations/20261220058000_telemetria_extras.sql` e teste
`supabase/tests/630_telemetria_extras.sql` (se já houver outros com estes números, os seguintes
livres, com a migração a acabar em `00`).

### Bucket `telemetria`

Privado; `file_size_limit` 524 288; tipos `application/zstd` e `application/octet-stream`.
Políticas em `storage.objects`, só para `authenticated`:

| Operação | Condição |
|---|---|
| ler, apagar | a primeira pasta é o `auth.uid()` |
| enviar | o mesmo, e `storage.operation() in ('storage.object.upload', 'object.upload')`, e `pode_enviar_telemetria(bucket_id, name)` |
| mudar | **não há**: substituir é apagar e enviar |

`pode_enviar_telemetria(text, text) returns boolean` (`security definer`, `search_path = ''`):

1. O nome é exatamente `<uid>/<sessão>/<n>.zst`: uuid em minúsculas, *n* de 0 a 999 sem zeros à
   esquerda, `uid` = `auth.uid()`. Senão, `false`.
2. Existe `laps` com essa sessão, esse número e esse `user_id`. Senão, `false`.
3. O piloto aceitou a Política de Privacidade que fala destes dados (`extras_aceites(auth.uid())`). Senão,
   `raise exception 'limite_envio' using errcode = 'PT429'`, como nos tetos: um `false` era uma recusa
   definitiva e a app deitava o ficheiro fora.
4. Tetos, contados em `storage.objects` pelo `metadata->>'size'` (sem tamanho conta 512 KB). Acima
   de qualquer um: `raise exception 'limite_envio' using errcode = 'PT429'`.

| Teto | Valor |
|---|---|
| ficheiros por piloto em 24 h | 3000 |
| bytes por piloto em 24 h | 60 MB (perto de 3000 voltas de 20 KB) |
| bytes por piloto, no total | o menor de 2 GB e **um décimo** do teto de todos: hoje 30 MB, perto de 1500 voltas de 20 KB (3000 a 4500 com os tamanhos medidos na corrida sintética, secção 8) |
| bytes de todos os pilotos | `telemetria_teto_global()` = **300 MB** enquanto o projeto estiver no plano grátis (1 GB para tudo) |

O teto de todos está numa função à parte para se mudar com uma migração de uma linha. Ele protege
as voltas normais: quando enche, são os extras que esperam. O décimo por piloto é para que ninguém
o encha sozinho: quem chega ao seu máximo espera, os outros continuam. Com o teto alto (plano pago),
a soma por envio deixa de servir e passa a contador.

### Tabelas

```sql
create table public.lap_extras (
  session_id uuid not null,
  numero int not null,
  user_id uuid not null default auth.uid() references public.profiles (id) on delete cascade,
  carro jsonb not null check (public.extras_carro_ok(carro)),
  criado_em timestamptz not null default now(),
  primary key (session_id, numero),
  foreign key (session_id, numero) references public.laps (session_id, numero) on delete cascade
);
create table public.sessao_concorrentes (
  session_id uuid primary key references public.sessions (id) on delete cascade,
  user_id uuid not null default auth.uid() references public.profiles (id) on delete cascade,
  dados jsonb not null check (public.sessao_concorrentes_ok(dados)),
  criado_em timestamptz not null default now()
);
```

| | `lap_extras` | `sessao_concorrentes` |
|---|---|---|
| Índice extra | `(user_id)` | `(user_id)` |
| Concedido a `authenticated` | `select`, `delete`, `insert (session_id, numero, carro)` | `select`, `delete`, `insert` e `update (session_id, dados)` |
| `anon` | nada | nada |
| RLS para ler e apagar | `user_id = auth.uid()` | `user_id = auth.uid()` |
| RLS para escrever | o mesmo, e a volta existe e é dele | o mesmo, a sessão existe e é dele, **e `extras_concorrentes()` é verdadeiro** (senão 403) |
| Antes das políticas (trigger `…_aceitacao`) | sem a Política de Privacidade aceite: 429 `limite_envio`, sem gastar o teto por dia | o mesmo, a inserir e a mudar |
| Teto por dia (`limite_diario`) | `'extras', '3000'` | `'concorrentes', '400'`; mudar conta à parte: `'concorrentes-mudar', '400'` (um quadro por sessão, há no máximo 200 sessões por dia, e o dobro para os que voltam a ir) |
| Tamanho máximo do JSON como texto | 4096 | 262 144 |

As funções `extras_carro_ok` e `sessao_concorrentes_ok` conferem as secções 3 e 4 à letra: lista
**fechada** de chaves em todos os níveis, tipos, limites, tamanhos das listas, inteiros onde se
diz inteiro, no máximo um `eu`, carros sem repetir, e `piloto`/`numero` recusados se `ia` não for
verdadeiro. São `immutable` e devolvem falso, nunca erro.

O que o servidor **não** recusa, para a app não contar com isso: mais casas decimais do que as
desta página (só o limite e o tamanho do JSON contam), `5.0` onde se pede um inteiro (é inteiro), e
um `ini`, `fim` ou `voltas` vazio. O tamanho conta-se no texto que o Postgres escreve (com um espaço
depois de cada `:` e `,`), não no que a app enviou: 22 carros e 57 voltas dão perto de 77 000.

Para as listas grandes usa-se `jsonb_path_exists` em modo **`strict`**: em `lax` o jsonpath abre
as listas de dentro e aceita `[1,[2]]`. Medido no Postgres local com 22 carros e 57 voltas: 16 a
46 ms, contra 205 ms elemento a elemento.

### A aceitação da Política de Privacidade

Três funções, fechadas a `anon` e a `authenticated` (diriam a um piloto o que outro aceitou):

| Função | O que faz |
|---|---|
| `extras_versao_minima() returns text` | a data da versão, hoje `2026-12-26`. É o único sítio onde está |
| `extras_aceites(uuid) returns boolean` | `profiles.termos_versao` é essa ou mais nova? Compara-se como texto (`AAAA-MM-DD`): a coluna só confere a forma, e uma data impossível dava um erro que a app tomava por recusa |
| `extras_exigir_aceitacao()` | o trigger de `lap_extras` e de `sessao_concorrentes`. É um trigger e não uma política porque a política só sabe responder 403, que para a app é definitivo |

### O interruptor dos outros carros

`extras_config` tem uma só linha, com `concorrentes` a **falso**. Ninguém lhe chega diretamente (RLS sem
políticas); usa-se por três funções, todas `security definer`:

| Função | Quem | O que faz |
|---|---|---|
| `extras_concorrentes() returns boolean` | `authenticated` (a app e o site) | `POST {url}/rest/v1/rpc/extras_concorrentes`, corpo `{}` → `true` ou `false` |
| `definir_extras_concorrentes(p_ligado boolean)` | Super Admin com 2FA | liga ou desliga; a mudança fica na auditoria, área `extras` |
| `admin_extras() returns jsonb` | Super Admin com 2FA | `{bytes, teto, ficheiros, quadros, concorrentes}`: só contagens, nada de um piloto em particular |

O site avisa em **todas** as páginas do Super Admin quando os ficheiros passam dos **70 %** do teto (210 de
300 MB). A conta é a mesma do teto: um ficheiro sem tamanho conta 512 KB.

### O que mais tem de saber do bucket e das tabelas

| Onde | O que muda |
|---|---|
| `supabase/functions/apagar-conta/handler.ts` | aceitar o bucket `telemetria` e apagar também a pasta dele. **Publicar antes da migração** |
| `ficheiros_da_conta` | juntar `telemetria` |
| `exportar_meus_dados` | `lap_extras` na parte `voltas`; `sessao_concorrentes` na parte `conversas` (vai por páginas de 20 sessões); nomes na lista `telemetria` da parte `ficheiros`, com o bucket à frente (`telemetria/<uid>/…`) como os de `laps`. Vêm do Storage e não de `laps`: assim sai também o ficheiro que ficou de uma volta apagada |
| `exportar_resumo`, `web/src/lib/exportar.ts` e a rota de exportar | o bucket novo; as páginas de `ficheiros` são as da lista maior. Com um número por linha, 20 corridas de 78 voltas davam 5,2 MB e a Vercel só responde até 4,5 MB: acima de 4 MB o JSON vai sem espaços (1,7 MB) |
| `custos_por_piloto`, `admin_metricas` | somar os bytes de `telemetria` aos de `laps` |

Ordem de lançamento: função `apagar-conta` → migração → site (o ecrã e, quando estiver aprovado, o texto de
privacidade com `VERSAO_LEGAL` novo) → app 0.2.3. Entre a migração e o site ninguém consegue ainda aceitar a
versão nova, e por isso nenhum extra entra. A app é a última: é ela que começa a gravar. Ligar o
interruptor dos outros carros é um passo à parte, depois de a política publicada falar deles.

## 8. Limites e o que se corta primeiro

| O quê | Limite | Ao passar |
|---|---|---|
| Ficheiro por volta | 349 627 bytes descomprimido, por construção (4 rivais, 6001 pontos) | não acontece: sempre abaixo dos 512 KB |
| Memória da app para os extras | 5 MB no pior caso (pista de 30 km); perto de 1 MB numa pista normal | reservada quando se sabe o comprimento da pista: numa sessão normal, **uma vez**. Se o tipo de sessão ou o comprimento mudarem, larga-se e reserva-se outra vez, até 8 vezes por sessão; daí em diante a sessão fica sem extras |
| Por carro em pista | 2 voltas de traçado (a que vai a meio e a última completa), mais uma cópia da mais rápida | a mais velha é substituída |
| Voltas fechadas à espera com extras | 4 | a mais antiga perde os extras; a volta fica |
| Voltas com extras a caminho do disco (fila em memória da app) | 4 | a nova segue sem extras; com essa fila a meio, o quadro espera pela vez seguinte |
| Extras em disco | 100 MB | 1.º ficheiros `.zst` mais antigos, 2.º linhas `.json` mais antigas, 3.º quadros mais antigos |
| Fila toda em disco | 500 MB (já existe) | saem **todos** os extras antes de sair a primeira volta |
| Idade na fila | 14 dias (já existe) | sai com a sessão |

No caminho em tempo real não se reserva memória por pacote: escreve-se em grelhas já reservadas.
Um erro ou *panic* nos extras apanha-se ali, desliga os extras até à sessão seguinte e fica no
registo.

**Tamanhos esperados** (medidos com voltas **sintéticas**, com ruído; falta medir com o jogo): 7 a
16 KB por volta só com o piloto, 10 a 25 KB com 4 rivais, ou seja 0,6 a 1,4 MB numa corrida de
57 voltas. A linha do carro ocupa 0,6 KB; o quadro de 22 carros e 57 voltas, 45 KB na base de dados.

**Medido na app** com a corrida sintética de 24 carros a 60 Hz (`corrida_24`, em
`agent/crates/pipeline/examples`; os sinais dela são mais lisos do que os do jogo, por isso os
ficheiros verdadeiros podem ser maiores). 57 voltas de 5 km: ficheiros de 6,5 a 10,4 KB, com até 4
rivais; linha de 0,7 KB; quadro de 65 KB em texto; 0,6 MB de memória reservada. Pista de 30 km:
ficheiros de 24 a 32 KB e 3,2 MB de memória.

## 9. Como o site lê

- Só quando o piloto abre o separador **Carro** ou **Concorrentes** do modo avançado. A página da sessão só
  pergunta se há extras: não traz nenhum.
- **O servidor do site** (`…/avancado/extras`) vai buscar o ficheiro com a sessão de quem pede: a RLS decide,
  sem chave de serviço. O browser não tem zstd, por isso é no servidor que `web/src/lib/extras-ficheiro.ts`
  confere o tamanho comprimido (≤ 512 KB) e o que o cabeçalho do zstd declara, e só depois descomprime, com
  `zstdDecompressSync` e `maxOutputLength` de 349 627. Um ficheiro recusado conta como não haver. Bytes que
  venham **depois** do zstd não se leem e não o recusam.
- **O browser** recebe o mesmo conteúdo em gzip (sem os rivais, se estiverem desligados) e lê-o com o mesmo
  leitor do servidor, `web/src/lib/extras-formato.ts`, com os mesmos limites.
- Usa o ficheiro só se `volta` = `laps.numero` **e** `tempo` = `laps.tempo_ms` (0 para `null`):
  é o `saoDaVolta`.
  Assim, um ficheiro que ficou de uma volta desfeita nunca aparece na que a substituiu.
- Ausente mostra-se como falta de dado (linha interrompida, «—»), nunca como 0.
- Ao comparar com um rival onde se trava ou se acelera, menos de **5 m** de diferença não é
  diferença: pode ser só o desvio de um pacote do `LMLAP` (secção 2). O site escreve «igual»: nem número,
  nem cor, nem frase do engenheiro.
- A tabela de nomes das equipas (id → nome) é do site (`web/src/lib/equipas-f1.ts`, feita pela lista de ids da
  especificação da EA para o F1 25 e o pacote de 2026); um id desconhecido mostra só «Carro 7». O id do
  piloto e o número de um carro da IA **não** saem do servidor.
- Sem extras (voltas antigas, outra app, fila por enviar, servidor sem a migração), não há separadores. Se a
  sessão é do F1 25 e tem menos de 14 dias, o cartão «A tua equipa», o modo avançado e uma volta sem dados do
  carro dizem que eles **podem ainda estar a chegar do PC** (`podemChegar`, em `web/src/lib/extras-ecra.ts`): é o caso
  de quem acabou de aceitar o texto novo. O site não sabe se vêm a caminho, por isso só diz «podem». Depois disso,
  ou nos outros jogos, diz como antes que a sessão não os tem.
- **Vezes no limitador** é uma conta do site, não do jogo: a rotação a 98,5 % ou mais do máximo **desta
  volta**, parada durante pelo menos 25 m, a fundo e fora da mudança mais alta. O jogo tem o valor certo
  (`m_maxRPM`, CarStatus), mas esta versão não o grava. O ecrã diz que é uma medida nossa.
- **Bateria:** o gráfico do MGU-K mostra o sinal tal como vem. «Recuperada na volta» só aparece no carro com o
  total que o jogo publica; se `mguk_kw` fica negativo a recuperar está por confirmar.
- Gravam-se mas **não se mostram**: as forças G, o modo do ERS e os avisos dos comissários.

## Onde as duas propostas discordavam

| Assunto | Decisão | Porquê |
|---|---|---|
| Número de corrida dos humanos | não se guarda; «Carro N» é o índice + 1 | o número é escolhido pela pessoa e repete-se entre sessões: dava para a reconhecer |
| Concorrentes por volta ou por sessão | um quadro por **sessão** | os rivais acabam a volta depois do piloto e um flashback muda voltas antigas: por volta, a linha nascia errada |
| Quadro em ficheiro binário ou tabela | tabela com JSON conferido | evita um segundo formato e uma política de «mudar» no Storage; é o que `sessao_equipa` já faz |
| Pneus, danos e motor no ficheiro ou na linha | só na **linha** | o site mostra a evolução da corrida sem abrir 57 ficheiros, e há uma só verdade |
| Diferenças entre carros | guardam-se os instantes na meta, não as diferenças | uma lista serve para o líder, o piloto e qualquer outro |
| Limite do ficheiro: 512 KB ou 1 MB | 512 KB | o maior possível tem 341 KB **antes** de comprimir |
| Bytes por dia: 150 MB | 60 MB | já chega para as 3000 voltas por dia que `laps` aceita |
| Substituir um ficheiro | apagar e voltar a enviar, com marca própria | não abre a porta a mudar ficheiros; e a falha não prende a volta normal |
| Tempo da volta no cabeçalho | entrou, não estava em nenhuma | é o que deixa o site ignorar um ficheiro de uma volta desfeita |
| Interruptor para desligar os extras | só para os **outros carros**, no servidor, desligado por omissão | a decisão do Diogo está em aberto e não pode prender o motor, a caixa e os pneus do próprio |

## Versões

- A versão está no ficheiro (byte 5) e em `v` nos dois JSON. Quem lê recusa o que não conhece.
- Os passos e a máscara permitem outra resolução e menos canais **sem** mudar de versão.
- Um canal novo, outra ordem, outro tipo ou outra chave **sobem** a versão. O servidor e o site têm
  de aceitar a nova antes de a app a enviar.

## Por decidir (Diogo)

1. **O plano dizia para não guardar concorrentes.** O `docs/PLANO.md` (4.11) diz que de quem não usa
   a app se vê só o comportamento nesta corrida, «sem guardar nem rotular ninguém». Aqui guarda-se,
   sem nomes, só para o dono, e **só se o interruptor for ligado**. É preciso decidir e, se for sim, mudar o
   plano, publicar o texto e ligar em Super Admin → Extras da volta. Se for não, uma migração apaga
   `sessao_concorrentes`.
2. **Humanos com «Restricted».** O jogo não esconde velocidade, pedais nem tempos deles, e aqui
   gravam-se. Se preferires respeitar a intenção, não se grava o **traçado** desses humanos (o quadro
   fica): perde-se quase todo o traçado em corridas online, porque «Restricted» é o valor de fábrica.
3. **Textos legais.** A política de privacidade tem de falar destes dados antes de sair a app 0.2.3,
   com revisão jurídica. A parte do carro do piloto já está escrita em `web/src/legal/`, à espera do sim do Diogo; a
   dos outros carros é só proposta. Tudo em [`docs/legal/extras-da-volta.md`](../legal/extras-da-volta.md).
4. **Plano do Supabase.** Com o travão de 300 MB cabem perto de 15 000 voltas de 20 KB, de **todos**
   os pilotos juntos.
5. **Nomes dos pilotos da IA no site.** São pessoas reais e marcas: guardar o id não obriga a
   mostrar o nome.

6. **Fazer o servidor recusar também os traçados dos rivais** quando a parte dos outros carros está desligada
   (os rivais num ficheiro à parte, com política própria). Hoje só recusa o quadro e confia na app para o resto.

## Texto para a política de privacidade

**Condição para publicar a app 0.2.3.** O texto nas quatro línguas, o que o Diogo decide e o que um jurista
confirma estão em [`docs/legal/extras-da-volta.md`](../legal/extras-da-volta.md). Está em duas partes:

- **A, o teu carro:** já em `web/src/legal/`, com a `VERSAO_LEGAL` 2026-12-26. Espera pelo sim do Diogo e publica-se com o
  site, antes da app 0.2.3;
- **B, os outros carros:** por escrever no site. Antes de ligar o interruptor.

## Por confirmar no jogo

Nada disto está provado com o F1 25 ligado. Para cada linha: o que fazer e o que ver.

| # | Teste | O que confirmar |
|---|---|---|
| 1 | Corrida curta contra a IA, de princípio a fim | tempos, setores, posições e paragens de 3 carros iguais aos do ecrã de resultados do jogo |
| 2 | A mesma corrida | tamanho verdadeiro dos ficheiros (esperado: 10 a 25 KB por volta) e sem quebras de imagem no jogo |
| 3 | A mesma corrida | as diferenças feitas com `meta` batem com as do jogo; repetir com safety car, pausa e bandeira vermelha |
| 4 | Flashback a meio da volta, e outro logo depois da meta | a parte desfeita não aparece, nem no piloto nem nos outros carros; o quadro volta atrás |
| 5 | Paragem nas boxes, numa pista com a box antes da meta e noutra com ela depois | `fim` com os pneus velhos, `ini` da seguinte com os novos |
| 6 | Corrida online com outra pessoa | `m_aiControlled` 0 e `m_driverId` 65 535 nela; nada do nome no ficheiro, no quadro nem no registo da app |
| 7 | A outra pessoa com «Restricted» e depois «Public» | se a velocidade e os pedais dela vêm mesmo com valores nos dois casos |
| 8 | Um humano que sai e a IA fica com o carro | o carro continua «humano», sem número |
| 9 | Carro de 2026 | `aero` e `ultrapassagem` mudam; `drs` ausente; `m_teamId` nos ids 476 a 486 |
| 10 | Carro de F1 anterior a 2026 e carro de F2 | `drs` com valores; no F2, ERS ausente; se `m_enginePowerICE` e `…MGUK` vêm com valores |
| 11 | Travagem forte | se `m_enginePowerMGUK` fica negativo a recuperar; sinal das forças G (qual é travar, qual é virar à direita) |
| 12 | Contrarrelógio | sem desgaste, danos nem combustível; sem rivais; o fantasma não aparece como carro |
| 13 | Danos desligados nas opções | o desgaste conta e os danos ficam a 0, não ausentes |
| 14 | Fim da corrida | ordem do pacote 8 e do último 11; se o 8 vem uma ou várias vezes; `final` verdadeiro |
| 15 | iRacing, ACC e LMU | só `rpm`; as voltas normais continuam a chegar ao site |
| 16 | Passar a meta, em corrida | por que ordem mudam o número da volta, o relógio e a distância, e em quantos pacotes; a app aguenta as seis ordens que se simularam, mas nenhuma foi vista no jogo |

Os códigos com que o Storage responde ao teto, a uma recusa da política e a um bucket que não
existe já se viram num Supabase local (secção 6). A confirmar em produção, que pode ter outra
versão do Storage.

## Ainda não

Concorrentes e canais de outros jogos além da rotação; mostrar isto a colegas de equipa; usar os
extras no engenheiro ao vivo; comparar traçados de sessões diferentes.
