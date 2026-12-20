# Trailer LapsMate, 15 s (Instagram Reels/Stories, 1080x1920)

    ./gerar.sh clips/f1-25.mp4 [musica.mp3]      # INICIO=12 ./gerar.sh ... para começar no segundo 12

- **Marca:** segue `docs/marca/BRAND-BOOK.md` (branch `passo/marca-lapsmate`): grafite `#2A2724`, texto `#F4EFE6`, vermelho corretor `#CD1E26` só na barra dos avisos e na faixa de corretor (uma por peça), Barlow Semi Condensed 700 itálico nos títulos, Inter nas etiquetas, sem azul, cantos retos.
- `marca/lapsmate-logo-escuro.png` é uma cópia do brand book (PNG 403 px, ampliado para 640 px; trocar pelo vetor quando o designer o fizer).
- `fontes/`: Barlow (licença OFL, ver `OFL.txt`).
- **Imagens:** só gravações nossas do F1 25 (com o 2026 Season Pack). Nada de vídeos do YouTube, trailers ou imagens oficiais da EA/F1 (ver `docs/legal/marcas-e-licencas.md`).
- **Ao gravar:** câmara de cockpit ou T‑cam, HUD do jogo desligado se possível, evitar planos onde logótipos F1/FIA, nomes de pilotos ou patrocinadores dominem o ecrã.
- **Música:** só livre de direitos (ou a biblioteca do Instagram, adicionada na app).
- Tudo por voz (rádio piloto ↔ engenheiro + fecho). Vozes genéricas geradas com o muapi (Gemini 2.5 Pro TTS, vozes Charon e Fenrir), por `vozes/gerar-vozes.py` (precisa de `MUAPI_API_KEY`). As falas são ilustrativas, sem números de telemetria reais. Sotaque PT-PT por confirmar a ouvir.
- Saída em `out/` (não vai para o git).
- **Plano exterior (4,4–9 s):** gerado por IA no muapi (Seedance 2.6 video edit) a partir de 5 s da nossa gravação, em `clips/drone-ia.mp4` (fora do git). A IA pôs "HAAS" na asa traseira: foi tapado com uma faixa escura em todo o plano, e o corte 9:16 tira os painéis de publicidade. O aviso do fecho diz que o plano foi gerado por IA. Atenção: o brand book pede só imagens reais. Este plano é uma exceção aprovada para este trailer.
