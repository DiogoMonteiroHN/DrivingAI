// node --experimental-strip-types --test web/src/lib/segundo-passo-sitios.test.ts
//
// O segundo passo decide-se num só sítio (segundo-passo.ts), e quem passa por ele recebe um cliente
// preso ao token confirmado. O cliente dos cookies fica para a própria entrada e para o que é
// público: quem o usar noutro sítio, ou abrir uma rota ou ação da conta sem verificar, falha aqui.
// O comportamento de cada uma vê-se em web/e2e/testes.mjs (passos "dois-passos-…").
import { test } from "node:test";
import assert from "node:assert/strict";
import { readdirSync, readFileSync } from "node:fs";

const SRC = new URL("../", import.meta.url);
const fontes = readdirSync(SRC, { recursive: true, encoding: "utf8" })
  .filter((f) => /\.tsx?$/.test(f) && !f.endsWith(".test.ts"))
  .map((f) => ({ f, texto: readFileSync(new URL(f.split("/").map(encodeURIComponent).join("/"), SRC), "utf8").replace(/^\s*(\/\/|\/?\*).*$/gm, "") }));

const GUARDAS = ["exigirConta", "exigirSessao", "sessaoCompleta", "exigirSuperAdmin", "sessaoDoPedido"];
const chama = (texto: string, nomes: readonly string[]) => nomes.some((n) => new RegExp(`\\b${n}\\(`).test(texto));

/** Uma peça por função do ficheiro (a página pode ter funções suas pelo meio). */
const pecasDe = (texto: string) =>
  texto.split(/^(?=(?:export )?(?:default )?(?:async )?function |(?:export )?const \w+ = )/m)
    .map((p) => ({ nome: /^export default/.test(p) ? "default" : /^(?:export )?(?:async )?(?:function|const) (\w+)/.exec(p)?.[1] ?? "", exportada: p.startsWith("export"), p }));

/** Quem usa o cliente dos cookies, e porquê: a própria entrada, ou uma página pública. */
const COM_COOKIES: Record<string, string> = {
  "lib/conta.ts#sessaoDoPedido": "é onde se confirma a sessão",
  "app/[lang]/_painel/acoes.ts#sair": "sair não abre nada",
  "app/[lang]/beta/convite/[codigo]/acoes.ts#sairParaConvite": "sair não abre nada",
  "app/[lang]/conta/apagar/acoes.ts#apagarConta": "sair, depois de a conta apagada",
  "app/[lang]/auth/confirmar/acoes.ts#confirmarEntrada": "é o primeiro passo",
  "app/[lang]/entrar/2fa/acoes.ts#verificar2fa": "é o segundo passo (a sessão nova fica nos cookies)",
  "app/[lang]/admin/primeiro/acoes.ts#ativar2fa": "liga o 2FA (com um já ligado, o Auth recusa a aal1)",
  "app/[lang]/admin/primeiro/acoes.ts#confirmar2fa": "é o segundo passo",
  "lib/dois-passos.ts#verificarCodigo2fa": "é o segundo passo (recebe-o das duas ações de cima)",
  "app/[lang]/avaliacoes/page.tsx#default": "página pública, sem nada de quem vê",
  "app/[lang]/classificacoes/page.tsx#default": "página pública, sem nada de quem vê",
  "app/[lang]/page.tsx#default": "página pública, sem nada de quem vê",
  "app/[lang]/piloto/[nome]/page.tsx#lerPiloto": "página pública, sem nada de quem vê",
  "app/[lang]/piloto/[nome]/licenca/dados.ts#lerCartao": "página pública, sem nada de quem vê",
};

test("o nível da sessão nunca se lê do cookie", () => {
  const maus = fontes.filter(({ texto }) => /getAuthenticatorAssuranceLevel|\bsession(\?|!)?\.user\b/.test(texto)).map(({ f }) => f);
  assert.deepEqual(maus, []);
});

test("a sessão só se lê onde é confirmada", () => {
  const onde = (padrao: RegExp) => fontes.filter(({ texto }) => padrao.test(texto)).map(({ f }) => f).sort();
  assert.deepEqual(onde(/\.getSession\(/), ["lib/segundo-passo.ts"]);
  assert.deepEqual(onde(/(?<!function )\bsessaoVerificada\(/), ["lib/conta.ts"]);
  assert.deepEqual(onde(/(?<!function )\bcriarCliente\(/), ["lib/link-entrada.ts", "lib/supabase-cliente.ts", "lib/supabase.ts", "proxy.ts"]);
  const comCookies = fontes.flatMap(({ f, texto }) => pecasDe(texto).filter(({ p }) => /(?<!function )\bsupabaseServidor\b/.test(p.replace(/^import .*$/gm, ""))).map(({ nome }) => `${f}#${nome}`));
  assert.deepEqual([...new Set(comCookies)].sort(), Object.keys(COM_COOKIES).sort());
});

test("cada página, rota e ação da conta e do Super Admin verifica o segundo passo", () => {
  const faltam: string[] = [];
  let vistas = 0;
  for (const { f, texto } of fontes) {
    if (!/^app\/\[lang\]\/(conta|admin)\//.test(f) || !/(^|\/)(page|pagina|route|([\w-]+-)?acoes)\.tsx?$/.test(f)) continue;
    const pecas = pecasDe(texto);
    const locais = pecas.filter((x) => !x.exportada && x.nome && chama(x.p, GUARDAS)).map((x) => x.nome);
    for (const { nome, exportada, p } of pecas) {
      if (!exportada || !/async function/.test(p.slice(0, 40)) || nome === "generateMetadata") continue;
      vistas++;
      if (!chama(p, [...GUARDAS, ...locais]) && !COM_COOKIES[`${f}#${nome}`]) faltam.push(`${f}#${nome}`);
    }
  }
  assert.deepEqual(faltam, []);
  assert.ok(vistas > 100, `só ${vistas} vistas`);
});
