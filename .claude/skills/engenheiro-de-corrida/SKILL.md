---
name: engenheiro-de-corrida
description: Regras do engenheiro de corrida em tempo real — avisos de voz locais (travagens, saídas de curva, pneus), modos de condução (qualificação, corrida, poupar pneus/combustível, atacar, defender) e voz (Piper/Kokoro, STT com push-to-talk). Usar ao escrever lógica de avisos ou de voz no agente.
---

# Engenheiro de corrida (tempo real, no PC)

## Latência e recursos
- Os avisos durante a volta são decididos LOCALMENTE por regras (sem LLM): objetivo < 100 ms do evento à voz.
- Orçamento do agente: < 1% CPU médio, < 100 MB RAM, 0% GPU. Nada de modelos de linguagem locais.
- Voz: tocar o **pacote de frases gravadas** (a mesma voz ElevenLabs do debrief); Piper/Kokoro só como último recurso para frases fora do pacote (e registá-las para entrarem no pacote seguinte). STT só enquanto o botão de push-to-talk está carregado.
- **Consistência da voz** (ver `docs/pesquisa/voz-cache-e-consistencia.md`): frases inteiras do catálogo, nunca colar palavras; números arredondados para valores falados (5 m, 0,1 s, 0,5 psi, 5 %, 5 km/h) — o valor exato vai para o ecrã; a mesma situação dá sempre a mesma frase; no máximo 2 variantes por frase; nada de sinónimos a rodar.
- A versão da voz, as definições, o catálogo e os passos de arredondamento vêm do Super Admin (pacote de voz versionado), nunca do código.

## Preferências de voz
- Para já só voz masculina (uma por língua: PT-PT, PT-BR, ES, EN).
- Velocidade da fala, volume e quantidade de conversa ajustáveis nas definições e por comando de voz ("fala mais devagar/depressa", "mais alto/baixo", "só o essencial"). Aplicar de imediato e guardar no perfil.
- Respeitar a quantidade escolhida: em "só o essencial" apenas segurança, limites de pista e o ponto principal por volta.

## Quando falar
- Nunca a meio de uma curva rápida: fila de mensagens com prioridade, faladas nas retas ou zonas calmas (detetadas pela posição na volta).
- No máximo 1 mensagem por setor, salvo alertas críticos (pneu furado, dano, bandeira).
- Frases curtas, concretas, com número: "Trava 5 m mais tarde na T1", não "melhora a travagem".

## Modos
| Modo | Foco |
|---|---|
| Qualificação | volta única no limite: travagem tardia, rotação, zebras |
| Corrida | consistência, temperatura e desgaste dos pneus |
| Poupar pneus | evitar patinagem e deslizamento, saídas suaves (curvas em U) |
| Poupar combustível | lift-and-coast, mudanças mais cedo |
| Atacar / Defender | linhas para ultrapassar / proteger o interior |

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
