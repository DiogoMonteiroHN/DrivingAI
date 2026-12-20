# Progresso do DrivingAI / LapsMate

> Página gerada por `scripts/progresso.py` a partir de [`docs/artefactos/progresso/progresso.csv`](artefactos/progresso/progresso.csv) e dos PRs juntados ao `main`. Não editar à mão: mudar o CSV e correr o script. As percentagens de cada passo são estimativas de quem o fez.

**17 de 63 passos feitos** · 22 em curso · 24 por fazer · progresso médio **51%** (média simples: todos os passos pesam o mesmo).

`██████████░░░░░░░░░░` 51%

**A seguir na fase 1:** passo 7 — Voz masculina PT-PT (velocidade e volume).

Estado detalhado e como continuar: [`ESTADO.md`](ESTADO.md) · forma de trabalhar: [`COMO-TRABALHAMOS.md`](COMO-TRABALHAMOS.md) · alterações por parte do produto: [`CHANGELOG.md`](../CHANGELOG.md).

## Por fase

| Fase | Feitos | Progresso |
|---|---|---|
| 0 · Planeamento | 6/6 | `██████████` 100% |
| 1 · Agente F1 25 (Windows) | 8/14 | `████████░░` 83% |
| 2 · Cloud e painel | 2/8 | `██████░░░░` 63% |
| 3 · Engenheiro com IA | 0/14 | `██░░░░░░░░` 25% |
| 4 · Venda | 0/10 | `░░░░░░░░░░` 3% |
| 5 · Mais jogos | 0/4 | `░░░░░░░░░░` 0% |
| 6 · Línguas e vozes | 1/7 | `████████░░` 79% |

## Em curso

- 🔄 **Voz masculina PT-PT (velocidade e volume)** (85%) — Frases do engenheiro → pedaços gravados; junta com pausas; velocidade 0,8–1,5× e volume; toca o som na app; lê Ogg/Opus. Biblioteca PT-PT completa e ativa no main (670/670, #32). PT-BR, ES-ES e EN-GB também completas (670/670 cada, passos 6.3–6.5). Falta: pôr a biblioteca no instalador; testar no teu PC
- 🔄 **Botão do volante para falar** (60%) — Botão lido (UDP Action); engenheiro cala-se e repete (testado com sessões simuladas); falta gravar a pergunta no microfone e responder (com o passo 7) e testar no teu PC
- 🔄 **App Tauri mínima** (75%) — Janela (estado; modo de condução automático pela sessão ou à escolha; voz; botão; verificação; ecrã ao vivo; Reportar problema; CPU/RAM do LapsMate, média de 5 min) + bandeja; fechar esconde; uma só cópia aberta; instalador NSIS no GitHub Actions. Em revisão: cartão Conta LapsMate (ligar com um código). Falta: atualizações a sério (servidor e chave de assinatura); instalar e testar no teu PC
- 🔄 **Medição de CPU; GPU e FPS** (50%) — Orçamento no CI do Windows: sessão simulada pelo agente inteiro ≈ 0,07 % de CPU a 600 pacotes/s (orçamento 1 %), custo do ecrã ao vivo não cresce com as voltas; medidor do próprio processo (CPU e RAM; orçamento 100 MB). a app mostra "LapsMate agora: CPU · MB" e avisa se passar do orçamento. Falta: medir FPS e placa gráfica com o jogo no teu PC
- 🔄 **Verificação do sistema antes de jogar (gráfica; áudio; volante; telemetria)** (90%) — Feito: Windows 11; processador; memória; disco; porta UDP; formato 2026 do jogo; ecrã ao vivo; voz; placa gráfica e codificador (#21); WebView2 (#46); saída de som, microfone, volantes que o Windows conhece e firewall (#65). Falta: testar no teu PC
- 🔄 **Supabase: contas; tabelas; RLS** (70%) — Migrações em supabase/migrations (nada criado na cloud): países e zonas (UE-27 + BR; Super Admin com 2FA abre e fecha, a UE inteira; registo imutável), registo com morada obrigatória num país aberto, faturação e subscrições só pelo servidor, equipas (veem só o que se fez enquanto equipa), sessões, voltas, curvas, rádio privado, Storage privado (voltas e clips), relatórios de erro; RLS em todas as tabelas, testada num Postgres local (scripts/test-supabase.sh); 7 revisões de segurança. Falta: criar o projeto Supabase e aplicar; setups da comunidade; idade mínima
- 🔄 **Painel: mapa do jogo; curvas; microsetores** (85%) — Site: As minhas sessões (#47), página de cada sessão (#49), tabela curva a curva (#51) com medidas enviadas pela app (#52), microsetores e volta ideal (#55), mapa da pista com as curvas numeradas (#58). Falta: nomes das pistas confirmados (o Diogo traz a especificação UDP oficial da EA)
- 🔄 **Licença do piloto** (40%) — Motor (escada Kart → Elite; segurança, ritmo e consistência 0–100; pontos; requisitos) e tabelas. Página "A minha licença" (#67) com valores provisórios. Falta: calcular a partir de resumos validados pelo servidor (incidentes e km de corrida enviados pela app), mínimos por corrida e limite diário; cartão para partilhar
- 🔄 **Dados no registo: morada validada sem custos (Photon; ViaCEP no Brasil)** (80%) — Número fiscal sem custos (NIF; NIF/NIE/CIF; CPF; CNPJ alfanumérico) e online (VIES; BrasilAPI, sem guardar dados dos sócios); morada (código postal dos 28 países; ViaCEP; Photon) testada com os serviços reais; função de registo no servidor (morada marcada validada sem corrida entre passos; CORS; limites). Falta: o formulário no site; configurar ORIGENS_PERMITIDAS
- 🔄 **Biblioteca da comunidade: setups e voltas por carro; pista; chuva; temperatura** (30%) — Tabelas da biblioteca: setups partilhados (jogo, carro, pista, condição, temperatura, tipo, tempo), avaliações 1–5 (privadas; média pública; nunca ao próprio), cópias contadas uma vez, voltas abertas para estudar curva a curva (o piloto escolhe). Falta: páginas no site; validar setups pelas regras; ficheiros .sto/.json
- 🔄 **Preferências do piloto com memória (quando falar; detalhe; temas; voz)** (80%) — Base no agente; preferências guardadas no PC (#70) e na conta, de PC para PC (#76). Falta: aprender com o uso
- 🔄 **Desafios: pistas e curvas com mais margem para melhorar** (80%) — Página "Desafios" (#85): em cada pista a distância da melhor volta à ideal e a curva onde mais se perde (sessão mais recente), com o maior espaço para melhorar em destaque. Falta: sugerir os desafios no briefing por voz e programas de treino
- 🔄 **Condições: chuva forte/fraca; pista a secar; calor; frio** (20%) — Referência por condição feita no agente (§4.17)
- 🔄 **Resumo por voz no fim da sessão** (95%) — Resumo por voz no fim da sessão (#71, #77) dito com a ElevenLabs nos planos pagos (#88; voz do Windows no grátis ou sem rede). Falta: o Diogo escolher as vozes da ElevenLabs e configurar a chave no servidor
- 🔄 **Cansaço e concentração** (70%) — Sugestão de pausa quando as últimas 5 voltas ficam bem mais irregulares (#82): tendência robusta, pelo menos 2 voltas fora do ritmo, nunca em corrida nem em duelo, desligável por voz. Falta: sinais por microsetor, travagem e saídas de pista; deteção de "em ritmo"
- 🔄 **Site de vendas (4 línguas; claro/escuro; cookies; pixels)** (30%) — Esqueleto no main (#33): /pt, /br, /es, /en; CSP com nonce e cabeçalhos de segurança; tema claro/escuro do utilizador; 404 em cada língua; hreflang e canonical. Contas: entrar com link por e-mail (sem palavra-passe), verificação em dois passos, ligar o PC à conta (#39, #41). Falta: domínio; páginas de preços, registo e legais; cookies e pixels; publicar na Vercel
- 🔄 **Glossário de corrida por país (PT-PT; PT-BR; ES-ES; EN-GB)** (80%) — Glossário escrito para PT-PT, PT-BR, ES-ES e EN-GB (docs/localizacao/glossario-corrida.md). Falta: revisão por um nativo de cada país
- 🔄 **Vozes PT-BR (engenheiro brasileiro)** (95%) — 670/670 frases PT-BR gravadas (Ogg/Opus) e verificadas com Whisper e números; ativa; amostra ouvida e aprovada pelo Diogo (20/12, #62). Originais guardados no repositório privado drivingai-voz-originais. Falta: revisão por um nativo do Brasil
- 🔄 **Vozes ES-ES (engenheiro de Espanha)** (95%) — 670/670 frases ES-ES gravadas (Ogg/Opus) e verificadas com Whisper e números; ativa; amostra ouvida e aprovada pelo Diogo (20/12, #62). Originais guardados no repositório privado drivingai-voz-originais. Falta: revisão por um nativo de Espanha
- 🔄 **Vozes EN-GB (engenheiro britânico)** (95%) — 670/670 frases EN-GB gravadas (Ogg/Opus) e verificadas com Whisper e números; ativa; amostra ouvida e aprovada pelo Diogo (20/12, #62). Originais guardados no repositório privado drivingai-voz-originais. Falta: revisão por um nativo do Reino Unido
- 🔄 **Textos da app e do site por língua** (60%) — Site escrito nas 4 línguas e revisto pela Conta B (#68). Textos da app do Windows nas 4 línguas em docs/localizacao/textos-app.md. Falta: mecanismo de línguas na app (Conta A), mensagens da verificação do PC (syscheck), revisão por nativos (no beta). App do Windows: escolha de língua e textos da janela nas 4 línguas a partir do documento da Conta B (PR #90, em CI); falta o ecrã ao vivo, as mensagens do motor e o engenheiro a falar ES/EN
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
| 🔄 | 10 | App Tauri mínima | 75 | Janela (estado; modo de condução automático pela sessão ou à escolha; voz; botão; verificação; ecrã ao vivo; Reportar problema; CPU/RAM do LapsMate, média de 5 min) + bandeja; fechar esconde; uma só cópia aberta; instalador NSIS no GitHub Actions. Em revisão: cartão Conta LapsMate (ligar com um código). Falta: atualizações a sério (servidor e chave de assinatura); instalar e testar no teu PC |
| 🔄 | 11 | Medição de CPU; GPU e FPS | 50 | Orçamento no CI do Windows: sessão simulada pelo agente inteiro ≈ 0,07 % de CPU a 600 pacotes/s (orçamento 1 %), custo do ecrã ao vivo não cresce com as voltas; medidor do próprio processo (CPU e RAM; orçamento 100 MB). a app mostra "LapsMate agora: CPU · MB" e avisa se passar do orçamento. Falta: medir FPS e placa gráfica com o jogo no teu PC |
| 🔄 | 12 | Verificação do sistema antes de jogar (gráfica; áudio; volante; telemetria) | 90 | Feito: Windows 11; processador; memória; disco; porta UDP; formato 2026 do jogo; ecrã ao vivo; voz; placa gráfica e codificador (#21); WebView2 (#46); saída de som, microfone, volantes que o Windows conhece e firewall (#65). Falta: testar no teu PC |
| ✅ | 13 | Relatórios de erros e registos leves para o Super Admin | 100 | Registo em memória circular; disco só com erro; relatório sem dados pessoais; Reportar problema na app; a app envia para a cloud (#36); a cloud recebe com limites (#34); o Super Admin lê os relatórios com 2FA (#44). Falta só ligar a cloud no instalador (endereço e chave pública), no primeiro deploy |
| ⬜ | 14 | Clips dos melhores momentos em 720p | 0 | Pro 40 GB; Equipa 100 GB + 10 GB/lugar; Grátis 1 GB sem apagar sozinho (§4.27) |

## 2 · Cloud e painel

| | Passo | O quê | % | Notas / o que falta |
|---|---|---|---|---|
| 🔄 | 1 | Supabase: contas; tabelas; RLS | 70 | Migrações em supabase/migrations (nada criado na cloud): países e zonas (UE-27 + BR; Super Admin com 2FA abre e fecha, a UE inteira; registo imutável), registo com morada obrigatória num país aberto, faturação e subscrições só pelo servidor, equipas (veem só o que se fez enquanto equipa), sessões, voltas, curvas, rádio privado, Storage privado (voltas e clips), relatórios de erro; RLS em todas as tabelas, testada num Postgres local (scripts/test-supabase.sh); 7 revisões de segurança. Falta: criar o projeto Supabase e aplicar; setups da comunidade; idade mínima |
| ✅ | 2 | Envio de voltas para a cloud | 100 | Formato de cada volta (lapfile); ligar o PC à conta com um código (#37, #39, #40, #41, #43); envio das voltas depois de fechadas, com fila no PC sem duplicados e só medidas reais (#48). Por confirmar no primeiro deploy: IP do cliente, criação da sessão da app e 2FA com contas de teste |
| 🔄 | 3 | Painel: mapa do jogo; curvas; microsetores | 85 | Site: As minhas sessões (#47), página de cada sessão (#49), tabela curva a curva (#51) com medidas enviadas pela app (#52), microsetores e volta ideal (#55), mapa da pista com as curvas numeradas (#58). Falta: nomes das pistas confirmados (o Diogo traz a especificação UDP oficial da EA) |
| 🔄 | 4 | Licença do piloto | 40 | Motor (escada Kart → Elite; segurança, ritmo e consistência 0–100; pontos; requisitos) e tabelas. Página "A minha licença" (#67) com valores provisórios. Falta: calcular a partir de resumos validados pelo servidor (incidentes e km de corrida enviados pela app), mínimos por corrida e limite diário; cartão para partilhar |
| ⬜ | 5 | Medir custos por utilizador | 0 |  |
| ✅ | 6 | Histórico por piloto e equipa (há 1 semana / 1 mês / 1 ano) | 100 | Resumos por piloto e da equipa; "O meu progresso" (#59); "A minha equipa" (#66) com a melhor volta, a diferença para o 1.º e a média de cada piloto (#80) |
| 🔄 | 7 | Dados no registo: morada validada sem custos (Photon; ViaCEP no Brasil) | 80 | Número fiscal sem custos (NIF; NIF/NIE/CIF; CPF; CNPJ alfanumérico) e online (VIES; BrasilAPI, sem guardar dados dos sócios); morada (código postal dos 28 países; ViaCEP; Photon) testada com os serviços reais; função de registo no servidor (morada marcada validada sem corrida entre passos; CORS; limites). Falta: o formulário no site; configurar ORIGENS_PERMITIDAS |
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
| 🔄 | 7 | Preferências do piloto com memória (quando falar; detalhe; temas; voz) | 80 | Base no agente; preferências guardadas no PC (#70) e na conta, de PC para PC (#76). Falta: aprender com o uso |
| 🔄 | 8 | Desafios: pistas e curvas com mais margem para melhorar | 80 | Página "Desafios" (#85): em cada pista a distância da melhor volta à ideal e a curva onde mais se perde (sessão mais recente), com o maior espaço para melhorar em destaque. Falta: sugerir os desafios no briefing por voz e programas de treino |
| 🔄 | 9 | Condições: chuva forte/fraca; pista a secar; calor; frio | 20 | Referência por condição feita no agente (§4.17) |
| 🔄 | 10 | Resumo por voz no fim da sessão | 95 | Resumo por voz no fim da sessão (#71, #77) dito com a ElevenLabs nos planos pagos (#88; voz do Windows no grátis ou sem rede). Falta: o Diogo escolher as vozes da ElevenLabs e configurar a chave no servidor |
| 🔄 | 11 | Cansaço e concentração | 70 | Sugestão de pausa quando as últimas 5 voltas ficam bem mais irregulares (#82): tendência robusta, pelo menos 2 voltas fora do ritmo, nunca em corrida nem em duelo, desligável por voz. Falta: sinais por microsetor, travagem e saídas de pista; deteção de "em ritmo" |
| ⬜ | 12 | Duelo com colega curva a curva | 0 | §4.20 |
| ⬜ | 13 | Plano de corrida antes de começar | 0 | §4.24 |
| ⬜ | 14 | Pedais e volante (todas as marcas) | 0 | §4.25 |

## 4 · Venda

| | Passo | O quê | % | Notas / o que falta |
|---|---|---|---|---|
| ⬜ | 1 | Stripe; faturação; Super Admin | 0 | Validação de NIF/IVA (VIES) e CPF/CNPJ; países UE-27 + BR |
| 🔄 | 2 | Site de vendas (4 línguas; claro/escuro; cookies; pixels) | 30 | Esqueleto no main (#33): /pt, /br, /es, /en; CSP com nonce e cabeçalhos de segurança; tema claro/escuro do utilizador; 404 em cada língua; hreflang e canonical. Contas: entrar com link por e-mail (sem palavra-passe), verificação em dois passos, ligar o PC à conta (#39, #41). Falta: domínio; páginas de preços, registo e legais; cookies e pixels; publicar na Vercel |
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
| 🔄 | 1 | Glossário de corrida por país (PT-PT; PT-BR; ES-ES; EN-GB) | 80 | Glossário escrito para PT-PT, PT-BR, ES-ES e EN-GB (docs/localizacao/glossario-corrida.md). Falta: revisão por um nativo de cada país |
| ✅ | 2 | Vozes PT-PT (Gemini; frases gravadas) | 100 | Feito pela outra conta: amostra aprovada pelo Diogo; 670/670 frases PT-PT gravadas (Ogg/Opus), verificadas com Whisper e números; no main (#32). Custo ≈ 1,25 $. Originais guardados no repositório privado drivingai-voz-originais (exceto 46 pedaços perdidos antes). Frase marcada speed.carry.60 ouvida e aprovada pelo Diogo (#62) |
| 🔄 | 3 | Vozes PT-BR (engenheiro brasileiro) | 95 | 670/670 frases PT-BR gravadas (Ogg/Opus) e verificadas com Whisper e números; ativa; amostra ouvida e aprovada pelo Diogo (20/12, #62). Originais guardados no repositório privado drivingai-voz-originais. Falta: revisão por um nativo do Brasil |
| 🔄 | 4 | Vozes ES-ES (engenheiro de Espanha) | 95 | 670/670 frases ES-ES gravadas (Ogg/Opus) e verificadas com Whisper e números; ativa; amostra ouvida e aprovada pelo Diogo (20/12, #62). Originais guardados no repositório privado drivingai-voz-originais. Falta: revisão por um nativo de Espanha |
| 🔄 | 5 | Vozes EN-GB (engenheiro britânico) | 95 | 670/670 frases EN-GB gravadas (Ogg/Opus) e verificadas com Whisper e números; ativa; amostra ouvida e aprovada pelo Diogo (20/12, #62). Originais guardados no repositório privado drivingai-voz-originais. Falta: revisão por um nativo do Reino Unido |
| 🔄 | 6 | Textos da app e do site por língua | 60 | Site escrito nas 4 línguas e revisto pela Conta B (#68). Textos da app do Windows nas 4 línguas em docs/localizacao/textos-app.md. Falta: mecanismo de línguas na app (Conta A), mensagens da verificação do PC (syscheck), revisão por nativos (no beta). App do Windows: escolha de língua e textos da janela nas 4 línguas a partir do documento da Conta B (PR #90, em CI); falta o ecrã ao vivo, as mensagens do motor e o engenheiro a falar ES/EN |
| 🔄 | 7 | Sistema para adicionar línguas novas (registo de línguas; pedidos dos pilotos; Super Admin) | 25 | Feito: registo de línguas (agent/voice/locales.yaml), scripts de geração, verificação e cobertura, tarefa semanal. Falta: "Pedir uma língua" no painel do piloto e Super Admin (§4.32) |

## Histórico (PRs juntados ao `main`, mais recentes primeiro)

- 2026-12-20 · [#88](https://github.com/DiogoMonteiroHN/DrivingAI/pull/88) — Voz da ElevenLabs para o que não é tempo real
- 2026-12-20 · [#87](https://github.com/DiogoMonteiroHN/DrivingAI/pull/87) — EM-CURSO: Conta B marca a tarefa 5 (frase do cansaço)
- 2026-12-20 · [#86](https://github.com/DiogoMonteiroHN/DrivingAI/pull/86) — Textos da app do Windows nas 4 línguas (6.6); pedido à Conta A para as línguas na app
- 2026-12-20 · [#85](https://github.com/DiogoMonteiroHN/DrivingAI/pull/85) — Passo 3.8: página Desafios
- 2026-12-20 · [#84](https://github.com/DiogoMonteiroHN/DrivingAI/pull/84) — Regra da voz: tempo real só com frases gravadas; o resto com a ElevenLabs (decisão do Diogo); tarefas da Conta B
- 2026-12-20 · [#82](https://github.com/DiogoMonteiroHN/DrivingAI/pull/82) — Passo 3.11: cansaço e concentração
- 2026-12-20 · [#83](https://github.com/DiogoMonteiroHN/DrivingAI/pull/83) — EM-CURSO: vídeo ES-ES/EN-GB feito; resumo de sessão continua na sessão das vozes
- 2026-12-20 · [#81](https://github.com/DiogoMonteiroHN/DrivingAI/pull/81) — Progresso: 2.6 feito, 3.7 e 3.10 (20/12, 15:00)
- 2026-12-20 · [#77](https://github.com/DiogoMonteiroHN/DrivingAI/pull/77) — Passo 3.10: o que correu bem no resumo
- 2026-12-20 · [#80](https://github.com/DiogoMonteiroHN/DrivingAI/pull/80) — Passo 2.6: média de cada piloto na equipa
- 2026-12-20 · [#79](https://github.com/DiogoMonteiroHN/DrivingAI/pull/79) — EM-CURSO: frases finais do resumo para a Conta B; singular da licença feito; estado da Conta A
- 2026-12-20 · [#78](https://github.com/DiogoMonteiroHN/DrivingAI/pull/78) — Licença: singular quando falta 1 ponto ou 1 corrida limpa (pedido da Conta B)
- 2026-12-20 · [#76](https://github.com/DiogoMonteiroHN/DrivingAI/pull/76) — Passo 3.7: preferências do piloto na conta
- 2026-12-20 · [#71](https://github.com/DiogoMonteiroHN/DrivingAI/pull/71) — Passo 3.10: resumo por voz no fim da sessão
- 2026-12-20 · [#75](https://github.com/DiogoMonteiroHN/DrivingAI/pull/75) — Progresso: 1.12, 2.4, 2.6, 3.7 e 3.10 (20/12, 14:10)
- 2026-12-20 · [#74](https://github.com/DiogoMonteiroHN/DrivingAI/pull/74) — EM-CURSO: tarefa 2 da Conta B feita (#68)
- 2026-12-20 · [#68](https://github.com/DiogoMonteiroHN/DrivingAI/pull/68) — Rever textos do painel nas 4 línguas (só texto)
- 2026-12-20 · [#73](https://github.com/DiogoMonteiroHN/DrivingAI/pull/73) — Progresso: vozes PT-BR/ES-ES/EN-GB a 95 % (#62); EM-CURSO: estado das tarefas da Conta B e pedidos à Conta A
- 2026-12-20 · [#70](https://github.com/DiogoMonteiroHN/DrivingAI/pull/70) — Passo 3.7: preferências do piloto guardadas no PC
- 2026-12-20 · [#72](https://github.com/DiogoMonteiroHN/DrivingAI/pull/72) — Progresso: vozes PT-BR, ES-ES e EN-GB a 95 %
- 2026-12-20 · [#62](https://github.com/DiogoMonteiroHN/DrivingAI/pull/62) — Vozes: amostras e frases marcadas aprovadas pelo Diogo
- 2026-12-20 · [#65](https://github.com/DiogoMonteiroHN/DrivingAI/pull/65) — Passo 1.12: áudio, volante e firewall
- 2026-12-20 · [#69](https://github.com/DiogoMonteiroHN/DrivingAI/pull/69) — EM-CURSO: pedido à Conta B sobre o PR #68; estado da Conta A
- 2026-12-20 · [#67](https://github.com/DiogoMonteiroHN/DrivingAI/pull/67) — Passo 2.4: página A minha licença
- 2026-12-20 · [#66](https://github.com/DiogoMonteiroHN/DrivingAI/pull/66) — Passo 2.6: comparações da equipa
- 2026-12-20 · [#64](https://github.com/DiogoMonteiroHN/DrivingAI/pull/64) — Coordenação: a Conta A distribui o trabalho; tarefas para a Conta B
- 2026-12-20 · [#63](https://github.com/DiogoMonteiroHN/DrivingAI/pull/63) — Regras para duas contas ao mesmo tempo (DUAS-CONTAS.md, EM-CURSO.md)
- 2026-12-20 · [#60](https://github.com/DiogoMonteiroHN/DrivingAI/pull/60) — ESTADO: originais das vozes guardados no repositório privado
- 2026-12-20 · [#61](https://github.com/DiogoMonteiroHN/DrivingAI/pull/61) — Progresso: mapa da pista (2.3 a 85 %) e O meu progresso (2.6 a 70 %)
- 2026-12-20 · [#58](https://github.com/DiogoMonteiroHN/DrivingAI/pull/58) — Passo 2.3 (parte 5): mapa da pista
- 2026-12-20 · [#59](https://github.com/DiogoMonteiroHN/DrivingAI/pull/59) — Passo 2.6: página O meu progresso
- 2026-12-20 · [#57](https://github.com/DiogoMonteiroHN/DrivingAI/pull/57) — Vozes: PT-BR, ES-ES e EN-GB completas (670 frases cada) e ativas
- 2026-12-20 · [#55](https://github.com/DiogoMonteiroHN/DrivingAI/pull/55) — Passo 2.3 (parte 4): microsetores e volta ideal
- 2026-12-20 · [#56](https://github.com/DiogoMonteiroHN/DrivingAI/pull/56) — Progresso: microsetores e volta ideal (2.3 a 55 %)
- 2026-12-20 · [#52](https://github.com/DiogoMonteiroHN/DrivingAI/pull/52) — Passo 2.3 (parte 3): medidas por curva vão para a cloud
- 2026-12-20 · [#54](https://github.com/DiogoMonteiroHN/DrivingAI/pull/54) — Cabeçalho: Entrar / A minha conta
- 2026-12-20 · [#53](https://github.com/DiogoMonteiroHN/DrivingAI/pull/53) — Progresso e estado (20/12, 04:40)
- 2026-12-20 · [#51](https://github.com/DiogoMonteiroHN/DrivingAI/pull/51) — Passo 2.3 (parte 4): curva a curva no site
- 2026-12-20 · [#48](https://github.com/DiogoMonteiroHN/DrivingAI/pull/48) — Passo 2.2 (parte 4): as voltas vão para a cloud
- 2026-12-20 · [#46](https://github.com/DiogoMonteiroHN/DrivingAI/pull/46) — Passo 12: WebView2 na verificação do PC
