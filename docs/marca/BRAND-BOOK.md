# LapsMate — Brand book

> Versão 1.1 · 20/12/2026 (1.0 a 19/12). Junta a marca (logótipo e cores), a app no PC, o ecrã ao vivo, o painel web e o site.
> Versão visual: quadro "Marca" no canvas de maquetes. Ficheiros do logótipo: `docs/marca/logo/`.

## 1. A marca numa frase
**LapsMate é o colega de equipa que te fala ao ouvido enquanto corres:** um engenheiro de corrida por voz para sim racing, que te diz onde perdes tempo e o que fazer, em metros e em frases curtas.

- **Nome:** LapsMate. Escreve-se sempre assim (L e M maiúsculos, junto). Nunca "Laps Mate", "LAPSMATE" em texto corrido, ou "Lapsmate".
- **Assinatura:** "O teu engenheiro de corrida. Por voz." (EN: "Your race engineer. By voice." · ES: "Tu ingeniero de carrera. Por voz." · PT-BR: "Seu engenheiro de corrida. Por voz.")
- **Personalidade:** calma, direta, técnica sem jargão, do lado do piloto. Como um bom engenheiro de rádio: poucas palavras, números certos, nunca grita.

## 2. Princípio: pouca luz azul
O LapsMate usa-se durante horas, muitas vezes à noite, ao lado do jogo. **Cansar pouco a vista é uma regra de marca, não um detalhe.**
- **Nenhum azul** na marca, na app, no site ou nos gráficos. Onde outros usam azul (DRS, comparações, links) usamos cobre, grafite ou roxo.
- **Nunca branco puro como fundo grande.** O fundo claro é "papel" quente `#F3EFE8`; o branco puro `#FFFFFF` fica só para o corretor do logótipo e para o texto dos botões vermelhos.
- **Escuros quentes, não pretos azulados:** o modo escuro usa grafite quente `#2A2724`, não `#000` nem cinzentos frios.
- **O utilizador escolhe o modo (claro ou escuro), sempre.** Nunca muda sozinho nem segue o modo do computador. A escolha fica guardada na conta (e no browser antes do login) e vale no site, no painel, no ecrã ao vivo e na app do PC. *Hoje: cookie no site e no painel; o ecrã ao vivo guarda a sua no browser; a app do PC só tem o modo escuro. Por fazer: guardar na conta e valer em todos.*
- **Modo inicial, até o utilizador escolher:** escuro no ecrã ao vivo e na app do PC; claro (papel) no site e no painel.
- **Modo noite** (*por fazer*; opção que o piloto liga e desliga; nunca automática): baixa o brilho do texto (`#E8DFD0`) e usa dados menos saturados: roxo `#A88AD6`, verde `#6FB88E`, amarelo `#D9B451`, vermelho `#DC7A63` (todos ≥ 4,5:1 em `#2A2724`; valores a confirmar com o designer).
- Sem animações a piscar nem fundos animados; no ecrã ao vivo só se mexe o que é dado.

## 3. Logótipo
O monograma **LM** desenha as duas letras como o traçado de uma pista visto de cima, com um pequeno **corretor vermelho e branco** na última curva. Por baixo, a palavra **LapsMate** em itálico (velocidade).

| Ficheiro | Quando usar |
|---|---|
| `lapsmate-logo-claro.png` | Logótipo completo em fundos claros (papel; branco só em materiais impressos) |
| `lapsmate-logo-escuro.png` | Logótipo completo em fundos escuros (grafite) |
| `lapsmate-icone-claro.png` / `lapsmate-icone-escuro.png` | Só o monograma: cabeçalhos da app e do site, ícone da app |
| `lapsmate-avatar.png` | Avatar redondo das redes sociais |
| `lapsmate-logo-original.png` | Original gerado (não usar diretamente) |
| `lapsmate-logo-transparente.png`, `lapsmate-logo-fundo-escuro.png`, `lapsmate-icone-transparente.png`, `lapsmate-icone-fundo-escuro.png` | **Antigos, não usar:** o branco do corretor fica transparente. Substituídos pelas versões `-claro`/`-escuro`. |

As versões `-claro`/`-escuro` têm o corretor com o branco opaco (corrige o problema das versões transparentes antigas). São geradas por `gerar-versoes.py`.

**Composição horizontal (cabeçalhos):** monograma + "LapsMate" escrito em Barlow Semi Condensed 700 itálico, na cor do texto. Altura do monograma = 1,4 × altura das maiúsculas do texto; espaço entre eles = largura do traço do "L" × 3.

**Regras**
- **Área livre** à volta: pelo menos a altura do "L" do monograma, em todos os lados.
- **Tamanho mínimo:** logótipo completo 96 px de largura; monograma 32 px. Abaixo disso (favicon 16–24 px) usar a versão de favicon com traço grosso — **por fazer** pelo designer.
- **Não fazer:** mudar as cores, esticar, rodar, pôr sombra ou contorno, pôr sobre fotos com muito detalhe, pôr o corretor noutra cor, usar o monograma sem o corretor, juntar logótipos de jogos ou da F1.
- **Por fazer (designer):** redesenho em vetor (SVG), versão de favicon, ícone da app em vetor (já existe um `agent/app/icons/icon.ico` de 16–256 px, tirado do monograma), confirmar termos de uso da imagem gerada com IA (ver `docs/nome/proposta-de-nomes.md`).

## 4. Cores

### 4.1 Cores da marca
| Nome | Hex | Uso |
|---|---|---|
| Grafite | `#24231F` | Logótipo, texto em fundo claro |
| Vermelho corretor | `#CD1E26` | Corretor do logótipo, **botão principal** (com texto branco, contraste 5,5:1), faixa de corretor nos anúncios |
| Branco corretor | `#FFFFFF` | Só no corretor e no texto dos botões vermelhos |
| Papel | `#F3EFE8` | Fundo claro da marca, do site e do PDF |

### 4.2 Interface — modo escuro (app, ao vivo, painel)
| Função | Hex | Contraste no fundo |
|---|---|---|
| Fundo | `#2A2724` | — |
| Superfície | `#322F2B` | — |
| Superfície 2 | `#3A3631` | — |
| Linha | `#47423B` | — |
| Linha forte (bordas de controlos) | `#8F877B` | 4,2:1 |
| Texto | `#F4EFE6` | 13,0:1 |
| Texto 2 | `#D9D1C4` | 9,8:1 |
| Texto 3 (etiquetas) | `#AFA698` | 6,2:1 |
| Apagado (só decorativo) | `#7D766B` | 3,3:1 |

### 4.3 Interface — modo claro (site, painel)
| Função | Hex | Contraste no fundo |
|---|---|---|
| Fundo (papel) | `#F3EFE8` | — |
| Superfície | `#FBF8F2` | — |
| Superfície 2 | `#ECE6DC` | — |
| Linha | `#DDD5C8` | — |
| Linha forte (bordas de controlos) | `#857D71` | 3,5:1 |
| Texto | `#24231F` | 13,7:1 |
| Texto 2 | `#3F3B35` | 9,7:1 |
| Texto 3 (etiquetas) | `#6B645A` | 5,1:1 |
| Apagado (só decorativo) | `#8F877B` | 3,1:1 |

### 4.4 Cores de dados (como na cronometragem)
| Significado | Escuro | Claro |
|---|---|---|
| Roxo — melhor absoluto / volta ideal | `#B77CF2` | `#7A3FC0` |
| Verde — melhor pessoal / bem / acelerador | `#5CC98B` | `#1A7A43` |
| Amarelo — mais lento / pode melhorar | `#F0C239` | `#8A6300` |
| Vermelho — perdes muito / travão | `#EE6A52` | `#C23A22` |
| Cobre — DRS, Overtake, referência nas comparações | `#E0915A` | `#9C5222` |

- Contraste ≥ 4,5:1 no **fundo** de cada modo (exceto "apagado", só decorativo). Nas **superfícies** alguns tons ficam abaixo (escuro: vermelho 4,3:1 na superfície e 3,9:1 na superfície 2; roxo 4,1:1 na superfície 2; claro: verde, amarelo e vermelho ≈ 4,3:1 na superfície 2): aí usar as cores de dados só em elementos grandes (números ≥ 24 px, barras, quadrados do mapa), nunca em texto pequeno.
- O botão vermelho no fundo escuro tem 2,7:1 com o fundo: o texto branco (5,5:1) é que identifica o botão; nos ecrãs escuros o botão leva um contorno de 1 px `#EE6A52` para chegar a 3:1.
- **Vermelho corretor ≠ vermelho de dados.** O `#CD1E26` é marca e ação (botões); o `#EE6A52`/`#C23A22` é "perdes tempo". Nunca usar o vermelho corretor em gráficos.
- **Comparações:** o piloto na cor do texto, a referência em cobre (diferem em luminosidade e tom; funciona para daltónicos).
- O amarelo deixa de ser cor de botão: passa a ser só dado.

## 5. Tipografia
| Uso | Letra | Notas |
|---|---|---|
| Números, tempos, títulos de ecrã | **Barlow Condensed** 500–700 | Algarismos tabulares; títulos em maiúsculas |
| Títulos de marketing | **Barlow Semi Condensed** 700 itálico | Lembra o itálico do logótipo |
| Texto corrido, botões, formulários | **Inter** 400–600 | 16 px mínimo no site |
| Etiquetas | Inter 600, 11–12 px, maiúsculas, espaçamento 0,12 em | |

Todas são gratuitas (Google Fonts, licença OFL) e ficam alojadas no nosso servidor (sem pedir ao Google em cada visita — privacidade). *Hoje só o site as aloja; a app do PC e o ecrã ao vivo ainda usam as letras do sistema (por fazer: incluí-las na app).*

## 6. Elementos gráficos
- **Faixa de corretor** vermelha e branca (diagonal): elemento de marca para anúncios, capas, cartaz e separadores do site. No máximo uma por peça.
- **Ecrã de cronometragem:** cantos retos, linhas finas a separar zonas, sem cartões arredondados, sem sombras, sem gradientes. **Exceção (decisão do Diogo, 20/12):** no Hub e nos módulos do painel, os cartões têm cantos de 12 px e uma sombra quase invisível (só no tema claro). O resto mantém cantos retos e sem sombras.
- **Mapa da pista** desenhado a partir da telemetria, com as curvas numeradas em quadrados de cor.
- **Imagens:** prints reais da app e da telemetria (no site e no painel); em **vídeo e anúncios**, também cenas geradas com **carros inventados** com a decoração LapsMate (grafite, vermelho corretor e branco), como no vídeo de lançamento (decisão do Diogo, 19/12). Nunca carros, pilotos, equipas, circuitos com nome ou logótipos reais.

## 7. Aplicação por produto
| Produto | Modo | Notas |
|---|---|---|
| **App no PC (Windows)** | Escuro (escolha do tema: por fazer) | Mínima: monograma + estado do jogo e rádio, modo de condução, voz, botão do volante (segurar = o engenheiro cala-se; falar com ele por voz em preparação), verificação do PC, ecrã ao vivo. Ícone: `agent/app/icons/icon.ico` — **por fazer:** versão em vetor pelo designer. |
| **Ecrã ao vivo** (2.º ecrã, tablet, telemóvel) | Escuro de início; o utilizador escolhe | Canvas 2D por software, 20–30 Hz. Cores de dados de 4.4. |
| **Painel web** (análise, setup, debrief, licença…) | Claro de início; o utilizador escolhe (botão claro/escuro) | Cabeçalho com a composição horizontal do logótipo. |
| **Site de vendas** | Claro de início (papel); o utilizador escolhe | Botão principal vermelho corretor, um por ecrã; no telemóvel botão fixo em baixo. Tabela "a concorrência vs LapsMate" com ícones (sim/não) com texto para leitores de ecrã, sem nomear concorrentes. |
| **Redes e anúncios** | Papel ou grafite | Logótipo, frase curta, faixa de corretor, botão vermelho. Ver `docs/marca/maquetes/`. |
| **E-mails** | Papel | Monograma no topo, texto em Inter, botão vermelho. |

## 8. Voz e tom
- **Português de Portugal** como base; PT-BR, ES e EN com o mesmo tom (não traduzir à letra).
- Frases curtas. Números concretos. Travagens em **metros, face à melhor volta do piloto** ("trava 20 metros mais cedo"). Placas ("trava na placa dos 100") só quando a pista tiver as posições delas confirmadas; hoje nenhuma tem.
- Tratar o piloto por "tu" (PT-PT); "você" (PT-BR), "tú" (ES-ES) e "you" (EN-GB), como no [glossário](../localizacao/glossario-corrida.md), que também fixa os termos do produto em cada língua. Sem palavrões, sem gritos, sem pontos de exclamação seguidos.
- Marketing sem números inventados nem testemunhos falsos: `[N]` e `[Testemunho real]` até haver dados.
- Marcas de terceiros só como texto e só para o que já funciona: hoje "Compatível com o EA SPORTS F1® 25 (2026 Season Pack). Mais jogos em breve." (como no rodapé do site). Nas frases de compatibilidade e nos anúncios, outros jogos só se nomeiam quando estiverem prontos; a página de progresso pode dizer o que vem "a seguir" (PLANO §4.33). Aviso de não afiliação no rodapé.
- Nunca prometer o que o produto ainda não faz. **"Em breve"** para o lançamento e os jogos (site e anúncios); **"em preparação"** para funções a meio (novidades e painel).

## 9. Domínios
Consultado a **19/12/2026** nos serviços RDAP oficiais dos registos. "Sem registo" quer dizer que o RDAP não devolveu nenhum registo — **não prova que se possa comprar** (pode estar reservado, ser premium ou o RDAP estar incompleto). **Confirmar no registador no momento da compra.** Ainda não registámos nada.

| Domínio | RDAP a 19/12 | Recomendação (se o registador confirmar) | Para quê |
|---|---|---|---|
| **lapsmate.com** | sem registo | **Registar já** | Site principal (global) |
| **lapsmate.app** | sem registo | **Registar já** | App e links curtos: `lapsmate.app/r/CÓDIGO` (convites), redireciona para o .com |
| **lapsmate.pt** | por confirmar (sem RDAP público) | Registar | Portugal; redireciona para `/pt` |
| **lapsmate.com.br** | sem registo | Registar | Brasil; redireciona para `/br` (o registro.br pede CPF/CNPJ — confirmar) |
| **lapsmate.es** | por confirmar | Registar | Espanha; redireciona para `/es` |
| **lapsmate.eu** | por confirmar | Opcional | Proteção na UE |
| lapsmate.net | sem registo | Opcional | Proteção |
| lapsmate.io | sem registo | Opcional | Proteção / documentação técnica |
| lapsmate.gg | por confirmar | Opcional | Comunidade de jogos |
| lapsmate.racing | sem registo | Opcional | Campanhas |
| lapsmate.co | sem registo | Não | Confunde-se com .com |
| lapmate.com / lapmate.app (sem "s") | **registados por terceiros** | — | Risco de confusão; ver nota de marcas |

**Mínimo para começar:** lapsmate.com + lapsmate.app + lapsmate.pt + lapsmate.com.br. O resto é proteção, a decidir com o orçamento.

**Preços:** dependem do registador e mudam; confirmar no momento da compra (por isso não pomos valores aqui).

**Onde registar:** um registador que aceite todas as extensões e tenha DNS bom e barato (ex.: Cloudflare Registrar, a preço de custo para .com/.net/.app — confirmar; .pt num registador acreditado pelo DNS.PT; .com.br no registro.br). DNS a apontar para a Vercel (site) e e-mails com SPF, DKIM e DMARC desde o primeiro dia.

**E-mails:** `ola@lapsmate.com` (geral), `suporte@`, `faturacao@`, `privacidade@` (pedido nos textos legais), `seguranca@` (a pôr no `SECURITY.md` quando houver domínio; hoje tem um marcador).

**Redes sociais:** reservar `@lapsmate` no Instagram, TikTok, YouTube, X, Discord e Facebook — **disponibilidade por confirmar**.

## 10. Registo da marca (resumo)
Detalhe em `docs/nome/proposta-de-nomes.md` e `docs/legal/marcas-e-licencas.md`.
1. Pesquisa de anterioridade no INPI (PT), EUIPO (UE) e INPI Brasil, classes 9, 41 e 42.
2. Registar primeiro a **marca nominativa "LapsMate"** (só a palavra) na UE (EUIPO) — cobre Portugal e Espanha; depois Brasil.
3. Marca figurativa (logótipo) só depois do redesenho em vetor feito por uma pessoa.
