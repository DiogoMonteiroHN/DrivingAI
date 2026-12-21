import type { TextosLegais } from "./tipos";

// PT-BR (a partir do texto base PT-PT). Rascunho por rever por um jurista.
export const br: TextosLegais = {
  rascunho:
    "Rascunho a ser revisado por um advogado. Este texto ainda não foi validado juridicamente e pode mudar antes do lançamento. Os campos entre [ ] ainda não foram preenchidos.",
  versao: "Versão {VERSAO} (rascunho)",
  marcadores: {
    EMPRESA: "[NOME DA EMPRESA]",
    NIF: "[NÚMERO FISCAL]",
    MORADA: "[ENDEREÇO DA SEDE]",
    EMAIL: "[E-MAIL DE CONTATO]",
    EMAIL_PRIVACIDADE: "[E-MAIL DE PRIVACIDADE]",
    RAL: "[ENTIDADE DE RESOLUÇÃO ALTERNATIVA DE LITÍGIOS]",
  },
  nav: { termos: "Termos de Uso", privacidade: "Política de Privacidade", cookies: "Política de Cookies", rotulo: "Documentos legais" },

  termos: {
    titulo: "Termos de Uso",
    resumo: "As regras para usar o LapsMate: o que é o serviço, o que você pode e não pode fazer, e os seus direitos.",
    secoes: [
      { t: "1. Quem somos", p: ["O LapsMate é um serviço de {EMPRESA}, número fiscal {NIF}, com sede em {MORADA} (\"nós\"). Contato: {EMAIL}."] },
      {
        t: "2. Aceitação",
        p: [
          "Ao criar uma conta, você aceita estes Termos e a Política de Privacidade. Guardamos na sua conta a versão que você aceitou e a data.",
          "Se mudarmos algo importante, avisaremos no site ou por e-mail antes de a mudança entrar em vigor e pediremos que você aceite a nova versão.",
        ],
      },
      {
        t: "3. O serviço",
        p: [
          [
            "Um app para Windows que lê a telemetria que os jogos compatíveis publicam (hoje, o F1 25) e dá orientações por voz enquanto você dirige, com uma tela ao vivo que roda só no seu PC.",
            "Um site com as suas sessões, voltas, curva a curva, desafios, programas de treino, licença do piloto, biblioteca de setups da comunidade e, nos planos pagos, o debrief com o engenheiro.",
          ],
          "O LapsMate é uma ferramenta de treino para simuladores. As orientações são sugestões: você é responsável pela sua pilotagem, pelo seu equipamento e por cumprir as regras de cada jogo, servidor ou liga.",
          "O app nunca lê nem altera a memória dos jogos: usa só a telemetria que eles publicam.",
          "Não somos afiliados ao Formula One Group, à FIA, à EA, à iRacing, à Kunos Simulazioni nem a outros titulares. Os nomes dos jogos servem só para indicar compatibilidade.",
        ],
      },
      {
        t: "4. A sua conta",
        p: [
          [
            "Você precisa ter pelo menos 16 anos.",
            "Por enquanto, o serviço só está disponível para quem mora num país da União Europeia ou no Brasil.",
            "Os dados informados no cadastro precisam ser verdadeiros. A conta é pessoal.",
            "Você entra com um link enviado para o seu e-mail (não há senha). Você é responsável por manter seguro o acesso ao seu e-mail.",
          ],
        ],
      },
      {
        t: "5. Planos e pagamentos",
        p: [
          "O plano grátis está disponível. Os planos pagos (Pro e Equipe) e os pagamentos ainda não estão abertos.",
          "Antes de abrirem, estes Termos serão atualizados com os preços, a renovação, o cancelamento e o seu direito de arrependimento (7 dias no Brasil; 14 dias na União Europeia), e você precisará aceitá-los antes de pagar.",
        ],
      },
      {
        t: "6. O engenheiro com inteligência artificial",
        p: [
          "O debrief no site usa um modelo de inteligência artificial para responder. As respostas são geradas automaticamente a partir dos dados das suas sessões e podem estar erradas: confirme as sugestões de setup na pista antes de confiar nelas.",
          "As orientações na pista são feitas por regras no app, a partir da telemetria, e também podem errar.",
        ],
      },
      {
        t: "7. Uso aceitável",
        p: [
          "Você não pode: usar o serviço para trapacear ou violar as regras dos jogos; tentar acessar dados de outros usuários; atacar ou sobrecarregar o serviço; fazer engenharia reversa do serviço na nuvem; revender o acesso; compartilhar setups, textos ou nomes ilegais, ofensivos ou de terceiros sem direito.",
        ],
      },
      {
        t: "8. O que você compartilha",
        p: [
          "Os setups que você compartilha na biblioteca e o cartão público da sua licença (se você ativá-lo) continuam sendo seus. Você nos dá uma licença gratuita para mostrá-los no serviço, com o seu nome público, enquanto estiverem compartilhados.",
          "Você pode retirar um setup compartilhado ou tornar a licença privada a qualquer momento. Quem já copiou os valores de um setup continua com eles depois que você o retirar. O que fica público está na seção 4 da Política de Privacidade.",
        ],
      },
      {
        t: "9. Licença do piloto",
        p: ["A licença do piloto e os seus indicadores são calculados automaticamente a partir das suas sessões. São indicadores de treino, sem valor oficial em nenhuma federação ou competição."],
      },
      {
        t: "10. Software e marca",
        p: ["O código do app está publicado sob a licença FSL-1.1-ALv2. O nome LapsMate, o logotipo e a identidade visual são nossos. O serviço na nuvem é nosso. [A CONFIRMAR com o advogado: titular dos direitos autorais do código.]", "O traçado real das pistas no mapa vem do OpenStreetMap (© colaboradores do OpenStreetMap) e está disponível sob a Open Database License (ODbL) 1.0. Os traçados que preparamos a partir dele não são nossos: estão sob a mesma licença e qualquer pessoa pode baixá-los em /dados/pistas-osm.json. Mais informações em openstreetmap.org/copyright."],
      },
      {
        t: "11. Disponibilidade",
        p: ["Fazemos o possível para o serviço estar sempre disponível, mas pode haver interrupções (manutenção, falhas ou atualizações dos jogos que mudem a telemetria). Não controlamos os jogos nem o que eles publicam."],
      },
      {
        t: "12. Responsabilidade",
        p: ["Na medida permitida por lei, não somos responsáveis por resultados em corridas, perda de pontos ou ratings nos jogos, sanções de terceiros ou danos indiretos. Nada nestes Termos limita os direitos que a lei garante a você como consumidor, incluindo o Código de Defesa do Consumidor."],
      },
      {
        t: "13. Fim da conta",
        p: [
          "Você pode excluir a sua conta a qualquer momento no site, em Meu plano → Excluir a conta, ou pedir por e-mail para {EMAIL_PRIVACIDADE}. Se você tiver uma assinatura, ela é cancelada na hora, sem novas cobranças e sem reembolso automático do tempo já pago.",
          "Podemos suspender ou encerrar contas que violem estes Termos, avisando você quando for possível.",
        ],
      },
      {
        t: "14. Lei aplicável e conflitos",
        p: [
          "Estes Termos são regidos pela lei portuguesa, sem prejuízo das normas que protegem você como consumidor no país onde mora.",
          "Em caso de conflito de consumo, você pode recorrer a uma entidade de resolução alternativa de litígios: {RAL}.",
          [
            "No Brasil: o consumidor.gov.br e o Procon do seu estado.",
            "Em Portugal: o Livro de Reclamações Eletrônico (www.livroreclamacoes.pt) e www.consumidor.gov.pt.",
            "Na Espanha: as juntas arbitrais de consumo.",
          ],
        ],
      },
    ],
  },

  privacidade: {
    titulo: "Política de Privacidade",
    resumo: "Que dados guardamos, para quê, quem os vê, por quanto tempo e como você exerce os seus direitos.",
    secoes: [
      { t: "1. Controlador dos dados", p: ["{EMPRESA}, número fiscal {NIF}, {MORADA}. Contato para privacidade: {EMAIL_PRIVACIDADE}."] },
      {
        t: "2. Que dados guardamos",
        p: [
          [
            "Conta: o seu e-mail (para você entrar com um link), nome, sobrenome, data de nascimento (para confirmar que você tem 16 anos; não pode ser alterada depois), nome público, idioma, endereço (país, rua, número, complemento, CEP, cidade e estado) e a versão e a data em que você aceitou os Termos e a Política de Privacidade. O endereço serve para confirmar que você está num país onde o serviço está disponível. [A CONFIRMAR com o advogado: finalidade do endereço completo (rua e número).]",
            "Convites: o seu código de convite e, se você criou conta pelo link de outro piloto, quem convidou você. O convite fica registrado quando você cria a conta por esse link. Quem convida só vê quantos pilotos criaram conta pelo link dele, nunca quem (mas, se enviou só para uma pessoa, pode deduzir).",
            "Beta fechado (só se você se inscrever): os jogos escolhidos, o texto opcional da inscrição, a data do consentimento, a decisão (e até quando) e o feedback que você enviar. Serve para escolher os pilotos do beta e melhorar o produto; a base legal é o seu consentimento. Só o Super Admin vê. Se você for recusado ou o beta terminar, a inscrição fica até você sair ou apagar a conta. Ao sair do beta, a inscrição e o feedback são apagados. Guardamos também um registro de cada decisão (seu nome público, a decisão e a data), para sabermos quem deu o acesso às funções pagas; ele é apagado com a conta. Nunca usamos seu feedback publicamente sem pedir outra autorização. [A CONFIRMAR com o advogado: base legal e prazos do beta e do feedback.]",
            "Avaliação do LapsMate (só se você avaliar; pedimos 30 dias depois da primeira sessão enviada): as estrelas, a frase opcional, os números da sua melhora calculados a partir das suas voltas (jogo, pista, carro, condição, a melhor volta da primeira semana e a melhor de todas), as datas, se você autorizou mostrá-la no site e a data dessa autorização, e se nossa equipe a publicou ou não (com a data). Guardamos também quando você escolhe \"Agora não\" e quantas vezes. A média de todas as avaliações é publicada, sem nomes. Se você retirar a autorização, a avaliação sai do site na hora; ela é apagada com a conta. [A CONFIRMAR com o jurista: prazos e informação sobre avaliações.]",
            "Sessões enviadas pelo app, se você conectar a conta: jogo, pista, carro, tipo de sessão e condições; por volta, os tempos, os setores, se é válida, os microssetores e o traçado; um arquivo por volta com a distância, o tempo, a velocidade, o acelerador, o freio, o volante e a marcha; medidas por curva; o setup do carro; e um resumo da sessão (quilômetros, incidentes, contatos, saídas de pista, acidentes, punições, voltas anuladas e número de adversários).",
            "Clipes dos melhores momentos (só se você os ativar no app; ficam desativados por padrão): vídeos curtos (cerca de 15 a 20 segundos, 720p, sem som) só da janela do jogo, gravados quando a telemetria detecta um bom momento (volta recorde, melhor curva), com o tipo de momento, a duração, o tamanho, a data e se é favorito. Nunca a tela inteira, outras janelas nem o som. Ficam primeiro no seu PC; com o app conectado à conta, seguem depois da sessão para o seu espaço privado na nuvem e saem do PC. Só você os vê (nem os colegas de equipe); compartilhar ainda não existe. [A CONFIRMAR com o jurista: base legal e informação sobre imagens de outros pilotos que apareçam no jogo.]",
            "Preferências do engenheiro (quando e como ele fala) e os PCs conectados à conta (país aproximado, versão do app e data).",
            "Debrief: as mensagens que você escreve ao engenheiro, as respostas dele e as decisões combinadas.",
            "Pedidos de um idioma novo: o idioma, o país e o comentário que você deixar.",
            "Calculado a partir das suas sessões: a licença do piloto e o histórico de pontos, o progresso, os desafios e os avisos do painel. Também as avaliações e cópias de setups da biblioteca e o uso da voz gerada (caracteres por dia, para medir custos).",
            "Relatórios de erro do app: um identificador aleatório do PC, a versão do app e do sistema, o tipo e a mensagem do erro, a descrição que você escrever e o registro técnico dos últimos minutos, limpos de dados pessoais antes do envio. São enviados automaticamente; ainda não há opção para desativá-los (se não quiser enviá-los, escreva para nós).",
            "Proteção contra abusos: para limitar pedidos, usamos o IP e o e-mail só na forma de um código irreversível (hash com uma chave secreta e a data do dia), apagado em até 3 dias. Os nossos prestadores (Supabase, Vercel, Cloudflare) registram o IP nos seus registros técnicos durante [PRAZO A CONFIRMAR].",
          ],
          "Não gravamos a sua voz. Não temos senhas. Os pagamentos são tratados pelo Stripe (veja acima): nunca vemos nem guardamos os dados do cartão. Pixels de publicidade e medição só com o seu consentimento (veja a Política de Cookies).",
        ],
      },
      {
        t: "3. Para que usamos e com que base legal",
        p: [
          [
            "Prestar o serviço (conta, análise das sessões, voz do engenheiro, debrief, licença, equipe, biblioteca de setups): execução de contrato (RGPD, art. 6.º, n.º 1, b; LGPD, art. 7.º, V).",
            "Confirmar a idade e o país: execução de contrato e cumprimento de obrigação legal.",
            "Segurança, prevenção de abusos e correção de erros do app: legítimo interesse (RGPD, art. 6.º, n.º 1, f; LGPD, art. 7.º, IX).",
            "Publicar sua avaliação no site: seu consentimento, dado à parte, que você pode retirar quando quiser (LGPD, art. 7.º, I; RGPD, art. 6.º, n.º 1, a). Sem ele, a avaliação só conta para a média.",
          ],
          "Não fazemos publicidade personalizada nem vendemos dados.",
        ],
      },
      {
        t: "4. Quem vê os seus dados",
        p: [
          [
            "Você.",
            "Colegas de equipe: enquanto estiverem na mesma equipe, veem o seu nome público, as suas sessões, voltas, telemetria, curvas e progresso feitos desde que estão juntos. O nome real nunca.",
            "Quem está conectado: as voltas que você abrir para estudo (a pista, o carro, a condição, o tempo e a telemetria dessa volta: velocidade, pedais, volante e marchas), com o seu nome público; nunca o setup, o combustível, os flashbacks nem as suas outras voltas. Você pode fechá-las a qualquer momento.",
            "Qualquer pessoa, mesmo sem conta: os setups que você compartilhar na biblioteca (os valores do setup, o jogo, o carro, a pista, a condição, a temperatura, o tipo, o tempo da volta, as avaliações e as cópias, com o seu nome público) e, se você tornar a licença pública, o seu nome público, o nível, os pontos e os indicadores. Na sua página pública e nos rankings, só o que você ligar em \"Página pública\" (tudo desligado por padrão): a melhor e/ou a última volta em cada pista, com a condição, as datas, a licença e o país. Na página de avaliações, só se você autorizar à parte e depois de nossa equipe a ler: seu nome público, as estrelas, a frase, os números da sua melhora (pista, condição e os dois tempos) e o mês da autorização. Os mecanismos de busca podem guardar cópias por algum tempo depois de a avaliação sair do site.",
            "A nossa equipe de administração, só no que for necessário para o serviço, com verificação em duas etapas obrigatória.",
          ],
          "Prestadores de serviços que tratam dados em nosso nome:",
          [
            "Supabase: banco de dados, autenticação e envio dos e-mails com o link de entrada. [A CONFIRMAR: fornecedor de envio de e-mails, se passarmos a usar um próprio.]",
            "Vercel: hospedagem do site.",
            "Cloudflare (Turnstile): verificação antirrobô nas páginas de entrar e de cadastro; recebe dados técnicos do seu navegador.",
            "komoot (Photon): recebe só o código postal e a cidade, para validar o endereço na União Europeia.",
            "ViaCEP: recebe só o CEP, para validar o endereço no Brasil.",
            "Anthropic: gera as respostas do debrief; recebe os dados da sessão, as decisões de debriefs anteriores na mesma pista, o estado dos seus programas de treino (com datas) e a conversa, sem o seu nome nem o seu e-mail.",
            "ElevenLabs: gera a voz do engenheiro (nos planos pagos); recebe só o texto a ser dito.",
            "Stripe: cuida dos pagamentos das assinaturas (por enquanto só em modo de teste, sem cobranças); recebe o seu e-mail, o país e o que você escrever no pagamento (nome, endereço de cobrança, cartão e o número de contribuinte, se você informar). Nós não vemos o número do cartão: guardamos só o plano, o status, as datas e os identificadores do Stripe.",
            "Meta Platforms Ireland, Google Ireland e TikTok Technology Limited: os que estiverem ativados recebem, só se você aceitar os pixels no banner de cookies, o endereço da página pública visitada, dados técnicos do navegador e o IP, para medirmos nossos anúncios (veja a Política de Cookies). Desligados por padrão. [A CONFIRMAR com o jurista: responsabilidade conjunta e transferências para fora da UE.]",
            "O fornecedor do seu navegador (por exemplo, o Google no Chrome), se você usar o microfone no debrief: é o navegador que converte a sua voz em texto, e pode enviá-la ao seu fornecedor. Nós recebemos só o texto que você decidir enviar.",
          ],
          "Alguns destes prestadores podem tratar dados fora do Brasil e do Espaço Econômico Europeu; nesses casos aplicam-se as garantias previstas no RGPD e na LGPD (decisões de adequação ou cláusulas contratuais-padrão). [A CONFIRMAR: contrato de tratamento de dados e garantias de cada prestador.]",
        ],
      },
      {
        t: "5. Por quanto tempo",
        p: [
          [
            "Conta, sessões e debrief: enquanto a conta existir.",
            "Clipes: até você os apagar ou excluir a conta. Quando o espaço do seu plano enche, deixamos de guardar clipes novos e não apagamos nenhum automaticamente. [A CONFIRMAR com o jurista: prazo máximo de conservação dos clipes.]",
            "Relatórios de erro do app: 90 dias.",
            "Códigos de proteção contra abusos (IP e e-mail em hash): até 3 dias.",
            "O áudio das respostas do engenheiro fica guardado sem nenhuma identificação sua, para não ser gerado duas vezes; não é apagado quando você exclui a conta. [PRAZO A CONFIRMAR]",
          ],
          "Quando você exclui a conta no site, excluímos na hora a conta, o perfil, as sessões, os arquivos das voltas, os clipes e o resto dos seus dados; as equipes de que você é dono passam para outro membro (ou são excluídas, se não houver mais ninguém). Se você pedir por e-mail, fazemos isso em até um mês. Fica só o que a lei nos obriga a guardar: as faturas das assinaturas, no Stripe, pelo prazo legal [PRAZO A CONFIRMAR com o contador]. As cópias de segurança do nosso provedor ainda podem conter os dados por [PRAZO A CONFIRMAR], sem serem usadas.",
        ],
      },
      {
        t: "6. Os seus direitos",
        p: [
          "Você tem direito de acesso, correção, exclusão, portabilidade (receber os seus dados num formato comum), limitação e oposição, além dos demais direitos do art. 18 da LGPD. Para qualquer um deles, escreva para {EMAIL_PRIVACIDADE}; respondemos em até um mês.",
          "No site você já pode: tornar a licença pública ou privada, retirar setups compartilhados, retirar pedidos de idioma, desconectar PCs, ver, baixar e apagar seus clipes, exportar seus dados (em Meu plano → Exportar meus dados), corrigir o nome, o sobrenome, o nome público e o endereço (em Meu plano → Meu perfil) e excluir a conta. Para corrigir a data de nascimento ou mudar o país do endereço, escreva para a gente.",
          "Você pode apresentar reclamação à autoridade de proteção de dados: no Brasil, a ANPD (www.gov.br/anpd); em Portugal, a CNPD (www.cnpd.pt); na Espanha, a AEPD (www.aepd.es); em outro país da União Europeia, a do seu país.",
        ],
      },
      {
        t: "7. Segurança",
        p: ["Conexões criptografadas, entrada sem senha (link por e-mail), verificação em duas etapas obrigatória na administração, e regras no banco de dados que impedem cada conta de ver os dados das outras, salvo o descrito na seção 4."],
      },
      { t: "8. Menores", p: ["O serviço é só para quem tem 16 anos ou mais. Pedimos a data de nascimento no cadastro e não deixamos criar conta abaixo dos 16 anos."] },
      { t: "9. Alterações", p: ["Se mudarmos esta política de forma importante, avisaremos no site ou por e-mail antes de a mudança entrar em vigor."] },
    ],
  },

  cookies: {
    titulo: "Política de Cookies",
    resumo: "Os cookies e o armazenamento que o site usa. Os necessários funcionam sempre; os pixels de publicidade e medição só com o seu consentimento.",
    secoes: [
      {
        t: "1. O que usamos",
        p: [
          "Estes cookies e este armazenamento são necessários para o site funcionar, por isso não precisam do seu consentimento:",
          [
            "Sessão (cookies \"sb-…\"): mantêm você conectado depois de entrar. Duram até você sair ou, no máximo, 400 dias.",
            "Idioma (\"lapsmate-lingua\"): lembra o idioma da última página que você abriu. Dura 1 ano.",
            "Tema (\"lapsmate-tema\"): lembra se você escolheu o tema claro ou escuro. Dura 1 ano.",
            "Armazenamento local do navegador: lembra se você recolheu a barra lateral do painel e se ativou \"ler em voz alta\" no debrief. Fica no seu navegador até você limpá-lo.",
            "Cloudflare Turnstile: nas páginas de entrar e de cadastro, a verificação antirrobô da Cloudflare pode usar cookies ou dados técnicos do navegador para distinguir pessoas de programas automáticos.",
            "Escolha sobre os pixels (\"lapsmate-consentimento\"): lembra se você aceitou ou recusou os pixels da seção 2. Guarda também quais pixels estavam ativos quando você aceitou. Dura 6 meses; depois, ou se ligarmos um pixel novo, perguntamos de novo.",
          ],
        ],
      },
      {
        t: "2. Pixels de publicidade e medição (só com consentimento)",
        p: [
          "Ficam desligados por padrão e só carregam se você aceitar no banner, que tem \"Aceitar\" e \"Recusar\" com o mesmo destaque. Mesmo aceitos, só contam visitas nas páginas públicas (página inicial, cadastro e textos legais), nunca nas páginas da sua conta. Você pode mudar a escolha a qualquer momento nesta página; se recusar, eles param na hora e apagamos os cookies deles neste site. [A CONFIRMAR com o jurista: escolha única para publicidade e medição, em vez de uma por finalidade.]",
          [
            "Pixel da Meta (Meta Platforms Ireland), se estiver ativado: mede as visitas que chegam dos nossos anúncios no Facebook e no Instagram. Cookies \"_fbp\" e \"_fbc\" (até 90 dias).",
            "Tag do Google (Google Ireland), se estiver ativada: mede as visitas que chegam dos nossos anúncios no Google e conta as visitas às páginas. Cookies \"_ga\" e \"_ga_…\" (até 2 anos) e \"_gcl_…\" (até 90 dias).",
            "Pixel do TikTok (TikTok Technology Limited, Irlanda), se estiver ativado: mede as visitas que chegam dos nossos anúncios no TikTok. Cookies \"_ttp\", \"_tt_enable_cookie\" e \"ttcsid…\" (até 13 meses [A CONFIRMAR]) e armazenamento local do navegador.",
            "O que recebem: o endereço da página pública visitada (o Google sem parâmetros; a Meta e o TikTok leem o endereço completo), dados técnicos do navegador e o IP, que tratam também segundo as próprias políticas. Não enviamos seu e-mail nem dados da conta. [A CONFIRMAR com o jurista: prazos dos cookies e transferências para fora da UE.]",
          ],
        ],
      },
      {
        t: "3. Como controlá-los",
        p: ["Você pode apagar os cookies e o armazenamento local nas configurações do seu navegador. Se apagar os cookies de sessão, terá de entrar de novo."],
      },
    ],
  },
};
