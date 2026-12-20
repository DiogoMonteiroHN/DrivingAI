# Progresso do DrivingAI / LapsMate

> Página gerada por `scripts/progresso.py` a partir de [`docs/artefactos/progresso/progresso.csv`](artefactos/progresso/progresso.csv) e dos PRs juntados ao `main`. Não editar à mão: mudar o CSV e correr o script. As percentagens de cada passo são estimativas de quem o fez.

**13 de 63 passos feitos** · 12 em curso · 38 por fazer · progresso médio **28%** (média simples: todos os passos pesam o mesmo).

`██████░░░░░░░░░░░░░░` 28%

**A seguir na fase 1:** passo 7 — Voz masculina PT-PT (velocidade e volume).

Estado detalhado e como continuar: [`ESTADO.md`](ESTADO.md) · forma de trabalhar: [`COMO-TRABALHAMOS.md`](COMO-TRABALHAMOS.md) · alterações por parte do produto: [`CHANGELOG.md`](../CHANGELOG.md).

## Por fase

| Fase | Feitos | Progresso |
|---|---|---|
| 0 · Planeamento | 6/6 | `██████████` 100% |
| 1 · Agente F1 25 (Windows) | 7/14 | `███████░░░` 69% |
| 2 · Cloud e painel | 0/8 | `██░░░░░░░░` 17% |
| 3 · Engenheiro com IA | 0/14 | `░░░░░░░░░░` 5% |
| 4 · Venda | 0/10 | `░░░░░░░░░░` 0% |
| 5 · Mais jogos | 0/4 | `░░░░░░░░░░` 0% |
| 6 · Línguas e vozes | 0/7 | `░░░░░░░░░░` 2% |

## Em curso

- 🔄 **Voz masculina PT-PT (velocidade e volume)** (40%) — Frases do engenheiro → pedaços gravados; junta com pausas; velocidade 0,8–1,5× e volume; falta um pedaço → frase toda em voz gerada e registo do que falta. Falta: tocar o som no Windows; voz gerada na hora (Piper); gravar os pedaços em falta; testar no teu PC
- 🔄 **Botão do volante para falar** (60%) — Botão lido (UDP Action); engenheiro cala-se e repete (testado com sessões simuladas); falta gravar a pergunta no microfone e responder (com o passo 7) e testar no teu PC
- 🔄 **App Tauri mínima** (50%) — Janela (estado; voz; botão; verificação; ecrã ao vivo) + bandeja; fechar esconde; instalador NSIS no GitHub Actions. Falta: modos de condução; atualizações com aviso e nunca durante o jogo; som da voz; instalar e testar no teu PC
- 🔄 **Verificação do sistema antes de jogar (gráfica; áudio; volante; telemetria)** (70%) — Feito: Windows 11; processador (núcleos físicos); memória; disco; porta UDP livre; se o jogo envia dados e no formato 2026; porta do ecrã; voz; placa gráfica, memória de vídeo e codificador (NVENC/AMF/Quick Sync) com a regra do PC fraco; na app: saída de som e voz. Falta: microfone; volante; firewall; ligação à cloud (fase 2); confirmar no jogo os nomes do menu de telemetria; testar no teu PC
- 🔄 **Relatórios de erros e registos leves para o Super Admin** (40%) — Registo em memória circular (10 min; 200 KB); disco só com erro (1 MB × 3); modo diagnóstico; relatório sem dados pessoais com id anónimo; encravou → guardado. Falta: envio para a cloud e Super Admin (fase 2); botão Reportar problema na app
- 🔄 **Supabase: contas; tabelas; RLS** (50%) — Migrações em supabase/migrations: países e zonas (UE-27 + BR abertos), registo com perfil e morada obrigatória (só país aberto), faturação e subscrições só pelo servidor, equipas (veem só o que se fez enquanto equipa), sessões, voltas, curvas, rádio privado, pedidos de línguas, relatórios de erro; RLS em todas as tabelas, testada num Postgres local; validação de NIF, NIF-ES, CPF e CNPJ. Storage privado (voltas por piloto e sessão; colegas leem só as voltas da equipa; clips só do próprio). Falta: licença, setups da comunidade, idade mínima, criar o projeto Supabase e aplicar
- 🔄 **Envio de voltas para a cloud** (20%) — Formato do ficheiro de cada volta pronto (crate lapfile: amostras em colunas, quantizadas, zstd; uma volta ≈ dezenas de KB; leitura com limites contra ficheiros estragados). Falta: login na app; envio depois da sessão com velocidade adaptada à ligação; estado do envio na página
- 🔄 **Dados no registo: morada validada sem custos (Photon; ViaCEP no Brasil)** (65%) — Validação do número fiscal sem custos (NIF; NIF/NIE/CIF; CPF; CNPJ incluindo o alfanumérico); morada: formato do código postal dos 28 países abertos, CEP pela ViaCEP (preenche rua, bairro, cidade e estado) e confirmação pelo Photon na UE — testado com os serviços reais. empresas confirmadas no VIES (IVA na UE) e na BrasilAPI (CNPJ ativo), sem guardar dados dos sócios. Falta: a função de registo no servidor; o formulário no site
- 🔄 **Preferências do piloto com memória (quando falar; detalhe; temas; voz)** (45%) — Base no agente feita (incl. falar nas curvas); falta guardar no perfil e aprender com o uso
- 🔄 **Condições: chuva forte/fraca; pista a secar; calor; frio** (20%) — Referência por condição feita no agente (§4.17)
- 🔄 **Glossário de corrida por país (PT-PT; PT-BR; ES-ES; EN-GB)** (10%) — Sessão das vozes a escrever (§4.31)
- 🔄 **Vozes PT-PT (Gemini; frases gravadas)** (5%) — Amostra de 15 frases para o Diogo ouvir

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
| 🔄 | 7 | Voz masculina PT-PT (velocidade e volume) | 40 | Frases do engenheiro → pedaços gravados; junta com pausas; velocidade 0,8–1,5× e volume; falta um pedaço → frase toda em voz gerada e registo do que falta. Falta: tocar o som no Windows; voz gerada na hora (Piper); gravar os pedaços em falta; testar no teu PC |
| 🔄 | 8 | Botão do volante para falar | 60 | Botão lido (UDP Action); engenheiro cala-se e repete (testado com sessões simuladas); falta gravar a pergunta no microfone e responder (com o passo 7) e testar no teu PC |
| ✅ | 9 | Ecrã ao vivo no localhost (sem GPU) | 100 | No main (#13); falta só o teste no PC com o jogo real (decidido para o fim) |
| 🔄 | 10 | App Tauri mínima | 50 | Janela (estado; voz; botão; verificação; ecrã ao vivo) + bandeja; fechar esconde; instalador NSIS no GitHub Actions. Falta: modos de condução; atualizações com aviso e nunca durante o jogo; som da voz; instalar e testar no teu PC |
| ⬜ | 11 | Medição de CPU; GPU e FPS | 0 | Testar no teu PC |
| 🔄 | 12 | Verificação do sistema antes de jogar (gráfica; áudio; volante; telemetria) | 70 | Feito: Windows 11; processador (núcleos físicos); memória; disco; porta UDP livre; se o jogo envia dados e no formato 2026; porta do ecrã; voz; placa gráfica, memória de vídeo e codificador (NVENC/AMF/Quick Sync) com a regra do PC fraco; na app: saída de som e voz. Falta: microfone; volante; firewall; ligação à cloud (fase 2); confirmar no jogo os nomes do menu de telemetria; testar no teu PC |
| 🔄 | 13 | Relatórios de erros e registos leves para o Super Admin | 40 | Registo em memória circular (10 min; 200 KB); disco só com erro (1 MB × 3); modo diagnóstico; relatório sem dados pessoais com id anónimo; encravou → guardado. Falta: envio para a cloud e Super Admin (fase 2); botão Reportar problema na app |
| ⬜ | 14 | Clips dos melhores momentos em 720p | 0 | Pro 40 GB; Equipa 100 GB + 10 GB/lugar; Grátis 1 GB sem apagar sozinho (§4.27) |

## 2 · Cloud e painel

| | Passo | O quê | % | Notas / o que falta |
|---|---|---|---|---|
| 🔄 | 1 | Supabase: contas; tabelas; RLS | 50 | Migrações em supabase/migrations: países e zonas (UE-27 + BR abertos), registo com perfil e morada obrigatória (só país aberto), faturação e subscrições só pelo servidor, equipas (veem só o que se fez enquanto equipa), sessões, voltas, curvas, rádio privado, pedidos de línguas, relatórios de erro; RLS em todas as tabelas, testada num Postgres local; validação de NIF, NIF-ES, CPF e CNPJ. Storage privado (voltas por piloto e sessão; colegas leem só as voltas da equipa; clips só do próprio). Falta: licença, setups da comunidade, idade mínima, criar o projeto Supabase e aplicar |
| 🔄 | 2 | Envio de voltas para a cloud | 20 | Formato do ficheiro de cada volta pronto (crate lapfile: amostras em colunas, quantizadas, zstd; uma volta ≈ dezenas de KB; leitura com limites contra ficheiros estragados). Falta: login na app; envio depois da sessão com velocidade adaptada à ligação; estado do envio na página |
| ⬜ | 3 | Painel: mapa do jogo; curvas; microsetores | 0 |  |
| ⬜ | 4 | Licença do piloto | 0 |  |
| ⬜ | 5 | Medir custos por utilizador | 0 |  |
| ⬜ | 6 | Histórico por piloto e equipa (há 1 semana / 1 mês / 1 ano) | 0 | Comparar com há 1 semana / 1 mês / 1 ano; por condição |
| 🔄 | 7 | Dados no registo: morada validada sem custos (Photon; ViaCEP no Brasil) | 65 | Validação do número fiscal sem custos (NIF; NIF/NIE/CIF; CPF; CNPJ incluindo o alfanumérico); morada: formato do código postal dos 28 países abertos, CEP pela ViaCEP (preenche rua, bairro, cidade e estado) e confirmação pelo Photon na UE — testado com os serviços reais. empresas confirmadas no VIES (IVA na UE) e na BrasilAPI (CNPJ ativo), sem guardar dados dos sócios. Falta: a função de registo no servidor; o formulário no site |
| ⬜ | 8 | Biblioteca da comunidade: setups e voltas por carro; pista; chuva; temperatura | 0 | Decidido (§4.12) |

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
| ⬜ | 2 | Site de vendas (4 línguas; claro/escuro; cookies; pixels) | 0 |  |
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
| 🔄 | 1 | Glossário de corrida por país (PT-PT; PT-BR; ES-ES; EN-GB) | 10 | Sessão das vozes a escrever (§4.31) |
| 🔄 | 2 | Vozes PT-PT (Gemini; frases gravadas) | 5 | Amostra de 15 frases para o Diogo ouvir |
| ⬜ | 3 | Vozes PT-BR (engenheiro brasileiro) | 0 | Depois da amostra PT-PT; carregar MuAPI |
| ⬜ | 4 | Vozes ES-ES (engenheiro de Espanha) | 0 | Carregar MuAPI |
| ⬜ | 5 | Vozes EN-GB (engenheiro britânico) | 0 | Carregar MuAPI |
| ⬜ | 6 | Textos da app e do site por língua | 0 | 4 línguas; escritos de raiz por país |
| ⬜ | 7 | Sistema para adicionar línguas novas (registo de línguas; pedidos dos pilotos; Super Admin) | 0 | §4.32 — inclui "Pedir uma língua" no painel do piloto |

## Histórico (PRs juntados ao `main`, mais recentes primeiro)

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
- 2026-12-19 · [#3](https://github.com/DiogoMonteiroHN/DrivingAI/pull/3) — Passo 3: gravar e reproduzir sessões
- 2026-12-19 · [#2](https://github.com/DiogoMonteiroHN/DrivingAI/pull/2) — Passo 2: leitor da telemetria do F1 25 (2026 Season Pack)
- 2026-12-19 · [#1](https://github.com/DiogoMonteiroHN/DrivingAI/pull/1) — Passo 1: esqueleto do repositório
