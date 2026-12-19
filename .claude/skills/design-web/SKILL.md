---
name: design-web
description: Regras de design do site e do painel DrivingAI — estilo ecrã de cronometragem simples para iniciantes, mapa da pista, ecrã ao vivo, tipografia, cores, gráficos de telemetria, animações e acessibilidade. Usar ao criar ou alterar qualquer página web, componente ou gráfico.
---

# Design web

## Stack
Next.js (App Router) + Tailwind + Framer Motion. Para regras gerais de UI usar também as skills `ui-ux-pro-max` e, para 3D/animação avançada, `web3d-designskills`.

## Identidade (v3 — "ecrã de cronometragem", ver maquetes)
- Público: também quem NUNCA usou telemetria. Cada ecrã responde primeiro a "onde perco tempo e o que faço?" numa frase simples; gráficos depois.
- Visual de muro das boxes, não de "app genérica": fundo `#0B0C0E` plano, linhas finas `#23262B` a separar zonas (sem cartões arredondados, sem sombras, sem gradientes), cantos retos.
- Texto `#F2F3F5`, secundário `#C5C9CF` / `#8A9099`; etiquetas em maiúsculas pequenas com espaçamento.
- Números e títulos em **Barlow Condensed** (tabular); texto corrido em **Inter**.
- Cores de tempos como no automobilismo: **roxo `#B266FF` = melhor absoluto/volta ideal, verde `#2FD27A` = melhor pessoal/bem, amarelo `#FFD21F` = mais lento/pode melhorar, vermelho `#FF5A5A` = perdes muito**. Acelerador verde, travão vermelho (sempre em faixas/legendas separadas).
- O mapa da pista é o centro: curvas numeradas em quadrados coloridos, troços a cor, travagem atual vs sugerida, zonas de limite de pista. Contorno real do OpenStreetMap (atribuição visível) + trajetória da telemetria.
- Ecrã **Ao vivo**: Canvas 2D por software, 20–30 Hz, sem animações CSS/sombras/blur (não usar a GPU).
- A app do PC é mínima: estado, botão para falar, modo, rádio, links para Ao vivo e Análise.

## Regras
- Comparações sempre azul vs laranja (diferem em luminosidade, não só tom).
- Tempos em monoespaçada; deltas com sinal (+/−) e cor.
- Animações com propósito (desenhar traço de velocidade, entrar secções) e respeitar `prefers-reduced-motion`.
- Contraste ≥ 4.5:1; botões ≥ 44 px; funcionar em telemóvel.
- Prints reais do painel no site — nada de números inventados no marketing.
- Marcas: nunca usar "F1"/logos EA/FIA como marca nossa; só "compatível com …" e o aviso de não afiliação no rodapé.
