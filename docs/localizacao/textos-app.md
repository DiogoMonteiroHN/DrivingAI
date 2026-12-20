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
| `estado.ligado` | Jogo ligado | Jogo conectado | Juego conectado | Game connected |
| `estado.semApp` | Abre esta janela pela app do LapsMate. | Abra esta janela pelo app do LapsMate. | Abre esta ventana desde la app de LapsMate. | Open this window from the LapsMate app. |
| `estado.volta` | Volta | Volta | Vuelta | Lap |
| `estado.alvo` | Alvo | Alvo | Objetivo | Target |
| `estado.ideal` | Volta ideal | Volta ideal | Vuelta ideal | Ideal lap |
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
| `modo.radio` | Também podes pedir ao rádio: "modo corrida", "vamos poupar pneus". | Você também pode pedir pelo rádio: "modo corrida", "vamos economizar pneus". | ⚠️ pendente — También puedes pedirlo por radio: «modo carrera», «vamos a cuidar los neumáticos». | ⚠️ pendente — You can also ask over the radio: "race mode", "let's look after the tyres". |
| `modo.agora` | Agora: {modo}. | Agora: {modo}. | Ahora: {modo}. | Now: {modo}. |
| `voz.titulo` | Voz do engenheiro | Voz do engenheiro | Voz del ingeniero | Engineer's voice |
| `voz.velocidade` | Velocidade | Velocidade | Velocidad | Speed |
| `voz.volume` | Volume | Volume | Volumen | Volume |
| `voz.pedir` | Também podes pedir por voz: "fala mais depressa", "mais baixo". | Você também pode pedir por voz: "fala mais rápido", "fala mais baixo". | ⚠️ pendente — También puedes pedirlo por voz: «habla más rápido», «habla más bajo». | ⚠️ pendente — You can also ask by voice: "talk faster", "talk quieter". |
| `botao.titulo` | Botão do volante para falar | Botão do volante para falar | Botón del volante para hablar | Wheel button to talk |
| `botao.ajuda` | No jogo, em Controlos, associa esta UDP Action a um botão livre do volante. Segurar = falar; toque curto = repete a última mensagem. | No jogo, em Controles, associe esta UDP Action a um botão livre do volante. Segurar = falar; toque rápido = repete a última mensagem. | En el juego, en Controles, asigna esta UDP Action a un botón libre del volante. Mantener = hablar; pulsación corta = repite el último mensaje. | In the game, under Controls, assign this UDP Action to a free wheel button. Hold = talk; short press = repeat the last message. |
| `pc.titulo` | Verificação do PC | Verificação do PC | Comprobación del PC | PC check |
| `pc.verificar` | Verificar agora | Verificar agora | Comprobar ahora | Check now |
| `pc.aVerificar` | A verificar… | Verificando… | Comprobando… | Checking… |
| `pc.oQueFazer` | O que fazer: {texto} | O que fazer: {texto} | Qué hacer: {texto} | What to do: {texto} |
| `pc.desempenho` | Motor do LapsMate (sem a janela), média dos últimos 5 min: {valor} | Motor do LapsMate (sem a janela), média dos últimos 5 min: {valor} | Motor de LapsMate (sin la ventana), media de los últimos 5 min: {valor} | LapsMate engine (without the window), average over the last 5 min: {valor} |
| `pc.acima` | — acima do previsto; diz-nos em Reportar problema. | — acima do previsto; avise a gente em Relatar problema. | — por encima de lo previsto; avísanos en Informar de un problema. | — higher than expected; let us know under Report a problem. |
| `problema.titulo` | Reportar problema | Relatar problema | Informar de un problema | Report a problem |
| `problema.pergunta` | O que aconteceu? | O que aconteceu? | ¿Qué ha pasado? | What happened? |
| `problema.enviar` | Enviar relatório | Enviar relatório | Enviar informe | Send report |
| `problema.aviso` | Vai com os registos dos últimos minutos. Os e-mails e os nomes nas pastas do PC são apagados; não escrevas dados pessoais (nome, telefone, morada). | Vai com os registros dos últimos minutos. Os e-mails e os nomes nas pastas do PC são apagados; não escreva dados pessoais (nome, telefone, endereço). | Se envía con los registros de los últimos minutos. Los correos y los nombres que aparecen en las rutas de las carpetas del PC se borran; no escribas datos personales (nombre, teléfono, dirección). | It includes the logs from the last few minutes. Emails and names in the PC's folders are removed; don't write personal details (name, phone, address). |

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
| `agent.rs` (erro na janela) | a porta 20777 está ocupada por outra app ({erro}); fecha-a e reabre o LapsMate | a porta 20777 está sendo usada por outro app ({erro}); feche-o e abra o LapsMate de novo | el puerto 20777 lo está usando otra app ({erro}); ciérrala y vuelve a abrir LapsMate | port 20777 is in use by another app ({erro}); close it and reopen LapsMate |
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
| `agent.rs` (verificação) | frases sem pedaços gravados ditas pela voz do sistema | frases sem trechos gravados ditas pela voz do sistema | frases sin fragmentos grabados dichas por la voz del sistema | phrases without recorded pieces are spoken by the system voice |
| `agent.rs` (verificação) | As frases sem pedaços gravados ficam por dizer até haver a voz da cloud. | As frases sem trechos gravados ficam sem ser ditas até existir a voz da nuvem. | Las frases sin fragmentos grabados no se dirán hasta que exista la voz de la nube. | Phrases without recorded pieces won't be spoken until the cloud voice exists. |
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
| `prefs.straights_only` | Entendido, só falo nas retas. | Entendido, só falo nas retas. | Entendido, solo hablo en las rectas. | Understood, I'll only talk on the straights. |
| `prefs.corners_too` | Entendido, também falo nas curvas. | Entendido, também falo nas curvas. | Entendido, también hablo en las curvas. | Understood, I'll talk in the corners too. |
| `prefs.slower` | Falo mais devagar. | Vou falar mais devagar. | Hablo más despacio. | I'll speak slower. |
| `prefs.faster` | Falo mais depressa. | Vou falar mais rápido. | Hablo más rápido. | I'll speak faster. |
| `prefs.louder` | Volume mais alto. | Volume mais alto. | Volumen más alto. | Volume up. |
| `prefs.quieter` | Volume mais baixo. | Volume mais baixo. | Volumen más bajo. | Volume down. |
| `prefs.essential` | Só o essencial a partir de agora. | Só o essencial a partir de agora. | A partir de ahora, solo lo esencial. | Essentials only from now on. |
| `prefs.more_detail` | Dou-te mais detalhe. | Vou te dar mais detalhe. | Te doy más detalle. | I'll give you more detail. |

## Ecrã ao vivo (`agent/crates/live/assets/index.html`, `app.js`)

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

## Para a Conta A (encontrado ao rever)
- **O reconhecedor de pedidos por voz (`prefs.rs`) só percebe português** (e "lift and coast"). Os exemplos de comandos em ES-ES e EN-GB estão marcados ⚠️ pendente: só se mostram quando o reconhecedor perceber essas línguas.
- O endereço para ligar a conta tem a língua fixa: `/pt/ligar` (`conta.rs`).
- Números à portuguesa no `app.js`: "1,0×" e "80 %". Em EN-GB "1.0×" e "80%"; em PT-BR "80%".
- PT-PT: o código diz "contra-relógio"; o site diz "Contrarrelógio" (Acordo Ortográfico). Aqui ficou como está no código.
- As mensagens `{erro}` que vêm de outros crates (`conta`, `voice`) ficam em PT dentro da frase traduzida.

## Ainda por traduzir
- As mensagens da **Verificação do PC** que vêm do crate `agent/crates/syscheck` (título, detalhe e "o que fazer" de cada verificação: Windows, CPU, RAM, disco, porta UDP, dados do jogo, placa gráfica, áudio, volante, firewall…). São muitas e mudam com o passo 1.12; traduzem-se quando a Conta A disser que estão estáveis.
- As frases do engenheiro em pista vêm do catálogo de voz (`agent/voice/catalog/`), que já está nas 4 línguas.
