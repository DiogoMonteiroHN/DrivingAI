# LapsMate — site (`web/`)

Site público, painel do piloto e Super Admin: Next.js 16 (App Router), React 19, Tailwind 4, Supabase.

- Línguas: `/pt` (PT-PT), `/br` (PT-BR), `/es` (ES-ES), `/en` (EN-GB). `/` redireciona conforme o `Accept-Language`. Todo o texto está em `src/i18n/dictionaries/*.json` (as 4 línguas sempre juntas).
- Segurança: CSP com nonce por pedido (`src/proxy.ts`) e cabeçalhos fixos em `next.config.ts`. Nada de scripts, fontes ou ícones por CDN.
- Tema claro/escuro escolhido pelo utilizador (cookie `lapsmate-tema`, lido no servidor), nunca pelo sistema.
- Design: regras na skill `.claude/skills/design-web` e na marca em `docs/marca/BRAND-BOOK.md`. Ícones só do `lucide-react`.

## Painel (Hub e módulos)

- **Hub** (`/<língua>/conta`): a primeira página depois de entrar. Pesquisa (tecla `/`) e um quadrado por módulo, com contador de novidades.
- **Módulos**: cada um tem uma barra lateral só com as suas páginas. A lista de módulos e páginas está num só sítio, `src/lib/modulos.ts`.
- **Página nova** num módulo:
  1. Junta-a a `MODULOS`, com `caminho: null` enquanto não existir (aparece "em breve").
  2. Põe o nome em `painel.paginas` nos 4 dicionários.
  3. Escolhe o ícone em `src/app/[lang]/_painel/icones.tsx`.
- **Moldura** (barra de cima, avisos, perfil, barra lateral): `src/app/[lang]/_painel/`. É usada pelos layouts de `conta/`, `admin/` e `ligar/`. Cada página continua a verificar a conta (`exigirConta`) ou o Super Admin (`exigirSuperAdmin`).
- **Peças das páginas** (`_painel/blocos.tsx`): `Resumo`/`CartaoResumo` (cartões de resumo em cima), `Separadores` (links, com o estado no endereço, ex.: `?tipo=`, `?periodo=`) e `Cartao` (tabelas e listas). Usar sempre estas em vez de classes soltas.
- **Novidades** (contadores e sino): funções do Supabase `minhas_novidades()`, `marcar_modulo_visto()` e `marcar_todos_avisos_lidos()`. São lidas uma vez por pedido (`_painel/dados.ts`). Os textos dos avisos estão em `painel.avisosTipos`.

## Comandos

```bash
npm ci
npm test            # testes de src/lib
npm run build       # também gera os tipos PageProps/LayoutProps
npx tsc --noEmit    # depois do build
npx eslint src
npm run dev
```

Testes ponta a ponta (browser + Supabase local em Docker, contas e dados sintéticos, capturas a 2x
em `.e2e/resultados/relatorio.html`): `./scripts/e2e.sh` na raiz — ver [`e2e/README.md`](e2e/README.md).

Antes de cada PR: os comandos acima, mais ver as páginas no Playwright (pt e en, claro e escuro, 390 px e 1280 px).
