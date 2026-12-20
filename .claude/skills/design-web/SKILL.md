---
name: design-web
description: Regras de design do site e do painel DrivingAI — estilo ecrã de cronometragem simples para iniciantes, mapa da pista, ecrã ao vivo, tipografia, cores, gráficos de telemetria, animações e acessibilidade. Usar ao criar ou alterar qualquer página web, componente ou gráfico.
---

# Design web

## Stack
Next.js (App Router) + Tailwind + Framer Motion. Para regras gerais de UI usar também as skills `ui-ux-pro-max` e, para 3D/animação avançada, `web3d-designskills`.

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
- PT-PT (base), PT-BR, ES, EN desde o início. Nenhum texto no código: tudo em ficheiros i18n. Seletor de língua no topo (leva à mesma página no outro domínio). **Um domínio por língua:** lapsmate.pt (PT-PT), lapsmate.com.br (PT-BR), lapsmate.es (ES), lapsmate.com (EN); lapsmate.eu → 301 para lapsmate.com. Língua escolhida pelo domínio, nunca por IP; `hreflang` (pt-PT, pt-BR, es, en, x-default=.com) e `canonical` em todas as páginas. Ver `docs/PLANO.md` §7A.

## Site de vendas
- Telemóvel primeiro (tráfego pago). Botão principal amarelo `#F0C239`, um só por ecrã + botão fixo em baixo no telemóvel. No telemóvel: "Enviar link para o meu PC".
- Sem números ou testemunhos inventados — usar `[N]`/`[Testemunho real]` até haver dados.
- Banner de cookies antes de qualquer pixel.

## Regras
- Comparações sempre azul vs laranja (diferem em luminosidade, não só tom).
- Tempos em monoespaçada; deltas com sinal (+/−) e cor.
- Animações com propósito (desenhar traço de velocidade, entrar secções) e respeitar `prefers-reduced-motion`.
- Contraste ≥ 4.5:1; botões ≥ 44 px; funcionar em telemóvel.
- Prints reais do painel no site — nada de números inventados no marketing.
- Marcas: nunca usar "F1"/logos EA/FIA como marca nossa; só "compatível com …" e o aviso de não afiliação no rodapé.
