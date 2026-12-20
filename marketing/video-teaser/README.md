# LabsMate — teaser 9:16 (Reels / Stories / Meta Ads)

**Ficheiro final:** `labsmate-teaser-9x16.mp4` — 1080×1920, 30 fps, 24 s, H.264 + AAC, áudio normalizado a −14 LUFS (padrão Instagram/Facebook).

## Estrutura (pensada para anúncio pago)
| Tempo | Cena | Porquê |
|---|---|---|
| 0–4,5 s | Gancho: "E se tivesses um engenheiro de corrida no rádio…" + onda de rádio | Os primeiros 3 s decidem a retenção. |
| 4,5–9,9 s | Mapa de pista (inventada) + mensagens do engenheiro (T4, T7, S2) | Mostra o produto, não só fala dele. |
| 9,9–13,1 s | Telemetria volta a volta (tu vs alvo, acelerador/travão, onde perdes) | Prova de valor para quem já corre em sim. |
| 13,1–16,6 s | Setup "dentro das regras" com parc fermé bloqueado | Diferenciador face à concorrência. |
| 16,6–20,2 s | Marca LabsMate + código a ser escrito ("em público") | Ângulo pessoal de programador. |
| 20,2–24 s | CTA "Segue o desenvolvimento" + avisos legais | Um só pedido, claro. |

**Imagens de corrida (fundo):** 5 planos de 5 s gerados com IA na MuAPI (modelo Kling 3.0 Pro, 9:16, ~0,55 USD cada, 2,75 USD no total), em `assets/clips/`: on-board à noite, carro a passar com faíscas, disco de travão em brasa (sem cor, porque as cores lembravam uma equipa real), chuva e um simulador em casa. Pedidos sempre como monolugar **genérico, sem logótipos, patrocínios, números ou equipas**. Não há imagens reais da F1, do jogo EA F1 nem de terceiros (direitos de autor e marcas; a Meta recusa). Prompts em `clips-prompts.json`.

Legendas palavra a palavra queimadas no vídeo (a maioria vê sem som). Zonas seguras do Reels respeitadas (topo ~250 px e fundo ~400 px livres de texto importante).

## Honestidade e marcas (regras do projeto)
- No ecrã: "EM DESENVOLVIMENTO · IMAGENS ILUSTRATIVAS". Os números (+0.21 s, 24→26, etc.) são **ilustrativos**, não telemetria real.
- Pista inventada; planos de corrida gerados por IA e genéricos; sem logótipos de jogos, F1, FIA, equipas ou pilotos. Aviso de não afiliação no fim.
- Sem números de marketing nem testemunhos.

## Texto para o anúncio / publicação (PT-PT)
**Texto principal:**
> Estou a construir um engenheiro de corrida com IA para sim racing. 🎧🏁
> Fala contigo nas retas (onde travar, onde acelerar), mostra-te volta a volta onde perdes tempo e sugere setups dentro das regras reais da categoria.
> Ainda está em desenvolvimento — e vou mostrar tudo pelo caminho. Segue para acompanhar.

**Título (Meta):** O teu engenheiro de corrida, em cada metro
**Descrição:** Em desenvolvimento · Windows 11
**Botão:** "Saber mais" (para a conta/página) ou "Inscrever-se" quando houver lista de espera.
**Hashtags (orgânico):** #simracing #simrig #telemetria #buildinpublic #rust #indiedev #iracing #acc

## Sugestão para o primeiro teste pago
- Objetivo: **Interação / Visualizações de vídeo (ThruPlay)** — ainda não há página de vendas; quando houver lista de espera, passar a **Leads** ou **Tráfego**.
- Posicionamentos: Reels e Stories (Instagram + Facebook).
- Público: PT + BR (e ES se legendarmos), 18–44, interesses em sim racing, volantes/pedais, jogos de corrida, automobilismo. Testar também Advantage+ (aberto).
- Orçamento de teste: pequeno, 5–7 dias, e olhar para **retenção aos 3 s**, ThruPlay e custo por seguidor. [Valores a decidir pelo Diogo.]
- Variações a testar depois: outro gancho no 1.º segundo ("Perdes 0,2 s nesta curva e não sabes porquê"), versão EN/ES, versão 1:1 para feed.

## Como regenerar
```bash
node render.js                      # grava frames e monta o MP4
node render.js --preview 1.5,6,12   # só imagens de pré-visualização em out/
```
`teaser.html` também abre num browser como pré-visualização em loop.

Os planos de vídeo vêm da MuAPI (chave em `MUAPI_API_KEY`); o `render.js` monta-os por baixo da animação se existir `assets/clips/`.

Áudio: narração (ElevenLabs, voz "Tiago", PT-PT), música e clique de rádio gerados na ElevenLabs (`assets/`).
