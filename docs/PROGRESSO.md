# Progresso do DrivingAI / LapsMate

> Página gerada por `scripts/progresso.py` a partir de [`docs/artefactos/progresso/progresso.csv`](artefactos/progresso/progresso.csv) e dos PRs juntados ao `main`. Não editar à mão: mudar o CSV e correr o script. As percentagens de cada passo são estimativas de quem o fez.

**14 de 63 passos feitos** · 20 em curso · 29 por fazer · progresso médio **39%** (média simples: todos os passos pesam o mesmo).

`████████░░░░░░░░░░░░` 39%

**A seguir na fase 1:** passo 7 — Voz masculina PT-PT (velocidade e volume).

Estado detalhado e como continuar: [`ESTADO.md`](ESTADO.md) · forma de trabalhar: [`COMO-TRABALHAMOS.md`](COMO-TRABALHAMOS.md) · alterações por parte do produto: [`CHANGELOG.md`](../CHANGELOG.md).

## Por fase

| Fase | Feitos | Progresso |
|---|---|---|
| 0 · Planeamento | 6/6 | `██████████` 100% |
| 1 · Agente F1 25 (Windows) | 7/14 | `████████░░` 81% |
| 2 · Cloud e painel | 0/8 | `████░░░░░░` 40% |
| 3 · Engenheiro com IA | 0/14 | `░░░░░░░░░░` 5% |
| 4 · Venda | 0/10 | `░░░░░░░░░░` 3% |
| 5 · Mais jogos | 0/4 | `░░░░░░░░░░` 0% |
| 6 · Línguas e vozes | 1/7 | `████░░░░░░` 44% |

## Em curso

- 🔄 **Voz masculina PT-PT (velocidade e volume)** (85%) — Frases do engenheiro → pedaços gravados; junta com pausas; velocidade 0,8–1,5× e volume; toca o som na app; lê Ogg/Opus. Biblioteca PT-PT completa e ativa no main (670/670, #32). As outras línguas estão a ser gravadas pela outra conta (ver passos 6.3–6.5). Falta: pôr a biblioteca no instalador; testar no teu PC
- 🔄 **Botão do volante para falar** (60%) — Botão lido (UDP Action); engenheiro cala-se e repete (testado com sessões simuladas); falta gravar a pergunta no microfone e responder (com o passo 7) e testar no teu PC
- 🔄 **App Tauri mínima** (75%) — Janela (estado; modo de condução automático pela sessão ou à escolha; voz; botão; verificação; ecrã ao vivo; Reportar problema; CPU/RAM do LapsMate, média de 5 min) + bandeja; fechar esconde; uma só cópia aberta; instalador NSIS no GitHub Actions. Em revisão: cartão Conta LapsMate (ligar com um código). Falta: atualizações a sério (servidor e chave de assinatura); instalar e testar no teu PC
- 🔄 **Medição de CPU; GPU e FPS** (50%) — Orçamento no CI do Windows: sessão simulada pelo agente inteiro ≈ 0,07 % de CPU a 600 pacotes/s (orçamento 1 %), custo do ecrã ao vivo não cresce com as voltas; medidor do próprio processo (CPU e RAM; orçamento 100 MB). a app mostra "LapsMate agora: CPU · MB" e avisa se passar do orçamento. Falta: medir FPS e placa gráfica com o jogo no teu PC
- 🔄 **Verificação do sistema antes de jogar (gráfica; áudio; volante; telemetria)** (70%) — Feito: Windows 11; processador (núcleos físicos); memória; disco; porta UDP livre; se o jogo envia dados e no formato 2026; porta do ecrã; voz; placa gráfica, memória de vídeo e codificador (NVENC/AMF/Quick Sync) com a regra do PC fraco; na app: saída de som e voz. Falta: microfone; volante; firewall; ligação à cloud (fase 2); confirmar no jogo os nomes do menu de telemetria; testar no teu PC
- 🔄 **Relatórios de erros e registos leves para o Super Admin** (90%) — Registo em memória circular (10 min; 200 KB); disco só com erro (1 MB × 3); modo diagnóstico; relatório sem dados pessoais (e-mails, nomes nas pastas, PCs de rede, IPs públicos) com id anónimo; encravou → guardado; Reportar problema na app. A app envia para a cloud (só HTTPS; recusa definitiva apaga; nunca repete para sempre) e a cloud recebe (limites por PC, IP e totais; só o Super Admin com 2FA lê; apagados aos 90 dias). Falta: ecrã no Super Admin; ligar a cloud no instalador (endereço e chave pública)
- 🔄 **Supabase: contas; tabelas; RLS** (70%) — Migrações em supabase/migrations (nada criado na cloud): países e zonas (UE-27 + BR; Super Admin com 2FA abre e fecha, a UE inteira; registo imutável), registo com morada obrigatória num país aberto, faturação e subscrições só pelo servidor, equipas (veem só o que se fez enquanto equipa), sessões, voltas, curvas, rádio privado, Storage privado (voltas e clips), relatórios de erro; RLS em todas as tabelas, testada num Postgres local (scripts/test-supabase.sh); 7 revisões de segurança. Falta: criar o projeto Supabase e aplicar; setups da comunidade; idade mínima
- 🔄 **Envio de voltas para a cloud** (70%) — Formato do ficheiro de cada volta (lapfile; ≈ 330 KB por volta). Ligar o PC à conta com um código, como numa TV: servidor (#37) e site — entrar com link por e-mail, 2FA, /ligar com aviso contra enganos (#39, #41) — no main; app (cartão Conta LapsMate, sessão no Gestor de Credenciais do Windows) à espera do CI (#40). Envio das voltas em revisão: cada volta fechada vai para uma fila no PC e segue para a cloud a cada 2 min, sem duplicados. Página Os meus PCs com Desligar em revisão. Falta: estado do envio na página; nomes das pistas e carros (confirmados); confirmar no 1.º deploy o IP do cliente e a criação da sessão
- 🔄 **Licença do piloto** (30%) — Motor (escada Kart → Elite; segurança, ritmo e consistência 0–100; pontos; requisitos) e tabelas (privada por defeito; só o servidor escreve). Números são proposta. Falta: calcular a partir de resumos validados pelo servidor (não dos dados da app), mínimos por corrida e limite diário; página A minha licença; cartão para partilhar
- 🔄 **Histórico por piloto e equipa (há 1 semana / 1 mês / 1 ano)** (40%) — Resumos por piloto (pista, carro, condição; semana/mês/ano em UTC; melhor volta, voltas, consistência), recalculados pelo servidor e quando se apagam voltas; resumo da equipa na hora a partir dos membros atuais e só do que fizeram enquanto equipa. Falta: o painel com as comparações
- 🔄 **Dados no registo: morada validada sem custos (Photon; ViaCEP no Brasil)** (80%) — Número fiscal sem custos (NIF; NIF/NIE/CIF; CPF; CNPJ alfanumérico) e online (VIES; BrasilAPI, sem guardar dados dos sócios); morada (código postal dos 28 países; ViaCEP; Photon) testada com os serviços reais; função de registo no servidor (morada marcada validada sem corrida entre passos; CORS; limites). Falta: o formulário no site; configurar ORIGENS_PERMITIDAS
- 🔄 **Biblioteca da comunidade: setups e voltas por carro; pista; chuva; temperatura** (30%) — Tabelas da biblioteca: setups partilhados (jogo, carro, pista, condição, temperatura, tipo, tempo), avaliações 1–5 (privadas; média pública; nunca ao próprio), cópias contadas uma vez, voltas abertas para estudar curva a curva (o piloto escolhe). Falta: páginas no site; validar setups pelas regras; ficheiros .sto/.json
- 🔄 **Preferências do piloto com memória (quando falar; detalhe; temas; voz)** (45%) — Base no agente feita (incl. falar nas curvas); falta guardar no perfil e aprender com o uso
- 🔄 **Condições: chuva forte/fraca; pista a secar; calor; frio** (20%) — Referência por condição feita no agente (§4.17)
- 🔄 **Site de vendas (4 línguas; claro/escuro; cookies; pixels)** (30%) — Esqueleto no main (#33): /pt, /br, /es, /en; CSP com nonce e cabeçalhos de segurança; tema claro/escuro do utilizador; 404 em cada língua; hreflang e canonical. Contas: entrar com link por e-mail (sem palavra-passe), verificação em dois passos, ligar o PC à conta (#39, #41). Falta: domínio; páginas de preços, registo e legais; cookies e pixels; publicar na Vercel
- 🔄 **Glossário de corrida por país (PT-PT; PT-BR; ES-ES; EN-GB)** (40%) — Feito pela outra conta: glossário de corrida por país em docs/localizacao/glossario-corrida.md (PT-PT, PT-BR, ES-ES, EN-GB). Continua na outra conta
- 🔄 **Vozes PT-BR (engenheiro brasileiro)** (5%) — A ser feito pela outra conta (branch passo/voz-biblioteca): catálogo PT-BR pronto, gravação por começar
- 🔄 **Vozes ES-ES (engenheiro de Espanha)** (35%) — A ser feito pela outra conta (branch passo/voz-biblioteca): 250/670 frases ES-ES gravadas
- 🔄 **Vozes EN-GB (engenheiro britânico)** (95%) — A ser feito pela outra conta (branch passo/voz-biblioteca): 662/670 frases EN-GB gravadas; 8 por repetir
- 🔄 **Textos da app e do site por língua** (30%) — Site já escrito de raiz nas 4 línguas (início, entrar, ligar o PC, 2FA, Os meus PCs, sessões). Línguas e vozes estão com a outra conta: os textos da app (Windows) por língua ficam com ela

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
| 🔄 | 7 | Voz masculina PT-PT (velocidade e volume) | 85 | Frases do engenheiro → pedaços gravados; junta com pausas; velocidade 0,8–1,5× e volume; toca o som na app; lê Ogg/Opus. Biblioteca PT-PT completa e ativa no main (670/670, #32). As outras línguas estão a ser gravadas pela outra conta (ver passos 6.3–6.5). Falta: pôr a biblioteca no instalador; testar no teu PC |
| 🔄 | 8 | Botão do volante para falar | 60 | Botão lido (UDP Action); engenheiro cala-se e repete (testado com sessões simuladas); falta gravar a pergunta no microfone e responder (com o passo 7) e testar no teu PC |
| ✅ | 9 | Ecrã ao vivo no localhost (sem GPU) | 100 | No main (#13); falta só o teste no PC com o jogo real (decidido para o fim) |
| 🔄 | 10 | App Tauri mínima | 75 | Janela (estado; modo de condução automático pela sessão ou à escolha; voz; botão; verificação; ecrã ao vivo; Reportar problema; CPU/RAM do LapsMate, média de 5 min) + bandeja; fechar esconde; uma só cópia aberta; instalador NSIS no GitHub Actions. Em revisão: cartão Conta LapsMate (ligar com um código). Falta: atualizações a sério (servidor e chave de assinatura); instalar e testar no teu PC |
| 🔄 | 11 | Medição de CPU; GPU e FPS | 50 | Orçamento no CI do Windows: sessão simulada pelo agente inteiro ≈ 0,07 % de CPU a 600 pacotes/s (orçamento 1 %), custo do ecrã ao vivo não cresce com as voltas; medidor do próprio processo (CPU e RAM; orçamento 100 MB). a app mostra "LapsMate agora: CPU · MB" e avisa se passar do orçamento. Falta: medir FPS e placa gráfica com o jogo no teu PC |
| 🔄 | 12 | Verificação do sistema antes de jogar (gráfica; áudio; volante; telemetria) | 70 | Feito: Windows 11; processador (núcleos físicos); memória; disco; porta UDP livre; se o jogo envia dados e no formato 2026; porta do ecrã; voz; placa gráfica, memória de vídeo e codificador (NVENC/AMF/Quick Sync) com a regra do PC fraco; na app: saída de som e voz. Falta: microfone; volante; firewall; ligação à cloud (fase 2); confirmar no jogo os nomes do menu de telemetria; testar no teu PC |
| 🔄 | 13 | Relatórios de erros e registos leves para o Super Admin | 90 | Registo em memória circular (10 min; 200 KB); disco só com erro (1 MB × 3); modo diagnóstico; relatório sem dados pessoais (e-mails, nomes nas pastas, PCs de rede, IPs públicos) com id anónimo; encravou → guardado; Reportar problema na app. A app envia para a cloud (só HTTPS; recusa definitiva apaga; nunca repete para sempre) e a cloud recebe (limites por PC, IP e totais; só o Super Admin com 2FA lê; apagados aos 90 dias). Falta: ecrã no Super Admin; ligar a cloud no instalador (endereço e chave pública) |
| ⬜ | 14 | Clips dos melhores momentos em 720p | 0 | Pro 40 GB; Equipa 100 GB + 10 GB/lugar; Grátis 1 GB sem apagar sozinho (§4.27) |

## 2 · Cloud e painel

| | Passo | O quê | % | Notas / o que falta |
|---|---|---|---|---|
| 🔄 | 1 | Supabase: contas; tabelas; RLS | 70 | Migrações em supabase/migrations (nada criado na cloud): países e zonas (UE-27 + BR; Super Admin com 2FA abre e fecha, a UE inteira; registo imutável), registo com morada obrigatória num país aberto, faturação e subscrições só pelo servidor, equipas (veem só o que se fez enquanto equipa), sessões, voltas, curvas, rádio privado, Storage privado (voltas e clips), relatórios de erro; RLS em todas as tabelas, testada num Postgres local (scripts/test-supabase.sh); 7 revisões de segurança. Falta: criar o projeto Supabase e aplicar; setups da comunidade; idade mínima |
| 🔄 | 2 | Envio de voltas para a cloud | 70 | Formato do ficheiro de cada volta (lapfile; ≈ 330 KB por volta). Ligar o PC à conta com um código, como numa TV: servidor (#37) e site — entrar com link por e-mail, 2FA, /ligar com aviso contra enganos (#39, #41) — no main; app (cartão Conta LapsMate, sessão no Gestor de Credenciais do Windows) à espera do CI (#40). Envio das voltas em revisão: cada volta fechada vai para uma fila no PC e segue para a cloud a cada 2 min, sem duplicados. Página Os meus PCs com Desligar em revisão. Falta: estado do envio na página; nomes das pistas e carros (confirmados); confirmar no 1.º deploy o IP do cliente e a criação da sessão |
| ⬜ | 3 | Painel: mapa do jogo; curvas; microsetores | 0 |  |
| 🔄 | 4 | Licença do piloto | 30 | Motor (escada Kart → Elite; segurança, ritmo e consistência 0–100; pontos; requisitos) e tabelas (privada por defeito; só o servidor escreve). Números são proposta. Falta: calcular a partir de resumos validados pelo servidor (não dos dados da app), mínimos por corrida e limite diário; página A minha licença; cartão para partilhar |
| ⬜ | 5 | Medir custos por utilizador | 0 |  |
| 🔄 | 6 | Histórico por piloto e equipa (há 1 semana / 1 mês / 1 ano) | 40 | Resumos por piloto (pista, carro, condição; semana/mês/ano em UTC; melhor volta, voltas, consistência), recalculados pelo servidor e quando se apagam voltas; resumo da equipa na hora a partir dos membros atuais e só do que fizeram enquanto equipa. Falta: o painel com as comparações |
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
| 🔄 | 7 | Preferências do piloto com memória (quando falar; detalhe; temas; voz) | 45 | Base no agente feita (incl. falar nas curvas); falta guardar no perfil e aprender com o uso |
| ⬜ | 8 | Desafios: pistas e curvas com mais margem para melhorar | 0 |  |
| 🔄 | 9 | Condições: chuva forte/fraca; pista a secar; calor; frio | 20 | Referência por condição feita no agente (§4.17) |
| ⬜ | 10 | Resumo por voz no fim da sessão | 0 | §4.18 |
| ⬜ | 11 | Cansaço e concentração | 0 | §4.19 |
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
| 🔄 | 1 | Glossário de corrida por país (PT-PT; PT-BR; ES-ES; EN-GB) | 40 | Feito pela outra conta: glossário de corrida por país em docs/localizacao/glossario-corrida.md (PT-PT, PT-BR, ES-ES, EN-GB). Continua na outra conta |
| ✅ | 2 | Vozes PT-PT (Gemini; frases gravadas) | 100 | Feito pela outra conta: amostra aprovada pelo Diogo; 670/670 frases PT-PT gravadas (Ogg/Opus), verificadas com Whisper e números; no main (#32). Custo ≈ 1,25 $ |
| 🔄 | 3 | Vozes PT-BR (engenheiro brasileiro) | 5 | A ser feito pela outra conta (branch passo/voz-biblioteca): catálogo PT-BR pronto, gravação por começar |
| 🔄 | 4 | Vozes ES-ES (engenheiro de Espanha) | 35 | A ser feito pela outra conta (branch passo/voz-biblioteca): 250/670 frases ES-ES gravadas |
| 🔄 | 5 | Vozes EN-GB (engenheiro britânico) | 95 | A ser feito pela outra conta (branch passo/voz-biblioteca): 662/670 frases EN-GB gravadas; 8 por repetir |
| 🔄 | 6 | Textos da app e do site por língua | 30 | Site já escrito de raiz nas 4 línguas (início, entrar, ligar o PC, 2FA, Os meus PCs, sessões). Línguas e vozes estão com a outra conta: os textos da app (Windows) por língua ficam com ela |
| ⬜ | 7 | Sistema para adicionar línguas novas (registo de línguas; pedidos dos pilotos; Super Admin) | 0 | §4.32 — inclui "Pedir uma língua" no painel do piloto |

## Histórico (PRs juntados ao `main`, mais recentes primeiro)

- 2026-12-20 · [#44](https://github.com/DiogoMonteiroHN/DrivingAI/pull/44) — Passo 13: Super Admin lê os relatórios de erro
- 2026-12-20 · [#43](https://github.com/DiogoMonteiroHN/DrivingAI/pull/43) — Passo 2.2: Os meus PCs (lista com Desligar)
- 2026-12-20 · [#42](https://github.com/DiogoMonteiroHN/DrivingAI/pull/42) — Progresso e estado (20/12, 02:45)
- 2026-12-20 · [#41](https://github.com/DiogoMonteiroHN/DrivingAI/pull/41) — Passo 2.2 (parte 2b): verificação em dois passos no site
- 2026-12-20 · [#39](https://github.com/DiogoMonteiroHN/DrivingAI/pull/39) — Passo 2.2 (parte 2): entrar no site e ligar o PC à conta (site)
- 2026-12-20 · [#38](https://github.com/DiogoMonteiroHN/DrivingAI/pull/38) — Progresso e estado (20/12, madrugada)
- 2026-12-20 · [#36](https://github.com/DiogoMonteiroHN/DrivingAI/pull/36) — Passo 13 (parte 4): a app envia os relatórios de erro para a cloud
- 2026-12-20 · [#32](https://github.com/DiogoMonteiroHN/DrivingAI/pull/32) — Vozes: biblioteca PT-PT completa (670 frases) e ativa, scripts com limite de custo
- 2026-12-20 · [#37](https://github.com/DiogoMonteiroHN/DrivingAI/pull/37) — Passo 2.2 (parte 1): ligar a app à conta com um código (servidor)
- 2026-12-20 · [#34](https://github.com/DiogoMonteiroHN/DrivingAI/pull/34) — Passo 13 (parte 3): relatórios de erro na cloud
- 2026-12-20 · [#31](https://github.com/DiogoMonteiroHN/DrivingAI/pull/31) — Passo 11 (parte 2): a app mostra quanto o LapsMate gasta (CPU/RAM)
- 2026-12-20 · [#35](https://github.com/DiogoMonteiroHN/DrivingAI/pull/35) — Progresso e estado do projeto (20/12)
- 2026-12-20 · [#33](https://github.com/DiogoMonteiroHN/DrivingAI/pull/33) — Passo 2.3: esqueleto do site (4 línguas, CSP com nonce, tema)
- 2026-12-20 · [#20](https://github.com/DiogoMonteiroHN/DrivingAI/pull/20) — Passo 7 (partes 3–4): voz na app com Opus + Passo 10 (parte 2): modos de condução + Reportar problema
- 2026-12-20 · [#30](https://github.com/DiogoMonteiroHN/DrivingAI/pull/30) — Passo 2.8 (parte 1): biblioteca da comunidade
- 2026-12-20 · [#29](https://github.com/DiogoMonteiroHN/DrivingAI/pull/29) — Super Admin → Países: abrir e fechar países e zonas (com 2FA)
- 2026-12-20 · [#24](https://github.com/DiogoMonteiroHN/DrivingAI/pull/24) — Passo 2.2 (parte 1): ficheiro de cada volta para a cloud (lapfile)
- 2026-12-20 · [#28](https://github.com/DiogoMonteiroHN/DrivingAI/pull/28) — Passo 2.6 (parte 1): histórico por piloto e por equipa
- 2026-12-20 · [#27](https://github.com/DiogoMonteiroHN/DrivingAI/pull/27) — Passo 2.4 (parte 1): licença do piloto — motor e tabelas
- 2026-12-20 · [#22](https://github.com/DiogoMonteiroHN/DrivingAI/pull/22) — Passo 11 (parte 1): orçamento de CPU e RAM do agente no CI
- 2026-12-20 · [#26](https://github.com/DiogoMonteiroHN/DrivingAI/pull/26) — Registo do piloto: função no servidor (morada validada sem corrida, CORS, limites)
- 2026-12-20 · [#25](https://github.com/DiogoMonteiroHN/DrivingAI/pull/25) — Passo 2.7: morada e número fiscal validados sem custos (ViaCEP, Photon, VIES, BrasilAPI)
- 2026-12-20 · [#23](https://github.com/DiogoMonteiroHN/DrivingAI/pull/23) — Passo 2.1: esquema Supabase com RLS e Storage testados + validação fiscal
- 2026-12-20 · [#21](https://github.com/DiogoMonteiroHN/DrivingAI/pull/21) — Passo 12 (parte 2): placa gráfica e codificador de vídeo na verificação do PC
- 2026-12-19 · [#19](https://github.com/DiogoMonteiroHN/DrivingAI/pull/19) — Passo 10 (parte 1): app LapsMate + Passo 7 (parte 2): tocar a voz + regra das atualizações
- 2026-12-19 · [#18](https://github.com/DiogoMonteiroHN/DrivingAI/pull/18) — Passo 12 (parte 1): verificação do sistema antes de jogar
- 2026-12-19 · [#17](https://github.com/DiogoMonteiroHN/DrivingAI/pull/17) — Passo 7 (parte 1): voz com pedaços gravados + Passo 13 (parte 1): registos e relatórios de erro
- 2026-12-19 · [#16](https://github.com/DiogoMonteiroHN/DrivingAI/pull/16) — Passo 8 (parte 1): botão do volante para falar
- 2026-12-19 · [#15](https://github.com/DiogoMonteiroHN/DrivingAI/pull/15) — Página de progresso no GitHub (substitui o artefacto)
- 2026-12-19 · [#14](https://github.com/DiogoMonteiroHN/DrivingAI/pull/14) — Forma de trabalhar: merge automático no main
- 2026-12-19 · [#13](https://github.com/DiogoMonteiroHN/DrivingAI/pull/13) — Passo 9: ecrã ao vivo no browser + duas contas Claude
- 2026-12-19 · [#12](https://github.com/DiogoMonteiroHN/DrivingAI/pull/12) — Estado do projeto e cópias dos artefactos
- 2026-12-19 · [#11](https://github.com/DiogoMonteiroHN/DrivingAI/pull/11) — Passo 6: árbitro de mensagens (uma só voz) + decisões do plano
- 2026-12-19 · [#10](https://github.com/DiogoMonteiroHN/DrivingAI/pull/10) — Passo 5: motor de regras por curva, treinador ao vivo e preferências do piloto
- 2026-12-19 · [#9](https://github.com/DiogoMonteiroHN/DrivingAI/pull/9) — Marca LapsMate: brand book, cores claro/escuro e histórico
- 2026-12-19 · [#8](https://github.com/DiogoMonteiroHN/DrivingAI/pull/8) — Passo 4: voltas, microsetores e volta ideal
- 2026-12-19 · [#7](https://github.com/DiogoMonteiroHN/DrivingAI/pull/7) — branch passo/nome-repositorio-fica
- 2026-12-19 · [#6](https://github.com/DiogoMonteiroHN/DrivingAI/pull/6) — branch passo/nome-e-logo-lapsmate
- 2026-12-19 · [#5](https://github.com/DiogoMonteiroHN/DrivingAI/pull/5) — Plano: mudança, velocidade e energia por curva
- 2026-12-19 · [#4](https://github.com/DiogoMonteiroHN/DrivingAI/pull/4) — Plano: transcrição de rádio e debrief na cloud
