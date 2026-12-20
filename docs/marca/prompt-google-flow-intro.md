# Prompt para o Google Flow — intro / mini trailer LapsMate

> 20/12/2026. Para gerar no Google Flow (modelo Veo). Baseado no brand book (`docs/marca/BRAND-BOOK.md`) e no diálogo PT-PT já aprovado do vídeo de lançamento.
> Os prompts estão em inglês porque o Veo segue melhor instruções em inglês; as falas ficam em português.

## Como usar
- O Flow gera planos de **8 s**. A intro tem **3 planos** (≈ 24 s; corta para ≈ 15–18 s na montagem). Gera cada plano à parte e junta-os no **Scenebuilder**.
- **Logótipo:** o Veo deforma logótipos e texto. Não peças o logótipo ao modelo: no plano 3 carrega `docs/marca/logo/lapsmate-logo-escuro.png` como **último fotograma** (Frames to Video) ou, melhor, põe o logótipo por cima na montagem.
- **Consistência:** gera primeiro uma imagem do carro com a decoração (prompt "Ingrediente" abaixo) e usa-a como **Ingredient** nos planos 2 e 3.
- **Vozes:** o Veo pode pôr sotaque do Brasil. Se acontecer, gera os planos **sem falas** (apaga as linhas `Dialogue`) e junta as vozes já feitas (Charon + Fenrir, `marketing/video/vozes/pt-PT/` no branch `marketing/video-lancamento`).
- ⚠️ Não testei estes prompts no Flow; ajustar depois da 1.ª geração.

## Estilo comum (colar no início de cada plano)
```
Cinematic, ultra-realistic, shot on ARRI Alexa, anamorphic lens, shallow depth of field, subtle film grain. Warm colour palette only: warm graphite #2A2724, warm paper white #F3EFE8, kerb red #CD1E26, amber and copper highlights. No blue light, no cold tones, no neon. Calm, confident, premium tone. Realistic car physics: rigid bodywork, wheels spinning correctly, no drifting, no morphing. No real brands, no sponsor logos, no team names, no readable text except the number "100" on the brake board.
```

## Ingrediente — o carro (imagem)
```
Studio product shot of a modern open-wheel single-seater race car with an original 2026-style design (not a real team car). Livery: matte warm graphite body, kerb-red and white diagonal stripes on the nose and rear wing endplates, small white "LapsMate" wordmark in bold italic on the sidepods. No other sponsors. Warm amber key light, graphite background, three-quarter front view.
```

## Plano 1 — "Rádio" (8 s)
```
[Estilo comum]
Night, a home sim racing setup in a dark room, warm amber practical lamp. Close-up of a driver's gloved hands gripping a sim racing wheel, then the camera slowly pushes in past the driver's shoulder towards the monitor, where a racing car sits on a grid at dusk. The driver adjusts a headset. A soft radio click.
Dialogue (European Portuguese, Lisbon accent, male driver, calm): "Rádio, ouves-me?"
Dialogue (European Portuguese, Lisbon accent, deep calm male race engineer, filtered like team radio): "Alto e bom som. Estou contigo."
Audio: idling race engine through speakers, room tone, radio click. No music.
```

## Plano 2 — "Placa dos 100" (8 s)
```
[Estilo comum]
Golden hour. Low tracking shot alongside the graphite LapsMate single-seater at full speed down a long straight lined with tall trees and old grandstands. A white trackside brake marker board with the number "100" stands on the grass verge, facing the driver. As the car passes the board, the brake discs glow orange, the car dips under braking and turns into a tight chicane, clipping a red and white kerb.
Dialogue (European Portuguese, Lisbon accent, race engineer on team radio, calm): "Curva um. Trava na placa dos cem."
Dialogue (driver, short): "Entendido."
Audio: high-revving hybrid engine, downshifts, tyre scrub, wind. No music.
```

## Plano 3 — "LapsMate" (8 s, fecho)
```
[Estilo comum]
Night. Extreme low-angle close-up of a red and white race-track kerb at the exit of a corner, lit by warm amber floodlights. The graphite LapsMate car flashes past through frame, motion blur, sparks. The camera stays on the kerb as the engine sound fades, then slowly tilts up into a clean, dark warm-graphite empty background with soft haze — leave the centre of the frame empty for a logo.
Dialogue (European Portuguese, Lisbon accent, race engineer, calm, warm): "LapsMate. O teu engenheiro de corrida, por voz."
Audio: Doppler pass, engine fading into silence, one deep low impact at the end. No music.
```
No fecho, por cima (na montagem, não no Veo): logótipo `lapsmate-logo-escuro.png`, "EM BREVE", faixa de corretor e os avisos aprovados: "Compatível com EA SPORTS F1® 25 · Não afiliado à Formula One Group, FIA ou EA."

## Versão curta — um só plano de 8 s (intro de vídeos / YouTube)
```
[Estilo comum]
Night. A graphite open-wheel race car with red and white kerb stripes blasts past a red and white kerb in extreme slow motion, sparks and heat haze, warm amber floodlights. Fast cut to black-graphite haze, camera pushes slowly into empty warm-graphite space for a logo reveal.
Dialogue (European Portuguese, Lisbon accent, calm race engineer over team radio): "Estou contigo."
Audio: engine pass, radio click, deep low impact. No music.
```
Frames to Video: último fotograma = `lapsmate-logo-escuro.png` sobre `#2A2724`.

## Regras da marca a respeitar (resumo)
- Nada de azul; fundos grafite quente ou papel, nunca preto puro nem branco puro.
- Sem carros, pistas, equipas, pilotos ou logótipos reais (nem "F1" no prompt — o Veo tende a pôr marcas reais).
- Uma só faixa de corretor por peça.
- Sem números inventados nem promessas no vídeo.
