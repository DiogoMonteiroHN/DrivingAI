# Histórico de atualizações (interno)

Por parte do produto. Cada PR juntado ao `main` acrescenta uma linha aqui. A versão pública, em linguagem simples, fica em `docs/novidades/` e só aparece no site depois de aprovada no Super Admin.

## App para Windows (agente)
- 2026-12-27 — Engenheiro em corrida, acertos antes de publicar (para a App 0.2.5): quem ouve em que curva perdeu mais ouve também o que fazer lá, mesmo com os pneus a gastarem-se depressa; não se elogia quem ainda tem o erro, nem se repete "trava mais tarde" a quem a seguir passou muito mais devagar; um conselho não sai segundos antes da ordem que o proíbe; não se promete o fim com o combustível à justa; a ordem de parar sai antes do conselho de chuva; sete respostas novas em vez de "Tens os detalhes no painel." (**por gravar**, nas 4 línguas)
- 2026-12-27 — Engenheiro em corrida, o que uma curva acabou de custar (para a App 0.2.5): à saída da curva diz o tempo que se perdeu e porquê ("Curva 8: mais três décimas. Travaste tarde."), mesmo que o erro não se repita; uma por volta e oito por corrida no máximo, e cala-se com carros perto, na volta da paragem ou quando a ordem de poupar é que o explica; "onde perco tempo?" passa a contar com essa passagem. Sem uma causa clara diz só o tempo, a partir de três décimas (é raro). **Com a causa ainda não se ouve:** faltam gravar os quatro fins de frase
- 2026-12-27 — Engenheiro em corrida, bateria (para a App 0.2.5, só F1 25 com carros de 2026): diz "Overtake disponível", com a curva onde o usar quando há número oficial e bateria para lá chegar, e "Volta ao modo de energia médio" a quem deixou o modo forte ligado; no resumo, em quantas metas passou quase sem bateria e em que reta ficou sem ela; o resto (recarregar, bateria baixa ou cheia, asa ativa) só se mede
- 2026-12-27 — Engenheiro em corrida, perguntas por voz (para a App 0.2.5): combustível, pneus, bateria, distâncias, última e melhor volta, paragem e "onde perco tempo?" têm sempre resposta falada, nas 4 línguas; "box" ouve "a paragem pede-se no jogo" e um lembrete na volta certa, e nessa volta calam-se os conselhos de curva
- 2026-12-27 — Engenheiro em corrida, pneus e combustível (para a App 0.2.5): a meio do stint diz se os pneus estão bem ou se é para poupar; "Volta de saída, aquece os pneus" em cada paragem; quando falta combustível diz onde levantar o pé, e só diz que já chega com folga; o que sobrou vai no resumo; a janela mostra o desgaste previsto e as voltas do depósito
- 2026-12-27 — Engenheiro em corrida, prioridades (#497, para a App 0.2.5): em vez de comentar cada curva, procura a curva onde o piloto perde tempo sempre da mesma maneira, diz-lho na meta e lembra na reta antes, no máximo três curvas antes; o alvo são as melhores passagens dele; quando melhora diz-se uma vez, e quando não resulta larga-se
- 2026-12-26 — Engenheiro em corrida, base (#493, para a App 0.2.5): uma frase que não é urgente só começa se acabar antes da próxima travagem; no máximo 3 por volta no nível normal, sem contar segurança, regras e respostas; depois de "poupa combustível" ou "poupa os pneus" não se pede o contrário; as medições que ainda não falam ficam só num ficheiro do PC
- 2026-12-26 — App 0.2.4 (#495): a mesma travagem mantém o número durante toda a sessão, na voz, no mapa e nas medidas (antes, numa chicane, podia mudar com a volta de referência); "Esquecer a conta neste PC" acaba também com a sessão no servidor; clips das ultrapassagens (F1 25) e da chegada à meta (#485)
- 2026-12-25 — App 0.2.3 (#468): extras de cada volta num ficheiro à parte (motor, caixa, pneus, travões, bateria e danos); o traçado e o quadro dos outros carros existem mas só se ligam no Super Admin, e estão desligados; o servidor só guarda estes dados depois de o piloto aceitar no site a Política de Privacidade que os descreve (até lá ficam no PC); pacotes sem o id da sessão no meio de uma sessão já não repetem avisos
- 2026-12-19 — Passo 10 (parte 1): app LapsMate (Tauri 2) com janela pequena (estado do jogo, voz, botão do volante, verificação do PC, ecrã ao vivo) e ícone na bandeja; o engenheiro continua com a janela fechada; instalador NSIS gerado no GitHub Actions
- 2026-12-19 — Passo 12 (parte 1): verificação do sistema antes de jogar (`drivingai-gravador verificar`): Windows 11, processador, memória, disco, porta da telemetria livre, se o jogo está a enviar dados e no formato 2026, porta do ecrã, voz e cloud — verde/amarelo/vermelho, o que fazer e o que fica desligado
- 2026-12-19 — Passo 13 (parte 1): registos leves em memória circular (últimos 10 min, ≤ 200 KB), escritos no disco só quando há erro (1 MB × 3), modo diagnóstico que se desliga no fim da sessão, relatório de erro sem dados pessoais (caminhos com o nome do utilizador e e-mails apagados) e com id anónimo do PC; se a app encravar, o relatório fica guardado para enviar
- 2026-12-19 — Passo 7 (parte 1): a voz junta os pedaços gravados da biblioteca (frase do engenheiro → ids), com pausas, velocidade (0,8–1,5×) e volume; se faltar um pedaço, a frase toda vai para a voz gerada na hora e o que falta fica registado; `drivingai-gravador ao-vivo --voz`
- 2026-12-19 — Passo 8 (parte 1): botão do volante para falar pela UDP Action do F1 25 (segurar = falar, toque = repete, botão encravado ignorado); o engenheiro cala-se enquanto o piloto fala; "A ouvir-te…" no ecrã ao vivo
- 2026-12-19 — Passo 9: ecrã ao vivo no browser (127.0.0.1; tablet/telemóvel na rede local com código de 12 símbolos e limite de tentativas), mapa da pista pela melhor volta, agente ligado de ponta a ponta (`drivingai-gravador ao-vivo`); sessão nova esquece a pista anterior; flashbacks apagam rádio e transcrição do que foi desfeito (#13)
- 2026-12-19 — Passo 6: árbitro de mensagens (uma só voz): segurança primeiro, retas por defeito, nada em cima de nada
- 2026-12-19 — Passo 5: motor de regras por curva (placas de travagem, mudança, velocidade), treinador ao vivo, preferências do piloto, referência por condição (#10)
- 2026-12-19 — Passo 4: voltas por distância, microsetores, volta ideal, leitura de sessões F1 25 (#8)
- 2026-12 — Passo 3: gravador e reprodutor de sessões (`drivingai-gravador`) (#3)
- 2026-12 — Passo 2: leitura da telemetria UDP do F1 25 (2026 Season Pack) (#2)
- 2026-12 — Passo 1: esqueleto do projeto e verificações em Windows (#1)

## Engenheiro
- 2026-12-26 — Uma queixa do piloto deixa de calar o tema, e a janela da app mostra os temas calados com um botão para os voltar a ligar (#491, App 0.2.4)
- 2026-12-26 — Travagem sem placas inventadas (#489, App 0.2.4): só a diferença em metros para a melhor volta do piloto; "mais tarde" não se diz quando a comparação não serve (chuva, danos, carro logo à frente)
- 2026-12-25 — App 0.2.3 (#468): menos avisos de carros ao lado (−41 % no simulador de pelotão, sem perder nenhum), nunca "Livre." com um carro ainda lá, sem falsos carros parados na partida (também numa segunda partida ou num flashback para antes dela), a bandeira amarela no setor certo depois de um flashback longo, conselhos de curva à espera enquanto há um carro ao lado e mais do resto, em corrida no F1 25: pneus, combustível, distâncias, bandeira azul e Safety Car a recolher; elogio na melhor volta da sessão; zonas de travagem certas nas chicanes
- 2026-12-25 — App 0.2.3 (#468): diretor de corrida diz cada penalização uma só vez, também com flashbacks; um aviso que um flashback calou antes de se ouvir volta a dar-se se ainda for verdade; com Safety Car e nas boxes saem da fila as frases que já não servem
- 2026-12-19 — Árbitro de mensagens; falar nas curvas passa a preferência do piloto
- 2026-12-19 — Regras por curva, frases do rádio com as placas, preferências por voz; segurança nunca silenciada (#10)

## Cloud e painel
- 2026-12-26 — Debrief mais útil (#490): resumo da corrida e até três prioridades calculadas no código, com os dados do carro de quem aceitou a Política de Privacidade de 2026-12-27; a leitura em voz alta passa a dizer megajoules
- 2026-12-26 — Conversa por voz (depois da primeira conversa a sério): os factos medidos dizem-se em frases inteiras, sem a IA os repetir; instruções novas para responder a "o que faço para ganhar tempo"; os especialistas entram sem ser anunciados; palavras de corridas no reconhecimento de voz; apagar uma conversa na ElevenLabs já não conta como falha
- 2026-12-25 — Conversa por voz com o engenheiro (#473): funções `chamada`, `chamada-modelo` e `chamada-fim`, com limites de minutos e de euros, só para o Super Admin e desligada (migração `20261220059000`); os números que o engenheiro diz são sempre os medidos; `apagar-conta` já não falha se uma conversa acabar no mesmo instante
- 2026-12-25 — Dois passos na base de dados (#469): quem tem 2FA e só fez o primeiro passo já não lê nem escreve nas tabelas do piloto nem no Storage (migração `20261220060000`, `docs/DOIS-PASSOS-NA-BASE.md`)
- 2026-12-25 — PC ligado com 2FA (#470): entrar no site com o código já não desliga os PCs confirmados com os dois passos, também com a app 0.2.2; ativar o 2FA, "Desligar", mudar a palavra-passe e terminar as sessões continuam a desligá-los (migração `20261220061000`, `docs/PC-LIGADO-COM-2FA.md`)
- 2026-12-25 — Extras da volta (#468): bucket privado `telemetria`, tabelas `lap_extras` e `sessao_concorrentes`, interruptor dos outros carros no Super Admin (migração `20261220058000`); entram em «Exportar os meus dados» e saem com a conta

## Site
- 2026-12-26 — Conversa por voz: os valores arredondam-se para se ouvirem bem, e o engenheiro sabe o que o piloto faz de diferente quando cada curva lhe sai melhor
- 2026-12-25 — Debrief (#473): botão "Falar com o engenheiro", para conversar de viva voz, interromper ou escrever a meio, com a conversa guardada no debrief; só aparece quando o Super Admin a ligar; página Super Admin → Conversa por voz, com oito passos e "Desligar já"
- 2026-12-25 — Os meus PCs (#470): um PC cuja ligação acabou aparece como desligado, com o que fazer para o ligar outra vez, e pode tirar-se da lista; os ligados mostram o dia em que foram vistos pela última vez
- 2026-12-25 — Aceitar os Termos e a Privacidade (#468): só fica gravada a versão que a página mostrou; numa página aberta antes de o texto mudar, volta a perguntar com o texto novo
- 2026-12-25 — Separador Carro na página da sessão (#468): caixa e motor, pneus e travões, bateria e danos de cada volta; o cartão «A tua equipa» deixa de mostrar frases que só valiam naquele instante

## Línguas e vozes
- Em curso: biblioteca de frases gravadas (Gemini TTS) em PT-PT, PT-BR, ES-ES e EN-GB (branch `passo/voz-biblioteca`).

## Marca e documentos
- 2026-12-19 — Marca LapsMate: brand book, logótipo claro/escuro, histórico no plano (#9); nome e logótipo (#6)
