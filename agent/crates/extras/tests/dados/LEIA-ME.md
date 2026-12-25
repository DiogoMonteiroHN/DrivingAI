# Exemplos sintéticos dos extras da volta

**Dados a fingir.** Saem de um simulador (`agent/crates/pipeline/examples/corrida_24/simulador.rs`):
nada disto veio de um jogo nem de uma pessoa, e os números não servem para dizer como se comporta
um carro. Servem para testar quem lê os extras (o site) contra quem os escreve (a app).

| Ficheiro | O que é |
|---|---|
| `extras-sintetico.zst` | um ficheiro `LMEXT` como a app o envia: pista de 1000 m, volta 3 |
| `extras-sintetico.json` | o que lá está, nas unidades do contrato, com `null` onde não se sabe |
| `carro-sintetico.json` | a linha do carro dessa volta (`lap_extras.carro`) |
| `concorrentes-sintetico.json` | o quadro dos concorrentes da mesma corrida (`sessao_concorrentes.dados`) |

O formato está em `docs/formatos/EXTRAS-DA-VOLTA.md`. Para os gerar outra vez, em `agent/`:

```sh
cargo test -p drivingai-extras --test exemplo -- --ignored
```
