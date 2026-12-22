# Regras (passo 3.1; PLANO §5)

As regras vivem aqui como **dados**, nunca no código. Vale sempre a mais restritiva entre o
**regulamento real** da categoria e as **regras do jogo** (skill `regulamentos-e-parc-ferme`).

```
rules/
  <categoria>/<ano>.yaml          regulamento real (ex.: f1/2026.yaml — parc fermé, boxes;
                                  wec/2026.yaml — parc fermé, pneus por classe, pressão/camber)
  <categoria>/<ano>/<pista>.yaml  cada fim de semana (limites de pista por curva, boxes…)
  games/<jogo>.yaml               o jogo (parâmetros do setup, o que deixa mudar em parc fermé)
```

## Como mudar uma regra
1. Editar o YAML (só factos resumidos por nós + link para a fonte oficial; nunca copiar PDFs
   nem mapas da FIA).
2. `python3 scripts/regras.py` — valida tudo e gera `supabase/functions/_shared/regras_dados.ts`
   (o que as funções do servidor usam). `--verificar` falha se o gerado estiver desatualizado
   (corre no `scripts/test-supabase.sh`).
3. Testes: `node --experimental-strip-types --test supabase/functions/_shared/regras.test.ts`.

## Regras dos dados
- Cada regra tem `confirmado`. **Sem fonte oficial confirmada → `confirmado: false`**: o servidor
  usa-a, mas o aviso chega ao piloto ("por confirmar"). Uma exceção por confirmar nunca abre
  parâmetros.
- Parâmetros do setup: ids em `games/<jogo>.yaml` (`asa_frente`, `pressao_pneu_frente_esq`…), cada
  um com um `grupo` (`pressao_pneus`, `diferencial`, `geometria`…). Nas listas das categorias pode
  usar-se um id ou um grupo.
- Limites do jogo (`min`, `max`, `passo`): só depois de medidos no jogo. Sem eles, o servidor
  rejeita a alteração (`sem_limites`, falha fechada): nunca se sugere um valor que pode não existir.
- Pistas: ligadas ao jogo pelo id oficial (`jogos.f1-25.track_id` = `m_trackId` da EA). Os
  nomes seguem a tabela oficial (PLANO §4.36).

## WEC 2026 e Le Mans Ultimate (passo 5.3)
- `wec/2026.yaml`: parc fermé do Art. 10.2.3 (só na qualificação/Hyperpole, até o Race Control o
  levantar; nenhum parâmetro de setup aberto; `temporario: true` → aviso `parc_ferme_temporario`), `pneus` (Art. 6.5.4 com a tabela do D10, por
  classe: `hypercar`, `lmgt3`; o `lmp2` não está no regulamento do campeonato → `por_confirmar`)
  e `pressao_camber` (Art. 6.5.7 e uma entrada por prova e classe; só Le Mans Hypercar tem
  números — LMGT3/LMP2 estão numa imagem do D15). Uma entrada por confirmar nunca leva números.
- O mínimo de pressão slick é a quente (estabilizada): não valida o setup a frio. Os dados de
  pneus servem os avisos/IA (`pneusDaClasse`), não o `validarAlteracoes`.
- `games/lmu.yaml`: sem parâmetros (o `LMU_Data` não publica o setup) e `diferencas` (o que o
  jogo faz diferente, com fonte quando confirmado). O servidor do engenheiro liga `lmu → wec`:
  dá as regras do momento sem chamar a IA. Noutro ano sem `wec/<ano>.yaml`: falha fechada.
- A sessão não diz a classe do carro: `pneusDaClasse` ainda não tem quem a chame. Uma classe fora
  do regulamento (LMP2) não recebe as regras gerais de pneus como se fossem dela.
- Guarda (teste): enquanto os mínimos de pressão/camber não entram em `validarAlteracoes`, o LMU
  não pode ter parâmetros de pressão nem de geometria.

## Pistas (F1 2026)
- Um ficheiro por GP de 2026 que exista no F1 25 (22), com a fonte: as **Race Director's
  Competition Notes** da FIA desse GP (a última versão). Só o que é próprio do evento; o que é
  igual para todos fica em `f1/2026.yaml` (parc fermé, 80 km/h nas boxes, B1.8.6).
- `fim_de_semana: {formato: sprint}` nos fins de semana Sprint (China, Miami, Canadá,
  Grã-Bretanha, Países Baixos, Singapura). Sem ele: fim de semana normal.
- `limites_pista[].onde: []` — a nota não diz se é na entrada, no ápice ou na saída (vale a
  curva toda). `sessoes` — só nesses tipos de sessão; "During any LTCS" (Lap Time Classified
  Sessions, Secção B, Apêndice B1) = `[treino, qualificacao_sprint, qualificacao]`. Sem `sessoes`:
  vale em todas. "May be invalidated" fica dito no texto ("pode apagar").
- Só regras gerais (sem ficheiro de pista, porque não houve GP lá em 2026): **Sakhir** (o GP do
  Barém de 2026 foi na Malásia, que não está no jogo), **Jeddah**, **Imola** e os traçados
  invertidos (Silverstone, Áustria, Zandvoort). Sem regra de limites por curva nas notas (só as
  regras gerais de limites): Austrália, China, Países Baixos, Mónaco, Azerbaijão e São Paulo.
- Números das curvas: os da FIA. A distância de cada curva no jogo (`game_mapping`) ainda está
  por medir.
- Não modelado (o formato só tem regras por curva): a linha branca na saída das boxes como
  limite da pista (várias pistas) e, na Austrália, "cada volta fora dos limites é apagada" na
  qualificação e na corrida. Lista e fontes: `docs/pesquisa/documentos-fia-por-gp.md` §7.

## Tipos de sessão
`treino`, `qualificacao_sprint` (Sprint Qualifying), `sprint`, `qualificacao`, `corrida`,
`contra_relogio`. A base de dados guarda `qualificacao` para as duas qualificações: quem chama o
servidor diz se é a da Sprint (pelo tipo de sessão do jogo).

## O que o servidor faz com isto (`supabase/functions/_shared/regras.ts`)
- `momento(contexto)` → em parc fermé ou não, parâmetros livres e fechados agora, avisos e fontes.
  Falha fechada: sem regras para a categoria, o ano ou o jogo, não se sugere nada.
- `validarAlteracoes(propostas, momento, jogo, atual)` → aceites e rejeitadas (fechado,
  desconhecido, fora dos limites, `de` diferente do setup atual…). A IA de setup (3.2) passa
  sempre por aqui antes de mostrar alguma coisa ao piloto.
- `regrasDaPista(categoria, ano, jogo, trackId)` → limites de pista, boxes, regresso à pista.

## Por confirmar (ver `docs/pesquisa/regulamentos.md`)
- O que o F1 25 deixa mudar em parc fermé (hoje: a junção do que a comunidade diz, intersetada
  com o regulamento) — testar no jogo.
- Os limites de cada parâmetro no F1 25 e os nomes dos campos do pacote Car Setups no documento
  oficial da EA.
- O conteúdo do FIA-F1-DOC-080 (Rain Hazard).
- `game_mapping` (distância na volta de cada curva) — medir com sessões gravadas.
