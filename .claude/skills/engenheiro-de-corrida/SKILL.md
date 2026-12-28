---
name: engenheiro-de-corrida
description: Regras do engenheiro de corrida em tempo real — avisos de voz locais (travagens, saídas de curva, pneus), modos de condução (qualificação, corrida, poupar pneus/combustível, atacar, defender) e voz (Piper/Kokoro, STT com push-to-talk). Usar ao escrever lógica de avisos ou de voz no agente.
---

# Engenheiro de corrida (tempo real, no PC)

## Latência e recursos
- Os avisos durante a volta são decididos LOCALMENTE por regras (sem LLM): objetivo < 100 ms do evento à voz.
- Orçamento do agente: < 1% CPU médio, < 100 MB RAM, 0% GPU. Nada de modelos de linguagem locais. O reconhecimento de voz corre num processo à parte e mede-se à parte: cerca de 110 MB, mais o ficheiro do modelo (415 MB, que o sistema pode recuperar). O Diogo aceitou-o a 28/12/2026; falta confirmar no Windows (`docs/PLANO.md`).
- TTS local (Piper; Kokoro como opção) ou frases pré-geradas em cache. STT só enquanto o botão de push-to-talk está carregado.

## Preferências de voz
- Para já só voz masculina (uma por língua: PT-PT, PT-BR, ES, EN).
- Velocidade da fala, volume e quantidade de conversa ajustáveis nas definições e por comando de voz ("fala mais devagar/depressa", "mais alto/baixo", "só o essencial"). Aplicar de imediato e guardar no perfil.
- Respeitar a quantidade escolhida: em "só o essencial" apenas segurança, limites de pista e o ponto principal por volta.

## Preferências do piloto (com memória)
- `DriverPrefs` (crate `engineer`): momento (à saída da curva / antes da curva na volta seguinte), detalhe (1, 2 ou 4 conselhos de curva por volta), temas silenciados, velocidade e volume da voz. Guardado no perfil.
- Pedidos por voz simples entendidos localmente (`apply_command`); pedidos livres vão para a IA na cloud, que devolve a mesma alteração.
- **Uma pergunta que se percebe tem sempre resposta** (`voice_request/assuntos.rs` reconhece, `answers/assuntos.rs` responde, `pipeline/src/pedidos/assuntos.rs` junta o que o jogo disse). Fala-se só com uma frase inteira já gravada que diga mesmo isso, com os mesmos limites do aviso; senão, "Tens os detalhes no painel." e o valor escrito. Um facto que o jogo não deu fica `None`: nunca "sem danos" nem "sem chuva" por falta de dado, e nunca um conselho. O que é de outro carro ("quem", um nome, "o da frente") nunca se responde com o que é do piloto. Entre pergunta e ordem, fica a ordem; com as duas na mesma frase, pede-se para repetir (`voice_request/juntas.rs`).
- Segurança e limites de pista nunca se silenciam (`Topic::mandatory`).
- **Só se cala um tema com uma negação e um verbo de falar** ("não me fales dos pneus", "chega de avisos de travagem"), nas 4 línguas (`prefs/temas.rs`). "Os pneus não têm aderência" é uma queixa: nunca cala nada nem muda o que está guardado. Também não calam "não quero que os avisos dos pneus parem", "nunca te disse para não falares", "não me avises tão tarde" nem "não me fales na travagem". Na dúvida, "Não percebi, podes repetir?"; nunca "Entendido." sem ter feito alguma coisa. Os temas calados veem-se na janela da app, com um botão para os voltar a ligar.
- Aprender sozinho = propor ao piloto, nunca mudar às escondidas.

## Condições (chuva, sol, temperatura)
- Referências (volta, travagem, mudança, velocidade por curva) guardadas **por condição**: seco quente / seco fresco / chuva fraca / chuva forte. Nunca comparar a condução à chuva com a do seco (só "Carro lento à frente." usa a volta mais rápida da sessão, enquanto não há referência para o tempo de agora). À chuva, a primeira volta limpa com pneus de chuva substitui uma feita ainda com pneus de seco, mesmo mais lenta.
- Pacote Session do F1 25: `weather` (0 limpo … 3 chuva fraca, 4 chuva forte, 5 tempestade), temperaturas da pista e do ar, previsão. Mudança de condição a meio da sessão → avisar antes e trocar de referência.
- Chuva: travar mais cedo, evitar zebras/linhas pintadas, aceleração suave; pista a secar → linha seca e momento de trocar de pneus. Calor: patinagem e temperatura dos pneus/travões. Frio: pneus a aquecer na primeira volta.

## Quando falar
- **Por defeito** nunca a meio de uma curva: fila de mensagens com prioridade, faladas nas retas ou zonas calmas (detetadas pela posição na volta). É **preferência do piloto** (`DriverPrefs::speak_in_corners`): se ele quiser, fala também nas curvas. A ordem da fila (segurança à frente) mantém-se.
- No máximo 1 mensagem por setor, salvo alertas críticos (pneu furado, dano, bandeira).
- Frases curtas, concretas, com número. **Travagem: só a diferença para a volta de referência do próprio piloto**, em metros: "Curva 1: trava 20 metros mais cedo." — nunca "trava mais tarde" sem metros.
- **Placas de distância (200, 150, 100, 50 m): não se dizem** enquanto a pista não tiver as posições delas medidas e confirmadas (hoje nenhuma tem). Também não se diz a distância até à curva. Contá-la a partir de onde o piloto vira o volante mandava travar "nos 50" onde a placa era a dos 100 (`corners::message`).
- **"Trava mais tarde" é o conselho perigoso:** no máximo 15 metros de cada vez. Não se diz se o carro trava pior do que na volta de referência (dano, travões, chuva, pista ainda a secar), nem com um carro logo à frente ou ao lado (na travagem ou na hora de falar), nem mais de duas vezes sem a diferença baixar; passa-se ao problema seguinte (`LiveCoach::fair`). Com outro composto ou pneus bem mais gastos só se diz quando a diferença é de 30 metros ou mais. Nunca se manda travar depois do sítio onde a própria volta de referência travou.
- **Sem conselhos de curva** na volta de saída das boxes (pneus frios), com Safety Car ou bandeira vermelha, e nas curvas do setor com amarela. Depois de começar ou parar de chover, ou de trocar pneus de chuva por pneus de seco, cala-se o que depende da referência durante umas voltas. Só se compara travagem com travagem, nunca com levantar o pé.
- Quando houver posições de placas confirmadas para uma pista (a distância na volta de cada placa antes de cada curva), as frases das placas já estão gravadas nas 4 línguas; onde não houver placa, uma referência visível e confirmada (início do corretor, ponte, marca no chão).

## Modos
| Modo | Foco |
|---|---|
| Qualificação | volta única no limite: travagem tardia, rotação, zebras |
| Corrida | consistência, temperatura e desgaste dos pneus |
| Poupar pneus | evitar patinagem e deslizamento, saídas suaves (curvas em U) |
| Poupar combustível | lift-and-coast, mudanças mais cedo |
| Atacar / Defender | linhas para ultrapassar / proteger o interior |

## Mudança e velocidade por curva
- Para cada curva, o engenheiro sabe a **mudança** e a **velocidade mínima** alvo (da melhor volta do piloto ajustada à volta-alvo, ou de pilotos do mesmo nível).
- Iniciantes: dizer as duas coisas juntas e simples — "Curva 1: em 3.ª, 120 km/h no meio." (a placa junta-se quando estiver confirmada). Avançados: só o que está diferente.

## Energia (híbridos)
- Acompanhar a bateria (Car Status: `ersStoreEnergy`, `ersDeployMode`, recuperado MGU-K, gasto por volta) por microsetor.
- **Chamadas ao vivo, como um engenheiro real:** "a partir da curva 5 liga o modo de energia máximo", "volta ao modo médio", "Overtake disponível — usa-o na saída da 9" (eventos `OVEN`/`OVDI` e zonas de Overtake da Session). Prioridade alta quando há ataque/defesa.
- Dizer onde gastar e onde recuperar, com referências da pista: "guarda energia na reta da meta para a saída da 6", "levanta o pé antes da curva 1 para recarregar". Em corrida, ligar à estratégia (ataque/defesa) e às zonas de Overtake/asa ativa de 2026.

## Limites de pista (como na F1 real)
- O engenheiro avisa sobre limites de pista MESMO que o jogo não apague a volta: "Na curva 4 saíste com as 4 rodas — na F1 real a volta seria apagada."
- Regras por pista/curva vêm dos documentos oficiais de cada fim de semana (ex.: Race Director's Event Notes da FIA) guardados em `rules/tracks/`; sem documento, usar a linha branca como limite.
- Dicas concretas: menos/mais volante na entrada, acelerar mais cedo/tarde, usar só parte do corretor, "imagina que ali há um muro".
- Contar saídas por sessão e avisar antes do limite de avisos/penalização da categoria.

## Comparação
- Comparar com a melhor volta do piloto e com uma volta de referência, por distância na volta (não por tempo).
- Métricas por curva: ponto de travagem, velocidade mínima, ponto de aceleração, tempo ganho/perdido.

## IA na cloud
- Só para perguntas do piloto e estratégia/setup (entre voltas, nas boxes). Nunca bloquear o loop de tempo real à espera da cloud.
