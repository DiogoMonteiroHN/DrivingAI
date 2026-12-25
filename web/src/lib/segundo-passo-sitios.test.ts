// node --experimental-strip-types --test web/src/lib/segundo-passo-sitios.test.ts
//
// Todas as páginas, rotas e ações que falam com o Supabase por um piloto decidem o segundo passo no
// mesmo sítio (segundo-passo.ts; exigirConta, exigirSessao, sessaoCompleta e exigirSuperAdmin
// usam-no). Uma rota ou ação nova sem isso falha aqui: ou o usa, ou entra na lista de exceções com
// a razão. O comportamento de cada uma vê-se em web/e2e/testes.mjs (passos "dois-passos-…").
import { test } from "node:test";
import assert from "node:assert/strict";
import { readdirSync, readFileSync } from "node:fs";

const SRC = new URL("../", import.meta.url);
const fontes = readdirSync(SRC, { recursive: true, encoding: "utf8" })
  .filter((f) => /\.tsx?$/.test(f) && !f.endsWith(".test.ts"))
  .map((f) => ({ f, texto: readFileSync(new URL(f.split("/").map(encodeURIComponent).join("/"), SRC), "utf8").replace(/^\s*(\/\/|\/?\*).*$/gm, "") }));

const GUARDAS = ["exigirConta", "exigirSessao", "sessaoCompleta", "exigirSuperAdmin", "sessaoVerificada"];
const chama = (texto: string, nomes: readonly string[]) => nomes.some((n) => new RegExp(`\\b${n}\\(`).test(texto));

/** O que não precisa: público, ou parte da própria entrada. */
const EXCECOES: Record<string, string> = {
  "app/[lang]/_painel/acoes.ts#sair": "sair não abre nada",
  "app/[lang]/beta/convite/[codigo]/acoes.ts#sairParaConvite": "sair não abre nada",
  "app/[lang]/auth/confirmar/acoes.ts#confirmarEntrada": "é o primeiro passo",
  "app/[lang]/entrar/2fa/acoes.ts#verificar2fa": "é o segundo passo (fatores do Auth)",
  "app/[lang]/admin/primeiro/acoes.ts#ativar2fa": "liga o 2FA (com um já ligado, o Auth recusa a aal1)",
  "app/[lang]/admin/primeiro/acoes.ts#confirmar2fa": "é o segundo passo",
  "app/[lang]/admin/primeiro/acoes.ts#criarAdmin": "a função primeiro-admin exige aal2",
  "app/[lang]/avaliacoes/page.tsx#default": "página pública, sem nada de quem vê",
  "app/[lang]/classificacoes/page.tsx#default": "página pública, sem nada de quem vê",
  "app/[lang]/page.tsx#default": "página pública, sem nada de quem vê",
  "app/[lang]/piloto/[nome]/page.tsx#default": "página pública, sem nada de quem vê",
  "app/[lang]/piloto/[nome]/page.tsx#generateMetadata": "página pública, sem nada de quem vê",
};

test("o nível da sessão nunca se lê do cookie", () => {
  const maus = fontes.filter(({ texto }) => /getAuthenticatorAssuranceLevel|\bsession\??\.user\b/.test(texto)).map(({ f }) => f);
  assert.deepEqual(maus, []);
});

test("cada página, rota e ação com a sessão do piloto verifica o segundo passo", () => {
  const faltam: string[] = [];
  const vistas = new Set<string>();
  for (const { f, texto } of fontes) {
    if (!f.startsWith("app/") || !/(^|\/)(page|route|acoes|cookies-acoes)\.tsx?$/.test(f)) continue;
    // Uma peça por função do ficheiro (a página pode ter funções suas pelo meio).
    const pecas = texto.split(/^(?=(?:export )?(?:default )?(?:async )?function |export const |const \w+ = )/m)
      .map((p) => ({ nome: /^export default/.test(p) ? "default" : /^(?:export )?(?:async )?(?:function|const) (\w+)/.exec(p)?.[1] ?? "", exportada: p.startsWith("export"), p }));
    const locais = pecas.filter((x) => !x.exportada && x.nome && chama(x.p, GUARDAS)).map((x) => x.nome);
    const comSupabase = ["supabaseServidor", ...pecas.filter((x) => !x.exportada && x.nome && chama(x.p, ["supabaseServidor"])).map((x) => x.nome)];
    for (const { nome, exportada, p } of pecas) {
      // Tudo debaixo de conta/ e admin/ tem de verificar; fora daí, o que usar o Supabase.
      const daConta = /^app\/\[lang\]\/(conta|admin)\//.test(f) && /async function/.test(p.slice(0, 40)) && !["generateMetadata"].includes(nome);
      if (!exportada || !(daConta || chama(p, comSupabase))) continue;
      if (chama(p, [...GUARDAS, ...locais])) continue;
      const chave = `${f}#${nome}`;
      if (EXCECOES[chave]) vistas.add(chave);
      else faltam.push(chave);
    }
  }
  assert.deepEqual(faltam, []);
  assert.deepEqual(Object.keys(EXCECOES).filter((k) => !vistas.has(k)), [], "exceções que já não existem");
});
