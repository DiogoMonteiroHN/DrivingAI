# LapsMate — teaser 9:16 (Reels / Stories / Meta Ads)

**Ficheiro final:** `lapsmate-teaser-9x16.mp4` — 1080×1920, 30 fps, 24 s, H.264 + AAC, áudio normalizado para −14 LUFS (medido: cerca de −15) (padrão Instagram/Facebook).

## Marca
- Logótipo, cores e letras do **brand book** (maquetes › artboard "Marca"): grafite `#24231F`, vermelho corretor `#CD1E26`, papel `#F4EFE6`; títulos em Barlow Semi Condensed itálico, números em Barlow Condensed, texto em Inter. Sem azul.
- `assets/brand/lapsmate-logo-escuro.svg`: o logótipo **vetorizado automaticamente** a partir do PNG do brand book (para ficar nítido em grande). Não substitui o redesenho em vetor por um designer, que continua por fazer.
- Faixa de corretor (vermelho/branco) usada **uma só vez**, na entrada do logótipo, como pede o brand book.

## Estrutura
| Tempo | Cena | Acabamento |
|---|---|---|
| 0–4,9 s | Gancho: "Um engenheiro de corrida no rádio… em cada metro." | Montagem rápida de 4 planos com punch-in, tipografia itálica sincronizada com a voz |
| 4,9–10 s | Ao vivo: mapa (pista inventada) + rádio do engenheiro | Painéis com máscaras, plano de fundo desfocado, cliques de rádio |
| 10–13 s | Volta a volta: tu vs alvo, acelerador/travão, onde perdes | Traços desenhados, etiqueta com "back-out" |
| 13–16,5 s | Setup dentro das regras (parc fermé bloqueado) | Linhas a deslizar, valores a rolar, selo "válido" |
| 16,5–20 s | Logótipo LapsMate + código "em público" | Faixa de corretor + impacto sonoro, revelação por máscara |
| 20–24 s | CTA "Segue o desenvolvimento" + avisos | Botão vermelho corretor |

Acabamento de vídeo: motion blur real (4 sub-frames por frame), transições com placa grafite e whoosh, correção de cor quente, grão de filme e vinheta. As legendas aparecem palavra a palavra nas cenas sem tipografia grande.

## Imagens de corrida
4 planos gerados com IA na **MuAPI** (Kling 3.0 Pro, ~0,55 USD cada): on-board, carro a passar, travão em brasa (sem cor) e chuva. Sempre monolugar **genérico, sem logótipos, patrocínios, números ou equipas**. Para não terem "cara de IA": cortes curtos, cor da marca, grão e desfoque por trás dos gráficos. O plano com uma pessoa ficou de fora. Prompts em `clips-prompts.json`. Não há imagens reais da F1, do jogo EA F1 nem de terceiros.

## Honestidade e marcas
- No ecrã: "EM DESENVOLVIMENTO", "PISTA E DADOS ILUSTRATIVOS" em todas as cenas com dados e, no fim, "Imagens de corrida geradas por IA. Dados no ecrã ilustrativos." + aviso de não afiliação.
- Sem números de marketing nem testemunhos.

## Texto para o anúncio / publicação (PT-PT)
**Texto principal:**
> Estou a construir um engenheiro de corrida com IA para sim racing. 🎧🏁
> Fala contigo nas retas (onde travar, onde acelerar), mostra-te volta a volta onde perdes tempo e sugere setups dentro das regras reais da categoria.
> Ainda está em desenvolvimento — e vou mostrar tudo pelo caminho. Segue para acompanhar.

**Título (Meta):** O teu engenheiro de corrida. Por voz.
**Descrição:** Em desenvolvimento · Windows 11
**Botão:** "Saber mais" (conta/página) ou "Inscrever-se" quando houver lista de espera.
**Hashtags (só orgânico):** #simracing #simrig #telemetria #buildinpublic #rust #indiedev (sem nomes de jogos: as marcas só aparecem como texto de compatibilidade)

## Sugestão para o primeiro teste pago
- Objetivo: **Interação / ThruPlay** (ainda não há página de vendas); depois **Leads** com lista de espera.
- Reels + Stories (Instagram e Facebook). PT + BR, 18–44, interesses em sim racing, volantes/pedais, jogos de corrida. Testar também Advantage+.
- 5–7 dias com orçamento pequeno; ver retenção aos 3 s, ThruPlay e custo por seguidor. [Orçamento a decidir pelo Diogo.]
- Na Meta, **marcar sempre** o anúncio como tendo conteúdo gerado por IA (os planos de corrida são realistas).

## Como regenerar
```bash
node render.js                         # grava frames com motion blur e monta o MP4 (~5 min)
node render.js --preview 1.2,7.6,17.4  # só imagens em out/
```
`teaser.html` abre num browser como pré-visualização (sem vídeo por baixo). Os planos estão em `assets/clips/`. Foram gerados à mão na MuAPI (API `kling-v3.0-pro-text-to-video`, 9:16, 5 s, sem áudio) com os prompts de `clips-prompts.json`; não há script de geração no repositório.

Áudio (ElevenLabs): narração (voz "Tiago", PT-PT), música, clique de rádio, whoosh e impacto em `assets/`.
