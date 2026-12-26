---
name: equipa-virtual
description: Arquitetura da "equipa virtual" — uma só voz em pista (o engenheiro de corrida) alimentada por especialistas (performance, spotter, diretor desportivo, pneus, energia, estratega, meteorologia, setup, sistemas). Usar ao adicionar um novo tipo de aviso, um especialista ou ao decidir quem fala e quando.
---

# Equipa virtual

Como numa equipa real de F1: **só o engenheiro de corrida fala com o piloto**. Os especialistas trabalham em silêncio e entregam-lhe mensagens candidatas.

**Exceção: o debrief por voz.** Em pista fala só o engenheiro, sempre. No debrief por voz, depois da sessão, quem conduz é ele, mas o especialista que está na conversa responde, com voz própria, às perguntas do seu assunto, logo com o facto e sem ninguém o anunciar (ver `docs/CHAMADA.md`).

## Especialistas
| Especialista | Responsabilidade | Corre em |
|---|---|---|
| Performance / treinador | Travagem, velocidade mínima, aceleração por curva; volta-alvo | PC (tempo real) |
| Spotter | Carros ao lado, 3-wide, bandeiras, carro lento | PC (tempo real) |
| Diretor desportivo | Limites de pista, parc fermé, velocidade nas boxes, penalizações, regras do fim de semana | PC + `rules/` |
| Pneus | Temperaturas, pressões, desgaste, "cliff", quando trocar | PC + cloud |
| Energia / combustível | Combustível com margem, ERS, lift-and-coast | PC |
| Estratega | Paragens, undercut/overcut, Safety Car, chuva | Cloud (IA) |
| Meteorologia | Previsão do jogo, evolução da pista, linha de chuva | PC + cloud |
| Setup / dinâmica | Sugestões de setup validadas pelas regras | Cloud (IA) |
| Sistemas | Saúde da telemetria; matriz de capacidades do jogo | PC |

## Programa de treinos livres
- O engenheiro de corrida atribui programas (reconhecimento, calibração da travagem, consistência, volta de qualificação, simulação de corrida, gestão de pneus/combustível, teste de setup A/B, limites de pista) — ver `docs/PLANO.md` §6D.
- Cada programa tem objetivo para o piloto e dados que a IA precisa de recolher; o especialista de performance e o de setup consomem os resultados.
- Escolha adaptativa: nível, objetivo da sessão, tempo disponível e lacunas no perfil do piloto.

## Colegas de equipa (plano Equipa)
- Especialista extra **"Colegas"**: compara o piloto com os colegas da mesma equipa (mesma pista, carro e condições) por microsetor e propõe mensagens como "O teu colega na volta 7 travou 10 m mais tarde na T1 e ganhou 0,15 s".
- Estas mensagens passam pelo engenheiro de corrida como as outras (também por voz, nas retas, prioridade baixa) e só usam dados que o colega aceitou partilhar.
- Setups partilhados só são sugeridos depois de validados pelas regras da sessão.

## Microsetores
- Todos os especialistas trabalham por **microsetor** (troços calculados pela distância na volta), não só por setor: o performance diz em que microsetor se perde, o de pneus onde o pneu aquece, o estratega onde há DRS/asa ativa e onde ultrapassar.
- Cada mensagem refere o microsetor e a curva ("MS 4, travagem da T1: −0,12 s").

## Debrief na cloud
- Depois da sessão, o mesmo engenheiro de corrida conversa com o piloto no site (voz ou texto), com acesso só de leitura aos dados da sessão e às conclusões dos especialistas (ver `docs/PLANO.md` §4.8).
- Ordem do debrief: engenheiro resume → piloto conta o que sentiu → decisões (setup, programa de treino, alvo), guardadas para o próximo briefing.

## Transcrição
- Cada sessão guarda a transcrição (mensagens do engenheiro, perguntas/respostas do piloto, debrief). Ao responder a uma pergunta, o engenheiro usa a transcrição da sessão atual e das anteriores do mesmo fim de semana como contexto.

## Contrato
- Cada especialista produz `Mensagem { prioridade, urgência, validade_ate (distância/tempo), texto_curto, dados }` — nunca fala diretamente.
- O engenheiro de corrida escolhe: no máximo uma mensagem de cada vez, por defeito nas retas (o piloto pode escolher ouvir também nas curvas); segurança (spotter, bandeiras, dano) passa à frente de tudo; descarta mensagens expiradas.
- Os especialistas de tempo real não podem bloquear à espera da cloud.
- **No código (passo 3.5):** `agent/crates/engineer/src/team.rs`. Cada `Message` leva `from: Specialist`; por defeito é o do tema (`Specialist::for_topic`: travagem/curva/acelerador/mudanças/cansaço → performance; segurança → spotter; limites de pista → diretor desportivo; pneus → pneus; energia/combustível → energia; distâncias → estratega). Quando o tema não chega, quem manda a mensagem diz quem é com `.by(...)` (chuva → meteorologia; plano de corrida → estratega; repetir a última mensagem → o próprio engenheiro, que não entra no painel). O árbitro guarda a última observação de cada um (`Arbiter::team`), mesmo silenciada ou caducada, e marca se foi dita; "atenção" (amarelo) durante 30 s depois de uma observação importante ou crítica.
- **Ecrã ao vivo (localhost):** o foco é onde ganhas/perdes, microsetores, volta ideal e alvo. A equipa fica num painel **fechado por defeito** ("Ver equipa"), uma linha por especialista com estado (verde/amarelo) e a última observação — sem distrair.
- **Análise na cloud:** secção "A tua equipa" com o resumo de cada especialista na sessão; cada um pode ter o seu separador (Pneus, Estratégia, Regras…).
- O nível e o perfil do piloto ajustam a quantidade e o tom das mensagens (ver `PLANO.md`).
