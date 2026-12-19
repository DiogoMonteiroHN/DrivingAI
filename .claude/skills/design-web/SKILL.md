---
name: design-web
description: Regras de design do site e do painel DrivingAI — estilo claro e simples para iniciantes, mapa da pista, tipografia, cores, gráficos de telemetria, animações e acessibilidade. Usar ao criar ou alterar qualquer página web, componente ou gráfico.
---

# Design web

## Stack
Next.js (App Router) + Tailwind + Framer Motion. Para regras gerais de UI usar também as skills `ui-ux-pro-max` e, para 3D/animação avançada, `web3d-designskills`.

## Identidade (v2 — limpa e direta, ver maquetes)
- Público: também quem NUNCA usou telemetria. Cada ecrã responde a "onde perco tempo e o que faço?" em linguagem simples, antes de qualquer gráfico.
- Fundo claro: página `#F4F6F8`, cartões `#FFFFFF`, linhas `#E1E5EA`, texto `#111418` / secundário `#3A424D` / `#5B6470`.
- Uma cor de ação: azul `#1F5EFF` (botões, "a tua melhor volta", ponto de travagem sugerido).
- Estado das curvas: verde `#1E8E5A` (bem), amarelo `#F0A500` (pode melhorar), vermelho `#C62828` (perdes mais tempo) — sempre com número/legenda, nunca só cor.
- Só Inter; números com `font-variant-numeric: tabular-nums`. Sem brilhos, gradientes nem visual "de IA".
- O mapa da pista é o centro do painel: curvas numeradas e coloridas, pontos de travagem (atual vs sugerido), zonas de limite de pista.
- Dados avançados (acelerador, travão, volante, mudanças, G, pneus…) ficam num separador próprio para quem quiser.
- A app do PC é mínima: estado, botão para falar, modo, última mensagem, link para a web.

## Regras
- Comparações sempre azul vs laranja (diferem em luminosidade, não só tom).
- Tempos em monoespaçada; deltas com sinal (+/−) e cor.
- Animações com propósito (desenhar traço de velocidade, entrar secções) e respeitar `prefers-reduced-motion`.
- Contraste ≥ 4.5:1; botões ≥ 44 px; funcionar em telemóvel.
- Prints reais do painel no site — nada de números inventados no marketing.
- Marcas: nunca usar "F1"/logos EA/FIA como marca nossa; só "compatível com …" e o aviso de não afiliação no rodapé.
