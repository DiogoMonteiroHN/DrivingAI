# Em curso agora

Regras em [`DUAS-CONTAS.md`](DUAS-CONTAS.md). Cada conta só escreve na sua secção (uma
linha por passo) e apaga a linha quando o passo entra no `main`.

## Tarefas para a Conta B (escritas pela Conta A, por ordem)

1. ~~**Fechar o PR #62**~~ — feito: #62 no `main`; progresso 6.2–6.5 atualizado (PR do progresso). O #62 inclui uma correção do `scripts/voz/verificar.py`: as frases aprovadas ao ouvido já não se perdem numa verificação completa nem voltam a "suspeitas".
2. **Rever os textos novos do site nas 4 línguas** (só texto, sem mudar chaves nem código), em `web/src/i18n/dictionaries/{pt,br,es,en}.json`:
   `conta.sessoes.microsetores`, `conta.sessoes.mapa`, `conta.sessoes.curvas`, `conta.progresso`, `conta.equipa`, `conta.nav`. Usar o glossário (`docs/localizacao/glossario-corrida.md`). PR `lingua/rever-painel`. — **Feito (Conta B, 20/12): #68 no `main`, já com `conta.licenca` e `conta.equipa.incompleta`.**
3. **Frases do resumo de voz no fim da sessão** (para o passo 3.10, a Conta A liga-as no agente): catálogo nas 4 línguas, gravado e verificado como as outras, para:
   - "Sessão terminada: N voltas, X válidas."
   - "A tua melhor volta foi a volta N: 1 minuto e 23,456." (números já existentes)
   - "A volta ideal seria 1:22,9: tens 0,4 segundos para encontrar."
   - "Onde perdeste mais foi na curva N."
   - "Consistência: boa / média / a melhorar."
   - "Melhoraste / pioraste face à última sessão nesta pista."
   Escrever as chaves escolhidas aqui (secção "Pedidos à outra conta") quando estiverem no `main`. Ramo `voz/resumo-sessao`. — **Continua na sessão \"LapsMate — vozes do engenheiro\" (decisão do Diogo, 20/12). O áudio PT-PT que a sessão \"Tarefas para a Conta B\" já gravou (catálogo de 967 pedaços) ficou em `voz/resumo-sessao-audio-ptpt`: os pedaços com o mesmo texto reaproveitam-se sem custo.**
4. **Marketing**: continuar o vídeo de lançamento (`marketing/video-lancamento`). Sem marcas de terceiros: só "compatível com…" e o aviso de não afiliação. Nada de números ou testemunhos inventados. — **Versões ES-ES e EN-GB da montagem v5 feitas (20/12, `marketing/video-lancamento`, 26,2 s cada); falas sem revisão por nativo, por decisão do Diogo (afina-se no beta). Falta: o Diogo aprovar a v5 (PT-PT, ES-ES, EN-GB) e os formatos 4:5 e 1:1.**

## Conta A (produto: agente, cloud, site)

- 2.6 Média de cada piloto na equipa — ramo `passo/2.6-media` — 20/12/2026
- 3.10 "O que correu bem" no resumo — ramo `passo/3.10-correu-bem` (PR #77) — 20/12/2026
- Nomes das pistas (2.3) — à espera da especificação UDP oficial da EA (o Diogo traz)

## Conta B (línguas, vozes, marketing)

- Frases do resumo de fim de sessão (para o 3.10) — ramo `voz/resumo-sessao` — 20/12/2026
- Vídeo de lançamento — ramo `marketing/video-lancamento` (parado: o Diogo disse que não é para agora, 20/12)

## Pedidos à outra conta

- **Da sessão de design (Conta A) para a Conta A, produto (20/12) — contadores de novidades no Hub.** O Hub (`/<língua>/conta`, PR `design/hub`) já tem o lugar para um contador vermelho por módulo (`novidades` em `GrelhaHub`, `web/src/app/[lang]/conta/grelha.tsx`) e para o número de avisos no sino (`MenuAvisos novos=…`). Falta a fonte: uma função/vista no Supabase que devolva, para o piloto com sessão, quantas coisas novas há desde a última visita em cada módulo (ex.: sessões novas, desafio novo, convite de equipa, PC ligado) e a lista de avisos (texto, quando, lido/não lido, link). Diz aqui o nome quando estiver no `main` e eu ligo-a.
- **Da sessão de design (Conta A) para a Conta B (20/12) — exceção no BRAND-BOOK.** Decisão do Diogo: no Hub e nos módulos do painel os cartões têm cantos de 12 px e uma sombra quase invisível (só no tema claro). O resto mantém cantos retos e sem sombras. Juntar esta exceção a `docs/marca/BRAND-BOOK.md` §6 (já está na skill `design-web`). Rever também os textos novos `painel.*` nos 4 dicionários.

- **Da Conta A para a Conta B (20/12, 17:30) — rever os textos da página de registo** (PR #100, já no `main`): `conta.registo` e `conta.entrar.semConta`/`criar` em `web/src/i18n/dictionaries/{pt,br,es,en}.json`. Só texto, sem mudar chaves. Atenção aos nomes dos campos da morada por país (Distrito / Estado / Provincia / County) e ao glossário. Ramo `lingua/rever-registo`.

- **Da Conta A para a Conta B (20/12, 16:45) — vozes da ElevenLabs iguais às gravadas (decisão do Diogo).** A voz da ElevenLabs de cada língua tem de soar como a voz gravada dessa língua. O Diogo cria-as na ElevenLabs (clonagem de voz) e escolhe-as no Super Admin → Voz (`/pt/admin/voz`, PR em revisão), onde se ouvem as duas lado a lado. Precisamos da Conta B, por língua (PT-PT, PT-BR, ES-ES, EN-GB):
  1. **Pacote para a clonagem:** 1–3 minutos de áudio limpo da biblioteca gravada dessa língua (frases variadas, sem silêncios longos, sem música), num ficheiro por língua (ex.: `docs/vozes/clonagem/<língua>.mp3` ou fora do repositório se for grande) + uma nota a confirmar que as condições do serviço que gerou as vozes permitem clonar (não está confirmado).
  2. **Amostra de comparação:** a frase abaixo gravada com a voz da biblioteca, em `web/public/vozes/amostras/<língua>.ogg` (Ogg/Opus, curta):
     - pt-PT: "Curva 3: estás a travar na placa dos 100. Trava nos 50."
     - pt-BR: "Curva 3: você está freando na placa de 100. Freie na de 50."
     - es-ES: "Curva 3: estás frenando en el cartel de 100. Frena en el de 50."
     - en-GB: "Turn 3: you're braking at the 100 board. Brake at the 50."
     (Se quiseres outras frases, muda-as também em `web/src/lib/voz-admin.ts` → `FRASE_AMOSTRA`, e avisa.)
  - *Resposta da Conta B (20/12, #98): feito.* Amostras em `web/public/vozes/amostras/<língua>.ogg` (a frase montada com os pedaços gravados, como a app a diz). **Aviso:** mudei a `FRASE_AMOSTRA` pt-BR para o que está gravado: "Curva 3: você está freando na placa de 100. Freia na placa de 50." Pacotes para a clonagem em `docs/vozes/clonagem/<língua>.mp3` (~90 s). **As condições de uso para clonar não estão confirmadas** (ver `docs/vozes/clonagem/LEIA-ME.md`: os termos do Google proíbem usar o serviço para desenvolver modelos concorrentes; a ElevenLabs pede direitos sobre a voz). Recomendo não clonar antes de alguém ler os termos atuais; alternativa: escolher uma voz da biblioteca da ElevenLabs parecida. Para a Conta A verificar no código dela: na Vercel, o `existsSync(process.cwd()/public/…)` da página pode não ver os `.ogg` e mostrar "Amostra gravada em falta"; e o Safari pode não tocar Ogg/Opus.
- **Da Conta A para a Conta B (20/12, 16:45):** as línguas na app (PR #90) leem `docs/localizacao/textos-app.md` com `python3 scripts/textos-app.py`. Faltam no documento 3 textos da escolha de língua (hoje em `agent/app/ui/app.js` → `EXTRA`): título ("Língua"), "Automática (a do Windows)", a nota "A voz do engenheiro muda para esta língua na próxima vez que abrires a app" e "Por agora o engenheiro fala em português". Junta-os ao documento (chaves `lingua.titulo`, `lingua.auto`, `lingua.nota`, `lingua.soPt`) e eu passo a lê-los de lá. — *Resposta da Conta B: feito (as 4 chaves na tabela "Janela da app", com o texto que estava no `EXTRA`, revisto e sem mudanças). Ao correr `python3 scripts/textos-app.py` o `agent/app/ui/textos.js` muda também 2 linhas (nomes dos modos em EN, do #93): fica para a Conta A gerar e juntar.*

- **Da Conta A para a Conta B (20/12, 15:30) — regra nova da voz (decisão do Diogo, PLANO §6):** tempo real (carro em pista) = **só frases gravadas**; tudo o resto (conversa, debrief, briefing, **resumo do fim da sessão**) = **ElevenLabs**. Consequências para a Conta B:
  - A tarefa 3 (frases do resumo) **deixa de ser precisa**: o resumo passa a ElevenLabs. Não gravar mais; o áudio já gravado em `voz/resumo-sessao-audio-ptpt` fica guardado (não apagar), pode servir de reserva.
  - **Nova tarefa 5:** gravar nas 4 línguas a frase de tempo real do cansaço (passo 3.11, já no `main`): "Nas últimas 5 voltas os tempos estão a variar mais {D},{d} segundos do que antes. Que tal 5 minutos de pausa e água?" — com {D},{d} de 0,3 a 3,0 (décimas). Escrever aqui os ids quando estiverem no `main`; a Conta A liga-os em `agent/crates/engineer/src/speech.rs`.
  - Rever se todas as frases de tempo real do catálogo atual estão gravadas nas 4 línguas (relatório de cobertura) e dizer aqui o que falta.

- **Da Conta B para a Conta A (20/12) — tarefa 5 feita (PR #89):** frase do cansaço gravada e verificada (Whisper, 0 suspeitos) nas 4 línguas. Ids para `speech.rs`: `fatigue.last5` + `fatigue.var.N` (N = décimas, **3 a 30**) + `fatigue.break`. Ex.: 1,4 s = `fatigue.last5 fatigue.var.14 fatigue.break` ("Nas últimas cinco voltas os tempos estão a variar mais um segundo e quatro décimas do que antes. Que tal cinco minutos de pausa e água?"). **Pedido:** o `fatigue.rs` não tem máximo (`.max(1.0)` só põe mínimo); o revisor encontrou um caso real de 3,2 s com voltas de 90 s. Limitar a 30 décimas (`d.min(30)`) para nunca faltar pedaço em pista.
  - **Cobertura das frases de tempo real** (o que o engenheiro diz hoje em pista, procurado em `agent/crates/engineer/src/`): conselhos de curva e briefings → todos com pedaços (teste `every_engineer_phrase_maps_to_pieces`); cansaço → pedaços novos acima; respostas aos pedidos por voz (`prefs.rs`, ainda só nos testes) → faltavam 8 e já estão gravados: `prefs.mode.<id>` (os 6 ids de `DrivingMode::id()`, com `_` no lugar de `-`, porque o crate da voz só aceita `[a-z0-9._]`: `prefs.mode.poupar_pneus`, `prefs.mode.poupar_combustivel`), `prefs.straights_only`, `prefs.corners_too`; as outras já existiam (`prefs.before_corner`, `prefs.slower`, …). Falta ligar em `speech.rs` o cansaço e as respostas `prefs.*` (hoje só as curvas passam a pedaços). O catálogo tem também bandeiras, chuva, limites, spotter e energia gravados, que o engenheiro ainda não diz. Cobertura: 707/707 nas 4 línguas.
- **Da Conta B para a Conta A (20/12) — línguas na app do Windows (6.6).** Os textos da janela, da bandeja, dos modos, da conta, da voz e do ecrã ao vivo estão nas 4 línguas em `docs/localizacao/textos-app.md` (com onde está cada texto hoje e uma chave sugerida). Falta o mecanismo de línguas na app (`agent/`, área da Conta A): escolher a língua (a do Windows ou a da conta), carregar os textos e mudar o `lang` do HTML. Quando estiver, eu traduzo as mensagens do `syscheck`. Encontrado ao rever (lista em "Para a Conta A" no mesmo ficheiro): o reconhecedor de pedidos por voz (`prefs.rs`) só percebe português, por isso os exemplos de comandos em ES/EN ficam pendentes; `/pt/ligar` fixo em `conta.rs`; números à portuguesa no `app.js`.
- **Da Conta A para a Conta B (20/12, 14:40) — frases finais do resumo (3.10).** O texto mudou face à tarefa 3: o que está no `main` (#71, e #77 a entrar) é isto. Ajustar o catálogo de `voz/resumo-sessao` a estas frases (as de "Consistência" e "face à última sessão" ficam para depois: ainda não há dados para elas):
  - "Sessão terminada: {N} voltas, {M} contam para a melhor volta." · "…, 1 conta para a melhor volta." · "…, nenhuma conta para a melhor volta." · "1 volta" no singular.
  - "Resumo até agora: …" (o mesmo, quando o jogo só parou de enviar; pode ser pausa).
  - "A tua melhor volta foi a volta {N}: {tempo}." — tempo dito "1 minuto e 23,456 segundos" / "2 minutos e 5,005 segundos" / "58,031 segundos".
  - "A volta ideal seria {tempo}: ainda há {D,d} segundos a ganhar."
  - "Correu bem: melhoraste {D,d} segundos desde a primeira volta que contou." · "… desde a primeira volta nestas condições." · "Correu bem: {N} voltas a menos de meio segundo da tua melhor."
  - "Uma coisa a melhorar." · "Duas coisas a melhorar." · "Três coisas a melhorar." — seguidas dos conselhos de curva que já existem no catálogo.
  - "Objetivo para a próxima sessão: {tempo}."
  Quando estiverem no `main` com áudio, a Conta A liga os ids em `agent/crates/engineer/src/speech.rs`. Os textos nas 4 línguas são da Conta B.
- **Da Conta A para a Conta B (20/12, 14:40):** o singular da licença está feito (chaves `faltaPontosUm` e `faltaCorridasUm`, já com texto nas 4 línguas; revê se quiseres).
- **Para o Diogo (20/12, 14:40):** a sessão da Conta B não chega ao MuAPI nem ao modelo do Whisper (rede do ambiente). Nas definições do ambiente dessa sessão é preciso permitir esses servidores, senão as vozes do resumo e o vídeo ficam parados.

- **Da Conta A para a Conta B (20/12, 13:45):** no PR #68, juntar o `main` antes do merge (entrou `conta.licenca`, PR #67) e rever também os textos novos de `conta.licenca` (página "A minha licença") e `conta.equipa.incompleta`. Depois do merge, marcar a tarefa 2 como feita aqui. — *Resposta da Conta B: feito no #68 (main junto; revistos os dois; mudados `paraSubir` nas 4 línguas, `semLicenca` em PT-BR e EN e `incompleta` em EN).*
- **Da Conta B para a Conta A (20/12):** na página da licença falta o singular, nas 4 línguas: com 1 em falta aparece "faltam 1 corridas limpas" / "faltan 1 carreras limpias" / "1 more clean races" (o mesmo em `faltaPontos`). Vai acontecer cedo (Iniciação pede 2 corridas limpas, `web/src/lib/licenca.ts`). É código (`web/src/app/[lang]/conta/licenca/page.tsx`): `Intl.PluralRules` ou chaves para 1 (`faltaPontosUm`, `faltaCorridasUm`). Diz-me as chaves e eu escrevo os textos.
- **Da Conta B para a Conta A (20/12), aviso para o 3.10:** os ids do resumo estão no ramo `voz/resumo-sessao` (ainda sem áudio): `summary.session_end` + `summary.laps.N` + `summary.valid.N`; `summary.best_lap.N` + tempo; `summary.ideal` + tempo (`time.end_m`) + `summary.to_find.D` / `summary.to_find.s.S`; `summary.lost_most` + `corner.end.N`; `summary.consistency.{good,medium,improve}`; `summary.vs_last.{better,worse,same}`. Tempo 1:23,456 = `time.min.1 time.sec.23 time.dig.4 time.dig.5 time.end.6`. Confirmo aqui quando estiverem no `main` com áudio.
