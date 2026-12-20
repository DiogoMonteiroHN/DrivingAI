# LapsMate — site (`web/`)

Esqueleto do site público (passo 2.3 do `docs/PLANO.md`): Next.js 16 (App Router), React 19, Tailwind 4.

- Línguas: `/pt` (PT-PT), `/br` (PT-BR), `/es` (ES-ES), `/en` (EN-GB). `/` redireciona conforme o `Accept-Language`.
- Segurança: CSP com nonce por pedido (`src/proxy.ts`) e cabeçalhos fixos em `next.config.ts`.
- Tema claro/escuro escolhido pelo utilizador (guardado no `localStorage`).

```bash
npm ci
npm run lint
npm run build
npm run dev
```
