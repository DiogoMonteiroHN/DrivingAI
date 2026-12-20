# Teaser "LapsMate 2027"

> 20/12/2026 · 18,5 s · PT-PT · 16:9 (YouTube, site) e 9:16 (Reels, Stories, TikTok).
> Objetivo: só criar suspense para o que vem em 2027. Não mostra a app nem promete funcionalidades.

## Ficheiros
- **Vídeos:** `montagem/lapsmate-teaser-2027-pt-PT-16x9.mp4` e `montagem/lapsmate-teaser-2027-pt-PT-9x16.mp4`
- **Fecho (imagem):** `montagem/fecho-16x9.png`, `montagem/fecho-9x16.png`
- **Plano de vídeo (MuAPI, Veo 3.1 Fast, 8 s, com som de motor):** `planos/p1-escuro.mp4` · prompt em `prompts/p1-escuro.json`
- **Falas (MuAPI, Gemini 3.1 Flash TTS):** `vozes/` · engenheiro = Charon, piloto = Fenrir (as mesmas do vídeo de lançamento) · gerador `ferramentas/vozes_teaser.py`
- **Montagem:** `ferramentas/montar.py` (ffmpeg + Pillow; sem custos). Chiado de rádio, estalidos e pancada final são sintetizados, sem gravações de terceiros.
- A chave do MuAPI vem só da variável `MUAPI_API_KEY`; cada geração fica em `custos.jsonl`.

## Guião
| Tempo | Imagem | Som |
|---|---|---|
| 0–2 s | Grafite, escuro | Chiado de rádio · Eng.: "Rádio. Ouves-me?" |
| 2–10 s | Garagem às escuras: uma luz âmbar revela partes do carro (carbono, faixa de corretor, roda). Câmara lenta (×1,6); acaba no clarão da chama do travão e corta para negro. O carro nunca se vê inteiro. | Motor a acordar · Piloto: "Alto e bom som." · Eng.: "Pneus a entrar na janela." · Piloto: "O carro está a pedir mais." · Eng.: "Calma. Trava na placa dos cem." · Piloto: "Entendido." |
| 10–12,8 s | Negro | Eng. (rádio, a perder-se): "Setor dois. Verde." · Eng. (perto, sem rádio): "Prepara-te." |
| 12,8–18,5 s | Pancada grave; logótipo LapsMate, linha vermelho corretor, **2027**, "O teu engenheiro de corrida. Por voz." | Eng.: "Dois mil e vinte e sete." |

Regras da marca respeitadas: sem azul, grafite quente, uma só faixa de corretor (no carro), sem marcas, carros, pistas ou jogos reais, sem números de desempenho.

## Custos
| Etapa | Modelo | Custo |
|---|---|---|
| Plano de 8 s, 16:9, 720p, com som | veo3.1-fast-text-to-video | 0,60 $ estimado (o saldo desceu 0,67 $) |
| 9 falas PT-PT | gemini-3-1-flash-tts | 0,006 $ |
| 2 falas refeitas (08 e 09 saíram em sussurro; antigas em `vozes/rejeitadas/`) | gemini-3-1-flash-tts | 0,001 $ |
| **Total** | | **≈ 0,61 $** |

⚠️ Durante a geração das vozes o saldo da conta **subiu** cerca de 19,7 $ (carregamento ou outra sessão? não verificado) e, na regeneração, desceu 0,09 $ para um orçamento de 0,001 $. Pode haver outra sessão a usar a mesma conta.

## Por confirmar
- ⚠️ **Não ouvi a mistura.** Confirmar o sotaque PT-PT das falas, o volume das vozes face ao motor e a pancada final.
- **Corrigido (20/12, indicação do Diogo):** a partir dos ≈ 5,0 s o plano do Veo tirava os raios da jante (ficava só o disco) e punha "letras" inventadas na pinça. Agora só se usam os primeiros 4,9 s, em câmara lenta (interpolação de movimento do ffmpeg); sem custo extra. Confirmar que a câmara lenta não tem artefactos visíveis.
- O 9:16 é um recorte ampliado do plano 720p: menos nítido do que o 16:9.
- Sem avisos legais no fecho porque o teaser não fala de nenhum jogo. Se o anúncio disser "F1® 25" no texto do post, pôr o aviso de não afiliação.
