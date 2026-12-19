---
name: design-web
description: Regras de design do site e do painel DrivingAI — tema escuro "pit wall", tipografia, cores, gráficos de telemetria, animações e acessibilidade. Usar ao criar ou alterar qualquer página web, componente ou gráfico.
---

# Design web

## Stack
Next.js (App Router) + Tailwind + Framer Motion. Para regras gerais de UI usar também as skills `ui-ux-pro-max` e, para 3D/animação avançada, `web3d-designskills`.

## Identidade (provisória — ver maquetes)
- Fundo `#06080B`, superfícies `#0D1117`/`#111821`, linhas `#1B222C`.
- Acento laranja `#FF8A3D` (ação, "a tua volta"); azul `#5AA9FF` (referência); roxo `#B69CFF` (melhor volta); verde `#3DDC97` (ligado/ok).
- Títulos Space Grotesk, texto Inter, números JetBrains Mono.

## Regras
- Comparações sempre azul vs laranja (diferem em luminosidade, não só tom).
- Tempos em monoespaçada; deltas com sinal (+/−) e cor.
- Animações com propósito (desenhar traço de velocidade, entrar secções) e respeitar `prefers-reduced-motion`.
- Contraste ≥ 4.5:1; botões ≥ 44 px; funcionar em telemóvel.
- Prints reais do painel no site — nada de números inventados no marketing.
- Marcas: nunca usar "F1"/logos EA/FIA como marca nossa; só "compatível com …" e o aviso de não afiliação no rodapé.
