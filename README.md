# DrivingAI

Engenheiro de corrida com IA para sim racing: avisos de voz em tempo real enquanto conduzes, análise de cada volta na web e sugestões de setup que respeitam as regras reais da categoria (incluindo parc fermé).

> Em planeamento. Nome do produto: **LapsMate**; o repositório e o código mantêm o nome interno DrivingAI. Não afiliado à Formula One Group, FIA, EA, iRacing ou Kunos Simulazioni; os nomes dos jogos aparecem apenas para indicar compatibilidade.

## Para quem continua o trabalho
O projeto é desenvolvido em **duas contas Claude alternadas** e o GitHub é a única fonte de verdade. Começar sempre por aqui:
- **Progresso (passos, percentagens e histórico de PRs):** [`docs/PROGRESSO.md`](docs/PROGRESSO.md)
- **Estado do projeto (o que está feito, em curso e a seguir):** [`docs/ESTADO.md`](docs/ESTADO.md)
- **Forma de trabalhar (passos, testes, revisão, duas contas):** [`docs/COMO-TRABALHAMOS.md`](docs/COMO-TRABALHAMOS.md)
- **Histórico de alterações:** [`CHANGELOG.md`](CHANGELOG.md)

## Documentos
- **Plano:** [`docs/PLANO.md`](docs/PLANO.md)
- **Pesquisa de regulamentos:** [`docs/pesquisa/regulamentos.md`](docs/pesquisa/regulamentos.md)
- **Maquetes:** https://claude.ai/artifact/FZXJxCrLvVSptw15LjyDnz (privadas por agora)
- **Marcas e licenças (para mais tarde):** [`docs/legal/marcas-e-licencas.md`](docs/legal/marcas-e-licencas.md)
- **Skills para o Claude Code:** [`.claude/skills/`](.claude/skills/)

## Arquitetura (resumo)
- **Agente no PC (Windows 11, Rust + Tauri):** lê a telemetria do jogo, fala contigo, consome < 1% de CPU.
- **Cloud (Vercel + Supabase):** painel web, histórico e engenheiro de setup com IA.

## Licença
[FSL-1.1-ALv2](LICENSE.md) (Functional Source License): podes ver, copiar, alterar e melhorar o código e usá-lo para ti, mas não num produto ou serviço comercial que concorra com o LapsMate. Cada versão passa a Apache 2.0 dois anos depois. É código disponível ("fair source"), não open source no sentido da OSI. O nome e o logótipo são marcas nossas.

**Exceção:** `web/public/dados/pistas-osm.json` (traçados das pistas), a cópia igual que vai na app (`agent/crates/live/assets/pistas-osm.json`) e as posições das curvas tiradas deles (`web/public/dados/curvas-oficiais.json` e `agent/crates/engineer/src/official/table.rs`) são derivados do OpenStreetMap, © contribuidores do OpenStreetMap, e estão sob a [Open Database License 1.0](https://opendatacommons.org/licenses/odbl/1-0/), não sob a FSL (ver `docs/legal/marcas-e-licencas.md`).

## Contribuir
Contribuições são bem-vindas.
