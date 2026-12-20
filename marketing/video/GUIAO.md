# Vídeo de lançamento LapsMate — guião e storyboard

> **Versão 3** · 19/12/2026 · anúncios pagos no Instagram e no Facebook.
> **Estado (19/12, fim do dia): diálogo PT-PT aprovado; fecho em texto aprovado; imagens aprovadas (plano 2 refeito); versão multi-categoria; voz do piloto: Fenrir. 6 planos de vídeo gerados (veo3.1-fast, sem falas), prévia em `previa-planos-sem-vozes.mp4`; falta juntar vozes, "Liga o som" e fecho.**
> Imagens: as 5 da v2 (`storyboard-v2/`) mantêm-se. A versão 1 (`storyboard/`) fica como histórico; só se reaproveita o plano da sala.

## Decisões da v3 (Diogo, 19/12, transmitidas pela sessão principal)
- **Sem texto no vídeo.** Vídeo imersivo, só com som: motor e pista, rádio do engenheiro e voz do piloto. Saem as legendas, a barra "RÁDIO" e o cartão do ecrã da app.
- **Única exceção: "Liga o som"**, em texto no ecrã, no início (≈ 1,5 s), na língua da versão.
- **Ecrã da app: não aparece no vídeo.**
- **Avisos legais: entram** ("Compatível com EA SPORTS F1® 25" · "Não afiliado à Formula One Group, FIA ou EA."). ⚠️ A confirmar: se entram como texto no fecho, são uma segunda exceção ao "sem texto"; o mesmo para o logótipo e o "Em breve".
- **Três versões: PT-PT, ES-ES e EN** (EN-GB, como no `docs/PLANO.md`). **Sem PT-BR.**
- **Vozes:** engenheiro = a mesma voz do produto (`gemini-3-1-flash-tts`, voz `Charon`, sotaque por língua — `agent/voice/locales.yaml` no branch `passo/voz-biblioteca`). ⚠️ Essa voz ainda está "em preparação": a amostra PT-PT não foi aprovada. Piloto = voz masculina diferente da Charon, por escolher (2–3 amostras antes de gastar).
- **Como se gera:** os planos de vídeo são gerados **sem falas** (só motor e pista), para servirem às três línguas; as vozes juntam-se depois, uma faixa por língua.
- **Apelo:** o engenheiro diz "Junta-te à lista de espera" no fim; o clique fica no botão do próprio anúncio (⚠️ não verifiquei que botões a Meta oferece).

## Decisões do Diogo (19/12, nesta sessão)
1. **Diálogo PT-PT aprovado tal como está** (tabela abaixo). Segue-se ES-ES e EN-GB, revistos por um nativo antes de gerar.
2. **Voz do piloto: Fenrir** (`vozes/amostras-piloto/piloto-fenrir.mp3`). O Diogo escreveu "Usa o primeiro áudio, usa a primeira voz" (transmitido pela sessão principal, 19/12); a Fenrir foi a primeira da lista e o primeiro ficheiro enviado. Amostras: Fenrir, Enceladus e Puck, 0,0065 $.
3. **Fecho todo em texto** (2.ª exceção ao "sem texto"): logótipo, "Em breve" e avisos legais.
4. **Imagens v2 aprovadas; plano 2 refeito (19/12)**: o monolugar está no asfalto, zebras só na chicane, placa dos 100 na berma virada para o piloto, decoração grafite (2 tentativas, 0,10 $; a anterior e a 1.ª tentativa em `storyboard-v2/rejeitadas/`). Vista de conjunto sem texto: `storyboard-v2/storyboard-v3-9x16.jpg`. **Versão "multi-categoria"** (as 5 imagens: monolugar, hipercarro, GT3, GT2), decidida pelo Diogo e transmitida pela sessão principal, 19/12.
5. **"Disponível para Windows 11"** no fecho, tal e qual, **só em texto, sem voz** (pedido do Diogo, transmitido pela sessão principal, 19/12). Fica junto ao logótipo, ao "Em breve" e aos avisos. ES-ES: "Disponible para Windows 11"; EN-GB: "Available for Windows 11" (traduções por rever por um nativo).

## Planos de vídeo (19/12, aprovados pelo Diogo nesta sessão: "Sim, gera os 6 planos no Fast")
- 6 planos de 8 s em `planos/`, gerados a partir das imagens aprovadas, só com som de motor e pista. Prompts em `prompts/video/`.
- Plano 5 refeito: na 1.ª versão o GT2 mudava de carro a meio e derrapava com poeira (`planos/rejeitados/`). A 2.ª é uma só tomada, sem derrapar, mas não mostra bem a lomba cega.
- Cortes usados na prévia (`previa-planos-sem-vozes.mp4`, 14 s): p1 0–2,5 s · p2 0–2,5 s · p3 1,0–3,2 s · p4 0–2,4 s · p5 0–2,2 s · p6 0–2,2 s. Depois de 2–3 s alguns planos mudam de ângulo (p4 passa a vista de frente), por isso só se usa o início.
- ⚠️ Não ouvi o som: não confirmei que não há vozes nem música geradas pelo Veo.

## Refação com o Seedance 2 (19/12)
- O Diogo não gostou dos planos do Veo ("as curvas e a própria mecânica dos carros não estão a funcionar") e pediu o Seedance. Modelo: `seedance-2-image-to-video` (Pro), 5 s por plano, 1,25 $ (orçamento do MuAPI). Prompts em `prompts/video-seedance/`, com regras de física (carro rígido, rodas a girar, sem derrapagens).
- Plano de teste: p2 (monolugar), aprovado pelo Diogo nesta sessão, em `planos-seedance/`. Saiu em 720×1280, não em 2K. Aprovado o teste, gerados os outros 5 (6,25 $).
- Revisão (fotogramas, sem ouvir o som): p1, p2, p3 e p6 bons. **p4**: a noite passa a dia a meio do plano (só os primeiros ≈ 1,8 s servem). **p5**: tem um corte para uma vista aérea e o carro afasta-se (só o 1.º segundo serve). Refeitos (19/12, sim do Diogo): p4 fica de noite do princípio ao fim; p5 é uma só tomada com o carro perto. Os anteriores em `planos-seedance/rejeitados/`.
- O Diogo pediu também `seedance-2.6-flash-spicy-video-extend`: é um modelo que **prolonga um vídeo já feito** (4–30 s, 720p/1080p, 0,983 $ base), não anima imagens; a variante "spicy" é de moderação relaxada para conteúdo adulto. Por esclarecer para que o quer usar.

## Traduções ES-ES e EN-GB (19/12, por rever por um nativo antes de gerar)
Seguem o glossário `docs/localizacao/glossario-corrida.md` (branch `passo/voz-biblioteca`): ES "frena", "cartel"; EN "brake", "the hundred board", "copy". Na voz, números por extenso.
| # | PT-PT | ES-ES | EN-GB |
|---|---|---|---|
| Piloto | Rádio, ouves-me? | Radio, ¿me oyes? | Radio check. Do you copy? |
| Engenheiro | Alto e bom som. Estou contigo. | Alto y claro. Estoy contigo. | Loud and clear. I'm with you. |
| Engenheiro | Curva 1. Trava na placa dos 100. | Curva uno. Frena en el cartel de cien. | Turn one. Brake at the hundred board. |
| Piloto | Entendido. | Entendido. | Copy. |
| Engenheiro | Boa saída. Mantém assim. | Buena salida. Sigue así. | Good exit. Keep it up. |
| Piloto | Esta foi boa. | Esa ha sido buena. | That was a good one. |
| Engenheiro | LapsMate. O teu engenheiro de corrida, por voz. Junta-te à lista de espera. | LapsMate. Tu ingeniero de carrera, por voz. Únete a la lista de espera. | LapsMate. Your race engineer, by voice. Join the waitlist. |
| Texto | Liga o som · EM BREVE · Disponível para Windows 11 | Activa el sonido · MUY PRONTO · Disponible para Windows 11 | Sound on · COMING SOON · Available for Windows 11 |
| Avisos | Compatível com EA SPORTS F1® 25 · Não afiliado à Formula One Group, FIA ou EA. | Compatible con EA SPORTS F1® 25 · No afiliado a Formula One Group, la FIA ni EA. | Compatible with EA SPORTS F1® 25 · Not affiliated with Formula One Group, the FIA or EA. |

## Montagem PT-PT (19/12): `montagem/lapsmate-lancamento-pt-PT-9x16.mp4`
- 1080×1920, **23,4 s** (o guião previa ≈ 17 s; alarguei os planos 1 e 2 e o fecho para as falas caberem sem atropelos). Feita com `ferramentas/montar_v3.py` (serve também para ES-ES e EN-GB).
- Planos Seedance: p1 0–4,2 s · p2 4,2–8,2 · p3 8,2–10,4 · p4 10,4–12,8 · p5 12,8–15,0 · p6 15,0–17,4 · fecho 17,4–23,4.
- Falas em `vozes/pt-PT/` (Charon + Fenrir). Engenheiro com filtro de rádio; piloto mais limpo; o motor baixa quando alguém fala. Sem música.
- "Liga o som" de 0 a 1,5 s. Fecho só com o aprovado: logótipo, EM BREVE, "Disponível para Windows 11", faixa de corretor, avisos (acima da zona dos botões do Instagram).
- ⚠️ Não ouvi a mistura: confirmar sotaque PT-PT, pronúncia de "LapsMate" e volume das vozes face ao motor.

## Montagem v4 PT-PT (19/12, pedido do Diogo: "mais imersão, mais dinâmica, melhores transições… impactante e ultra-realista")
`montagem/lapsmate-lancamento-pt-PT-9x16-v4.mp4` (23,4 s), feita com `ferramentas/montar_v4.py`, sem custos de geração:
- Transições: entrar na cena da sala para o monolugar (zoom), passagens rápidas com desfocagem de movimento entre carros, mergulho curto a negro na mudança de dia para noite e antes do fecho.
- Som: o motor do plano seguinte entra 0,35 s antes do corte; sopro de ar nas passagens; estalido de rádio antes e depois de cada fala do engenheiro; pancada grave quando aparece o logótipo. Todos sintetizados (sem gravações de terceiros). Sem música.
- Imagem: cor uniforme (contraste, saturação, vinheta), nitidez depois de ampliar de 720p para 1080p, grão de filme leve. Fecho com aproximação lenta.
- Limite: os planos continuam a ser os do Seedance 2 em 720p ampliados. Para "ultra-realista" a sério faltam planos novos (proposta à espera do Diogo).

## Montagem v5 PT-PT (19/12): `montagem/lapsmate-lancamento-pt-PT-9x16-v5.mp4`, 26,3 s
3 planos novos no Seedance 2.6 (720p, aprovados pelo Diogo): **n1** do simulador para o cockpit (primeiro e último fotograma), **n2** grande plano do travão em brasa junto à placa dos 100, **n3** passagem rasante do hipercarro ao nível da zebra.
| Tempo | Plano | Fala |
|---|---|---|
| 0–2,0 | p1 sala (+ "Liga o som") → zoom para o ecrã | Piloto: "Rádio, ouves-me?" |
| 2,0–4,25 | n1 cockpit (a partir dos 2,45 s do clip) | Eng.: "Alto e bom som. Estou contigo." |
| 4,25–6,65 | n2 travão | Eng.: "Curva 1. Trava na placa dos 100." |
| 6,65–9,45 | p2 monolugar na chicane | Piloto: "Entendido." |
| 9,45–11,25 | p3 hipercarro na floresta | — |
| 11,25–13,45 | n3 rasante | — |
| 13,45–15,85 | p4 GT3 à noite | Eng.: "Boa saída. Mantém assim." |
| 15,85–17,85 | p5 GT2 | — |
| 17,85–20,25 | p6 hipercarro nos S | Piloto: "Esta foi boa." |
| 20,25–26,25 | Fecho | Eng.: "LapsMate. O teu engenheiro de corrida, por voz. Junta-te à lista de espera." |
- ⚠️ No n1, entre ≈ 1,0 e 2,3 s, o monitor mostra um coupé cinzento que pode lembrar um carro real: não usado (o plano entra aos 2,45 s, já no cockpit).
- ⚠️ No n2 o carro quase não se mexe no enquadramento; serve como grande plano rápido.

## Montagem v5 ES-ES e EN-GB (20/12)
`montagem/lapsmate-lancamento-es-ES-9x16-v5.mp4` e `montagem/lapsmate-lancamento-en-GB-9x16-v5.mp4`, 26,2 s cada, com `ferramentas/montar_v5.py` (mesmos planos, transições e som da v5 PT-PT).
- **Decisão do Diogo (20/12):** as traduções ES-ES e EN-GB seguem como estão, **sem revisão por um nativo antes de gerar**; afina-se durante o beta.
- Falas em `vozes/es-ES/` e `vozes/en-GB/` (Charon + Fenrir, texto da tabela "Traduções" acima). Orçamento 0,0072 $ + 0,0069 $; o saldo desceu 0,1991 $ + 0,0155 $ (provavelmente outra sessão a gastar na mesma conta ao mesmo tempo; não verificado).
- Em ES e EN a 1.ª fala do piloto é mais longa e encavalitava a 2.ª: nestas duas línguas começa aos 0,1 s e a do engenheiro aos 2,4 s (`AJUSTES` em `montar_v5.py`). PT-PT igual.
- Verificado: o Whisper (large-v3) ouve as 7 falas de cada versão, pela ordem e sem encavalitar; fotogramas do início ("Activa el sonido" / "Sound on") e do fecho com os textos e avisos na língua certa.
- ⚠️ Não ouvi a mistura. **A aprovar pelo Diogo: a montagem v5 (PT-PT, ES-ES e EN-GB)** — não está registada aprovação da v5.
- Por fazer: 4:5 e 1:1.

## 9:16 — Reels e Stories (≈ 17 s) · diálogo PT-PT aprovado (19/12)
| # | Tempo | Imagem | Som |
|---|---|---|---|
| 0 | 0–1,5 s | Sobre o plano 1: **"Liga o som"** + ícone de altifalante (único texto) | motor ao ralenti, baixo |
| 1 | 0–2,5 s | Piloto em casa, no simulador, luz quente | Piloto: "Rádio, ouves-me?" · Engenheiro: "Alto e bom som. Estou contigo." |
| 2 | 2,5–5,0 s | Monolugar 2026 a travar no fim da reta, placa dos 100 na berma | Engenheiro: "Curva 1. Trava na placa dos 100." · Piloto: "Entendido." |
| 3 | 5,0–7,2 s | Hipercarro a subir entre pinheiros | motor, passagem com Doppler |
| 4 | 7,2–9,6 s | GT3 na cidade à noite, junto ao mar | Engenheiro: "Boa saída. Mantém assim." |
| 5 | 9,6–11,8 s | GT2 a passar uma lomba cega | motor, mudanças a subir |
| 6 | 11,8–14,0 s | Hipercarro nos S rápidos, vista de drone | Piloto (a respirar): "Esta foi boa." |
| 7 | 14,0–17,0 s | Fecho (em texto, aprovado): logótipo, EM BREVE, "Disponível para Windows 11", faixa de corretor, avisos legais | Engenheiro: "LapsMate. O teu engenheiro de corrida, por voz. Junta-te à lista de espera." |

- As frases do engenheiro são só as que já estavam aprovadas na v2 (mais o apelo); não mostram funcionalidades novas.
- ES-ES e EN: por traduzir como fala um engenheiro desse país (PLANO §4.32: "frenar", "pianos"; "brake", "kerbs") e rever por um nativo antes de gerar.
- **4:5 e 1:1 (≈ 15 s):** os mesmos planos, mais curtos, recortados dos 9:16.

## Histórico — o que mudou na v2 (indicações do Diogo)
- **Todos os carros com a decoração LapsMate:** grafite quente, vermelho corretor e branco, faixa de corretor, "LapsMate" nas laterais, asa e capot. Sem outros patrocinadores.
- **Formas de 2026, com desenho próprio:** monolugar das regras de 2026, hipercarro tipo WEC, GT3 e GT2.
- **Cenários inspirados em pistas famosas**, sem nomes nem placas: reta e chicane entre árvores e bancadas antigas (tipo Monza), subida rápida na floresta (tipo Spa), cidade à noite junto ao mar (tipo Mónaco/Singapura), lomba cega nas colinas (tipo Portimão), S rápidos (tipo Suzuka).
- **Placas de travagem:** na berma, antes da curva, viradas para o piloto. Foram rejeitadas as imagens com a placa ao contrário ou com zebras no meio da pista (`storyboard-v2/rejeitadas/`, com o motivo no nome).
- **Apelo:** "Em breve" + **"Junta-te à lista de espera"** (a app ainda não está disponível). A versão "Em beta" só se faz quando houver pilotos a testar.
- **Som realista** (ver abaixo).

## v2 (substituída pela v3) — 9:16, ≈ 19 s
| # | Tempo | Imagem | Legenda | Voz do engenheiro |
|---|---|---|---|---|
| 1 | 0–2,2 s | Piloto em casa, no simulador, luz quente | **Corres sozinho?** | — |
| 2 | 2,2–4,6 s | Monolugar 2026 a travar no fim da reta, placa dos 100 na berma | Rádio: **"Curva 1: trava na placa dos 100."** | "Curva 1. Trava na placa dos 100." |
| 3 | 4,6–6,8 s | Hipercarro a subir entre pinheiros | **O teu engenheiro de corrida.** | — |
| 4 | 6,8–9,0 s | GT3 na cidade à noite, junto ao mar | **Por voz. Em português de Portugal.** | "Boa saída. Mantém assim." |
| 5 | 9,0–11,2 s | GT2 a passar uma lomba cega | **Fala contigo nas retas. Tu só conduzes.** | — |
| 6 | 11,2–13,0 s | Hipercarro nos S rápidos, vista de drone | — | — |
| 7 | 13,0–16,0 s | Ecrã real da app no PC | **Diz-te onde travar, pelas placas da pista.** | — |
| 8 | 16,0–19,0 s | Fecho: logótipo, assinatura, EM BREVE, botão **Junta-te à lista de espera**, faixa de corretor, avisos | | "LapsMate. O teu engenheiro de corrida. Por voz." |

No vídeo, as legendas descem para o terço de baixo (acima da zona dos botões do Instagram), para não taparem os carros.
**4:5 e 1:1 (15 s):** os mesmos planos com 1,7 s cada, ecrã da app 2,5 s e fecho 2,5 s. No ecrã da app usa-se a vista ao vivo (horizontal).

## Som (só com licença para anúncios)
- Som do motor e da pista gerado com o próprio vídeo (Veo 3.1, que gera áudio): híbrido tipo 2026, hipercarro, GT com V8/V6 a subir e descer de mudança, travagens, passagens com efeito Doppler.
- Se faltar algum som, uso um modelo de efeitos sonoros do MuAPI (termos comerciais). Nada de gravações de corridas reais ou de jogos. A origem de cada som fica registada no README.
- Sem música.
- Na v3 as vozes não vêm do Veo: os planos são gerados sem falas.

## Regras cumpridas
- Carros inventados; nenhuma marca, número ou cor de equipas reais; nenhum nome nem placa de circuito.
- Sem números, preços, testemunhos ou prémios inventados.
- "Compatível com EA SPORTS F1® 25" e "Não afiliado à Formula One Group, FIA ou EA." no fecho (mantém-se na v3).
- Sem azul: as imagens com céu e mar azuis ou com carros azulados foram refeitas.

## A confirmar pelo Diogo
1. ~~Aprovar as imagens da v2~~ → aprovadas (19/12), com o plano 2 a refazer.
2. ~~Aprovar o diálogo PT-PT~~ → aprovado (19/12). Voz do piloto: Fenrir (19/12). A voz Charon do engenheiro continua à espera da aprovação da amostra PT-PT (sessão das vozes).
3. ~~Avisos legais, logótipo e "Em breve"~~ → texto no fecho (19/12).
4. ~~Versão "F1" ou "multi-categoria"~~ → multi-categoria (19/12).
5. ~~Refazer a imagem do plano 2~~ → feito (19/12).
