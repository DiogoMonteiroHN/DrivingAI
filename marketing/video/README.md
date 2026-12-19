# Vídeo de lançamento (anúncios Instagram/Facebook)

- **Guião e storyboard:** `GUIAO.md` · `storyboard/storyboard-9x16.jpg`
- **Prompts usados:** `prompts/` (JSON exatamente como enviados ao MuAPI)
- **Imagens geradas:** `storyboard/` (aprovadas) e `storyboard/v1/` (rejeitadas, com o motivo no nome)
- **Cartões da marca:** `cartoes/` (gerados por `ferramentas/cartoes.py`; letras Barlow em `ferramentas/fontes/`, licença OFL)
- **Ecrãs da app:** `imagens-app/` (maquetes de `docs/artefactos/imagens/`, branch `docs/estado-e-artefactos`)
- **Cliente MuAPI:** `ferramentas/muapi.py` — a chave vem só da variável `MUAPI_API_KEY`; cada geração fica registada em `custos.jsonl`.

## Custos (orçamento máximo: 10 $)
| Etapa | Modelo | Quantidade | Custo |
|---|---|---|---|
| Storyboard | bytedance-seedream-v4.5 (0,05 $/imagem) | 11 imagens (5 + 6 refeitas) | 0,55 $ |
| **Total até agora** | | | **0,55 $** |

### Estimativa do que falta (antes de gastar)
| Etapa | Modelo | Custo estimado |
|---|---|---|
| 5 planos de vídeo, 8 s, 9:16, 720p | veo3.1-fast-image-to-video (0,60 $) | 3,00 $ |
| 1–2 planos refeitos (reserva) | idem | até 1,20 $ |
| Voz do engenheiro (3 frases) | gemini-3-1-flash-tts (Charon) | < 0,05 $ |
| **Total previsto** | | **≈ 3,6–4,8 $** (dentro dos 10 $) |

Alternativa mais barata: veo3.1-lite (0,30 $ por plano) → ≈ 2,1 $ no total.
Os formatos 4:5 e 1:1 são recortados dos planos 9:16 (carros ao centro), sem custo extra.
