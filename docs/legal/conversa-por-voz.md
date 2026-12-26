# Conversa por voz com o engenheiro: texto para a Política de Privacidade e os Termos (PROPOSTA)

> **PROPOSTA, por aprovar. Nada disto está publicado nem no site.** Não se mexeu em `web/src/legal/` nem na
> `VERSAO_LEGAL`. A conversa por voz nasce desligada: o Diogo pode experimentá-la sozinho sem este texto, mas **não se
> abre aos pilotos antes de ele estar publicado e aceite**. O que está marcado com **[confirmar n]** não se prova com o
> nosso código: a lista está no fim. O contrato técnico é o [`../CHAMADA.md`](../CHAMADA.md).

## O que o Diogo tem de decidir

1. **O texto está bem assim?** Lê-o em baixo, na tua língua. O que muda em relação ao que está em vigor é sobretudo
   isto: hoje o site diz que a ElevenLabs «recebe só o texto a dizer». Com a conversa por voz, recebe também a tua voz.
2. **Mandar ler a um jurista antes de abrir?** As perguntas estão no fim.
3. **Quando se publica.** Leva uma `VERSAO_LEGAL` nova, e todos os pilotos voltam a aceitar. Se nessa altura também
   quiseres publicar a parte B dos extras da volta ([`extras-da-volta.md`](extras-da-volta.md)), publica-se tudo junto,
   com um só pedido.
4. **18 anos.** O código já só deixa falar por voz quem tem 18 anos ou mais (o resto do serviço é a partir dos 16).
   Diz se é para ficar assim.

## O que se passa, em poucas palavras

| Quem | O que recebe | Para quê | Quanto tempo fica |
|---|---|---|---|
| **ElevenLabs** | a voz do piloto enquanto o microfone está aberto e o que ele escrever a meio da conversa; o texto que o engenheiro diz. O browser liga-se diretamente a ela, por isso vê também o endereço IP | passar a voz a texto e dizer as respostas | o som: pedimos que não o grave. A conversa escrita: pedimos que a apague quando acertamos os minutos, normalmente em poucos minutos, e em todo o caso ao fim de 1 dia **[confirmar 2]** |
| **Anthropic** | a conversa, já em texto; os números da sessão, também os do carro do piloto (combustível, bateria, pneus, travões, danos e setup); o que se combinou em debriefs anteriores na mesma pista com o mesmo carro; os programas de treino | escrever as respostas do engenheiro | não se sabe: não está no nosso código **[confirmar 3]** |
| **Nós (Supabase, em Paris)** | a conversa escrita, como as outras mensagens do debrief, e as decisões; de cada conversa, a data, a duração, a língua, como acabou, que especialistas podiam falar, quantas respostas houve, quanto texto a IA tratou, quanto custou e que versão do aviso se leu | mostrar o debrief e controlar os minutos e os custos | enquanto a conta existir. O som nunca cá chega |

- Não mandamos à ElevenLabs nem à Anthropic o nome, o e-mail nem o id da conta. Se o piloto os disser, vão na conversa:
  o aviso antes de começar pede que não diga dados pessoais.
- Enquanto a conversa não está acertada guardamos também os números que preparámos para ela. Saem no acerto, uns minutos
  depois de acabar; se a ElevenLabs não responder, ao fim de 1 dia.
- **Conta apagada:** sai tudo o que é nosso. Uma conversa acabada de fazer, pedimos à ElevenLabs que a apague em até 1 dia
  **[confirmar 2]**. O total de minutos e de euros do mês, de todos os pilotos juntos, fica, sem ligação a ninguém.

## Onde entra

| Documento | Secção | O que muda |
|---|---|---|
| Privacidade | 2. Que dados guardamos | o ponto «Debrief» (texto 1) e a frase «Não gravamos a tua voz» (texto 2) |
| Privacidade | 3. Para que usamos | em «Prestar o serviço», «debrief» passa a «debrief, escrito e por voz». O fundamento é uma pergunta para o jurista |
| Privacidade | 4. Quem vê os teus dados | os pontos da ElevenLabs (texto 3), da Anthropic (texto 4) e do fornecedor do browser (texto 5) |
| Privacidade | 5. Durante quanto tempo | um ponto novo (texto 6) |
| Privacidade | 6. Os teus direitos | um ponto novo (texto 7) |
| Privacidade | 8. Menores | uma frase no fim (texto 8) |
| Termos | 4. A tua conta | a mesma frase dos 18 anos (texto 8), a seguir à dos 16 |
| Termos | 6. O engenheiro com inteligência artificial | um parágrafo novo (texto 9) |
| Ecrã de aceitar | `mudou`, em cada língua | uma frase (texto 10) |

O aviso que se lê antes de falar já está no código do site e diz o mesmo, mais curto. Se um destes textos mudar, muda-se
também o aviso; e, a partir do dia em que algum piloto o tenha lido, a versão dele (`AVISO_CONVERSA`), para todos o lerem outra vez.

## Português (PT)

**1. Debrief (substitui o ponto de hoje)**

> Debrief: as mensagens que escreves ao engenheiro, as respostas dele e as decisões combinadas. Se falares com ele por voz, guardamos também, em texto, o que disseste e o que ele respondeu e, de cada conversa, a data, a duração, a língua, como acabou, que especialistas podiam falar, quantas respostas houve, quanto texto a IA tratou, quanto custou e a versão do aviso que leste. O som não.

**2. No último parágrafo da secção 2 (em vez de «Não gravamos a tua voz.»)**

> Não gravamos a tua voz: das conversas com o engenheiro fica só o texto.

**3. ElevenLabs (substitui o ponto de hoje)**

> ElevenLabs: gera a voz do engenheiro (nos planos pagos); recebe o texto a dizer, que pode ter números da sessão e do teu carro. Se falares com o engenheiro por voz, o teu browser liga-se diretamente à ElevenLabs, que recebe a tua voz enquanto o microfone estiver aberto, o que escreveres durante a conversa e o teu endereço IP. Serve para passar a tua voz a texto e dizer as respostas. Não lhe enviamos o teu nome, o teu e-mail nem a tua conta. Pedimos-lhe que não grave o som e que apague a conversa escrita depois de acabar, no máximo ao fim de 1 dia.

**4. Anthropic (substitui o ponto de hoje)**

> Anthropic: gera as respostas do debrief, escrito e por voz; recebe os dados da sessão (também dados já calculados do teu carro: combustível, bateria, pneus, travões, danos e setup; nunca os ficheiros das voltas), as decisões de debriefs anteriores na mesma pista, o estado dos teus programas de treino (com datas) e a conversa em texto, sem o teu nome nem o teu e-mail, a não ser que os digas. O som não.

**5. O fornecedor do teu browser (substitui o ponto de hoje)**

> O fornecedor do teu browser (por exemplo, a Google no Chrome), se usares o microfone para escrever no debrief: é o browser que converte a tua voz em texto, e pode enviá-la ao seu fornecedor. Nós recebemos só o texto que decidires enviar. Quando falas com o engenheiro por voz, quem o faz é a ElevenLabs.

**6. Durante quanto tempo (ponto novo)**

> Conversas por voz com o engenheiro: o texto fica no teu debrief enquanto a conta existir. Pedimos à ElevenLabs que apague a cópia dela depois de a conversa acabar, no máximo ao fim de 1 dia, mesmo que apagues a conta entretanto.

**7. Os teus direitos (ponto novo)**

> O que disseste ao engenheiro sai em «Exportar os meus dados» e é apagado com a conta. Para apagares só uma conversa, escreve para {EMAIL_PRIVACIDADE}.

**8. Menores (Privacidade, secção 8, e Termos, secção 4)**

> Falar com o engenheiro por voz é só para quem tem 18 anos ou mais.

**9. Termos, secção 6 (parágrafo novo)**

> Quando falas com o engenheiro por voz, falas com uma inteligência artificial, não com uma pessoa, e as vozes são geradas por computador. Pode perceber mal o que dizes e pode enganar-se. Não digas dados pessoais, teus ou de outras pessoas, e fala num sítio em que o microfone não apanhe mais ninguém. Os minutos por mês têm um limite, que vês antes de começar. A conversa por voz pode estar indisponível; o debrief escrito continua.

**10. O que mudou (ecrã de aceitar)**

> O que mudou: já podes falar com o engenheiro por voz. A ElevenLabs recebe a tua voz e passa-a a texto. Nós guardamos só o texto.

## Português (BR)

**1. Debrief (substitui o ponto de hoje)**

> Debrief: as mensagens que você escreve ao engenheiro, as respostas dele e as decisões combinadas. Se você falar com ele por voz, guardamos também, em texto, o que você disse e o que ele respondeu e, de cada conversa, a data, a duração, o idioma, como terminou, quais especialistas podiam falar, quantas respostas houve, quanto texto a IA processou, quanto custou e a versão do aviso que você leu. O áudio não.

**2. No último parágrafo da seção 2 (em vez de «Não gravamos a sua voz.»)**

> Não gravamos a sua voz: das conversas com o engenheiro fica só o texto.

**3. ElevenLabs (substitui o ponto de hoje)**

> ElevenLabs: gera a voz do engenheiro (nos planos pagos); recebe o texto a ser dito, que pode ter números da sessão e do seu carro. Se você falar com o engenheiro por voz, o seu navegador se conecta diretamente à ElevenLabs, que recebe a sua voz enquanto o microfone estiver aberto, o que você escrever durante a conversa e o seu endereço IP. Serve para transformar a sua voz em texto e dizer as respostas. Não enviamos a ela o seu nome, o seu e-mail nem a sua conta. Pedimos que não grave o áudio e que apague a conversa escrita depois que ela terminar, no máximo em 1 dia.

**4. Anthropic (substitui o ponto de hoje)**

> Anthropic: gera as respostas do debrief, escrito e por voz; recebe os dados da sessão (também dados já calculados do seu carro: combustível, bateria, pneus, freios, danos e setup; nunca os arquivos das voltas), as decisões de debriefs anteriores na mesma pista, o estado dos seus programas de treino (com datas) e a conversa em texto, sem o seu nome nem o seu e-mail, a não ser que você os diga. O áudio não.

**5. O fornecedor do seu navegador (substitui o ponto de hoje)**

> O fornecedor do seu navegador (por exemplo, o Google no Chrome), se você usar o microfone para escrever no debrief: é o navegador que converte a sua voz em texto, e pode enviá-la ao seu fornecedor. Nós recebemos só o texto que você decidir enviar. Quando você fala com o engenheiro por voz, quem faz isso é a ElevenLabs.

**6. Por quanto tempo (ponto novo)**

> Conversas por voz com o engenheiro: o texto fica no seu debrief enquanto a conta existir. Pedimos à ElevenLabs que apague a cópia dela depois que a conversa terminar, no máximo em 1 dia, mesmo que você apague a conta nesse meio-tempo.

**7. Os seus direitos (ponto novo)**

> O que você disse ao engenheiro sai em «Exportar meus dados» e é apagado com a conta. Para apagar só uma conversa, escreva para {EMAIL_PRIVACIDADE}.

**8. Menores (Privacidade, seção 8, e Termos, seção 4)**

> Falar com o engenheiro por voz é só para quem tem 18 anos ou mais.

**9. Termos, seção 6 (parágrafo novo)**

> Quando você fala com o engenheiro por voz, fala com uma inteligência artificial, não com uma pessoa, e as vozes são geradas por computador. Ela pode entender mal o que você diz e pode errar. Não diga dados pessoais, seus ou de outras pessoas, e fale em um lugar em que o microfone não capte mais ninguém. Os minutos por mês têm um limite, que você vê antes de começar. A conversa por voz pode estar indisponível; o debrief escrito continua.

**10. O que mudou (tela de aceitar)**

> O que mudou: agora você pode falar com o engenheiro por voz. A ElevenLabs recebe a sua voz e a transforma em texto. Nós guardamos só o texto.

## Espanhol (ES)

**1. Debrief (sustituye el punto de hoy)**

> Debrief: los mensajes que escribes al ingeniero, sus respuestas y las decisiones acordadas. Si hablas con él por voz, guardamos también, en texto, lo que dijiste y lo que te respondió y, de cada conversación, la fecha, la duración, el idioma, cómo terminó, qué especialistas podían hablar, cuántas respuestas hubo, cuánto texto procesó la IA, cuánto costó y la versión del aviso que leíste. El audio no.

**2. En el último párrafo de la sección 2 (en lugar de «No grabamos tu voz.»)**

> No grabamos tu voz: de las conversaciones con el ingeniero solo queda el texto.

**3. ElevenLabs (sustituye el punto de hoy)**

> ElevenLabs: genera la voz del ingeniero (en los planes de pago); recibe el texto que hay que decir, que puede llevar números de la sesión y de tu coche. Si hablas con el ingeniero por voz, tu navegador se conecta directamente con ElevenLabs, que recibe tu voz mientras el micrófono esté abierto, lo que escribas durante la conversación y tu dirección IP. Sirve para pasar tu voz a texto y decir las respuestas. No le enviamos tu nombre, tu correo ni tu cuenta. Le pedimos que no grabe el audio y que borre la conversación escrita cuando termine, como máximo al cabo de 1 día.

**4. Anthropic (sustituye el punto de hoy)**

> Anthropic: genera las respuestas del debrief, escrito y por voz; recibe los datos de la sesión (también datos ya calculados de tu coche: combustible, batería, neumáticos, frenos, daños y reglaje; nunca los archivos de las vueltas), las decisiones de debriefs anteriores en el mismo circuito, el estado de tus programas de entrenamiento (con fechas) y la conversación en texto, sin tu nombre ni tu correo, salvo que los digas. El audio no.

**5. El proveedor de tu navegador (sustituye el punto de hoy)**

> El proveedor de tu navegador (por ejemplo, Google en Chrome), si usas el micrófono para escribir en el debrief: es el navegador quien convierte tu voz en texto, y puede enviarla a su proveedor. Nosotros solo recibimos el texto que decidas enviar. Cuando hablas con el ingeniero por voz, de eso se encarga ElevenLabs.

**6. Durante cuánto tiempo (punto nuevo)**

> Conversaciones por voz con el ingeniero: el texto queda en tu debrief mientras exista la cuenta. Pedimos a ElevenLabs que borre su copia cuando termine la conversación, como máximo al cabo de 1 día, aunque elimines la cuenta entretanto.

**7. Tus derechos (punto nuevo)**

> Lo que le dijiste al ingeniero sale en «Exportar mis datos» y se borra con la cuenta. Para borrar solo una conversación, escribe a {EMAIL_PRIVACIDADE}.

**8. Menores (Privacidad, sección 8, y Condiciones, sección 4)**

> Hablar con el ingeniero por voz es solo para personas de 18 años o más.

**9. Condiciones, sección 6 (párrafo nuevo)**

> Cuando hablas con el ingeniero por voz, hablas con una inteligencia artificial, no con una persona, y las voces están generadas por ordenador. Puede entender mal lo que dices y puede equivocarse. No digas datos personales, tuyos ni de otras personas, y habla en un sitio donde el micrófono no recoja a nadie más. Los minutos al mes tienen un límite, que ves antes de empezar. La conversación por voz puede no estar disponible; el debrief escrito sigue funcionando.

**10. Qué ha cambiado (pantalla de aceptar)**

> Qué ha cambiado: ya puedes hablar con el ingeniero por voz. ElevenLabs recibe tu voz y la pasa a texto. Nosotros solo guardamos el texto.

## Inglês (EN)

**1. Debrief (replaces today's point)**

> Debrief: the messages you write to your engineer, its replies and the decisions agreed. If you talk to it by voice, we also keep, in writing, what you said and what it answered and, for each conversation, the date, length, language, how it ended, which specialists could speak, how many replies there were, how much text the AI processed, what it cost and the version of the notice you read. Not the audio.

**2. In the last paragraph of section 2 (instead of "We don't record your voice.")**

> We don't record your voice: we only keep the text of your conversations with the engineer.

**3. ElevenLabs (replaces today's point)**

> ElevenLabs: generates the engineer's voice (on paid plans); it receives the text to be spoken, which may include figures from the session and your car. If you talk to your engineer by voice, your browser connects directly to ElevenLabs, which receives your voice while the microphone is on, anything you type during the conversation and your IP address. It uses them to turn your voice into text and to speak the replies. We don't send it your name, your email or your account. We ask it not to record the audio and to delete the written conversation once it ends, within 1 day at most.

**4. Anthropic (replaces today's point)**

> Anthropic: generates the debrief replies, written and spoken; it receives the session data (including data already worked out from your car: fuel, battery, tyres, brakes, damage and setup; never the lap files), decisions from earlier debriefs at the same track, the status of your training programmes (with dates) and the conversation as text, without your name or email unless you say them. Not the audio.

**5. Your browser's provider (replaces today's point)**

> Your browser's provider (for example, Google in Chrome), if you use the microphone to write in the debrief: your browser turns your voice into text and may send it to its provider. We only receive the text you choose to send. When you talk to your engineer by voice, ElevenLabs does this instead.

**6. How long we keep it (new point)**

> Voice conversations with your engineer: the text stays in your debrief for as long as your account exists. We ask ElevenLabs to delete its copy once the conversation ends, within 1 day at most, even if you delete your account in the meantime.

**7. Your rights (new point)**

> What you said to your engineer is included in "Export my data" and is deleted with your account. To delete a single conversation, write to {EMAIL_PRIVACIDADE}.

**8. Children (Privacy, section 8, and Terms, section 4)**

> Talking to your engineer by voice is only for people aged 18 or over.

**9. Terms, section 6 (new paragraph)**

> When you talk to your engineer by voice, you're talking to an artificial intelligence, not a person, and the voices are computer-generated. It can mishear you and it can be wrong. Don't share personal details, yours or anyone else's, and talk somewhere the microphone won't pick up other people. There is a monthly limit on minutes, which you see before you start. Voice conversations may be unavailable; the written debrief carries on.

**10. What changed (acceptance screen)**

> What changed: you can now talk to your engineer by voice. ElevenLabs receives your voice and turns it into text. We only keep the text.

Os textos em pt-BR, es-ES e en-GB ainda não foram lidos por um falante.

## Por confirmar, antes de publicar

| | O que não se prova com o nosso código | Como se confirma |
|---|---|---|
| ~~[confirmar 1]~~ **visto a 26/12/2026** | que a ElevenLabs não grava o som. O agente é criado com a gravação desligada e, logo a seguir à segunda conversa a sério (26/12/2026), a conta da ElevenLabs dizia que ela não tinha áudio (`has_audio` a falso). É o que eles mostram; o que fica escrito em contrato é com o jurista | o contrato de tratamento de dados da ElevenLabs |
| **[confirmar 2]** | que a conversa escrita desaparece mesmo ao fim de 1 dia, e se ficam cópias de segurança ou registos do lado deles. Até lá os textos 3 e 6 e o aviso só dizem o que pedimos | a mesma conversa, no dia seguinte; e o contrato de tratamento de dados da ElevenLabs |
| **[confirmar 3]** | quanto tempo a Anthropic guarda o texto, e onde | o contrato e a política deles. Vale também para o debrief escrito, que já está no ar |
| **[confirmar 4]** | em que países a ElevenLabs trata a voz, e que empresas usa por baixo | o contrato e a lista de subcontratantes deles. O endereço a que o browser se liga é `livekit.rtc.elevenlabs.io` |
| **[confirmar 5]** | que a nossa conta da ElevenLabs está fora do uso para treino. A conversa não se consegue ligar sem o Diogo escrever a data em que o desligou, mas é a palavra dele: o código não o vê. Por isso o texto não o promete | o Diogo, na conta (é o passo 1 dele) |
| **[confirmar 6]** | que mais recebe a ElevenLabs do browser além do som, do texto e do IP (tipo de aparelho, por exemplo) | o contrato e a política deles |

## O que um jurista tem de confirmar

1. **Com que fundamento.** Hoje o debrief assenta na execução do contrato (RGPD, art. 6.º, n.º 1, alínea b; LGPD, art. 7.º,
   V). Chega para a voz, com o aviso antes de cada conversa e a escolha de escrever, ou é preciso um consentimento à parte?
2. **A voz é um dado biométrico?** Não a usamos para reconhecer ninguém, só para a passar a texto, por isso assumimos que
   não entra no art. 9.º do RGPD nem nos dados sensíveis da LGPD. Confirmar.
3. **Contratos e transferências.** Que contrato temos com a ElevenLabs e com a Anthropic, e que garantias há para os dados que
   saiam da União Europeia e do Brasil. Se a secção 4 tem de dizer mais do que diz hoje.
4. **Regulamento da IA da União Europeia (2024/1689), art. 50.º.** O aviso antes de falar («Vais falar com uma inteligência
   artificial, não com uma pessoa») chega? As vozes geradas têm de levar alguma marca, e quem a põe, nós ou a
   ElevenLabs? Confirmar também a partir de quando se aplica.
5. **18 anos.** Confirmar se a lei ou os termos da ElevenLabs o exigem (o contrato técnico não diz porquê) e se a data de
   nascimento escrita pelo próprio chega como prova, também no Brasil.
6. **Outras pessoas ao pé do microfone.** Podem ser ouvidas sem terem aceitado nada. Chega a frase dos Termos?
7. **Apagar só uma conversa.** Não há botão: só por e-mail, ou apagando a conta. Chega, ou tem de haver um botão antes de abrir?
8. **Avaliação de impacto (RGPD, art. 35.º).** Voz, IA e um prestador novo: é preciso fazer uma?
9. **O limite de minutos** vê-se antes de cada conversa. Tem de estar também na página dos planos, antes de comprar? E mudá-lo
   depois conta como mudar o serviço?
10. **Nova aceitação.** A conversa só abre a quem aceitou a versão atual dos Termos e da Política, e fica guardada a versão do
    aviso que leu e a data. Confirmar que chega.

## O que o código já garante

- **Nada vai para a ElevenLabs antes de o piloto carregar em «Começar a falar»**, depois de ler o aviso, e de dar o microfone
  no browser. «Silenciar microfone» pára o envio da voz; ao terminar, o microfone é sempre largado.
- **Só abre a quem** tem plano pago (ou beta), 18 anos ou mais, aceitou a versão atual dos Termos e, se tiver os dois passos
  ligados na conta, os fez. O servidor confirma-o outra vez; não chega o browser dizer que sim.
- **O agente da ElevenLabs é criado** sem gravação de som e com 1 dia de conservação, e cada «Aplicar o agente» repõe as duas
  coisas. De 5 em 5 minutos o nosso servidor pede para apagar as conversas já acertadas, e insiste até 3 dias.
- **A IA apresenta-se como tal:** o aviso di-lo antes, e as instruções mandam-na dizê-lo se lhe perguntarem.
- **A transcrição da ElevenLabs não fica cá.** Dela só se aproveita a última frase do piloto e até onde se ouviu a resposta;
  o texto do debrief vem dos nossos pedidos.
- **Exportar e apagar:** as falas e a lista das conversas saem em «Exportar os meus dados» e desaparecem com a conta. Só o
  próprio as lê: nem a equipa dele, nem o Super Admin, que vê minutos e custos.
- **Os registos do servidor** não levam falas, ids nem segredos (há um teste que o confere).
- Está tudo desligado até o Diogo ligar, e «Desligar já» pára as conversas na resposta seguinte.
