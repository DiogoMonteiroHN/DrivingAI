# Progresso do DrivingAI / LapsMate

> Página gerada por `scripts/progresso.py` a partir de [`docs/artefactos/progresso/progresso.csv`](artefactos/progresso/progresso.csv) e dos PRs juntados ao `main`. Não editar à mão: mudar o CSV e correr o script. As percentagens de cada passo são estimativas de quem o fez.

**17 de 63 passos feitos** · 23 em curso · 23 por fazer · progresso médio **53%** (média simples: todos os passos pesam o mesmo).

`███████████░░░░░░░░░` 53%

**A seguir na fase 1:** passo 7 — Voz masculina PT-PT (velocidade e volume).

Estado detalhado e como continuar: [`ESTADO.md`](ESTADO.md) · forma de trabalhar: [`COMO-TRABALHAMOS.md`](COMO-TRABALHAMOS.md) · alterações por parte do produto: [`CHANGELOG.md`](../CHANGELOG.md).

## Por fase

| Fase | Feitos | Progresso |
|---|---|---|
| 0 · Planeamento | 6/6 | `██████████` 100% |
| 1 · Agente F1 25 (Windows) | 8/14 | `████████░░` 83% |
| 2 · Cloud e painel | 2/8 | `███████░░░` 70% |
| 3 · Engenheiro com IA | 0/14 | `███░░░░░░░` 28% |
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
- 🔄 **Painel: mapa do jogo; curvas; microsetores** (85%) — Site: As minhas sessões (#47), página de cada sessão (#49), tabela curva a curva (#51) com medidas enviadas pela app (#52), microsetores e volta ideal (#55), mapa da pista com as curvas numeradas (#58). Falta: nomes das pistas confirmados (o Diogo traz a especificação UDP oficial da EA)
- 🔄 **Licença do piloto** (60%) — Motor (escada Kart → Elite; segurança, ritmo e consistência 0–100; pontos; requisitos) e página "A minha licença" (#67). No servidor (#112, em produção): resumo de cada sessão validado contra as voltas gravadas, uma vez por sessão, que fica mesmo se a sessão for apagada; mínimos por corrida (10 km, 3 adversários, 3 voltas válidas) e limite diário de pontos; licença recalculada. Falta: a app montar e enviar o resumo (precisa dos códigos de penalização oficiais do F1 25); cartão para partilhar
- 🔄 **Dados no registo: morada validada sem custos (Photon; ViaCEP no Brasil)** (97%) — Página de registo no site nas 4 línguas (#100): e-mail → link → perfil e morada, validados pela função do servidor; e-mails pelo servidor próprio (SMTP); número da porta e região opcionais, menos no Brasil (#117, #123). Falta antes de abrir ao público: CAPTCHA, limites por IP e e-mail, SPF/DKIM do domínio
- 🔄 **Biblioteca da comunidade: setups e voltas por carro; pista; chuva; temperatura** (30%) — Tabelas da biblioteca: setups partilhados (jogo, carro, pista, condição, temperatura, tipo, tempo), avaliações 1–5 (privadas; média pública; nunca ao próprio), cópias contadas uma vez, voltas abertas para estudar curva a curva (o piloto escolhe). Falta: páginas no site; validar setups pelas regras; ficheiros .sto/.json
- 🔄 **Preferências do piloto com memória (quando falar; detalhe; temas; voz)** (85%) — Base no agente; preferências guardadas no PC (#70) e na conta, de PC para PC (#76); as respostas aos pedidos por voz usam as gravações nas 4 línguas (#105). Falta: aprender com o uso
- 🔄 **Desafios: pistas e curvas com mais margem para melhorar** (80%) — Página "Desafios" (#85): em cada pista a distância da melhor volta à ideal e a curva onde mais se perde (sessão mais recente), com o maior espaço para melhorar em destaque. Falta: sugerir os desafios no briefing por voz e programas de treino
- 🔄 **Condições: chuva forte/fraca; pista a secar; calor; frio** (50%) — Referência por condição (§4.17); em pista, avisos de chuva prevista, começa a chover, chuva forte, pista a secar, Safety Car, VSC e bandeira verde, com as gravações (#115). Por confirmar no PC: o significado exato dos campos da previsão do F1 25. Falta: conselhos para a chuva (travar mais cedo, linha de chuva), calor e frio
- 🔄 **Resumo por voz no fim da sessão** (95%) — Resumo por voz no fim da sessão (#71, #77) dito com a ElevenLabs nos planos pagos (#88; voz do Windows no grátis ou sem rede). Falta: o Diogo escolher as vozes da ElevenLabs e configurar a chave no servidor
- 🔄 **Cansaço e concentração** (80%) — Sugestão de pausa (#82); variação dita entre 0,3 e 3,0 s (#102), com as gravações nas 4 línguas (#103). Falta: sinais por microsetor, travagem e saídas de pista; deteção de "em ritmo"
- 🔄 **Stripe; faturação; Super Admin** (10%) — Super Admin criado (o Diogo, com 2FA) pela página de arranque, que se fecha sozinha (#96). Falta: Stripe; faturação; validação fiscal na compra
- 🔄 **Site de vendas (4 línguas; claro/escuro; cookies; pixels)** (60%) — Publicado na Vercel (lapsmate.vercel.app, conta pessoal) ligado ao Supabase; entrar com link, 2FA, registo (#100), ligar o PC; design novo: Hub com módulos e barra lateral (#113), página inicial (#116), tempos com vírgula (#119), sino com avisos e números por módulo (#118, #121, #125, #126). Falta: domínio; preços; páginas legais; cookies e pixels
- 🔄 **Glossário de corrida por país (PT-PT; PT-BR; ES-ES; EN-GB)** (80%) — Glossário de corrida e rádio para PT-PT, PT-BR, ES-ES e EN-GB, e termos do produto (site e app) com regras de escrita (docs/localizacao/glossario-corrida.md). Falta: revisão por um nativo de cada país
- 🔄 **Vozes PT-BR (engenheiro brasileiro)** (95%) — 707/707 frases PT-BR (inclui a frase do cansaço e 8 respostas aos pedidos por voz, #89) gravadas (Ogg/Opus) e verificadas com Whisper e números; ativa; amostra ouvida e aprovada pelo Diogo (20/12, #62). Originais guardados no repositório privado drivingai-voz-originais. Falta: revisão por um nativo do Brasil
- 🔄 **Vozes ES-ES (engenheiro de Espanha)** (95%) — 707/707 frases ES-ES (inclui a frase do cansaço e 8 respostas aos pedidos por voz, #89) gravadas (Ogg/Opus) e verificadas com Whisper e números; ativa; amostra ouvida e aprovada pelo Diogo (20/12, #62). Originais guardados no repositório privado drivingai-voz-originais. Falta: revisão por um nativo de Espanha
- 🔄 **Vozes EN-GB (engenheiro britânico)** (95%) — 707/707 frases EN-GB (inclui a frase do cansaço e 8 respostas aos pedidos por voz, #89) gravadas (Ogg/Opus) e verificadas com Whisper e números; ativa; amostra ouvida e aprovada pelo Diogo (20/12, #62). Originais guardados no repositório privado drivingai-voz-originais. Falta: revisão por um nativo do Reino Unido
- 🔄 **Textos da app e do site por língua** (75%) — Site nas 4 línguas, textos revistos pela Conta B: painel (#68), registo (#106), Desafios (#110); a rever: as páginas mais antigas (início, entrar, ligar o PC, 2FA, PCs, sessões). Textos da app do Windows nas 4 línguas em docs/localizacao/textos-app.md, com a escolha de língua (#95) e as 104 mensagens da verificação do PC (#114); a app já mostra a janela na língua escolhida (#90). Falta: a app ler as mensagens da verificação do PC e do ecrã ao vivo (Conta A), o engenheiro a falar ES/EN, revisão por nativos (no beta)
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
| 🔄 | 3 | Painel: mapa do jogo; curvas; microsetores | 85 | Site: As minhas sessões (#47), página de cada sessão (#49), tabela curva a curva (#51) com medidas enviadas pela app (#52), microsetores e volta ideal (#55), mapa da pista com as curvas numeradas (#58). Falta: nomes das pistas confirmados (o Diogo traz a especificação UDP oficial da EA) |
| 🔄 | 4 | Licença do piloto | 60 | Motor (escada Kart → Elite; segurança, ritmo e consistência 0–100; pontos; requisitos) e página "A minha licença" (#67). No servidor (#112, em produção): resumo de cada sessão validado contra as voltas gravadas, uma vez por sessão, que fica mesmo se a sessão for apagada; mínimos por corrida (10 km, 3 adversários, 3 voltas válidas) e limite diário de pontos; licença recalculada. Falta: a app montar e enviar o resumo (precisa dos códigos de penalização oficiais do F1 25); cartão para partilhar |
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
| 🔄 | 8 | Desafios: pistas e curvas com mais margem para melhorar | 80 | Página "Desafios" (#85): em cada pista a distância da melhor volta à ideal e a curva onde mais se perde (sessão mais recente), com o maior espaço para melhorar em destaque. Falta: sugerir os desafios no briefing por voz e programas de treino |
| 🔄 | 9 | Condições: chuva forte/fraca; pista a secar; calor; frio | 50 | Referência por condição (§4.17); em pista, avisos de chuva prevista, começa a chover, chuva forte, pista a secar, Safety Car, VSC e bandeira verde, com as gravações (#115). Por confirmar no PC: o significado exato dos campos da previsão do F1 25. Falta: conselhos para a chuva (travar mais cedo, linha de chuva), calor e frio |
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
| ✅ | 2 | Vozes PT-PT (Gemini; frases gravadas) | 100 | Feito pela outra conta: amostra aprovada pelo Diogo; 707/707 frases PT-PT (inclui a frase do cansaço e 8 respostas aos pedidos por voz, #89) gravadas (Ogg/Opus), verificadas com Whisper e números; no main (#32). Custo ≈ 1,25 $. Originais guardados no repositório privado drivingai-voz-originais (exceto 46 pedaços perdidos antes). Frase marcada speed.carry.60 ouvida e aprovada pelo Diogo (#62) |
| 🔄 | 3 | Vozes PT-BR (engenheiro brasileiro) | 95 | 707/707 frases PT-BR (inclui a frase do cansaço e 8 respostas aos pedidos por voz, #89) gravadas (Ogg/Opus) e verificadas com Whisper e números; ativa; amostra ouvida e aprovada pelo Diogo (20/12, #62). Originais guardados no repositório privado drivingai-voz-originais. Falta: revisão por um nativo do Brasil |
| 🔄 | 4 | Vozes ES-ES (engenheiro de Espanha) | 95 | 707/707 frases ES-ES (inclui a frase do cansaço e 8 respostas aos pedidos por voz, #89) gravadas (Ogg/Opus) e verificadas com Whisper e números; ativa; amostra ouvida e aprovada pelo Diogo (20/12, #62). Originais guardados no repositório privado drivingai-voz-originais. Falta: revisão por um nativo de Espanha |
| 🔄 | 5 | Vozes EN-GB (engenheiro britânico) | 95 | 707/707 frases EN-GB (inclui a frase do cansaço e 8 respostas aos pedidos por voz, #89) gravadas (Ogg/Opus) e verificadas com Whisper e números; ativa; amostra ouvida e aprovada pelo Diogo (20/12, #62). Originais guardados no repositório privado drivingai-voz-originais. Falta: revisão por um nativo do Reino Unido |
| 🔄 | 6 | Textos da app e do site por língua | 75 | Site nas 4 línguas, textos revistos pela Conta B: painel (#68), registo (#106), Desafios (#110); a rever: as páginas mais antigas (início, entrar, ligar o PC, 2FA, PCs, sessões). Textos da app do Windows nas 4 línguas em docs/localizacao/textos-app.md, com a escolha de língua (#95) e as 104 mensagens da verificação do PC (#114); a app já mostra a janela na língua escolhida (#90). Falta: a app ler as mensagens da verificação do PC e do ecrã ao vivo (Conta A), o engenheiro a falar ES/EN, revisão por nativos (no beta) |
| 🔄 | 7 | Sistema para adicionar línguas novas (registo de línguas; pedidos dos pilotos; Super Admin) | 25 | Feito: registo de línguas (agent/voice/locales.yaml), scripts de geração, verificação e cobertura, tarefa semanal. Falta: "Pedir uma língua" no painel do piloto e Super Admin (§4.32) |

## Histórico (PRs juntados ao `main`, mais recentes primeiro)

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
- 2026-12-20 · [#109](https://github.com/DiogoMonteiroHN/DrivingAI/pull/109) — Instalador: a app sai ligada à cloud de produção (Supabase e site)
- 2026-12-20 · [#117](https://github.com/DiogoMonteiroHN/DrivingAI/pull/117) — Morada: número e região opcionais
- 2026-12-20 · [#118](https://github.com/DiogoMonteiroHN/DrivingAI/pull/118) — Novidades do Hub e avisos do sino (minhas_novidades)
- 2026-12-20 · [#114](https://github.com/DiogoMonteiroHN/DrivingAI/pull/114) — Textos da app: mensagens da Verificação do PC nas 4 línguas (6.6)
- 2026-12-20 · [#105](https://github.com/DiogoMonteiroHN/DrivingAI/pull/105) — Voz: respostas aos pedidos por voz com as gravações
- 2026-12-20 · [#112](https://github.com/DiogoMonteiroHN/DrivingAI/pull/112) — Licença do piloto calculada no servidor (resumos das sessões)
- 2026-12-20 · [#111](https://github.com/DiogoMonteiroHN/DrivingAI/pull/111) — EM-CURSO: Conta B marca as mensagens do syscheck; notas dos Desafios para a Conta A
- 2026-12-20 · [#110](https://github.com/DiogoMonteiroHN/DrivingAI/pull/110) — Rever textos da página Desafios; PT-PT "microssetores"
- 2026-12-20 · [#108](https://github.com/DiogoMonteiroHN/DrivingAI/pull/108) — EM-CURSO: textos do registo revistos (#106); nota sobre campos obrigatórios
- 2026-12-20 · [#106](https://github.com/DiogoMonteiroHN/DrivingAI/pull/106) — Rever textos do registo nas 4 línguas (só texto)
- 2026-12-20 · [#103](https://github.com/DiogoMonteiroHN/DrivingAI/pull/103) — Voz: a frase do cansaço usa as gravações
- 2026-12-20 · [#104](https://github.com/DiogoMonteiroHN/DrivingAI/pull/104) — Progresso: Supabase e Vercel de produção, registo, Super Admin
- 2026-12-20 · [#102](https://github.com/DiogoMonteiroHN/DrivingAI/pull/102) — Cansaço: variação dita entre 0,3 e 3,0 s (as frases gravadas)
- 2026-12-20 · [#101](https://github.com/DiogoMonteiroHN/DrivingAI/pull/101) — EM-CURSO: pedido à Conta B para rever os textos do registo
- 2026-12-20 · [#100](https://github.com/DiogoMonteiroHN/DrivingAI/pull/100) — Site: página de registo nas 4 línguas
- 2026-12-20 · [#99](https://github.com/DiogoMonteiroHN/DrivingAI/pull/99) — EM-CURSO: vozes da ElevenLabs feitas (#98); aviso da frase pt-BR e das condições de clonagem
- 2026-12-20 · [#98](https://github.com/DiogoMonteiroHN/DrivingAI/pull/98) — Vozes da ElevenLabs: amostras de comparação e pacotes para a clonagem
- 2026-12-20 · [#97](https://github.com/DiogoMonteiroHN/DrivingAI/pull/97) — Estado: Supabase e Vercel de produção criados
- 2026-12-20 · [#96](https://github.com/DiogoMonteiroHN/DrivingAI/pull/96) — Página para criar o primeiro Super Admin
- 2026-12-20 · [#95](https://github.com/DiogoMonteiroHN/DrivingAI/pull/95) — textos-app: 4 textos da escolha de língua; EM-CURSO: Conta B marca as vozes da ElevenLabs
- 2026-12-20 · [#90](https://github.com/DiogoMonteiroHN/DrivingAI/pull/90) — Passo 6.6: línguas na app do Windows
- 2026-12-20 · [#94](https://github.com/DiogoMonteiroHN/DrivingAI/pull/94) — Voz da ElevenLabs configurada no Super Admin
- 2026-12-20 · [#93](https://github.com/DiogoMonteiroHN/DrivingAI/pull/93) — EM-CURSO: tarefa 5 feita (#89), ids e pedido do limite de 3,0 s; textos-app: respostas por voz iguais ao catálogo, modos EN
- 2026-12-20 · [#92](https://github.com/DiogoMonteiroHN/DrivingAI/pull/92) — EM-CURSO: amostras das vozes para a clonagem e a comparação; textos da escolha de língua
- 2026-12-20 · [#89](https://github.com/DiogoMonteiroHN/DrivingAI/pull/89) — Vozes: frase do cansaço e respostas aos pedidos por voz nas 4 línguas (tarefa 5)
