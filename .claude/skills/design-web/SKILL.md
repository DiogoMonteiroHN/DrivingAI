---
name: design-web
description: Regras de design do site e do painel LapsMate — estilo ecrã de cronometragem simples para iniciantes, mapa da pista, ecrã ao vivo, tipografia, cores, gráficos de telemetria, animações e acessibilidade. Usar ao criar ou alterar qualquer página web, componente ou gráfico.
---

# Design web

## Stack
Next.js (App Router) + Tailwind + Framer Motion. Para regras gerais de UI usar também as skills `ui-ux-pro-max` e, para 3D/animação avançada, `web3d-designskills`.

## Marca e cores
A fonte da verdade é `docs/marca/BRAND-BOOK.md` (logótipo, cores claro/escuro, tipografia, voz). Resumo:
- **Pouca luz azul é regra:** nenhum azul; fundo claro é papel `#F3EFE8` (nunca branco puro em áreas grandes); escuro é grafite quente `#2A2724`; **o modo claro/escuro é sempre escolhido pelo utilizador** (botão; guardado na conta), nunca automático nem pelo `prefers-color-scheme`; modo inicial escuro no ao vivo e na app do PC, claro no site e no painel; modo noite só se o piloto o ligar.
- **Modo claro:** fundo `#F3EFE8`, superfície `#FBF8F2`/`#ECE6DC`, linhas `#DDD5C8`/`#C9C0B2`, texto `#24231F`/`#3F3B35`/`#6B645A`; dados roxo `#7A3FC0`, verde `#1A7A43`, amarelo `#8A6300`, vermelho `#C23A22`, cobre `#9C5222`.
- **Botão principal:** vermelho corretor `#CD1E26` com texto branco (nos dois modos). O amarelo é só dado.
- Cabeçalhos: monograma LM (`docs/marca/logo/lapsmate-icone-claro|escuro.png`) + "LapsMate" em Barlow Semi Condensed 700 itálico.

## Identidade (v3.1 — "ecrã de cronometragem", grafite quente, ver maquetes)
- Público: também quem NUNCA usou telemetria. Cada ecrã responde primeiro a "onde perco tempo e o que faço?" numa frase simples; gráficos depois.
- Visual de muro das boxes, não de "app genérica": fundo grafite quente `#2A2724` (menos escuro, sem tons azuis — cansa menos a vista), superfícies `#322F2B`/`#3A3631`, linhas finas `#47423B` a separar zonas (sem cartões arredondados, sem sombras, sem gradientes), cantos retos.
- Texto `#F4EFE6`, secundário `#D9D1C4` / `#AFA698`; evitar azuis (DRS em cobre `#E0915A`); etiquetas em maiúsculas pequenas com espaçamento.
- Números e títulos em **Barlow Condensed** (tabular); texto corrido em **Inter**.
- Cores de tempos como no automobilismo: **roxo `#B77CF2` = melhor absoluto/volta ideal, verde `#5CC98B` = melhor pessoal/bem, amarelo `#F0C239` = mais lento/pode melhorar, vermelho `#EE6A52` = perdes muito**. Acelerador verde, travão vermelho (sempre em faixas/legendas separadas).
- O mapa da pista é o centro: curvas numeradas em quadrados coloridos, troços a cor, travagem atual vs sugerida, zonas de limite de pista. Contorno real do OpenStreetMap (atribuição visível) + trajetória da telemetria.
- Ecrã **Ao vivo**: Canvas 2D por software, 20–30 Hz, sem animações CSS/sombras/blur (não usar a GPU).
- A app do PC é mínima: estado, botão para falar, modo, rádio, links para Ao vivo e Análise.

## Línguas
- PT-PT (base), PT-BR, ES, EN desde o início. Nenhum texto no código: tudo em ficheiros i18n. Seletor de língua no topo; URLs `/pt`, `/br`, `/es`, `/en` com `hreflang`.

## Site de vendas
- Telemóvel primeiro (tráfego pago). Botão principal vermelho corretor `#CD1E26` (texto branco), um só por ecrã + botão fixo em baixo no telemóvel. No telemóvel: "Enviar link para o meu PC".
- Sem números ou testemunhos inventados — usar `[N]`/`[Testemunho real]` até haver dados.
- Banner de cookies antes de qualquer pixel.

## Regras
- Comparações: piloto na cor do texto vs referência em cobre (diferem em luminosidade e tom). Nunca azul.
- Tempos em monoespaçada; deltas com sinal (+/−) e cor.
- Animações com propósito (desenhar traço de velocidade, entrar secções) e respeitar `prefers-reduced-motion`.
- Contraste ≥ 4,5:1 (no fundo; ver BRAND-BOOK para as superfícies); botões ≥ 44 px; funcionar em telemóvel.
- Prints reais do painel no site — nada de números inventados no marketing.
- Marcas: nunca usar "F1"/logos EA/FIA como marca nossa; só "compatível com …" e o aviso de não afiliação no rodapé.
