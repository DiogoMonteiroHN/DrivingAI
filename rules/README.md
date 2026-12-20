# Regras (passo 3.1; PLANO §5)

As regras vivem aqui como **dados**, nunca no código. Vale sempre a mais restritiva entre o
**regulamento real** da categoria e as **regras do jogo** (skill `regulamentos-e-parc-ferme`).

```
rules/
  <categoria>/<ano>.yaml          regulamento real (ex.: f1/2026.yaml — parc fermé, boxes)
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
