# Progresso do DrivingAI / LapsMate

> Página gerada por `scripts/progresso.py` a partir de [`docs/artefactos/progresso/progresso.csv`](artefactos/progresso/progresso.csv) e dos PRs juntados ao `main`. Não editar à mão: mudar o CSV e correr o script. As percentagens de cada passo são estimativas de quem o fez.

**19 de 63 passos feitos** · 42 em curso · 2 por fazer · progresso médio **83%** (média simples: todos os passos pesam o mesmo).

`█████████████████░░░` 83%

**A seguir na fase 1:** passo 7 — Voz masculina PT-PT (velocidade e volume).

Estado detalhado e como continuar: [`ESTADO.md`](ESTADO.md) · forma de trabalhar: [`COMO-TRABALHAMOS.md`](COMO-TRABALHAMOS.md) · alterações por parte do produto: [`CHANGELOG.md`](../CHANGELOG.md).

## Por fase

| Fase | Feitos | Progresso |
|---|---|---|
| 0 · Planeamento | 6/6 | `██████████` 100% |
| 1 · Agente F1 25 (Windows) | 8/14 | `████████░░` 83% |
| 2 · Cloud e painel | 4/8 | `█████████░` 94% |
| 3 · Engenheiro com IA | 0/14 | `████████░░` 81% |
| 4 · Venda | 0/10 | `███████░░░` 74% |
| 5 · Mais jogos | 0/4 | `█████░░░░░` 52% |
| 6 · Línguas e vozes | 1/7 | `█████████░` 88% |

## Em curso

- 🔄 **Voz masculina PT-PT (velocidade e volume)** (85%) — Frases do engenheiro → pedaços gravados; junta com pausas; velocidade 0,8–1,5× e volume; toca o som na app; lê Ogg/Opus. Biblioteca PT-PT completa e ativa no main (670/670, #32). PT-BR, ES-ES e EN-GB também completas (670/670 cada, passos 6.3–6.5). As 4 bibliotecas vão no instalador (#276; o CI falha se faltar uma: 1231 frases por língua, instalador de 31 MB). Falta: testar no teu PC (voz ES-ES e EN-GB em pista só com frases gravadas, #206).
- 🔄 **Botão do volante para falar** (60%) — Botão lido (UDP Action); engenheiro cala-se e repete (testado com sessões simuladas); falta gravar a pergunta no microfone e responder (com o passo 7) e testar no teu PC
- 🔄 **App Tauri mínima** (80%) — Janela (estado; modo de condução automático pela sessão ou à escolha; voz; botão; verificação; ecrã ao vivo; Reportar problema; CPU/RAM do LapsMate, média de 5 min) + bandeja; fechar esconde; uma só cópia aberta; conta LapsMate (ligar com um código); instalador NSIS no GitHub Actions já ligado à cloud de produção (#109). Falta: atualizações a sério (servidor e chave de assinatura); instalar e testar no teu PC
- 🔄 **Medição de CPU; GPU e FPS** (50%) — Orçamento no CI do Windows: sessão simulada pelo agente inteiro ≈ 0,07 % de CPU a 600 pacotes/s (orçamento 1 %), custo do ecrã ao vivo não cresce com as voltas; medidor do próprio processo (CPU e RAM; orçamento 100 MB). a app mostra "LapsMate agora: CPU · MB" e avisa se passar do orçamento. Falta: medir FPS e placa gráfica com o jogo no teu PC
- 🔄 **Verificação do sistema antes de jogar (gráfica; áudio; volante; telemetria)** (90%) — Feito: Windows 11; processador; memória; disco; porta UDP; formato 2026 do jogo; ecrã ao vivo; voz; placa gráfica e codificador (#21); WebView2 (#46); saída de som, microfone, volantes que o Windows conhece e firewall (#65). Falta: testar no teu PC
- 🔄 **Supabase: contas; tabelas; RLS** (95%) — Contas, tabelas e RLS em produção (Supabase, testes locais de RLS); idade mínima de 16 anos no registo, na função e na base de dados (#159). Falta: setups da comunidade
- 🔄 **Medir custos por utilizador** (70%) — Super Admin → Custos (#157): por piloto, sessões, voltas, espaço no armazenamento e caracteres de voz ElevenLabs por dia; custo estimado com os preços que o Super Admin escreve (sem preços inventados). Falta: preencher os preços reais e medir no beta
- 🔄 **Dados no registo: morada validada sem custos (Photon; ViaCEP no Brasil)** (99%) — Registo no site nas 4 línguas (#100), morada validada pelo servidor, número e região opcionais (#117, #123); CAPTCHA (Turnstile) e limites por IP e por e-mail no envio do link (#138); idade mínima de 16 anos (#159). Falta: SPF/DKIM do domínio (quando houver domínio)
- 🔄 **Biblioteca da comunidade: setups e voltas por carro; pista; chuva; temperatura** (90%) — Tabelas da biblioteca (setups, avaliações 1–5 privadas com média pública, cópias contadas uma vez, voltas abertas para estudar); a app lê o setup do jogo e envia-o com cada volta, privado (#168); biblioteca no site com filtros (#169); partilhar o setup de uma volta na página da sessão, copiar, avaliar e retirar (#178). Setups públicos sem o id da conta nem o da volta (#200). Setups novos conferidos pelas regras do jogo (#273), os antigos ficam "por verificar". Falta: ficheiros .sto/.json; limites medidos no jogo
- 🔄 **Regras por categoria e pista (F1 2026)** (70%) — Regras F1 2026 (parc fermé B3.5 e Apêndice B2, exceções, boxes, limites de pista) e do F1 25 em rules/, com o que está por confirmar marcado; 3 pistas (Abu Dhabi, Áustria, Mónaco); validação no servidor por onde a IA de setup tem de passar (#210). Falta: limites dos parâmetros medidos no jogo; mais pistas; confirmar no jogo o que o F1 25 deixa mudar em parc fermé
- 🔄 **Engenheiro de setup** (85%) — Função setup-engenheiro (#226) e ecrã na página da sessão (#230): a IA só sugere parâmetros livres (parc fermé pelo destino do setup) com valores que pelo menos 5 contas usaram; tudo passa por validarAlteracoes. Falta: aplicar a migração 7600 e publicar a função; testar com a IA real e no F1 25; medir os limites do jogo (hoje nenhum)
- 🔄 **Debrief por voz e texto** (85%) — Debrief com o engenheiro na página de cada sessão, por texto (#176) e por voz (#181): ouvir as respostas na voz da ElevenLabs e falar pelo microfone do browser. Chave e modelo da IA no Super Admin (#182). Falta: o Diogo configurar a chave da Anthropic e o código do servidor na Vercel; testar com uma conta real
- 🔄 **Programas de treinos livres** (75%) — Página Treino com 5 programas medidos nas voltas e o próximo sugerido; o engenheiro do debrief sugere-os (#179). Briefing do programa do dia em pista, parado nas boxes (#286). Falta: travagem, pneus, setup A/B e chuva (dados que a app ainda não envia); pontos e licença.
- 🔄 **Equipa virtual completa e spotter** (75%) — Painel "Ver equipa" no ecrã ao vivo, spotter (carros ao lado, parado/lento, bandeiras) e diretor desportivo (limites de pista, penalizações), só com frases gravadas (#254, #266, #268). Falta: pneus, dano e energia (ler os pacotes de estado do carro e de danos); "A tua equipa" no site; testar no PC com o F1 25
- 🔄 **Perfil de estilo e volta-alvo adaptável** (70%) — No site (#240). Falta: pneus (a app não envia), comparação com pilotos parecidos (anónima, mín. 20), uso no engenheiro em pista; limites a afinar com voltas reais
- 🔄 **Preferências do piloto com memória (quando falar; detalhe; temas; voz)** (85%) — Base no agente; preferências guardadas no PC (#70) e na conta, de PC para PC (#76); as respostas aos pedidos por voz usam as gravações nas 4 línguas (#105). Falta: aprender com o uso
- 🔄 **Desafios: pistas e curvas com mais margem para melhorar** (95%) — Página "Desafios" (#85) e briefing por voz na garagem ou parado nas boxes com o desafio da pista (#134). Programas de treino na página Treino (#179)
- 🔄 **Condições: chuva forte/fraca; pista a secar; calor; frio** (75%) — Avisos de chuva, Safety Car e bandeiras (#115); conselhos com chuva (#131); calor e frio da pista no plano de corrida (#151). Por confirmar no PC: a contagem dos minutos da previsão
- 🔄 **Resumo por voz no fim da sessão** (95%) — Resumo por voz no fim da sessão (#71, #77) dito com a ElevenLabs nos planos pagos (#88; voz do Windows no grátis ou sem rede). Falta: o Diogo escolher as vozes da ElevenLabs e configurar a chave no servidor
- 🔄 **Cansaço e concentração** (92%) — Sugestão de pausa (#82); variação dita entre 0,3 e 3,0 s (#102), com as gravações nas 4 línguas (#103). "Em ritmo": não interrompe com conselhos pequenos (#163). Microsetores e pontos de travagem mais irregulares, com a frase gravada sem número (#185). Falta: saídas de pista; afinar os limites com sessões reais
- 🔄 **Duelo com colega curva a curva** (90%) — Site (#232) e em pista (#265, #284: 'Curva N: o teu colega ganha-te D,d segundos', só voz gravada). Falta: testar com voltas reais e o jogo no PC
- 🔄 **Plano de corrida antes de começar** (80%) — Plano de corrida antes da partida (#151): voltas, janela de paragem do jogo, previsão de chuva com plano B e temperatura da pista; dito parado na grelha, cortado se a partida começar. Em pista (#189): janela aberta, última volta da janela, Safety Car e chuva (intermédios), com as frases gravadas nas 4 línguas (#183). Falta: desgaste dos treinos, combustível; confirmar no jogo a janela depois de uma paragem
- 🔄 **Pedais e volante (todas as marcas)** (60%) — Análise pela telemetria no site (#239). Falta: calibração por marca (valores a recolher e confirmar), limites a afinar com voltas reais
- 🔄 **Stripe; faturação; Super Admin** (40%) — Super Admin criado (#96). Pagamentos com o Stripe em modo de teste: página O meu plano, Checkout e portal, webhook assinado e idempotente como única fonte do plano (4.1). Falta: o Diogo configurar o Stripe; preços; faturação certificada; validação fiscal; página das anomalias no Super Admin
- 🔄 **Site de vendas (4 línguas; claro/escuro; cookies; pixels)** (70%) — Publicado na Vercel ligado ao Supabase; entrar, 2FA, registo, ligar o PC; design novo em todas as páginas da conta e do Super Admin pela sessão de design: Hub, Sessões, Progresso, Equipa, Licença, Desafios, PCs, Voz, Relatórios e detalhe da sessão (#113, #116, #137, #141–#144); sino e novidades; cartão público da licença (#158); biblioteca de setups com partilhar, copiar e avaliar (#169, #178). Falta: domínio; preços; páginas legais; cookies e pixels
- 🔄 **Convites e cartões para partilhar** (75%) — Link de convite por piloto, registo de quem convidou (só a contagem é visível), cartão da licença em 4:5 e 9:16 com o link e o QR (gerado no servidor) e cartões de feitos do próprio (nível da licença, programa de treino completo, 1.º lugar numa ronda), só quando ele os pede (#301). Falta: recompensas (com os pagamentos)
- 🔄 **Plano Equipa** (80%) — Criar a equipa (3 lugares), convidar com links de uso único, entrar, sair, remover e apagar; comprar o Equipa no Stripe (modo de teste); só os lugares pagos têm as funções pagas. Falta: lugares extra; o Diogo configurar os preços do Equipa no Stripe
- 🔄 **Página pública: classificações e setups** (75%) — Página do piloto com o que ele escolhe (melhor/última volta, datas, licença, país, pistas), classificações por jogo, pista, condição e nível (só quem mostra a licença) e evolução do mês na página do piloto (só com datas visíveis) (#291); biblioteca de setups já existia (#169, #178). O filtro por carro fica de fora: nas classificações públicas só há o F1 25, com o carro sempre igual. Falta: verificar os tempos
- 🔄 **Páginas legais automáticas** (80%) — Termos, Privacidade e Cookies nas 4 línguas, escritos a partir do que o produto faz hoje, com aceitação no registo (#193); dados da empresa no Super Admin preenchem as páginas (#195). Falta: o Diogo preencher os dados da empresa; revisão por um jurista; contratos com os prestadores
- 🔄 **Beta fechada com pilotos** (60%) — Inscrição em O meu plano e página pública /beta (sem números), decisão e acesso até uma data pelo Super Admin (2FA) com aviso no sino, funções do Pro sem pagar durante a beta, feedback dos pilotos (#264, #287; migrações 16100 e 18000 aplicadas). Falta: escolher os pilotos e abrir a beta; convites a quem não se inscreveu; ver as páginas no browser com contas reais
- 🔄 **Campeonatos por país e entre países** (85%) — No main (#235) e migração 20261220009100 aplicada e conferida (pg_cron das rondas agendado): campeonatos por país e entre países no painel, seleções, rondas que fecham, Super Admin. Falta: campeonatos por região; prémios (com 4.1); ver no browser com dados
- 🔄 **Desafio semanal da comunidade** (85%) — No main (#221) e migração 20261220009000 aplicada e conferida: desafio da semana no painel, classificação por país e licença (só quem entra), resumo e cartão da semana passada, Super Admin. Falta: briefing por voz do engenheiro; prémios (com 4.1); ver no browser com dados
- 🔄 **Avaliação após 30 dias (testemunhos verdadeiros)** (85%) — No main (#236) e migração 20261220009200 aplicada e conferida (md5 das funções, RLS, grants): pedido a todos aos 30 dias no painel, negativas contam, números calculados pela base de dados, consentimento à parte, Super Admin. Falta: ecrã na app do Windows; publicar no site (com a política de privacidade); ver no browser com dados
- 🔄 **Glossário de corrida por país (PT-PT; PT-BR; ES-ES; EN-GB)** (80%) — Glossário de corrida e rádio para PT-PT, PT-BR, ES-ES e EN-GB, e termos do produto (site e app) com regras de escrita (docs/localizacao/glossario-corrida.md). Falta: revisão por um nativo de cada país
- 🔄 **Vozes PT-BR (engenheiro brasileiro)** (95%) — 1200/1200 frases PT-BR (inclui o resumo do fim da sessão como reserva sem internet (#149), a frase do cansaço e 8 respostas aos pedidos por voz, #89) (+3 do plano de corrida em pista, #183) gravadas (Ogg/Opus) e verificadas com Whisper e números; ativa; amostra ouvida e aprovada pelo Diogo (20/12, #62). Originais guardados no repositório privado drivingai-voz-originais. Falta: revisão por um nativo do Brasil
- 🔄 **Vozes ES-ES (engenheiro de Espanha)** (95%) — 1200/1200 frases ES-ES (inclui o resumo do fim da sessão como reserva sem internet (#149), a frase do cansaço e 8 respostas aos pedidos por voz, #89) (+3 do plano de corrida em pista, #183) gravadas (Ogg/Opus) e verificadas com Whisper e números; ativa; amostra ouvida e aprovada pelo Diogo (20/12, #62). Originais guardados no repositório privado drivingai-voz-originais. Falta: revisão por um nativo de Espanha. A app já usa esta voz em pista, só com frases gravadas (#206); falta pôr a biblioteca no instalador (sem ela a app usa PT-PT)
- 🔄 **Vozes EN-GB (engenheiro britânico)** (95%) — 1200/1200 frases EN-GB (inclui o resumo do fim da sessão como reserva sem internet (#149), a frase do cansaço e 8 respostas aos pedidos por voz, #89) (+3 do plano de corrida em pista, #183) gravadas (Ogg/Opus) e verificadas com Whisper e números; ativa; amostra ouvida e aprovada pelo Diogo (20/12, #62). Originais guardados no repositório privado drivingai-voz-originais. Falta: revisão por um nativo do Reino Unido. A app já usa esta voz em pista, só com frases gravadas (#206); falta pôr a biblioteca no instalador (sem ela a app usa PT-PT)
- 🔄 **Textos da app e do site por língua** (90%) — Site nas 4 línguas, todos os textos revistos pela Conta B (#68, #106, #110, #122, #146, #147, #161). App do Windows nas 4 línguas (#90, #95), com a verificação do PC traduzida na janela (#153). Ecrã ao vivo na língua da voz, servido pelo próprio PC sem rede (6.6). Falta: o engenheiro a falar ES/EN, revisão por nativos (no beta)
- 🔄 **Sistema para adicionar línguas novas (registo de línguas; pedidos dos pilotos; Super Admin)** (60%) — Feito: registo de línguas (agent/voice/locales.yaml), scripts de geração, verificação e cobertura; "Pedir uma língua" no painel e Super Admin → Línguas pedidas (#162); guia para juntar uma língua (docs/localizacao/NOVA-LINGUA.md, #199). Falta: as línguas estão escritas à mão em 20 sítios do site, da app e da base de dados (lista no guia); um só registo e "ativar no Super Admin" (Conta A)
- 🔄 **iRacing (2.º jogo)** (80%) — No main (#229): telemetria pela memória partilhada do SDK, deteção automática na app, verificação do PC, voltas na cloud com jogo/pista/carro. Feito só com dados de teste da documentação: falta confirmar no jogo (voltas de reconhecimento). Falta: botão para falar (ler o volante), licença, mapa (o iRacing ao vivo não dá a posição)
- 🔄 **Assetto Corsa Competizione** (80%) — No main (#243, #270): telemetria pela memória partilhada da Kunos, com mapa da pista; deteção automática na app; verificação do PC; voltas na cloud (jogo=acc). Feito só com dados de teste da documentação: falta confirmar no jogo. Falta: aplicar a migração 20261220017100 em produção; botão para falar; licença; Broadcasting API
- 🔄 **Mapa real (OpenStreetMap)** (50%) — No main (#256): script que prepara os traçados do OSM, alinhamento com o traçado do jogo, zonas de travagem no mapa da sessão, atribuição e licença ODbL. Falta: os traçados (sem acesso ao Overpass nesta sessão; 7 pistas do F1 25 em preparação), o ecrã ao vivo e o mapa do Duelo, confirmar a ODbL

## 0 · Planeamento

| | Passo | O quê | % | Notas / o que falta |
|---|---|---|---|---|
| ✅ | 0.1 | Plano e decisões | 100 | Plano em docs/PLANO.md (§4.1–4.30) |
| ✅ | 0.2 | Pesquisa (regras FIA/WEC/GT3/GP; jogos; equipas; concorrência) | 100 |  |
| ✅ | 0.3 | Maquetes (app; ao vivo; análise; setup; treinos; debrief; licença; site; admin; modo claro e escuro; marca) | 100 |  |
| ✅ | 0.4 | Skills do projeto; textos legais; licença FSL; forma de trabalhar | 100 |  |
| ✅ | 0.5 | Marca LapsMate: brand book; logótipo; cores claro/escuro; domínios | 100 | Registar os domínios (decisão tua) |
| ✅ | 0.6 | Apresentação (PDF) para a Lucky Target | 100 | Atualizar no fim com tudo o que estiver feito |

## 1 · Agente F1 25 (Windows)

| | Passo | O quê | % | Notas / o que falta |
|---|---|---|---|---|
| ✅ | 1 | Esqueleto do repositório e verificações | 100 |  |
| ✅ | 2 | Leitor da telemetria UDP do F1 25 (2026 Season Pack) | 100 |  |
| ✅ | 3 | Gravar e reproduzir sessões | 100 | Teste com o jogo real no fim (decidido) |
| ✅ | 4 | Voltas; microsetores; volta ideal | 100 |  |
| ✅ | 5 | Motor de regras (travagem; velocidade mínima; aceleração) | 100 | Inclui treinador ao vivo e referência por condição (seco/chuva) |
| ✅ | 6 | Árbitro de mensagens (uma só voz) | 100 |  |
| 🔄 | 7 | Voz masculina PT-PT (velocidade e volume) | 85 | Frases do engenheiro → pedaços gravados; junta com pausas; velocidade 0,8–1,5× e volume; toca o som na app; lê Ogg/Opus. Biblioteca PT-PT completa e ativa no main (670/670, #32). PT-BR, ES-ES e EN-GB também completas (670/670 cada, passos 6.3–6.5). As 4 bibliotecas vão no instalador (#276; o CI falha se faltar uma: 1231 frases por língua, instalador de 31 MB). Falta: testar no teu PC (voz ES-ES e EN-GB em pista só com frases gravadas, #206). |
| 🔄 | 8 | Botão do volante para falar | 60 | Botão lido (UDP Action); engenheiro cala-se e repete (testado com sessões simuladas); falta gravar a pergunta no microfone e responder (com o passo 7) e testar no teu PC |
| ✅ | 9 | Ecrã ao vivo no localhost (sem GPU) | 100 | No main (#13); falta só o teste no PC com o jogo real (decidido para o fim) |
| 🔄 | 10 | App Tauri mínima | 80 | Janela (estado; modo de condução automático pela sessão ou à escolha; voz; botão; verificação; ecrã ao vivo; Reportar problema; CPU/RAM do LapsMate, média de 5 min) + bandeja; fechar esconde; uma só cópia aberta; conta LapsMate (ligar com um código); instalador NSIS no GitHub Actions já ligado à cloud de produção (#109). Falta: atualizações a sério (servidor e chave de assinatura); instalar e testar no teu PC |
| 🔄 | 11 | Medição de CPU; GPU e FPS | 50 | Orçamento no CI do Windows: sessão simulada pelo agente inteiro ≈ 0,07 % de CPU a 600 pacotes/s (orçamento 1 %), custo do ecrã ao vivo não cresce com as voltas; medidor do próprio processo (CPU e RAM; orçamento 100 MB). a app mostra "LapsMate agora: CPU · MB" e avisa se passar do orçamento. Falta: medir FPS e placa gráfica com o jogo no teu PC |
| 🔄 | 12 | Verificação do sistema antes de jogar (gráfica; áudio; volante; telemetria) | 90 | Feito: Windows 11; processador; memória; disco; porta UDP; formato 2026 do jogo; ecrã ao vivo; voz; placa gráfica e codificador (#21); WebView2 (#46); saída de som, microfone, volantes que o Windows conhece e firewall (#65). Falta: testar no teu PC |
| ✅ | 13 | Relatórios de erros e registos leves para o Super Admin | 100 | Registo em memória circular; disco só com erro; relatório sem dados pessoais; Reportar problema na app; a app envia para a cloud (#36); a cloud recebe com limites (#34); o Super Admin lê os relatórios com 2FA (#44); o instalador já sai ligado à cloud de produção (#109) |
| ⬜ | 14 | Clips dos melhores momentos em 720p | 0 | Pro 40 GB; Equipa 100 GB + 10 GB/lugar; Grátis 1 GB sem apagar sozinho (§4.27) |

## 2 · Cloud e painel

| | Passo | O quê | % | Notas / o que falta |
|---|---|---|---|---|
| 🔄 | 1 | Supabase: contas; tabelas; RLS | 95 | Contas, tabelas e RLS em produção (Supabase, testes locais de RLS); idade mínima de 16 anos no registo, na função e na base de dados (#159). Falta: setups da comunidade |
| ✅ | 2 | Envio de voltas para a cloud | 100 | Formato de cada volta (lapfile); ligar o PC à conta com um código (#37, #39, #40, #41, #43); envio das voltas depois de fechadas, com fila no PC sem duplicados e só medidas reais (#48). Por confirmar no primeiro deploy: IP do cliente, criação da sessão da app e 2FA com contas de teste |
| ✅ | 3 | Painel: mapa do jogo; curvas; microsetores | 100 | Site: As minhas sessões (#47), página de cada sessão (#49), tabela curva a curva (#51) com medidas enviadas pela app (#52), microsetores e volta ideal (#55), mapa da pista com as curvas numeradas (#58), nomes das pistas pela tabela oficial da EA nas 4 línguas (#136) |
| ✅ | 4 | Licença do piloto | 100 | Motor e página (#67); resumo de cada sessão validado no servidor (#112); a app conta e envia o resumo com os códigos oficiais da EA (#139); cartão público para partilhar, só se o piloto quiser, com imagem para as redes (#158). Por confirmar no PC do Diogo numa corrida real |
| 🔄 | 5 | Medir custos por utilizador | 70 | Super Admin → Custos (#157): por piloto, sessões, voltas, espaço no armazenamento e caracteres de voz ElevenLabs por dia; custo estimado com os preços que o Super Admin escreve (sem preços inventados). Falta: preencher os preços reais e medir no beta |
| ✅ | 6 | Histórico por piloto e equipa (há 1 semana / 1 mês / 1 ano) | 100 | Resumos por piloto e da equipa; "O meu progresso" (#59); "A minha equipa" (#66) com a melhor volta, a diferença para o 1.º e a média de cada piloto (#80) |
| 🔄 | 7 | Dados no registo: morada validada sem custos (Photon; ViaCEP no Brasil) | 99 | Registo no site nas 4 línguas (#100), morada validada pelo servidor, número e região opcionais (#117, #123); CAPTCHA (Turnstile) e limites por IP e por e-mail no envio do link (#138); idade mínima de 16 anos (#159). Falta: SPF/DKIM do domínio (quando houver domínio) |
| 🔄 | 8 | Biblioteca da comunidade: setups e voltas por carro; pista; chuva; temperatura | 90 | Tabelas da biblioteca (setups, avaliações 1–5 privadas com média pública, cópias contadas uma vez, voltas abertas para estudar); a app lê o setup do jogo e envia-o com cada volta, privado (#168); biblioteca no site com filtros (#169); partilhar o setup de uma volta na página da sessão, copiar, avaliar e retirar (#178). Setups públicos sem o id da conta nem o da volta (#200). Setups novos conferidos pelas regras do jogo (#273), os antigos ficam "por verificar". Falta: ficheiros .sto/.json; limites medidos no jogo |

## 3 · Engenheiro com IA

| | Passo | O quê | % | Notas / o que falta |
|---|---|---|---|---|
| 🔄 | 1 | Regras por categoria e pista (F1 2026) | 70 | Regras F1 2026 (parc fermé B3.5 e Apêndice B2, exceções, boxes, limites de pista) e do F1 25 em rules/, com o que está por confirmar marcado; 3 pistas (Abu Dhabi, Áustria, Mónaco); validação no servidor por onde a IA de setup tem de passar (#210). Falta: limites dos parâmetros medidos no jogo; mais pistas; confirmar no jogo o que o F1 25 deixa mudar em parc fermé |
| 🔄 | 2 | Engenheiro de setup | 85 | Função setup-engenheiro (#226) e ecrã na página da sessão (#230): a IA só sugere parâmetros livres (parc fermé pelo destino do setup) com valores que pelo menos 5 contas usaram; tudo passa por validarAlteracoes. Falta: aplicar a migração 7600 e publicar a função; testar com a IA real e no F1 25; medir os limites do jogo (hoje nenhum) |
| 🔄 | 3 | Debrief por voz e texto | 85 | Debrief com o engenheiro na página de cada sessão, por texto (#176) e por voz (#181): ouvir as respostas na voz da ElevenLabs e falar pelo microfone do browser. Chave e modelo da IA no Super Admin (#182). Falta: o Diogo configurar a chave da Anthropic e o código do servidor na Vercel; testar com uma conta real |
| 🔄 | 4 | Programas de treinos livres | 75 | Página Treino com 5 programas medidos nas voltas e o próximo sugerido; o engenheiro do debrief sugere-os (#179). Briefing do programa do dia em pista, parado nas boxes (#286). Falta: travagem, pneus, setup A/B e chuva (dados que a app ainda não envia); pontos e licença. |
| 🔄 | 5 | Equipa virtual completa e spotter | 75 | Painel "Ver equipa" no ecrã ao vivo, spotter (carros ao lado, parado/lento, bandeiras) e diretor desportivo (limites de pista, penalizações), só com frases gravadas (#254, #266, #268). Falta: pneus, dano e energia (ler os pacotes de estado do carro e de danos); "A tua equipa" no site; testar no PC com o F1 25 |
| 🔄 | 6 | Perfil de estilo e volta-alvo adaptável | 70 | No site (#240). Falta: pneus (a app não envia), comparação com pilotos parecidos (anónima, mín. 20), uso no engenheiro em pista; limites a afinar com voltas reais |
| 🔄 | 7 | Preferências do piloto com memória (quando falar; detalhe; temas; voz) | 85 | Base no agente; preferências guardadas no PC (#70) e na conta, de PC para PC (#76); as respostas aos pedidos por voz usam as gravações nas 4 línguas (#105). Falta: aprender com o uso |
| 🔄 | 8 | Desafios: pistas e curvas com mais margem para melhorar | 95 | Página "Desafios" (#85) e briefing por voz na garagem ou parado nas boxes com o desafio da pista (#134). Programas de treino na página Treino (#179) |
| 🔄 | 9 | Condições: chuva forte/fraca; pista a secar; calor; frio | 75 | Avisos de chuva, Safety Car e bandeiras (#115); conselhos com chuva (#131); calor e frio da pista no plano de corrida (#151). Por confirmar no PC: a contagem dos minutos da previsão |
| 🔄 | 10 | Resumo por voz no fim da sessão | 95 | Resumo por voz no fim da sessão (#71, #77) dito com a ElevenLabs nos planos pagos (#88; voz do Windows no grátis ou sem rede). Falta: o Diogo escolher as vozes da ElevenLabs e configurar a chave no servidor |
| 🔄 | 11 | Cansaço e concentração | 92 | Sugestão de pausa (#82); variação dita entre 0,3 e 3,0 s (#102), com as gravações nas 4 línguas (#103). "Em ritmo": não interrompe com conselhos pequenos (#163). Microsetores e pontos de travagem mais irregulares, com a frase gravada sem número (#185). Falta: saídas de pista; afinar os limites com sessões reais |
| 🔄 | 12 | Duelo com colega curva a curva | 90 | Site (#232) e em pista (#265, #284: 'Curva N: o teu colega ganha-te D,d segundos', só voz gravada). Falta: testar com voltas reais e o jogo no PC |
| 🔄 | 13 | Plano de corrida antes de começar | 80 | Plano de corrida antes da partida (#151): voltas, janela de paragem do jogo, previsão de chuva com plano B e temperatura da pista; dito parado na grelha, cortado se a partida começar. Em pista (#189): janela aberta, última volta da janela, Safety Car e chuva (intermédios), com as frases gravadas nas 4 línguas (#183). Falta: desgaste dos treinos, combustível; confirmar no jogo a janela depois de uma paragem |
| 🔄 | 14 | Pedais e volante (todas as marcas) | 60 | Análise pela telemetria no site (#239). Falta: calibração por marca (valores a recolher e confirmar), limites a afinar com voltas reais |

## 4 · Venda

| | Passo | O quê | % | Notas / o que falta |
|---|---|---|---|---|
| 🔄 | 1 | Stripe; faturação; Super Admin | 40 | Super Admin criado (#96). Pagamentos com o Stripe em modo de teste: página O meu plano, Checkout e portal, webhook assinado e idempotente como única fonte do plano (4.1). Falta: o Diogo configurar o Stripe; preços; faturação certificada; validação fiscal; página das anomalias no Super Admin |
| 🔄 | 2 | Site de vendas (4 línguas; claro/escuro; cookies; pixels) | 70 | Publicado na Vercel ligado ao Supabase; entrar, 2FA, registo, ligar o PC; design novo em todas as páginas da conta e do Super Admin pela sessão de design: Hub, Sessões, Progresso, Equipa, Licença, Desafios, PCs, Voz, Relatórios e detalhe da sessão (#113, #116, #137, #141–#144); sino e novidades; cartão público da licença (#158); biblioteca de setups com partilhar, copiar e avaliar (#169, #178). Falta: domínio; preços; páginas legais; cookies e pixels |
| 🔄 | 3 | Convites e cartões para partilhar | 75 | Link de convite por piloto, registo de quem convidou (só a contagem é visível), cartão da licença em 4:5 e 9:16 com o link e o QR (gerado no servidor) e cartões de feitos do próprio (nível da licença, programa de treino completo, 1.º lugar numa ronda), só quando ele os pede (#301). Falta: recompensas (com os pagamentos) |
| 🔄 | 4 | Plano Equipa | 80 | Criar a equipa (3 lugares), convidar com links de uso único, entrar, sair, remover e apagar; comprar o Equipa no Stripe (modo de teste); só os lugares pagos têm as funções pagas. Falta: lugares extra; o Diogo configurar os preços do Equipa no Stripe |
| 🔄 | 5 | Página pública: classificações e setups | 75 | Página do piloto com o que ele escolhe (melhor/última volta, datas, licença, país, pistas), classificações por jogo, pista, condição e nível (só quem mostra a licença) e evolução do mês na página do piloto (só com datas visíveis) (#291); biblioteca de setups já existia (#169, #178). O filtro por carro fica de fora: nas classificações públicas só há o F1 25, com o carro sempre igual. Falta: verificar os tempos |
| 🔄 | 6 | Páginas legais automáticas | 80 | Termos, Privacidade e Cookies nas 4 línguas, escritos a partir do que o produto faz hoje, com aceitação no registo (#193); dados da empresa no Super Admin preenchem as páginas (#195). Falta: o Diogo preencher os dados da empresa; revisão por um jurista; contratos com os prestadores |
| 🔄 | 7 | Beta fechada com pilotos | 60 | Inscrição em O meu plano e página pública /beta (sem números), decisão e acesso até uma data pelo Super Admin (2FA) com aviso no sino, funções do Pro sem pagar durante a beta, feedback dos pilotos (#264, #287; migrações 16100 e 18000 aplicadas). Falta: escolher os pilotos e abrir a beta; convites a quem não se inscreveu; ver as páginas no browser com contas reais |
| 🔄 | 8 | Campeonatos por país e entre países | 85 | No main (#235) e migração 20261220009100 aplicada e conferida (pg_cron das rondas agendado): campeonatos por país e entre países no painel, seleções, rondas que fecham, Super Admin. Falta: campeonatos por região; prémios (com 4.1); ver no browser com dados |
| 🔄 | 9 | Desafio semanal da comunidade | 85 | No main (#221) e migração 20261220009000 aplicada e conferida: desafio da semana no painel, classificação por país e licença (só quem entra), resumo e cartão da semana passada, Super Admin. Falta: briefing por voz do engenheiro; prémios (com 4.1); ver no browser com dados |
| 🔄 | 10 | Avaliação após 30 dias (testemunhos verdadeiros) | 85 | No main (#236) e migração 20261220009200 aplicada e conferida (md5 das funções, RLS, grants): pedido a todos aos 30 dias no painel, negativas contam, números calculados pela base de dados, consentimento à parte, Super Admin. Falta: ecrã na app do Windows; publicar no site (com a política de privacidade); ver no browser com dados |

## 5 · Mais jogos

| | Passo | O quê | % | Notas / o que falta |
|---|---|---|---|---|
| 🔄 | 1 | iRacing (2.º jogo) | 80 | No main (#229): telemetria pela memória partilhada do SDK, deteção automática na app, verificação do PC, voltas na cloud com jogo/pista/carro. Feito só com dados de teste da documentação: falta confirmar no jogo (voltas de reconhecimento). Falta: botão para falar (ler o volante), licença, mapa (o iRacing ao vivo não dá a posição) |
| 🔄 | 2 | Assetto Corsa Competizione | 80 | No main (#243, #270): telemetria pela memória partilhada da Kunos, com mapa da pista; deteção automática na app; verificação do PC; voltas na cloud (jogo=acc). Feito só com dados de teste da documentação: falta confirmar no jogo. Falta: aplicar a migração 20261220017100 em produção; botão para falar; licença; Broadcasting API |
| ⬜ | 3 | Le Mans Ultimate e outros | 0 |  |
| 🔄 | 4 | Mapa real (OpenStreetMap) | 50 | No main (#256): script que prepara os traçados do OSM, alinhamento com o traçado do jogo, zonas de travagem no mapa da sessão, atribuição e licença ODbL. Falta: os traçados (sem acesso ao Overpass nesta sessão; 7 pistas do F1 25 em preparação), o ecrã ao vivo e o mapa do Duelo, confirmar a ODbL |

## 6 · Línguas e vozes

| | Passo | O quê | % | Notas / o que falta |
|---|---|---|---|---|
| 🔄 | 1 | Glossário de corrida por país (PT-PT; PT-BR; ES-ES; EN-GB) | 80 | Glossário de corrida e rádio para PT-PT, PT-BR, ES-ES e EN-GB, e termos do produto (site e app) com regras de escrita (docs/localizacao/glossario-corrida.md). Falta: revisão por um nativo de cada país |
| ✅ | 2 | Vozes PT-PT (Gemini; frases gravadas) | 100 | Feito pela outra conta: amostra aprovada pelo Diogo; 1200/1200 frases PT-PT (inclui o resumo do fim da sessão como reserva sem internet (#149), a frase do cansaço e 8 respostas aos pedidos por voz, #89) gravadas (Ogg/Opus), verificadas com Whisper e números; no main (#32). Custo ≈ 1,25 $. Originais guardados no repositório privado drivingai-voz-originais (exceto 46 pedaços perdidos antes). Frase marcada speed.carry.60 ouvida e aprovada pelo Diogo (#62) |
| 🔄 | 3 | Vozes PT-BR (engenheiro brasileiro) | 95 | 1200/1200 frases PT-BR (inclui o resumo do fim da sessão como reserva sem internet (#149), a frase do cansaço e 8 respostas aos pedidos por voz, #89) (+3 do plano de corrida em pista, #183) gravadas (Ogg/Opus) e verificadas com Whisper e números; ativa; amostra ouvida e aprovada pelo Diogo (20/12, #62). Originais guardados no repositório privado drivingai-voz-originais. Falta: revisão por um nativo do Brasil |
| 🔄 | 4 | Vozes ES-ES (engenheiro de Espanha) | 95 | 1200/1200 frases ES-ES (inclui o resumo do fim da sessão como reserva sem internet (#149), a frase do cansaço e 8 respostas aos pedidos por voz, #89) (+3 do plano de corrida em pista, #183) gravadas (Ogg/Opus) e verificadas com Whisper e números; ativa; amostra ouvida e aprovada pelo Diogo (20/12, #62). Originais guardados no repositório privado drivingai-voz-originais. Falta: revisão por um nativo de Espanha. A app já usa esta voz em pista, só com frases gravadas (#206); falta pôr a biblioteca no instalador (sem ela a app usa PT-PT) |
| 🔄 | 5 | Vozes EN-GB (engenheiro britânico) | 95 | 1200/1200 frases EN-GB (inclui o resumo do fim da sessão como reserva sem internet (#149), a frase do cansaço e 8 respostas aos pedidos por voz, #89) (+3 do plano de corrida em pista, #183) gravadas (Ogg/Opus) e verificadas com Whisper e números; ativa; amostra ouvida e aprovada pelo Diogo (20/12, #62). Originais guardados no repositório privado drivingai-voz-originais. Falta: revisão por um nativo do Reino Unido. A app já usa esta voz em pista, só com frases gravadas (#206); falta pôr a biblioteca no instalador (sem ela a app usa PT-PT) |
| 🔄 | 6 | Textos da app e do site por língua | 90 | Site nas 4 línguas, todos os textos revistos pela Conta B (#68, #106, #110, #122, #146, #147, #161). App do Windows nas 4 línguas (#90, #95), com a verificação do PC traduzida na janela (#153). Ecrã ao vivo na língua da voz, servido pelo próprio PC sem rede (6.6). Falta: o engenheiro a falar ES/EN, revisão por nativos (no beta) |
| 🔄 | 7 | Sistema para adicionar línguas novas (registo de línguas; pedidos dos pilotos; Super Admin) | 60 | Feito: registo de línguas (agent/voice/locales.yaml), scripts de geração, verificação e cobertura; "Pedir uma língua" no painel e Super Admin → Línguas pedidas (#162); guia para juntar uma língua (docs/localizacao/NOVA-LINGUA.md, #199). Falta: as línguas estão escritas à mão em 20 sítios do site, da app e da base de dados (lista no guia); um só registo e "ativar no Super Admin" (Conta A) |

## Histórico (PRs juntados ao `main`, mais recentes primeiro)

- 2026-12-21 · [#314](https://github.com/DiogoMonteiroHN/DrivingAI/pull/314) — 5.4: ids do OSM do Hungaroring (pista 9), escolhidos pelo Diogo
- 2026-12-21 · [#312](https://github.com/DiogoMonteiroHN/DrivingAI/pull/312) — EM-CURSO: Conta A marca consentimento por fornecedor e 6.6 ecrã ao vivo
- 2026-12-21 · [#310](https://github.com/DiogoMonteiroHN/DrivingAI/pull/310) — EM-CURSO: pixel do TikTok no main (#307)
- 2026-12-21 · [#307](https://github.com/DiogoMonteiroHN/DrivingAI/pull/307) — 4.2: pixel do TikTok com consentimento
- 2026-12-21 · [#299](https://github.com/DiogoMonteiroHN/DrivingAI/pull/299) — 3.5: leitor dos pacotes Car Status (7) e Car Damage (10) do F1 25
- 2026-12-21 · [#309](https://github.com/DiogoMonteiroHN/DrivingAI/pull/309) — Textos do motor: nota do plano de corrida com as regras de quando se dizem as frases de pneus e combustível (A9, depois da revisão)
- 2026-12-21 · [#306](https://github.com/DiogoMonteiroHN/DrivingAI/pull/306) — EM-CURSO: Conta A marca pixel do TikTok (4.2)
- 2026-12-21 · [#304](https://github.com/DiogoMonteiroHN/DrivingAI/pull/304) — Progresso (CSV + script): 4.3 e 4.5; EM-CURSO sem 2.6 e 3.10 (entraram em #80 e #77)
- 2026-12-21 · [#303](https://github.com/DiogoMonteiroHN/DrivingAI/pull/303) — EM-CURSO: 4.5 e 4.3 (resto) no main (#291, #301)
- 2026-12-21 · [#301](https://github.com/DiogoMonteiroHN/DrivingAI/pull/301) — 4.3: QR no cartão de convite e cartões de feitos
- 2026-12-21 · [#291](https://github.com/DiogoMonteiroHN/DrivingAI/pull/291) — 4.5: filtro por nível e evolução do mês
- 2026-12-21 · [#300](https://github.com/DiogoMonteiroHN/DrivingAI/pull/300) — Textos do motor: pneus e combustível no plano de corrida (3.13) em pt-BR, es-ES e en-GB
- 2026-12-21 · [#298](https://github.com/DiogoMonteiroHN/DrivingAI/pull/298) — EM-CURSO: Conta A marca 3.13 combustível/desgaste e 3.4 programa de pneus e combustível
- 2026-12-21 · [#296](https://github.com/DiogoMonteiroHN/DrivingAI/pull/296) — EM-CURSO: Conta A marca o 3.5 parte 4 (pneus, dano e energia)
- 2026-12-21 · [#297](https://github.com/DiogoMonteiroHN/DrivingAI/pull/297) — 1.14 clips: plano no ESTADO e marca no EM-CURSO
- 2026-12-21 · [#295](https://github.com/DiogoMonteiroHN/DrivingAI/pull/295) — Novidades de 21/12; ESTADO das migrações 17000/17200/17300; progresso da beta
- 2026-12-21 · [#294](https://github.com/DiogoMonteiroHN/DrivingAI/pull/294) — Progresso: 2.8 (setups pelas regras, #273) e 3.4 (programa do dia em pista, #286); tira o 3.4 do EM-CURSO
- 2026-12-21 · [#286](https://github.com/DiogoMonteiroHN/DrivingAI/pull/286) — 3.4: o engenheiro diz o programa de treino do dia, parado nas boxes
- 2026-12-21 · [#293](https://github.com/DiogoMonteiroHN/DrivingAI/pull/293) — ESTADO e progresso: 3.12 em pista no main (#265, #284)
- 2026-12-21 · [#284](https://github.com/DiogoMonteiroHN/DrivingAI/pull/284) — 3.12 em pista, parte 2: a app usa a volta do colega no duelo
- 2026-12-21 · [#283](https://github.com/DiogoMonteiroHN/DrivingAI/pull/283) — textos.js: traduções do ACC e do painel 'Ver equipa' (gerado de textos-app.md, #279)
- 2026-12-21 · [#292](https://github.com/DiogoMonteiroHN/DrivingAI/pull/292) — ESTADO/EM-CURSO/progresso: 3.5 partes 1–3 no main (equipa virtual, spotter, diretor desportivo)
- 2026-12-21 · [#290](https://github.com/DiogoMonteiroHN/DrivingAI/pull/290) — EM-CURSO: Conta A marca 4.5 resto e 4.3 resto
- 2026-12-21 · [#289](https://github.com/DiogoMonteiroHN/DrivingAI/pull/289) — EM-CURSO: correções da beta e do plano no main (#287)
- 2026-12-21 · [#287](https://github.com/DiogoMonteiroHN/DrivingAI/pull/287) — Correções: plano real, data da beta, página pública da beta
- 2026-12-21 · [#268](https://github.com/DiogoMonteiroHN/DrivingAI/pull/268) — 3.5 parte 3: diretor desportivo (limites de pista e penalizações)
- 2026-12-21 · [#288](https://github.com/DiogoMonteiroHN/DrivingAI/pull/288) — EM-CURSO: correções da beta e do plano usam 018000–018900 (017xxx ocupado)
- 2026-12-21 · [#278](https://github.com/DiogoMonteiroHN/DrivingAI/pull/278) — Voz: programa de treino do dia (3.4) nas 4 línguas
- 2026-12-21 · [#285](https://github.com/DiogoMonteiroHN/DrivingAI/pull/285) — EM-CURSO: 4.2 no main; Conta A marca correções da beta e do plano
- 2026-12-21 · [#277](https://github.com/DiogoMonteiroHN/DrivingAI/pull/277) — 4.2: cookies e pixels só com consentimento
- 2026-12-21 · [#282](https://github.com/DiogoMonteiroHN/DrivingAI/pull/282) — Fim do 1.7 e migração dos campeonatos: ESTADO, EM-CURSO e progresso
- 2026-12-21 · [#276](https://github.com/DiogoMonteiroHN/DrivingAI/pull/276) — 1.7: as 4 bibliotecas de voz vão no instalador
- 2026-12-21 · [#281](https://github.com/DiogoMonteiroHN/DrivingAI/pull/281) — Rever textos novos: plano, equipa, beta e mapa (30 acertos; faturação a bater com o código)
- 2026-12-21 · [#280](https://github.com/DiogoMonteiroHN/DrivingAI/pull/280) — 5.2 (seguimento): campeonatos também aceitam 'acc' (migração 20261220017300)
- 2026-12-21 · [#266](https://github.com/DiogoMonteiroHN/DrivingAI/pull/266) — 3.5 parte 2: spotter (carros ao lado, parado/lento, bandeiras)
- 2026-12-21 · [#279](https://github.com/DiogoMonteiroHN/DrivingAI/pull/279) — Textos da app: ecrã ao vivo da equipa virtual (3.5) e verificação do ACC (5.2) nas 4 línguas
- 2026-12-21 · [#265](https://github.com/DiogoMonteiroHN/DrivingAI/pull/265) — 3.12 em pista, parte 1: frase do duelo com pedaços gravados
- 2026-12-21 · [#274](https://github.com/DiogoMonteiroHN/DrivingAI/pull/274) — ESTADO 6.7: funções voz e registo publicadas
- 2026-12-21 · [#275](https://github.com/DiogoMonteiroHN/DrivingAI/pull/275) — EM-CURSO: Conta A marca 1.7 (voz no instalador)
- 2026-12-21 · [#254](https://github.com/DiogoMonteiroHN/DrivingAI/pull/254) — 3.5 parte 1: equipa virtual — quem observa o quê, painel "Ver equipa"
