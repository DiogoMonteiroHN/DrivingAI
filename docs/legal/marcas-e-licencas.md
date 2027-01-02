# Marcas, logótipos e licenças — para tratar mais tarde

> Dezembro de 2026. Tratado internamente (sem intermediários externos).

## Regra para agora
- **Só texto descritivo:** "compatível com EA SPORTS F1® 25, iRacing e Assetto Corsa Competizione".
- **Não usar** logótipos, capas dos jogos, imagens oficiais, nomes de equipas/pilotos, nem "F1"/"Formula 1"/"FIA" como parte da nossa marca, domínio ou anúncios de forma que pareça oficial.
- **Usar** vídeos e capturas nossos (a nossa app a funcionar) e o aviso de não afiliação no rodapé.
- As capas dos jogos também têm direitos de autor e marca — não usar sem autorização.

## Quem é dono de quê e como pedir autorização (mais tarde)

### Fórmula 1 (marca "F1", "Formula 1", logótipos)
- Titular das marcas: **Formula One Licensing BV** (Formula One Group / Liberty Media).
- Página oficial de diretrizes de marca: https://www.formula1.com/en/toolbar/guidelines.html — pedidos de licença comercial devem incluir uma **proposta completa com termos financeiros**; a equipa de licenciamento só responde se tiver interesse.
- Contactos gerais: https://www.formula1.com/en/toolbar/contacts.html
- [NÃO CONFIRMADO] endereço de email direto de licenciamento — confirmar na página de diretrizes.

### EA SPORTS F1® (jogo — EA / Codemasters)
- Política de conteúdos da EA: https://help.ea.com/en/help/faq/how-to-request-permission-for-ea-games-content/ — a EA não autoriza uso de conteúdo de terceiros incluído nos jogos (ex.: marcas F1); proíbe uso do seu IP fora da política.
- Regras de torneios: pode-se dizer que algo corre num jogo, mas não usar artwork, logótipos ou marcas da EA para promover: https://ea.com/compete/guidelines
- Para outros jogos a EA tem endereços próprios de pedido de licença (ex.: EA SPORTS FC). [NÃO CONFIRMADO] contacto equivalente para o F1 — perguntar à EA (Espanha trata da Península Ibérica, a confirmar).
- Para logótipos do jogo F1 são precisas **duas autorizações**: EA (jogo) e Formula One Group (marca F1).

### iRacing
- Logótipos do iRacing: https://support.iracing.com/support/solutions/articles/31000176114-can-i-use-iracing-logos-or-the-logos-of-iracing-licensed-partners — os logótipos dos **parceiros licenciados** (marcas de carros, pistas, séries) **nunca** podem ser usados.
- Diretrizes para sites/ferramentas não oficiais: https://ir-core-sites.iracing.com/members/pdfs/iRacing_Guidelines_for_Unofficial_Websites.pdf — aviso de atribuição onde houver marca iRacing; não sugerir endosso; não usar "iRacing" num domínio sem autorização escrita.
- **Termos comerciais (6 nov 2025) — ler antes de vender:** https://ir-core-sites.iracing.com/members/pdfs/20251106_iRacing_Commercial_Terms_dated_Nov_06_2025.pdf
- Condições do site: https://ir-core-sites.iracing.com/members/pdfs/20250702-iRacing_Website_Conditions_of_use_dated_July_02_2025.pdf
- Contacto: contact@iracing.com (pedido de autorização por escrito). Página de parceiros: https://www.iracing.com/partners/

### Assetto Corsa / Assetto Corsa Competizione / EVO
- Titular: **KUNOS Simulazioni Srl** (Itália; grupo Digital Bros); editora **505 Games**.
- Contacto de imprensa (não de licenças): Renaissance PR — 505games@renaissancepr.biz.
- [NÃO CONFIRMADO] contacto de licenciamento de marca — pedir via 505 Games / Digital Bros ou KUNOS.

### Outros
- FIA (logótipos, nome em marketing): não usar. Documentos da FIA: só factos resumidos + link (ver `docs/pesquisa/documentos-fia-por-gp.md`).
- Marcas de carros, pilotos, equipas, Pirelli: não usar sem licença própria.

### Dados do OpenStreetMap (mapa real das pistas, passo 5.4)
- **Fonte e licença:** traçados das pistas tirados do OpenStreetMap, © contribuidores do OpenStreetMap, sob a **Open Database License (ODbL) 1.0** — https://www.openstreetmap.org/copyright e https://opendatacommons.org/licenses/odbl/1-0/.
- **O que fazemos por causa da licença** (resumo nosso, sem citar secções: o texto da licença não foi lido nesta sessão, porque a rede do ambiente não chega a esse site; o que vale é o texto em https://opendatacommons.org/licenses/odbl/1-0/ e as regras de atribuição em https://www.openstreetmap.org/copyright — confirmar antes de vender):
  - **Atribuição visível:** sempre que o traçado real aparece no site (mapa da sessão e mapa do Duelo), o cartão mostra "© contribuidores do OpenStreetMap" com ligação para openstreetmap.org/copyright. No ecrã ao vivo da app aparece "© contribuidores do OpenStreetMap · dados do traçado (ODbL)" (traduzido) por baixo do mapa, sem ligação (o ecrã funciona sem rede). O cartão "Sobre" da janela da app diz a atribuição, a licença (ODbL 1.0, com o endereço openstreetmap.org/copyright) e onde obter a base derivada (`<site>/dados/pistas-osm.json`), nas 4 línguas.
  - **Cópia dentro da app:** a app leva uma cópia igual do ficheiro (`agent/crates/live/assets/pistas-osm.json`, gravada pelo mesmo script; um teste do agente confirma que é igual) para o ecrã ao vivo funcionar sem rede. Fica sob a ODbL 1.0, como o original, e a base derivada continua pública no site (ver abaixo).
  - **Base de dados derivada sob a mesma licença:** o ficheiro `web/public/dados/pistas-osm.json` (traçados simplificados pelo `scripts/pistas_osm.py`) fica sob a ODbL 1.0, não sob a FSL do resto do repositório. O ficheiro diz isso no campo `licenca`, e o README também.
  - **Acesso à base derivada:** o mesmo ficheiro é público em `/dados/pistas-osm.json` e o mapa tem uma ligação para ele ("dados do traçado (ODbL)").
  - **Curvas com a numeração oficial (F1 25, 24/12/2026):** `scripts/curvas_oficiais.py` calcula onde fica cada curva nestes traçados. O resultado também é base derivada, sob a ODbL 1.0: `web/public/dados/curvas-oficiais.json` (público em `/dados/curvas-oficiais.json`, com ligação por baixo do mapa: "posições das curvas (ODbL)") e a mesma tabela dentro da app (`agent/crates/engineer/src/official/table.rs`). O mapa com estes números mostra sempre a atribuição, mesmo quando o traçado real não encaixa.
    - **De onde vêm os números:** o número, a ordem, o lado e a contagem de cada curva leram-se dos mapas públicos de formula1.com (um endereço por pista no ficheiro). São factos; os desenhos não se copiam nem se guardam.
    - **A linha de meta** (±25 m) estimou-se com os marcadores da MultiViewer alinhados ao nosso traçado e, em 16 pistas, também com a base de circuitos da TUM (LGPL-3.0). A MultiViewer não publica licença e o `robots.txt` pede para não recolher automaticamente: serviu uma vez, para esta conferência; os dados não estão no repositório. **A rever pelo jurista antes de vender**; a alternativa é medir a meta com uma volta real em cada pista.
    - Sem tabela: Madrid e as três pistas invertidas (numeração ou meta por confirmar). Aí a app conta as travagens por ordem, como dantes.
  - Nos Termos (§10, nas 4 línguas) há um parágrafo a dizer isto. Não se mudou a versão dos textos legais (`VERSAO_LEGAL`): é informação sobre dados de terceiros, não muda direitos nem obrigações de quem usa o LapsMate, por isso não obriga a aceitar de novo. Decisão tomada pelo Claude (20/12), a rever pelo jurista.
- **O que não fazemos:** nunca pedimos dados ao OpenStreetMap/Overpass a cada visita do site (o script corre à mão); nunca juntamos ao traçado desenhos oficiais da F1/FIA ou dos jogos.

## Em Portugal
- **Registar a nossa marca** (quando tivermos nome final):
  - Nacional: INPI — https://www.gov.pt/guias/pedido-de-registo-de-marca-em-portugal (online é 50% mais barato; tabela de taxas no portal da Justiça: https://justica.gov.pt/en-gb/Registos/Industrial-Property/Trademark/How-much-does-it-cost-to-submit-a-trademark-or-other-signs-application). Existe também "Marca na Hora": https://www.gov.pt/servicos/registar-marca-na-hora-
  - União Europeia (cobre PT, ES e restante UE): EUIPO — confirmar taxas no site oficial.
  - Brasil (mercado PT-BR): INPI Brasil — tabela de taxas: https://www.gov.br/inpi/pt-br/servicos/custos-e-pagamento/NovaTabeladeRetribuiesINPI_MARCAS_Final_20_dez_25.pdf
  - Verificar antes se o nome está livre (pesquisa de anterioridade) nos três registos.
- **Pedidos de licença às marcas:** feitos diretamente por nós (email/formulário de cada empresa), com proposta escrita por nós.

## Próximos passos (quando o produto crescer)
1. Nome escolhido: **LapsMate**. [A FAZER] pesquisa de anterioridade (INPI PT, EUIPO, INPI BR) e registo da marca (PT/UE, depois BR).
2. Ler os termos comerciais do iRacing e as políticas da EA e adaptar o produto (feito por nós).
3. Preparar uma proposta (com números de utilizadores e plano comercial) para os pedidos de parceria: iRacing → EA/Codemasters → 505/KUNOS → Formula One Licensing.
