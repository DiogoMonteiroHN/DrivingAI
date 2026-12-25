# Um PC ligado continua ligado quando se entra com o código (2FA)

**Base e site em produção desde 25/12/2026 (#470); falta a parte da app.** Migração [`20261220061000_pc_ligado_com_2fa.sql`](../supabase/migrations/20261220061000_pc_ligado_com_2fa.sql), testes em [`660_pc_ligado_com_2fa.sql`](../supabase/tests/660_pc_ligado_com_2fa.sql) e no passo `pc-ligado-2fa` do e2e. Ordem e conferência em [`ESTADO.md`](ESTADO.md).

## O problema

Quando o piloto escreve o código no site, o servidor de Auth apaga todas as outras sessões da conta que só fizeram o primeiro passo (`aal1`). A sessão de um PC ligado é sempre `aal1`. O PC ficava desligado, a app pedia para ligar outra vez e "Os meus PCs" continuava a mostrá-lo como ligado.

## A solução

Um gatilho em `auth.sessions` (`manter_pc_ligado`) não deixa apagar a sessão de um PC quando as três coisas são verdade:

1. **É por causa do código.** Nesta mesma transação, o Auth aceitou um código desta conta. Ele aceita o código e apaga as sessões na mesma transação (lido no código do Auth e provado no e2e, versão 2.197.0). Mais nenhuma razão para apagar sessões tem esta marca.
2. **O PC foi confirmado com os dois passos.** Cada PC guarda os fatores (apps de autenticação) que a conta tinha quando o piloto o confirmou no site. Pelo menos um ainda tem de ser da conta.
3. **A sessão ainda se renova.** Se o Auth já a invalidou (um token antigo usado outra vez: há uma cópia), o PC já não volta com ela. Segurá-la só deixava quem copiou ler e escrever até o token de acesso acabar.

Na dúvida ou com um erro, a sessão apaga-se: o PC pede para ligar outra vez, como até aqui.

"Os meus PCs" passa a perguntar à base de dados (`meus_pcs()`) se a sessão de cada PC ainda se consegue renovar. Se não, diz "Desligado", explica o que fazer e deixa tirá-lo da lista. Se sim, diz o dia em que o PC renovou a sessão pela última vez. Ao ligar um PC, os que já não se renovam saem da lista, e a sessão que ainda sobrar acaba.

**"Ligado" é o que o servidor sabe.** Não sabe o que o PC tem guardado, por isso a lista pode dizer "ligado" a um PC que já não volta sozinho (casos na tabela). Aí a app pede para ligar outra vez. A página diz o que fazer: desligar o PC na lista primeiro, e só depois ligá-lo.

Na app, a partir da versão a seguir à 0.2.3 (ramo `passo/pc-ligado-2fa`), "Esquecer a conta neste PC" passa também a acabar com a sessão no servidor, se houver rede. Até lá, o PC esquecido sai com "Desligar" no site.

### Porque não uma credencial própria do PC

Era o caminho proposto: um segredo guardado no Windows, que a app trocava por uma sessão nova. Funciona, mas:

- **só servia a app nova.** O gatilho serve já a 0.2.2 e a 0.2.3, sem atualizar nada;
- **criava um segredo que não expira** e uma porta nova na internet para o trocar por sessões. O gatilho não cria nenhum dos dois;
- **obrigava a resolver outra vez** o que o Auth já resolve: rodar o segredo, respostas perdidas, dois pedidos ao mesmo tempo, cópias roubadas;
- **o PC perdia mesmo a sessão** e tinha de a recuperar. Assim nunca a perde.

O preço: o gatilho vive numa tabela do Auth. Se a base de dados for reposta noutro projeto, tem de se criar outra vez. Se o Auth mudar a forma como apaga as sessões, voltamos ao comportamento de hoje, mas com a lista certa. Nesse caso, a credencial é o plano B.

## Modelo de ameaças

| Situação | O que acontece |
|---|---|
| "Desligar" no site | Apaga a linha e a sessão. Sem a linha, o gatilho não segura nada, nem que outra entrada com o código aconteça ao mesmo tempo. |
| Ativar o 2FA | Tira os PCs ligados antes: não têm nenhum fator. Uma ligação confirmada antes e ainda por levantar também deixa de servir. |
| Desligar o 2FA e ativá-lo outra vez, ou trocar de app de autenticação | O PC sai na entrada seguinte com o código, porque o fator que o confirmou já não é da conta. Juntar uma segunda app não o tira. |
| Mudar a palavra-passe, terminar as outras sessões ou terminar todas | Desliga os PCs. **Decisão:** quem faz isto pode suspeitar de alguém na conta, por isso o lado seguro é sair tudo. O site hoje não tem nenhuma destas opções; só a API do Auth. |
| Recuperar a conta por e-mail | O link sozinho não apaga sessões, com ou sem isto. Se a palavra-passe mudar a seguir, aplica-se a linha de cima. |
| Conta apagada | As sessões e as linhas vão com ela. |
| Conta bloqueada ou suspensa no Auth | O Auth recusa renovar. O gatilho só evita apagar; não dá acesso nenhum. **Limite:** se a app tentar renovar enquanto a conta está bloqueada, esquece-a. Depois de desbloquear, tem de se ligar outra vez, e até lá a lista diz "ligado". |
| Token de renovação copiado de um PC, e o Auth dá por isso | Como até aqui: o Auth troca-o em cada uso, e um token antigo usado fora de tempo invalida a sessão, para os dois. A lista mostra o PC como desligado. Numa conta com 2FA, e com a `060000` aplicada, o token de acesso que sobra deixa de servir na entrada seguinte com o código, ou ao ligar um PC outra vez. Sem ela, dura até ao fim da hora, como hoje. **Limite:** se o token de renovação mais novo for usado nos segundos a seguir, o Auth aceita-o e a sessão continua (é o caso da linha de baixo). |
| Token de renovação copiado, e o Auth não dá por isso | **Pode acontecer.** Se a cópia renovar nos segundos a seguir (o Auth ainda aceita o último token durante o intervalo de repetição), fica ela com a sessão: o PC verdadeiro cai, a app pede para ligar outra vez e a lista continua a dizer "ligado". Se o PC e a cópia renovarem a par, podem até continuar os dois. É do Auth e já era assim, mas **muda uma coisa:** antes, a entrada seguinte com o código cortava a cópia por acaso; agora só "Desligar" a corta. Por isso, quem vir a app pedir para ligar outra vez sem razão deve desligar esse PC na lista antes de o ligar (na dúvida sobre qual é, todos). |
| Resposta perdida na rede | Quase sempre o PC recupera sozinho: repetir o pedido, logo ou mais tarde, serve. **Limite:** o Auth pode limpar os tokens já trocados (no ensaio local, com a limpeza ligada, ao fim de um dia; em produção não está confirmado). Se a resposta se perder e o PC só voltar depois disso, tem de se ligar outra vez, e até lá a lista diz "ligado". |
| Duas apps abertas, dois pedidos ao mesmo tempo | Como até aqui: o Auth aceita o mesmo token durante uns segundos, e a app só faz uma renovação de cada vez. |
| Alguém só com o primeiro passo da conta | Não ganha nada: a sessão dele não é de um PC (só o servidor escreve em `app_dispositivos`) e apaga-se como sempre. |
| Alguém com o token de um PC | Lê e envia voltas em nome do piloto, como até aqui. Não abre o site e não liga outros PCs. Com 2FA, também não vê a lista. Sem 2FA, lê na tabela o país, a versão da app e a data de cada PC do piloto, e nada mais. **Muda uma coisa:** antes, entrar no site com o código cortava-lhe o acesso por acaso. Agora corta-se em "Desligar". |
| Código de outra conta, ou por aceitar | Não segura nada: tem de ser um código aceite, desta conta. |

**Quando o acesso acaba mesmo.** Acabar com a sessão de um PC impede-o logo de renovar. O token de acesso que ele já tem só deixa logo de servir numa conta com 2FA e com a `060000` aplicada. Sem ela, ou numa conta sem 2FA, o PC ainda lê e envia até ao fim da hora, como hoje. Vale para todas as linhas em que a sessão acaba, menos a da conta apagada.

**Permissões.** O piloto não escreve em `app_dispositivos`, e só lê as quatro colunas que a página mostra (`id`, `pais`, `versao_app`, `ligado_em`): nem o id da sessão, nem os fatores. Das funções novas, só chama `meus_pcs()`, que devolve os PCs dele, pede os dois passos e só aceita uma sessão viva do site. As internas não se chamam de fora, nem com a chave de serviço. Não há tokens nem segredos novos, por isso também não há nada novo a esconder dos registos; o gatilho só regista o código do erro.

**Voltas por enviar.** Ficam na fila do PC, presas ao piloto. Nada disto lhe mexe: quem perde a sessão guarda-as e envia-as depois de ligar outra vez.

## Com o resto

- **`falta_segundo_passo()` (060000):** a sessão do PC é a mesma, continua em `app_dispositivos` e a regra continua a aceitá-la. As duas migrações podem aplicar-se por qualquer ordem; a pergunta de conferência dá zero linhas nas duas.
- **Função `ligar-app`:** não muda, não é preciso publicá-la.
- **PCs já ligados quando a migração corre:** se a sessão ainda existe, ficam com os fatores que a conta tem nesse momento. É certo porque cada código aceite apagava todas: uma sessão que sobreviveu é de depois do último. Os que já não têm sessão aparecem como desligados.

## O que não se consegue provar aqui

- Que a versão do Auth em produção faz as duas coisas na mesma transação. Prova-se depois de aplicar, com uma conta de teste (ver `ESTADO.md`).
- Os limites de sessão do painel do Supabase (Authentication → Sessions). Se algum estiver ligado, o Auth acaba com a sessão do PC quando o prazo passa. A lista só o mostra quando a sessão tem o prazo escrito nela.
- Se o Auth em produção guarda uma linha por token de renovação ou uma chave por sessão. As duas foram ensaiadas no ambiente local (a segunda com `GOTRUE_SECURITY_REFRESH_TOKEN_ALGORITHM_VERSION=2`) e em ambas o PC continua ligado depois do código. Com a chave, quando dá por uma cópia, o Auth apaga logo a sessão.
