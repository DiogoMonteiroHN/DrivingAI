---
name: regulamentos-e-parc-ferme
description: Modelar as regras reais de cada categoria (F1, WEC, GT3) e as regras de cada jogo — parc fermé, o que se pode mudar entre qualificação e corrida, pressões mínimas, pneus. Usar sempre que o engenheiro sugerir mudanças de setup ou ao adicionar uma categoria/jogo.
---

# Regulamentos e parc fermé

## Princípio
O engenheiro NUNCA sugere uma mudança que um engenheiro real não pudesse fazer naquele momento. Há duas camadas e vale a mais restritiva:
1. **Regulamento real** da categoria (FIA F1, FIA WEC, SRO GT World Challenge…).
2. **Regras do jogo/servidor/liga** (ex.: opção de parc fermé no F1 da EA, setups fixos no iRacing, regras da liga).

## Onde ficam as regras
- Ficheiros de dados em `rules/<categoria>/<ano>.yaml` e `rules/games/<jogo>.yaml`, nunca no código.
- Cada regra tem `fonte` (URL do documento oficial), `artigo` (se existir) e `versao`/data. Sem fonte oficial confirmada → `confirmado: false`, e a UI mostra o aviso.

## Esquema (exemplo)
```yaml
categoria: f1
ano: 2026
parc_ferme:
  inicio: saida_das_boxes_q1
  fim: inicio_da_corrida
  permitido: [asa_frente_angulo, pressao_pneus]
  ajustavel_pelo_piloto: [reparticao_travagem, diferencial]
  excecoes:
    - chuva: "ver regra de chuva 2026 (confirmar no regulamento)"
fonte: https://www.fia.com/...
confirmado: false
```

## Estado da pesquisa
- Ver `docs/pesquisa/regulamentos.md` para o resumo com fontes. Atualizar esse ficheiro e os YAML juntos.
- Regras mudam todos os anos: cada ficheiro é por ano; a app escolhe pelo ano do jogo/série.

## Regras de cada fim de semana (por pista)
- Fonte: documentos da FIA de cada GP — "Race Director's Competition Notes" (nome desde 2026), mapa do circuito, Pirelli Preview, "Deleted Lap Times". Resumo e links: `docs/pesquisa/documentos-fia-por-gp.md`.
- Um YAML por pista e época: `rules/f1/<ano>/<pista>.yaml` com `source_docs`, `pit_lane_speed_kmh`, `track_limits` (`turn`, `where`, `consequence`), `rejoin_rules`, `aero_zones`, `overtake`, `safety_car_lines`, `circuit_changes`, `tyres`, e `game_mapping` (distância na volta de cada curva/zona por jogo).
- Regra geral (B1.8.6): linhas brancas fazem parte da pista, zebras não.
- Direitos de autor: nunca copiar PDFs nem mapas da FIA para o repositório — só factos resumidos por nós + link. Traçados de pista desenhados por nós.
- Atualizar com um job que deteta PDFs novos e abre PR para revisão humana.
