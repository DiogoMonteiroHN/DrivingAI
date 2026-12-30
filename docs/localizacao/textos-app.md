# Textos da app do Windows nas 4 línguas (passo 6.6)

> Escritos pela Conta B a partir dos textos PT-PT que estão hoje no código da app (20/12/2026),
> com o glossário [`glossario-corrida.md`](glossario-corrida.md): **tu** (PT-PT), **você** (PT-BR),
> **tú** (ES-ES), **you** curto (EN-GB). A revisão por nativos fica para o beta.
>
> **Para a Conta A:** a app ainda não tem mecanismo de línguas (`<html lang="pt-PT">` e textos no
> código). Cada linha diz onde está o texto hoje; a chave é só uma sugestão. `{x}` = valor
> que a app põe no lugar. Termos do jogo ("UDP Action", "F1 25") ficam iguais em todas as línguas.

## Janela da app (`agent/app/ui/index.html`, `app.js`)

| Chave sugerida | PT-PT | PT-BR | ES-ES | EN-GB |
|---|---|---|---|---|
| `app.sub` | Engenheiro de corrida | Engenheiro de corrida | Ingeniero de carrera | Race engineer |
| `estado.espera` | À espera do jogo… | Aguardando o jogo… | Esperando al juego… | Waiting for the game… |
| `estado.ajuda` | Abre o F1 25 e liga a telemetria UDP (127.0.0.1, porta 20777, formato 2026). | Abra o F1 25 e ative a telemetria UDP (127.0.0.1, porta 20777, formato 2026). | Abre F1 25 y activa la telemetría UDP (127.0.0.1, puerto 20777, formato 2026). | Open F1 25 and turn on UDP telemetry (127.0.0.1, port 20777, 2026 format). |
| `estado.erro` | A telemetria não está a funcionar | A telemetria não está funcionando | La telemetría no funciona | Telemetry isn't working |
| `estado.porta` | Outra app está a usar a porta do F1 25 | Outro app está usando a porta do F1 25 | Otra app está usando el puerto de F1 25 | Another app is using the F1 25 port |
| `estado.portaAjuda` | O F1 25 envia os dados pela porta {porta}, e só uma app a pode ter. Fecha a outra app de telemetria: o LapsMate liga-se sozinho. O iRacing, o ACC e o Le Mans Ultimate não usam esta porta. | O F1 25 envia os dados pela porta {porta}, e só um app pode usá-la. Feche o outro app de telemetria: o LapsMate se conecta sozinho. O iRacing, o ACC e o Le Mans Ultimate não usam esta porta. | F1 25 envía los datos por el puerto {porta}, y solo una app puede tenerlo. Cierra la otra app de telemetría: LapsMate se conecta solo. iRacing, ACC y Le Mans Ultimate no usan este puerto. | F1 25 sends its data through port {porta}, and only one app can have it. Close the other telemetry app: LapsMate connects by itself. iRacing, ACC and Le Mans Ultimate don't use this port. |
| `estado.ligado` | Jogo ligado | Jogo conectado | Juego conectado | Game connected |
| `estado.semApp` | Abre esta janela pela app do LapsMate. | Abra esta janela pelo app do LapsMate. | Abre esta ventana desde la app de LapsMate. | Open this window from the LapsMate app. |
| `estado.volta` | Volta | Volta | Vuelta | Lap |
| `estado.alvo` | Alvo | Alvo | Objetivo | Target |
| `estado.ideal` | Volta ideal | Volta ideal | Vuelta ideal | Ideal lap |
| `carro.pneus` | Pneus: gastos a {n} %. | Pneus: {n}% gastos. | Neumáticos: gastados al {n} %. | Tyres: {n}% worn. |
| `carro.pneusFim` | Pneus: gastos a {n} %, a este ritmo acabam o stint com {fim} %. | Pneus: {n}% gastos, neste ritmo terminam o stint com {fim}%. | Neumáticos: gastados al {n} %, a este ritmo acaban el stint con el {fim} %. | Tyres: {n}% worn. At this rate they end the stint at {fim}%. |
| `carro.esquerda` | Os da esquerda têm mais {n} pontos de desgaste. | Os da esquerda têm {n} pontos a mais de desgaste. | Los de la izquierda tienen {n} puntos más de desgaste. | The left side is {n} points more worn. |
| `carro.direita` | Os da direita têm mais {n} pontos de desgaste. | Os da direita têm {n} pontos a mais de desgaste. | Los de la derecha tienen {n} puntos más de desgaste. | The right side is {n} points more worn. |
| `carro.combustivel` | Combustível: dá para {n} voltas. | Combustível: dá para {n} voltas. | Combustible: da para {n} vueltas. | Fuel: enough for {n} laps. |
| `carro.porFazer` | Por fazer, com esta: {n}. | Por fazer, contando esta: {n}. | Por hacer, contando esta: {n}. | Laps to go, including this one: {n}. |
| `carro.emFalta` | Não chega: falta combustível para {n} voltas. | Não chega: falta combustível para {n} voltas. | No llega: falta combustible para {n} vueltas. | Not enough: you're {n} laps short. |
| `carro.aPoupar` | Só chega se continuares a poupar. | Só chega se você continuar poupando. | Solo llega si sigues ahorrando. | Only enough if you keep saving fuel. |
| `carro.semMedida` | A poupar, chega. Sem poupar, com a pista assim, ainda não se mediu. | Poupando, chega. Sem poupar, com a pista assim, ainda não foi medido. | Ahorrando, llega. Sin ahorrar, con la pista así, aún no se ha medido. | Enough while you save fuel. Without saving, on a track like this, it has not been measured yet. |
| `estado.radio` | Rádio | Rádio | Radio | Radio |
| `estado.aOuvir` | 🎙 A ouvir-te… | 🎙 Ouvindo você… | 🎙 Te escucho… | 🎙 Listening… |
| `estado.abrirEcra` | Abrir o ecrã ao vivo | Abrir a tela ao vivo | Abrir la pantalla en directo | Open the live screen |
| `lingua.titulo` | Língua | Idioma | Idioma | Language |
| `lingua.auto` | Automática (a do Windows) | Automático (o do Windows) | Automático (el de Windows) | Automatic (Windows language) |
| `lingua.nota` | A voz do engenheiro muda para esta língua na próxima vez que abrires a app. | A voz do engenheiro muda para este idioma na próxima vez que você abrir o app. | La voz del ingeniero cambiará a este idioma la próxima vez que abras la app. | The engineer's voice will switch to this language next time you open the app. |
| `lingua.soPt` | Por agora o engenheiro fala em português. | Por enquanto o engenheiro fala em português. | Por ahora el ingeniero habla en portugués. | For now the engineer speaks Portuguese. |
| `conta.titulo` | Conta LapsMate | Conta LapsMate | Cuenta LapsMate | LapsMate account |
| `conta.ligar` | Ligar à minha conta | Conectar à minha conta | Vincular a mi cuenta | Link to my account |
| `conta.esquecer` | Esquecer a conta neste PC | Esquecer a conta neste PC | Olvidar la cuenta en este PC | Forget the account on this PC |
| `conta.cancelar` | Cancelar | Cancelar | Cancelar | Cancel |
| `conta.indisponivel` | A ligação à conta chega numa próxima versão. O engenheiro funciona sem conta. | A conexão com a conta chega numa próxima versão. O engenheiro funciona sem conta. | La vinculación con la cuenta llegará en una próxima versión. El ingeniero funciona sin cuenta. | Linking to an account is coming in a future version. The engineer works without one. |
| `conta.desligada` | Liga a app à tua conta para guardar as voltas e ver a análise no site. | Conecte o app à sua conta para salvar as voltas e ver a análise no site. | Vincula la app a tu cuenta para guardar las vueltas y ver el análisis en la web. | Link the app to your account to save your laps and see the analysis on the website. |
| `conta.aEspera` | Abre {endereco} (já abrimos no browser) e escreve este código: | Abra {endereco} (já abrimos no navegador) e digite este código: | Abre {endereco} (ya lo hemos abierto en el navegador) y escribe este código: | Go to {endereco} (we've opened it in your browser) and enter this code: |
| `conta.ligada` | Ligada à tua conta. Para tirar este PC da conta de vez, usa a lista de PCs no site. | Conectado à sua conta. Para tirar este PC da conta de vez, use a lista de PCs no site. | Vinculada a tu cuenta. Para quitar este PC de la cuenta definitivamente, usa la lista de PC en la web. | Linked to your account. To remove this PC from your account for good, use the PC list on the website. |
| `modo.titulo` | Modo de condução | Modo de pilotagem | Modo de conducción | Driving mode |
| `modo.pede` | O que o engenheiro te pede | O que o engenheiro pede para você | Lo que te pide el ingeniero | What the engineer asks of you |
| `modo.radio` | Também podes pedir ao rádio: "modo corrida", "vamos poupar pneus". | Você também pode pedir pelo rádio: "modo corrida", "vamos economizar pneus". | También puedes pedirlo por radio: «modo carrera», «vamos a cuidar los neumáticos». | You can also ask over the radio: "race mode", "let's save the tyres". |
| `modo.agora` | Agora: {modo}. | Agora: {modo}. | Ahora: {modo}. | Now: {modo}. |
| `voz.titulo` | Voz do engenheiro | Voz do engenheiro | Voz del ingeniero | Engineer's voice |
| `voz.velocidade` | Velocidade | Velocidade | Velocidad | Speed |
| `voz.volume` | Volume | Volume | Volumen | Volume |
| `voz.pedir` | Também podes pedir por voz: "fala mais depressa", "mais baixo". | Você também pode pedir por voz: "fala mais rápido", "fala mais baixo". | También puedes pedirlo por voz: «habla más rápido», «habla más bajo». | You can also ask by voice: "talk faster", "volume down". |
| `botao.titulo` | Botão do volante para falar | Botão do volante para falar | Botón del volante para hablar | Wheel button to talk |
| `ouvido.conferir` | A preparar o ouvido do engenheiro… | Preparando o ouvido do engenheiro… | Preparando el oído del ingeniero… | Getting the engineer's ears ready… |
| `ouvido.descarregar` | A preparar o ouvido do engenheiro: {pct} % de {mb} MB. Só acontece uma vez. Até acabar, ele fala mas ainda não te ouve. | Preparando o ouvido do engenheiro: {pct}% de {mb} MB. Só acontece uma vez. Até terminar, ele fala mas ainda não ouve você. | Preparando el oído del ingeniero: {pct} % de {mb} MB. Solo pasa una vez. Hasta que acabe, habla pero todavía no te oye. | Getting the engineer's ears ready: {pct}% of {mb} MB. This only happens once. Until it's done, he can talk but can't hear you yet. |
| `ouvido.devagar` | Com o jogo ligado vai mais devagar, para não atrapalhar a tua corrida. | Com o jogo aberto vai mais devagar, para não atrapalhar a sua corrida. | Con el juego abierto va más despacio, para no estorbar tu carrera. | It goes slower while the game is on, so it doesn't get in the way of your race. |
| `ouvido.erro.ligacao` | O engenheiro ainda não te ouve: não consegui descarregar tudo. Vê a ligação à internet. | O engenheiro ainda não ouve você: não consegui baixar tudo. Verifique a conexão com a internet. | El ingeniero todavía no te oye: no he podido descargarlo todo. Revisa la conexión a internet. | The engineer can't hear you yet: I couldn't download everything. Check your internet connection. |
| `ouvido.erro.espaco` | O engenheiro ainda não te ouve: falta espaço no disco. São precisos {mb} MB livres. | O engenheiro ainda não ouve você: falta espaço no disco. São necessários {mb} MB livres. | El ingeniero todavía no te oye: falta espacio en el disco. Hacen falta {mb} MB libres. | The engineer can't hear you yet: there isn't enough disk space. It needs {mb} MB free. |
| `ouvido.erro.disco` | O engenheiro ainda não te ouve: não consegui guardar o ficheiro neste PC. Vê se o antivírus está a bloquear o LapsMate. | O engenheiro ainda não ouve você: não consegui salvar o arquivo neste PC. Veja se o antivírus está bloqueando o LapsMate. | El ingeniero todavía no te oye: no he podido guardar el archivo en este PC. Comprueba si el antivirus está bloqueando LapsMate. | The engineer can't hear you yet: I couldn't save the file on this PC. Check whether your antivirus is blocking LapsMate. |
| `ouvido.erro.ficheiro` | O engenheiro ainda não te ouve: o ficheiro chegou estragado e apaguei-o. | O engenheiro ainda não ouve você: o arquivo chegou corrompido e eu o apaguei. | El ingeniero todavía no te oye: el archivo ha llegado dañado y lo he borrado. | The engineer can't hear you yet: the file arrived damaged, so I deleted it. |
| `ouvido.tentar` | Tento outra vez daqui a {min} min. | Vou tentar de novo daqui a {min} min. | Lo intento otra vez en {min} min. | I'll try again in {min} min. |
| `ouvido.erro.servidor` | O engenheiro ainda não te ouve: o servidor de onde vem o ficheiro não respondeu bem. Não é da tua internet. | O engenheiro ainda não ouve você: o servidor de onde vem o arquivo não respondeu direito. Não é a sua internet. | El ingeniero todavía no te oye: el servidor del que viene el archivo no ha respondido bien. No es tu internet. | The engineer can't hear you yet: the server the file comes from didn't respond properly. It's not your internet. |
| `ouvido.parada` | Descarga parada. Para o engenheiro te ouvir, falta descarregar um ficheiro de {mb} MB, uma só vez. | Download parado. Para o engenheiro ouvir você, falta baixar um arquivo de {mb} MB, uma única vez. | Descarga parada. Para que el ingeniero te oiga, falta descargar un archivo de {mb} MB, una sola vez. | Download stopped. For the engineer to hear you, a {mb} MB file still has to be downloaded, just once. |
| `ouvido.parar` | Parar a descarga | Parar o download | Parar la descarga | Stop the download |
| `ouvido.baixar` | Descarregar | Baixar | Descargar | Download |
| `ouvido.surdo.microfone` | O engenheiro não te ouviu nas últimas vezes. No Windows, vê se o microfone certo está escolhido e se não está desligado. | O engenheiro não ouviu você nas últimas vezes. No Windows, veja se o microfone certo está escolhido e se não está desligado. | El ingeniero no te ha oído las últimas veces. En Windows, comprueba que está elegido el micrófono correcto y que no está desactivado. | The engineer didn't hear you the last few times. In Windows, check that the right microphone is selected and that it isn't muted. |
| `ouvido.surdo.reconhecimento` | O engenheiro não conseguiu perceber-te nas últimas vezes: algo falhou neste PC. Fecha e abre o LapsMate. Se continuar, usa Reportar problema. | O engenheiro não conseguiu entender você nas últimas vezes: algo falhou neste PC. Feche e abra o LapsMate. Se continuar, use Relatar problema. | El ingeniero no ha podido entenderte las últimas veces: algo ha fallado en este PC. Cierra y abre LapsMate. Si sigue igual, usa Informar de un problema. | The engineer couldn't understand you the last few times: something failed on this PC. Close and reopen LapsMate. If it keeps happening, use Report a problem. |
| `ouvido.memoria` | Para te ouvir, usa mais {mb} MB de memória à parte. A maior parte é um ficheiro que o Windows larga se fizer falta. | Para ouvir você, usa mais {mb} MB de memória à parte. A maior parte é um arquivo que o Windows libera se fizer falta. | Para oírte, usa otros {mb} MB de memoria aparte. La mayor parte es un archivo que Windows libera si hace falta. | To hear you, it uses another {mb} MB of memory on the side. Most of that is a file Windows lets go of if it needs the room. |
| `ouvido.avaria` | O engenheiro não te consegue ouvir: algo falhou neste PC. Fecha e abre o LapsMate. Se continuar, usa Reportar problema. | O engenheiro não consegue ouvir você: algo falhou neste PC. Feche e abra o LapsMate. Se continuar, use Relatar problema. | El ingeniero no puede oírte: algo ha fallado en este PC. Cierra y abre LapsMate. Si sigue igual, usa Informar de un problema. | The engineer can't hear you: something failed on this PC. Close and reopen LapsMate. If it keeps happening, use Report a problem. |
| `ouvido.processador` | Neste PC o engenheiro não te consegue ouvir: o processador é antigo demais para isso. Tudo o resto funciona. | Neste PC o engenheiro não consegue ouvir você: o processador é antigo demais para isso. Todo o resto funciona. | En este PC el ingeniero no puede oírte: el procesador es demasiado antiguo para eso. Todo lo demás funciona. | The engineer can't hear you on this PC: the processor is too old for it. Everything else works. |
| `volante.comoEscolher` | Carrega em "Escolher botão", aqui em baixo. | Clique em "Escolher botão", aqui embaixo. | Pulsa en «Elegir botón», aquí abajo. | Click "Choose button" below. |
| `volante.comoCarregar` | No volante (ou comando), carrega e larga o botão que queres usar. Tens 10 segundos. Escolhe um que não uses no jogo. | No volante (ou controle), aperte e solte o botão que você quer usar. Você tem 10 segundos. Escolha um que você não use no jogo. | En el volante (o el mando), pulsa y suelta el botón que quieras usar. Tienes 10 segundos. Elige uno que no uses en el juego. | On your wheel (or controller), press and release the button you want to use. You have 10 seconds. Pick one you don't use in the game. |
| `volante.comoUsar` | A conduzir, segura esse botão para falar com o engenheiro. Um toque curto repete a última mensagem. | Dirigindo, segure esse botão para falar com o engenheiro. Um toque rápido repete a última mensagem. | Al conducir, mantén pulsado ese botón para hablar con el ingeniero. Una pulsación corta repite el último mensaje. | While driving, hold that button to talk to the engineer. A short press repeats the last message. |
| `volante.todos` | O mesmo botão serve em todos os jogos, F1 25 incluído, sem mexeres nos controlos do jogo. | O mesmo botão funciona em todos os jogos, incluindo o F1 25, sem você mexer nos controles do jogo. | El mismo botón sirve en todos los juegos, incluido F1 25, sin tocar los controles del juego. | The same button works in every game, F1 25 included, with no changes to the game's controls. |
| `volante.escolher` | Escolher botão | Escolher botão | Elegir botón | Choose button |
| `volante.esquecer` | Deixar de usar | Parar de usar | Dejar de usar | Stop using it |
| `volante.agora` | Carrega e larga agora o botão no volante… | Aperte e solte agora o botão no volante… | Pulsa y suelta ahora el botón en el volante… | Press and release the button on your wheel now… |
| `volante.aEspera` | À espera… {s} s | Aguardando… {s} s | Esperando… {s} s | Waiting… {s} s |
| `volante.escolhido` | A usar o botão {botao} de {nome}. | Usando o botão {botao} de {nome}. | En uso: botón {botao} de {nome}. | Using button {botao} on {nome}. |
| `volante.nenhum` | Ainda não escolheste nenhum botão. | Você ainda não escolheu nenhum botão. | Todavía no has elegido ningún botón. | You haven't chosen a button yet. |
| `volante.nenhumUdp` | Nenhum botão escolhido. No F1 25 continua a valer a UDP Action {n}. | Nenhum botão escolhido. No F1 25 continua valendo a UDP Action {n}. | Ningún botón elegido. En F1 25 sigue valiendo la UDP Action {n}. | No button chosen. In F1 25, UDP Action {n} still works. |
| `volante.desligado` | Não encontro este volante: {nome}. Vê se está ligado ao PC ou escolhe outro botão. Até lá, este botão não funciona. | Não encontro este volante: {nome}. Veja se está conectado ao PC ou escolha outro botão. Até lá, este botão não funciona. | No encuentro este volante: {nome}. Comprueba que está conectado al PC o elige otro botón. Hasta entonces, este botón no funciona. | I can't find this wheel: {nome}. Check it's connected to the PC, or choose another button. Until then, this button won't work. |
| `volante.erro.semVolante` | Não encontrei nenhum volante nem comando. Confirma que está ligado ao PC e tenta outra vez. Alguns comandos podem não dar os botões às outras apps: nesse caso, no F1 25, abre "O LapsMate não encontra o teu volante?" em baixo. | Não encontrei nenhum volante nem controle. Confirme que está conectado ao PC e tente de novo. Alguns controles podem não passar os botões para outros apps: nesse caso, no F1 25, abra "O LapsMate não encontra o seu volante?" abaixo. | No he encontrado ningún volante ni mando. Comprueba que está conectado al PC e inténtalo de nuevo. Puede que algunos mandos no pasen los botones a otras apps: en ese caso, en F1 25, abre «¿LapsMate no encuentra tu volante?» abajo. | I couldn't find a wheel or controller. Check it's connected to the PC and try again. Some controllers may not share their buttons with other apps: if so, in F1 25, open "LapsMate can't find your wheel?" below. |
| `volante.erro.semBotao` | Encontrei isto: {nomes}. Mas nenhum botão chegou em 10 segundos. Tenta outra vez com outro botão: carrega e larga. As setas (cruz) não contam. Se continuar assim no F1 25, abre "O LapsMate não encontra o teu volante?" em baixo. | Encontrei isto: {nomes}. Mas nenhum botão chegou em 10 segundos. Tente de novo com outro botão: aperte e solte. O direcional não conta. Se continuar assim no F1 25, abra "O LapsMate não encontra o seu volante?" abaixo. | He encontrado esto: {nomes}. Pero no ha llegado ningún botón en 10 segundos. Inténtalo de nuevo con otro botón: pulsa y suelta. La cruceta no cuenta. Si sigue igual en F1 25, abre «¿LapsMate no encuentra tu volante?» abajo. | I found this: {nomes}. But no button came through in 10 seconds. Try again with another button: press and release. The D-pad doesn't count. If it still doesn't work in F1 25, open "LapsMate can't find your wheel?" below. |
| `volante.erro.parou` | A leitura do volante parou. Fecha e reabre o LapsMate. | A leitura do volante parou. Feche e abra o LapsMate de novo. | La lectura del volante se ha detenido. Cierra y vuelve a abrir LapsMate. | Reading your wheel has stopped. Close and reopen LapsMate. |
| `udp.titulo` | O LapsMate não encontra o teu volante? | O LapsMate não encontra o seu volante? | ¿LapsMate no encuentra tu volante? | LapsMate can't find your wheel? |
| `udp.intro` | No F1 25 há outra maneira: é o jogo que avisa o LapsMate quando carregas no botão. O jogo chama-lhe "UDP Action". Nos outros jogos não existe. | No F1 25 há outro jeito: é o jogo que avisa o LapsMate quando você aperta o botão. O jogo chama isso de "UDP Action". Nos outros jogos não existe. | En F1 25 hay otra manera: es el juego el que avisa a LapsMate cuando pulsas el botón. El juego lo llama «UDP Action». En los demás juegos no existe. | In F1 25 there's another way: the game itself tells LapsMate when you press the button. The game calls it "UDP Action". Other games don't have it. |
| `udp.comoEscolher` | Escolhe aqui uma UDP Action. Se não sabes qual, deixa a 1. | Escolha aqui uma UDP Action. Se não sabe qual, deixe a 1. | Elige aquí una UDP Action. Si no sabes cuál, deja la 1. | Choose a UDP Action here. Not sure which? Leave it on 1. |
| `udp.comoAssociar` | No jogo, em Controlos, procura essa UDP Action e associa-lhe um botão livre do volante. | No jogo, em Controles, procure essa UDP Action e associe a ela um botão livre do volante. | En el juego, en Controles, busca esa UDP Action y asígnale un botón libre del volante. | In the game, under Controls, find that UDP Action and assign a free wheel button to it. |
| `udp.nota` | Só conta quando não há um botão escolhido em cima, ou quando esse volante não está ligado. | Só conta quando não há um botão escolhido acima, ou quando esse volante não está conectado. | Solo cuenta cuando no hay un botón elegido arriba, o cuando ese volante no está conectado. | It only counts when no button is chosen above, or when that wheel isn't connected. |
| `pc.titulo` | Verificação do PC | Verificação do PC | Comprobación del PC | PC check |
| `pc.verificar` | Verificar agora | Verificar agora | Comprobar ahora | Check now |
| `pc.aVerificar` | A verificar… | Verificando… | Comprobando… | Checking… |
| `pc.oQueFazer` | O que fazer: {texto} | O que fazer: {texto} | Qué hacer: {texto} | What to do: {texto} |
| `pc.desempenho` | Motor do LapsMate (sem a janela), média dos últimos 5 min: {valor} | Motor do LapsMate (sem a janela), média dos últimos 5 min: {valor} | Motor de LapsMate (sin la ventana), media de los últimos 5 min: {valor} | LapsMate engine (without the window), average over the last 5 min: {valor} |
| `pc.acima` | — acima do previsto; diz-nos em Reportar problema. | — acima do previsto; avise a gente em Relatar problema. | — por encima de lo previsto; avísanos en Informar de un problema. | — higher than expected; let us know under Report a problem. |
| `medicoes.titulo` | Medições do engenheiro | Medições do engenheiro | Mediciones del ingeniero | Engineer measurements |
| `medicoes.texto` | Enquanto conduzes, a app guarda medições que servem para afinar avisos novos. Ficam só neste PC, ocupam no máximo 20 MB e não se enviam a ninguém. Se as apagares, a app volta a medir quando conduzires. | Enquanto você pilota, o app salva medições que servem para ajustar avisos novos. Elas ficam só neste PC, ocupam no máximo 20 MB e não são enviadas a ninguém. Se você apagar, o app volta a medir quando você pilotar. | Mientras conduces, la app guarda mediciones que sirven para afinar avisos nuevos. Se quedan solo en este PC, ocupan como máximo 20 MB y no se envían a nadie. Si las borras, la app vuelve a medir cuando conduzcas. | While you drive, the app saves measurements used to fine-tune new messages. They stay on this PC only, take up 20 MB at most and are never sent to anyone. If you delete them, the app starts measuring again when you drive. |
| `medicoes.apagar` | Apagar as medições | Apagar as medições | Borrar las mediciones | Delete the measurements |
| `medicoes.apagadas` | Medições apagadas. | Medições apagadas. | Mediciones borradas. | Measurements deleted. |
| `medicoes.falhou` | Não foi possível apagar tudo. Fecha os programas que tenham esses ficheiros abertos e tenta outra vez. | Não foi possível apagar tudo. Feche os programas que estejam com esses arquivos abertos e tente de novo. | No se ha podido borrar todo. Cierra los programas que tengan esos archivos abiertos e inténtalo de nuevo. | Couldn't delete everything. Close any programs that have those files open and try again. |
| `problema.titulo` | Reportar problema | Relatar problema | Informar de un problema | Report a problem |
| `problema.pergunta` | O que aconteceu? | O que aconteceu? | ¿Qué ha pasado? | What happened? |
| `problema.enviar` | Enviar relatório | Enviar relatório | Enviar informe | Send report |
| `problema.aviso` | Vai com os registos dos últimos minutos. Os e-mails e os nomes nas pastas do PC são apagados; não escrevas dados pessoais (nome, telefone, morada). | Vai com os registros dos últimos minutos. Os e-mails e os nomes nas pastas do PC são apagados; não escreva dados pessoais (nome, telefone, endereço). | Se envía con los registros de los últimos minutos. Los correos y los nombres que aparecen en las rutas de las carpetas del PC se borran; no escribas datos personales (nombre, teléfono, dirección). | It includes the logs from the last few minutes. Emails and names in the PC's folders are removed; don't write personal details (name, phone, address). |
| `aprender.titulo` | O que o engenheiro aprendeu | O que o engenheiro aprendeu | Lo que ha aprendido el ingeniero | What the engineer has learnt |
| `aprender.vazio` | Ainda nada para propor. O engenheiro repara no que cortas com o botão do volante e no que pedes para repetir, e propõe mudanças aqui; nunca muda nada sozinho. | Ainda nada para propor. O engenheiro repara no que você corta com o botão do volante e no que pede para repetir, e propõe mudanças aqui; nunca muda nada sozinho. | Todavía nada que proponer. El ingeniero se fija en lo que cortas con el botón del volante y en lo que pides que repita, y propone cambios aquí; nunca cambia nada por su cuenta. | Nothing to suggest yet. The engineer notices what you cut off with the wheel button and what you ask to hear again, and suggests changes here; it never changes anything on its own. |
| `aprender.calar` | Cortaste muitas vezes as mensagens sobre {tema}. Queres que deixe de falar disso? | Você cortou muitas vezes as mensagens sobre {tema}. Quer que eu pare de falar disso? | Has cortado muchas veces los mensajes sobre {tema}. ¿Quieres que deje de hablar de eso? | You've often cut off messages about {tema}. Do you want me to stop mentioning it? |
| `aprender.devagar` | Pedes muitas vezes para repetir. Queres que fale mais devagar? | Você pede muitas vezes para repetir. Quer que eu fale mais devagar? | Pides muchas veces que repita. ¿Quieres que hable más despacio? | You often ask me to repeat. Do you want me to speak more slowly? |
| `aprender.sim` | Sim | Sim | Sí | Yes |
| `aprender.nao` | Não, obrigado | Não, obrigado | No, gracias | No, thanks |
| `aprender.esquecer` | Esquecer o que aprendeu | Esquecer o que aprendeu | Olvidar lo aprendido | Forget what it has learnt |
| `aprender.esquecido` | Esquecido. O engenheiro começa a aprender de novo. | Esquecido. O engenheiro começa a aprender de novo. | Olvidado. El ingeniero empieza a aprender de nuevo. | Forgotten. The engineer starts learning again. |
| `aprender.jaNaoVale` | Essa proposta já não vale. | Essa proposta não vale mais. | Esa propuesta ya no es válida. | That suggestion no longer applies. |
| `aprender.nota` | Bandeiras, segurança e limites de pista nunca se desligam. Fica guardado só neste PC. | Bandeiras, segurança e limites de pista nunca são desligados. Fica salvo só neste PC. | Las banderas, la seguridad y los límites de pista nunca se desactivan. Se guarda solo en este PC. | Flags, safety and track limits are never switched off. This is stored only on this PC. |
| `paragem.titulo` | Antes de parares | Antes de parar | Antes de parar | Before you stop |
| `paragem.ajuda` | Só o que o jogo diz. A paragem pede-se no jogo. | Só o que o jogo diz. A parada se pede no jogo. | Solo lo que dice el juego. La parada se pide en el juego. | Only what the game says. Request the stop in the game. |
| `paragem.pedida` | Pediste para parar na volta {n}. | Você pediu para parar na volta {n}. | Has pedido parar en la vuelta {n}. | You asked to stop on lap {n}. |
| `paragem.janela` | Janela de paragem: voltas {de} a {ate}. | Janela de parada: voltas {de} a {ate}. | Ventana de parada: vueltas {de} a {ate}. | Pit window: laps {de} to {ate}. |
| `paragem.janelaVolta` | Janela de paragem: volta {n}. | Janela de parada: volta {n}. | Ventana de parada: vuelta {n}. | Pit window: lap {n}. |
| `paragem.compostos` | Compostos já usados: {lista}. | Compostos já usados: {lista}. | Compuestos ya usados: {lista}. | Compounds already used: {lista}. |
| `paragem.faltaComposto` | Falta usar outro composto. | Falta usar outro composto. | Falta usar otro compuesto. | You still have to use another compound. |
| `paragem.gasto` | Pneu mais gasto: {pneu}, {pct} %. | Pneu mais gasto: {pneu}, {pct}%. | Neumático más gastado: {pneu}, {pct} %. | Most worn tyre: {pneu}, {pct}%. |
| `paragem.pneu.fe` | frente esquerdo | dianteiro esquerdo | delantero izquierdo | front left |
| `paragem.pneu.fd` | frente direito | dianteiro direito | delantero derecho | front right |
| `paragem.pneu.te` | trás esquerdo | traseiro esquerdo | trasero izquierdo | rear left |
| `paragem.pneu.td` | trás direito | traseiro direito | trasero derecho | rear right |
| `paragem.danoAsa` | Dano na asa da frente: {pct} %. | Dano na asa dianteira: {pct}%. | Daño en el alerón delantero: {pct} %. | Front wing damage: {pct}%. |
| `paragem.asa` | Asa da frente: agora {agora}, na paragem {depois}. | Asa dianteira: agora {agora}, na parada {depois}. | Alerón delantero: ahora {agora}, en la parada {depois}. | Front wing: now {agora}, at the stop {depois}. |
| `paragem.asaAgora` | Asa da frente: {agora}. | Asa dianteira: {agora}. | Alerón delantero: {agora}. | Front wing: {agora}. |
| `paragem.composto.macio` | macio | macio | blando | soft |
| `paragem.composto.medio` | médio | médio | medio | medium |
| `paragem.composto.duro` | duro | duro | duro | hard |
| `paragem.composto.superMacio` | supermacio | supermacio | superblando | super soft |
| `paragem.composto.intermedio` | intermédio | intermediário | intermedio | intermediate |
| `paragem.composto.chuva` | chuva | chuva | lluvia | wet |
| `paragem.composto.seco` | seco | seco | seco | dry |
| `calados.titulo` | Temas calados | Temas silenciados | Temas silenciados | Muted topics |
| `calados.ajuda` | O engenheiro não fala destes temas até os voltares a ligar. | O engenheiro não fala destes temas até você ligar de novo. | El ingeniero no habla de estos temas hasta que los vuelvas a activar. | The engineer won't mention these topics until you turn them back on. |
| `calados.ligar` | Voltar a ligar | Ligar de novo | Volver a activar | Turn back on |
| `calados.ligarTema` | Voltar a ligar: {tema} | Ligar de novo: {tema} | Volver a activar: {tema} | Turn back on: {tema} |
| `tema.travagem` | travagem | frenagem | frenada | braking |
| `tema.velocidadeCurva` | velocidade em curva | velocidade em curva | velocidad en curva | cornering speed |
| `tema.acelerador` | acelerador | acelerador | acelerador | throttle |
| `tema.mudancas` | mudanças | marchas | marchas | gear changes |
| `tema.energia` | energia | energia | energía | energy |
| `tema.pneus` | pneus | pneus | neumáticos | tyres |
| `tema.combustivel` | combustível | combustível | combustible | fuel |
| `tema.diferencas` | diferenças para os outros | diferenças para os outros | diferencias con los demás | gaps to other drivers |
| `tema.cansaco` | cansaço | cansaço | cansancio | fatigue |
| `clips.titulo` | Clips dos melhores momentos | Clipes dos melhores momentos | Clips de los mejores momentos | Highlight clips |
| `clips.ligar` | Gravar clips curtos dos teus melhores momentos | Gravar clipes curtos dos seus melhores momentos | Grabar clips cortos de tus mejores momentos | Record short clips of your best moments |
| `clips.quais` | Numa corrida: as tuas ultrapassagens em pista e a chegada à meta. Nos treinos, na qualificação e no contrarrelógio: as voltas recorde e, no modo normal, a melhor curva (quando é perto do fim da volta). As ultrapassagens só se detetam no F1 25: nos outros jogos, a corrida grava as voltas recorde e a chegada. | Em uma corrida: as suas ultrapassagens na pista e a linha de chegada. Nos treinos, na classificação e no contrarrelógio: as voltas recorde e, no modo normal, a melhor curva (quando é perto do fim da volta). As ultrapassagens só são detectadas no F1 25: nos outros jogos, a corrida grava as voltas recorde e a chegada. | En una carrera: tus adelantamientos en pista y la llegada a meta. En libres, clasificación y contrarreloj: las vueltas récord y, en modo normal, la mejor curva (cuando está cerca del final de la vuelta). Los adelantamientos solo se detectan en F1 25: en los demás juegos, la carrera graba las vueltas récord y la llegada. | In a race: your on-track overtakes and the finish. In practice, qualifying and time trial: your personal-best laps and, in normal mode, your best corner (when it's near the end of the lap). Overtakes are only detected in F1 25: in the other games, a race records your personal-best laps and the finish. |
| `clips.modo` | Qualidade | Qualidade | Calidad | Quality |
| `clips.modo.normal` | Normal (720p) | Normal (720p) | Normal (720p) | Normal (720p) |
| `clips.modo.leve` | Leve (para PCs mais fracos) | Leve (para PCs mais fracos) | Ligero (para PC menos potentes) | Light (for less powerful PCs) |
| `clips.ajuda` | Grava só a janela do jogo (nunca o ecrã inteiro nem o som), em 720p, uns 15 segundos à volta de cada momento. Com a app ligada à tua conta, depois da sessão seguem para o teu espaço na cloud e saem do PC. Só tu os vês. Os clips gravados sem conta ligada ficam neste PC. | Grava só a janela do jogo (nunca a tela inteira nem o som), em 720p, uns 15 segundos em torno de cada momento. Com o app conectado à sua conta, depois da sessão eles vão para o seu espaço na nuvem e saem do PC. Só você os vê. | Graba solo la ventana del juego (nunca la pantalla entera ni el sonido), en 720p, unos 15 segundos alrededor de cada momento. Con la app vinculada a tu cuenta, después de la sesión se suben a tu espacio en la nube y salen del PC. Solo tú los ves. | Records only the game window (never the whole screen or the sound), in 720p, about 15 seconds around each moment. With the app linked to your account, after the session they go to your cloud storage and are removed from this PC. Only you can see them. |
| `clips.nao.soWindows` | Os clips só existem no Windows. | Os clipes só existem no Windows. | Los clips solo existen en Windows. | Clips are only available on Windows. |
| `clips.nao.semCodificador` | Esta placa gráfica não tem codificador de vídeo: os clips ficam desligados para não pesarem no jogo. | Esta placa de vídeo não tem codificador de vídeo: os clipes ficam desativados para não pesarem no jogo. | Esta tarjeta gráfica no tiene codificador de vídeo: los clips se quedan desactivados para no restar rendimiento al juego. | This graphics card has no video encoder: clips are off so they don't slow the game down. |
| `clips.nao.placa` | Ainda não sei se a placa gráfica tem codificador de vídeo: os clips ficam desligados até se confirmar. | Ainda não sei se a placa de vídeo tem codificador de vídeo: os clipes ficam desativados até confirmar. | Todavía no sé si la tarjeta gráfica tiene codificador de vídeo: los clips se quedan desactivados hasta confirmarlo. | I don't know yet whether the graphics card has a video encoder: clips stay off until that's confirmed. |
| `clips.nao.disco` | Pouco espaço no disco (menos de 5 GB livres): os clips ficam desligados. | Pouco espaço em disco (menos de 5 GB livres): os clipes ficam desativados. | Poco espacio en disco (menos de 5 GB libres): los clips se quedan desactivados. | Low disk space (less than 5 GB free): clips are off. |
| `clips.soLeve` | Este PC é mais fraco: os clips gravam em modo leve (menos qualidade e sem a melhor curva). | Este PC é mais fraco: os clipes gravam em modo leve (menos qualidade e sem a melhor curva). | Este PC es menos potente: los clips se graban en modo ligero (menos calidad y sin la mejor curva). | This PC is less powerful: clips record in light mode (lower quality and no best corner). |
| `clips.cheia` | A pasta dos clips está cheia (2 GB): apaga clips para guardar novos. Nada é apagado automaticamente. | A pasta dos clipes está cheia (2 GB): apague clipes para salvar novos. Nada é apagado automaticamente. | La carpeta de clips está llena (2 GB): borra clips para guardar otros nuevos. No se borra nada automáticamente. | The clips folder is full (2 GB): delete some clips to save new ones. Nothing is deleted automatically. |
| `clips.cloudCheia` | O teu espaço de clips na cloud está cheio: os clips novos ficam neste PC. Apaga clips no site para enviar mais. Nada é apagado automaticamente. | Seu espaço de clipes na nuvem está cheio: os clipes novos ficam neste PC. Apague clipes no site para enviar mais. Nada é apagado automaticamente. | Tu espacio de clips en la nube está lleno: los clips nuevos se quedan en este PC. Borra clips en la web para subir más. No se borra nada automáticamente. | Your cloud clip storage is full: new clips stay on this PC. Delete clips on the website to upload more. Nothing is deleted automatically. |
| `clips.estado.esperaJogo` | À espera do jogo. | Aguardando o jogo. | Esperando al juego. | Waiting for the game. |
| `clips.estado.semJanela` | O jogo está a enviar dados, mas não encontro a janela dele neste PC. | O jogo está enviando dados, mas não encontro a janela dele neste PC. | El juego está enviando datos, pero no encuentro su ventana en este PC. | The game is sending data, but I can't find its window on this PC. |
| `clips.estado.aArrancar` | A preparar a gravação. | Preparando a gravação. | Preparando la grabación. | Getting ready to record. |
| `clips.estado.aGravar` | A gravar a janela do jogo. | Gravando a janela do jogo. | Grabando la ventana del juego. | Recording the game window. |
| `clips.estado.recusada` | O Windows não está a deixar gravar o jogo. Experimenta o jogo em janela sem bordas. Volto a tentar sozinho. | O Windows não está deixando gravar o jogo. Experimente o jogo em janela sem bordas. Vou tentar de novo sozinho. | Windows no está dejando grabar el juego. Prueba el juego en ventana sin bordes. Lo vuelvo a intentar yo solo. | Windows isn't letting me record the game. Try borderless window mode. I'll keep trying on my own. |
| `clips.ultimo.guardado` | Último clip: {m}, às {h}. | Último clipe: {m}, às {h}. | Último clip: {m}, a las {h}. | Last clip: {m}, at {h}. |
| `clips.ultimo.ainda` | Ainda sem clips nesta sessão. | Ainda sem clipes nesta sessão. | Todavía sin clips en esta sesión. | No clips in this session yet. |
| `clips.ultimo.primeira` | Primeira volta válida feita. Bate esse tempo para teres um clip. | Primeira volta válida feita. Bata esse tempo para ter um clipe. | Primera vuelta válida hecha. Mejora ese tiempo para tener un clip. | First valid lap done. Beat that time to get a clip. |
| `clips.ultimo.primeiraCondicao` | Primeira volta válida com a pista assim (seca ou molhada). Bate esse tempo para teres um clip. | Primeira volta válida com a pista assim (seca ou molhada). Bata esse tempo para ter um clipe. | Primera vuelta válida con la pista así (seca o mojada). Mejora ese tiempo para tener un clip. | First valid lap with the track like this (dry or wet). Beat that time to get a clip. |
| `clips.ultimo.naoMelhorou` | Sem clip da última volta: não bateu a tua melhor da sessão. | Sem clipe da última volta: ela não bateu a sua melhor da sessão. | Sin clip de la última vuelta: no mejoró tu mejor vuelta de la sesión. | No clip of your last lap: it didn't beat your best of the session. |
| `clips.ultimo.naoConta` | Sem clip da última volta: não conta (anulada, incompleta, boxes ou flashback). | Sem clipe da última volta: ela não conta (anulada, incompleta, boxes ou flashback). | Sin clip de la última vuelta: no cuenta (anulada, incompleta, boxes o flashback). | No clip of your last lap: it doesn't count (invalid, incomplete, pits or flashback). |
| `clips.ultimo.corrida` | Ainda sem clips nesta corrida: gravo as tuas ultrapassagens e a chegada à meta. | Ainda sem clipes nesta corrida: gravo as suas ultrapassagens e a linha de chegada. | Todavía sin clips en esta carrera: grabo tus adelantamientos y la llegada a meta. | No clips in this race yet: I record your overtakes and the finish. |
| `clips.ultimo.semVideo` | Houve um bom momento, mas não havia vídeo dele. | Teve um bom momento, mas não havia vídeo dele. | Hubo un buen momento, pero no había vídeo de él. | There was a great moment, but no video of it. |
| `clips.ultimo.teto` | Já gravei os 10 clips desta sessão. Numa corrida, ainda gravo a chegada à meta. | Já gravei os 10 clipes desta sessão. Em uma corrida, ainda gravo a linha de chegada. | Ya he grabado los 10 clips de esta sesión. En una carrera, todavía grabo la llegada a meta. | I've already recorded this session's 10 clips. In a race, I'll still record the finish. |
| `clips.ultimo.semImagem` | O último clip ficou quase sem imagem: pode estar preto. Experimenta o jogo em janela sem bordas. | O último clipe ficou quase sem imagem: pode estar preto. Experimente o jogo em janela sem bordas. | El último clip ha quedado casi sin imagen: puede estar en negro. Prueba el juego en ventana sin bordes. | Your last clip has almost no picture: it may be black. Try borderless window mode. |
| `clips.ultimo.perdido` | Perdeu-se um clip: não o consegui guardar. | Um clipe se perdeu: não consegui salvá-lo. | Se ha perdido un clip: no he podido guardarlo. | A clip was lost: I couldn't save it. |
| `clips.momento.ultrapassagem` | ultrapassagem | ultrapassagem | adelantamiento | overtake |
| `clips.momento.chegada` | chegada à meta | linha de chegada | llegada a meta | race finish |
| `clips.momento.voltaRecorde` | volta recorde | volta recorde | vuelta récord | personal best |
| `clips.momento.melhorCurva` | melhor curva | melhor curva | mejor curva | best corner |
| `clips.momento.desafioSemanal` | desafio semanal | desafio semanal | desafío semanal | weekly challenge |
| `clips.guardados` | Clips guardados neste PC: {n} | Clipes salvos neste PC: {n} | Clips guardados en este PC: {n} | Clips saved on this PC: {n} |
| `clips.pasta` | Abrir a pasta dos clips | Abrir a pasta dos clipes | Abrir la carpeta de clips | Open the clips folder |
| `atualizacao.titulo` | Atualizações | Atualizações | Actualizaciones | Updates |
| `atualizacao.porConfigurar` | Atualizações automáticas por configurar. | Atualizações automáticas ainda não configuradas. | Actualizaciones automáticas pendientes de configurar. | Automatic updates not set up yet. |
| `atualizacao.emDia` | Tens a versão mais recente ({versao}). | Você tem a versão mais recente ({versao}). | Tienes la versión más reciente ({versao}). | You have the latest version ({versao}). |
| `atualizacao.nova` | Há uma versão nova do LapsMate: {versao}. | Há uma versão nova do LapsMate: {versao}. | Hay una versión nueva de LapsMate: {versao}. | There's a new version of LapsMate: {versao}. |
| `atualizacao.seguranca` | Correção de segurança: atualiza assim que puderes. | Correção de segurança: atualize assim que puder. | Corrección de seguridad: actualiza en cuanto puedas. | Security fix: update as soon as you can. |
| `atualizacao.adiada` | Versão {versao} disponível: volto a avisar-te mais tarde. | Versão {versao} disponível: vou te avisar de novo mais tarde. | Versión {versao} disponible: te vuelvo a avisar más tarde. | Version {versao} available: I'll remind you later. |
| `atualizacao.agora` | Atualizar agora | Atualizar agora | Actualizar ahora | Update now |
| `atualizacao.maisTarde` | Mais tarde | Mais tarde | Más tarde | Later |
| `atualizacao.jogo` | Há uma versão nova: aviso-te quando parares de jogar. | Há uma versão nova: vou te avisar quando você parar de jogar. | Hay una versión nueva: te aviso cuando dejes de jugar. | There's a new version: I'll let you know when you stop playing. |
| `atualizacao.aInstalar` | A descarregar e instalar… a app reinicia sozinha em segundos. As tuas definições e voltas ficam. | Baixando e instalando… o app reinicia sozinho em segundos. Suas configurações e voltas são mantidas. | Descargando e instalando… la app se reinicia sola en unos segundos. Tus ajustes y vueltas se mantienen. | Downloading and installing… the app restarts by itself in a few seconds. Your settings and laps are kept. |
| `atualizacao.falhou` | A atualização falhou; continuas na versão que tinhas. Tenta outra vez mais tarde. | A atualização falhou; você continua na versão que tinha. Tente de novo mais tarde. | La actualización ha fallado; sigues con la versión que tenías. Vuelve a intentarlo más tarde. | The update failed; you're still on the version you had. Try again later. |
| `atualizacao.procurar` | Procurar atualizações | Procurar atualizações | Buscar actualizaciones | Check for updates |
| `atualizacao.aProcurar` | A procurar atualizações… | Procurando atualizações… | Buscando actualizaciones… | Checking for updates… |
| `atualizacao.porProcurar` | Tens a versão {versao}. Vou procurar atualizações daqui a pouco. | Você tem a versão {versao}. Vou procurar atualizações daqui a pouco. | Tienes la versión {versao}. Buscaré actualizaciones en un momento. | You have version {versao}. I'll check for updates shortly. |
| `atualizacao.semResposta` | Não consegui procurar atualizações. Vê a ligação à internet e tenta outra vez. | Não consegui procurar atualizações. Verifique a conexão com a internet e tente de novo. | No he podido buscar actualizaciones. Revisa la conexión a internet e inténtalo otra vez. | I couldn't check for updates. Check your internet connection and try again. |
| `avaliacao.titulo` | Como está a correr? | Como está indo? | ¿Qué tal te va? | How's it going? |
| `avaliacao.texto` | Já usas o LapsMate há mais de 30 dias. Dás-nos a tua avaliação? Demora um minuto, e pode ser negativa. | Você já usa o LapsMate há mais de 30 dias. Pode nos dar sua avaliação? Leva um minuto, e pode ser negativa. | Ya llevas más de 30 días usando LapsMate. ¿Nos das tu valoración? Te lleva un minuto, y puede ser negativa. | You've been using LapsMate for more than 30 days. Would you leave us a review? It takes a minute, and it's fine if it's negative. |
| `avaliacao.avaliar` | Avaliar no site | Avaliar no site | Valorar en la web | Review on the website |
| `avaliacao.agoraNao` | Agora não | Agora não | Ahora no | Not now |
| `avaliacao.erro` | Não foi possível. Tenta outra vez. | Não foi possível. Tente de novo. | No ha sido posible. Inténtalo de nuevo. | That didn't work. Please try again. |
| `sobre.titulo` | Sobre | Sobre | Acerca de | About |
| `sobre.versao` | Versão {versao} | Versão {versao} | Versión {versao} | Version {versao} |
| `sobre.site` | Abrir o site | Abrir o site | Abrir la web | Open the website |
| `sobre.voz` | A voz do engenheiro é sintetizada (gravada com inteligência artificial). | A voz do engenheiro é sintetizada (gravada com inteligência artificial). | La voz del ingeniero es sintetizada (grabada con inteligencia artificial). | The engineer's voice is synthesised (recorded with artificial intelligence). |
| `sobre.compat` | Compatível com o EA SPORTS F1® 25 (2026 Season Pack). Mais jogos em breve. | Compatível com EA SPORTS F1® 25 (2026 Season Pack). Mais jogos em breve. | Compatible con EA SPORTS F1® 25 (2026 Season Pack). Más juegos próximamente. | Compatible with EA SPORTS F1® 25 (2026 Season Pack). More games coming soon. |
| `sobre.marcas` | O LapsMate não está associado à Electronic Arts, à Codemasters, ao Formula One group, à FIA, à iRacing.com Motorsport Simulations nem à KUNOS Simulazioni, nem é patrocinado ou aprovado por eles. As marcas pertencem aos seus donos. | O LapsMate não está associado à Electronic Arts, à Codemasters, ao Formula One group, à FIA, à iRacing.com Motorsport Simulations nem à KUNOS Simulazioni, nem é patrocinado ou aprovado por eles. As marcas pertencem aos respectivos donos. | LapsMate no está afiliado a Electronic Arts, Codemasters, el grupo Formula One, la FIA, iRacing.com Motorsport Simulations ni KUNOS Simulazioni, ni cuenta con su patrocinio o aprobación. Las marcas pertenecen a sus propietarios. | LapsMate is not affiliated with, sponsored by or endorsed by Electronic Arts, Codemasters, the Formula One group, the FIA, iRacing.com Motorsport Simulations or KUNOS Simulazioni. Trademarks belong to their owners. |
| `sobre.osm` | Traçados reais das pistas: © contribuidores do OpenStreetMap, sob a Open Database License (ODbL) 1.0 (openstreetmap.org/copyright). Os dados do traçado estão em {endereco}. | Traçados reais das pistas: © colaboradores do OpenStreetMap, sob a Open Database License (ODbL) 1.0 (openstreetmap.org/copyright). Os dados do traçado estão em {endereco}. | Trazados reales de los circuitos: © colaboradores de OpenStreetMap, bajo la Open Database License (ODbL) 1.0 (openstreetmap.org/copyright). Los datos del trazado están en {endereco}. | Real track layouts: © OpenStreetMap contributors, under the Open Database License (ODbL) 1.0 (openstreetmap.org/copyright). The track layout data is at {endereco}. |
| `sobre.licencas` | Licenças do software incluído | Licenças do software incluído | Licencias del software incluido | Licences of the included software |
| `sobre.licencasNota` | {n} componentes, cada um com a sua licença (lista gerada ao compilar esta versão). Carrega num para ver o texto. | {n} componentes, cada um com a sua licença (lista gerada ao compilar esta versão). Clique em um para ver o texto. | {n} componentes, cada uno con su licencia (lista generada al compilar esta versión). Pulsa en uno para ver el texto. | {n} components, each with its own licence (list generated when this version was built). Select one to see the text. |
| `sobre.semTexto` | Este componente não traz o texto da licença; vê-o no repositório: | Este componente não traz o texto da licença; veja no repositório: | Este componente no incluye el texto de la licencia; consúltalo en el repositorio: | This component doesn't include the licence text; see its repository: |
| `sobre.autores` | Autores: {autores} | Autores: {autores} | Autores: {autores} | Authors: {autores} |
| `sobre.aCarregar` | A carregar… | Carregando… | Cargando… | Loading… |
| `sobre.erro` | Não foi possível carregar. Tenta outra vez. | Não foi possível carregar. Tente de novo. | No se ha podido cargar. Inténtalo de nuevo. | Couldn't load it. Please try again. |

## Modos de condução (`agent/crates/engineer/src/prefs.rs` → `label`; `agent/app/src/agent.rs` → `mode_help`)

| Modo | PT-PT | PT-BR | ES-ES | EN-GB |
|---|---|---|---|---|
| `auto` (nome) | Automático (pela sessão) | Automático (pela sessão) | Automático (según la sesión) | Automatic (by session) |
| `auto` (ajuda) | Qualificação nos treinos, na qualificação e no contra-relógio; corrida na corrida. | Classificação nos treinos, na classificação e no contra o relógio; corrida na corrida. | Clasificación en los libres, la clasificación y la contrarreloj; carrera en la carrera. | Qualifying in practice, qualifying and time trial; race in the race. |
| `qualificacao` | Qualificação | Classificação | Clasificación | Qualifying |
| ajuda | Volta no limite: todos os conselhos de travagem, curva e aceleração. | Volta no limite: todas as dicas de frenagem, curva e aceleração. | Vuelta al límite: todos los consejos de frenada, curva y aceleración. | Flat-out lap: every braking, cornering and throttle tip. |
| `corrida` | Corrida | Corrida | Carrera | Race |
| ajuda | Consistência: só os erros que custam mesmo tempo, menos conselhos por volta. | Consistência: só os erros que custam tempo de verdade, menos dicas por volta. | Regularidad: solo los errores que de verdad cuestan tiempo, menos consejos por vuelta. | Consistency: only the mistakes that really cost time, fewer tips per lap. |
| `poupar-pneus` | Poupar pneus | Economizar pneus | Cuidar los neumáticos | Tyre saving |
| ajuda | Sem patinar nem bloquear: nunca te pede para travar mais tarde nem acelerar mais cedo. | Sem patinar nem travar as rodas: nunca pede para você frear mais tarde nem acelerar mais cedo. | Sin patinar ni bloquear: nunca te pide frenar más tarde ni acelerar antes. | No wheelspin or lock-ups: it never asks you to brake later or get on the throttle earlier. |
| `poupar-combustivel` | Poupar combustível | Economizar combustível | Ahorrar combustible | Fuel saving |
| ajuda | Levantar o pé e deixar correr: travar cedo e mudar cedo deixam de ser erros. | Tirar o pé e deixar o carro correr: frear cedo e trocar de marcha cedo deixam de ser erros. | Levantar el pie y dejar correr: frenar antes y cambiar de marcha antes dejan de ser errores. | Lift and coast: braking early and shifting early are no longer mistakes. |
| `atacar` | Atacar | Atacar | Atacar | Attack |
| ajuda | Como a qualificação (as linhas de ultrapassagem chegam com os dados dos outros carros). | Como a classificação (as linhas de ultrapassagem chegam com os dados dos outros carros). | Como la clasificación (las trazadas de adelantamiento llegarán con los datos de los demás coches). | Like qualifying (overtaking lines will come once we use the other cars' data). |
| `defender` | Defender | Defender | Defender | Defend |
| ajuda | Como a corrida (proteger o interior chega com os dados dos outros carros). | Como a corrida (proteger o lado de dentro chega com os dados dos outros carros). | Como la carrera (defender el interior llegará con los datos de los demás coches). | Like Race mode (defending the inside will come once we use the other cars' data). |

## Mensagens do código da app (`agent/app/src/main.rs`, `conta.rs`, `agent.rs`)

| Onde | PT-PT | PT-BR | ES-ES | EN-GB |
|---|---|---|---|---|
| bandeja | Abrir o LapsMate | Abrir o LapsMate | Abrir LapsMate | Open LapsMate |
| bandeja | Ecrã ao vivo | Tela ao vivo | Pantalla en directo | Live screen |
| bandeja | Sair | Sair | Salir | Quit |
| bandeja (dica) | LapsMate — engenheiro de corrida | LapsMate — engenheiro de corrida | LapsMate — ingeniero de carrera | LapsMate — race engineer |
| `main.rs` | Modo desconhecido. | Modo desconhecido. | Modo desconocido. | Unknown mode. |
| `main.rs` | A UDP Action tem de ser de 1 a 12. | A UDP Action tem que ser de 1 a 12. | La UDP Action tiene que ser de 1 a 12. | The UDP Action must be between 1 and 12. |
| `main.rs` | Escreve o que aconteceu. | Escreva o que aconteceu. | Escribe qué ha pasado. | Write what happened. |
| `main.rs` | Obrigado! O relatório segue para a nossa equipa assim que houver ligação. | Obrigado! O relatório vai para a nossa equipe assim que houver conexão. | ¡Gracias! El informe llegará a nuestro equipo en cuanto haya conexión. | Thanks! The report will reach our team as soon as there's a connection. |
| `main.rs` | Obrigado! O relatório fica guardado e segue quando a ligação à cloud existir. | Obrigado! O relatório fica salvo e será enviado quando houver conexão com a nuvem. | ¡Gracias! El informe queda guardado y se enviará cuando exista la conexión con la nube. | Thanks! The report is saved and will be sent once cloud sync is available. |
| `main.rs` | Não consegui guardar o relatório: {erro} | Não consegui salvar o relatório: {erro} | No he podido guardar el informe: {erro} | Couldn't save the report: {erro} |
| `main.rs` | Erro interno. | Erro interno. | Error interno. | Internal error. |
| `main.rs` | O ecrã ao vivo não arrancou. | A tela ao vivo não iniciou. | La pantalla en directo no se ha iniciado. | The live screen didn't start. |
| `main.rs` | Endereço inesperado. | Endereço inesperado. | Dirección inesperada. | Unexpected address. |
| `conta.rs` | A ligação à conta terminou. Liga outra vez. | A conexão com a conta terminou. Conecte de novo. | La vinculación con la cuenta ha terminado. Vuelve a vincularla. | The account link has ended. Link it again. |
| `conta.rs` | A ligação à conta ainda não está disponível nesta versão. | A conexão com a conta ainda não está disponível nesta versão. | La vinculación con la cuenta aún no está disponible en esta versión. | Account linking isn't available in this version yet. |
| `conta.rs` | A app já está ligada (ou à espera de um código). | O app já está conectado (ou aguardando um código). | La app ya está vinculada (o esperando un código). | The app is already linked (or waiting for a code). |
| `conta.rs` | Não foi possível pedir um código: {erro}. | Não foi possível pedir um código: {erro}. | No se ha podido pedir un código: {erro}. | Couldn't request a code: {erro}. |
| `conta.rs` | Erro interno ao ligar. Tenta outra vez. | Erro interno ao conectar. Tente de novo. | Error interno al vincular. Inténtalo de nuevo. | Internal error while linking. Please try again. |
| `conta.rs` | Não foi possível esperar pela confirmação: {erro} | Não foi possível aguardar a confirmação: {erro} | No se ha podido esperar a la confirmación: {erro} | Couldn't wait for the confirmation: {erro} |
| `conta.rs` | O código expirou. Pede outro. | O código expirou. Peça outro. | El código ha caducado. Pide otro. | The code has expired. Request a new one. |
| `conta.rs` | A resposta do servidor veio estragada. Se este PC aparecer na lista de PCs do site, desliga-o lá e liga outra vez. | A resposta do servidor veio corrompida. Se este PC aparecer na lista de PCs do site, desconecte-o lá e conecte de novo. | La respuesta del servidor ha llegado dañada. Si este PC aparece en la lista de PC de la web, desvincúlalo allí y vuelve a vincularlo. | The server's reply was corrupted. If this PC is in the PC list on the website, unlink it there and link it again. |
| `conta.rs` | Sem ligação ao servidor. Vê a internet e tenta outra vez. | Sem conexão com o servidor. Verifique a internet e tente de novo. | Sin conexión con el servidor. Revisa internet e inténtalo de nuevo. | No connection to the server. Check your internet and try again. |
| `agent.rs` (erro na janela) | o engenheiro parou por um erro interno; fecha e reabre o LapsMate | o engenheiro parou por um erro interno; feche e abra o LapsMate de novo | el ingeniero se ha detenido por un error interno; cierra y vuelve a abrir LapsMate | the engineer stopped because of an internal error; close and reopen LapsMate |
| `agent.rs` (erro na janela) | o engenheiro não arrancou ({erro}); reabre o LapsMate | o engenheiro não iniciou ({erro}); abra o LapsMate de novo | el ingeniero no se ha iniciado ({erro}); vuelve a abrir LapsMate | the engineer didn't start ({erro}); reopen LapsMate |
| `agent.rs` (linha da voz) | · frases novas sem voz: {erro} | · frases novas sem voz: {erro} | · frases nuevas sin voz: {erro} | · new phrases without a voice: {erro} |
| `agent.rs` (linha da voz) | · {n} mensagens por dizer | · {n} mensagens não ditas | · {n} mensajes sin decir | · {n} messages not spoken |
| `agent.rs` (linha da voz) | (último problema: {erro}) | (último problema: {erro}) | (último problema: {erro}) | (last problem: {erro}) |
| `agent.rs` | Sem saída de som: {erro} | Sem saída de som: {erro} | Sin salida de sonido: {erro} | No sound output: {erro} |
| `agent.rs` (verificação) | Saída de som | Saída de som | Salida de sonido | Sound output |
| `agent.rs` (verificação) | a voz toca no dispositivo de som por defeito | a voz toca no dispositivo de som padrão | la voz suena en el dispositivo de sonido predeterminado | the voice plays on the default sound device |
| `agent.rs` (verificação) | Liga os auscultadores ou colunas e reabre o LapsMate. | Conecte os fones de ouvido ou as caixas de som e abra o LapsMate de novo. | Conecta los auriculares o los altavoces y vuelve a abrir LapsMate. | Plug in your headphones or speakers and reopen LapsMate. |
| `agent.rs` (verificação) | Voz gravada | Voz gravada | Voz grabada | Recorded voice |
| `agent.rs` (verificação) | Reinstala o LapsMate para repor a voz gravada. | Reinstale o LapsMate para restaurar a voz gravada. | Reinstala LapsMate para recuperar la voz grabada. | Reinstall LapsMate to restore the recorded voice. |
| `agent.rs` (verificação) | Voz gerada na hora | Voz gerada na hora | Voz generada al momento | Voice generated on the fly |
| `agent.rs` (verificação) | diz o resumo, o desafio e o plano de corrida; em pista, só frases gravadas | diz o resumo, o desafio e o plano de corrida; na pista, só frases gravadas | dice el resumen, el desafío y el plan de carrera; en pista, solo frases grabadas | speaks the summary, the challenge and the race plan; on track, recorded phrases only |
| `agent.rs` (verificação) | O resumo, o desafio e o plano de corrida ficam por dizer até haver a voz da cloud ou uma voz do Windows nesta língua. | O resumo, o desafio e o plano de corrida ficam sem ser ditos até haver a voz da nuvem ou uma voz do Windows neste idioma. | El resumen, el desafío y el plan de carrera no se dirán hasta que haya la voz de la nube o una voz de Windows en este idioma. | The summary, the challenge and the race plan won't be spoken until there is a cloud voice or a Windows voice in this language. |
| `agent.rs` (voz) | Sem voz gravada instalada | Sem voz gravada instalada | No hay voz grabada instalada | No recorded voice installed |
| `agent.rs` (voz) | A voz gravada instalada não é {lingua} | A voz gravada instalada não é {lingua} | La voz grabada instalada no es {lingua} | The installed recorded voice isn't {lingua} |
| `agent.rs` (voz) | Voz gravada {lingua} ({n} pedaços) | Voz gravada {lingua} ({n} trechos) | Voz grabada {lingua} ({n} fragmentos) | Recorded voice: {lingua} ({n} pieces) |
| `agent.rs` (voz) | Voz gravada ilegível: {erro} | Voz gravada ilegível: {erro} | Voz grabada ilegible: {erro} | Recorded voice unreadable: {erro} |
| estado da verificação | verde / amarelo / vermelho / por verificar | verde / amarelo / vermelho / não verificado | verde / amarillo / rojo / sin comprobar | green / amber / red / not checked |

⚠️ Para a Conta A: os estados da verificação também são classes CSS (`app.css`, `li.verde`) e o `app.js` compara `c.estado !== "verde"`; traduzem-se só ao mostrar, não no valor.

## Respostas aos pedidos por voz (`agent/crates/engineer/src/prefs.rs`, `apply_command`)

Ainda só os testes as usam; aparecem quando o rádio estiver ligado. São ditas com o carro em pista, por isso usam os **pedaços gravados** do catálogo (`agent/voice/catalog/fontes/`): o texto abaixo é o que está gravado. Os modos em cada língua têm pedaço próprio (`prefs.mode.qualificacao`, …).

| Pedaço | PT-PT | PT-BR | ES-ES | EN-GB |
|---|---|---|---|---|
| `prefs.mode.<id>` | Modo {modo}. | Modo {modo}. | Modo {modo}. | {modo} mode. |
| `prefs.cant_mute_safety` | Isso não posso desligar: é segurança e regras. Digo só o essencial. | Isso eu não posso desligar: é segurança e regulamento. Falo só o essencial. | Eso no lo puedo quitar: es seguridad y reglamento. Te digo solo lo esencial. | I can't switch that off: it's safety and the rules. Essentials only. |
| `prefs.muted_safety_kept` | Combinado, deixo de falar disso. Bandeiras, segurança e limites de pista continuo a avisar. | Combinado, não falo mais disso. Bandeiras, segurança e limites de pista eu continuo avisando. | Vale, dejo de hablar de eso. Banderas, seguridad y límites de pista te los sigo avisando. | Understood, I'll stop talking about that. I'll still call flags, safety and track limits. |
| `prefs.muted` | Combinado, deixo de falar disso. | Combinado, não falo mais disso. | Vale, dejo de hablar de eso. | Understood, I'll stop talking about that. |
| `prefs.unmuted` | Combinado, volto a falar disso. | Combinado, volto a falar disso. | Vale, vuelvo a hablar de eso. | Understood, I'll talk about that again. |
| `prefs.before_corner` | Entendido, digo-te antes de cada curva. | Beleza, te aviso antes de cada curva. | Entendido, te aviso antes de cada curva. | Copy, I'll tell you before each corner. |
| `prefs.after_corner` | Entendido, digo-te à saída da curva. | Beleza, te aviso na saída da curva. | Entendido, te aviso a la salida de la curva. | Copy, I'll tell you on corner exit. |
| `prefs.straights_only` | Entendido, só falo nas retas. | Beleza, só falo nas retas. | Entendido, solo hablo en las rectas. | Copy, I'll only talk on the straights. |
| `prefs.corners_too` | Entendido, também falo nas curvas. | Beleza, também falo nas curvas. | Entendido, también hablo en las curvas. | Copy, I'll talk in the corners too. |
| `prefs.slower` | Falo mais devagar. | Vou falar mais devagar. | Hablo más despacio. | I'll speak slower. |
| `prefs.faster` | Falo mais depressa. | Vou falar mais rápido. | Hablo más rápido. | I'll speak faster. |
| `prefs.louder` | Volume mais alto. | Volume mais alto. | Volumen más alto. | Volume up. |
| `prefs.quieter` | Volume mais baixo. | Volume mais baixo. | Volumen más bajo. | Volume down. |
| `prefs.essential` | Só o essencial a partir de agora. | Só o essencial a partir de agora. | A partir de ahora, solo lo esencial. | Essentials only from now on. |
| `prefs.more_detail` | Dou-te mais detalhe. | Vou te dar mais detalhe. | Te doy más detalle. | I'll give you more detail. |

## Ecrã ao vivo (`agent/crates/live/assets/index.html`, `app.js`, `painel.js`)

| Chave sugerida | PT-PT | PT-BR | ES-ES | EN-GB |
|---|---|---|---|---|
| `aoVivo.titulo` | LapsMate — ao vivo | LapsMate — ao vivo | LapsMate — en directo | LapsMate — live |
| `aoVivo.volta` | Volta | Volta | Vuelta | Lap |
| `aoVivo.tempo` | Tempo | Tempo | Tiempo | Time |
| `aoVivo.delta` | Delta para o alvo | Delta para o alvo | Delta con el objetivo | Delta to target |
| `aoVivo.alvo` | Alvo | Alvo | Objetivo | Target |
| `aoVivo.ideal` | Volta ideal | Volta ideal | Vuelta ideal | Ideal lap |
| `aoVivo.modo` | Modo | Modo | Modo | Mode |
| `aoVivo.tema` | Claro / escuro | Claro / escuro | Claro / oscuro | Light / dark |
| `aoVivo.temaAria` | Mudar para modo claro ou escuro | Mudar para modo claro ou escuro | Cambiar a modo claro u oscuro | Switch between light and dark mode |
| `aoVivo.micro` | Microssetores | Microssetores | Microsectores | Mini-sectors |
| `aoVivo.microAria` | Microssetores da volta | Microssetores da volta | Microsectores de la vuelta | Lap mini-sectors |
| `aoVivo.pista` | Pista · posição em tempo real | Pista · posição em tempo real | Circuito · posición en tiempo real | Track · live position |
| `aoVivo.pistaNota` | Traçado desenhado a partir da tua melhor volta | Traçado desenhado a partir da sua melhor volta | Trazado dibujado a partir de tu mejor vuelta | Layout drawn from your best lap |
| `aoVivo.osm` | © contribuidores do OpenStreetMap | © colaboradores do OpenStreetMap | © colaboradores de OpenStreetMap | © OpenStreetMap contributors |
| `aoVivo.osmDados` | dados do traçado (ODbL) | dados do traçado (ODbL) | datos del trazado (ODbL) | layout data (ODbL) |
| `aoVivo.mapaAria` | Mapa da pista com a posição do carro | Mapa da pista com a posição do carro | Mapa del circuito con la posición del coche | Track map with the car's position |
| `aoVivo.mapaVazio` | O mapa aparece depois da primeira volta completa. | O mapa aparece depois da primeira volta completa. | El mapa aparece después de la primera vuelta completa. | The map appears after the first full lap. |
| `aoVivo.velocidade` | Velocidade | Velocidade | Velocidad | Speed |
| `aoVivo.mudanca` | Mudança | Marcha | Marcha | Gear |
| `aoVivo.traco` | Velocidade · últimos 6 s | Velocidade · últimos 6 s | Velocidad · últimos 6 s | Speed · last 6 s |
| `aoVivo.tracoAria` | Velocidade nos últimos 6 segundos | Velocidade nos últimos 6 segundos | Velocidad en los últimos 6 segundos | Speed over the last 6 seconds |
| `aoVivo.acelerador` | Acelerador | Acelerador | Acelerador | Throttle |
| `aoVivo.travao` | Travão | Freio | Freno | Brake |
| `aoVivo.radio` | Rádio | Rádio | Radio | Radio |
| `aoVivo.aOuvir` | 🎙 A ouvir-te… | 🎙 Ouvindo você… | 🎙 Te escucho… | 🎙 Listening… |
| `aoVivo.espera` | À espera do jogo… | Aguardando o jogo… | Esperando al juego… | Waiting for the game… |
| `aoVivo.aLigar` | a ligar… | conectando… | conectando… | connecting… |
| `aoVivo.ligado` | ligado ao agente | conectado ao agente | conectado al agente | connected to the agent |
| `aoVivo.semLigacao` | sem ligação ao agente — nova tentativa em {s} s | sem conexão com o agente — nova tentativa em {s} s | sin conexión con el agente — nuevo intento en {s} s | no connection to the agent — retrying in {s} s |
| `aoVivo.aTentar` | sem ligação — a tentar de novo… | sem conexão — tentando de novo… | sin conexión — reintentando… | no connection — retrying… |
| `aoVivo.equipa` | Ver equipa | Ver equipe | Ver equipo | Show team |
| `aoVivo.equipa.semObs` | Sem observações | Sem observações | Sin observaciones | No notes |
| `aoVivo.equipa.naoDito` | não dito | não dito | no dicho | not said |
| `aoVivo.equipa.performance` | Performance | Performance | Rendimiento | Performance |
| `aoVivo.equipa.spotter` | Spotter | Spotter | Spotter | Spotter |
| `aoVivo.equipa.diretor` | Diretor desportivo | Diretor esportivo | Director deportivo | Sporting director |
| `aoVivo.equipa.pneus` | Pneus | Pneus | Neumáticos | Tyres |
| `aoVivo.equipa.energia` | Energia | Energia | Energía | Energy |
| `aoVivo.equipa.estratega` | Estratega | Estrategista | Estratega | Strategist |
| `aoVivo.equipa.meteorologia` | Meteorologia | Meteorologia | Meteorología | Weather |
| `aoVivo.equipa.setup` | Setup | Setup | Reglaje | Setup |
| `aoVivo.equipa.sistemas` | Sistemas | Sistemas | Sistemas | Systems |
| `aoVivo.painel.titulo` | Pneus e condições | Pneus e condições | Neumáticos y condiciones | Tyres and conditions |
| `aoVivo.painel.vazio` | Aparece quando o jogo mandar dados. | Aparece quando o jogo enviar dados. | Aparece cuando el juego envíe datos. | Shows up once the game sends data. |
| `aoVivo.painel.contrarrelogio` | No contrarrelógio o jogo não conta desgaste nem combustível. | No contrarrelógio o jogo não conta desgaste nem combustível. | En contrarreloj el juego no cuenta desgaste ni combustible. | In time trial the game doesn't count wear or fuel. |
| `aoVivo.painel.semPneus` | Neste jogo ainda não lemos os pneus nem o combustível. | Neste jogo ainda não lemos os pneus nem o combustível. | En este juego todavía no leemos los neumáticos ni el combustible. | We don't read tyres or fuel in this game yet. |
| `aoVivo.painel.pneus` | Pneus | Pneus | Neumáticos | Tyres |
| `aoVivo.painel.frenteEsq` | Frente esq. | Diant. esq. | Del. izq. | Front left |
| `aoVivo.painel.frenteDir` | Frente dir. | Diant. dir. | Del. der. | Front right |
| `aoVivo.painel.trasEsq` | Trás esq. | Tras. esq. | Tras. izq. | Rear left |
| `aoVivo.painel.trasDir` | Trás dir. | Tras. dir. | Tras. der. | Rear right |
| `aoVivo.painel.desgaste` | desgaste | desgaste | desgaste | wear |
| `aoVivo.painel.interior` | interior | interno | interior | inner |
| `aoVivo.painel.superficie` | superfície | superfície | superficie | surface |
| `aoVivo.painel.quente` | quente | quente | caliente | hot |
| `aoVivo.painel.gasto` | gasto | gasto | gastado | worn |
| `aoVivo.painel.frios` | frios | frios | fríos | cold |
| `aoVivo.painel.voltas` | {n} voltas | {n} voltas | {n} vueltas | {n} laps |
| `aoVivo.painel.volta` | 1 volta | 1 volta | 1 vuelta | 1 lap |
| `aoVivo.painel.composto.superMacio` | Supermacio | Supermacio | Superblando | Super soft |
| `aoVivo.painel.composto.macio` | Macio | Macio | Blando | Soft |
| `aoVivo.painel.composto.medio` | Médio | Médio | Medio | Medium |
| `aoVivo.painel.composto.duro` | Duro | Duro | Duro | Hard |
| `aoVivo.painel.composto.seco` | Seco | Seco | Seco | Dry |
| `aoVivo.painel.composto.intermedio` | Intermédio | Intermediário | Intermedio | Intermediate |
| `aoVivo.painel.composto.chuva` | Chuva | Chuva | Lluvia | Wet |
| `aoVivo.painel.meteorologia` | Meteorologia | Meteorologia | Meteorología | Weather |
| `aoVivo.painel.ceu.limpo` | Céu limpo | Céu limpo | Despejado | Clear |
| `aoVivo.painel.ceu.poucasNuvens` | Poucas nuvens | Poucas nuvens | Pocas nubes | Light cloud |
| `aoVivo.painel.ceu.nublado` | Nublado | Nublado | Nublado | Overcast |
| `aoVivo.painel.ceu.chuvaFraca` | Chuva fraca | Chuva fraca | Lluvia débil | Light rain |
| `aoVivo.painel.ceu.chuvaForte` | Chuva forte | Chuva forte | Lluvia fuerte | Heavy rain |
| `aoVivo.painel.ceu.tempestade` | Tempestade | Tempestade | Tormenta | Storm |
| `aoVivo.painel.chover` | A chover | Chovendo | Lloviendo | Raining |
| `aoVivo.painel.semChuva` | Sem chuva | Sem chuva | Sin lluvia | No rain |
| `aoVivo.painel.piso.seca` | pista seca | pista seca | pista seca | dry track |
| `aoVivo.painel.piso.humida` | pista húmida | pista úmida | pista húmeda | damp track |
| `aoVivo.painel.piso.molhada` | pista molhada | pista molhada | pista mojada | wet track |
| `aoVivo.painel.piso.muitoMolhada` | pista muito molhada | pista muito molhada | pista muy mojada | very wet track |
| `aoVivo.painel.pista` | pista | pista | pista | track |
| `aoVivo.painel.ar` | ar | ar | aire | air |
| `aoVivo.painel.vento` | vento | vento | viento | wind |
| `aoVivo.painel.aSeguir` | A seguir | Em seguida | Después | Up next |
| `aoVivo.painel.semMudancas` | Sem mudanças nos próximos {n} min | Sem mudanças nos próximos {n} min | Sin cambios en los próximos {n} min | No change in the next {n} min |
| `aoVivo.painel.probChuva` | {n} % de chuva | {n}% de chuva | {n} % de lluvia | {n}% rain |
| `aoVivo.painel.ateChuva` | chuva: {n} % no máximo | chuva: {n}% no máximo | lluvia: {n} % como máximo | rain: {n}% at most |
| `aoVivo.painel.combustivel` | Combustível | Combustível | Combustible | Fuel |
| `aoVivo.painel.voltasSobra` | voltas de sobra | voltas de sobra | vueltas de sobra | laps to spare |
| `aoVivo.painel.voltasFalta` | voltas em falta | voltas faltando | vueltas de menos | laps short |
| `aoVivo.painel.fimCorrida` | no fim da corrida | no fim da corrida | al final de la carrera | at the finish |
| `aoVivo.painel.voltasDeposito` | voltas no depósito | voltas no tanque | vueltas en el depósito | laps in the tank |
| `aoVivo.painel.bateria` | Bateria | Bateria | Batería | Battery |
| `aoVivo.painel.deMj` | {n} de 4 MJ | {n} de 4 MJ | {n} de 4 MJ | {n} of 4 MJ |
| `aoVivo.painel.ers.nenhum` | modo: nenhum | modo: nenhum | modo: ninguno | mode: none |
| `aoVivo.painel.ers.medio` | modo: médio | modo: médio | modo: medio | mode: medium |
| `aoVivo.painel.ers.voltaRapida` | modo: volta rápida | modo: volta rápida | modo: vuelta rápida | mode: hotlap |
| `aoVivo.painel.ers.boost` | modo: boost | modo: boost | modo: boost | mode: boost |
| `aoVivo.painel.danos` | Danos | Danos | Daños | Damage |
| `aoVivo.painel.avaria` | avaria | falha | avería | fault |
| `aoVivo.painel.dano.asaEsq` | Asa da frente esq. | Asa dianteira esq. | Alerón delantero izq. | Front wing, left |
| `aoVivo.painel.dano.asaDir` | Asa da frente dir. | Asa dianteira dir. | Alerón delantero der. | Front wing, right |
| `aoVivo.painel.dano.asaTras` | Asa de trás | Asa traseira | Alerón trasero | Rear wing |
| `aoVivo.painel.dano.fundo` | Fundo do carro | Assoalho | Fondo plano | Floor |
| `aoVivo.painel.dano.difusor` | Difusor | Difusor | Difusor | Diffuser |
| `aoVivo.painel.dano.lateral` | Lateral do carro | Lateral do carro | Pontón lateral | Sidepod |
| `aoVivo.painel.dano.caixa` | Caixa de velocidades | Câmbio | Caja de cambios | Gearbox |
| `aoVivo.painel.dano.motor` | Motor | Motor | Motor | Engine |
| `aoVivo.painel.dano.motorAvaria` | Motor | Motor | Motor | Engine |
| `aoVivo.painel.dano.travoes` | Travões | Freios | Frenos | Brakes |
| `aoVivo.painel.dano.bolhas` | Bolhas nos pneus | Bolhas nos pneus | Ampollas en los neumáticos | Tyre blisters |
| `aoVivo.painel.dano.drs` | DRS | DRS | DRS | DRS |
| `aoVivo.painel.dano.ers` | ERS | ERS | ERS | ERS |

## Avisos (janela da app e ecrã ao vivo)

Os mesmos textos nos dois sítios: porque é que o engenheiro ainda não ouve o piloto (`agent/app/src/ouvido.rs`, `Vista::porque`) e o jogo a enviar num formato que o LapsMate não lê (`agent/crates/syscheck/src/lib.rs`, `WrongFormat::text`; também na verificação do PC, como "o que fazer"). `aviso.formatoCalado` é o mesmo com o jogo em pausa, nos menus ou fechado: fica até chegarem pacotes que se percebem (`agent/app/src/formato.rs`). `aviso.jogoAntigo` é para o F1 24 e o F1 23, que não têm o formato 2026 ({jogo} é o ano que vem no cabeçalho dos pacotes).

| Chave | PT-PT | PT-BR | ES-ES | EN-GB |
|---|---|---|---|---|
| `aviso.ouvido.conferir` | Ainda não te ouço: estou quase pronto. | Ainda não ouço você: estou quase pronto. | Todavía no te oigo: ya casi estoy. | I can't hear you yet: I'm nearly ready. |
| `aviso.ouvido.descarregar` | Ainda não te ouço: falta descarregar {falta} %. | Ainda não ouço você: falta baixar {falta}%. | Todavía no te oigo: falta por descargar el {falta} %. | I can't hear you yet: {falta}% still to download. |
| `aviso.ouvido.parada` | Ainda não te ouço: a descarga está parada. Carrega em Descarregar na janela do LapsMate. | Ainda não ouço você: o download está parado. Clique em Baixar na janela do LapsMate. | Todavía no te oigo: la descarga está parada. Pulsa Descargar en la ventana de LapsMate. | I can't hear you yet: the download is stopped. Press Download in the LapsMate window. |
| `aviso.ouvido.ligacao` | Ainda não te ouço: a descarga falhou por causa da internet. Vou tentar outra vez. | Ainda não ouço você: o download falhou por causa da internet. Vou tentar de novo. | Todavía no te oigo: la descarga ha fallado por la conexión a internet. Lo intentaré otra vez. | I can't hear you yet: the download failed because of the internet connection. I'll try again. |
| `aviso.ouvido.servidor` | Ainda não te ouço: o servidor da descarga não respondeu bem. Vou tentar outra vez. | Ainda não ouço você: o servidor do download não respondeu direito. Vou tentar de novo. | Todavía no te oigo: el servidor de la descarga no ha respondido bien. Lo intentaré otra vez. | I can't hear you yet: the download server didn't respond properly. I'll try again. |
| `aviso.ouvido.espaco` | Ainda não te ouço: falta espaço no disco. São precisos {mb} MB livres. | Ainda não ouço você: falta espaço no disco. São necessários {mb} MB livres. | Todavía no te oigo: falta espacio en el disco. Hacen falta {mb} MB libres. | I can't hear you yet: there isn't enough disk space. It needs {mb} MB free. |
| `aviso.ouvido.disco` | Ainda não te ouço: não consegui guardar o ficheiro neste PC. Vou tentar outra vez. | Ainda não ouço você: não consegui salvar o arquivo neste PC. Vou tentar de novo. | Todavía no te oigo: no he podido guardar el archivo en este PC. Lo intentaré otra vez. | I can't hear you yet: I couldn't save the file on this PC. I'll try again. |
| `aviso.ouvido.ficheiro` | Ainda não te ouço: o ficheiro chegou estragado. Vou descarregá-lo outra vez. | Ainda não ouço você: o arquivo chegou corrompido. Vou baixar de novo. | Todavía no te oigo: el archivo ha llegado dañado. Lo descargaré otra vez. | I can't hear you yet: the file arrived damaged. I'll download it again. |
| `aviso.ouvido.processador` | Não te consigo ouvir neste PC: o processador é antigo demais para isso. | Não consigo ouvir você neste PC: o processador é antigo demais para isso. | No puedo oírte en este PC: el procesador es demasiado antiguo para eso. | I can't hear you on this PC: the processor is too old for that. |
| `aviso.ouvido.avaria` | Não te consigo ouvir: algo falhou neste PC. Fecha e abre o LapsMate. | Não consigo ouvir você: algo falhou neste PC. Feche e abra o LapsMate. | No puedo oírte: algo ha fallado en este PC. Cierra y abre LapsMate. | I can't hear you: something failed on this PC. Close and reopen LapsMate. |
| `aviso.formatoCurto` | Jogo no formato errado | Jogo no formato errado | Juego en el formato equivocado | Game in the wrong format |
| `aviso.formato` | O F1 25 está a enviar no formato {formato}. Muda para 2026 em Definições > Definições de telemetria > Formato UDP. Se 2026 não aparecer, falta o 2026 Season Pack. | O F1 25 está enviando no formato {formato}. Mude para 2026 em Configurações > Configurações de telemetria > Formato UDP. Se 2026 não aparecer, falta o 2026 Season Pack. | F1 25 está enviando en formato {formato}. Cámbialo a 2026 en Ajustes > Ajustes de telemetría > Formato UDP. Si no aparece 2026, falta el 2026 Season Pack. | F1 25 is sending in {formato} format. Change it to 2026 in Settings > Telemetry Settings > UDP Format. If 2026 isn't there, you're missing the 2026 Season Pack. |
| `aviso.formatoCalado` | O F1 25 estava a enviar no formato {formato}. Muda para 2026 em Definições > Definições de telemetria > Formato UDP e volta à pista. Se 2026 não aparecer, falta o 2026 Season Pack. | O F1 25 estava enviando no formato {formato}. Mude para 2026 em Configurações > Configurações de telemetria > Formato UDP e volte à pista. Se 2026 não aparecer, falta o 2026 Season Pack. | F1 25 estaba enviando en formato {formato}. Cámbialo a 2026 en Ajustes > Ajustes de telemetría > Formato UDP y vuelve a la pista. Si no aparece 2026, falta el 2026 Season Pack. | F1 25 was sending in {formato} format. Change it to 2026 in Settings > Telemetry Settings > UDP Format and go back on track. If 2026 isn't there, you're missing the 2026 Season Pack. |
| `aviso.jogoAntigoCurto` | Jogo que o LapsMate não lê | Jogo que o LapsMate não lê | Juego que LapsMate no lee | A game LapsMate can't read |
| `aviso.jogoAntigo` | O LapsMate não lê o F1 {jogo}. Dos jogos de F1, só lê o F1 25, com o 2026 Season Pack e o formato UDP em 2026. | O LapsMate não lê o F1 {jogo}. Dos jogos de F1, só lê o F1 25, com o 2026 Season Pack e o formato UDP em 2026. | LapsMate no lee F1 {jogo}. De los juegos de F1, solo lee F1 25, con el 2026 Season Pack y el formato UDP en 2026. | LapsMate can't read F1 {jogo}. Of the F1 games, it only reads F1 25, with the 2026 Season Pack and the UDP format set to 2026. |

**⚠️ Por confirmar no jogo:** os nomes dos menus em `aviso.formato` e `aviso.formatoCalado`. Os de PT-PT e EN são os de `docs/GRAVAR-SESSAO.md` (nome em português e nome em inglês); os de PT-BR e ES-ES são tradução nossa, ninguém os viu no jogo. Que o formato 2026 só aparece com o 2026 Season Pack também vem daí.

## Verificação do PC (`agent/crates/syscheck/src/`)

Cada verificação tem título, detalhe (o que se encontrou), "o que fazer" e, quando fica vermelha, "fica desligado". `{x}` = valor que o código põe no lugar; `{erro}` é a mensagem do próprio Windows, que já vem na língua do sistema. Os estados (verde / amarelo / vermelho / por verificar) já estão na tabela de cima.

| Onde | PT-PT | PT-BR | ES-ES | EN-GB |
|---|---|---|---|---|
| `lib.rs os_check` · título | Sistema operativo | Sistema operacional | Sistema operativo | Operating system |
| `lib.rs os_check` · detalhe (sem nome do sistema) | sistema desconhecido | sistema desconhecido | sistema desconocido | unknown system |
| `lib.rs os_check` · detalhe | {sistema} {versao} (kernel {kernel}) | {sistema} {versao} (kernel {kernel}) | {sistema} {versao} (kernel {kernel}) | {sistema} {versao} (kernel {kernel}) |
| `lib.rs os_check` · o que fazer (não é Windows) | A app é para Windows 11. Noutros sistemas só servem as ferramentas de teste. | O app é para Windows 11. Em outros sistemas, só as ferramentas de teste funcionam. | La app es para Windows 11. En otros sistemas solo sirven las herramientas de prueba. | The app is for Windows 11. On other systems, only the test tools work. |
| `lib.rs os_check` · o que fazer (Windows antigo) | O LapsMate precisa do Windows 11. Se o PC for compatível, atualiza em Definições > Atualização e Segurança > Windows Update. | O LapsMate precisa do Windows 11. Se o PC for compatível, atualize em Configurações > Atualização e Segurança > Windows Update. | LapsMate necesita Windows 11. Si tu PC es compatible, actualízalo en Configuración > Actualización y seguridad > Windows Update. | LapsMate needs Windows 11. If your PC supports it, update in Settings > Update & Security > Windows Update. |
| `lib.rs os_check` · fica desligado | app | app | app | app |
| `lib.rs os_check` · o que fazer (versão ilegível) | Não consegui ler a versão do Windows. Confirma que é o Windows 11. | Não consegui ler a versão do Windows. Confirme que é o Windows 11. | No he podido leer la versión de Windows. Comprueba que es Windows 11. | Couldn't read the Windows version. Check that it's Windows 11. |
| `lib.rs cpu_check`, `run` · título | Processador | Processador | Procesador | Processor |
| `lib.rs cpu_check` · detalhe (sem nome do processador) | processador | processador | procesador | processor |
| `lib.rs cpu_check` · detalhe | {processador} ({nucleos} núcleos, {threads} threads) | {processador} ({nucleos} núcleos, {threads} threads) | {processador} ({nucleos} núcleos, {threads} hilos) | {processador} ({nucleos} cores, {threads} threads) |
| `lib.rs cpu_check` · detalhe (sem núcleos físicos) | {processador} ({threads} threads) | {processador} ({threads} threads) | {processador} ({threads} hilos) | {processador} ({threads} threads) |
| `lib.rs cpu_check` · o que fazer | Com menos de 4 núcleos o jogo pode perder imagens. Fecha outras apps enquanto jogas. | Com menos de 4 núcleos, o jogo pode perder quadros. Feche outros apps enquanto joga. | Con menos de 4 núcleos, el juego puede perder fotogramas. Cierra otras apps mientras juegas. | With fewer than 4 cores, the game may drop frames. Close other apps while you play. |
| `lib.rs run` (processador e memória) · detalhe | não consegui ler | não consegui ler | no he podido leerlo | couldn't read it |
| `lib.rs run` (processador, memória, WebView2 fora do Windows), `devices.rs wheel_check` · o que fazer | Nada a fazer. | Não precisa fazer nada. | No hace falta hacer nada. | No action needed. |
| `lib.rs ram_check`, `run` · título | Memória | Memória | Memoria | Memory |
| `lib.rs ram_check` · detalhe | {total} GB no total, {livre} GB livres | {total} GB no total, {livre} GB livres | {total} GB en total, {livre} GB libres | {total} GB in total, {livre} GB free |
| `lib.rs ram_check` · o que fazer | Menos de 8 GB: fecha o browser e outras apps enquanto jogas. | Menos de 8 GB: feche o navegador e outros apps enquanto joga. | Menos de 8 GB: cierra el navegador y otras apps mientras juegas. | Less than 8 GB: close your browser and other apps while you play. |
| `lib.rs disk_check`, `disk_status` · título | Espaço em disco | Espaço em disco | Espacio en disco | Disk space |
| `lib.rs disk_check` · detalhe | Não consegui ler os discos. | Não consegui ler os discos. | No he podido leer los discos. | Couldn't read the drives. |
| `lib.rs disk_check` · detalhe | Não encontrei o disco. | Não encontrei o disco. | No he encontrado el disco. | Couldn't find the drive. |
| `lib.rs disk_check` · o que fazer | Confirma que há pelo menos 5 GB livres para gravações e clips. | Confirme que há pelo menos 5 GB livres para gravações e clipes. | Comprueba que hay al menos 5 GB libres para grabaciones y clips. | Check there's at least 5 GB free for recordings and clips. |
| `lib.rs disk_status` · detalhe | {livre} GB livres | {livre} GB livres | {livre} GB libres | {livre} GB free |
| `lib.rs disk_status` · o que fazer (pouco espaço) | Pouco espaço: os clips ficam desligados até haver pelo menos 5 GB livres. | Pouco espaço: os clipes ficam desativados até haver pelo menos 5 GB livres. | Poco espacio: los clips se desactivan hasta que haya al menos 5 GB libres. | Low on space: clips are turned off until there's at least 5 GB free. |
| `lib.rs disk_status`, `gpu.rs gpu_check` · fica desligado | clips | clipes | clips | clips |
| `lib.rs disk_status` · o que fazer (disco cheio) | Disco quase cheio: liberta espaço. Gravações e clips ficam desligados. | Disco quase cheio: libere espaço. Gravações e clipes ficam desativados. | Disco casi lleno: libera espacio. Las grabaciones y los clips se desactivan. | Disk almost full: free up some space. Recordings and clips are turned off. |
| `lib.rs disk_status` · fica desligado | gravações e clips | gravações e clipes | grabaciones y clips | recordings and clips |
| `lib.rs udp_port_check` · título | Porta da telemetria | Porta da telemetria | Puerto de telemetría | Telemetry port |
| `lib.rs udp_port_check` · detalhe | porta {porta} livre | porta {porta} livre | puerto {porta} libre | port {porta} free |
| `lib.rs udp_port_check` · detalhe | porta {porta} ocupada ({erro}) | porta {porta} ocupada ({erro}) | puerto {porta} ocupado ({erro}) | port {porta} in use ({erro}) |
| `lib.rs udp_port_check` · o que fazer | Outra app de telemetria (ex.: SimHub) está a usar a porta {porta}. Fecha-a, ou escolhe outra porta no jogo e no LapsMate. | Outro app de telemetria (ex.: SimHub) está usando a porta {porta}. Feche-o ou escolha outra porta no jogo e no LapsMate. | Otra app de telemetría (p. ej., SimHub) está usando el puerto {porta}. Ciérrala o elige otro puerto en el juego y en LapsMate. | Another telemetry app (e.g. SimHub) is using port {porta}. Close it, or choose another port in the game and in LapsMate. |
| `lib.rs udp_port_check`, `game_check` · fica desligado | engenheiro ao vivo | engenheiro ao vivo | ingeniero en directo | live race engineer |
| `lib.rs game_check` · título | Dados do jogo (telemetria) | Dados do jogo (telemetria) | Datos del juego (telemetría) | Game data (telemetry) |
| `lib.rs game_check` · `{passos}` (vai no fim de três "o que fazer") | No jogo (nomes do menu por confirmar): Definições > Telemetria: UDP ligado, IP 127.0.0.1, porta {porta}, formato 2026, frequência 60 Hz. | No jogo (nomes do menu a confirmar): Configurações > Telemetria: UDP ativado, IP 127.0.0.1, porta {porta}, formato 2026, frequência 60 Hz. | En el juego (nombres del menú por confirmar): Ajustes > Telemetría: UDP activado, IP 127.0.0.1, puerto {porta}, formato 2026, frecuencia 60 Hz. | In the game (menu names still to be confirmed): Settings > Telemetry: UDP on, IP 127.0.0.1, port {porta}, 2026 format, 60 Hz rate. |
| `lib.rs game_check` · detalhe (porta tomada) | porta {porta} ocupada | porta {porta} ocupada | puerto {porta} ocupado | port {porta} in use |
| `lib.rs game_check` · o que fazer (porta tomada) | Outra app ficou com a porta. Fecha-a e volta a verificar. | Outro app pegou a porta. Feche-o e verifique de novo. | Otra app se ha quedado con el puerto. Ciérrala y vuelve a comprobarlo. | Another app has taken the port. Close it and check again. |
| `lib.rs game_check` · detalhe | {n} pacotes no formato 2026 | {n} pacotes no formato 2026 | {n} paquetes en formato 2026 | {n} packets in 2026 format |
| `lib.rs game_check` · detalhe | o jogo envia no formato {formato} | o jogo está enviando no formato {formato} | el juego envía en formato {formato} | the game is sending in {formato} format |
| `lib.rs game_check` · detalhe | {n} pacotes que não são do F1 25 | {n} pacotes que não são do F1 25 | {n} paquetes que no son de F1 25 | {n} packets that aren't from F1 25 |
| `lib.rs game_check` · o que fazer | Há outra app ou outro jogo a enviar para esta porta. {passos} | Tem outro app ou outro jogo enviando para esta porta. {passos} | Hay otra app u otro juego enviando a este puerto. {passos} | Another app or game is sending to this port. {passos} |
| `lib.rs game_check` · detalhe | sem dados (o jogo está aberto?) | sem dados (o jogo está aberto?) | sin datos (¿está abierto el juego?) | no data (is the game open?) |
| `lib.rs game_check` · o que fazer | Abre o jogo e entra numa sessão. {passos} | Abra o jogo e entre em uma sessão. {passos} | Abre el juego y entra en una sesión. {passos} | Open the game and start a session. {passos} |
| `lib.rs tcp_port_check` · título | Porta do ecrã ao vivo | Porta da tela ao vivo | Puerto de la pantalla en directo | Live screen port |
| `lib.rs tcp_port_check` · detalhe | 127.0.0.1:{porta} livre | 127.0.0.1:{porta} livre | 127.0.0.1:{porta} libre | 127.0.0.1:{porta} free |
| `lib.rs tcp_port_check` · detalhe | 127.0.0.1:{porta} ocupada ({erro}) | 127.0.0.1:{porta} ocupada ({erro}) | 127.0.0.1:{porta} ocupado ({erro}) | 127.0.0.1:{porta} in use ({erro}) |
| `lib.rs tcp_port_check` · o que fazer | Fecha a app que usa a porta {porta}. Na ferramenta de teste podes escolher outra com --ecra; a app do LapsMate escolhe outra sozinha. | Feche o app que está usando a porta {porta}. Na ferramenta de teste, você pode escolher outra com --ecra; o app do LapsMate escolhe outra sozinho. | Cierra la app que usa el puerto {porta}. En la herramienta de prueba puedes elegir otro con --ecra; la app de LapsMate elige otro automáticamente. | Close the app using port {porta}. In the test tool you can pick another one with --ecra; the LapsMate app picks another one by itself. |
| `lib.rs tcp_port_check` · fica desligado | ecrã ao vivo nesta porta | tela ao vivo nesta porta | pantalla en directo en este puerto | live screen on this port |
| `lib.rs voice_check` · título | Voz do engenheiro | Voz do engenheiro | Voz del ingeniero | Engineer's voice |
| `lib.rs voice_check` · detalhe | sem biblioteca de voz configurada | sem biblioteca de voz configurada | no hay ninguna biblioteca de voz configurada | no voice library set up |
| `lib.rs voice_check` · o que fazer | As mensagens vão em voz gerada na hora (pode soar diferente). | As mensagens saem com voz gerada na hora (pode soar diferente). | Los mensajes salen con voz generada al momento (puede sonar distinta). | Messages use a voice generated on the fly (it may sound different). |
| `lib.rs voice_check` · detalhe | biblioteca em {pasta} | biblioteca em {pasta} | biblioteca en {pasta} | library at {pasta} |
| `lib.rs voice_check` · detalhe | biblioteca de voz em falta | biblioteca de voz não encontrada | falta la biblioteca de voz | voice library missing |
| `lib.rs voice_check` · o que fazer | Reinstala o LapsMate. Até lá, as mensagens vão em voz gerada na hora. | Reinstale o LapsMate. Até lá, as mensagens saem com voz gerada na hora. | Reinstala LapsMate. Mientras tanto, los mensajes salen con voz generada al momento. | Reinstall LapsMate. Until then, messages use a voice generated on the fly. |
| `lib.rs cloud_check` · título | Ligação à cloud | Conexão com a nuvem | Conexión con la nube | Cloud connection |
| `lib.rs cloud_check` · detalhe | ainda não configurada | ainda não configurada | aún no configurada | not set up yet |
| `lib.rs cloud_check` · o que fazer | Nada a fazer: o engenheiro no PC funciona sem internet. | Não precisa fazer nada: o engenheiro no PC funciona sem internet. | No hace falta hacer nada: el ingeniero en el PC funciona sin internet. | No action needed: the engineer on your PC works without internet. |
| `lib.rs cloud_check` · detalhe | endereço da cloud inválido | endereço da nuvem inválido | dirección de la nube no válida | invalid cloud address |
| `lib.rs cloud_check` · o que fazer | Reinstala o LapsMate. | Reinstale o LapsMate. | Reinstala LapsMate. | Reinstall LapsMate. |
| `lib.rs cloud_check` · detalhe | {servidor} responde | {servidor} está respondendo | {servidor} responde | {servidor} is responding |
| `lib.rs cloud_check` · detalhe | sem ligação a {servidor} | sem conexão com {servidor} | sin conexión con {servidor} | no connection to {servidor} |
| `lib.rs cloud_check` · o que fazer | Sem internet: o engenheiro funciona; debrief, setups e clips esperam pela ligação. | Sem internet: o engenheiro funciona; debrief, setups e clipes esperam a conexão voltar. | Sin internet: el ingeniero funciona; el debrief, los reglajes y los clips esperan a que vuelva la conexión. | No internet: the engineer still works; debrief, setups and clips wait until you're back online. |
| `lib.rs cloud_check` · fica desligado | debrief, setups e envio de clips | debrief, setups e envio de clipes | debrief, reglajes y envío de clips | debrief, setups and clip uploads |
| `gpu.rs gpu_check` · título | Placa gráfica e codificador de vídeo (clips) | Placa de vídeo e codificador de vídeo (clipes) | Tarjeta gráfica y codificador de vídeo (clips) | Graphics card and video encoder (clips) |
| `gpu.rs gpu_check` · detalhe | não consegui ler as placas de vídeo | não consegui ler as placas de vídeo | no he podido leer las tarjetas gráficas | couldn't read the graphics cards |
| `gpu.rs gpu_check` · o que fazer | Os clips ficam desligados até se confirmar a placa (não tens de fazer nada). | Os clipes ficam desativados até a placa ser confirmada (você não precisa fazer nada). | Los clips se quedan desactivados hasta confirmar la tarjeta (no tienes que hacer nada). | Clips stay off until the card is confirmed (no action needed). |
| `gpu.rs gpu_check` · detalhe | só o ecrã básico do Windows | só o adaptador de vídeo básico do Windows | solo el adaptador de pantalla básico de Windows | only the Microsoft Basic Display Adapter |
| `gpu.rs gpu_check` · o que fazer | Instala o controlador da placa gráfica (site da NVIDIA, AMD ou Intel). Até lá, os clips ficam desligados (o resto funciona). | Instale o driver da placa de vídeo (site da NVIDIA, AMD ou Intel). Até lá, os clipes ficam desativados (o resto funciona). | Instala el controlador de la tarjeta gráfica (web de NVIDIA, AMD o Intel). Mientras tanto, los clips se quedan desactivados (lo demás funciona). | Install the graphics card driver (from the NVIDIA, AMD or Intel website). Until then, clips are off (everything else works). |
| `gpu.rs gpu_check` · detalhe | {placa}{memoria}; codificador: {codificador} | {placa}{memoria}; codificador: {codificador} | {placa}{memoria}; codificador: {codificador} | {placa}{memoria}; encoder: {codificador} |
| `gpu.rs gpu_check` · `{memoria}` (só se a memória for conhecida) | , {tamanho} de memória de vídeo | , {tamanho} de memória de vídeo | , {tamanho} de memoria de vídeo | , {tamanho} of video memory |
| `gpu.rs Encoder::label` · `{codificador}` sem codificador | nenhum | nenhum | ninguno | none |
| `gpu.rs gpu_check` · o que fazer (sem codificador) | Esta placa não tem codificador de vídeo: os clips ficam desligados (o resto funciona). | Esta placa não tem codificador de vídeo: os clipes ficam desativados (o resto funciona). | Esta tarjeta no tiene codificador de vídeo: los clips se quedan desactivados (lo demás funciona). | This card has no video encoder: clips are off (everything else works). |
| `gpu.rs gpu_check` · o que fazer (pouca memória) | PC fraco para clips: ficam desligados por defeito; podes ligá-los em modo leve. | PC fraco para clipes: eles ficam desativados por padrão; você pode ativá-los no modo leve. | PC poco potente para clips: vienen desactivados por defecto; puedes activarlos en modo ligero. | PC too weak for clips: they're off by default; you can turn them on in lite mode. |
| `gpu.rs gpu_check` · detalhe | {detalhe}; memória de vídeo desconhecida | {detalhe}; memória de vídeo desconhecida | {detalhe}; memoria de vídeo desconocida | {detalhe}; video memory unknown |
| `gpu.rs gpu_check` · o que fazer (memória desconhecida) | Clips desligados por defeito até se saber a memória de vídeo; podes ligá-los em modo leve. | Clipes desativados por padrão até sabermos a memória de vídeo; você pode ativá-los no modo leve. | Clips desactivados por defecto hasta conocer la memoria de vídeo; puedes activarlos en modo ligero. | Clips are off by default until we know how much video memory the card has; you can turn them on in lite mode. |
| `webview2.rs webview2_check`, `lib.rs run` · título | WebView2 (janela da app) | WebView2 (janela do app) | WebView2 (ventana de la app) | WebView2 (app window) |
| `lib.rs run` · detalhe (fora do Windows) | só existe no Windows | só existe no Windows | solo existe en Windows | only exists on Windows |
| `webview2.rs webview2_check` · detalhe | instalado (versão {versao}) | instalado (versão {versao}) | instalado (versión {versao}) | installed (version {versao}) |
| `webview2.rs webview2_check` · detalhe | não encontrado: a janela da app pode não abrir | não encontrado: a janela do app pode não abrir | no encontrado: puede que la ventana de la app no se abra | not found: the app window may not open |
| `webview2.rs webview2_check` · o que fazer | Instala o "Microsoft Edge WebView2 Runtime" (gratuito, da Microsoft) ou volta a correr o instalador do LapsMate. | Instale o "Microsoft Edge WebView2 Runtime" (gratuito, da Microsoft) ou execute de novo o instalador do LapsMate. | Instala «Microsoft Edge WebView2 Runtime» (gratuito, de Microsoft) o vuelve a ejecutar el instalador de LapsMate. | Install "Microsoft Edge WebView2 Runtime" (free, from Microsoft) or run the LapsMate installer again. |
| `devices.rs read_audio` · `{dispositivo}` sem nome | sem nome | sem nome | sin nombre | unnamed |
| `devices.rs audio_check` · título | Saída de som (voz do engenheiro) | Saída de som (voz do engenheiro) | Salida de sonido (voz del ingeniero) | Sound output (engineer's voice) |
| `devices.rs audio_check`, `mic_check` · detalhe | não deu para ler | não foi possível ler | no se ha podido leer | couldn't be read |
| `devices.rs audio_check` · o que fazer | Confirma que ouves o som do Windows nos auscultadores ou colunas. | Confirme que você ouve o som do Windows nos fones de ouvido ou nas caixas de som. | Comprueba que oyes el sonido de Windows en los auriculares o los altavoces. | Check you can hear Windows sounds through your headphones or speakers. |
| `devices.rs audio_check` · detalhe | saída ativa: {dispositivo} | saída ativa: {dispositivo} | salida activa: {dispositivo} | active output: {dispositivo} |
| `devices.rs audio_check` · detalhe | sem saída de som | sem saída de som | sin salida de sonido | no sound output |
| `devices.rs audio_check` · o que fazer | Liga colunas ou auscultadores e escolhe-os como saída predefinida no Windows: sem isso não ouves o engenheiro. | Conecte caixas de som ou fones de ouvido e escolha-os como saída padrão no Windows: sem isso, você não ouve o engenheiro. | Conecta altavoces o auriculares y elígelos como salida predeterminada en Windows: si no, no oirás al ingeniero. | Plug in speakers or headphones and set them as the default output in Windows: otherwise you won't hear the engineer. |
| `devices.rs audio_check` · fica desligado | voz do engenheiro | voz do engenheiro | voz del ingeniero | engineer's voice |
| `devices.rs mic_check` · título | Microfone (falar com o engenheiro) | Microfone (falar com o engenheiro) | Micrófono (hablar con el ingeniero) | Microphone (talk to the engineer) |
| `devices.rs mic_check` · o que fazer | Confirma que o microfone aparece nas definições de som do Windows. | Confirme que o microfone aparece nas configurações de som do Windows. | Comprueba que el micrófono aparece en la configuración de sonido de Windows. | Check the microphone shows up in Windows sound settings. |
| `devices.rs mic_check` · detalhe | microfone encontrado: {dispositivo} | microfone encontrado: {dispositivo} | micrófono encontrado: {dispositivo} | microphone found: {dispositivo} |
| `devices.rs mic_check` · detalhe | nenhum microfone encontrado | nenhum microfone encontrado | no se ha encontrado ningún micrófono | no microphone found |
| `devices.rs mic_check` · o que fazer | Liga um microfone (ou auscultadores com microfone) para falar com o engenheiro. A voz funciona sem ele. | Conecte um microfone (ou um fone de ouvido com microfone) para falar com o engenheiro. A voz funciona sem ele. | Conecta un micrófono (o unos auriculares con micrófono) para hablar con el ingeniero. La voz funciona sin él. | Plug in a microphone (or a headset) to talk to the engineer. The voice works without one. |
| `devices.rs wheel_check` · título | Volante e pedais | Volante e pedais | Volante y pedales | Wheel and pedals |
| `devices.rs wheel_check` · detalhe | só se lê no Windows | só dá para ler no Windows | solo se puede leer en Windows | can only be read on Windows |
| `devices.rs wheel_check` · detalhe | nenhum volante nem comando instalado | nenhum volante nem controle instalado | no hay ningún volante ni mando instalado | no wheel or controller installed |
| `devices.rs wheel_check` · o que fazer | Liga o volante (ou comando) antes de abrir o jogo. O botão para falar com o engenheiro escolhe-se nesta janela, em "Botão do volante para falar". | Conecte o volante (ou controle) antes de abrir o jogo. O botão para falar com o engenheiro é escolhido nesta janela, em "Botão do volante para falar". | Conecta el volante (o el mando) antes de abrir el juego. El botón para hablar con el ingeniero se elige en esta ventana, en «Botón del volante para hablar». | Plug in your wheel (or controller) before opening the game. You choose the talk-to-engineer button in this window, under "Wheel button to talk". |
| `devices.rs wheel_check` · detalhe | o Windows conhece: {lista}{mais} | registrados no Windows: {lista}{mais} | Windows tiene registrados: {lista}{mais} | known to Windows: {lista}{mais} |
| `devices.rs wheel_check` · `{mais}` (só com mais de 4; no código começa por um espaço) | e mais {n} | e mais {n} | y {n} más | and {n} more |
| `devices.rs wheel_check` · o que fazer | Podem não estar ligados agora: confirma que o volante está ligado antes de abrir o jogo. | Podem não estar conectados agora: confirme que o volante está conectado antes de abrir o jogo. | Puede que no estén conectados ahora: comprueba que el volante está conectado antes de abrir el juego. | They may not be connected right now: check your wheel is plugged in before opening the game. |
| `devices.rs firewall_check` · título | Firewall do Windows (telemetria) | Firewall do Windows (telemetria) | Firewall de Windows (telemetría) | Windows Firewall (telemetry) |
| `devices.rs firewall_check` · detalhe | os dados do jogo chegam à app | os dados do jogo estão chegando ao app | los datos del juego llegan a la app | game data is reaching the app |
| `devices.rs firewall_check` · detalhe | por confirmar: ainda não chegaram dados do jogo | a confirmar: ainda não chegaram dados do jogo | por confirmar: aún no han llegado datos del juego | to be confirmed: no game data has arrived yet |
| `devices.rs firewall_check` · o que fazer | Com o jogo neste PC, nada a fazer. Se o jogo está noutro PC ou numa consola, permite a app nas redes privadas quando o Windows perguntar; se já recusaste, muda em Segurança do Windows > Firewall e proteção de rede > Permitir uma aplicação através da firewall (porta UDP {porta}). | Com o jogo neste PC, não precisa fazer nada. Se o jogo estiver em outro PC ou num console, permita o app nas redes privadas quando o Windows perguntar; se você já recusou, mude em Segurança do Windows > Firewall e proteção de rede > Permitir um aplicativo pelo firewall (porta UDP {porta}). | Si el juego está en este PC, no hace falta hacer nada. Si está en otro PC o en una consola, permite la app en las redes privadas cuando Windows lo pregunte; si ya lo has rechazado, cámbialo en Seguridad de Windows > Firewall y protección de red > Permitir una aplicación a través del firewall (puerto UDP {porta}). | With the game on this PC, nothing to do. If the game is on another PC or a console, allow the app on private networks when Windows asks; if you've already said no, change it in Windows Security > Firewall & network protection > Allow an app through firewall (UDP port {porta}). |
| `lib.rs iracing_check` · título | iRacing (telemetria) | iRacing (telemetria) | iRacing (telemetría) | iRacing (telemetry) |
| `lib.rs iracing_check` · detalhe (fora do Windows) | só existe no Windows | só existe no Windows | solo existe en Windows | only exists on Windows |
| `lib.rs iracing_check` · detalhe (a chegar dados) | a receber dados do iRacing | recebendo dados do iRacing | recibiendo datos de iRacing | receiving data from iRacing |
| `lib.rs iracing_check` · detalhe (aberto, sem carro) | o iRacing está aberto, sem carro em pista | o iRacing está aberto, sem carro na pista | iRacing está abierto, sin coche en pista | iRacing is open, with no car on track |
| `lib.rs iracing_check` · o que fazer (aberto, sem carro) | Entra num carro: o engenheiro começa quando saíres para a pista. | Entre em um carro: o engenheiro começa quando você sair para a pista. | Sube a un coche: el ingeniero empieza cuando salgas a pista. | Get in a car: your engineer starts when you go out on track. |
| `lib.rs iracing_check` · detalhe (fechado) | o iRacing está fechado (só conta se jogas iRacing) | o iRacing está fechado (só importa se você joga iRacing) | iRacing está cerrado (solo importa si juegas a iRacing) | iRacing is closed (only matters if you play iRacing) |
| `lib.rs iracing_check` · o que fazer (fechado) | Nada a fazer. Se jogas iRacing, abre-o: o LapsMate liga-se sozinho, sem configurar nada. | Nada a fazer. Se você joga iRacing, abra o jogo: o LapsMate se conecta sozinho, sem configurar nada. | Nada que hacer. Si juegas a iRacing, ábrelo: LapsMate se conecta solo, sin configurar nada. | Nothing to do. If you play iRacing, open it: LapsMate connects on its own, with no setup. |
| `lib.rs iracing_check` · detalhe (versão desconhecida) | versão do iRacing que o LapsMate ainda não conhece | versão do iRacing que o LapsMate ainda não conhece | versión de iRacing que LapsMate todavía no conoce | a version of iRacing LapsMate doesn't know yet |
| `lib.rs iracing_check` · o que fazer (versão desconhecida) | Atualiza o LapsMate. Se já está atualizado, diz-nos em Reportar problema. | Atualize o LapsMate. Se já estiver atualizado, avise a gente em Relatar problema. | Actualiza LapsMate. Si ya está actualizado, avísanos en Informar de un problema. | Update LapsMate. If it's already up to date, let us know via Report a problem. |
| `lib.rs iracing_check` · fica desligado | engenheiro ao vivo no iRacing | engenheiro ao vivo no iRacing | ingeniero en directo en iRacing | live engineer in iRacing |
| `lib.rs run` (`game`, a jogar iRacing) · detalhe | sem dados do F1 25: estás no iRacing | sem dados do F1 25: você está no iRacing | sin datos de F1 25: estás en iRacing | no F1 25 data: you're in iRacing |
| `lib.rs acc_check` · título | ACC (telemetria) | ACC (telemetria) | ACC (telemetría) | ACC (telemetry) |
| `lib.rs acc_check` · detalhe (a chegar dados) | a receber dados do ACC | recebendo dados do ACC | recibiendo datos de ACC | receiving data from ACC |
| `lib.rs acc_check` · detalhe (aberto, sem carro) | o ACC está aberto, sem carro em pista | o ACC está aberto, sem carro na pista | ACC está abierto, sin coche en pista | ACC is open, with no car on track |
| `lib.rs acc_check` · detalhe (fechado) | o ACC está fechado (só conta se jogas ACC) | o ACC está fechado (só importa se você joga ACC) | ACC está cerrado (solo importa si juegas a ACC) | ACC is closed (only matters if you play ACC) |
| `lib.rs acc_check` · o que fazer (fechado) | Nada a fazer. Se jogas ACC, abre-o: o LapsMate liga-se sozinho, sem configurar nada. | Nada a fazer. Se você joga ACC, abra o jogo: o LapsMate se conecta sozinho, sem configurar nada. | Nada que hacer. Si juegas a ACC, ábrelo: LapsMate se conecta solo, sin configurar nada. | Nothing to do. If you play ACC, open it: LapsMate connects on its own, with no setup. |
| `lib.rs acc_check` · detalhe (versão desconhecida) | versão do ACC que o LapsMate ainda não conhece | versão do ACC que o LapsMate ainda não conhece | versión de ACC que LapsMate todavía no conoce | a version of ACC LapsMate doesn't know yet |
| `lib.rs acc_check` · fica desligado | engenheiro ao vivo no ACC | engenheiro ao vivo no ACC | ingeniero en directo en ACC | live engineer in ACC |
| `lib.rs run` (`game`, a jogar ACC) · detalhe | sem dados do F1 25: estás no ACC | sem dados do F1 25: você está no ACC | sin datos de F1 25: estás en ACC | no F1 25 data: you're in ACC |
| `perf.rs PerfStats::label` · `{valor}` de `pc.desempenho` | CPU {cpu} % · {ram} MB | CPU {cpu}% · {ram} MB | CPU {cpu} % · {ram} MB | CPU {cpu}% · {ram} MB |

⚠️ Para a Conta A (verificação do PC):
- **Nem tudo aparece hoje na janela.** A janela (`agent/app/src/main.rs`, `verificar`) tira as verificações `udp`, `live`, `voice` e `audio`, não espera pelo jogo (por isso o `game_check` não corre) e não mostra o "fica desligado"; essas linhas só se veem na ferramenta de teste (`drivingai-gravador verificar`). Ficam traduzidas na mesma, para quando a janela as mostrar. O "o que fazer" só aparece quando o estado não é verde (`app.js`), por isso o de `cloud_check` "ainda não configurada" (verde) hoje não se vê.
- **Frases montadas aos bocados:** `{passos}`, `{memoria}`, `{mais}` e `{codificador}` são pedaços colados dentro de outras frases. Com chaves por língua, convém passar a frases inteiras com marcadores.
- **Números:** o `PerfStats::label` troca sempre `.` por `,` (`perf.rs`); em EN-GB tem de ficar "0.3%". O mesmo nos `{:.1}` de `ram_check` e `disk_status`, que hoje saem com ponto também em PT-PT ("15.8 GB").
- **Menus do Windows e do jogo:** os caminhos (Windows Update, Firewall, Telemetria do F1 25) estão escritos como o Windows e o jogo costumam chamar-lhes em cada língua, mas não foram confirmados num Windows/F1 25 em cada língua.

## Para a Conta A (encontrado ao rever)
- **Verificação do PC:** a janela mostra "O que fazer: Nada a fazer: os clips ficam desligados até se confirmar a placa." (dois "dois-pontos" seguidos; `gpu.rs gpu_check`). Proposta para o PT-PT do código: "Os clips ficam desligados até se confirmar a placa (não tens de fazer nada)." — as traduções já estão assim. Plurais com 1 no syscheck: "1 pacotes", "1 núcleos". O `game_check` mostra ao piloto "(nomes do menu por confirmar)"; o `gpu.rs` promete um "modo leve" para os clips que não existe noutro sítio do repositório.
- ~~O reconhecedor de pedidos por voz só percebe português~~ — resolvido no passo 1.8, parte 2 (#413, ramo `passo/1.8-microfone`, ainda não no `main`): `agent/crates/engineer/src/voice_request.rs` tem pedidos curtos em PT, BR, ES e EN. `modo.radio` e `voz.pedir` estão preenchidos nas 4 línguas e os exemplos são pedidos dessas tabelas (PT-BR: "modo corrida", "economizar pneus", "mais rápido", "mais baixo"; ES: «modo carrera», «cuidar los neumáticos», «más rápido», «más bajo»; EN: "race mode", "save the tyres", "talk faster", "volume down"). Se as tabelas mudarem, rever estes exemplos.
- O endereço para ligar a conta tem a língua fixa: `/pt/ligar` (`conta.rs`).
- Números à portuguesa no `app.js`: "1,0×" e "80 %". Em EN-GB "1.0×" e "80%"; em PT-BR "80%".
- PT-PT: o código diz "contra-relógio"; o site diz "Contrarrelógio" (Acordo Ortográfico). Aqui ficou como está no código.
- As mensagens `{erro}` que vêm de outros crates (`conta`, `voice`) ficam em PT dentro da frase traduzida.

## Ainda por traduzir
- Cartão da avaliação após 30 dias na janela (`avaliacao.*`, passo 4.10, Conta A, 21/12/2026): traduzido pela Conta B a partir das sugestões da Conta A (iguais ao site: BR "avaliação", ES "valoración", EN "review").
- Botão do volante (`volante.*`, `udp.*`, 24/12/2026): escritos já nas 4 línguas pela Conta A; a Conta B pode rever. O código manda só o id do erro (`agent/app/src/volante.rs`, `Falha`).
- As frases do engenheiro em pista vêm do catálogo de voz (`agent/voice/catalog/`), que já está nas 4 línguas.
