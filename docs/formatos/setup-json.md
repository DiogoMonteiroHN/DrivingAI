# Ficheiro de setup do LapsMate (`.json`, versão 1)

Passo 2.8. Um setup (da biblioteca ou de uma volta do próprio piloto) pode ser descarregado
num ficheiro `.json` e importado no site para **comparar** com outro (ficheiro ou setup da
biblioteca) ou para **partilhar** na biblioteca.

> **O F1 25 não lê ficheiros de setup externos.** O ficheiro serve para guardar, partilhar e
> ver lado a lado; o piloto mete os valores à mão na garagem do jogo. O site diz isto nas
> páginas onde o ficheiro aparece.

## Exemplo

```json
{
  "formato": "lapsmate-setup",
  "versao": 1,
  "jogo": "f1-25",
  "carro": "f1",
  "pista": "pista:9",
  "condicao": "seco",
  "tipo": "corrida",
  "temperatura_pista": 38,
  "valores": {
    "asa_frente": 30,
    "asa_tras": 28,
    "reparticao_travoes": 56,
    "pneus_psi": { "fe": 22.5, "fd": 22.5, "te": 21, "td": 21 }
  }
}
```

## Campos

Só estes. Uma chave que não está aqui faz o ficheiro ser **recusado** (não é ignorada).

| Campo | Obrigatório | Valor |
|---|---|---|
| `formato` | sim | sempre `"lapsmate-setup"` |
| `versao` | sim | `1` (número) |
| `jogo` | sim | `"f1-25"`, `"iracing"` ou `"acc"`; só se importam jogos com regras no LapsMate (hoje só `f1-25`) |
| `carro` | sim | texto de 1 a 60 carateres: letras, números, espaço e `. ' ( ) -`; no F1 25 só `"f1"` (o F1 de 2026; os setups da F2 e das outras categorias ainda não se importam nem se exportam) |
| `pista` | sim | como nas sessões; no F1 25 é o id do jogo, `"pista:N"` (N de 0 a 999, sem zeros à esquerda) |
| `condicao` | sim | `"seco"`, `"chuva-fraca"` ou `"chuva-forte"` |
| `tipo` | não | `"qualificacao"`, `"corrida"` ou `null` (ao partilhar sem tipo, o piloto escolhe) |
| `temperatura_pista` | não | inteiro de -10 a 70 (°C) ou `null` |
| `valores` | sim | os valores do setup, **com as mesmas chaves de `lap_setups`** (as que a app lê do jogo; ver `rules/games/f1-25.yaml`): números ou sim/não, até 2 níveis; as pressões dos pneus em `pneus_psi: {fe, fd, te, td}` |

Não há tempos, autor, datas, ids nem nada da conta: um tempo escrito num ficheiro não se
pode verificar, por isso um setup partilhado a partir de um ficheiro fica **sem tempo** (sem
volta ligada).

## Como o servidor confere um ficheiro

Um ficheiro vem de fora. O site só faz a triagem (até **16 KB**, UTF-8, JSON) e a base de
dados confere tudo em `setup_ficheiro_ler` (migração `20261220041000_setup_ficheiro.sql`),
com falha fechada:

- `SF001` — não é um objeto, chave desconhecida ou em falta, formato/versão errados, texto ou
  número fora do que as tabelas aceitam, maior que 16 KB;
- `SF002` — jogo sem regras no LapsMate (iRacing e ACC, por agora);
- `SR001` — valores fora das regras do jogo (`setup_conferir`, de `rules/`): parâmetro que o
  jogo não tem, repetido, que não é número, absurdo ou fora dos limites medidos.

Importar exige sessão iniciada. **Partilhar** um ficheiro (`partilhar_setup_ficheiro`) volta
a conferir tudo e insere em `public_setups` com os direitos de quem chama, por isso passa
pelas mesmas regras de qualquer partilha: RLS (o autor é quem partilha), no máximo 10 setups
novos em 24 h (`SL001`), regras do jogo e temperatura marcada como "indicada pelo piloto".

## Versões

Uma mudança que um leitor da versão 1 não perceba (campo novo, outro significado) sobe a
`versao`. O servidor recusa versões que não conhece.

## Ainda não

- **`.sto` do iRacing (decidido, 21/12/2026: não se implementa):** a iRacing não publica o
  formato dos ficheiros `.sto` (é dela e não há documentação oficial; o SDK oficial documenta
  só a telemetria). Sem formato oficial não se lê o ficheiro nem se faz engenharia inversa dele.
  O site avisa que o iRacing partilha setups pelos próprios `.sto` (guardados na pasta do jogo,
  `Documents\iRacing\setups`) e que a biblioteca só guarda setups no `.json` do LapsMate (da
  telemetria oficial ou de ficheiros conferidos com as regras do jogo); um ficheiro `.sto` escolhido para importar é recusado pelo nome com uma mensagem
  própria (`sto`), antes de se lerem os bytes. Voltar a isto só se a iRacing publicar o formato.
- **ACC** (`.json` próprio do jogo): só depois de haver regras do ACC em `rules/`.
