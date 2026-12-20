# Vídeo de lançamento (anúncios Instagram/Facebook)

- **Guião e storyboard:** `GUIAO.md` (v3: sem texto, só som, PT-PT/ES-ES/EN) · `storyboard-v2/storyboard-v2-9x16.jpg` (atual) · `storyboard/` (v1, histórico)
- **Prompts usados:** `prompts/` (JSON exatamente como enviados ao MuAPI)
- **Imagens geradas:** `storyboard/` (aprovadas) e `storyboard/v1/` (rejeitadas, com o motivo no nome)
- **Cartões da marca:** `cartoes/` (gerados por `ferramentas/cartoes.py`; letras Barlow em `ferramentas/fontes/`, licença OFL)
- **Ecrãs da app:** `imagens-app/` (maquetes de `docs/artefactos/imagens/`, branch `docs/estado-e-artefactos`)
- **Amostras de voz:** `vozes/amostras-piloto/` (gerador: `ferramentas/amostras_piloto.py`, pede orçamento antes de gerar)
- **Planos de vídeo:** `planos/` (originais de 8 s; rejeitados em `planos/rejeitados/`) · prévia de 14 s com os cortes do guião, sem vozes: `previa-planos-sem-vozes.mp4`
- **Montagem v5 (atual):** `ferramentas/montar_v5.py` → `montagem/lapsmate-lancamento-{pt-PT,es-ES,en-GB}-9x16-v5.mp4` · planos novos em `planos-seedance26/`, imagens em `storyboard-v3/`
- **Montagem v3:** `ferramentas/montar_v3.py` → `montagem/` (vídeo final por língua + PNG do "Liga o som" e do fecho)
- **Cliente MuAPI:** `ferramentas/muapi.py` — a chave vem só da variável `MUAPI_API_KEY`; cada geração fica registada em `custos.jsonl`.

## Custos (orçamento máximo: 10 $)
| Etapa | Modelo | Quantidade | Custo |
|---|---|---|---|
| Storyboard v1 | bytedance-seedream-v4.5 (0,05 $/imagem) | 11 imagens (5 + 6 refeitas) | 0,55 $ |
| Storyboard v2 (decoração LapsMate, pistas, placas) | bytedance-seedream-v4.5 | 13 imagens (5 + 8 refeitas) | 0,65 $ |
| Amostras da voz do piloto (Fenrir, Enceladus, Puck) | gemini-3-1-flash-tts | 3 amostras (`vozes/amostras-piloto/`) | 0,0065 $ |
| Plano 2 refeito (carro fora da zebra) | bytedance-seedream-v4.5 | 2 imagens | 0,10 $ |
| 6 planos de vídeo, 8 s, 9:16, 720p, sem falas | veo3.1-fast-image-to-video (0,60 $) | 7 (6 + plano 5 refeito) | 4,20 $ |
| Teste Seedance: plano 2 (5 s) | seedance-2-image-to-video (1,25 $) | 1 | 1,25 $ |
| Seedance: outros 5 planos (5 s) | seedance-2-image-to-video (1,25 $) | 5 | 6,25 $ |
| Seedance: p4 e p5 refeitos | seedance-2-image-to-video (1,25 $) | 2 | 2,50 $ (o saldo desceu 2,75 $; diferença de 0,25 $ por explicar) |
| Falas PT-PT (7) | gemini-3-1-flash-tts | 7 | 0,007 $ (orçamento; o saldo desceu 0,37 $ — provavelmente outra sessão a gastar na mesma conta, não verificado) |
| Imagens dos 3 planos novos (cockpit, travão, rasante) | bytedance-seedream-v4.5 | 3 | 0,15 $ |
| 3 planos novos, 5 s, 720p | seedance-2.6-first-last-frame / image-to-video (1,71 $) | 3 | 5,13 $ (saldo 15,80 → 10,67 $) |
| Falas ES-ES e EN-GB (7 + 7) | gemini-3-1-flash-tts | 14 | 0,014 $ (orçamento; o saldo desceu 0,21 $ — provavelmente outra sessão a gastar na mesma conta, não verificado) |
| **Total até agora (pelos orçamentos)** | | | **≈ 20,81 $** |

### Estimativa do que falta (antes de gastar)
| Etapa | Modelo | Custo estimado |
|---|---|---|
| 6 planos de vídeo com som, 8 s, 9:16, 720p | veo3.1-fast-image-to-video (0,60 $) | 3,60 $ |
| 2 planos refeitos (reserva) | idem | até 1,20 $ |
| Efeitos sonoros que faltem | modelo de áudio do MuAPI | ≈ 0,30 $ |
| Vozes do engenheiro e do piloto, 3 línguas (v3) | gemini-3-1-flash-tts (Charon + voz do piloto) | por estimar antes de gerar |
| **Total previsto com o já gasto** | | **≈ 5,2–6,4 $** (dentro dos 10 $) |

Alternativa mais barata: veo3.1-lite (0,30 $ por plano) → ≈ 3,4 $ no total.
Os formatos 4:5 e 1:1 são recortados dos planos 9:16 (carros ao centro), sem custo extra.
