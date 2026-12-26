# Extras da volta: texto para a Política de Privacidade (parte A aprovada e publicada)

> **A parte A (o carro do piloto) foi aprovada pelo Diogo a 25/12/2026 e está publicada** em `web/src/legal/` (pt.ts, br.ts,
> es.ts, en.ts), com a `VERSAO_LEGAL` 2026-12-26: o site pede a todos os pilotos que aceitem outra vez, e só depois disso
> o servidor guarda esses dados. Nenhum jurista a leu ainda. **A parte B (os outros carros) continua à espera da decisão do
> Diogo:** é só proposta e não está no site. O que se grava, ao pormenor, está em
> [`../formatos/EXTRAS-DA-VOLTA.md`](../formatos/EXTRAS-DA-VOLTA.md).

## O que o Diogo tem de decidir

1. ~~**A parte A está bem assim?**~~ Sim (Diogo, 25/12/2026). Lê-a em baixo, na tua língua; é palavra por palavra o que está no ramo (um teste
   falha se deixar de ser). Se mudares uma frase, muda-se aqui e em `web/src/legal/`, nas 4 línguas.
2. **E os outros carros?** São duas partes, que se podem publicar juntas ou uma de cada vez:

| Parte | O que cobre | Quando tem de estar publicada |
|---|---|---|
| **A. O teu carro** | motor, caixa, pneus, travões, bateria, desgaste e danos do carro do piloto | **antes** de sair a app 0.2.3. Já está no ramo; o servidor só guarda estes dados de quem a aceitou |
| **B. Os outros carros** | tempos, pneus, paragens e parte do traçado dos outros carros da sessão | **antes** de ligar o interruptor em Super Admin → Extras da volta. Está desligado: sem ele, a app não junta nada dos outros e o servidor recusa o quadro. Os ficheiros das voltas o servidor não os abre: quem deixa de pôr lá o traçado dos rivais é a app |

- **Se ainda não sabes o que fazer com os outros carros:** publica só a A. A 0.2.3 pode sair com o interruptor
  desligado e o site não mostra concorrentes.
- **Se já sabes que os queres:** publica A e B juntas, com um só pedido de aceitação. Publicar a B mais tarde
  é um segundo pedido a toda a gente, e a versão mínima do servidor (`extras_versao_minima()`) sobe com ela: até
  aceitarem, os extras novos esperam no PC, também os do carro do próprio.
- **Se decides que não:** fica só a A, para sempre, e apaga-se a parte dos concorrentes.

## Onde entra

1. **Secção 2 (Que dados guardamos):** um ponto novo por cada parte, a seguir a «Sessões enviadas pela app». O da
   parte A já lá está.
2. **Secção 4 (Quem vê os teus dados):** diz que os colegas de equipa veem a «telemetria». Os extras não: uma frase
   no fim desse ponto. No ramo está a que é «só com a parte A»; ao publicar a B, troca-se pela do ponto 3 de cada língua.
3. **Secção 5 (Durante quanto tempo):** não muda. Os extras ficam enquanto a conta existir e saem com ela. Já
   está assim no código (função `apagar-conta` e a base de dados). Hoje o site não tem botão para apagar uma
   sessão; se um dia tiver, os ficheiros das voltas têm de sair com ela (ver «O que o código já garante»).
4. **Secção 6 (Os teus direitos):** não muda. Já saem em «Exportar os meus dados».
5. **`VERSAO_LEGAL`** em `web/src/legal/tipos.ts`: 2026-12-26 quando saiu a parte A; hoje é 2026-12-27, a que também diz que
   alguns números do carro vão para a IA. Se o texto só for publicado noutro dia, pode ficar a data ou passar a uma mais
   nova; a do servidor (`extras_versao_minima()`, na migração `20261220058000`) nunca pode ser maior do que ela, e um teste
   guarda isso.
6. **O ecrã de aceitar** diz numa frase o que mudou (`mudou`, em cada ficheiro de língua). Junta esta mudança e a da IA,
   porque quem aceitou uma versão anterior à 2026-12-26 ainda não leu nenhuma das duas: «O que mudou: a app guarda os dados do
   teu carro em cada volta (só tu os vês) e o engenheiro de IA do debrief recebe alguns números calculados a partir deles.»

## Português (PT)

**1. Parte A**

> Dados do teu carro, se ligares a conta: por volta, as rotações, a potência do motor e do motor elétrico, as temperaturas do motor, dos pneus e dos travões, as pressões, as forças G, a energia da bateria e o modo dela, o uso da asa móvel e do modo de ultrapassagem, os pneus e o desgaste deles, os danos, o desgaste das peças do motor e o combustível. Só o que o jogo publicar.

**2. Parte B (só se o interruptor for ligado)**

> Dados dos outros carros da mesma sessão, no F1 25: a equipa, a posição, os tempos das voltas e dos setores, os pneus, as paragens, as penalizações, os avisos e se acabaram a corrida; e, de até quatro carros por volta (o da frente, o de trás, o líder e o mais rápido), a velocidade, o acelerador, o travão e a mudança ao longo da pista. De outras pessoas nunca guardamos o nome, o número nem a conta de jogo: ficam como "Carro 1", "Carro 2" e a equipa. Serve só para comparares a tua corrida. Se correste com alguém que usa o LapsMate e tens dúvidas, ou não queres que estes dados existam, escreve-nos para {EMAIL_PRIVACIDADE}.

**3. Na secção 4, no fim do ponto dos colegas de equipa**

> Os dados do teu carro (motor, pneus, travões, bateria e danos) e os dos outros carros só tu os vês.

(Só com a parte A: «Os dados do teu carro (motor, pneus, travões, bateria e danos) só tu os vês; para o debrief, alguns números já calculados a partir deles vão para a Anthropic e, na voz, para a ElevenLabs.»)

## Português (BR)

**1. Parte A**

> Dados do seu carro, se você conectar a conta: por volta, as rotações, a potência do motor e do motor elétrico, as temperaturas do motor, dos pneus e dos freios, as pressões, as forças G, a energia da bateria e o modo dela, o uso da asa móvel e do modo de ultrapassagem, os pneus e o desgaste deles, os danos, o desgaste das peças do motor e o combustível. Só o que o jogo publicar.

**2. Parte B (só se o interruptor for ligado)**

> Dados dos outros carros da mesma sessão, no F1 25: a equipe, a posição, os tempos das voltas e dos setores, os pneus, as paradas, as punições, os avisos e se terminaram a corrida; e, de até quatro carros por volta (o da frente, o de trás, o líder e o mais rápido), a velocidade, o acelerador, o freio e a marcha ao longo da pista. De outras pessoas nunca guardamos o nome, o número nem a conta de jogo: ficam como "Carro 1", "Carro 2" e a equipe. Serve só para você comparar a sua corrida. Se você correu com alguém que usa o LapsMate e tem dúvidas, ou não quer que esses dados existam, escreva para {EMAIL_PRIVACIDADE}.

**3. Na secção 4, no fim do ponto dos colegas de equipe**

> Os dados do seu carro (motor, pneus, freios, bateria e danos) e os dos outros carros, só você vê.

(Só com a parte A: «Os dados do seu carro (motor, pneus, freios, bateria e danos), só você vê; para o debrief, alguns números já calculados a partir deles vão para a Anthropic e, na voz, para a ElevenLabs.»)

## Espanhol (ES)

**1. Parte A**

> Datos de tu coche, si vinculas la cuenta: por vuelta, las revoluciones, la potencia del motor y del motor eléctrico, las temperaturas del motor, de los neumáticos y de los frenos, las presiones, las fuerzas G, la energía de la batería y su modo, el uso del alerón móvil y del modo de adelantamiento, los neumáticos y su desgaste, los daños, el desgaste de las piezas del motor y el combustible. Solo lo que publique el juego.

**2. Parte B (solo si se activa el interruptor)**

> Datos de los demás coches de la misma sesión, en F1 25: el equipo, la posición, los tiempos de vuelta y de sector, los neumáticos, las paradas, las sanciones, los avisos y si terminaron la carrera; y, de hasta cuatro coches por vuelta (el de delante, el de detrás, el líder y el más rápido), la velocidad, el acelerador, el freno y la marcha a lo largo de la pista. De otras personas nunca guardamos el nombre, el número ni la cuenta de juego: quedan como "Coche 1", "Coche 2" y el equipo. Sirve solo para que compares tu carrera. Si has corrido con alguien que usa LapsMate y tienes dudas, o no quieres que estos datos existan, escríbenos a {EMAIL_PRIVACIDADE}.

**3. En la sección 4, al final del punto de los compañeros de equipo**

> Los datos de tu coche (motor, neumáticos, frenos, batería y daños) y los de los demás coches solo los ves tú.

(Solo con la parte A: «Los datos de tu coche (motor, neumáticos, frenos, batería y daños) solo los ves tú; para el debrief, algunos números ya calculados a partir de ellos van a Anthropic y, en la voz, a ElevenLabs.»)

## Inglês (EN)

**1. Parte A**

> Your car's data, if you link your account: for each lap, engine speed, engine and electric motor power, engine, tyre and brake temperatures, tyre pressures, G-forces, battery energy and mode, use of the movable wing and of overtake mode, tyres and their wear, damage, engine component wear and fuel. Only what the game publishes.

**2. Parte B (só se o interruptor for ligado)**

> Data about the other cars in the same session, in F1 25: team, position, lap and sector times, tyres, pit stops, penalties, warnings and whether they finished; and, for up to four cars per lap (the one ahead, the one behind, the leader and the fastest), speed, throttle, brake and gear around the track. For other people we never store the name, the number or the gaming account: they appear as "Car 1", "Car 2" and the team. It is only there so you can compare your race. If you raced with someone who uses LapsMate and have questions, or do not want this data to exist, write to {EMAIL_PRIVACIDADE}.

**3. In section 4, at the end of the team mates point**

> Your car's data (engine, tyres, brakes, battery and damage) and the other cars' data are visible only to you.

(Só com a parte A: «Your car's data (engine, tyres, brakes, battery and damage) is visible only to you; for the debrief, some figures worked out from it go to Anthropic and, for the voice, to ElevenLabs.»)

## O que um jurista tem de confirmar

1. **São dados pessoais?** «Carro 7», a equipa e os tempos de uma sessão, sem nome nem número. O piloto que
   guardou a sessão pode saber quem lá estava. Assumimos que **sim**, por prudência; os textos estão escritos
   assim.
2. **Com que fundamento.** Proposta: interesse legítimo (RGPD, art. 6.º, n.º 1, alínea f; LGPD, art. 7.º, IX) para
   os outros carros, e execução do contrato para o carro do próprio, como hoje. Confirmar se é preciso uma
   ponderação por escrito, e se a secção 3 da política tem de o dizer.
3. **Informar quem não é cliente** (RGPD, art. 14.º). Não temos contacto dessas pessoas nem as conseguimos
   identificar. Confirmar se o texto na política e o e-mail chegam, com o art. 11.º e o art. 14.º, n.º 5, alínea b.
4. **Pedidos dessas pessoas.** Se alguém escrever a pedir para apagar, só o conseguimos fazer se disser em que
   sessão e que carro era, e o quadro é um só por sessão. O traçado está dentro dos ficheiros das voltas: apaga-se
   à parte, ficheiro a ficheiro, e com ele os extras do piloto nessas voltas. Confirmar o que responder.
5. **Quem escolheu «Your Telemetry: Restricted» no jogo.** O jogo esconde aos outros algumas coisas desse carro
   (desgaste, combustível, setup) e nós também não as temos. A velocidade, os pedais e os tempos o jogo
   publica-os na mesma. «Restricted» é o valor de fábrica, não é sinal de que a pessoa escolheu. Confirmar se
   chega, ou se o traçado desses carros não se deve guardar.
6. **Menores.** Um adversário pode ter menos de 16 anos e não temos como saber.
7. **Pilotos da IA.** Guardamos o número de identificação do piloto no jogo e o número do carro; são nomes de
   pessoas reais. O site **não** os mostra nem envia para o browser: diz só «Carro N» e a equipa. Confirmar que
   guardar o número não levanta problema.
8. **Nomes das equipas.** O site escreve-os como texto («Carro 7 · Ferrari»), sem logótipos nem cores. Confirmar
   com a regra de `marcas-e-licencas.md`, que para já só admite texto descritivo e não fala deste caso.
9. **Termos da EA.** Confirmar que a telemetria publicada pelo jogo se pode guardar também para os outros carros.
10. **Nova aceitação.** O site pede-a, e o servidor não guarda os dados do carro de quem ainda não aceitou.
    Confirmar se chega assim, sabendo duas coisas: a app grava-os no PC do piloto desde que se instala a 0.2.3 (o que
    não for aceite em 14 dias, apaga-se); e, com a conta ligada, tenta enviar de 2 em 2 minutos os números do carro de
    uma volta, que o servidor recusa sem guardar. Se nem isso puder sair do PC antes da aceitação, é preciso mudar a app.

## O que o código já garante

- **O servidor só guarda os dados do carro depois de o piloto aceitar esta versão da política, ou uma mais nova.** Até
  lá recusa-os com «mais tarde» e ficam no PC; depois de aceitar, seguem sozinhos em 2 minutos, no máximo, sem
  reabrir a app. Ler, exportar e apagar o que já lá está não dependem disto, e as voltas normais também não.
- Os extras são só do dono da sessão: nem os colegas de equipa nem quem vê uma volta aberta os leem.
- Os ficheiros das voltas não vão para a Anthropic, para a ElevenLabs nem para outro prestador além de onde já estão as
  sessões (Supabase e Vercel). Desde a versão 2026-12-27 (sim do Diogo a 26/12/2026; nenhum jurista a leu ainda), alguns
  **números já calculados** do carro do piloto (combustível, bateria, pneus, travões e setup) vão para a Anthropic, para o
  debrief, e, na voz, para a ElevenLabs. Só os de quem aceitou essa versão (`carroPodeIr` em `web/src/legal/tipos.ts`), e
  nunca os dos outros carros.
- A base de dados recusa qualquer chave que não esteja no contrato, e recusa o piloto e o número de um carro
  que não seja da IA.
- Desligado o interruptor: o servidor recusa o quadro logo; o traçado dos rivais deixa de ser enviado pela app em
  10 minutos, no máximo, se ela conseguir perguntar ao servidor (sem resposta, vale a última). O site não mostra o
  que já lá estivesse.
- **O servidor não garante sozinho que não entram traçados de rivais:** eles vão dentro do ficheiro da volta, que o
  servidor guarda sem o abrir. Uma app adulterada podia continuar a enviá-los, só para a pasta do próprio. Para
  o servidor os recusar é preciso mandá-los num ficheiro à parte: só se faz se o Diogo quiser.
- O que já estava guardado: o quadro fica até se apagar a sessão ou a conta. **Os ficheiros das voltas ficam até se
  apagar a conta**, mesmo que a volta ou a sessão sejam apagadas antes.
