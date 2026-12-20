# Progresso do DrivingAI / LapsMate

> Página gerada por `scripts/progresso.py` a partir de [`docs/artefactos/progresso/progresso.csv`](artefactos/progresso/progresso.csv) e dos PRs juntados ao `main`. Não editar à mão: mudar o CSV e correr o script. As percentagens de cada passo são estimativas de quem o fez.

**18 de 63 passos feitos** · 22 em curso · 23 por fazer · progresso médio **54%** (média simples: todos os passos pesam o mesmo).

`███████████░░░░░░░░░` 54%

**A seguir na fase 1:** passo 7 — Voz masculina PT-PT (velocidade e volume).

Estado detalhado e como continuar: [`ESTADO.md`](ESTADO.md) · forma de trabalhar: [`COMO-TRABALHAMOS.md`](COMO-TRABALHAMOS.md) · alterações por parte do produto: [`CHANGELOG.md`](../CHANGELOG.md).

## Por fase

| Fase | Feitos | Progresso |
|---|---|---|
| 0 · Planeamento | 6/6 | `██████████` 100% |
| 1 · Agente F1 25 (Windows) | 8/14 | `████████░░` 83% |
| 2 · Cloud e painel | 3/8 | `████████░░` 75% |
| 3 · Engenheiro com IA | 0/14 | `███░░░░░░░` 29% |
| 4 · Venda | 0/10 | `█░░░░░░░░░` 7% |
| 5 · Mais jogos | 0/4 | `░░░░░░░░░░` 0% |
| 6 · Línguas e vozes | 1/7 | `████████░░` 81% |

## Em curso

- 🔄 **Voz masculina PT-PT (velocidade e volume)** (85%) — Frases do engenheiro → pedaços gravados; junta com pausas; velocidade 0,8–1,5× e volume; toca o som na app; lê Ogg/Opus. Biblioteca PT-PT completa e ativa no main (670/670, #32). PT-BR, ES-ES e EN-GB também completas (670/670 cada, passos 6.3–6.5). Falta: pôr a biblioteca no instalador; testar no teu PC
- 🔄 **Botão do volante para falar** (60%) — Botão lido (UDP Action); engenheiro cala-se e repete (testado com sessões simuladas); falta gravar a pergunta no microfone e responder (com o passo 7) e testar no teu PC
- 🔄 **App Tauri mínima** (80%) — Janela (estado; modo de condução automático pela sessão ou à escolha; voz; botão; verificação; ecrã ao vivo; Reportar problema; CPU/RAM do LapsMate, média de 5 min) + bandeja; fechar esconde; uma só cópia aberta; conta LapsMate (ligar com um código); instalador NSIS no GitHub Actions já ligado à cloud de produção (#109). Falta: atualizações a sério (servidor e chave de assinatura); instalar e testar no teu PC
- 🔄 **Medição de CPU; GPU e FPS** (50%) — Orçamento no CI do Windows: sessão simulada pelo agente inteiro ≈ 0,07 % de CPU a 600 pacotes/s (orçamento 1 %), custo do ecrã ao vivo não cresce com as voltas; medidor do próprio processo (CPU e RAM; orçamento 100 MB). a app mostra "LapsMate agora: CPU · MB" e avisa se passar do orçamento. Falta: medir FPS e placa gráfica com o jogo no teu PC
- 🔄 **Verificação do sistema antes de jogar (gráfica; áudio; volante; telemetria)** (90%) — Feito: Windows 11; processador; memória; disco; porta UDP; formato 2026 do jogo; ecrã ao vivo; voz; placa gráfica e codificador (#21); WebView2 (#46); saída de som, microfone, volantes que o Windows conhece e firewall (#65). Falta: testar no teu PC
- 🔄 **Supabase: contas; tabelas; RLS** (90%) — Supabase de produção criado (projeto lapsmate, conta pessoal DMCAD, Paris): as 25 migrações aplicadas e conferidas com a base de testes; RLS em todas as tabelas, Vault fechado, limpeza diária agendada; as 6 funções no ar com os segredos. Falta: idade mínima; setups da comunidade
- 🔄 **Licença do piloto** (85%) — Motor (escada Kart → Elite; segurança, ritmo e consistência 0–100; pontos; requisitos) e página "A minha licença" (#67). No servidor (#112, em produção): resumo de cada sessão validado contra as voltas gravadas, mínimos por corrida e limite diário de pontos. Na app (#139): conta contactos, penalizações, saídas de pista, voltas apagadas e acidentes causados com os códigos oficiais da EA, km, adversários e fim da corrida, e envia o resumo depois das voltas. Por confirmar no PC do Diogo numa corrida real. Falta: cartão para partilhar
- 🔄 **Dados no registo: morada validada sem custos (Photon; ViaCEP no Brasil)** (97%) — Página de registo no site nas 4 línguas (#100): e-mail → link → perfil e morada, validados pela função do servidor; e-mails pelo servidor próprio (SMTP); número da porta e região opcionais, menos no Brasil (#117, #123). Falta antes de abrir ao público: CAPTCHA, limites por IP e e-mail, SPF/DKIM do domínio
- 🔄 **Biblioteca da comunidade: setups e voltas por carro; pista; chuva; temperatura** (30%) — Tabelas da biblioteca: setups partilhados (jogo, carro, pista, condição, temperatura, tipo, tempo), avaliações 1–5 (privadas; média pública; nunca ao próprio), cópias contadas uma vez, voltas abertas para estudar curva a curva (o piloto escolhe). Falta: páginas no site; validar setups pelas regras; ficheiros .sto/.json
- 🔄 **Preferências do piloto com memória (quando falar; detalhe; temas; voz)** (85%) — Base no agente; preferências guardadas no PC (#70) e na conta, de PC para PC (#76); as respostas aos pedidos por voz usam as gravações nas 4 línguas (#105). Falta: aprender com o uso
- 🔄 **Desafios: pistas e curvas com mais margem para melhorar** (90%) — Página "Desafios" (#85) e briefing por voz na garagem ou parado nas boxes com o desafio da pista (#134). Falta: programas de treino
- 🔄 **Condições: chuva forte/fraca; pista a secar; calor; frio** (60%) — Referência por condição (§4.17); em pista, avisos de chuva prevista, começa a chover, chuva forte, pista a secar, Safety Car, VSC e bandeira verde (#115), e conselhos com chuva: travar mais cedo, evitar zebras e linha pintada (#131). Códigos confirmados na especificação oficial da EA; por confirmar no PC: a contagem dos minutos da previsão. Falta: calor e frio
- 🔄 **Resumo por voz no fim da sessão** (95%) — Resumo por voz no fim da sessão (#71, #77) dito com a ElevenLabs nos planos pagos (#88; voz do Windows no grátis ou sem rede). Falta: o Diogo escolher as vozes da ElevenLabs e configurar a chave no servidor
- 🔄 **Cansaço e concentração** (80%) — Sugestão de pausa (#82); variação dita entre 0,3 e 3,0 s (#102), com as gravações nas 4 línguas (#103). Falta: sinais por microsetor, travagem e saídas de pista; deteção de "em ritmo"
- 🔄 **Stripe; faturação; Super Admin** (10%) — Super Admin criado (o Diogo, com 2FA) pela página de arranque, que se fecha sozinha (#96). Falta: Stripe; faturação; validação fiscal na compra
- 🔄 **Site de vendas (4 línguas; claro/escuro; cookies; pixels)** (60%) — Publicado na Vercel (lapsmate.vercel.app, conta pessoal) ligado ao Supabase; entrar com link, 2FA, registo (#100), ligar o PC; design novo: Hub com módulos e barra lateral (#113), página inicial (#116), tempos com vírgula (#119), sino com avisos e números por módulo (#118, #121, #125, #126). Falta: domínio; preços; páginas legais; cookies e pixels
- 🔄 **Glossário de corrida por país (PT-PT; PT-BR; ES-ES; EN-GB)** (80%) — Glossário de corrida e rádio para PT-PT, PT-BR, ES-ES e EN-GB, e termos do produto (site e app) com regras de escrita (docs/localizacao/glossario-corrida.md). Falta: revisão por um nativo de cada país
- 🔄 **Vozes PT-BR (engenheiro brasileiro)** (95%) — 1197/1197 frases PT-BR (inclui o resumo do fim da sessão como reserva sem internet (#149), a frase do cansaço e 8 respostas aos pedidos por voz, #89) gravadas (Ogg/Opus) e verificadas com Whisper e números; ativa; amostra ouvida e aprovada pelo Diogo (20/12, #62). Originais guardados no repositório privado drivingai-voz-originais. Falta: revisão por um nativo do Brasil
- 🔄 **Vozes ES-ES (engenheiro de Espanha)** (95%) — 1197/1197 frases ES-ES (inclui o resumo do fim da sessão como reserva sem internet (#149), a frase do cansaço e 8 respostas aos pedidos por voz, #89) gravadas (Ogg/Opus) e verificadas com Whisper e números; ativa; amostra ouvida e aprovada pelo Diogo (20/12, #62). Originais guardados no repositório privado drivingai-voz-originais. Falta: revisão por um nativo de Espanha
- 🔄 **Vozes EN-GB (engenheiro britânico)** (95%) — 1197/1197 frases EN-GB (inclui o resumo do fim da sessão como reserva sem internet (#149), a frase do cansaço e 8 respostas aos pedidos por voz, #89) gravadas (Ogg/Opus) e verificadas com Whisper e números; ativa; amostra ouvida e aprovada pelo Diogo (20/12, #62). Originais guardados no repositório privado drivingai-voz-originais. Falta: revisão por um nativo do Reino Unido
- 🔄 **Textos da app e do site por língua** (80%) — Site nas 4 línguas, todos os textos revistos pela Conta B: painel (#68), registo (#106), Desafios (#110), página inicial e páginas antigas (#122), Hub e textos novos (#146, #147). Textos da app do Windows nas 4 línguas em docs/localizacao/textos-app.md, com a escolha de língua (#95) e as 104 mensagens da verificação do PC (#114); a app já mostra a janela na língua escolhida (#90). Falta: a app ler as mensagens da verificação do PC e do ecrã ao vivo (Conta A), o engenheiro a falar ES/EN, revisão por nativos (no beta)
- 🔄 **Sistema para adicionar línguas novas (registo de línguas; pedidos dos pilotos; Super Admin)** (25%) — Feito: registo de línguas (agent/voice/locales.yaml), scripts de geração, verificação e cobertura, tarefa semanal. Falta: "Pedir uma língua" no painel do piloto e Super Admin (§4.32)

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
| 🔄 | 7 | Voz masculina PT-PT (velocidade e volume) | 85 | Frases do engenheiro → pedaços gravados; junta com pausas; velocidade 0,8–1,5× e volume; toca o som na app; lê Ogg/Opus. Biblioteca PT-PT completa e ativa no main (670/670, #32). PT-BR, ES-ES e EN-GB também completas (670/670 cada, passos 6.3–6.5). Falta: pôr a biblioteca no instalador; testar no teu PC |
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
| 🔄 | 1 | Supabase: contas; tabelas; RLS | 90 | Supabase de produção criado (projeto lapsmate, conta pessoal DMCAD, Paris): as 25 migrações aplicadas e conferidas com a base de testes; RLS em todas as tabelas, Vault fechado, limpeza diária agendada; as 6 funções no ar com os segredos. Falta: idade mínima; setups da comunidade |
| ✅ | 2 | Envio de voltas para a cloud | 100 | Formato de cada volta (lapfile); ligar o PC à conta com um código (#37, #39, #40, #41, #43); envio das voltas depois de fechadas, com fila no PC sem duplicados e só medidas reais (#48). Por confirmar no primeiro deploy: IP do cliente, criação da sessão da app e 2FA com contas de teste |
| ✅ | 3 | Painel: mapa do jogo; curvas; microsetores | 100 | Site: As minhas sessões (#47), página de cada sessão (#49), tabela curva a curva (#51) com medidas enviadas pela app (#52), microsetores e volta ideal (#55), mapa da pista com as curvas numeradas (#58), nomes das pistas pela tabela oficial da EA nas 4 línguas (#136) |
| 🔄 | 4 | Licença do piloto | 85 | Motor (escada Kart → Elite; segurança, ritmo e consistência 0–100; pontos; requisitos) e página "A minha licença" (#67). No servidor (#112, em produção): resumo de cada sessão validado contra as voltas gravadas, mínimos por corrida e limite diário de pontos. Na app (#139): conta contactos, penalizações, saídas de pista, voltas apagadas e acidentes causados com os códigos oficiais da EA, km, adversários e fim da corrida, e envia o resumo depois das voltas. Por confirmar no PC do Diogo numa corrida real. Falta: cartão para partilhar |
| ⬜ | 5 | Medir custos por utilizador | 0 |  |
| ✅ | 6 | Histórico por piloto e equipa (há 1 semana / 1 mês / 1 ano) | 100 | Resumos por piloto e da equipa; "O meu progresso" (#59); "A minha equipa" (#66) com a melhor volta, a diferença para o 1.º e a média de cada piloto (#80) |
| 🔄 | 7 | Dados no registo: morada validada sem custos (Photon; ViaCEP no Brasil) | 97 | Página de registo no site nas 4 línguas (#100): e-mail → link → perfil e morada, validados pela função do servidor; e-mails pelo servidor próprio (SMTP); número da porta e região opcionais, menos no Brasil (#117, #123). Falta antes de abrir ao público: CAPTCHA, limites por IP e e-mail, SPF/DKIM do domínio |
| 🔄 | 8 | Biblioteca da comunidade: setups e voltas por carro; pista; chuva; temperatura | 30 | Tabelas da biblioteca: setups partilhados (jogo, carro, pista, condição, temperatura, tipo, tempo), avaliações 1–5 (privadas; média pública; nunca ao próprio), cópias contadas uma vez, voltas abertas para estudar curva a curva (o piloto escolhe). Falta: páginas no site; validar setups pelas regras; ficheiros .sto/.json |

## 3 · Engenheiro com IA

| | Passo | O quê | % | Notas / o que falta |
|---|---|---|---|---|
| ⬜ | 1 | Regras por categoria e pista (F1 2026) | 0 |  |
| ⬜ | 2 | Engenheiro de setup | 0 |  |
| ⬜ | 3 | Debrief por voz e texto | 0 |  |
| ⬜ | 4 | Programas de treinos livres | 0 |  |
| ⬜ | 5 | Equipa virtual completa e spotter | 0 |  |
| ⬜ | 6 | Perfil de estilo e volta-alvo adaptável | 0 |  |
| 🔄 | 7 | Preferências do piloto com memória (quando falar; detalhe; temas; voz) | 85 | Base no agente; preferências guardadas no PC (#70) e na conta, de PC para PC (#76); as respostas aos pedidos por voz usam as gravações nas 4 línguas (#105). Falta: aprender com o uso |
| 🔄 | 8 | Desafios: pistas e curvas com mais margem para melhorar | 90 | Página "Desafios" (#85) e briefing por voz na garagem ou parado nas boxes com o desafio da pista (#134). Falta: programas de treino |
| 🔄 | 9 | Condições: chuva forte/fraca; pista a secar; calor; frio | 60 | Referência por condição (§4.17); em pista, avisos de chuva prevista, começa a chover, chuva forte, pista a secar, Safety Car, VSC e bandeira verde (#115), e conselhos com chuva: travar mais cedo, evitar zebras e linha pintada (#131). Códigos confirmados na especificação oficial da EA; por confirmar no PC: a contagem dos minutos da previsão. Falta: calor e frio |
| 🔄 | 10 | Resumo por voz no fim da sessão | 95 | Resumo por voz no fim da sessão (#71, #77) dito com a ElevenLabs nos planos pagos (#88; voz do Windows no grátis ou sem rede). Falta: o Diogo escolher as vozes da ElevenLabs e configurar a chave no servidor |
| 🔄 | 11 | Cansaço e concentração | 80 | Sugestão de pausa (#82); variação dita entre 0,3 e 3,0 s (#102), com as gravações nas 4 línguas (#103). Falta: sinais por microsetor, travagem e saídas de pista; deteção de "em ritmo" |
| ⬜ | 12 | Duelo com colega curva a curva | 0 | §4.20 |
| ⬜ | 13 | Plano de corrida antes de começar | 0 | §4.24 |
| ⬜ | 14 | Pedais e volante (todas as marcas) | 0 | §4.25 |

## 4 · Venda

| | Passo | O quê | % | Notas / o que falta |
|---|---|---|---|---|
| 🔄 | 1 | Stripe; faturação; Super Admin | 10 | Super Admin criado (o Diogo, com 2FA) pela página de arranque, que se fecha sozinha (#96). Falta: Stripe; faturação; validação fiscal na compra |
| 🔄 | 2 | Site de vendas (4 línguas; claro/escuro; cookies; pixels) | 60 | Publicado na Vercel (lapsmate.vercel.app, conta pessoal) ligado ao Supabase; entrar com link, 2FA, registo (#100), ligar o PC; design novo: Hub com módulos e barra lateral (#113), página inicial (#116), tempos com vírgula (#119), sino com avisos e números por módulo (#118, #121, #125, #126). Falta: domínio; preços; páginas legais; cookies e pixels |
| ⬜ | 3 | Convites e cartões para partilhar | 0 |  |
| ⬜ | 4 | Plano Equipa | 0 |  |
| ⬜ | 5 | Página pública: classificações e setups | 0 | Página do piloto (ele escolhe o que mostra); setups e voltas por condições |
| ⬜ | 6 | Páginas legais automáticas | 0 |  |
| ⬜ | 7 | Beta fechada com pilotos | 0 |  |
| ⬜ | 8 | Campeonatos por país e entre países | 0 | §4.22 |
| ⬜ | 9 | Desafio semanal da comunidade | 0 | §4.23 |
| ⬜ | 10 | Avaliação após 30 dias (testemunhos verdadeiros) | 0 | §4.26 |

## 5 · Mais jogos

| | Passo | O quê | % | Notas / o que falta |
|---|---|---|---|---|
| ⬜ | 1 | iRacing (2.º jogo) | 0 |  |
| ⬜ | 2 | Assetto Corsa Competizione | 0 |  |
| ⬜ | 3 | Le Mans Ultimate e outros | 0 |  |
| ⬜ | 4 | Mapa real (OpenStreetMap) | 0 |  |

## 6 · Línguas e vozes

| | Passo | O quê | % | Notas / o que falta |
|---|---|---|---|---|
| 🔄 | 1 | Glossário de corrida por país (PT-PT; PT-BR; ES-ES; EN-GB) | 80 | Glossário de corrida e rádio para PT-PT, PT-BR, ES-ES e EN-GB, e termos do produto (site e app) com regras de escrita (docs/localizacao/glossario-corrida.md). Falta: revisão por um nativo de cada país |
| ✅ | 2 | Vozes PT-PT (Gemini; frases gravadas) | 100 | Feito pela outra conta: amostra aprovada pelo Diogo; 1197/1197 frases PT-PT (inclui o resumo do fim da sessão como reserva sem internet (#149), a frase do cansaço e 8 respostas aos pedidos por voz, #89) gravadas (Ogg/Opus), verificadas com Whisper e números; no main (#32). Custo ≈ 1,25 $. Originais guardados no repositório privado drivingai-voz-originais (exceto 46 pedaços perdidos antes). Frase marcada speed.carry.60 ouvida e aprovada pelo Diogo (#62) |
| 🔄 | 3 | Vozes PT-BR (engenheiro brasileiro) | 95 | 1197/1197 frases PT-BR (inclui o resumo do fim da sessão como reserva sem internet (#149), a frase do cansaço e 8 respostas aos pedidos por voz, #89) gravadas (Ogg/Opus) e verificadas com Whisper e números; ativa; amostra ouvida e aprovada pelo Diogo (20/12, #62). Originais guardados no repositório privado drivingai-voz-originais. Falta: revisão por um nativo do Brasil |
| 🔄 | 4 | Vozes ES-ES (engenheiro de Espanha) | 95 | 1197/1197 frases ES-ES (inclui o resumo do fim da sessão como reserva sem internet (#149), a frase do cansaço e 8 respostas aos pedidos por voz, #89) gravadas (Ogg/Opus) e verificadas com Whisper e números; ativa; amostra ouvida e aprovada pelo Diogo (20/12, #62). Originais guardados no repositório privado drivingai-voz-originais. Falta: revisão por um nativo de Espanha |
| 🔄 | 5 | Vozes EN-GB (engenheiro britânico) | 95 | 1197/1197 frases EN-GB (inclui o resumo do fim da sessão como reserva sem internet (#149), a frase do cansaço e 8 respostas aos pedidos por voz, #89) gravadas (Ogg/Opus) e verificadas com Whisper e números; ativa; amostra ouvida e aprovada pelo Diogo (20/12, #62). Originais guardados no repositório privado drivingai-voz-originais. Falta: revisão por um nativo do Reino Unido |
| 🔄 | 6 | Textos da app e do site por língua | 80 | Site nas 4 línguas, todos os textos revistos pela Conta B: painel (#68), registo (#106), Desafios (#110), página inicial e páginas antigas (#122), Hub e textos novos (#146, #147). Textos da app do Windows nas 4 línguas em docs/localizacao/textos-app.md, com a escolha de língua (#95) e as 104 mensagens da verificação do PC (#114); a app já mostra a janela na língua escolhida (#90). Falta: a app ler as mensagens da verificação do PC e do ecrã ao vivo (Conta A), o engenheiro a falar ES/EN, revisão por nativos (no beta) |
| 🔄 | 7 | Sistema para adicionar línguas novas (registo de línguas; pedidos dos pilotos; Super Admin) | 25 | Feito: registo de línguas (agent/voice/locales.yaml), scripts de geração, verificação e cobertura, tarefa semanal. Falta: "Pedir uma língua" no painel do piloto e Super Admin (§4.32) |

## Histórico (PRs juntados ao `main`, mais recentes primeiro)

- 2026-12-20 · [#159](https://github.com/DiogoMonteiroHN/DrivingAI/pull/159) — Registo: idade mínima de 16 anos (2.1)
- 2026-12-20 · [#160](https://github.com/DiogoMonteiroHN/DrivingAI/pull/160) — Vozes: decisão do Diogo — clonar na ElevenLabs; resumo fica como reserva
- 2026-12-20 · [#157](https://github.com/DiogoMonteiroHN/DrivingAI/pull/157) — Super Admin: custos por piloto (2.5)
- 2026-12-20 · [#156](https://github.com/DiogoMonteiroHN/DrivingAI/pull/156) — EM-CURSO: Conta B marca as correções de texto na voz gravada
- 2026-12-20 · [#154](https://github.com/DiogoMonteiroHN/DrivingAI/pull/154) — Progresso e EM-CURSO: resumo de fim de sessão gravado como reserva (#149)
- 2026-12-20 · [#149](https://github.com/DiogoMonteiroHN/DrivingAI/pull/149) — Vozes: frases do resumo de fim de sessão nas 4 línguas
- 2026-12-20 · [#150](https://github.com/DiogoMonteiroHN/DrivingAI/pull/150) — EM-CURSO: licença na app (2.4) no main
- 2026-12-20 · [#139](https://github.com/DiogoMonteiroHN/DrivingAI/pull/139) — Licença: a app conta e envia o resumo de cada sessão (2.4, parte B)
- 2026-12-20 · [#148](https://github.com/DiogoMonteiroHN/DrivingAI/pull/148) — Novidades de 20/12: chuva e Safety Car, briefing do desafio, nomes das pistas, resumo das sessões, proteção contra robôs
- 2026-12-20 · [#147](https://github.com/DiogoMonteiroHN/DrivingAI/pull/147) — Painel: PT "Para onde queres ir?"; revistos os 45 textos painel.*; BRAND-BOOK §6 com o texto da decisão dos cartões; EM-CURSO: resposta à sessão de design
- 2026-12-20 · [#146](https://github.com/DiogoMonteiroHN/DrivingAI/pull/146) — ES: "Dónde has mejorado" e "Dónde más pierdes" (títulos: interrogativa indireta leva acento)
- 2026-12-20 · [#145](https://github.com/DiogoMonteiroHN/DrivingAI/pull/145) — Progresso: nomes das pistas (2.3), licença na app (2.4), briefing do desafio (3.8), conselhos com chuva (3.9)
- 2026-12-20 · [#134](https://github.com/DiogoMonteiroHN/DrivingAI/pull/134) — Engenheiro: briefing do desafio desta pista (3.8)
- 2026-12-20 · [#144](https://github.com/DiogoMonteiroHN/DrivingAI/pull/144) — Detalhe da sessão: cartões de resumo e secções em cartões
- 2026-12-20 · [#143](https://github.com/DiogoMonteiroHN/DrivingAI/pull/143) — Super Admin: cartões do painel em Voz e Relatórios
- 2026-12-20 · [#142](https://github.com/DiogoMonteiroHN/DrivingAI/pull/142) — Licença, Desafios e Os meus PCs: cartões do painel
- 2026-12-20 · [#141](https://github.com/DiogoMonteiroHN/DrivingAI/pull/141) — Progresso e Equipa: separadores, cartões de resumo e tabelas em cartões
- 2026-12-20 · [#131](https://github.com/DiogoMonteiroHN/DrivingAI/pull/131) — Condições: conselhos de condução com chuva (3.9)
- 2026-12-20 · [#140](https://github.com/DiogoMonteiroHN/DrivingAI/pull/140) — EM-CURSO: CAPTCHA e limites no main (#138)
- 2026-12-20 · [#137](https://github.com/DiogoMonteiroHN/DrivingAI/pull/137) — Sessões: cartões de resumo e separadores (páginas dos módulos)
- 2026-12-20 · [#138](https://github.com/DiogoMonteiroHN/DrivingAI/pull/138) — Registo/entrar: CAPTCHA (Turnstile) e limites por IP e por e-mail
- 2026-12-20 · [#133](https://github.com/DiogoMonteiroHN/DrivingAI/pull/133) — EM-CURSO: marcar CAPTCHA e limites no registo/entrar
- 2026-12-20 · [#136](https://github.com/DiogoMonteiroHN/DrivingAI/pull/136) — Site: nomes das pistas do F1 25 (2.3)
- 2026-12-20 · [#135](https://github.com/DiogoMonteiroHN/DrivingAI/pull/135) — Brand book 1.1 alinhado com as decisões e o código
- 2026-12-20 · [#132](https://github.com/DiogoMonteiroHN/DrivingAI/pull/132) — Glossário: termos do produto (site e app) e regras de escrita nas 4 línguas; progresso 6.1
- 2026-12-20 · [#130](https://github.com/DiogoMonteiroHN/DrivingAI/pull/130) — Docs: ESTADO e README do site com o Hub e os módulos
- 2026-12-20 · [#129](https://github.com/DiogoMonteiroHN/DrivingAI/pull/129) — Progresso (Conta A): licença no servidor, chuva e SC, voz, registo, Hub, instalador ligado (18:25)
- 2026-12-20 · [#128](https://github.com/DiogoMonteiroHN/DrivingAI/pull/128) — Novidades de 20/12 (rascunho) e 19/12 sem promessas por cumprir
- 2026-12-20 · [#115](https://github.com/DiogoMonteiroHN/DrivingAI/pull/115) — Engenheiro: chuva e Safety Car em pista (3.9)
- 2026-12-20 · [#127](https://github.com/DiogoMonteiroHN/DrivingAI/pull/127) — EM-CURSO: contadores e sino ligados (pedido da sessão de design feito)
- 2026-12-20 · [#126](https://github.com/DiogoMonteiroHN/DrivingAI/pull/126) — Sino: total por ler e marcar todos como lidos ao abrir
- 2026-12-20 · [#125](https://github.com/DiogoMonteiroHN/DrivingAI/pull/125) — Sino: marcar todos os avisos como lidos
- 2026-12-20 · [#124](https://github.com/DiogoMonteiroHN/DrivingAI/pull/124) — EM-CURSO: página inicial sem promessas por cumprir (#122); aviso do limite de builds da Vercel
- 2026-12-20 · [#122](https://github.com/DiogoMonteiroHN/DrivingAI/pull/122) — Página inicial sem promessas ainda por cumprir; textos antigos do site revistos
- 2026-12-20 · [#123](https://github.com/DiogoMonteiroHN/DrivingAI/pull/123) — Registo: número e região opcionais no formulário (região obrigatória no Brasil)
- 2026-12-20 · [#121](https://github.com/DiogoMonteiroHN/DrivingAI/pull/121) — Sino: correções da revisão
- 2026-12-20 · [#119](https://github.com/DiogoMonteiroHN/DrivingAI/pull/119) — Site: tempos com vírgula decimal em pt, br e es
- 2026-12-20 · [#116](https://github.com/DiogoMonteiroHN/DrivingAI/pull/116) — Site: página inicial sem o molde genérico
- 2026-12-20 · [#113](https://github.com/DiogoMonteiroHN/DrivingAI/pull/113) — Site: Hub e módulos com barra lateral por módulo
- 2026-12-20 · [#120](https://github.com/DiogoMonteiroHN/DrivingAI/pull/120) — Progresso (Conta B): vozes 707/707 nas 4 línguas (#89); 6.6 a 75 % (registo, Desafios, escolha de língua, verificação do PC)
