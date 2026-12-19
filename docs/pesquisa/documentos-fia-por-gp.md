# Pesquisa: regras oficiais de cada Grande Prémio (FIA F1 2026)

> Dezembro de 2026. Lidos os PDFs do GP de Abu Dhabi 2026 (notas do Diretor de Corrida, mapa, preview Pirelli, voltas apagadas, penalização), as notas da Áustria e do Mónaco, e a Secção B (Desportivo) Iss 07. **[NÃO CONFIRMADO]** = não verificado.

## 1. Onde estão e que documentos há
- **Índice:** https://www.fia.com/documents/championships/fia-formula-one-world-championship-14/season/season-2026-2072 (filtro por GP).
- PDFs em `https://www.fia.com/system/files/decision-document/<slug>.pdf` (ex.: `2026_abu_dhabi_grand_prix_-_<titulo>.pdf`); alguns em `/system/files/documents/` ou `api.fia.com`.
- **Em 2026 o documento chama-se "Race Director's Competition Notes"** (V1, V2… alterações a magenta). Até 2025: "Race Director's Event Notes".

| Documento | Conteúdo | Quando |
|---|---|---|
| Competition Notes – Pirelli Preview | Compostos (ex.: C3/C4/C5), pressões mínimas de arranque (ex.: 25.0 psi), limites de camber (ex.: −3° frente, −2° trás), curva de pressão a frio, mantas, pneu obrigatório | Terça/quarta |
| Timetable, Entry List, Power Unit Information… | Logística, entradas, componentes | Antes de quinta |
| Competition Notes – Circuit Map, Pit Lane Drawing… | Curvas numeradas, setores e comprimentos, speed trap, linhas SC1/SC2, postos de comissários, zonas de asa móvel, pit lane | Quinta |
| Race Director's Competition Notes | Ver §2 | Quinta, com revisões |
| Race Director Notes – SC2-SC1 Times | Tempo máximo entre SC2 e SC1 | Depois do FP2 |
| Infringement – Deleted Lap Times (por sessão) | Curva, carro, hora, tempo apagado | Depois de cada sessão |
| Infringement / Summons / Decision | Ex.: "Leaving the track multiple times" → 5 s; "Pit Lane Speeding"; "Unsafe release" | Durante/depois |
| Classificações, grelha, pontos | Resultados | Depois de cada sessão |
| Scrutineering, Parc Fermé ("Parts and Parameters replaced…") | Técnico | Fim de semana |

Exemplos (Abu Dhabi 2026), prefixo `https://www.fia.com/system/files/decision-document/`:
- `2026_abu_dhabi_grand_prix_-_race_directors_competition_notes_v2.pdf`
- `2026_abu_dhabi_grand_prix_-_competition_notes_-_circuit_map_pit_lane_drawing_emergency_exits_map_and_red_zone.pdf`
- `2026_abu_dhabi_grand_prix_-_competition_notes_-_pirelli_preview.pdf`
- `2026_abu_dhabi_grand_prix_-_infringement_-_race_deleted_lap_times.pdf`

## 2. Conteúdo das Competition Notes (Abu Dhabi V2, 21 secções)
- Gerais: tempo máximo SC2→SC1; dobragens (pré-aviso a 3.0 s, bandeira azul a 1.2 s).
- Específicas: parc fermé; entrada/saída das boxes (linha branca, regra do pino, sem ultrapassar na saída); arranques de treino; fast lane; paragem da qualificação a < 85 s do fim; suspensão e retoma; **Track Limits**; Safety Car; Detection Line; **alterações ao circuito** (zebras, linhas brancas, pinos); testes de VSC.

**Regras por curva (texto real):**
- Abu Dhabi: "Each time a driver fails to respect track limits at the entry or exit Turn 16, will result in that lap time and the immediately following lap time being invalidated."
- Áustria: o mesmo na **T10**; zebras altas retiradas no ápice das T3/T10; linhas de velocidade das boxes deslocadas (~18 m entrada, ~23 m saída).
- Mónaco: **pit lane a 60 km/h**; escapatória T10‑11 só com luz verde; quem cortar a chicane e ganhar posição devolve **antes da T12**; zebras "salsicha" mais baixas nas T10/T16.

**Asa móvel 2026 (mapa do circuito):** zonas **Straight Mode** A1–A4 com início em metros após uma curva (ex.: "ZONE A1 – 90m after T16"); ativação normal e "Low Grip"; **Overtake Detection** e **Activation** (ex.: 75 m após T16, 90 m após T5). Regulamento: B7.1.1, B7.2.2, B7.2.3.

## 3. Regras gerais (Secção B 2026, Iss 07)
Fonte: https://api.fia.com/system/files/documents/fia_2026_f1_regulations_-_section_b_sporting_-_iss_07_-_2026-06-25.pdf
- **B1.8.6:** usar a pista; saiu se nenhuma parte do carro tocar na pista. **Linhas brancas fazem parte da pista; zebras não.** Voltar em segurança e sem vantagem duradoura.
- **B1.6.3a:** 80 km/h no pit lane (alterável). Treinos/qualificação: €100 por km/h acima, até €1000. Corrida: 5 s até Stop‑and‑Go.
- Comissários citam **ISC Appendix L, Cap. IV, Art. 2 c)** e **ISC Art. 12.4.1.e**. Prática: 3.ª saída → bandeira preta e branca; 4.ª → 5 s ("penalty guidelines").
- [NÃO CONFIRMADO] texto do Appendix L 2026: https://www.fia.com/system/files/documents/appendix_l_2026_publie_le_26_mars_2026.pdf
- Driving Standards Guidelines v4.1 (2025): https://api.fia.com/sites/default/files/f1_driving_standards_guidelines_version_4.1_feb_20_2025.pdf · [NÃO CONFIRMADO] versão 2026 (só cópia de terceiros).
- Penalty Guidelines 2025: https://www.fia.com/sites/default/files/2025_f1_guidelines_penalty_points_overview_-_14_may_clean_0.pdf

## 4. Fontes em formato de dados
- **FIA: sem API** — HTML + PDFs. Texto extrai bem; mapas são imagem/vetor.
- **OpenF1 `race_control`** (confirmado): https://api.openf1.org/v1/race_control — category, flag (inclui "BLACK AND WHITE"), message ("TRACK LIMITS AT TURN x … LAP DELETED"), sector, lap_number, driver_number. Histórico desde 2023 grátis; tempo real pago. Não oficial, sem licença declarada. Também `pit`, `stints`, `starting_grid`, `meetings`, `sessions`.
- **FastF1** (Python): mensagens do race control e posição das curvas.
- **Jolpica** (sucessor do Ergast): resultados e circuitos.

## 5. Como os jogos tratam isto
- **EA F1 25:** "Corner Cutting Stringency" (Regular/Strict) — oficial só documentado para F1 22 (https://www.ea.com/able/resources/f1-22/ps5/rules). Penalizações no evento UDP "PENA" [NÃO CONFIRMADO: nomes dos campos no F1 25].
- **ACC:** avisos 1–3 por cortes com ganho, depois Drive‑Through e Stop&Go; cortes grandes = penalização imediata (fontes da comunidade). [NÃO CONFIRMADO] regra das 4 rodas pela Kunos.
- **iRacing (oficial):** pontos de incidente 1x saída de pista, 2x perda de controlo/muro, 4x contacto forte, 0x contacto ligeiro; máx. 4x por incidente. https://support.iracing.com/support/solutions/articles/31000173709-incident-points

## 6. Como a app deve usar isto
- **Um YAML por pista e época** (`rules/f1/2026/yas_marina.yaml`): `source_docs` (URL, n.º, versão, data), `pit_lane_speed_kmh`, `track_limits` (`turn`, `where: entry|exit|apex`, `consequence: delete_lap|delete_lap_and_next`), `rejoin_rules`, `aero_zones`, `overtake`, `safety_car_lines`, `circuit_changes`, `tyres` (compostos, pressões mínimas, camber).
- **`game_mapping` por pista:** distância na volta (F1 25 `lapDistance`, iRacing `LapDistPct`) de cada curva e zona → o engenheiro avisa "T16: a saída conta, perdes esta volta e a seguinte".
- **Três camadas:** regra real (FIA), regra do jogo (o que pune de facto), histórico (curvas com mais voltas apagadas, via OpenF1 e PDFs) → "zonas de risco" no painel.
- **Atualização:** job semanal que deteta PDFs novos no índice da FIA, extrai texto e abre um PR com o YAML para revisão humana; job sobre OpenF1 com filtro "TRACK LIMITS".
- **Licenças:** PDFs e mapas da FIA têm direitos de autor — **não redistribuir**; guardar só factos resumidos por nós + link para a fonte; desenhar os nossos traçados; sem marcas F1/FIA. OpenF1: citar, cache, plano pago se usado em tempo real na versão paga. [NÃO CONFIRMADO] termos comerciais da FIA e do OpenF1.
