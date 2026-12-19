# Cópias dos artefactos (para continuar noutra conta)

Os artefactos vivem na conta claude.ai do Diogo; estas são as **fontes** de cada um, para os recriar noutra conta.

| Artefacto | Link (conta atual) | Fontes aqui |
|---|---|---|
| Maquetes (canvas, tipo Design) | https://claude.ai/artifact/FZXJxCrLvVSptw15LjyDnz | `maquetes/` (`*.dc.html` + `canvas.json`) |
| Apresentação para a Lucky Target (tipo Slides) | https://claude.ai/artifact/LLuw1tLgZ94pz8XTYdJCME | `apresentacao/` (`deck.json`, `deck.css`, `slides/`) |
| Painel de progresso (tipo Data) | https://claude.ai/artifact/RXSmw33kiqdyMPMzEn3dMr | `progresso/progresso.csv` (dataset `datasets/passos`) |

**Imagens:** as páginas referem imagens como `/_blob/<id>` (carregadas no artefacto). Os ficheiros estão em `imagens/` e em `docs/marca/logo/`; correspondência:

| `/_blob/…` | Ficheiro |
|---|---|
| aa33be80c8643cee2e0bec5b0b261115 / 39502275cba9783def6686bb56e88369 | `docs/marca/logo/lapsmate-logo-claro.png` |
| 4b6aafb49c891386973f0a56dd638ea1 / 11e759387b687bd88ca6d0e68ae8aabd | `docs/marca/logo/lapsmate-logo-escuro.png` |
| a49da8f7d2befac6aef9bb149dcab667 | `docs/marca/logo/lapsmate-icone-claro.png` |
| 227c4d659ecd2121d2773ad1393c9441 | `docs/marca/logo/lapsmate-icone-escuro.png` |
| 04ab426dabbc92f4248e84b50cc47d9f | `docs/marca/logo/lapsmate-avatar.png` |
| aa00be58db3fa085b004e6a24583e440 | `docs/marca/maquetes/instagram-post-1080.png` |
| 599aa6ad7f286869038e0f021cbd118a | `docs/marca/maquetes/anuncio-1200x628.png` |
| b97050b7af6d93ea7a3616a3a7c0b1f7 | `imagens/app.jpg` |
| abeb63766d08d7b78e3096016a1409f5 | `imagens/live.jpg` |
| 052ec81ab2a1b8414837dcbbdfd6579e | `imagens/analise.jpg` |
| b99b43dcec4b472652d66bd00459d7e7 | `imagens/debrief.jpg` |
| c700bd9519cec5f551e2239d851265de | `imagens/radio.jpg` |
| 0f19213f93b97aa784a9faba6945606b | `imagens/treinos.jpg` |
| 59283d8a6a0302fffd21ccd1a7a0e61b | `imagens/progresso.jpg` |
| df415365d352a6494badf6da4d6c77cd | `imagens/licenca.jpg` |
| eb8b121a787330d646f0bda6412d0196 | `imagens/equipa.jpg` |
| 30a77d6c47411d236281ceae5d59447a | `imagens/cartao.jpg` |
| 1bf7885a754295c29b8283eef36035f2 | `imagens/site.jpg` |
| e940f9f02e7985a0f9aea103d9dafe57 | `imagens/sitemobile.jpg` |
| 02e25f82c36738a0f16f89852d0f0a24 | `imagens/liveclaro.jpg` |
| 3064af49e20405d170a537211b06c38b | `imagens/mobclaro-conc.jpg` |
| aa25abebc19614bcd6e2bc57951b12f5 | `imagens/mobescuro-conc.jpg` |
| fe31adf3c49c28d99cc91e9cf292bef3 | `imagens/mobclaro-topo.jpg` |
| 181c4e3658f035e6dc5b622235b6c5e5 | `imagens/marca-logo.jpg` |

**Recriar noutra conta:** carregar as imagens como assets do novo artefacto, trocar os ids `/_blob/…` pelos novos e publicar os ficheiros. `ferramentas/` tem o renderizador local (`render.cjs` + `shim.js`, Playwright) para tirar imagens das maquetes, o gerador do quadro da marca (`marca.py`) e o conversor para modo claro (`claro.py`).
