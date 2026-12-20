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
- **Modo claro:** fundo `#F3EFE8`, superfície `#FBF8F2`/`#ECE6DC`, linhas `#DDD5C8`/`#857D71` (linha forte: 3,5:1 no papel, como no CSS), texto `#24231F`/`#3F3B35`/`#6B645A`; dados roxo `#7A3FC0`, verde `#1A7A43`, amarelo `#8A6300`, vermelho `#C23A22`, cobre `#9C5222`.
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

## Painel com conta: Hub e módulos (decisão do Diogo, 20/12/2026)
- **Hub** (`/<língua>/conta`, a primeira página depois de entrar): barra de cima (logótipo à esquerda; sino de avisos e perfil "Olá, <nome>!" à direita), título curto, pesquisa larga ao centro (tecla `/`) e uma grelha de **módulos**: um quadrado por módulo, ícone de linha num quadrado de cor suave, nome por baixo, contador vermelho (`#CD1E26`, texto branco) quando há novidades. 2 colunas no telemóvel, 3 no tablet, 5 no ecrã largo.
- **Módulo**: barra lateral com o monograma, o nome e o ícone do módulo, "Voltar ao Hub" e **só as páginas desse módulo** (ícone + texto; a atual com fundo vermelho corretor e texto branco, `aria-current="page"`). Barra de cima com o botão para esconder a lateral (lembrado no browser), avisos e perfil. No telemóvel a lateral abre por cima do conteúdo e fecha com Escape, com um clique fora ou ao mudar de página.
- A lista de módulos e páginas está num sítio só: `web/src/lib/modulos.ts` (com testes). Página nova = juntá-la lá e pôr os textos em `painel.paginas` nos 4 dicionários. Página que ainda não existe: `caminho: null` (aparece "em breve", sem link). O módulo Super Admin só aparece a quem é Super Admin com 2FA (`eSuperAdmin`); as páginas verificam-no outra vez.
- Cores dos módulos = cores da marca (cobre, roxo, vermelho de dados, verde, grafite). Nunca azul.
- **Exceção ao "cantos retos, sem sombras" do BRAND-BOOK, só no Hub e nos módulos**: cartões com cantos de 12 px (`rounded-cartao`) e sombra quase invisível no claro (`shadow-cartao`; no escuro não há sombra, a borda é que separa). O ecrã ao vivo, os gráficos e as tabelas de tempos continuam com cantos retos.

## Não parecer "feito por IA"
- Nada do molde genérico: etiqueta pequena em maiúsculas + título enorme + 3 cartões iguais; gradientes; cartões com barra de cor à esquerda; emojis ou caracteres (☾ ★ ✓) como ícones; frases vagas ("potencia a tua performance").
- Ícones: **só lucide** (`lucide-react`, servido pelo site, sem CDN), traço 1,75, tamanhos 16/18/20/26. Ícone sozinho = `aria-label` no botão.
- Um botão principal por ecrã. O que não faz nada não pode parecer botão (ex.: "Em breve" é texto ou etiqueta, não botão vermelho).
- Espaços em múltiplos de 4/8 px; escala de letra fixa (12, 14, 16, 18, 20, 24, 30, 36/40); texto corrido ≥ 16 px; largura de leitura ≤ ~70 caracteres.
- Hierarquia por tamanho, peso e espaço, não por cor. Cores de dados só para dados.
- Estados sempre desenhados: vazio (o que fazer a seguir), a carregar, erro (com saída), hover, foco (`:focus-visible` em `globals.css`, contorno na cor do texto) e desativado.
- Textos concretos, curtos, em "tu"; números reais ou nada.
- Verificar sempre com o Playwright: pt e en, claro e escuro, 390 px e 1280 px, navegação só com teclado.

## Línguas
- PT-PT (base), PT-BR, ES, EN desde o início. Nenhum texto no código: tudo em ficheiros i18n. Seletor de língua no topo; URLs `/pt`, `/br`, `/es`, `/en` com `hreflang`.

## Site de vendas
- Telemóvel primeiro (tráfego pago). Botão principal vermelho corretor `#CD1E26` (texto branco), um só por ecrã + botão fixo em baixo no telemóvel. No telemóvel: "Enviar link para o meu PC".
- Sem números ou testemunhos inventados — usar `[N]`/`[Testemunho real]` até haver dados.
- Banner de cookies antes de qualquer pixel.

## Regras
- Comparações: piloto na cor do texto vs referência em cobre (diferem em luminosidade e tom). Nunca azul.
- Tempos em Barlow Condensed com algarismos tabulares (`tabular-nums`); deltas com sinal (+/−) e cor.
- Animações com propósito (desenhar traço de velocidade, entrar secções) e respeitar `prefers-reduced-motion`.
- Contraste ≥ 4,5:1 (no fundo; ver BRAND-BOOK para as superfícies); botões ≥ 44 px; funcionar em telemóvel.
- Prints reais do painel no site — nada de números inventados no marketing.
- Marcas: nunca usar "F1"/logos EA/FIA como marca nossa; só "compatível com …" e o aviso de não afiliação no rodapé.
