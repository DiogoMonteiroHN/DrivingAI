---
name: engenheiro-de-corrida
description: Regras do engenheiro de corrida em tempo real — avisos de voz locais (travagens, saídas de curva, pneus), modos de condução (qualificação, corrida, poupar pneus/combustível, atacar, defender) e voz (Piper/Kokoro, STT com push-to-talk). Usar ao escrever lógica de avisos ou de voz no agente.
---

# Engenheiro de corrida (tempo real, no PC)

## Latência e recursos
- Os avisos durante a volta são decididos LOCALMENTE por regras (sem LLM): objetivo < 100 ms do evento à voz.
- Orçamento do agente: < 1% CPU médio, < 100 MB RAM, 0% GPU. Nada de modelos de linguagem locais.
- TTS local (Piper; Kokoro como opção) ou frases pré-geradas em cache. STT só enquanto o botão de push-to-talk está carregado.

## Preferências de voz
- Para já só voz masculina (uma por língua: PT-PT, PT-BR, ES, EN).
- Velocidade da fala, volume e quantidade de conversa ajustáveis nas definições e por comando de voz ("fala mais devagar/depressa", "mais alto/baixo", "só o essencial"). Aplicar de imediato e guardar no perfil.
- Respeitar a quantidade escolhida: em "só o essencial" apenas segurança, limites de pista e o ponto principal por volta.

## Preferências do piloto (com memória)
- `DriverPrefs` (crate `engineer`): momento (à saída da curva / antes da curva na volta seguinte), detalhe (1, 2 ou 4 conselhos de curva por volta), temas silenciados, velocidade e volume da voz. Guardado no perfil.
- Pedidos por voz simples entendidos localmente (`apply_command`); pedidos livres vão para a IA na cloud, que devolve a mesma alteração.
- Segurança e limites de pista nunca se silenciam (`Topic::mandatory`).
- Aprender sozinho = propor ao piloto, nunca mudar às escondidas.

## Condições (chuva, sol, temperatura)
- Referências (volta, placas, mudança, velocidade por curva) guardadas **por condição**: seco quente / seco fresco / chuva fraca / chuva forte. Nunca comparar chuva com seco.
- Pacote Session do F1 25: `weather` (0 limpo … 3 chuva fraca, 4 chuva forte, 5 tempestade), temperaturas da pista e do ar, previsão. Mudança de condição a meio da sessão → avisar antes e trocar de referência.
- Chuva: travar mais cedo (dito pelas placas), evitar zebras/linhas pintadas, aceleração suave; pista a secar → linha seca e momento de trocar de pneus. Calor: patinagem e temperatura dos pneus/travões. Frio: pneus a aquecer na primeira volta.

## Quando falar
- **Por defeito** nunca a meio de uma curva: fila de mensagens com prioridade, faladas nas retas ou zonas calmas (detetadas pela posição na volta). É **preferência do piloto** (`DriverPrefs::speak_in_corners`): se ele quiser, fala também nas curvas. A ordem da fila (segurança à frente) mantém-se.
- No máximo 1 mensagem por setor, salvo alertas críticos (pneu furado, dano, bandeira).
- Frases curtas, concretas, com número. **Travagem sempre referida às placas de distância da pista** (200, 150, 100, 50 m), que os pilotos veem: "Curva 1: estás a travar na placa dos 150. Trava nos 100." — nunca "trava mais tarde" sem distância.
- Cada pista tem guardadas as posições das placas de travagem (distância na volta de cada placa antes de cada curva), medidas a partir da telemetria e confirmadas; onde não houver placa, usar uma referência visível (início do corretor, ponte, marca no chão) ou metros até à curva.

## Modos
| Modo | Foco |
|---|---|
| Qualificação | volta única no limite: travagem tardia, rotação, zebras |
| Corrida | consistência, temperatura e desgaste dos pneus |
| Poupar pneus | evitar patinagem e deslizamento, saídas suaves (curvas em U) |
| Poupar combustível | lift-and-coast, mudanças mais cedo |
| Atacar / Defender | linhas para ultrapassar / proteger o interior |

## Mudança e velocidade por curva
- Para cada curva, o engenheiro sabe a placa de travagem, a **mudança** e a **velocidade mínima** alvo (da melhor volta do piloto ajustada à volta-alvo, ou de pilotos do mesmo nível).
- Iniciantes: dizer as três coisas juntas e simples — "Curva 1: trava nos 100, em 3.ª, a 118 no meio." Avançados: só o que está diferente.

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
