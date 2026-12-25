// node --experimental-strip-types --test web/src/lib/segundo-passo-sitios.test.ts
//
// O segundo passo decide-se num só sítio (segundo-passo.ts), e quem passa por ele recebe um cliente
// preso ao token confirmado. O cliente dos cookies fica para a própria entrada e para o que é
// público: quem o usar noutro sítio, ou abrir uma página, rota ou ação sem verificar, falha aqui.
// Lê-se o código com o compilador do TypeScript, para a forma de o escrever não contar (`export
// const`, sem `async`, com outro nome no import…); o último teste tem as formas más conhecidas.
// O comportamento de cada uma vê-se em web/e2e/testes.mjs (passos "dois-passos-…").
import { test } from "node:test";
import assert from "node:assert/strict";
import { readdirSync, readFileSync } from "node:fs";
import ts from "typescript";

type Fonte = { f: string; texto: string };
/** Uma função ou constante de topo de um ficheiro (ou uma ação escrita dentro de outra). */
type Peca = { f: string; nome: string; exportada: boolean; acao: boolean; usa: Set<string> };

const SRC = new URL("../", import.meta.url);
const fontes: Fonte[] = readdirSync(SRC, { recursive: true, encoding: "utf8" })
  .filter((f) => /\.tsx?$/.test(f) && !f.endsWith(".test.ts"))
  .map((f) => ({ f, texto: readFileSync(new URL(f.split("/").map(encodeURIComponent).join("/"), SRC), "utf8") }));

const eDoServidor = (instrucoes: readonly ts.Statement[]) =>
  instrucoes.some((s) => ts.isExpressionStatement(s) && ts.isStringLiteral(s.expression) && s.expression.text === "use server");
/** Uma função que é, ela própria, uma ação ("use server" lá dentro). */
const eAcao = (n: ts.Node) => ts.isFunctionLike(n) && "body" in n && !!n.body && ts.isBlock(n.body as ts.Node) && eDoServidor((n.body as ts.Block).statements);

function lerPecas({ f, texto }: Fonte): Peca[] {
  const sf = ts.createSourceFile(f, texto, ts.ScriptTarget.Latest, true, f.endsWith("x") ? ts.ScriptKind.TSX : ts.ScriptKind.TS);
  // `import { a as b }`: aqui, b é a.
  const origem = new Map<string, string>();
  for (const s of sf.statements) {
    const nomes = ts.isImportDeclaration(s) && s.importClause?.namedBindings;
    if (nomes && ts.isNamedImports(nomes)) for (const e of nomes.elements) origem.set(e.name.text, (e.propertyName ?? e.name).text);
  }
  const usa = (raiz: ts.Node) => {
    const nomes = new Set<string>();
    const ver = (n: ts.Node) => {
      if (n !== raiz && eAcao(n)) return; // corre à parte: é uma peça sua
      if (ts.isIdentifier(n)) nomes.add(origem.get(n.text) ?? n.text);
      if (ts.isElementAccessExpression(n) && ts.isStringLiteral(n.argumentExpression)) nomes.add(n.argumentExpression.text);
      if (ts.isPropertyAccessExpression(n) && n.name.text === "user" && /\bsession\)?$/.test(n.expression.getText())) nomes.add("session.user");
      ts.forEachChild(n, ver);
    };
    ver(raiz);
    return nomes;
  };
  const pecas: Peca[] = [];
  const junta = (nome: string, exportada: boolean, nomes: Set<string>) => pecas.push({ f, nome, exportada, acao: false, usa: nomes });
  for (const s of sf.statements) {
    if (ts.isImportDeclaration(s) || eAcao(s)) continue;
    const marcas = ts.canHaveModifiers(s) ? (ts.getModifiers(s) ?? []).map((m) => m.kind) : [];
    const exportada = marcas.includes(ts.SyntaxKind.ExportKeyword);
    if (ts.isVariableStatement(s)) for (const d of s.declarationList.declarations) junta(d.name.getText(), exportada, usa(d));
    else if (ts.isExportAssignment(s)) junta("default", true, usa(s));
    else if (ts.isExportDeclaration(s) && !s.exportClause) junta("*", true, new Set());
    else if (ts.isExportDeclaration(s) && s.exportClause && ts.isNamedExports(s.exportClause)) {
      for (const e of s.exportClause.elements) junta(e.name.text, true, usa(e.propertyName ?? e.name));
    } else if (ts.isFunctionDeclaration(s) || ts.isClassDeclaration(s)) {
      junta(marcas.includes(ts.SyntaxKind.DefaultKeyword) ? "default" : s.name?.text ?? "", exportada, usa(s));
    } else if (!ts.isTypeAliasDeclaration(s) && !ts.isInterfaceDeclaration(s)) junta("", false, usa(s));
  }
  // As ações: tudo o que um ficheiro "use server" exporta, e as funções que o digam lá dentro.
  if (eDoServidor(sf.statements)) for (const p of pecas) p.acao = p.exportada;
  const dentro = (n: ts.Node) => {
    if (eAcao(n)) {
      const nome = (n as ts.FunctionLikeDeclaration).name?.getText() ?? (ts.isVariableDeclaration(n.parent) ? n.parent.name.getText() : "sem nome");
      pecas.push({ f, nome: `${nome} (ação)`, exportada: false, acao: true, usa: usa(n) });
    }
    ts.forEachChild(n, dentro);
  };
  dentro(sf);
  return pecas;
}

const GUARDAS = ["exigirConta", "exigirSessao", "sessaoCompleta", "exigirSuperAdmin", "exigirAvancado"];
/** O que o Next corre de uma página e de uma rota ("*": exporta o que houver noutro ficheiro). */
const DA_PAGINA = ["default", "*"];
const DA_ROTA = ["GET", "HEAD", "POST", "PUT", "PATCH", "DELETE", "OPTIONS", "*"];
const id = (p: Peca) => `${p.f}#${p.nome}`;

/** Usa uma das guardas? O próprio nome não conta: cada guarda também tem de verificar. */
const guarda = (p: Peca) => GUARDAS.some((g) => g !== p.nome && p.usa.has(g));
/** `sessaoDoPedido` só diz quem é: quem a chama tem de olhar para `falta` (ou pedir o Super Admin). */
const veFalta = (p: Peca) => p.usa.has("falta") || p.usa.has("eSuperAdmin");
/** Esta peça, ou alguma do mesmo ficheiro que ela use, verifica o segundo passo? As ações verificam-se a
 *  si próprias: a página que as mostra não ganha nada com isso. */
function verifica(p: Peca, doFicheiro: Peca[], vistas = new Set<Peca>()): boolean {
  if (vistas.has(p)) return false;
  vistas.add(p);
  return guarda(p) || (p.usa.has("sessaoDoPedido") && veFalta(p)) ||
    doFicheiro.some((o) => o !== p && !o.acao && o.nome && p.usa.has(o.nome) && verifica(o, doFicheiro, vistas));
}

/** Quem usa o cliente dos cookies, e porquê: a própria entrada, ou uma página pública. */
const COM_COOKIES: Record<string, string> = {
  "lib/supabase.ts#supabaseServidor": "é ele",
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
/** Ações que não abrem nada da conta: não têm segundo passo para pedir. */
const ACOES_LIVRES = [
  "app/[lang]/cookies-acoes.ts#escolherCookies", "app/[lang]/entrar/acoes.ts#pedirLink", "app/[lang]/registo/acoes.ts#pedirRegisto",
];
/** O resto do que faz ou lê uma sessão: em que ficheiros pode aparecer. */
const SO_EM: Record<string, string[]> = {
  "session.user": [],
  getAuthenticatorAssuranceLevel: [],
  getSession: ["lib/segundo-passo.ts"],
  getClaims: ["proxy.ts"],
  sessaoVerificada: ["lib/conta.ts", "lib/segundo-passo.ts"],
  createServerClient: ["lib/supabase-cliente.ts"],
  createClient: ["lib/empresa.ts", "lib/supabase-cliente.ts"],
  criarCliente: ["lib/link-entrada.ts", "lib/supabase-cliente.ts", "lib/supabase.ts", "proxy.ts"],
  criarClienteDoToken: ["lib/segundo-passo.ts", "lib/supabase-cliente.ts"],
};

function analisar(lista: Fonte[]) {
  const maus = new Set<string>();
  const comCookies = new Set<string>();
  let portas = 0;
  for (const fonte of lista) {
    const pecas = lerPecas(fonte);
    const daConta = /^app\/\[lang\]\/(conta|admin)\//.test(fonte.f);
    const corre = /(^|\/)page\.tsx?$/.test(fonte.f) ? DA_PAGINA : /(^|\/)route\.tsx?$/.test(fonte.f) ? DA_ROTA : [];
    for (const p of pecas) {
      for (const [nome, onde] of Object.entries(SO_EM)) if (p.usa.has(nome) && !onde.includes(p.f)) maus.add(`${id(p)}: ${nome} fora do sítio`);
      if (p.usa.has("supabaseServidor")) {
        comCookies.add(id(p));
        if (!COM_COOKIES[id(p)]) maus.add(`${id(p)}: usa o cliente dos cookies`);
      }
      const livre = COM_COOKIES[id(p)] !== undefined || ACOES_LIVRES.includes(id(p));
      if (p.usa.has("sessaoDoPedido") && !veFalta(p) && !guarda(p) && !livre) maus.add(`${id(p)}: não olha para falta`);
      // Por onde se entra: as ações do site todo, e as páginas e rotas da conta e do Super Admin.
      if (!p.acao && !(daConta && p.exportada && corre.includes(p.nome))) continue;
      portas++;
      if (!livre && !verifica(p, pecas)) maus.add(`${id(p)}: não verifica o segundo passo`);
    }
  }
  return { maus: [...maus].sort(), comCookies: [...comCookies].sort(), portas };
}

test("cada página, rota e ação verifica o segundo passo, e a sessão só se lê onde é confirmada", () => {
  const { maus, comCookies, portas } = analisar(fontes);
  assert.deepEqual(maus, []);
  assert.deepEqual(comCookies, Object.keys(COM_COOKIES).sort()); // sem nomes a mais na lista
  assert.ok(portas > 100, `só ${portas} vistas`);
});

test("as formas de escapar são apanhadas, seja como for que se escrevam", () => {
  const CONTA = `import { exigirConta, sessaoDoPedido, sessaoCompleta } from "@/lib/conta";\n`;
  const LE = `return Response.json((await s!.supabase.from("profiles").select("*")).data);`;
  const [pagina, rota, acoes] = ["app/[lang]/conta/x/page.tsx", "app/[lang]/conta/x/route.ts", "app/[lang]/conta/x/actions.ts"];
  const maus: [string, string, string][] = [
    ["rota que não olha para falta", rota, `${CONTA}export async function GET() { const s = await sessaoDoPedido(); ${LE} }`],
    ["o mesmo fora da conta", "app/[lang]/biblioteca/x/route.ts", `${CONTA}export async function GET() { const s = await sessaoDoPedido(); ${LE} }`],
    ["guarda que não olha para falta", "app/[lang]/conta/x/guarda.ts", `${CONTA}export async function exigirAvancado() { const s = await sessaoDoPedido(); ${LE} }`],
    ["rota em export const", rota, `export const GET = async () => Response.json(await ler());`],
    ["rota exportada no fim", rota, `const ler = async () => Response.json(1);\nexport { ler as GET };`],
    ["página que não é async", pagina, `export default function P() { return <Tudo />; }`],
    ["página em const", pagina, `const P = async () => <Tudo />;\nexport default P;`],
    ["página que vem de outro ficheiro", pagina, `export { default } from "@/lib/tudo";`],
    ["rota que vem de outro ficheiro", rota, `export * from "@/lib/tudo";`],
    ["ação em actions.ts", acoes, `"use server";\nexport async function gravar() { await escrever(); }`],
    ["ação em export const", acoes, `"use server";\nexport const gravar = async () => { await escrever(); };`],
    ["ação dentro de uma página verificada", pagina,
      `${CONTA}export default async function P() { await exigirConta("pt", "/pt/conta/x"); async function gravar() { "use server"; await escrever(); } return <form action={gravar} />; }`],
    ["página que só tem uma ação verificada", pagina,
      `${CONTA}const gravar = async () => { "use server"; await sessaoCompleta(); };\nexport default function P() { return <form action={gravar} />; }`],
    ["ação fora da conta", "app/[lang]/ajuda/pedir.ts", `"use server";\nexport async function pedir() { await escrever(); }`],
    ["cliente dos cookies", "lib/x.ts", `import { supabaseServidor } from "./supabase";\nexport const ler = async () => (await supabaseServidor())!.from("profiles");`],
    ["com outro nome no import", "lib/x.ts", `import { supabaseServidor as cliente } from "./supabase";\nexport const ler = async () => (await cliente())!.from("profiles");`],
    ["por um import de tudo", "lib/x.ts", `import * as sb from "./supabase";\nexport const ler = async () => (await sb.supabaseServidor())!.from("profiles");`],
    ["por um import a meio", "lib/x.ts", `export async function ler() { const { supabaseServidor: c } = await import("./supabase"); return c(); }`],
    ["exportado outra vez com outro nome", "lib/x.ts", `export { supabaseServidor as cliente } from "./supabase";`],
    ["createServerClient direto", "lib/x.ts", `import { createServerClient } from "@supabase/ssr";\nexport const c = () => createServerClient("", "", { cookies: {} });`],
    ["cliente de um token por confirmar", "lib/x.ts", `import { criarClienteDoToken } from "./supabase-cliente";\nexport const c = (t: string) => criarClienteDoToken(t);`],
    ["getClaims fora do proxy", "lib/x.ts", `export const quem = async (sb: Sb) => (await sb.auth.getClaims()).data;`],
    ["getSession", "lib/x.ts", `export const quem = async (sb: Sb) => (await sb.auth.getSession()).data;`],
    ["session.user", "lib/x.ts", `export const quem = (d: Dados) => d.session?.user.factors;`],
  ];
  const escaparam = maus.filter(([, f, texto]) => analisar([{ f, texto }]).maus.length === 0).map(([nome]) => nome);
  assert.deepEqual(escaparam, []);

  const boas: [string, string][] = [
    [rota, `${CONTA}export const GET = async () => { const s = await sessaoDoPedido(); if (!s || s.falta) return erro(403); ${LE} };`],
    [pagina, `${CONTA}const ler = () => exigirConta("pt", "/pt/conta/x");\nconst P = async () => <Tudo de={await ler()} />;\nexport default P;`],
    [acoes, `"use server";\n${CONTA}export async function gravar() { const s = await sessaoCompleta(); if (s) await escrever(s); }`],
    ["app/[lang]/ajuda/page.tsx", `export default function Ajuda() { return <Texto />; } // supabaseServidor() não`],
  ];
  assert.deepEqual(boas.flatMap(([f, texto]) => analisar([{ f, texto }]).maus), []);
});
