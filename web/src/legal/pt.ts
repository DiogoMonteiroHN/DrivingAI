import type { TextosLegais } from "./tipos";

// PT-PT (texto base). Escrito a partir do que o produto faz hoje e conferido com o DL 24/2014 (pgdlisboa.pt, 22/12/2026):
// o que ainda não existe não se promete. Mudar aqui obriga a mudar as 4 línguas e, se for importante, VERSAO_LEGAL.
export const pt: TextosLegais = {
  versao: "Versão de {VERSAO}",
  mudou: "O que mudou: a app guarda os dados do teu carro em cada volta (só tu os vês) e o engenheiro de IA do debrief recebe alguns dados calculados a partir deles.",
  marcadores: {
    EMPRESA: "[NOME DA EMPRESA]",
    NIF: "[NIF]",
    MORADA: "[MORADA]",
    TELEFONE: "[TELEFONE]",
    EMAIL: "[E-MAIL DE CONTACTO]",
    EMAIL_PRIVACIDADE: "[E-MAIL DE PRIVACIDADE]",
    RAL: "[ENTIDADE DE RESOLUÇÃO ALTERNATIVA DE LITÍGIOS]",
  },
  nav: { termos: "Termos de Utilização", privacidade: "Política de Privacidade", cookies: "Política de Cookies", rotulo: "Documentos legais" },

  termos: {
    titulo: "Termos de Utilização",
    resumo: "As regras para usar o LapsMate: o que é o serviço, o que podes e não podes fazer, e os teus direitos.",
    secoes: [
      { t: "1. Quem somos", p: ["O LapsMate é um serviço de {EMPRESA}, NIF {NIF}, morada: {MORADA} (\"nós\"). Contactos: {EMAIL} e telefone {TELEFONE}."] },
      {
        t: "2. Aceitação",
        p: [
          "Ao criar conta, aceitas estes Termos e a Política de Privacidade. Guardamos na tua conta a versão que aceitaste e a data.",
          "Se mudarmos algo importante, avisamos no site ou por e-mail antes de a mudança entrar em vigor e pedimos-te que aceites a nova versão.",
        ],
      },
      {
        t: "3. O serviço",
        p: [
          [
            "Uma app para Windows que lê a telemetria que os jogos compatíveis publicam (hoje, o F1 25) e te dá indicações por voz enquanto conduzes, com um ecrã ao vivo que só corre no teu PC.",
            "Um site com as tuas sessões, voltas, curva a curva, desafios, programas de treino, licença do piloto, biblioteca de setups da comunidade e, nos planos pagos, o debrief com o engenheiro.",
          ],
          "O LapsMate é uma ferramenta de treino para simuladores. As indicações são sugestões: tu és responsável pela tua condução, pelo teu equipamento e por cumprir as regras de cada jogo, servidor ou liga.",
          "A app nunca lê nem altera a memória dos jogos: usa só a telemetria que eles publicam.",
          "Não somos afiliados à Formula One Group, à FIA, à EA, à iRacing, à Kunos Simulazioni nem a outros titulares. Os nomes dos jogos servem só para indicar compatibilidade.",
        ],
      },
      {
        t: "4. A tua conta",
        p: [
          [
            "Tens de ter pelo menos 16 anos.",
            "Por agora, o serviço só está disponível para quem vive num país da União Europeia ou no Brasil.",
            "Os dados que dás no registo têm de ser verdadeiros. A conta é pessoal.",
            "Entras com um link enviado para o teu e-mail (não há palavra-passe). És responsável por manter seguro o acesso ao teu e-mail.",
          ],
        ],
      },
      {
        t: "5. Planos e pagamentos",
        p: [
          "O plano grátis não custa nada. Os planos pagos são o Pro e o Equipa, por um mês ou por um ano. O que cada um inclui e o preço estão na página inicial e em O meu plano. O preço que vês antes de pagar é o total em euros, já com o IVA, quando é devido.",
          [
            "Multibanco e MB WAY (nos países em que aparecem em O meu plano): cada pagamento vale um mês ou um ano e não renova sozinho. Se pagares outra vez antes de acabar, o tempo novo começa quando acaba o que já tens.",
            "Cartão, pelo Stripe: é uma subscrição e renova sozinha no fim de cada mês ou ano, até a cancelares em O meu plano. Depois de cancelares, o plano fica ativo até ao fim do que já pagaste.",
          ],
          "O contrato começa quando o pagamento é confirmado, e o plano fica ativo logo a seguir. Uma referência ou um pedido MB WAY por pagar não te obriga a nada: expira.",
          "Tens 14 dias, a contar do dia do primeiro pagamento de cada compra ou subscrição, para resolver o contrato sem dizer porquê (livre resolução). Vale para todos os membros, também no Brasil, e mesmo que já tenhas usado o plano. Para o fazeres, usa \"Resolver o contrato aqui\" em O meu plano ou escreve-nos para {EMAIL} antes de o prazo acabar, por palavras tuas ou com o modelo abaixo.",
          "Confirmamos por e-mail, em 24 horas, que recebemos o pedido e devolvemos tudo o que pagaste no prazo de 14 dias, sem custos para ti, pelo mesmo meio de pagamento. Se não for possível por esse meio, combinamos contigo uma transferência para o teu IBAN. O plano termina com a devolução. Se desistires só de uma compra de lugares extra do Equipa, devolvemos o que pagaste por esses lugares, eles saem da equipa e o plano continua.",
          "Modelo de livre resolução (só se quiseres usá-lo): \"Para {EMPRESA}, {MORADA}, {EMAIL}: comunico que resolvo o meu contrato relativo ao plano LapsMate [Pro ou Equipa], compra n.º …, paga em …. Nome: …. Morada: …. Data: ….\"",
          "Emitimos uma fatura por cada pagamento e mandamo-la por e-mail. Se quiseres contribuinte na fatura, indica-o antes de pagares.",
          "Se o serviço não funcionar como está descrito, tens os direitos que a lei dá aos consumidores nos serviços digitais (em Portugal, o Decreto-Lei n.º 84/2021) durante todo o tempo do plano: que o corrijamos sem custos e, se isso não resolver, uma redução do preço ou o fim do contrato.",
          "Se mudarmos os preços, o novo só vale para pagamentos futuros. Quem tem uma subscrição com cartão é avisado pelo menos 30 dias antes e pode cancelar até lá.",
        ],
      },
      {
        t: "6. O engenheiro com inteligência artificial",
        p: [
          "O debrief no site usa um modelo de inteligência artificial para responder. As respostas são geradas automaticamente a partir dos dados das tuas sessões e podem estar erradas: confirma as sugestões de setup em pista antes de confiares nelas.",
          "As indicações em pista são feitas por regras na app, a partir da telemetria, e também podem enganar-se.",
        ],
      },
      {
        t: "7. Uso aceitável",
        p: [
          "Não podes: usar o serviço para fazer batota ou violar as regras dos jogos; tentar aceder a dados de outros utilizadores; atacar ou sobrecarregar o serviço; fazer engenharia reversa do serviço na cloud; revender o acesso; partilhar setups, textos ou nomes ilegais, ofensivos ou de terceiros sem direito.",
        ],
      },
      {
        t: "8. O que partilhas",
        p: [
          "Os setups que partilhas na biblioteca e o cartão público da tua licença (se o ligares) continuam a ser teus. Dás-nos uma licença gratuita para os mostrar no serviço, com o teu nome público, enquanto estiverem partilhados.",
          "Podes retirar um setup partilhado ou tornar a licença privada a qualquer momento. Quem já copiou os valores de um setup continua a tê-los depois de o retirares. O que fica público está na secção 4 da Política de Privacidade.",
        ],
      },
      {
        t: "9. Licença do piloto",
        p: ["A licença do piloto e os seus indicadores são calculados automaticamente a partir das tuas sessões. São indicadores de treino, sem valor oficial em nenhuma federação ou competição."],
      },
      {
        t: "10. Software e marca",
        p: ["O código da app está publicado sob a licença FSL-1.1-ALv2. O nome LapsMate, o logótipo e a identidade visual são nossos. O serviço na cloud é nosso.", "O traçado real das pistas no mapa vem do OpenStreetMap (© contribuidores do OpenStreetMap) e está disponível sob a Open Database License (ODbL) 1.0. Os traçados que preparámos a partir dele não são nossos: estão sob a mesma licença e qualquer pessoa os pode descarregar em /dados/pistas-osm.json. Mais informação em openstreetmap.org/copyright."],
      },
      {
        t: "11. Disponibilidade",
        p: ["Fazemos o possível para o serviço estar sempre disponível, mas pode haver interrupções (manutenção, falhas, ou atualizações dos jogos que mudem a telemetria). Não controlamos os jogos nem o que eles publicam."],
      },
      {
        t: "12. Responsabilidade",
        p: ["Na medida permitida por lei, não somos responsáveis por resultados em corridas, perdas de pontos ou ratings nos jogos, sanções de terceiros ou danos indiretos. Nada nestes Termos limita os direitos que a lei te dá como consumidor."],
      },
      {
        t: "13. Fim da conta",
        p: [
          "Podes apagar a tua conta a qualquer momento no site, em O meu plano → Apagar a conta, ou pedir-nos por e-mail para {EMAIL_PRIVACIDADE}. Se tiveres uma subscrição, é cancelada logo, sem mais cobranças e sem reembolso automático do tempo já pago. Se ainda estiveres nos 14 dias da secção 5, pede primeiro a resolução do contrato: com a conta apagada, só a podes pedir por e-mail.",
          "Podemos suspender ou fechar contas que violem estes Termos, avisando-te quando for possível.",
        ],
      },
      {
        t: "14. Lei aplicável e litígios",
        p: [
          "Estes Termos regem-se pela lei portuguesa, sem prejuízo das normas que te protegem como consumidor no país onde vives.",
          "Se algo correr mal, fala primeiro connosco: {EMAIL}. Em caso de litígio de consumo, podes recorrer a uma entidade de resolução alternativa de litígios: {RAL}.",
          [
            "Em Portugal: o Livro de Reclamações Eletrónico (www.livroreclamacoes.pt) e www.consumidor.gov.pt.",
            "Em Espanha: as juntas arbitrais de consumo.",
            "No Brasil: o consumidor.gov.br e o Procon do teu estado.",
          ],
        ],
      },
    ],
  },

  privacidade: {
    titulo: "Política de Privacidade",
    resumo: "Que dados guardamos, para quê, quem os vê, durante quanto tempo e como exerces os teus direitos.",
    secoes: [
      { t: "1. Responsável pelo tratamento", p: ["{EMPRESA}, NIF {NIF}, {MORADA}. Contacto para privacidade: {EMAIL_PRIVACIDADE}."] },
      {
        t: "2. Que dados guardamos",
        p: [
          [
            "Conta: o teu e-mail (para entrares com um link), nome, apelido, data de nascimento (para confirmar que tens 16 anos; não se pode mudar depois), nome público, língua, morada (país, rua, número, complemento, código postal, localidade e região) e a versão e a data em que aceitaste os Termos e a Política de Privacidade. A morada serve para confirmar que estás num país onde o serviço está disponível e para as faturas, se pagares.",
            "Convites: o teu código de convite e, se criaste conta pelo link de outro piloto, quem te convidou. O convite fica registado ao criares conta por esse link. Quem convida só vê quantos pilotos criaram conta pelo link dele, nunca quem (mas, se só o enviou a uma pessoa, pode deduzi-lo).",
            "Beta fechada (só se te inscreveres): os jogos que escolheste, o texto opcional da inscrição, a data do consentimento, a decisão (e até quando) e o feedback que enviares. Serve para escolher os pilotos da beta e melhorar o produto; a base legal é o teu consentimento. Só o Super Admin vê. Se fores recusado ou a beta terminar, a inscrição fica até saíres ou apagares a conta. Ao saíres da beta, a inscrição e o feedback são apagados. Guardamos também um registo de cada decisão (o teu nome público, a decisão e a data), para sabermos quem deu o acesso às funções pagas; apaga-se com a conta. Nunca usamos o teu feedback publicamente sem te pedirmos outra autorização.",
            "Avaliação do LapsMate (só se avaliares; pedimos 30 dias depois da primeira sessão enviada): as estrelas, a frase opcional, os números da tua melhoria calculados a partir das tuas voltas (jogo, pista, carro, condição, a melhor volta da primeira semana e a melhor de sempre), as datas, se autorizaste mostrá-la no site e a data dessa autorização, e se a nossa equipa a publicou ou não (com a data). Guardamos também quando escolhes \"Agora não\" e quantas vezes. A média de todas as avaliações é publicada, sem nomes. Se tirares a autorização, a avaliação sai do site logo; apaga-se com a conta.",
            "Sessões enviadas pela app, se ligares a conta: jogo, pista, carro, tipo de sessão e condições; por volta, os tempos, os setores, se é válida, os microssetores e o traçado; um ficheiro por volta com a distância, o tempo, a velocidade, o acelerador, o travão, o volante e a mudança; medidas por curva; o setup do carro; e um resumo da sessão (quilómetros, incidentes, contactos, saídas de pista, acidentes, penalizações, voltas apagadas e número de adversários).",
            "Dados do teu carro, se ligares a conta: por volta, as rotações, a potência do motor e do motor elétrico, as temperaturas do motor, dos pneus e dos travões, as pressões, as forças G, a energia da bateria e o modo dela, o uso da asa móvel e do modo de ultrapassagem, os pneus e o desgaste deles, os danos, o desgaste das peças do motor e o combustível. Só o que o jogo publicar.",
            "Clips dos melhores momentos (só se os ligares na app; estão desligados por omissão): vídeos curtos (cerca de 15 a 25 segundos, 720p, sem som) só da janela do jogo, gravados quando a telemetria deteta um bom momento (por exemplo, a volta recorde ou a melhor curva), com o tipo de momento, a duração, o tamanho, a data e se é favorito. Nunca o ecrã inteiro, outras janelas nem o som. Ficam primeiro no teu PC; com a app ligada à conta, seguem depois da sessão para o teu espaço privado na cloud e saem do PC. Só tu os vês (nem os colegas de equipa); partilhar ainda não existe. Podem aparecer os nomes públicos de outros pilotos que estejam na mesma corrida; quem aparecer pode escrever-nos para {EMAIL_PRIVACIDADE}.",
            "Preferências do engenheiro (quando e como fala) e os PCs ligados à conta (país aproximado, versão da app e data).",
            "Debrief: as mensagens que escreves ao engenheiro, as respostas dele e as decisões combinadas.",
            "Pedidos de uma língua nova: a língua, o país e o comentário que deixares.",
            "Calculado a partir das tuas sessões: a licença do piloto e o histórico de pontos, o progresso, os desafios e os avisos do painel. Também as avaliações e cópias de setups da biblioteca e o uso da voz gerada (caracteres por dia, para medir custos).",
            "Relatórios de erro da app: um identificador aleatório do PC, a versão da app e do sistema, o tipo e a mensagem do erro, a descrição que escreveres e o registo técnico dos últimos minutos, limpos de dados pessoais antes do envio. São enviados automaticamente; ainda não há opção para os desligar (se não os quiseres enviar, escreve-nos).",
            "Pagamentos por Multibanco e MB WAY: o plano, o valor, o método, o número da compra, a referência, o estado, as datas e o número da fatura. O número de telemóvel do MB WAY serve só para fazer o pedido e não fica guardado; para travar abusos, guardamos um código irreversível dele até 2 dias.",
            "Dados para a fatura (só se os indicares): o número de contribuinte e o nome.",
            "Se resolveres o contrato: a data do pedido e o e-mail que indicares para a confirmação, apagado quando o caso fica tratado.",
            "Proteção contra abusos: para limitar pedidos, usamos o IP e o e-mail só na forma de um código irreversível (hash com uma chave secreta e a data do dia), apagado em até 3 dias. Os nossos prestadores (Supabase, Vercel, Cloudflare) registam o IP nos seus registos técnicos durante o prazo que cada um define na sua política.",
          ],
          "Não gravamos a tua voz. Não temos palavras-passe. Os pagamentos são tratados pelo Stripe, pelo ifthenpay ou pelo Eupago (ver a secção 4): nunca vemos nem guardamos os dados do cartão. Pixels de publicidade e medição só com o teu consentimento (ver a Política de Cookies).",
        ],
      },
      {
        t: "3. Para que usamos e com que fundamento",
        p: [
          [
            "Prestar o serviço (conta, análise das sessões, voz do engenheiro, debrief, licença, equipa, biblioteca de setups): execução do contrato (RGPD, art. 6.º, n.º 1, alínea b; no Brasil, LGPD, art. 7.º, V).",
            "Confirmar a idade e o país: execução do contrato e cumprimento de obrigações legais.",
            "Segurança, prevenção de abusos e correção de erros da app: interesse legítimo (RGPD, art. 6.º, n.º 1, alínea f; no Brasil, LGPD, art. 7.º, IX).",
            "Emitir e guardar as faturas, e responder a pedidos de livre resolução: obrigação legal (RGPD, art. 6.º, n.º 1, alínea c; no Brasil, LGPD, art. 7.º, II).",
            "Publicar a tua avaliação no site: o teu consentimento, dado à parte e que podes retirar quando quiseres (RGPD, art. 6.º, n.º 1, alínea a; no Brasil, LGPD, art. 7.º, I). Sem ele, a avaliação só conta para a média.",
          ],
          "Não fazemos publicidade personalizada nem vendemos dados.",
        ],
      },
      {
        t: "4. Quem vê os teus dados",
        p: [
          [
            "Tu.",
            "Colegas de equipa: enquanto estiverem na mesma equipa, veem o teu nome público, as tuas sessões, voltas, telemetria, curvas e progresso feitos desde que estão juntos. O nome real nunca. Os dados do teu carro (motor, pneus, travões, bateria e danos) só tu os vês; para o debrief, alguns dados já calculados a partir deles vão para a Anthropic e, na voz, para a ElevenLabs.",
            "Quem tem sessão iniciada: as voltas que abrires para estudo (a pista, o carro, a condição, o tempo e a telemetria dessa volta: velocidade, pedais, volante e mudanças), com o teu nome público; nunca o setup, o combustível, os flashbacks nem as tuas outras voltas. Podes fechá-las a qualquer momento.",
            "Qualquer pessoa, mesmo sem conta: os setups que partilhares na biblioteca (os valores do setup, o jogo, o carro, a pista, a condição, a temperatura, o tipo, o tempo da volta, as avaliações e as cópias, com o teu nome público) e, se tornares a licença pública, o teu nome público, o nível, os pontos e os indicadores. Na tua página pública e nas classificações, só o que ligares em \"Página pública\" (tudo desligado por defeito): a melhor e/ou a última volta em cada pista, com a condição, as datas, a licença e o país. Na página de avaliações, só se o autorizares à parte e depois de a nossa equipa a ler: o teu nome público, as estrelas, a frase, os números da tua melhoria (pista, condição e os dois tempos) e o mês da autorização. Os motores de busca podem guardar cópias durante algum tempo depois de a avaliação sair do site.",
            "A nossa equipa de administração, só no que for preciso para o serviço, com verificação em dois passos obrigatória.",
          ],
          "Prestadores de serviços que tratam dados por nossa conta:",
          [
            "Supabase: base de dados, autenticação e envio dos e-mails com o link de entrada.",
            "Vercel: alojamento do site.",
            "Cloudflare (Turnstile): verificação anti-robôs nas páginas de entrar e de registo; recebe dados técnicos do teu browser.",
            "komoot (Photon): recebe só o código postal e a localidade, para validar a morada na União Europeia.",
            "ViaCEP: recebe só o CEP, para validar a morada no Brasil.",
            "Anthropic: gera as respostas do debrief; recebe os dados da sessão (também dados já calculados do teu carro: combustível, bateria, pneus, travões, danos e setup; nunca os ficheiros das voltas), as decisões de debriefs anteriores na mesma pista, o estado dos teus programas de treino (com datas) e a conversa, sem o teu nome nem o teu e-mail.",
            "ElevenLabs: gera a voz do engenheiro (nos planos pagos); recebe só o texto a dizer, que pode ter números da sessão e do teu carro.",
            "GitHub: é de lá que descarregas a app para Windows e que ela recebe as atualizações e, uma vez, o ficheiro que percebe os teus pedidos por voz; recebe o teu IP. Até à versão 0.2.4, esse ficheiro vem do Hugging Face, que também recebe o teu IP. O que dizes à app não sai do teu PC.",
            "Stripe: trata dos pagamentos das subscrições; recebe o teu e-mail, o país e o que escreveres no pagamento (nome, morada de faturação, cartão e o número de contribuinte, se o indicares). Nós não vemos o número do cartão: guardamos só o plano, o estado, as datas e os identificadores do Stripe.",
            "ifthenpay e Eupago (Multibanco e MB WAY; só o que estiver ativo no teu país): recebem o número da compra, o valor e, no MB WAY, o número de telemóvel que indicares. Como instituições de pagamento, respondem também pelos dados que tratam.",
            "Faturação: o nome, a morada, o contribuinte (se o indicares), o e-mail e o valor vão para o nosso programa de faturação, para o contabilista e para a Autoridade Tributária, no que a lei exige.",
            "Meta Platforms Ireland, Google Ireland e TikTok Technology Limited: os que estiverem ativados recebem, só se aceitares os pixels no banner de cookies, o endereço da página pública visitada, dados técnicos do browser e o IP, para medirmos os nossos anúncios (ver a Política de Cookies). Desligados por omissão. Pela recolha destes dados neste site respondemos nós em conjunto com eles; pelo que fazem depois, respondem eles. Podem tratá-los fora da União Europeia.",
            "O fornecedor do teu browser (por exemplo, a Google no Chrome), se usares o microfone no debrief: é o browser que converte a tua voz em texto, e pode enviá-la ao seu fornecedor. Nós recebemos só o texto que decidires enviar.",
          ],
          "Alguns destes prestadores podem tratar dados fora do Espaço Económico Europeu; nesses casos aplicam-se as garantias previstas no RGPD (decisões de adequação ou cláusulas contratuais-tipo). Podes pedir-nos mais informação sobre as garantias de cada um.",
        ],
      },
      {
        t: "5. Durante quanto tempo",
        p: [
          [
            "Conta, sessões e debrief: enquanto a conta existir.",
            "Clips: até os apagares ou apagares a conta. Quando o espaço do teu plano enche, deixamos de guardar clips novos e não apagamos nenhum sozinho.",
            "Relatórios de erro da app: 90 dias.",
            "Códigos de proteção contra abusos (IP e e-mail em hash): até 3 dias.",
            "O som das respostas do engenheiro fica guardado sem qualquer identificação tua, para não ser gerado duas vezes; não é apagado quando apagas a conta. Não tem prazo definido.",
          ],
          "Quando apagas a conta no site, apagamos logo a conta, o perfil, as sessões, os ficheiros das voltas, os clips e o resto dos teus dados; as equipas de que és dono passam a outro membro (ou são apagadas, se não houver mais ninguém). Se o pedires por e-mail, fazemo-lo no prazo de um mês. Fica só o que a lei nos obriga a guardar: as faturas, durante 10 anos, no nosso programa de faturação e no Stripe. Se ainda faltar emitir uma fatura tua, guardamos o nome, o contribuinte, a morada e o e-mail até a emitirmos. O registo do pagamento fica sem ligação a ti. As cópias de segurança do nosso prestador podem ainda conter os dados até serem substituídas por outras mais recentes, sem serem usadas.",
        ],
      },
      {
        t: "6. Os teus direitos",
        p: [
          "Tens direito de acesso, retificação, apagamento, portabilidade (receber os teus dados num formato comum), limitação e oposição. Para qualquer um, escreve para {EMAIL_PRIVACIDADE}; respondemos no prazo de um mês.",
          "No site já podes: tornar a licença pública ou privada, retirar setups partilhados, retirar pedidos de língua, desligar PCs, ver, descarregar e apagar os teus clips, exportar os teus dados (em O meu plano → Exportar os meus dados), corrigir o nome, o apelido, o nome público e a morada (em O meu plano → O meu perfil) e apagar a conta. Para corrigir a data de nascimento ou mudar o país da morada, escreve-nos.",
          "Podes apresentar queixa à autoridade de proteção de dados: em Portugal, a CNPD (www.cnpd.pt); em Espanha, a AEPD (www.aepd.es); noutro país da União Europeia, a do teu país; no Brasil, a ANPD (www.gov.br/anpd), ao abrigo da LGPD.",
        ],
      },
      {
        t: "7. Segurança",
        p: ["Ligações cifradas, entrada sem palavra-passe (link por e-mail), verificação em dois passos obrigatória na administração, e regras na base de dados que impedem cada conta de ver os dados das outras, salvo o descrito na secção 4."],
      },
      { t: "8. Menores", p: ["O serviço é só para quem tem 16 anos ou mais. Pedimos a data de nascimento no registo e não deixamos criar conta abaixo dos 16 anos."] },
      { t: "9. Alterações", p: ["Se mudarmos esta política de forma importante, avisamos no site ou por e-mail antes de a mudança entrar em vigor."] },
    ],
  },

  cookies: {
    titulo: "Política de Cookies",
    resumo: "Os cookies e o armazenamento que o site usa. Os necessários funcionam sempre; os pixels de publicidade e medição só com o teu consentimento.",
    secoes: [
      {
        t: "1. O que usamos",
        p: [
          "Estes cookies e este armazenamento são necessários para o site funcionar, por isso não precisam do teu consentimento:",
          [
            "Sessão (cookies \"sb-…\"): mantêm-te com sessão iniciada depois de entrares. Duram até saíres ou, no máximo, 400 dias.",
            "Língua (\"lapsmate-lingua\"): lembra a língua da última página que abriste. Dura 1 ano.",
            "Tema (\"lapsmate-tema\"): lembra se escolheste o tema claro ou escuro. Dura 1 ano.",
            "Modo da página da sessão (\"lapsmate-analise\"): lembra se escolheste o modo simples ou o avançado. Dura 1 ano.",
            "Armazenamento local do browser: lembra se recolheste a barra lateral do painel e se ligaste \"ler em voz alta\" no debrief. Fica no teu browser até o limpares.",
            "Cloudflare Turnstile: nas páginas de entrar e de registo, a verificação anti-robôs da Cloudflare pode usar cookies ou dados técnicos do browser para distinguir pessoas de programas automáticos.",
            "Escolha sobre os pixels (\"lapsmate-consentimento\"): lembra se aceitaste ou recusaste os pixels da secção 2. Guarda também que pixels estavam ativos quando aceitaste. Dura 6 meses; depois, ou se ligarmos um pixel novo, voltamos a perguntar.",
          ],
        ],
      },
      {
        t: "2. Pixels de publicidade e medição (só com consentimento)",
        p: [
          "Estão desligados por omissão e só carregam se aceitares no banner, que tem «Aceitar» e «Recusar» com o mesmo destaque. Mesmo aceites, só contam visitas nas páginas públicas (página inicial, registo e textos legais), nunca nas páginas da tua conta. Podes mudar a escolha a qualquer momento nesta página; se recusares, deixam de funcionar logo e apagamos os cookies deles neste site.",
          [
            "Pixel da Meta (Meta Platforms Ireland), se estiver ativado: mede as visitas que chegam dos nossos anúncios no Facebook e no Instagram. Cookies \"_fbp\" e \"_fbc\" (até 90 dias).",
            "Etiqueta do Google (Google Ireland), se estiver ativada: mede as visitas que chegam dos nossos anúncios no Google e conta as visitas às páginas. Cookies \"_ga\" e \"_ga_…\" (até 2 anos) e \"_gcl_…\" (até 90 dias).",
            "Pixel do TikTok (TikTok Technology Limited, Irlanda), se estiver ativado: mede as visitas que chegam dos nossos anúncios no TikTok. Cookies \"_ttp\", \"_tt_enable_cookie\" e \"ttcsid…\" (até 13 meses) e armazenamento local do browser.",
            "O que recebem: o endereço da página pública visitada (o Google sem parâmetros; a Meta e o TikTok leem o endereço completo), dados técnicos do browser e o IP, que tratam também segundo as suas próprias políticas. Não lhes enviamos o teu e-mail nem dados da conta.",
          ],
        ],
      },
      {
        t: "3. Como os controlar",
        p: ["Podes apagar os cookies e o armazenamento local nas definições do teu browser. Se apagares os cookies de sessão, tens de voltar a entrar."],
      },
    ],
  },
};
