# Pesquisa: dados e análises que os engenheiros profissionais usam

> Dezembro de 2026. "n/c" = não confirmado. A especificação oficial do F1 25 (fórum EA) e a documentação oficial da memória partilhada do ACC recusaram acesso; a disponibilidade dos canais foi confirmada em fontes secundárias (transcrição do parser MacManley/f1-25-udp, lista de variáveis do goirsdk, README do PyAccSharedMemory).

## 1. Canais por jogo

| Canal | F1 25 (UDP) | iRacing (irsdk) | ACC (memória partilhada) |
|---|---|---|---|
| Acelerador 0–1 | Sim (`m_throttle`) | Sim (`Throttle`) | Sim (`gas`) |
| Travão | Só pedal 0–1, sem pressão | Pedal + `BrakeRaw` + pressão na linha por roda (bar) | Pedal + `brake_pressure[4]` |
| Volante | −1…1 (`m_steer`); ângulo das rodas em MotionEx | Ângulo em rad (`SteeringWheelAngle`) | Sim (`steerAngle`) |
| Mudança / embraiagem / RPM | Sim | Sim | Sim |
| Velocidade | Sim | Sim | Sim |
| G lateral / longitudinal | Sim (Motion) | Sim (`LatAccel`, `LongAccel`) | Sim (`accG`) |
| Yaw rate | Sim (MotionEx) | Sim (`YawRate`) | Sim (`localAngularVel`) |
| Altura ao solo | Sim, frente/trás | n/c (curso do amortecedor) | n/c (`rideHeight` existe) |
| Suspensão | Posição, velocidade, aceleração | Curso + velocidade | Curso |
| Temperatura dos pneus | Superfície + interior, 1 por roda | Int/meio/ext (n/c se atualiza em pista) | Núcleo; int/meio/ext n/c |
| Pressão dos pneus | Sim (PSI) | A frio (garagem); a quente n/c | Sim |
| Temperatura dos travões | Sim | Não encontrado | Sim |
| Desgaste | Pneus %, travões %, blisters | % de piso | Pastilhas/discos; pneus n/c |
| Combustível | Sim, com voltas restantes | Nível + consumo/hora | Sim, com `fuelXLap` |
| ERS / DRS | Sim | n/c | Não se aplica (GT3) |
| Repartição de travagem | Sim | Sim (`dcBrakeBias`) | Sim |
| Escorregamento das rodas | Sim (MotionEx) | n/c | n/c |
| Distância na volta | Sim (`m_lapDistance`) | Sim (`LapDist`, `LapDistPct`) | Sim (`normalizedCarPosition`) |
| Posição XYZ | Sim | Lat/Lon n/c | `carCoordinates` |
| Volta, setores, delta | Sim | Sim (`LapDeltaToBestLap`) | Sim (`iDeltaLapTime`) |
| Minissetores | Calculamos pela distância | Idem | Idem |

As equipas de F1 registam 30 000–50 000 canais, mas analisam sobretudo comandos do piloto, comportamento do carro e pneus (Williams).

## 2. Análises usadas pelos profissionais
1. **Velocidade sobreposta por distância** — o gráfico principal; zona plana antes de travar = levantar o pé cedo.
2. **Delta de tempo (time slip)** — onde nasce a diferença; começar pelas maiores perdas.
3. **Travagem** — ponto, pico de pressão, largada (trail braking "taco de hóquei" vs queda a zero), tempo em roda livre.
4. **Velocidade mínima** — valor e posição (mínimo tardio = entrada rápida demais; cedo = velocidade cortada demais).
5. **Acelerador** — ponto de aplicação, suavidade, "falso ganho" (acelerar e ter de levantar), % da volta a fundo.
6. **Sub/sobreviragem** — volante real vs ângulo teórico (velocidade, G lateral, distância entre eixos); gradiente de subviragem.
7. **Diagrama g‑g / G combinado** — aderência usada, sobretudo na transição travagem→curva; "vale de oportunidade". Diagnóstico, não objetivo.
8. **Volta teórica** com melhores (mini)setores — não substitui uma referência real.
9. **Consistência** — desvio-padrão por volta e por curva.
10. **Pneus int/meio/ext** — bordas → camber; centro vs bordas → pressão.
11. **Altura ao solo / plataforma** — rake, histogramas de velocidade dos amortecedores.
12. **Equilíbrio de travagem** — bloqueios por eixo, temperaturas frente/trás (a aprofundar).
13. **Mudanças** — RPM de passagem, mudança em cada curva.
14. **Ritmo de stint** — degradação corrigida pelo combustível, aquecimento/estabilização/degradação, "cliff", evolução da pista.
15. **Estratégia / undercut** — volta de entrada + paragem + volta de saída vs tempo perdido nas boxes.
16. **Mapa da pista colorido** por delta, velocidade ou mudança.
17. **Comparação com colega/referência** sobrepondo traçados.
18. **Classificação das curvas** (lenta/média/rápida).

## 3. Como apresentar ao piloto
- **Debrief (Williams):** engenheiros primeiro, depois o piloto; "como vamos mais depressa?", sem culpas; termina em decisões.
- **Poucas mensagens:** "só duas coisas" por sessão, objetivos quantificados (Ross Bentley).
- **Ordem:** velocidade e delta para encontrar onde → comandos do piloto para perceber porquê.
- **Por curva:** maior perda, onde, quanto custa, uma curva de cada vez (Track Titan).
- **No nosso UI:** "Top 3 curvas" com mapa colorido, uma frase simples por curva, gráficos só em "ver detalhe".

## 4. Recomendação
**MVP (3 jogos):** velocidade e delta vs referência; mapa colorido pelo delta; relatório por curva (travagem, velocidade mínima, acelerador, roda livre, mudança); volta teórica por minissetores; consistência; combustível por volta; pneus (temperatura e pressão) explicados.

**Depois:** g‑g / % de aderência; sub/sobreviragem; degradação corrigida pelo combustível e undercut; amortecedores e plataforma (F1 25, iRacing); ERS/DRS; comparação entre pilotos; evolução da pista.

**Normalização:** tudo indexado pela distância; travão no F1 25 é só pedal; temperaturas dos pneus diferem por jogo — a UI mostra só o que o jogo dá.

## Fontes
- F1 25 UDP: https://forums.ea.com/blog/f1-games-game-info-hub-en/f1%c2%ae-25-udp-specification/12187347 · transcrição: https://raw.githubusercontent.com/MacManley/f1-25-udp/main/README.md
- iRacing: https://github.com/mpapenbr/goirsdk/blob/v0.6.0/variables.md · https://www.iracing.com/commodores-garage-21-telemetry/
- ACC: https://raw.githubusercontent.com/rrennoir/PyAccSharedMemory/main/README.md · https://github.com/gotzl/pyacc
- Williams (debrief): https://www.williamsf1.com/articles/79d125a9-4e21-448d-bdb6-96af3f0b093c/vowles-on-the-post-race-debrief
- F1/McLaren: https://www.formula1.com/en/latest/article/f1-explains-how-data-helps-f1-drivers-go-faster-with-mclarens-tom-stallard.6pga7NEeZ6tHBvh02jJyuN · Mercedes: https://www.mercedesamgf1.com/news/feature-data-and-electronics-in-f1-explained
- Leitura de dados: https://www.grassrootsmotorsports.com/articles/how-decipher-all-data-you-logged · https://coachdaveacademy.com/tutorials/a-delta-guide-understanding-telemetry-data-in-cornering-types/ · https://mozaracing.com/ja/blogs/focus/how-to-read-sim-racing-telemetry-find-where-you-lose-time
- Ross Bentley: https://rossbentley.substack.com/p/speed-secrets-coaching-with-data
- g‑g: https://hpacademy.com/courses/professional-motorsport-data-analysis/cornering-performance-gg-diagram
- Volta teórica / MoTeC: https://race-technology.com/wiki/index.php/AnalysisTechnical/BestTheoreticalLap · https://forum.motec.com.au/viewtopic.php?p=16791
- Pneus: https://www.longacreracing.com/Userfiles/Articles/Text/Tire-temps-tell-a-story.pdf
- Amortecedores: https://www.hpacademy.com/courses/professional-motorsport-data-analysis/damper-analysis-damping-histogram/
- Estratégia: https://catapult.com/blog/motorsports-race-strategy-undercut-overcut
- Track Titan: https://tracktitan.io
