// Testes ponta a ponta do site (Playwright + Chromium), contra o ambiente local montado por
// scripts/e2e.sh. Contas de teste criadas na hora (e-mails @e2e.lapsmate.test, apanhados
// pelo Mailpit); sessões e voltas SINTÉTICAS (carro "E2E sintético", condicoes.sintetico).
// Nunca correr contra produção: recusa-se se o Supabase não for localhost.
//
// Resultado: capturas a 2x em $E2E_RESULTADOS e relatorio.html com cada passo.

import { createRequire } from "node:module";
import { mkdirSync, readdirSync, readFileSync, writeFileSync } from "node:fs";
import { createHmac, randomBytes } from "node:crypto";
import path from "node:path";
import { gunzipSync } from "node:zlib";
// A versão do aviso que o site pede agora: escrita aqui à mão ficava para trás quando o texto mudava.
import { AVISO_CONVERSA } from "../src/lib/conversa-tipos.ts";
import { ficheiroExtras, linhaDoCarro, quadro, seguraMudanca } from "./extras-sinteticos.mjs";
import { abrirNuvem, CHAVE_ELEVENLABS, CHAVE_IA_PAINEL } from "./nuvem.mjs";
import { ficheiro, mapa, simular } from "./volta-sintetica.mjs";

const require = createRequire(import.meta.url);
const { chromium } = require("playwright");

const SITE = process.env.E2E_SITE;
const SB = process.env.E2E_SUPABASE;
const MAIL = process.env.E2E_MAILPIT;
const ANON = process.env.E2E_ANON_KEY;
const RES = process.env.E2E_RESULTADOS;
const CODIGO_ADMIN = process.env.E2E_PRIMEIRO_ADMIN_CODIGO;
for (const [k, v] of Object.entries({ SITE, SB, MAIL, ANON, RES })) {
  if (!v) throw new Error(`falta E2E_${k}`);
}
for (const u of [SITE, SB, MAIL]) {
  if (!["localhost", "127.0.0.1"].includes(new URL(u).hostname)) throw new Error(`só local: ${u}`);
}
mkdirSync(RES, { recursive: true });

// ---------------------------------------------------------------------------------------
// Mini-executor: cada passo regista ok/falhou, a duração e as capturas. Um passo que falha
// não pára os outros; os que dependem dele saltam.
// ---------------------------------------------------------------------------------------
const passos = [];
let atual = null;
const falhados = new Set();

async function passo(id, titulo, fn, { depende = [] } = {}) {
  const p = { id, titulo, estado: "ok", erro: "", capturas: [], notas: [], ms: 0 };
  passos.push(p);
  const falta = depende.filter((d) => falhados.has(d));
  if (falta.length) {
    p.estado = "saltado";
    p.erro = `depende de: ${falta.join(", ")}`;
    falhados.add(id);
    console.log(`- ${id}: saltado (${p.erro})`);
    return;
  }
  atual = p;
  const t0 = Date.now();
  try {
    await fn(p);
  } catch (e) {
    p.estado = "falhou";
    p.erro = semToken(String(e?.stack ?? e).split("\n").slice(0, 6).join("\n"));
    falhados.add(id);
  }
  p.ms = Date.now() - t0;
  atual = null;
  console.log(`${p.estado === "ok" ? "✔" : "✘"} ${id}: ${titulo}${p.erro ? `\n    ${p.erro.split("\n")[0]}` : ""}`);
}

function nota(t) {
  atual?.notas.push(t);
}

function verifica(cond, msg) {
  if (!cond) throw new Error(msg);
}
const igual = (visto, certo, msg) => verifica(JSON.stringify(visto) === JSON.stringify(certo), `${msg}: ${JSON.stringify(visto)}`);

/** O token do link do e-mail nunca fica no relatório nem no resultado.json. */
const semToken = (t) => String(t).replace(/token_hash=[^&\s"']+/g, "token_hash=…");

let nCaptura = 0;
async function captura(page, nome) {
  nCaptura += 1;
  const f = `${String(nCaptura).padStart(3, "0")}-${nome}.png`;
  await page.screenshot({ path: path.join(RES, f), fullPage: true });
  atual?.capturas.push({ f, nome, url: semToken(page.url().replace(SITE, "")) });
}

/** Abre e confere que não é uma página de erro (500 ou "não encontrado"). */
// O modo avançado só aceita 40 pedidos por minuto de cada piloto (avancado/guarda.ts). Um piloto não chega
// lá, estes passos seguidos chegam: antes de abrir outra sessão, espera-se até haver lugar para os dela.
const [PEDIDOS_MAX, POR_SESSAO, JANELA_MS] = [40, 12, 60_000];
const aoAvancado = [];
const contarAvancado = (url) => /\/avancado(\/extras)?(\?|$)/.test(url) && aoAvancado.push(Date.now());
async function lugarNoAvancado() {
  const recentes = aoAvancado.filter((t) => t > Date.now() - JANELA_MS);
  const aMais = recentes.length + POR_SESSAO - PEDIDOS_MAX;
  if (aMais > 0) await new Promise((ok) => setTimeout(ok, recentes[aMais - 1] + JANELA_MS + 500 - Date.now()));
}

async function abrir(page, caminho, { estado = 200 } = {}) {
  if (/\/conta\/sessoes\/[0-9a-f-]{36}$/.test(caminho)) await lugarNoAvancado();
  const r = await page.goto(`${SITE}${caminho}`, { waitUntil: "networkidle" });
  verifica(r, `sem resposta: ${caminho}`);
  verifica(r.status() === estado, `${caminho}: HTTP ${r.status()} (esperado ${estado})`);
  return r;
}

// Erros no browser (consola e pedidos falhados) ficam no relatório do passo.
function vigiar(page) {
  page.on("pageerror", (e) => nota(`erro JS: ${e.message.slice(0, 200)}`));
  page.on("console", (m) => {
    if (m.type() === "error") nota(semToken(`consola: ${m.text().slice(0, 200)}`));
  });
}

// ---------------------------------------------------------------------------------------
// E-mail (Mailpit) e contas
// ---------------------------------------------------------------------------------------
const emailsDe = async (email) =>
  (await (await fetch(`${MAIL}/api/v1/search?query=${encodeURIComponent(`to:"${email}"`)}`)).json()).messages ?? [];

/** O link do e-mail novo: o que não estava em `jaLa`. Pela hora não dá: quem entra duas vezes em menos
 *  de 2 segundos apanhava o e-mail anterior, com o link já gasto. */
async function linkDoEmail(email, jaLa) {
  for (let i = 0; i < 60; i++) {
    const m = (await emailsDe(email)).find((x) => !jaLa.has(x.ID));
    if (m) {
      const msg = await (await fetch(`${MAIL}/api/v1/message/${m.ID}`)).json();
      const href = /href="([^"]+)"/.exec(msg.HTML ?? "")?.[1];
      verifica(href, "e-mail sem link");
      return href.replaceAll("&amp;", "&");
    }
    await new Promise((r) => setTimeout(r, 500));
  }
  throw new Error(`nenhum e-mail novo para ${email}`);
}

/** Pede o link (em /entrar ou /registo), abre-o e carrega em Continuar. */
async function entrarComLink(page, lang, email, onde = "entrar", nomeCaptura = null) {
  const jaLa = new Set((await emailsDe(email)).map((x) => x.ID));
  await abrir(page, `/${lang}/${onde}`);
  await page.fill("input[name=email]", email);
  await page.click("button[type=submit]");
  await page.waitForSelector("[role=status], .text-verde, p:has-text('@')", { timeout: 10_000 }).catch(() => {});
  if (nomeCaptura) await captura(page, `${nomeCaptura}-link-enviado`);
  const link = await linkDoEmail(email, jaLa);
  verifica(link.startsWith(`${SITE}/${lang}/auth/confirmar`), `link inesperado: ${link.slice(0, 80)}`);
  await page.goto(link, { waitUntil: "networkidle" });
  if (nomeCaptura) await captura(page, `${nomeCaptura}-continuar`);
  await Promise.all([page.waitForURL((u) => !u.pathname.includes("/auth/confirmar")), page.click("button[type=submit]")]);
  await page.waitForLoadState("networkidle");
  verifica(!page.url().includes("erro=link"), `o link foi recusado: ${page.url()}`);
}

/** O token da sessão (como o da app) a partir dos cookies do Supabase. */
async function tokenDaSessao(context) {
  const cookies = (await context.cookies()).filter((c) => c.name.startsWith("sb-") && c.name.includes("auth-token"));
  cookies.sort((a, b) => a.name.localeCompare(b.name, "en", { numeric: true }));
  let v = cookies.map((c) => c.value).join("");
  if (v.startsWith("base64-")) v = Buffer.from(v.slice(7), "base64url").toString("utf8");
  const j = JSON.parse(decodeURIComponent(v));
  verifica(j.access_token, "sessão sem access_token");
  return { token: j.access_token, user: j.user };
}

async function rest(token, metodo, caminho, corpo, extra = {}) {
  const r = await fetch(`${SB}/rest/v1/${caminho}`, {
    method: metodo,
    headers: {
      apikey: ANON,
      Authorization: `Bearer ${token}`,
      "Content-Type": "application/json",
      Prefer: "return=representation",
      ...extra,
    },
    body: corpo === undefined ? undefined : JSON.stringify(corpo),
  });
  const texto = await r.text();
  verifica(r.ok, `${metodo} ${caminho}: HTTP ${r.status} ${texto.slice(0, 300)}`);
  return texto ? JSON.parse(texto) : null;
}

// TOTP (RFC 6238, SHA-1, 30 s, 6 algarismos), para o 2FA do Super Admin.
function totp(segredoBase32, desvio = 0) {
  const alfa = "ABCDEFGHIJKLMNOPQRSTUVWXYZ234567";
  let bits = "";
  for (const c of segredoBase32.replace(/=+$/, "").toUpperCase()) bits += alfa.indexOf(c).toString(2).padStart(5, "0");
  const chave = Buffer.from(bits.match(/.{8}/g).map((b) => parseInt(b, 2)));
  const contador = Buffer.alloc(8);
  contador.writeBigUInt64BE(BigInt(Math.floor(Date.now() / 30_000) + desvio));
  const h = createHmac("sha1", chave).update(contador).digest();
  const o = h[h.length - 1] & 0xf;
  return String((h.readUInt32BE(o) & 0x7fffffff) % 1_000_000).padStart(6, "0");
}

/** A sessão do Supabase guardada nos cookies do site (em pedaços, "base64-…"). */
async function sessaoDosCookies(ctx) {
  const c = (await ctx.cookies()).filter((x) => /^sb-.*-auth-token(\.\d+)?$/.test(x.name))
    .sort((x, y) => Number(x.name.split(".")[1] ?? 0) - Number(y.name.split(".")[1] ?? 0));
  const t = decodeURIComponent(c.map((x) => x.value).join(""));
  return JSON.parse(t.startsWith("base64-") ? Buffer.from(t.slice(7), "base64url").toString("utf8") : t);
}

// ---------------------------------------------------------------------------------------
// Dados de teste
// ---------------------------------------------------------------------------------------
const corrida = Date.now().toString(36);
const PILOTO_A = { email: `piloto-a-${corrida}@e2e.lapsmate.test`, nome_publico: `e2e_a_${corrida}`.slice(0, 24) };
const PILOTO_B = { email: `piloto-b-${corrida}@e2e.lapsmate.test`, nome_publico: `e2e_b_${corrida}`.slice(0, 24) };

async function preencherRegisto(page, p, pais = "PT") {
  await page.fill("input[name=nome]", "Teste");
  await page.fill("input[name=apelido]", "Sintético");
  await page.fill("input[name=data_nascimento]", "1990-05-17");
  await page.fill("input[name=nome_publico]", p.nome_publico);
  await page.selectOption("select[name=pais]", pais);
  await page.fill("input[name=rua]", "Rua de Teste");
  await page.fill("input[name=numero]", "1");
  await page.fill("input[name=codigo_postal]", pais === "PT" ? "1000-001" : "28001");
  await page.fill("input[name=localidade]", pais === "PT" ? "Lisboa" : "Madrid");
  const regiao = page.locator("input[name=regiao]");
  if (await regiao.count()) await regiao.fill(pais === "PT" ? "Lisboa" : "Madrid");
  await page.check("input[name=aceito]");
}

/** Uma página aberta antes de o texto legal mudar: o formulário traz a versão de então, ou nenhuma
 *  (sem `versao`; as páginas de antes de o campo existir). */
async function comPaginaAntiga(page, versao = null) {
  await page.evaluate((v) => {
    const campo = document.querySelector("main form input[name=versao_legal]");
    if (!campo) return;
    if (v === null) campo.disabled = true;
    else campo.value = v;
  }, versao);
}

// =======================================================================================
// Microfone a fingir, já autorizado (o Chromium sem janela não sabe perguntar).
const browser = await chromium.launch({ args: ["--use-fake-device-for-media-stream", "--use-fake-ui-for-media-stream"] });
const novoContexto = () =>
  browser.newContext({ ignoreHTTPSErrors: true, deviceScaleFactor: 2, viewport: { width: 1280, height: 800 }, locale: "pt-PT" });

const ctxA = await novoContexto();
ctxA.on("request", (r) => contarAvancado(r.url()));
// Os pedidos feitos por fora da página não dão esse evento.
const getA = ctxA.request.get.bind(ctxA.request);
ctxA.request.get = (url, opcoes) => {
  contarAvancado(url);
  return getA(url, opcoes);
};
const pa = await ctxA.newPage();
vigiar(pa);

await passo("registo", "Criar conta (piloto A, pt): link por e-mail, perfil e morada", async () => {
  await entrarComLink(pa, "pt", PILOTO_A.email, "registo", "registo");
  verifica(pa.url().includes("/pt/registo"), `depois do link: ${pa.url()}`);
  await captura(pa, "registo-perfil-vazio");
  await preencherRegisto(pa, PILOTO_A);
  await captura(pa, "registo-perfil-preenchido");
  await Promise.all([pa.waitForURL(/\/conta\//, { timeout: 30_000 }), pa.click("form button[type=submit]")]);
  await pa.waitForLoadState("networkidle");
  await captura(pa, "registo-feito");
});


await passo("hub", "Painel (Hub) e perfil", async () => {
  await abrir(pa, "/pt/conta");
  await captura(pa, "hub");
  await abrir(pa, "/pt/conta/perfil");
  await captura(pa, "perfil");
  // Mudar o apelido e guardar (a base de dados confere e grava).
  const f = pa.locator("form:has(input[name=apelido])");
  await f.locator("input[name=apelido]").fill("Sintético Dois");
  await Promise.all([pa.waitForURL(/ok=perfil/), f.locator("button[type=submit]").click()]);
  await captura(pa, "perfil-guardado");
  verifica(await f.locator("input[name=apelido]").inputValue() === "Sintético Dois", "o apelido não ficou guardado");
}, { depende: ["registo"] });

await passo("entrar", "Sair e voltar a entrar com o link (piloto A)", async () => {
  await ctxA.clearCookies();
  await abrir(pa, "/pt/conta");
  verifica(pa.url().includes("/entrar"), `sem sessão devia ir para /entrar: ${pa.url()}`);
  await entrarComLink(pa, "pt", PILOTO_A.email, "entrar", "entrar");
  await abrir(pa, "/pt/conta");
  verifica(!pa.url().includes("/entrar"), "depois de entrar ainda pede para entrar");
  await captura(pa, "entrar-hub");
}, { depende: ["registo"] });

// Sessões sintéticas, enviadas como a app as envia (REST do Supabase com o token do piloto).
const SETUP = {
  asa_frente: 25, asa_tras: 22, diferencial_acelerar: 60, diferencial_sem_acelerar: 50,
  camber_frente: -3.2, camber_tras: -1.7, convergencia_frente: 0.05, convergencia_tras: 0.2,
  suspensao_frente: 21, suspensao_tras: 9, barra_frente: 12, barra_tras: 8, altura_frente: 22, altura_tras: 60,
  pressao_travoes: 100, reparticao_travoes: 56, travao_motor: 60,
  // As pressões como a app as envia (pneus_psi por roda).
  pneus_psi: { fe: 23.5, fd: 23.5, te: 21.5, td: 21.5 },
  lastro: 6, combustivel: 10,
};

/** Um tempo partido em n microssetores que somam o tempo exato (a base de dados confere). */
const emMicrossetores = (ms, n) => Array.from({ length: n }, (_, i) => Math.floor((ms * (i + 1)) / n) - Math.floor((ms * i) / n));

/** Uma sessão sintética com voltas e curvas, enviada como a app (token do piloto). */
async function criarSessao(token, tempos, { comSetup = false, micro = 0 } = {}) {
  const [s] = await rest(token, "POST", "sessions", {
    jogo: "f1-25", ano_regras: 2025, pista: "pista:11", carro: "E2E sintético", tipo_sessao: "treino",
    condicoes: { sintetico: true, origem: "testes-e2e" },
  });
  const voltas = await rest(token, "POST", "laps", tempos.map((t, i) => ({
    session_id: s.id, numero: i + 1, tempo_ms: t, s1_ms: Math.round(t * 0.31), s2_ms: Math.round(t * 0.36),
    s3_ms: t - Math.round(t * 0.31) - Math.round(t * 0.36), valida: i !== 4,
    // PostgREST pede as mesmas chaves em todas as linhas: setup só na volta 3.
    setup: comSetup && i === 2 ? SETUP : null,
    microsetores_ms: micro ? emMicrossetores(t, micro) : null,
  })));
  const curvas = [];
  for (const v of voltas) {
    for (let c = 1; c <= 11; c++) {
      curvas.push({ lap_id: v.id, curva: c, travagem_m: 80 + c * 3 + (v.numero % 3), vmin_kmh: 90 + c * 7, aceleracao_m: 40 + c, delta_ms: (v.numero - 3) * 15 });
    }
  }
  await rest(token, "POST", "corner_metrics", curvas, { Prefer: "return=minimal" });
  return s.id;
}
let sessaoA = null;
await passo("sessao", "Sessão com voltas (dados SINTÉTICOS) e páginas da sessão", async () => {
  const { token } = await tokenDaSessao(ctxA);
  const s = { id: await criarSessao(token, [84_512, 83_207, 82_455, 82_901, 85_330, 82_610], { comSetup: true }) };
  sessaoA = s.id;
  nota(`sessão ${s.id}: 6 voltas sintéticas (1 inválida), 11 curvas por volta, setup na volta 3`);
  await abrir(pa, "/pt/conta/sessoes");
  await captura(pa, "sessoes-lista");
  verifica(await pa.locator(`a[href*="${s.id}"]`).count() > 0, "a sessão não aparece na lista");
  await abrir(pa, `/pt/conta/sessoes/${s.id}`);
  await captura(pa, "sessao-detalhe");
  verifica(await pa.getByText("1:22,455").count() > 0, "a melhor volta (1:22,455) não aparece");
  verifica(await pa.getByText("1:22,455").count() > 0 && (await pa.locator("main").innerText()).includes("Inválida"),
    "a volta 5 (inválida) não aparece marcada");
  await abrir(pa, "/pt/conta/progresso");
  await captura(pa, "progresso");
}, { depende: ["registo"] });

let setupId = null;
await passo("partilhar", "Biblioteca: partilhar o setup da volta", async () => {
  await abrir(pa, `/pt/conta/sessoes/${sessaoA}#partilhar`);
  const f = pa.locator("#partilhar form");
  await f.locator("select[name=condicao]").selectOption("seco");
  const tipo = f.locator("select[name=tipo]");
  if (await tipo.count()) await tipo.selectOption("qualificacao");
  const temp = f.locator("input[name=temperatura]");
  if (await temp.count()) await temp.fill("32");
  await captura(pa, "partilhar-formulario");
  await Promise.all([pa.waitForURL(/\/biblioteca\/[0-9a-f-]{36}/, { timeout: 20_000 }), f.locator("button[type=submit]").click()]);
  setupId = /biblioteca\/([0-9a-f-]{36})/.exec(pa.url())[1];
  await pa.waitForLoadState("networkidle");
  await captura(pa, "biblioteca-partilhado");
}, { depende: ["sessao"] });

const ctxB = await novoContexto();
await ctxB.grantPermissions(["clipboard-read", "clipboard-write"], { origin: SITE });
const pb = await ctxB.newPage();
vigiar(pb);
await passo("registo-b", "Criar conta (piloto B) numa página aberta antes de o texto legal mudar: a conta fica feita e o painel pede para aceitar o novo", async () => {
  await entrarComLink(pb, "pt", PILOTO_B.email, "registo");
  await preencherRegisto(pb, PILOTO_B);
  await comPaginaAntiga(pb);
  await Promise.all([pb.waitForURL((u) => !u.pathname.endsWith("/registo"), { timeout: 30_000 }), pb.click("form button[type=submit]")]);
  await pb.waitForLoadState("networkidle");
  const { token, user } = await tokenDaSessao(ctxB);
  const [perfil] = await rest(token, "GET", `profiles?id=eq.${user.id}&select=termos_versao`);
  verifica(perfil.termos_versao === null, `ficou aceite uma versão que não viu: ${perfil.termos_versao}`);
  await abrir(pb, "/pt/conta/sessoes");
  verifica(new URL(pb.url()).pathname === "/pt/aceitar-termos", `não pediu para aceitar: ${pb.url()}`);
  await pb.check("input[name=aceito]");
  await Promise.all([pb.waitForURL((u) => u.pathname === "/pt/conta/sessoes", { timeout: 30_000 }), pb.click("main form button[type=submit]")]);
});

/** A lista da biblioteca com estes filtros mostra (ou não) o setup? Recusa a página de erro. */
async function bibliotecaMostra(page, query, deveMostrar) {
  await abrir(page, `/pt/biblioteca${query}`);
  verifica(await page.locator("main [role=alert]").count() === 0, `/biblioteca${query}: a lista deu erro`);
  const tem = await page.locator(`a[href*="${setupId}"]`).count() > 0;
  verifica(tem === deveMostrar, `/biblioteca${query}: o setup ${deveMostrar ? "não aparece" : "aparece e não devia"}`);
  if (!deveMostrar) verifica(await page.getByText("Ainda não há setups com estes filtros.").count() > 0, `/biblioteca${query}: falta o aviso de lista vazia`);
}

await passo("biblioteca", "Biblioteca: filtros, copiar e avaliar (piloto B)", async () => {
  await abrir(pb, "/pt/biblioteca");
  await captura(pb, "biblioteca-lista");
  verifica(await pb.locator(`a[href*="${setupId}"]`).count() > 0, "o setup partilhado não aparece na lista");
  await bibliotecaMostra(pb, "?pista=11&condicao=seco&tipo=qualificacao&ordem=tempo", true);
  await captura(pb, "biblioteca-filtro-certo");
  // Cada filtro, sozinho, esconde o setup quando não bate (assim sabe-se que é aplicado).
  await bibliotecaMostra(pb, "?condicao=chuva-forte", false);
  await captura(pb, "biblioteca-filtro-vazio");
  await bibliotecaMostra(pb, "?pista=5", false);
  await bibliotecaMostra(pb, "?tipo=corrida", false);
  await bibliotecaMostra(pb, "?tmin=40&tmax=50", false);
  await bibliotecaMostra(pb, "?tmin=30&tmax=35", true);
  await abrir(pb, "/pt/biblioteca?nivel=meu");
  // Sem licença o filtro "do meu nível" não se aplica e a página diz porquê (a lista fica).
  verifica(await pb.locator(`a[href*="${setupId}"]`).count() > 0, "sem licença, o filtro do meu nível escondeu a lista");
  await captura(pb, "biblioteca-meu-nivel");
  await abrir(pb, `/pt/biblioteca/${setupId}`);
  await captura(pb, "biblioteca-setup");
  const copiar = pb.locator("form:has(input[name=id]) button[type=submit]").first();
  await copiar.click();
  await pb.getByText("Copiado.").first().waitFor({ timeout: 10_000 });
  const copiado = await pb.evaluate(() => navigator.clipboard.readText());
  verifica(copiado.includes("22") && copiado.length > 50, "o texto do setup não foi para a área de transferência");
  await captura(pb, "biblioteca-copiado");
  await abrir(pb, `/pt/biblioteca/${setupId}`);
  const av = pb.locator("form:has(input[name=nota])");
  verifica(await av.count() > 0, "depois de copiar não aparece o formulário de avaliar");
  await av.locator("input[name=nota][value='4']").check();
  await Promise.all([pb.waitForURL(/avaliado=1/), av.locator("button[type=submit]").first().click()]);
  await captura(pb, "biblioteca-avaliado");
}, { depende: ["partilhar", "registo-b"] });

await passo("biblioteca-autor", "Biblioteca: o autor não pode avaliar o próprio setup", async () => {
  await abrir(pa, `/pt/biblioteca/${setupId}`);
  await captura(pa, "biblioteca-vista-do-autor");
  verifica(await pa.getByText("Este setup é teu").count() > 0, "a página não reconhece o autor");
  verifica(await pa.locator("form:has(input[name=nota])").count() === 0, "o autor vê o formulário para avaliar o próprio setup");
  // Mesmo depois de copiar o próprio setup, continua sem poder avaliá-lo.
  await pa.locator("form:has(input[name=id]) button[type=submit]").first().click();
  await pa.waitForTimeout(1000);
  await abrir(pa, `/pt/biblioteca/${setupId}`);
  verifica(await pa.locator("form:has(input[name=nota])").count() === 0, "depois de copiar, o autor pode avaliar o próprio setup");
}, { depende: ["partilhar"] });

await passo("plano", "O meu plano (sem Stripe: em preparação)", async () => {
  await abrir(pa, "/pt/conta/plano");
  await captura(pa, "plano");
  const texto = await pa.locator("main").innerText();
  verifica(/em preparação/i.test(texto), "não diz que os pagamentos estão em preparação");
}, { depende: ["registo"] });

const SR = process.env.E2E_SERVICE_ROLE_KEY;
await passo("equipa", "Equipa: sem plano, com plano Equipa (simulado na base de dados), convite e entrada do piloto B", async () => {
  await abrir(pa, "/pt/conta/minha-equipa");
  await captura(pa, "minha-equipa-sem-plano");
  verifica(SR, "falta E2E_SERVICE_ROLE_KEY");
  // Plano Equipa simulado (só nos testes): o que o webhook do Stripe escreveria.
  const { user } = await tokenDaSessao(ctxA);
  await rest(SR, "POST", "subscriptions", {
    user_id: user.id, fornecedor: "stripe", estado: "ativa", plano: "equipa", periodo: "mensal", lugares: 3,
    renova_em: new Date(Date.now() + 30 * 864e5).toISOString(),
  }, { Prefer: "return=minimal" });
  nota("plano Equipa escrito diretamente na tabela subscriptions (sem Stripe)");
  await abrir(pa, "/pt/conta/minha-equipa");
  await captura(pa, "minha-equipa-com-plano");
  const criar = pa.locator("form:has(input[name=nome])").first();
  await criar.locator("input[name=nome]").fill("Equipa E2E");
  await Promise.all([pa.waitForURL(/ok=criada/), criar.locator("button[type=submit]").click()]);
  await captura(pa, "minha-equipa-criada");
  const conv = pa.locator("#convites form button[type=submit], form:has-text('convite') button[type=submit]").first();
  await Promise.all([pa.waitForURL(/ok=convite/), conv.click()]);
  await captura(pa, "minha-equipa-convite");
  const href = await pa.locator("input[value*='/equipa/']").first().inputValue();
  const codigo = /\/equipa\/([0-9a-f]{12})$/.exec(href)?.[1];
  verifica(codigo, `código do convite não encontrado (${href})`);
  await abrir(pb, `/pt/equipa/${codigo}`);
  await captura(pb, "equipa-convite-recebido");
  await Promise.all([pb.waitForLoadState("networkidle"), pb.locator("form button[type=submit]").first().click()]);
  await pb.waitForTimeout(1000);
  await captura(pb, "equipa-entrou");
  // Só contam as sessões depois de entrar na equipa: uma sessão sintética nova de cada um.
  await criarSessao((await tokenDaSessao(ctxA)).token, [82_300, 82_150, 82_480, 82_900, 84_000, 82_200]);
  await criarSessao((await tokenDaSessao(ctxB)).token, [83_100, 82_950, 83_400, 83_000, 85_000, 82_990]);
  nota("uma sessão sintética nova do piloto A e outra do B, depois de B entrar");
  await abrir(pa, "/pt/conta/equipa");
  await captura(pa, "equipa-painel");
  const painel = await pa.locator("main").innerText();
  verifica(painel.includes(PILOTO_A.nome_publico) && painel.includes(PILOTO_B.nome_publico), "a comparação da equipa não mostra os dois pilotos");
  verifica(painel.includes("1:22,150"), "a melhor volta do piloto A (1:22,150) não aparece na equipa");
  await abrir(pa, "/pt/conta/minha-equipa");
  verifica((await pa.locator("main").innerText()).includes(PILOTO_B.nome_publico), "o piloto B não aparece na equipa");
  await captura(pa, "minha-equipa-com-b");
}, { depende: ["registo", "registo-b"] });

await passo("pcs", "Os meus PCs", async () => {
  await abrir(pa, "/pt/conta/pcs");
  await captura(pa, "pcs");
  await abrir(pa, "/pt/ligar");
  await captura(pa, "ligar-app");
}, { depende: ["registo"] });

await passo("exportar", "Exportar os meus dados (JSON e CSV)", async () => {
  await abrir(pa, "/pt/conta/exportar");
  await captura(pa, "exportar");
  const botoes = pa.locator("form[action$='/conta/exportar/ficheiro'] button[type=submit]");
  verifica(await botoes.count() > 0, "sem botões de exportar");
  const [d] = await Promise.all([pa.waitForEvent("download"), botoes.first().click()]);
  const f = path.join(RES, `exportar-${d.suggestedFilename()}`);
  await d.saveAs(f);
  const txt = (await import("node:fs")).readFileSync(f, "utf8");
  verifica(txt.includes(PILOTO_A.email) && txt.includes(PILOTO_A.nome_publico), "o ficheiro exportado não tem os dados do piloto A");
  verifica(!txt.includes(PILOTO_B.email), "o ficheiro exportado do piloto A tem o e-mail do piloto B");
  nota(`descarregado: ${d.suggestedFilename()} (${txt.length} bytes)`);
  // As voltas em CSV: as 6 voltas sintéticas da sessão.
  const csv = pa.locator("form[action$='/conta/exportar/ficheiro']:has(input[name=formato][value=csv]) button[type=submit]").first();
  const [d2] = await Promise.all([pa.waitForEvent("download"), csv.click()]);
  const f2 = path.join(RES, `exportar-${d2.suggestedFilename()}`);
  await d2.saveAs(f2);
  const linhas = (await import("node:fs")).readFileSync(f2, "utf8").trim().split("\n");
  // O piloto A tem 12 voltas (2 sessões sintéticas); as 6 do piloto B não podem aparecer.
  verifica(linhas.length === 13, `o CSV das voltas tem ${linhas.length} linhas (esperado cabeçalho + 12 voltas do piloto A)`);
  verifica(!linhas.some((l) => l.includes("83100") || l.includes("1:23,100")), "o CSV tem voltas do piloto B");
  nota(`descarregado: ${d2.suggestedFilename()} (${linhas.length} linhas)`);
}, { depende: ["registo"] });

/** As curvas que a app mediu nas voltas reais de Sakhir (24/12): as que têm travagem própria. */
const TRAVAGENS = [1, 4, 6, 8, 10, 11, 13, 14];

/** Uma sessão de Sakhir com a telemetria das voltas no Storage, como a app a envia (SINTÉTICA).
 *  `oficiais`: como a app 0.2.2, com os números oficiais das curvas, medidas em todas as voltas
 *  menos a primeira (a de referência). `anulada`: { numero, m }, a volta que o jogo anulou e onde. */
async function sessaoComTelemetria(ctx, simulacoes, { carro = "E2E sintético", oficiais = false, anulada = null } = {}) {
  const { token, user } = await tokenDaSessao(ctx);
  const [s] = await rest(token, "POST", "sessions", {
    jogo: "f1-25", ano_regras: 2025, pista: "pista:3", carro, tipo_sessao: "corrida",
    condicoes: { inicio: "seco", sintetico: true, ...(oficiais ? { curvas: "oficiais" } : {}) },
  });
  const medidas = [];
  const linhas = [];
  for (const [i, opcoes] of simulacoes.entries()) {
    const volta = simular(opcoes);
    const caminho = `laps/${user.id}/${s.id}/${i + 1}.zst`;
    const r = await fetch(`${SB}/storage/v1/object/${caminho}`, {
      method: "POST", headers: { apikey: ANON, Authorization: `Bearer ${token}`, "Content-Type": "application/octet-stream" }, body: ficheiro(volta, { numero: i + 1 }),
    });
    if (!r.ok) throw new Error(`Storage: ${r.status} ${await r.text()}`);
    medidas.push(volta.medidas);
    linhas.push({
      session_id: s.id, numero: i + 1, tempo_ms: volta.tempoMs, valida: anulada?.numero !== i + 1, anulada_m: anulada?.numero === i + 1 ? anulada.m : null,
      ficheiro_storage: caminho, mapa: i > 0 ? null : oficiais ? mapa({ todas: true, inicio: 3 }) : mapa(),
    });
  }
  const voltas = await rest(token, "POST", "laps", linhas);
  if (oficiais && voltas.length > 1) {
    const porNumero = [...voltas].sort((a, b) => a.numero - b.numero);
    await rest(token, "POST", "corner_metrics", porNumero.slice(1).flatMap((v, i) => medidas[i + 1].filter((m) => TRAVAGENS.includes(m.curva)).map((m) => ({ lap_id: v.id, ...m, delta_ms: 0 }))), { Prefer: "return=minimal" });
  }
  return { id: s.id, token, voltas };
}

// Depois de exportar, que conta as voltas do piloto A.
/** A corrida SINTÉTICA de Monza dos testes unitários (`src/lib/equipa-exemplo.json`), enviada como a app. */
async function criarMonza({ token, user }) {
  const x = JSON.parse(readFileSync(new URL("../src/lib/equipa-exemplo.json", import.meta.url), "utf8"));
  const [s] = await rest(token, "POST", "sessions", { ano_regras: 2025, ...x.sessao });
  let setup = x.setup;
  const voltas = await rest(token, "POST", "laps", x.voltas.map(([numero, tempo_ms, s1_ms, s2_ms, s3_ms, combustivel_kg, desgaste_pct, composto]) => {
    setup = { ...setup, ...x.mexidas[numero] };
    return { session_id: s.id, numero, tempo_ms, s1_ms, s2_ms, s3_ms, valida: true, combustivel_kg, desgaste_pct, composto, setup };
  }));
  await rest(token, "POST", "corner_metrics", voltas.flatMap((v) => x.curvas[v.numero].map(([curva, travagem_m, vmin_kmh, aceleracao_m, delta_ms]) =>
    ({ lap_id: v.id, curva, travagem_m, vmin_kmh, aceleracao_m, delta_ms }))), { Prefer: "return=minimal" });
  await rest(token, "POST", "sessao_equipa", { session_id: s.id, resumo: x.equipa }, { Prefer: "return=minimal" });
  // O que a função resumo-sessao escreveria (o piloto só lê esta tabela).
  await rest(process.env.E2E_SERVICE_ROLE_KEY, "POST", "session_summaries", {
    session_id: s.id, user_id: user.id, tipo: "corrida", km: 104.3, incidentes: 4, acidentes_causados: 0, adversarios: 19, terminou: true, eventos: [], ...x.resumo,
  }, { Prefer: "return=minimal" });
  return s.id;
}
await passo("especialistas", "A tua equipa: uma frase medida por especialista, junto do debrief", async () => {
  const id = await criarMonza(await tokenDaSessao(ctxA));
  const cartao = pa.locator("section[aria-labelledby=equipa-titulo]");
  await abrir(pa, `/pt/conta/sessoes/${id}`);
  const texto = (await cartao.innerText()).replace(/\s+/g, " ");
  for (const f of [
    "Melhor volta: a 13, em 1:24,000 (entre 11 voltas válidas com tempo).", "A curva 1 é onde costumas perder mais tempo: 0,170 s por volta face à tua melhor volta", "4 contactos.", "2 penalizações; o motivo não ficou gravado. 1 saída de pista.",
    "Médios: 3,25% de desgaste por volta no pneu mais gasto (só 2 voltas medidas).", "Macios: 5,50%", "1,345 kg de combustível por volta (8 voltas medidas).",
    "Paragem entre as voltas 10 e 11: de médios para macios.", "Chuva prevista a 10 min; não ficou gravado se chegou.",
    "Repartição da travagem: de 55 para 56 na volta 2.", "Dano na asa da frente.",
  ]) verifica(texto.includes(f), `falta no cartão da equipa: ${f}`);
  verifica(!/Sem frase|Viu \d|Livre|960/.test(texto), "o cartão ainda mostra contagens, frases vazias ou a travagem errada");
  verifica(await pa.locator("section[aria-labelledby=equipa-titulo] + section[aria-labelledby=debrief-titulo]").count() === 1, "a equipa não está colada ao debrief");
  verifica(await pa.evaluate(() => {
    const [equipa, voltas] = ["section[aria-labelledby=equipa-titulo]", "[role=region][aria-labelledby=titulo]"].map((s) => document.querySelector(s));
    return Boolean(equipa && voltas && equipa.compareDocumentPosition(voltas) & Node.DOCUMENT_POSITION_FOLLOWING);
  }), "a equipa devia vir logo no topo, antes da tabela das voltas");
  for (const [largura, altura] of [[390, 844], [1280, 900]]) {
    await pa.setViewportSize({ width: largura, height: altura });
    verifica(await pa.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth), `a página alarga a ${largura} px`);
    await captura(pa, `especialistas-${largura}`);
    await cartao.screenshot({ path: path.join(RES, `especialistas-cartao-${largura}.png`) });
  }
  for (const [l, f] of [["br", "2 punições; o motivo não ficou gravado."], ["es", "Parada entre las vueltas 10 y 11: de medios a blandos."], ["en", "Pit stop between laps 10 and 11: from mediums to softs."]]) {
    await abrir(pa, `/${l}/conta/sessoes/${id}`);
    verifica((await cartao.innerText()).replace(/\s+/g, " ").includes(f), `falta em ${l}: ${f}`);
    await cartao.screenshot({ path: path.join(RES, `especialistas-cartao-${l}.png`) });
  }
  // Sessão sem resumo nem consumo, com setup numa volta: quem não tem dados fica numa só linha.
  await abrir(pa, `/pt/conta/sessoes/${sessaoA}`);
  const antiga = (await cartao.innerText()).replace(/\s+/g, " ");
  verifica(/Melhor volta: a 3, em 1:22,455/.test(antiga), "sessão antiga: falta a melhor volta");
  verifica(!/Sem nada a assinalar/.test(antiga), "sessão antiga: com o setup de uma só volta não se sabe se mudou");
  verifica(/Sem dados guardados desta sessão: Spotter, Pneus, .* Setup e Sistemas\./.test(antiga), `sessão antiga: falta a linha sem dados: ${antiga}`);
  await cartao.screenshot({ path: path.join(RES, "especialistas-cartao-antiga.png") });
  // Sessão sem voltas: abre na mesma, sem o cartão.
  const [vazia] = await rest((await tokenDaSessao(ctxA)).token, "POST", "sessions", {
    jogo: "acc", ano_regras: 2025, pista: "pista:1", carro: "E2E sintético", tipo_sessao: "treino", condicoes: { sintetico: true },
  });
  await abrir(pa, `/pt/conta/sessoes/${vazia.id}`);
  verifica(await cartao.count() === 0, "sessão sem voltas: não devia haver cartão da equipa");
  // Sem as sessões deste passo: os seguintes contam as sessões e as voltas de F1 do piloto A.
  await rest((await tokenDaSessao(ctxA)).token, "DELETE", `sessions?id=in.(${id},${vazia.id})`);
}, { depende: ["sessao"] });

await passo("factos-dos-dados", "O que as voltas dizem: a curva onde mais variou, o ritmo no jogo de pneus e uma travagem mal medida", async () => {
  // Corrida SINTÉTICA de 14 voltas com os mesmos pneus: cada volta 60 ms mais lenta do que a
  // anterior, a travagem da curva 8 a mudar 18 m e, na melhor volta (a 2), a da curva 1 medida
  // 105 m mais à frente, ainda antes da curva e com o resto dela igual. É da app 0.2.2 (números
  // oficiais) e a equipa ficou gravada sem nada da meteorologia: sabe-se que não choveu.
  const { token } = await tokenDaSessao(ctxA);
  const [s] = await rest(token, "POST", "sessions", {
    jogo: "f1-25", ano_regras: 2025, pista: "pista:3", carro: "E2E sintético", tipo_sessao: "corrida", condicoes: { inicio: "seco", curvas: "oficiais", sintetico: true },
  });
  const voltas = await rest(token, "POST", "laps", Array.from({ length: 14 }, (_, i) => ({
    session_id: s.id, numero: i + 1, tempo_ms: i === 0 ? 96_000 : 92_000 + i * 60, valida: true, mapa: i === 1 ? mapa() : null,
    combustivel_kg: 1.4, desgaste_pct: 3.1, composto: 17,
  })));
  const medidas = simular().medidas.filter((m) => TRAVAGENS.includes(m.curva));
  await rest(token, "POST", "corner_metrics", voltas.flatMap((v) => medidas.map((m) => ({
    lap_id: v.id, ...m, delta_ms: 0,
    travagem_m: m.travagem_m + (m.curva === 1 ? (v.numero === 2 ? 45 : -60) : (v.numero % 2) * (m.curva === 8 ? 18 : 2)),
  }))), { Prefer: "return=minimal" });
  await rest(token, "POST", "sessao_equipa", {
    session_id: s.id, resumo: { especialistas: [{ id: "spotter", observacoes: 2, ditas: 2, ultima: ["spot.clear"], importante: [] }] },
  }, { Prefer: "return=minimal" });
  const cartao = pa.locator("section[aria-labelledby=equipa-titulo]");
  const noMapa = pa.locator("section[aria-labelledby=mapa-titulo]");
  await abrir(pa, `/pt/conta/sessoes/${s.id}`);
  const texto = (await cartao.innerText()).replace(/\s+/g, " ");
  for (const f of [
    "A curva 8 foi onde mais variaste: o ponto onde travaste ou levantaste o pé mudou uns 18 m de uma volta para a outra (13 voltas medidas).",
    "Com os médios, da volta 2 à 14, cada volta foi em geral 0,060 s mais lenta do que a anterior (13 voltas medidas). Com menos combustível o carro fica mais rápido, por isso os pneus podem ter perdido mais do que isto. O trânsito não se vê aqui.",
  ]) verifica(texto.includes(f), `falta no cartão da equipa: ${f} — ${texto}`);
  const zonas = (await noMapa.locator("svg[role=img]").getAttribute("aria-label")).match(/na volta 2: ([\d, ]+)\./)?.[1];
  verifica(zonas === "4, 8, 10, 11, 13, 14", `travagens desenhadas no mapa: ${zonas} (a da curva 1 não se desenha)`);
  verifica((await noMapa.innerText()).includes("Sem travagem desenhada: Curva 1."), "o mapa não diz que a travagem da curva 1 ficou de fora");
  for (const [largura, altura] of [[390, 844], [1280, 900]]) {
    await pa.setViewportSize({ width: largura, height: altura });
    verifica(await pa.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth), `a página alarga a ${largura} px`);
    await cartao.screenshot({ path: path.join(RES, `factos-cartao-${largura}.png`) });
    await noMapa.screenshot({ path: path.join(RES, `factos-mapa-${largura}.png`) });
  }
  for (const [l, fs] of [
    ["br", ["foi onde você mais variou", "mais lenta que a anterior", "os pneus podem ter perdido mais do que isso", "Sem frenagem desenhada: Curva 1."]],
    ["es", ["fue donde más variaste", "más lenta que la anterior", "los neumáticos pueden haber perdido más que esto", "Sin frenada dibujada: Curva 1."]],
    ["en", ["is where you varied the most", "slower than the one before", "the tyres may have lost more than this", "No braking drawn: Turn 1."]],
  ]) {
    await abrir(pa, `/${l}/conta/sessoes/${s.id}`);
    const tudo = `${await cartao.innerText()} ${await noMapa.innerText()}`.replace(/\s+/g, " ");
    for (const f of fs) verifica(tudo.includes(f), `falta em ${l}: ${f}`);
    await cartao.screenshot({ path: path.join(RES, `factos-cartao-${l}.png`) });
  }
  await rest(token, "DELETE", `sessions?id=eq.${s.id}`);
}, { depende: ["registo"] });

/** A rota da conversa por voz, a fingir (a verdadeira fala com a função `chamada`). `srv` é o que o
 *  servidor sabe; `srv.pedidos` guarda o que o ecrã mandou. Tudo sintético. */
async function rotaConversa(ctx, srv) {
  Object.assign(srv, { pedidos: [], disponivel: { disponivel: true, minutos_restantes: 28, max_s: 600 }, estado: "aberta", resta_s: 600, falas: [], decisoes: [], recusa: null }, srv);
  await ctx.route(/\/debrief\/conversa(\?.*)?$/, async (r) => {
    const q = r.request();
    const responder = (json, status = 200) => r.fulfill({ status, json, headers: { "cache-control": "no-store" } }).catch(() => {});
    // Estas respostas são dadas aqui e não passam pela rede: sem ela, também não há resposta.
    if (srv.semRede) return r.abort("internetdisconnected").catch(() => {});
    if (q.method() === "GET") {
      return new URL(q.url()).searchParams.has("chamada")
        ? responder({ estado: srv.estado, resta_s: srv.resta_s, falas: srv.falas, decisoes: srv.decisoes })
        : responder(srv.disponivel);
    }
    const p = q.postDataJSON();
    srv.pedidos.push(p);
    if (p.acao === "fechar") {
      srv.estado = "terminada";
      return responder({ ok: true });
    }
    if (srv.recusa) return responder(...srv.recusa);
    srv.estado = "aberta";
    return responder({
      ok: true, chamada: CHAMADA, token: `bilhete-sintetico-${srv.pedidos.length}`, conversa: "conv_sintetica", max_s: srv.resta_s,
      participantes: [{ especialista: "performance", voz_id: "voz1" }, { especialista: "pneus", voz_id: "voz2" }, { especialista: "estratega", voz_id: "voz3" }],
    });
  });
  return srv;
}
const CHAMADA = "00000000-0000-4000-8000-0000000000c1";
const DESLIGADA = { disponivel: false, motivo: "desligada", minutos_restantes: 0, max_s: 0 };
await passo("conversa", "Falar com o engenheiro: aviso, conversa, especialista, interromper, escrever, cair, terminar", async () => {
  const sessao = `/pt/conta/sessoes/${sessaoA}`;
  const politica = (r) => r.headers()["content-security-policy"] ?? "";
  const VOZ = "wss://livekit.rtc.elevenlabs.io";
  // A função desligada ou a rota por fazer: nem botão nem frase, e a CSP de sempre.
  const antes = await abrir(pa, sessao);
  verifica(!politica(antes).includes("elevenlabs"), "a página normal da sessão deixa ligar à voz");
  verifica(!/Falar com o engenheiro/.test(await pa.locator("main").innerText()), "o botão aparece sem a função disponível");
  for (const c of ["/pt?falar=1", "/pt/conta/sessoes?falar=1"]) {
    verifica(!politica(await abrir(pa, c)).includes("elevenlabs"), `CSP da voz numa página que não é uma sessão: ${c}`);
  }
  const worklet = await pa.request.get(`${SITE}/vendor/elevenlabs/rawAudioProcessor.js`);
  verifica(worklet.status() === 200 && /javascript/.test(worklet.headers()["content-type"]), "o worklet da voz não é servido pelo site");

  const ctx = await novoContexto();
  await ctx.addCookies(await ctxA.cookies());
  // Conta os pedidos de microfone e guarda os que ficaram abertos.
  await ctx.addInitScript(() => {
    const m = navigator.mediaDevices;
    const pedir = m.getUserMedia.bind(m);
    window.microfones = [];
    m.getUserMedia = async (c) => {
      const s = await pedir(c);
      window.microfones.push(...s.getTracks());
      return s;
    };
  });
  const srv = await rotaConversa(ctx, {});
  const p = await ctx.newPage();
  vigiar(p);
  const painel = p.locator("#debrief-conversa");
  const cartao = p.locator("section[aria-labelledby=debrief-titulo]");
  const fio = async () => (await cartao.locator("ol > li").allInnerTexts()).map((t) => t.replace(/\s+/g, " ").trim());
  const sdk = (e) => p.evaluate((ev) => window.lapsmateConversa.emitir(ev), e);
  const fase = (f) => p.waitForSelector(`#debrief-conversa[data-fase=${f}]`, { timeout: 10_000 }).catch(async () => {
    throw new Error(`a conversa não chegou a "${f}": ${(await cartao.innerText()).replace(/\s+/g, " ").slice(-300)}`);
  });
  const espera = (f, arg) => p.waitForFunction(f, arg, { timeout: 10_000 });
  const comTexto = (t) => cartao.getByText(t, { exact: true }).last().waitFor({ timeout: 10_000 });
  const estados = async (nome) => {
    for (const [w, h] of [[390, 844], [1280, 900]]) {
      await p.setViewportSize({ width: w, height: h });
      verifica(await p.evaluate(() => document.documentElement.scrollWidth <= innerWidth), `${nome}: a página alarga a ${w} px`);
      const baixos = await painel.locator("button, input").evaluateAll((l) => l.filter((b) => b.getBoundingClientRect().height < 44).map((b) => b.textContent));
      verifica(baixos.length === 0, `${nome}: alvos com menos de 44 px a ${w} px: ${baixos}`);
      await painel.scrollIntoViewIfNeeded();
      await p.waitForTimeout(150);
      await cartao.screenshot({ path: path.join(RES, `conversa-${nome}-${w}.png`) });
      await p.screenshot({ path: path.join(RES, `conversa-${nome}-ecra-${w}.png`) });
    }
  };

  // O botão, pelo teclado; a página que abre é outra (carregamento completo), com a CSP da voz.
  await abrir(p, sessao);
  await cartao.getByRole("link", { name: "Falar com o engenheiro" }).focus();
  const [r] = await Promise.all([p.waitForResponse((x) => x.url().includes("falar=1") && x.request().isNavigationRequest()), p.keyboard.press("Enter")]);
  verifica(politica(r).includes(VOZ) && !politica(r).includes("unsafe-eval"), "a página para falar não vem com a CSP da voz");
  await fase("parada");
  const aviso = await painel.innerText();
  for (const t of ["não com uma pessoa", "ElevenLabs passa a tua voz a texto", "até 1 dia", "Anthropic", "não o áudio", "Não digas dados pessoais", "Até 10 min por conversa. Este mês ainda tens 28 min."]) {
    verifica(aviso.includes(t), `falta no aviso: ${t}`);
  }
  verifica(await p.evaluate(() => window.microfones.length) === 0 && srv.pedidos.length === 0, "pediu o microfone ou abriu a conversa antes do aviso aceite");
  verifica(await p.evaluate(() => document.activeElement?.id) === "debrief-conversa", "o foco não foi para o aviso");
  await estados("aviso");
  await painel.getByRole("button", { name: "Prefiro escrever" }).click();
  await p.waitForFunction(() => !location.search);
  verifica(await cartao.getByRole("button", { name: "Começar o debrief" }).evaluate((b) => b === document.activeElement), "Prefiro escrever: o foco não foi para onde se escreve");

  // Começar a falar.
  await cartao.getByRole("link", { name: "Falar com o engenheiro" }).click();
  await fase("parada");
  await painel.getByRole("button", { name: "Começar a falar" }).click();
  await fase("aberta");
  verifica(JSON.stringify(srv.pedidos) === JSON.stringify([{ acao: "ligar", lingua: "pt-PT", aviso: AVISO_CONVERSA }]), `pedido errado: ${JSON.stringify(srv.pedidos)}`);
  await sdk({ tipo: "som", falando: true });
  await sdk({ tipo: "fala", papel: "engenheiro", texto: "Boas. A tua melhor volta foi a três, em um vinte e dois quatro cinco cinco." });
  verifica((await fio()).at(-1).includes("um vinte e dois"), "a fala não apareceu logo");
  srv.falas = [{ papel: "engenheiro", especialista: null, texto: "Boas. A tua melhor volta foi a 3, em 1:22,455." }];
  await comTexto(srv.falas[0].texto);
  verifica((await fio()).length === 1, `a fala ficou repetida: ${await fio()}`);
  verifica(await painel.getByText("A falar: Engenheiro").count() === 1, "não diz que o engenheiro está a falar");
  await sdk({ tipo: "som", falando: false });
  await painel.getByText("A ouvir-te").waitFor();
  await estados("a-ouvir");

  // O piloto fala; responde um especialista, com o nome aceso.
  await sdk({ tipo: "fala", papel: "piloto", texto: "E os pneus, aguentavam?" });
  await painel.getByText("A pensar…").waitFor();
  srv.falas.push({ papel: "piloto", especialista: null, texto: "E os pneus, aguentavam?" });
  await sdk({ tipo: "som", falando: true });
  await sdk({ tipo: "voz", voz_id: "voz2" });
  await sdk({ tipo: "fala", papel: "engenheiro", texto: "<Pneus>Médios: dois vírgula um por cento de desgaste por volta. Dava para mais oito voltas.</Pneus>" });
  srv.falas.push({ papel: "engenheiro", especialista: "pneus", texto: "Médios: 2,1% de desgaste por volta. Dava para mais 8 voltas." });
  srv.decisoes = [{ tipo: "alvo", texto: "Mais 8 voltas com os médios." }];
  await comTexto(srv.falas[2].texto);
  verifica((await fio()).at(-1).startsWith("Pneus "), `a fala não tem o nome do especialista: ${(await fio()).at(-1)}`);
  verifica((await painel.locator("li[data-aceso]").allInnerTexts()).join() === "Pneus", "o nome do especialista não está aceso");
  verifica(await painel.getByText("A falar: Pneus").count() === 1, "não diz quem está a falar");
  await estados("especialista");
  // Num telemóvel, a fala mais nova fica sempre à vista por cima do bloco da conversa.
  await p.setViewportSize({ width: 390, height: 844 });
  await p.evaluate(() => scrollTo(0, document.documentElement.scrollHeight));
  await painel.evaluate((x) => x.scrollIntoView({ block: "end" }));

  // Interromper: volta logo a ouvir, e no fio fica só o que se ouviu.
  await sdk({ tipo: "interrompida" });
  await painel.getByText("A ouvir-te").waitFor();
  await sdk({ tipo: "fala", papel: "piloto", texto: "Espera, e a curva 8?" });
  srv.falas = [...srv.falas.slice(0, 2), { papel: "engenheiro", especialista: "pneus", texto: "Médios: 2,1% de desgaste por volta." }, { papel: "piloto", especialista: null, texto: "Espera, e a curva 8?" }];
  await comTexto("Médios: 2,1% de desgaste por volta.");
  verifica((await fio()).length === 4, `fio errado depois de interromper: ${JSON.stringify(await fio())}`);

  // Escrever a meio e silenciar o microfone, sem sair da conversa.
  await painel.getByRole("textbox", { name: "Escrever ao engenheiro" }).fill("Travo cedo de mais?");
  await p.keyboard.press("Enter");
  verifica((await p.evaluate(() => window.lapsmateConversa.escritas)).join() === "Travo cedo de mais?", "o que se escreve não vai pela conversa");
  verifica((await fio()).at(-1) === "Tu Travo cedo de mais?", "o que se escreve não aparece no fio");
  await p.waitForTimeout(200);
  const [fala, bloco] = [await cartao.locator("ol > li").last().boundingBox(), await painel.boundingBox()];
  verifica(fala.y >= 0 && fala.y + fala.height <= bloco.y, `a última fala ficou tapada: ${JSON.stringify({ fala, bloco })}`);
  srv.falas.push({ papel: "piloto", especialista: null, texto: "Travo cedo de mais?" });
  await painel.getByRole("button", { name: "Silenciar microfone" }).click();
  verifica(await p.evaluate(() => window.lapsmateConversa.mudo), "o microfone não ficou silenciado");
  await painel.getByRole("button", { name: "Ativar microfone" }).click();
  verifica(await p.evaluate(() => !window.lapsmateConversa.mudo), "o microfone não voltou");

  // O último minuto (o tempo certo é o do servidor).
  srv.resta_s = 42;
  await sdk({ tipo: "fala", papel: "engenheiro", texto: "Falta cerca de um minuto para acabarmos." });
  srv.falas.push({ papel: "engenheiro", especialista: null, texto: "Falta cerca de um minuto para acabarmos." });
  await painel.getByText(/^Faltam (4\d|3\d) s$/).waitFor();
  await estados("ultimo-minuto");

  // Cai a rede: pergunta, larga o microfone e volta à mesma conversa.
  srv.resta_s = 300;
  await sdk({ tipo: "fim", motivo: "caiu" });
  await fase("caiu");
  await p.waitForTimeout(300);
  await estados("caiu");
  verifica(await p.evaluate(() => window.lapsmateConversa.fechada), "caiu e a ligação antiga ficou por fechar");
  const n = (await fio()).length;
  await painel.getByRole("button", { name: "Continuar a falar" }).click();
  await fase("aberta");
  verifica(JSON.stringify(srv.pedidos.at(-1)) === JSON.stringify({ acao: "religar", chamada: CHAMADA }), "não voltou à mesma conversa");
  verifica((await fio()).length === n, "perdeu falas ao voltar");

  // O servidor guardou a conversa no debrief (aqui, escrita diretamente na base de dados do teste).
  const { user } = await tokenDaSessao(ctxA);
  await rest(SR, "POST", "debrief_mensagens", srv.falas.map(({ papel, texto }) => ({ session_id: sessaoA, user_id: user.id, papel, texto })), { Prefer: "return=minimal" });

  // Terminar: fecha no servidor, larga o microfone, e o debrief continua por escrito.
  await painel.getByRole("button", { name: "Terminar conversa" }).click();
  await fase("acabada");
  verifica(srv.pedidos.at(-1).acao === "fechar" && await p.evaluate(() => window.lapsmateConversa.fechada), "terminar não fechou a conversa");
  verifica(await p.evaluate(() => window.microfones.length > 0 && window.microfones.every((t) => t.readyState === "ended")), "o microfone ficou aberto");
  verifica((await fio()).length === n && await p.locator("#debrief-texto").isVisible(), "depois de terminar não se pode continuar por escrito no mesmo fio");
  // A página volta a ler o debrief: as mesmas falas, uma vez cada, agora com "Ouvir".
  await cartao.getByRole("button", { name: /^Ouvir/ }).first().waitFor();
  verifica(!p.url().includes("falar"), "depois de terminar, recarregar a página voltava a abrir a conversa");
  verifica((await fio()).length === n && (await fio()).some((x) => x.startsWith("Pneus ")), `falas repetidas ou sem nome depois de terminar: ${JSON.stringify(await fio())}`);
  await estados("acabada");
  await rest(SR, "DELETE", `debrief_mensagens?session_id=eq.${sessaoA}`, undefined, { Prefer: "return=minimal" });

  // Sair a meio fecha sempre. (O Playwright não vê os pedidos de uma página que já está a sair:
  // para recarregar e fechar o separador, dá-se o aviso que o browser dá à página.)
  for (const [como, sair] of [["dentro do site", () => p.locator(`main a[href="/pt/conta/sessoes"]`).first().click()], ["fechar o separador", () => p.evaluate(() => void dispatchEvent(new PageTransitionEvent("pagehide")))]]) {
    await abrir(p, `${sessao}?falar=1`);
    await painel.getByRole("button", { name: "Começar a falar" }).click();
    await fase("aberta");
    const quantos = srv.pedidos.length;
    await sair();
    for (let i = 0; i < 50 && srv.pedidos.length === quantos; i++) await p.waitForTimeout(100);
    verifica(srv.pedidos.at(-1).acao === "fechar" && srv.pedidos.at(-1).chamada === CHAMADA, `sair da página (${como}) não fechou a conversa`);
  }

  // Chegar por dentro do site (o documento não tem a CSP da voz): recarrega-se sozinha.
  await abrir(p, "/pt/conta/sessoes");
  await p.evaluate((u) => window.next.router.push(u), `${sessao}?falar=1`);
  await fase("parada");
  verifica(await espera(() => performance.getEntriesByType("navigation")[0].name.includes("falar=1")), "não recarregou a página para falar");

  // Dois separadores: há uma conversa aberta.
  srv.disponivel = { disponivel: false, motivo: "em_curso", minutos_restantes: 20, max_s: 0, chamada_por_terminar: CHAMADA };
  srv.estado = "aberta";
  await abrir(p, `${sessao}?falar=1`);
  await painel.getByRole("button", { name: "Continuar aqui essa conversa" }).waitFor();
  await estados("em-curso");
  srv.pedidos.length = 0;
  await painel.getByRole("button", { name: "Terminar essa e começar outra" }).click();
  await fase("aberta");
  verifica(srv.pedidos.map((x) => x.acao).join() === "fechar,ligar", `ordem errada: ${srv.pedidos.map((x) => x.acao)}`);
  await painel.getByRole("button", { name: "Terminar conversa" }).click();
  await fase("acabada");

  // Uma recusa do servidor, com a sua frase; e sem minutos não há botão, só o porquê.
  srv.disponivel = { disponivel: true, minutos_restantes: 28, max_s: 600 };
  srv.recusa = [{ ok: false, erro: "teto" }, 429];
  await abrir(p, `${sessao}?falar=1`);
  await painel.getByRole("button", { name: "Começar a falar" }).click();
  await painel.getByText("As conversas por voz esgotaram por agora.").waitFor();
  await estados("recusa");
  srv.disponivel = { disponivel: false, motivo: "limite_piloto", minutos_restantes: 0, max_s: 0 };
  await abrir(p, sessao);
  await cartao.getByText("Já usaste os teus minutos deste mês.").waitFor();
  verifica(await cartao.getByRole("link", { name: "Falar com o engenheiro" }).count() === 0, "sem minutos: o botão não devia aparecer");

  // As outras línguas: nada por traduzir, e sem alargar a página.
  srv.disponivel = { disponivel: true, minutos_restantes: 28, max_s: 600 };
  srv.recusa = null;
  await p.setViewportSize({ width: 390, height: 844 });
  for (const [l, b] of [["br", "Começar a falar"], ["es", "Empezar a hablar"], ["en", "Start talking"]]) {
    await abrir(p, `/${l}/conta/sessoes/${sessaoA}?falar=1`);
    await painel.getByRole("button", { name: b }).click();
    await fase("aberta");
    verifica(await p.evaluate(() => document.documentElement.scrollWidth <= innerWidth), `${l}: a página alarga a 390 px`);
    await cartao.screenshot({ path: path.join(RES, `conversa-${l}-390.png`) });
    verifica(srv.pedidos.at(-1).lingua === { br: "pt-BR", es: "es-ES", en: "en-GB" }[l], `${l}: língua errada no pedido`);
  }
  await ctx.close();

  // Microfone recusado: frase própria, e não se gasta uma tentativa.
  const ctxSem = await novoContexto();
  await ctxSem.addCookies(await ctxA.cookies());
  // O que o browser responde quando o piloto carrega em "Bloquear".
  await ctxSem.addInitScript(() => {
    navigator.mediaDevices.getUserMedia = () => Promise.reject(new DOMException("Permission denied", "NotAllowedError"));
  });
  const semMic = await rotaConversa(ctxSem, {});
  const ps = await ctxSem.newPage();
  vigiar(ps);
  await abrir(ps, `${sessao}?falar=1`);
  await ps.getByRole("button", { name: "Começar a falar" }).click();
  await ps.getByText("Não temos acesso ao teu microfone.").waitFor();
  verifica(semMic.pedidos.length === 0, "microfone recusado e mesmo assim abriu uma conversa");
  await ps.locator("section[aria-labelledby=debrief-titulo]").screenshot({ path: path.join(RES, "conversa-microfone-1280.png") });
  await ctxSem.close();
}, { depende: ["sessao"] });

/** A página da sessão, já com a rota e a voz a fingir: o que os passos do fim da conversa precisam. */
async function paraFalar() {
  const ctx = await novoContexto();
  await ctx.addCookies(await ctxA.cookies());
  const srv = await rotaConversa(ctx, {});
  const p = await ctx.newPage();
  vigiar(p);
  await p.setViewportSize({ width: 390, height: 844 });
  const painel = p.locator("#debrief-conversa");
  const cartao = p.locator("section[aria-labelledby=debrief-titulo]");
  const { user } = await tokenDaSessao(ctxA);
  const x = {
    ctx, srv, p, painel, cartao, sessao: `/pt/conta/sessoes/${sessaoA}`,
    botaoFalar: cartao.getByRole("link", { name: "Falar com o engenheiro" }),
    fio: async () => (await cartao.locator("ol > li").allInnerTexts()).map((y) => y.replace(/\s+/g, " ").replace(/ ?Ouvir$/, "").trim()),
    sdk: (e) => p.evaluate((ev) => window.lapsmateConversa.emitir(ev), e),
    fase: (f, ms = 10_000) => p.waitForSelector(`#debrief-conversa[data-fase=${f}]`, { timeout: ms }).catch(async () => {
      throw new Error(`a conversa não chegou a "${f}": ${p.url()} ${(await cartao.innerText().catch(() => "(sem cartão)")).replace(/\s+/g, " ").slice(-300)}`);
    }),
    /** Abre a conversa, já com `srv.falas` no ecrã. */
    async conversar() {
      await abrir(p, `${x.sessao}?falar=1`);
      await painel.getByRole("button", { name: "Começar a falar" }).click();
      await x.fase("aberta");
      if (srv.falas.length) await cartao.getByText(srv.falas.at(-1).texto, { exact: true }).waitFor({ timeout: 10_000 });
    },
    /** O que o servidor faz ao fechar: as falas passam para o debrief (aqui, escritas na base de dados do teste). */
    guardar: () => rest(SR, "POST", "debrief_mensagens", srv.falas.map(({ papel, texto }) => ({ session_id: sessaoA, user_id: user.id, papel, texto })), { Prefer: "return=minimal" }),
    limpar: () => rest(SR, "DELETE", `debrief_mensagens?session_id=eq.${sessaoA}`, undefined, { Prefer: "return=minimal" }),
    /** O fim da conversa está à vista (e não o topo da página)? */
    async aVista(quando) {
      const r = await p.evaluate(() => {
        const { top, bottom } = document.getElementById("debrief-conversa").getBoundingClientRect();
        return { top: Math.round(top), bottom: Math.round(bottom), altura: innerHeight, scrollY: Math.round(scrollY) };
      });
      verifica(r.scrollY > 0 && r.top >= 0 && r.bottom <= r.altura, `${quando}: o fim da conversa ficou fora do ecrã: ${JSON.stringify(r)}`);
    },
    async fotos(nome) {
      for (const [w, h] of [[1280, 900], [390, 844]]) {
        await p.setViewportSize({ width: w, height: h });
        verifica(await p.evaluate(() => document.documentElement.scrollWidth <= innerWidth), `${nome}: a página alarga a ${w} px`);
        await cartao.screenshot({ path: path.join(RES, `conversa-${nome}-${w}.png`) });
      }
    },
  };
  return x;
}
const FALAS_LONGAS = Array.from({ length: 12 }, (_, i) => (i % 2
  ? { papel: "piloto", especialista: null, texto: `Pergunta sintética número ${i}.` }
  : { papel: "engenheiro", especialista: null, texto: `Resposta sintética número ${i}. ${"Mais uma frase inventada para ocupar espaço. ".repeat(3).trim()}` }));

await passo("conversa-fim", "O fim da conversa: fica à vista, só promete o que ficou guardado, e volta a ver se se pode falar", async () => {
  const x = await paraFalar();
  const { p, srv, painel, cartao, sdk, fase } = x;
  // Pelo botão, pela despedida e sem microfone; com e sem a ajuda do browser a segurar o que se vê (o Safari não a tem).
  for (const [como, acabar, frase] of [
    ["Terminar conversa", () => painel.getByRole("button", { name: "Terminar conversa" }).click(), "A conversa acabou. Ficou aqui escrita e podes continuar por escrito."],
    ["despedida", async () => { srv.estado = "terminada"; await sdk({ tipo: "fim", motivo: "saiu" }); }, "A conversa acabou. Ficou aqui escrita e podes continuar por escrito."],
    ["microfone perdido", () => sdk({ tipo: "microfone" }), "Ficámos sem o teu microfone e a conversa acabou. Está aqui escrita e podes continuar por escrito."],
  ]) {
    for (const ancora of ["auto", "none"]) {
      srv.falas = FALAS_LONGAS;
      await x.conversar();
      await p.addStyleTag({ content: `* { overflow-anchor: ${ancora} !important }` });
      await p.waitForTimeout(200);
      await x.guardar();
      await acabar();
      await fase("acabada");
      await painel.getByText(frase, { exact: true }).waitFor();
      // A página voltou a ler o debrief (os botões de ouvir) e deixou de pedir a conversa.
      await cartao.getByRole("button", { name: /^Ouvir/ }).first().waitFor();
      await p.waitForTimeout(500);
      verifica(!p.url().includes("falar"), `${como}: o endereço ainda pede a conversa`);
      verifica((await x.fio()).length === FALAS_LONGAS.length, `${como}: falas repetidas ou a menos`);
      await x.aVista(`${como} (overflow-anchor: ${ancora})`);
      await x.limpar();
    }
  }

  // Acaba antes de o engenheiro responder: a última frase só chega ao debrief com a transcrição. Até lá
  // vê-se na mesma; depois vem de lá; e só se já não vier é que se diz que se perdeu.
  const jantar = { papel: "piloto", especialista: null, texto: "Pronto, vou jantar." };
  const perdida = painel.getByText("A tua última frase já não ficou guardada: “Pronto, vou jantar.”");
  for (const chega of [true, false]) {
    srv.falas = FALAS_LONGAS.slice(0, 2);
    await x.conversar();
    await sdk({ tipo: "fala", ...jantar });
    await x.guardar();
    await painel.getByRole("button", { name: "Terminar conversa" }).click();
    await fase("acabada");
    await cartao.getByRole("button", { name: /^Ouvir/ }).first().waitFor();
    igual([(await x.fio()).length, (await x.fio()).at(-1), await perdida.count()], [3, "Tu Pronto, vou jantar.", 0], "a última frase, ainda por guardar");
    const relida = p.waitForRequest((r) => r.headers().rsc === "1" && new URL(r.url()).pathname === x.sessao, { timeout: 40_000 });
    if (chega) {
      srv.falas = [jantar];
      await x.guardar();
      srv.falas = [...FALAS_LONGAS.slice(0, 2), jantar];
    }
    srv.estado = "liquidada";
    await relida;
    if (!chega) await perdida.waitFor();
    await p.waitForTimeout(500);
    igual([(await x.fio()).length, (await x.fio()).at(-1) === "Tu Pronto, vou jantar.", await perdida.count()], chega ? [3, true, 0] : [2, false, 1], "a última frase, depois da transcrição");
    if (!chega) await x.fotos("frase-perdida");
    await x.limpar();
  }

  // Ninguém disse nada: não se diz que ficou escrita. E os minutos batem certo um com o outro.
  srv.falas = [];
  srv.disponivel = { disponivel: true, minutos_restantes: 8, max_s: 500 };
  await abrir(p, `${x.sessao}?falar=1`);
  await painel.getByText("Até 8 min por conversa. Este mês ainda tens 8 min.").waitFor();
  await painel.getByRole("button", { name: "Começar a falar" }).click();
  await fase("aberta");
  await painel.getByRole("button", { name: "Terminar conversa" }).click();
  await fase("acabada");
  await painel.getByText("A conversa acabou.", { exact: true }).waitFor();

  // Chegou ao limite nesta conversa: o botão sai, com o porquê.
  srv.disponivel = { disponivel: true, minutos_restantes: 28, max_s: 600 };
  srv.falas = FALAS_LONGAS.slice(0, 2);
  await x.conversar();
  srv.disponivel = { disponivel: false, motivo: "tentativas", minutos_restantes: 20, max_s: 0 };
  await painel.getByRole("button", { name: "Terminar conversa" }).click();
  await fase("acabada");
  const porque = "Abriste muitas conversas seguidas. Tenta mais tarde ou continua por escrito.";
  await cartao.getByText(porque).waitFor();
  verifica(await x.botaoFalar.count() === 0, "chegou ao limite e o botão continua a prometer outra conversa");
  await p.waitForFunction(() => !location.search);
  // E quem carregou nele noutro separador vê o porquê no lugar da conversa, com o foco lá.
  await x.guardar();
  await abrir(p, `${x.sessao}?falar=1#debrief-conversa`);
  await painel.getByText(porque).waitFor();
  verifica(await painel.evaluate((e) => e === document.activeElement && e.getAttribute("role") === "alert"), "o porquê não ficou com o foco");
  verifica(await cartao.getByText(porque).count() === 1 && !p.url().includes("falar"), "o porquê aparece duas vezes, ou o endereço ainda pede a conversa");
  await x.aVista("sem poder falar");
  await x.fotos("recusada");
  await x.limpar();
  // Desligada: nada de novo à vista, nem com o endereço escrito à mão.
  srv.disponivel = DESLIGADA;
  await abrir(p, `${x.sessao}?falar=1`);
  await p.waitForFunction(() => !location.search);
  verifica(await painel.count() === 0 && !/conversa/i.test(await cartao.innerText()), "desligada: aparece alguma coisa da conversa por voz");

  // Sem nenhuma volta com tempo, ou sem voltas, não há de que falar: nem se oferece.
  srv.disponivel = { disponivel: true, minutos_restantes: 28, max_s: 600 };
  const { token } = await tokenDaSessao(ctxA);
  const vazias = [];
  for (const tempos of [[], [null, null]]) {
    const [s] = await rest(token, "POST", "sessions", { jogo: "f1-25", ano_regras: 2025, pista: "pista:11", carro: "E2E sintético", tipo_sessao: "treino", condicoes: { sintetico: true } });
    vazias.push(s.id);
    if (tempos.length) await rest(token, "POST", "laps", tempos.map((tempo_ms, i) => ({ session_id: s.id, numero: i + 1, tempo_ms, valida: true })), { Prefer: "return=minimal" });
    await abrir(p, `/pt/conta/sessoes/${s.id}`);
    verifica(await cartao.count() === 1 && await x.botaoFalar.count() === 0, `sessão com ${tempos.length} voltas sem tempo: o botão não devia aparecer`);
  }
  await abrir(p, x.sessao);
  await x.botaoFalar.waitFor();
  await rest(token, "DELETE", `sessions?id=in.(${vazias})`);
  await x.ctx.close();
}, { depende: ["sessao", "equipa"] });

await passo("conversa-sem-rede", "Sem rede: o ecrã diz, a conversa não se perde e a página não se troca pela de erro do browser", async () => {
  const x = await paraFalar();
  const { p, srv, painel, cartao, sdk, fase, ctx } = x;
  const rede = async (ha) => {
    srv.semRede = !ha;
    await ctx.setOffline(!ha);
  };
  const porGuardar = "Sem ligação: a conversa ainda não ficou guardada. Continuamos a tentar. Não feches esta página.";
  srv.falas = FALAS_LONGAS;
  await x.conversar();
  await sdk({ tipo: "som", falando: true });
  await sdk({ tipo: "som", falando: false });
  await painel.getByText("A ouvir-te").waitFor();

  // Falha por instantes: diz-se logo e, se voltar, segue.
  await sdk({ tipo: "rede", ha: false });
  await painel.getByText("Sem rede, a tentar voltar").first().waitFor({ timeout: 2000 });
  verifica(await painel.getByText("A ouvir-te").count() === 0, "sem rede e continua a dizer que ouve");
  verifica(await painel.getByRole("button", { name: "Enviar" }).isDisabled(), "sem rede e deixa enviar para ninguém");
  await x.fotos("sem-rede");
  await sdk({ tipo: "rede", ha: true });
  await painel.getByText("A ouvir-te").waitFor();

  // Não volta: ao fim de uns 15 s larga o microfone e pergunta.
  await painel.getByRole("textbox").fill("Outra ideia a meio, por enviar");
  await rede(false);
  await sdk({ tipo: "rede", ha: false });
  await fase("caiu", 20_000);
  verifica(await p.evaluate(() => window.lapsmateConversa.fechada), "desistiu e deixou a ligação aberta");

  // "Continuar por escrito" ainda sem rede: fica tudo no ecrã, e diz-se que falta guardar.
  const falas = await x.fio();
  await painel.getByRole("button", { name: "Continuar por escrito" }).click();
  await fase("acabada");
  await painel.getByText(porGuardar).waitFor();
  await p.waitForTimeout(6000);
  verifica(p.url().startsWith(SITE) && JSON.stringify(await x.fio()) === JSON.stringify(falas), `sem rede perdeu-se a conversa: ${p.url()}`);
  verifica(await p.locator("#debrief-texto").inputValue() === "Outra ideia a meio, por enviar", "o que estava por enviar não passou para a caixa do debrief");
  verifica(await cartao.getByRole("button", { name: "Enviar", exact: true }).isDisabled() && await x.botaoFalar.count() === 0, "sem rede deixa enviar ou abrir outra conversa");
  await x.fotos("por-guardar");
  // Voltou a rede: guarda sozinha, e o que se estava a escrever continua na caixa.
  await x.guardar();
  await rede(true);
  await painel.getByText("Ficou aqui escrita e podes continuar por escrito.").waitFor({ timeout: 25_000 });
  await cartao.getByRole("button", { name: /^Ouvir/ }).first().waitFor();
  verifica(srv.pedidos.at(-1).acao === "fechar", `voltou a rede e a conversa não ficou fechada: ${JSON.stringify(srv.pedidos)}`);
  await p.waitForFunction(() => !location.search);
  verifica(JSON.stringify(await x.fio()) === JSON.stringify(falas) && await p.locator("#debrief-texto").inputValue() === "Outra ideia a meio, por enviar", "voltou a rede e perdeu-se alguma coisa");
  verifica(await cartao.getByRole("button", { name: "Enviar", exact: true }).isEnabled(), "voltou a rede e não deixa enviar");
  await x.limpar();

  // "Terminar conversa" sem rede: o mesmo.
  await x.conversar();
  await rede(false);
  await painel.getByRole("button", { name: "Terminar conversa" }).click();
  await painel.getByText(porGuardar).waitFor();
  await p.waitForTimeout(6000);
  verifica(p.url().startsWith(SITE) && JSON.stringify(await x.fio()) === JSON.stringify(falas), `terminar sem rede perdeu a conversa: ${p.url()}`);
  await rede(true);
  await painel.getByText("Ficou aqui escrita e podes continuar por escrito.").waitFor({ timeout: 25_000 });
  await ctx.close();
}, { depende: ["sessao", "equipa"] });

await passo("conversa-rascunho", "Da escrita para a voz e de volta: o que se estava a escrever não se perde", async () => {
  const x = await paraFalar();
  const { p, srv, painel, fase } = x;
  const caixa = p.locator("#debrief-texto");
  srv.falas = FALAS_LONGAS.slice(0, 2);
  await x.guardar();
  await abrir(p, x.sessao);
  const frase = "Senti a traseira solta na curva 8 e travei tarde na 1.";
  await caixa.fill(frase);
  await x.botaoFalar.click();
  await fase("parada");
  await painel.getByRole("button", { name: "Prefiro escrever" }).click();
  verifica(await caixa.inputValue() === frase, `Prefiro escrever: a caixa voltou com "${await caixa.inputValue()}"`);
  verifica(await caixa.evaluate((c) => c === document.activeElement), "Prefiro escrever: o foco não foi para a caixa");
  await p.waitForFunction(() => !location.search);
  await p.waitForTimeout(500);
  verifica(await caixa.evaluate((c) => { const { top, bottom } = c.getBoundingClientRect(); return scrollY > 0 && top >= 0 && bottom <= innerHeight; }), "Prefiro escrever: a página saltou e a caixa ficou fora do ecrã");
  verifica(await caixa.inputValue() === frase, "Prefiro escrever: a caixa perdeu o texto ao limpar o endereço");

  await x.botaoFalar.click();
  await fase("parada");
  await painel.getByRole("button", { name: "Começar a falar" }).click();
  await fase("aberta");
  await painel.getByRole("textbox").fill("E outra ideia a meio");
  await painel.getByRole("button", { name: "Terminar conversa" }).click();
  await fase("acabada");
  await p.waitForFunction(() => !location.search);
  verifica(await caixa.inputValue() === `${frase}\nE outra ideia a meio`, `depois da conversa a caixa tem "${await caixa.inputValue()}"`);
  // Já está na caixa: não volta a aparecer noutra altura, nem noutra sessão.
  verifica(await p.evaluate(() => Object.keys(sessionStorage).filter((k) => k.includes("rascunho")).length) === 0, "o rascunho ficou guardado depois de voltar para a caixa");
  await x.limpar();
  await x.ctx.close();
}, { depende: ["sessao", "equipa"] });

await passo("avancado", "Modo avançado da sessão: gráficos, engenheiro, comparar com uma volta aberta", async () => {
  // Volta 1: a melhor. Volta 2: trava 14 m mais cedo na curva 8 e sai mais devagar.
  const minha = await sessaoComTelemetria(ctxA, [{}, { mexer: { 8: { antes: 14, kmh: -4, tarde: 16 } } }]);
  const outra = await sessaoComTelemetria(ctxB, [{ motor: 1.02 }]);
  await rest(outra.token, "PATCH", `laps?id=eq.${outra.voltas[0].id}`, { partilhada: true });
  const url = `/pt/conta/sessoes/${minha.id}`;
  const dados = `${SITE}${url}/avancado`;
  const engenheiro = pa.locator("section[aria-labelledby=avancado-engenheiro]");

  await abrir(pa, url);
  verifica(await engenheiro.count() === 0, "o modo simples já traz o avançado");
  // O ficheiro do modo avançado não chega (rede, ou versão nova do site): a sessão continua à
  // vista, com o mapa da pista, e tentar outra vez abre-o. A página já tem os outros todos.
  const ficheiros = "**/_next/static/chunks/**";
  await pa.route(ficheiros, (r) => r.abort());
  await pa.getByRole("button", { name: "Avançado", exact: true }).click();
  const outraVez = pa.getByRole("button", { name: "Tentar outra vez" });
  await outraVez.waitFor({ timeout: 10_000 });
  verifica(await pa.getByRole("heading", { name: "Mapa da pista", exact: true }).isVisible(), "sem o modo avançado perdeu-se a página simples");
  await captura(pa, "sessao-avancado-falhou");
  await pa.unroute(ficheiros);
  await outraVez.click();
  await engenheiro.getByText(/^Curva 8: travas 1\d\sm mais cedo/).waitFor({ timeout: 20_000 });
  await captura(pa, "sessao-avancado");
  await engenheiro.getByRole("button", { name: /Curva 8/ }).click();
  verifica(await pa.getByRole("button", { name: "Volta toda" }).count() === 2, "a frase não amplia a curva nos gráficos");
  await pa.keyboard.press("Escape");
  await pa.getByRole("button", { name: "Ampliar aqui" }).waitFor({ timeout: 5_000 });

  const com = pa.locator("section[aria-labelledby=avancado-comparar] select").nth(1);
  await com.selectOption(`o:${outra.voltas[0].id}`);
  await engenheiro.getByText(PILOTO_B.nome_publico).first().waitFor({ timeout: 20_000 });
  await captura(pa, "sessao-avancado-volta-aberta");

  // Pedidos a mais: os gráficos ficam, com o aviso, e a comparação abre sozinha.
  let pedidos = 0;
  await pa.route("**/avancado?a=*", (r) => (pedidos++ ? r.continue() : r.fulfill({ status: 429, headers: { "Retry-After": "1" }, json: { erro: "limite" } })));
  await com.selectOption("");
  await pa.getByText("Demasiados pedidos seguidos").waitFor({ timeout: 5_000 });
  verifica(await pa.locator("#avancado-graficos").isVisible(), "com pedidos a mais desapareceram os gráficos");
  await engenheiro.getByText("Escolhe com quem comparar").waitFor({ timeout: 10_000 });
  verifica(pedidos === 2, `pedidos: ${pedidos} (esperados 2)`);
  await pa.unroute("**/avancado?a=*");

  // A leitura em cima dos gráficos tem sempre a mesma altura: ao andar com o cursor nada salta.
  await pa.setViewportSize({ width: 1024, height: 900 });
  await com.selectOption(`s:${minha.voltas[0].id}`);
  await engenheiro.getByText(/^Curva 8/).waitFor({ timeout: 10_000 });
  await pa.getByRole("slider").focus();
  const sitios = new Set();
  for (let i = 0; i < 60; i++) {
    await pa.keyboard.press("Shift+ArrowRight");
    await pa.waitForTimeout(20);
    sitios.add(await pa.getByRole("slider").evaluate((e) => Math.round(e.getBoundingClientRect().top + scrollY)));
  }
  verifica(sitios.size === 1, `os gráficos saltam ao andar com o cursor: ${[...sitios]}`);

  await pa.setViewportSize({ width: 390, height: 844 });
  await pa.reload({ waitUntil: "networkidle" });
  verifica(await engenheiro.isVisible(), "ao recarregar perdeu-se o modo avançado");
  const [conteudo, ecra] = await pa.evaluate(() => [document.documentElement.scrollWidth, innerWidth]);
  verifica(conteudo <= ecra, `a página anda para o lado a 390 px (${conteudo} > ${ecra})`);
  await captura(pa, "sessao-avancado-390");
  await pa.setViewportSize({ width: 1280, height: 900 });
  await pa.getByRole("button", { name: "Simples", exact: true }).click();

  // Só o dono, com sessão iniciada e com ids a sério.
  const estado = async (ctx, u) => (await ctx.request.get(u)).status();
  verifica(await estado(ctxA, dados) === 200, "o dono não lê os dados");
  verifica(await estado(ctxB, dados) === 404, "outro piloto não devia ler esta sessão");
  verifica(await estado(ctxA, `${dados}?a=${minha.voltas[0].id}&b=m:${outra.voltas[0].id}`) === 404, "a volta de outro piloto passou por minha");
  verifica(await estado(ctxA, `${dados}?a=x`) === 400, "id inventado aceite");
  const anonimo = await browser.newContext({ ignoreHTTPSErrors: true });
  verifica(await estado(anonimo, dados) === 401, "sem sessão não devia haver dados");
  await anonimo.close();
}, { depende: ["registo", "registo-b"] });

await passo("avancado-oficiais", "Modo avançado com os números oficiais das curvas (sessão da app 0.2.2)", async () => {
  // Volta 3: anulada na curva 12, que se faz a fundo e por isso só o mapa a tem.
  const s = await sessaoComTelemetria(ctxA, [{}, { mexer: { 8: { antes: 14, kmh: -4, tarde: 16 } } }, { motor: 0.99 }], { carro: "f1", oficiais: true, anulada: { numero: 3, m: 3700 } });
  const f1 = await sessaoComTelemetria(ctxA, [{ motor: 1.01 }], { carro: "f1", oficiais: true });
  const f2 = await sessaoComTelemetria(ctxA, [{ motor: 1.01 }], { carro: "f2", oficiais: true });
  await abrir(pa, `/pt/conta/sessoes/${s.id}`);
  verifica((await pa.locator("h1").innerText()).includes("F1 2026"), "o título não diz a categoria do carro");
  verifica(await pa.getByText("Anulada na curva 12", { exact: true }).isVisible(), "a tabela das voltas não diz onde foi anulada");
  await pa.getByRole("button", { name: "Avançado", exact: true }).click();
  const engenheiro = pa.locator("section[aria-labelledby=avancado-engenheiro]");
  await engenheiro.getByText(/^Curva 8: travas 1\d\sm mais cedo/).waitFor({ timeout: 20_000 });
  const curvas = pa.locator("section[aria-labelledby=avancado-curvas]");
  await curvas.getByRole("button", { name: "Ordem na pista" }).click();
  const numeros = await curvas.locator("tbody th").allInnerTexts();
  verifica(numeros.map((x) => x.trim()).join(",") === "1,2,3,4,5,6,7,8,9,10,11,12,13,14,15", `faltam curvas do circuito: ${numeros}`);
  verifica(await pa.getByRole("link", { name: "posições das curvas (ODbL)" }).filter({ visible: true }).count() === 1, "falta a atribuição das posições das curvas");
  await pa.setViewportSize({ width: 1440, height: 900 });
  await captura(pa, "sessao-avancado-oficiais");

  // Só o mesmo carro: a outra sessão de F1 aparece, a de F2 não (nem pedida à mão).
  const comparar = pa.locator("section[aria-labelledby=avancado-comparar]");
  verifica(await comparar.getByText("mesma categoria (F1 2026)").isVisible(), "não diz com que carro se compara");
  verifica(await comparar.locator(`option[value="m:${f1.voltas[0].id}"]`).count() === 1, "falta a minha outra sessão de F1");
  verifica(await comparar.locator(`option[value="m:${f2.voltas[0].id}"]`).count() === 0, "uma volta de F2 aparece para comparar com F1");
  const dados = `${SITE}/pt/conta/sessoes/${s.id}/avancado?a=${s.voltas[1].id}&b=m:`;
  verifica((await ctxA.request.get(dados + f1.voltas[0].id)).status() === 200, "não abre a minha outra volta de F1");
  verifica((await ctxA.request.get(dados + f2.voltas[0].id)).status() === 404, "comparou F1 com F2");
  const aviso = async (id) => (await (await ctxA.request.get(dados + id)).json()).par.avisos.join(" ");
  verifica((await aviso(f1.voltas[0].id)).includes("As duas voltas são de F1 2026"), "não diz a categoria das duas voltas");

  await comparar.locator("select").first().selectOption(s.voltas[2].id);
  await engenheiro.getByText("Anulada na curva 12.").waitFor({ timeout: 20_000 });
  await pa.setViewportSize({ width: 390, height: 844 });
  // Em telemóvel o detalhe da curva abre por baixo, com os metros sem ir a fundo de que as frases falam.
  await curvas.locator("tbody button[aria-expanded]").nth(7).click();
  verifica(await curvas.locator("dt", { hasText: "Sem ir a fundo antes (m)" }).isVisible(), "a tabela das curvas não mostra os metros sem ir a fundo");
  const [conteudo, ecra] = await pa.evaluate(() => [document.documentElement.scrollWidth, innerWidth]);
  verifica(conteudo <= ecra, `a página anda para o lado a 390 px (${conteudo} > ${ecra})`);
  await captura(pa, "sessao-avancado-oficiais-390");
  await pa.setViewportSize({ width: 1280, height: 900 });

  // Uma sessão da app 0.2.1: ficou "f1" mesmo que fosse de F2. Compara-se, mas sem afirmar a categoria.
  const antiga = await sessaoComTelemetria(ctxA, [{ motor: 1.03 }], { carro: "f1" });
  const semCerteza = "nas sessões mais antigas, nem a categoria";
  verifica((await aviso(antiga.voltas[0].id)).includes(semCerteza), "afirma a categoria de uma sessão antiga");
  await pa.reload({ waitUntil: "networkidle" });
  await comparar.locator(`option[value="m:${antiga.voltas[0].id}"]`).waitFor({ state: "attached", timeout: 20_000 });
  verifica(await comparar.getByText(semCerteza).isVisible(), "não avisa que o carro pode ser outro");
  verifica(await comparar.getByText("mesma categoria (F1 2026)").count() === 0, "afirma a categoria com sessões antigas na lista");
  // É a mais rápida: leva "a tua melhor", mas a que abre sozinha é a da categoria confirmada.
  const melhores = await comparar.locator("option", { hasText: "a tua melhor" }).evaluateAll((l) => l.map((x) => x.value));
  verifica(melhores.join() === `m:${antiga.voltas[0].id}`, `"a tua melhor" na volta errada: ${melhores}`);
  const arranque = await (await ctxA.request.get(`${SITE}/pt/conta/sessoes/${f1.id}/avancado`)).json();
  verifica(arranque.par.b?.ref.id === s.voltas[0].id, "não abriu com a melhor da mesma categoria");
  await captura(pa, "sessao-avancado-categoria-por-confirmar");
  await pa.getByRole("button", { name: "Simples", exact: true }).click();
  await abrir(pa, `/pt/conta/sessoes/${antiga.id}`);
  const titulo = await pa.locator("h1").innerText();
  verifica(titulo.includes("Sakhir") && !titulo.includes("F1 2026"), `o título de uma sessão antiga diz a categoria: ${titulo}`);
  await abrir(pa, "/pt/conta/sessoes");
  const linha = (id) => pa.locator("tr", { has: pa.locator(`a[href="/pt/conta/sessoes/${id}"]`) }).innerText();
  verifica((await linha(s.id)).includes("F1 2026"), "a lista não diz a categoria do carro");
  verifica(!(await linha(antiga.id)).includes("F1 2026"), "a lista diz F1 2026 numa sessão antiga");
}, { depende: ["registo"] });

await passo("categoria", "Tabelas: F1 2026 só com a categoria confirmada em todas as sessões", async () => {
  // O piloto A tem sessões de F1 em Sakhir da app 0.2.2 e uma antiga (do passo anterior), a mais rápida.
  const { token } = await tokenDaSessao(ctxA);
  const antigas = (await rest(token, "GET", "sessions?select=id,condicoes&carro=eq.f1")).filter((s) => s.condicoes.curvas !== "oficiais" && s.condicoes.sintetico);
  verifica(antigas.length === 1, `sessões antigas de F1: ${antigas.length} (esperada 1)`);
  await sessaoComTelemetria(ctxB, [{ motor: 1.02 }], { carro: "f1", oficiais: true });
  const [{ team_id: team }] = await rest(token, "GET", "team_members?select=team_id&limit=1");
  for (const ctx of [ctxA, ctxB]) await rest((await tokenDaSessao(ctx)).token, "POST", "rpc/duelo_mudar_partilha", { team, partilhar: true });
  const paginas = ["progresso", "desafios", "estilo", "equipa", "equipa/duelo"];
  const confere = async (diz, naoDiz, nome) => {
    for (const p of paginas) {
      await abrir(pa, `/pt/conta/${p}`);
      const texto = await pa.locator("main").innerText();
      verifica(texto.includes("F2") || p.startsWith("equipa"), `${p}: não separa os carros`);
      verifica(texto.includes(diz) && !texto.includes(naoDiz), `${p}: devia dizer "${diz}" e nunca "${naoDiz}"`);
      await captura(pa, `categoria-${nome}-${p.replace("/", "-")}`);
    }
    // As voltas em CSV dizem-no volta a volta: a antiga por confirmar, as outras não.
    const r = await ctxA.request.post(`${SITE}/pt/conta/exportar/ficheiro`, { form: { formato: "csv", parte: "voltas", pagina: "0" }, headers: { Origin: SITE } });
    const linhas = (await r.text()).split("\r\n").filter((l) => l.includes(",f1,"));
    const porConfirmar = linhas.filter((l) => l.endsWith(",Categoria por confirmar"));
    verifica(linhas.filter((l) => l.endsWith(",F1 2026")).length === 4, `CSV: ${linhas.length} voltas de F1, ${porConfirmar.length} por confirmar`);
    verifica(porConfirmar.every((l) => l.startsWith(antigas[0].id)) && porConfirmar.length === (nome === "antiga" ? 1 : 0), "CSV: nome errado na volta antiga");
  };
  await confere("Categoria por confirmar", "F1 2026", "antiga");
  await rest(token, "DELETE", `sessions?id=eq.${antigas[0].id}`);
  await confere("F1 2026", "Categoria por confirmar", "confirmada");
}, { depende: ["registo", "registo-b", "equipa", "avancado-oficiais"] });

/** O interruptor dos dados dos outros carros (nasce desligado); o do Super Admin prova-se no passo dele. */
const ligarConcorrentes = (sim) => rest(process.env.E2E_SERVICE_ROLE_KEY, "PATCH", "extras_config?id=eq.true", { concorrentes: sim });

/** Uma corrida SINTÉTICA de 5 voltas com os extras como a app 0.2.3 os envia: motor, caixa, pneus,
 *  travões e bateria, o traçado de dois rivais na volta 2 e o quadro. A volta 4 só tem a linha do
 *  carro e trocou de pneus a meio, e a 5 não tem extras. */
async function sessaoComExtras(ctx) {
  const opcoes = [{}, { mexer: { 8: { antes: 14, kmh: -4, tarde: 16 } } }, { motor: 1.004 }, { motor: 1.008 }, { motor: 1.012 }];
  const s = await sessaoComTelemetria(ctx, opcoes);
  const { user } = await tokenDaSessao(ctx);
  const enviar = async (caminho, corpo) => {
    const r = await fetch(`${SB}/storage/v1/object/telemetria/${caminho}`, {
      method: "POST", headers: { apikey: ANON, Authorization: `Bearer ${s.token}`, "Content-Type": "application/zstd", "x-upsert": "false" }, body: corpo,
    });
    return { ok: r.ok, texto: `${r.status} ${await r.text()}` };
  };
  const rivais = [
    { carro: 2, volta: 2, papeis: 1 | 4, estado: 0, de: simular({ motor: 1.006, mexer: { 8: { antes: -9, kmh: 3 }, 1: { antes: 3 } } }) },
    { carro: 1, volta: 2, papeis: 2, estado: 0, de: simular({ motor: 0.994, mexer: { 4: { antes: 11, kmh: -3 } } }) },
  ];
  const voltas = opcoes.map((o, i) => (i === 1 ? seguraMudanca(simular(o)) : simular(o)));
  for (const n of [1, 2, 3]) {
    const r = await enviar(`${user.id}/${s.id}/${n}.zst`, ficheiroExtras(voltas[n - 1], { numero: n, calor: n * 2, rivais: n === 2 ? rivais : [] }));
    verifica(r.ok, `Storage dos extras: ${r.texto}`);
  }
  await rest(s.token, "POST", "lap_extras?on_conflict=session_id,numero", [1, 2, 3, 4].map((n) => (
    { session_id: s.id, numero: n, carro: linhaDoCarro(voltas[n - 1], { numero: n, calor: n * 2, dano: n > 1 ? 12 : 0, trocou: n === 4 }) })), { Prefer: "resolution=ignore-duplicates,return=minimal" });
  const corpo = { session_id: s.id, dados: quadro({ meus: voltas.map((v) => v.tempoMs) }) };
  return { ...s, user, enviarQuadro: (extra = {}) => fetch(`${SB}/rest/v1/sessao_concorrentes?on_conflict=session_id`, {
    method: "POST", body: JSON.stringify({ ...corpo, ...extra }),
    headers: { apikey: ANON, Authorization: `Bearer ${s.token}`, "Content-Type": "application/json", Prefer: "resolution=merge-duplicates,return=minimal" },
  }).then((r) => r.status) };
}

const A_CHEGAR = "Os dados do carro desta sessão podem ainda estar a chegar do teu PC";

await passo("aceitar-extras", "Texto de privacidade novo: até o piloto o aceitar, os extras ficam no PC; ao aceitar, entram logo", async () => {
  const SERVICO = process.env.E2E_SERVICE_ROLE_KEY;
  const s = await sessaoComTelemetria(ctxA, [{}, { motor: 1.01 }]);
  const { user } = await tokenDaSessao(ctxA);
  const volta = simular({});
  // Os três pedidos da app 0.2.3, com o token que ela já tinha antes de o texto mudar.
  const pedir = async (caminho, tipo, prefer, body) => {
    const r = await fetch(`${SB}/${caminho}`, { method: "POST", body, headers: { apikey: ANON, Authorization: `Bearer ${s.token}`, "Content-Type": tipo, Prefer: prefer } });
    return `${r.status} ${await r.text()}`;
  };
  const extras = async (n) => [
    await pedir(`storage/v1/object/telemetria/${user.id}/${s.id}/${n}.zst`, "application/zstd", "", ficheiroExtras(volta, { numero: n, calor: 1, rivais: [] })),
    await pedir("rest/v1/lap_extras?on_conflict=session_id,numero", "application/json", "resolution=ignore-duplicates,return=minimal",
      JSON.stringify({ session_id: s.id, numero: n, carro: linhaDoCarro(volta, { numero: n, calor: 1 }) })),
    await pedir("rest/v1/sessao_concorrentes?on_conflict=session_id", "application/json", "resolution=merge-duplicates,return=minimal",
      JSON.stringify({ session_id: s.id, dados: quadro({ meus: [volta.tempoMs] }) })),
  ];
  const codigos = (r) => r.map((x) => x.slice(0, 3)).join(" ");

  // Quem aceitou só o texto anterior. Os outros carros estão desligados, como em produção: mesmo
  // assim o quadro leva "mais tarde" (429) e não a recusa definitiva (403).
  await ligarConcorrentes(false);
  await rest(SERVICO, "PATCH", `profiles?id=eq.${user.id}`, { termos_versao: "2026-12-22" });
  const antes = await extras(1);
  nota(`por aceitar: ${antes.join(" | ")}`);
  verifica(codigos(antes) === "500 429 429", `por aceitar, a app tem de guardar para mais tarde: ${antes.join(" | ")}`);
  verifica(antes[0].includes("PT429") && antes.slice(1).every((x) => x.includes("limite_envio")), `respostas: ${antes.join(" | ")}`);
  // As voltas normais não esperam por nada (as de cima já entraram; mais uma, agora).
  await rest(s.token, "POST", "laps", { session_id: s.id, numero: 3, tempo_ms: volta.tempoMs, valida: true });

  // O site pede para aceitar antes de abrir a sessão, e diz numa frase o que mudou.
  for (const [l, frase] of [["en", "What changed: "], ["es", "Qué ha cambiado: "], ["br", "O que mudou: "], ["pt", "O que mudou: "]]) {
    await abrir(pa, `/${l}/conta/sessoes/${s.id}`);
    verifica(new URL(pa.url()).pathname === `/${l}/aceitar-termos`, `${l}: não pediu para aceitar: ${pa.url()}`);
    verifica((await pa.locator("main").innerText()).includes(frase), `${l}: não diz o que mudou`);
  }
  await captura(pa, "aceitar-o-que-mudou");
  await pa.setViewportSize({ width: 390, height: 844 });
  await captura(pa, "aceitar-o-que-mudou-390");
  await pa.setViewportSize({ width: 1280, height: 800 });
  // Numa página aberta antes de o texto mudar, aceitar não conta: mostra-se o novo.
  for (const versao of [null, "2026-12-22"]) {
    await abrir(pa, `/pt/conta/sessoes/${s.id}`);
    await comPaginaAntiga(pa, versao);
    await pa.check("input[name=aceito]");
    const resposta = pa.waitForResponse((r) => r.request().method() === "POST" && new URL(r.url()).pathname === "/pt/aceitar-termos");
    await pa.click("main form button[type=submit]");
    await resposta;
    await pa.waitForLoadState("networkidle");
    const [perfil] = await rest(s.token, "GET", `profiles?id=eq.${user.id}&select=termos_versao`);
    verifica(perfil.termos_versao === "2026-12-22", `página com a versão ${versao}: ficou aceite ${perfil.termos_versao}`);
    verifica(new URL(pa.url()).pathname === "/pt/aceitar-termos" && (await pa.locator("main").innerText()).includes("O que mudou: "),
      `página com a versão ${versao}: não voltou ao texto novo: ${pa.url()}`);
  }
  await abrir(pa, `/pt/conta/sessoes/${s.id}`);
  await pa.check("input[name=aceito]");
  await pa.click("main form button[type=submit]");
  await pa.waitForURL((u) => u.pathname === `/pt/conta/sessoes/${s.id}`);
  await pa.waitForLoadState("networkidle");

  // A sessão abre antes de os dados do carro chegarem: não se diz que não existem.
  const equipa = pa.locator("section[aria-labelledby=equipa-titulo]");
  verifica((await equipa.innerText()).includes(A_CHEGAR), `a equipa não diz que podem estar a chegar: ${(await equipa.innerText()).slice(-400)}`);
  if (await pa.locator("section[aria-labelledby=avancado-engenheiro]").count() === 0) await pa.getByRole("button", { name: "Avançado", exact: true }).click();
  await pa.locator("section[aria-labelledby=avancado-engenheiro]").waitFor({ timeout: 20_000 });
  verifica(await pa.getByText(A_CHEGAR).count() === 2, "o modo avançado não diz que podem estar a chegar");
  verifica(await pa.getByText("Esta sessão não tem por volta").count() === 0, "o modo avançado diz que a sessão não tem os dados do carro");
  await captura(pa, "extras-a-chegar");

  // A app, sem reabrir nem renovar o token: o pedido seguinte já entra (o quadro continua desligado).
  const depois = await extras(1);
  nota(`depois de aceitar: ${depois.join(" | ")}`);
  verifica(codigos(depois) === "200 201 403", `depois de aceitar: ${depois.join(" | ")}`);
  await pa.reload({ waitUntil: "networkidle" });
  await pa.getByRole("tab", { name: "Carro", exact: true }).click();
  // A volta 2 ainda vem a caminho: também não se diz que não tem dados, sem mais.
  await pa.getByLabel("Volta que estás a ver").selectOption(s.voltas.find((v) => v.numero === 2).id);
  await pa.getByText(`Esta volta não tem dados do carro. Escolhe outra. ${A_CHEGAR}`).waitFor({ timeout: 10_000 });
}, { depende: ["registo"] });

await passo("extras", "Extras da volta: separadores Carro e Concorrentes, com os outros carros desligados e ligados", async () => {
  const simples = await sessaoComTelemetria(ctxA, [{}, { motor: 1.01 }]);
  const s = await sessaoComExtras(ctxA);
  const url = `/pt/conta/sessoes/${s.id}`;
  const dados = `${SITE}${url}/avancado`;
  const separador = (nome) => pa.getByRole("tab", { name: nome, exact: true });
  const parte = (id) => pa.locator(`section[aria-labelledby=avancado-${id}]`);
  const abrirAvancado = async (caminho) => {
    await abrir(pa, caminho);
    if (await parte("engenheiro").count() === 0) await pa.getByRole("button", { name: "Avançado", exact: true }).click();
    await parte("engenheiro").waitFor({ timeout: 20_000 });
  };
  const semLargura = async (onde) => {
    const [conteudo, ecra] = await pa.evaluate(() => [document.documentElement.scrollWidth, innerWidth]);
    verifica(conteudo <= ecra, `${onde}: a página anda para o lado (${conteudo} > ${ecra})`);
  };

  // Sem extras: o modo avançado de sempre, sem separadores nem pedidos a mais.
  await abrirAvancado(`/pt/conta/sessoes/${simples.id}`);
  verifica(await pa.getByRole("tablist").count() === 0, "há separadores numa sessão sem extras");
  // A equipa só diz que não há dados dos pneus, da energia e dos sistemas a quem não tem os extras.
  const semDados = async () => /Sem dados guardados desta sessão: [^.]*/.exec(await pa.locator("section[aria-labelledby=equipa-titulo]").innerText())?.[0] ?? "";
  verifica(/Pneus.*Energia.*Sistemas/.test(await semDados()), `sem extras, falta a linha dos sem dados: ${await semDados()}`);
  verifica(await pa.getByText(A_CHEGAR).count() === 2, "numa sessão recente, não diz que os dados do carro podem estar a chegar");
  // Passados os 14 dias que a app os guarda, já não vêm: aí diz-se que a sessão não os tem.
  await rest(process.env.E2E_SERVICE_ROLE_KEY, "PATCH", `sessions?id=eq.${simples.id}`, { created_at: new Date(Date.now() - 15 * 24 * 3600 * 1000).toISOString() });
  await abrirAvancado(`/pt/conta/sessoes/${simples.id}`);
  verifica(await pa.getByText(A_CHEGAR).count() === 0 && await pa.getByText("Esta sessão não tem por volta").count() === 1, "uma sessão antiga ainda espera pelos dados do carro");

  // Outros carros desligados (é como nasce, ver supabase/tests/630): o servidor recusa o quadro e o site não mostra os rivais que
  // o ficheiro traga; o carro do piloto aparece todo.
  await ligarConcorrentes(false);
  verifica(await s.enviarQuadro() === 403, "desligado, o servidor devia recusar o quadro");
  await ligarConcorrentes(true);
  verifica(await s.enviarQuadro() === 201, "ligado, o servidor devia aceitar o quadro");
  await ligarConcorrentes(false);
  let pedidos = 0;
  const contar = (r) => r.url().includes("/avancado/extras") && pedidos++;
  pa.on("request", contar);
  await abrirAvancado(url);
  verifica(pedidos === 0, "os extras vieram antes de se abrir o separador");
  verifica(await separador("Concorrentes").count() === 0, "desligado, há separador dos concorrentes");
  verifica(/Setup/.test(await semDados()) && !/Pneus|Energia|Estratega|Sistemas/.test(await semDados()), `com extras, a equipa diz que não há dados que o separador mostra: ${await semDados()}`);
  const volta2 = s.voltas.find((v) => v.numero === 2).id;
  const cru = async () => gunzipSync(await (await ctxA.request.get(`${dados}/extras?volta=${volta2}`)).body());
  verifica((await cru())[17] === 0, "desligado, o ficheiro saiu com os rivais");
  verifica((await ctxA.request.get(`${dados}?a=${volta2}&b=r:2-2`)).status() === 404, "desligado, o traçado do rival saiu");
  verifica((await (await ctxA.request.get(`${dados}/extras`)).json()).quadro === null, "desligado, o quadro saiu");

  await separador("Carro").click();
  await parte("caixa").waitFor({ timeout: 20_000 });
  const escolha = pa.getByLabel("Volta que estás a ver");
  await escolha.selectOption(volta2);
  await parte("subidas").getByText("4.ª → 5.ª").waitFor({ timeout: 10_000 }).catch(() => {});
  await captura(pa, "extras-carro");
  pa.off("request", contar);
  for (const id of ["caixa", "subidas", "pneus", "bateria", "danos"]) verifica(await parte(id).isVisible(), `falta a parte ${id}`);
  const texto = async (id) => (await parte(id).innerText()).replace(/\s+/g, " ");
  verifica((await texto("caixa")).includes("Vezes no limitador 1"), `limitador: ${(await texto("caixa")).slice(0, 200)}`);
  verifica((await texto("danos")).includes("Asa da frente, lado esquerdo"), "falta o dano da asa");
  verifica(!/undefined|NaN|\bnull\b/.test(await pa.locator("main").innerText()), "há valores por preencher no separador do carro");
  verifica((await texto("pneus")).includes("Gasto na volta (%) 1,6 1,6 1,3 1,4"), `gasto na volta: ${(await texto("pneus")).slice(-700)}`);
  // Trocou de pneus a meio da volta 4: vê-se o princípio e o fim, e nenhum gasto (dava negativo).
  await escolha.selectOption(s.voltas.find((v) => v.numero === 4).id);
  await pa.getByText("Desta volta só há os números do início e do fim.").waitFor({ timeout: 10_000 });
  verifica((await texto("pneus")).includes("Desgaste no fim (%)") && !(await texto("pneus")).includes("Gasto na volta"), "uma volta com troca de pneus mostra um gasto");
  await escolha.selectOption(volta2);
  await pa.setViewportSize({ width: 390, height: 844 });
  await semLargura("Carro a 390 px");
  await captura(pa, "extras-carro-390");
  await pa.setViewportSize({ width: 1280, height: 900 });

  // Ligados: o quadro, volta a volta e o traçado do rival contra o do piloto.
  await ligarConcorrentes(true);
  await abrirAvancado(url);
  await separador("Pilotagem").focus();
  await pa.keyboard.press("End");
  await parte("quadro").waitFor({ timeout: 20_000 });
  verifica(await separador("Concorrentes").getAttribute("aria-selected") === "true", "as setas não mudam de separador");
  await parte("rival").locator("select").first().selectOption(volta2);
  const rival = parte("rival").locator("select").nth(1);
  await rival.waitFor({ timeout: 10_000 });
  await pa.locator("#avancado-graficos").waitFor({ timeout: 20_000 });
  await captura(pa, "extras-concorrentes");
  verifica(await parte("quadro").locator("tbody tr").count() === 20, "o quadro não tem os 20 carros");
  verifica((await texto("quadro")).includes("Tu Red Bull"), "o quadro não diz qual é o carro do piloto");
  verifica(!/undefined|NaN|\bnull\b/.test(await pa.locator("main").innerText()), "há valores por preencher nos concorrentes");
  verifica((await cru())[17] === 2, "ligado, o ficheiro saiu sem os rivais");
  await rival.selectOption("1-2");
  await parte("engenheiro").getByText(/carro 2/i).first().waitFor({ timeout: 10_000 });
  await pa.setViewportSize({ width: 390, height: 844 });
  await semLargura("Concorrentes a 390 px");
  await captura(pa, "extras-concorrentes-390");
  await pa.setViewportSize({ width: 1280, height: 900 });

  // O quadro cabe inteiro num ecrã de 1280 px, em todas as línguas (os cabeçalhos mudam de tamanho).
  for (const l of ["pt", "br", "es", "en"]) {
    await abrir(pa, `/${l}/conta/sessoes/${s.id}`);
    await pa.getByRole("tab").nth(2).click();
    const caixa = parte("quadro").getByRole("group");
    await caixa.waitFor({ timeout: 20_000 });
    const [conteudo, largura] = await caixa.evaluate((e) => [e.scrollWidth, e.clientWidth]);
    verifica(conteudo <= largura, `${l}: o quadro não cabe a 1280 px (${conteudo} > ${largura})`);
  }

  // Só o dono; e os extras saem com o "Exportar os meus dados", mesmo com os outros carros desligados outra vez.
  await ligarConcorrentes(false);
  verifica((await ctxB.request.get(`${dados}/extras`)).status() === 404, "outro piloto leu os extras");
  verifica((await ctxB.request.get(`${dados}/extras?volta=${volta2}`)).status() === 404, "outro piloto leu o ficheiro dos extras");
  const exporta = async (formato, qual) => {
    const r = await ctxA.request.post(`${SITE}/pt/conta/exportar/ficheiro`, { form: { formato, parte: qual, pagina: "0" }, headers: { Origin: SITE } });
    return { estado: r.status(), corpo: await r.text() };
  };
  const [linhas, quadros, links] = [await exporta("json", "voltas"), await exporta("json", "conversas"), await exporta("links", "ficheiros")];
  verifica(linhas.corpo.includes('"rpm_max"'), `a linha do carro não saiu na exportação (${linhas.estado})`);
  verifica(quadros.corpo.includes('"sessao_concorrentes"') && quadros.corpo.includes('"grelha"'), `o quadro não saiu na exportação (${quadros.estado})`);
  verifica(links.corpo.includes(`/telemetria/${s.user.id}/${s.id}/2.zst`), `o ficheiro dos extras não saiu nos links (${links.estado})`);
}, { depende: ["registo", "registo-b"] });

await passo("legais", "Páginas públicas e legais nas 4 línguas", async () => {
  const ctx = await novoContexto();
  const p = await ctx.newPage();
  vigiar(p);
  for (const l of ["pt", "br", "es", "en"]) {
    for (const pg of ["", "/termos", "/privacidade", "/cookies"]) {
      await abrir(p, `/${l}${pg}`);
      const h1 = await p.locator("h1").first().innerText().catch(() => "");
      verifica(h1.trim().length > 0, `/${l}${pg}: sem título`);
      const html = await p.content();
      verifica(!/undefined|\[object Object\]|\{\{|\bTODO\b/.test(await p.locator("body").innerText()), `/${l}${pg}: texto por preencher`);
      verifica(html.includes(`lang="${{ pt: "pt-PT", br: "pt-BR", es: "es-ES", en: "en-GB" }[l]}"`), `/${l}${pg}: lang do HTML errado`);
      await captura(p, `legal-${l}${pg.replace("/", "-") || "-inicio"}`);
    }
  }
  await ctx.close();
});

let segredo = null;
await passo("admin", "Super Admin: 2FA (TOTP), código de arranque e páginas do Super Admin", async () => {
  verifica(CODIGO_ADMIN, "falta E2E_PRIMEIRO_ADMIN_CODIGO");
  await abrir(pa, "/pt/admin/primeiro");
  await captura(pa, "admin-primeiro");
  await pa.getByRole("button", { name: "Ativar o 2FA" }).click();
  segredo = (await pa.locator("code").first().innerText({ timeout: 10_000 })).trim();
  await captura(pa, "admin-2fa-qr");
  await pa.fill("input[name=codigo][inputmode=numeric]", totp(segredo));
  await pa.getByRole("button", { name: "Confirmar" }).click();
  await pa.locator("input[name=codigo][type=password]").waitFor({ timeout: 10_000 });
  await pa.fill("input[name=codigo][type=password]", CODIGO_ADMIN);
  await pa.getByRole("button", { name: "Tornar-me Super Admin" }).click();
  await pa.getByText("Já és Super Admin").waitFor({ timeout: 15_000 });
  await captura(pa, "admin-feito");
  // Entrar de novo: o Super Admin pede o código do 2FA.
  await ctxA.clearCookies();
  await entrarComLink(pa, "pt", PILOTO_A.email, "entrar");
  // Sem o 2FA nesta sessão, o Super Admin não existe (404) e o painel pede o código.
  await abrir(pa, "/pt/admin/relatorios", { estado: 404 });
  await abrir(pa, "/pt/conta");
  verifica(pa.url().includes("/entrar/2fa"), `sem 2FA devia pedir o código: ${pa.url()}`);
  await captura(pa, "admin-pede-2fa");
  await pa.fill("input[name=codigo]", "000000");
  await pa.click("form button[type=submit]");
  await pa.waitForLoadState("networkidle");
  verifica(pa.url().includes("/entrar/2fa"), "um código errado deixou entrar");
  verifica(await pa.locator("#erro-2fa").count() > 0, "o código errado não deu mensagem de erro");
  await captura(pa, "admin-2fa-errado");
  await pa.fill("input[name=codigo]", totp(segredo));
  await Promise.all([pa.waitForURL((u) => !u.pathname.includes("/2fa"), { timeout: 15_000 }), pa.click("form button[type=submit]")]);
  for (const pg of ["relatorios", "pagamentos", "empresa", "custos", "extras", "linguas", "desafios", "campeonatos", "avaliacoes", "beta", "voz", "ia", "conversa"]) {
    await abrir(pa, `/pt/admin/${pg}`);
    verifica(pa.url().includes(`/admin/${pg}`), `/admin/${pg}: foi para ${pa.url()}`);
    await captura(pa, `admin-${pg}`);
  }
  // O interruptor dos dados dos outros carros: nasce desligado e só liga com a caixa marcada.
  await abrir(pa, "/pt/admin/extras");
  const [ligar, desligar] = ["Ligar", "Desligar"].map((name) => pa.getByRole("button", { name, exact: true }));
  await ligar.click();
  verifica(await desligar.count() === 0, "ligou sem confirmar a política de privacidade");
  await pa.locator("input[name=confirmo]").check();
  await ligar.click();
  await desligar.waitFor({ timeout: 10_000 });
  await captura(pa, "admin-extras-ligado");
  await desligar.click();
  await ligar.waitFor({ timeout: 10_000 });
  await abrir(pa, "/pt/admin/auditoria");
  // Um piloto normal não entra no Super Admin.
  await abrir(pb, "/pt/admin/relatorios", { estado: 404 });
  await captura(pb, "admin-recusado-piloto-b");
}, { depende: ["registo"] });

/** A rota da conversa, pedida pela própria página (com a sessão e a origem dela). */
const rota = (page, sessao, { q = "", corpo } = {}) => page.evaluate(async ([u, c]) => {
  const r = await fetch(u, c ? { method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify(c) } : {});
  return { status: r.status, corpo: await r.json() };
}, [`/pt/conta/sessoes/${sessao}/debrief/conversa${q}`, corpo]);
// O site publicado antes da migração da conversa (E2E_MIGRACOES_ATE): tudo o resto funciona na mesma.
const TEM_CONVERSA = (await fetch(`${SB}/rest/v1/rpc/config_chamada_servidor`, {
  method: "POST", headers: { apikey: SR, Authorization: `Bearer ${SR}`, "Content-Type": "application/json" }, body: "{}",
})).ok;

if (!TEM_CONVERSA) await passo("conversa-sem-migracao", "Sem a migração da conversa por voz: o debrief escrito continua e nada novo aparece", async () => {
  const nuvem = await abrirNuvem(Number(process.env.E2E_PORTA_NUVEM), SB);
  try {
    const p = await ctxA.newPage();
    vigiar(p);
    const cartao = p.locator("section[aria-labelledby=debrief-titulo]");
    for (const q of ["", "?falar=1"]) {
      await abrir(p, `/pt/conta/sessoes/${sessaoA}${q}`);
      verifica(await cartao.count() === 1 && !/Falar com o engenheiro/.test(await cartao.innerText()), `sem a migração: ${q || "página normal"}`);
    }
    igual(await rota(p, sessaoA), { status: 200, corpo: DESLIGADA }, "GET");
    igual((await rota(p, sessaoA, { corpo: { acao: "ligar", lingua: "pt-PT", aviso: AVISO_CONVERSA } })).corpo.ok, false, "ligar");
    igual(await rota(p, sessaoA, { q: `?chamada=${CHAMADA}` }), { status: 503, corpo: { ok: false, erro: "desligada" } }, "GET ?chamada");
    nuvem.guiaoEscrito.push({ resposta: "A tua melhor foi a volta 3. Como a sentiste?", decisoes: [] }, { resposta: "Então fica combinado.", decisoes: [{ tipo: "treino", texto: "Repetir a volta 3." }] });
    await cartao.getByRole("button", { name: "Começar o debrief" }).click();
    await cartao.getByText("A tua melhor foi a volta 3. Como a sentiste?").waitFor();
    await p.fill("#debrief-texto", "Senti o carro bem.");
    await cartao.getByRole("button", { name: "Enviar", exact: true }).click();
    await cartao.getByText("Então fica combinado.").waitFor();
    verifica(/Repetir a volta 3\./.test(await cartao.innerText()), "falta a decisão");
    await captura(p, "conversa-sem-migracao");
    await abrir(p, "/pt/admin/conversa");
    await p.getByText("A base de dados ainda não tem a conversa por voz.").waitFor();
    await captura(p, "admin-conversa-sem-migracao");
    for (const pg of ["custos", "voz", "ia"]) await abrir(p, `/pt/admin/${pg}`);
    await p.close();
  } finally {
    nuvem.fecharTudo();
  }
}, { depende: ["sessao", "admin"] });

if (TEM_CONVERSA) await passo("conversa-verdadeira", "Falar com o engenheiro pelas funções verdadeiras: configurar, ligar, conversar, terminar, continuar por escrito", async () => {
  const nuvem = await abrirNuvem(Number(process.env.E2E_PORTA_NUVEM), SB);
  try {
    await conversaVerdadeira(nuvem);
  } finally {
    nuvem.fecharTudo();
  }
}, { depende: ["sessao", "equipa", "admin"] });

/** O caminho completo, com a base de dados e as funções verdadeiras; só a ElevenLabs, a IA e o som são
 *  a fingir. Os números que o engenheiro diz saem da corrida SINTÉTICA de Monza, enviada como a app. */
async function conversaVerdadeira(nuvem) {
  const { user, token } = await tokenDaSessao(ctxA);
  const sessao = await criarMonza({ token, user });
  const pagina = `/pt/conta/sessoes/${sessao}`;
  const p = await ctxA.newPage();
  vigiar(p);
  const cartao = p.locator("section[aria-labelledby=debrief-titulo]");
  const painel = p.locator("#debrief-conversa");
  const limpo = (x) => x.replace(/\s+/g, " ").trim();
  const fio = async () => (await cartao.locator("ol > li").allInnerTexts()).map(limpo);
  const sdk = (e) => p.evaluate((ev) => window.lapsmateConversa.emitir(ev), e);
  const fase = (f) => p.waitForSelector(`#debrief-conversa[data-fase=${f}]`, { timeout: 15_000 }).catch(async () => {
    throw new Error(`a conversa não chegou a "${f}": ${limpo(await cartao.innerText()).slice(-300)}`);
  });
  const temNoFio = async (texto) => {
    for (let i = 0; i < 60; i++) {
      if ((await fio()).includes(texto)) return;
      await p.waitForTimeout(250);
    }
    throw new Error(`falta no fio: "${texto}". Está: ${JSON.stringify(await fio())}`);
  };

  // 1. Tudo nasce desligado, também para o Super Admin.
  await abrir(p, pagina);
  igual(await rota(p, sessao), { status: 200, corpo: DESLIGADA }, "por configurar");
  verifica(!/Falar com o engenheiro/.test(await cartao.innerText()), "o botão aparece antes de se ligar");

  // 2. O Super Admin prepara-a, passo a passo, e liga-a só para ele.
  const guardar = async (botao, ok, onde = p) => {
    await Promise.all([p.waitForURL((u) => u.searchParams.get("ok") === ok, { timeout: 30_000 }), onde.getByRole("button", { name: botao, exact: true }).click()]);
  };
  await abrir(p, "/pt/admin/ia");
  await p.fill("input[name=chave]", CHAVE_IA_PAINEL);
  await guardar("Guardar a chave", "chave");
  await abrir(p, "/pt/admin/conversa");
  await captura(p, "conversa-admin-por-preparar");
  await p.fill("#passo-treino input[name=quando]", new Date(Date.now() - 864e5).toISOString().slice(0, 16));
  await guardar("Guardar a data", "treino");
  await p.locator("#passo-chave input[name=valor]").first().fill(CHAVE_ELEVENLABS);
  await guardar("Guardar", "chave", p.locator("#passo-chave form").first());
  const VOZES = { engenheiro: "vozSintetica00", voz1: "vozSintetica01", voz2: "vozSintetica02", voz3: "vozSintetica03" };
  for (const [papel, id] of Object.entries(VOZES)) await p.fill(`#passo-vozes input[name=${papel}]`, id);
  await guardar("Guardar as vozes", "vozes");
  await guardar("Aplicar o agente", "agente_criado");
  verifica(nuvem.agentes.size === 1 && nuvem.webhooks.size === 1 && nuvem.segredos.size === 1, "o agente não ficou criado uma só vez");
  // O pg_cron passa de 5 em 5 minutos; aqui não se espera por ele.
  await rest(SR, "POST", "rpc/rever_chamadas", {});
  // Ensaiar por texto: a primeira resposta da IA, sem voz e sem escrever nada.
  await abrir(p, "/pt/admin/conversa?passo=ensaio");
  nuvem.guiao.push({ texto: "Os pneus aguentaram. <Pneus>Vi o desgaste, [[desgaste_medios]].</Pneus>" });
  await p.getByRole("button", { name: "Perguntar" }).click();
  await p.locator("#passo-ensaio p", { hasText: /^Pneus: Os médios gastam/ }).waitFor({ timeout: 20_000 });
  await captura(p, "conversa-admin-ensaio");
  await abrir(p, "/pt/admin/conversa");
  await guardar("Ligar só para mim", "ligada");
  await p.getByRole("heading", { name: "Ligada só para ti" }).waitFor();
  await captura(p, "conversa-admin-ligada");

  // 3. Abre a sessão e começa a falar: o bilhete vem da função `chamada`.
  await abrir(p, pagina);
  await cartao.getByRole("link", { name: "Falar com o engenheiro" }).click();
  await fase("parada");
  verifica(limpo(await painel.innerText()).includes("Até 10 min por conversa. Este mês ainda tens 15 min."), "os minutos do aviso não são os da base de dados");
  await painel.getByRole("button", { name: "Começar a falar" }).click();
  await fase("aberta");
  verifica(/Pneus/.test(await painel.innerText()), "os especialistas da conversa não aparecem");
  /** A conversa do lado da ElevenLabs a fingir: o bilhete que o browser recebeu diz qual é. */
  const doBilhete = async () => {
    await p.waitForFunction(() => window.lapsmateConversa && !window.lapsmateConversa.fechada);
    const c = nuvem.conversas.get(`conv_sintetica${(await p.evaluate(() => window.lapsmateConversa.token)).split("-").at(-1)}`);
    verifica(c, "o bilhete não é de nenhuma conversa");
    return c;
  };
  /** O piloto fala, a ElevenLabs a fingir pede a resposta a `chamada-modelo` e o ecrã recebe os
   *  acontecimentos que o SDK lhe daria. Fica a falar: quem chama diz quando acabou. */
  const dizer = async (c, piloto) => {
    if (piloto) await sdk({ tipo: "fala", papel: "piloto", texto: piloto });
    // Sem fala, o que o adaptador verdadeiro manda para o engenheiro falar primeiro.
    const dito = await c.falar(piloto ?? "…");
    const texto = [...dito.pedacos, dito.fim?.message ?? ""].join("").trim();
    await sdk({ tipo: "som", falando: true });
    const quem = /<([^/>]+)>/.exec(texto)?.[1];
    if (quem) await sdk({ tipo: "voz", voz_id: c.agente.conversation_config.tts.supported_voices.find((v) => v.label === quem).voice_id });
    await sdk({ tipo: "fala", papel: "engenheiro", texto });
    return { ...dito, texto };
  };
  const calar = () => sdk({ tipo: "som", falando: false });

  const c1 = await doBilhete();
  const abertura = await dizer(c1, null);
  verifica(abertura.texto.includes("um minuto e vinte e quatro segundos, na volta treze"), `a abertura não diz a melhor volta: ${abertura.texto}`);
  verifica(nuvem.pedidosIA.length === 1, "a abertura gastou IA");
  // No ecrã, a frase do servidor, com o número como a página o mostra.
  await cartao.getByText(/^Olá\. Tenho aqui quem viu [^.]+\. O teu melhor tempo foi 1:24,0, na volta 13\. Onde costumas perder mais é na curva 1, /).waitFor({ timeout: 15_000 });
  await calar();

  // Um especialista, com o número medido: a frase dele vai inteira, sem o que a IA pôs antes. O número
  // que ela inventa a seguir não chega a ninguém.
  nuvem.guiao.push({ texto: "Passo aos pneus. <Pneus>Vi o desgaste, [[desgaste_medios]].</Pneus> Perdeste nove décimos por volta. Sentiste isso?" });
  const pneus = await dizer(c1, "Como foram os médios?");
  verifica(pneus.texto.includes("três vírgula três por cento") && !/nove/.test(pneus.texto), `a resposta falada não é a medida: ${pneus.texto}`);
  await painel.getByText("A falar: Pneus").waitFor();
  await temNoFio("Pneus Os médios gastam-se 3,3% por volta no pneu que mais sofre, mas só com 2 voltas medidas.");
  verifica(!/nove décimos/.test((await fio()).join()), "um número inventado chegou ao ecrã");
  await cartao.screenshot({ path: path.join(RES, "conversa-verdadeira-especialista.png") });
  await calar();

  // Interrompe a meio, e combina-se uma coisa.
  nuvem.guiao.push({ texto: "Percebo. Diz-me em que voltas foi, para eu comparar." });
  await dizer(c1, "Senti, a traseira fugia.");
  await sdk({ tipo: "interrompida" });
  c1.interromper("Percebo. Diz-me em");
  nuvem.guiao.push({ texto: "Combinado, fica para a próxima corrida.", ferramentas: [["registar_decisao", { tipo: "alvo", texto: "Poupar os médios no início." }]] });
  await dizer(c1, "Para a próxima poupo os médios no início.");
  await temNoFio("Tu Para a próxima poupo os médios no início.");
  await temNoFio("Engenheiro Percebo.");
  await cartao.locator("ul li", { hasText: /^Alvo: Poupar os médios no início\.$/ }).waitFor({ timeout: 15_000 });
  await calar();

  // Cai a rede: a mesma conversa, com um bilhete novo e o tempo que resta.
  await sdk({ tipo: "fim", motivo: "caiu" });
  await fase("caiu");
  await painel.getByRole("button", { name: "Continuar a falar" }).click();
  await fase("aberta");
  const c2 = await doBilhete();
  verifica(c2 !== c1, "a retomar usou o bilhete antigo");
  await dizer(c2, null);
  await temNoFio("Engenheiro Estou de volta. Continuamos onde ficámos?");
  await calar();
  // O diretor está nesta conversa; o estratega não, e por isso não fala com voz própria.
  nuvem.guiao.push({ texto: "<Diretor>Contei [[penalizacoes]].</Diretor> <Estratega>Eu via a [[paragem]].</Estratega>" });
  await dizer(c2, "E as penalizações?");
  await temNoFio("Diretor desportivo Tiveste 2 penalizações.");
  await temNoFio("Engenheiro Paraste nas boxes entre as voltas 10 e 11 e trocaste os médios pelos macios.");
  await calar();
  const [{ id: chamada }] = await rest(token, "GET", "debrief_chamadas?select=id,estado&estado=eq.aberta");

  // Uma conversa só se vê e só se continua na página da sua sessão.
  await abrir(pa, `/pt/conta/sessoes/${sessaoA}`);
  const alheia = { status: 400, corpo: { ok: false, erro: "pedido" } };
  igual(await rota(pa, sessaoA, { q: `?chamada=${chamada}` }), alheia, "conversa de outra sessão");
  igual(await rota(pa, sessaoA, { corpo: { acao: "religar", chamada } }), alheia, "religar noutra sessão");
  verifica((await rota(pa, sessao, { q: `?chamada=${chamada}` })).status === 200, "a conversa não se lê na sua sessão");

  // 4. Terminar: fica tudo no debrief, com o nome de quem falou. A última frase, a que já ninguém
  // responde, só está na transcrição: até ela chegar, continua no ecrã.
  const ULTIMA = "Vou jantar, depois vejo o resto.";
  await sdk({ tipo: "fala", papel: "piloto", texto: ULTIMA });
  c2.desligar(ULTIMA);
  const antes = await fio();
  igual(antes.at(-1), `Tu ${ULTIMA}`, "a última frase no ecrã");
  await painel.getByRole("button", { name: "Terminar conversa" }).click();
  await fase("acabada");
  await cartao.getByRole("button", { name: /^Ouvir/ }).first().waitFor({ timeout: 15_000 });
  const FALAS = [
    ["engenheiro", null, null],
    ["piloto", null, "Como foram os médios?"],
    ["engenheiro", null, "Passo aos pneus."],
    ["engenheiro", "pneus", "Os médios gastam-se 3,3% por volta no pneu que mais sofre, mas só com 2 voltas medidas."],
    ["engenheiro", null, "Sentiste isso?"],
    ["piloto", null, "Senti, a traseira fugia."],
    ["engenheiro", null, "Percebo."],
    ["piloto", null, "Para a próxima poupo os médios no início."],
    ["engenheiro", null, "Combinado, fica para a próxima corrida."],
    ["engenheiro", null, "Estou de volta. Continuamos onde ficámos?"],
    ["piloto", null, "E as penalizações?"],
    ["engenheiro", "diretor", "Tiveste 2 penalizações."],
    ["engenheiro", null, "Paraste nas boxes entre as voltas 10 e 11 e trocaste os médios pelos macios."],
  ];
  const guardadas = async () => await rest(token, "GET", `debrief_mensagens?session_id=eq.${sessao}&select=papel,especialista,texto,origem,chamada_id&order=id`);
  const linhas = await guardadas();
  FALAS[0][2] = linhas[0].texto;
  verifica(/^Olá\. Tenho aqui quem viu [^.]+\. O teu melhor tempo foi 1:24,0, na volta 13\. Onde costumas perder mais é na curva 1, /.test(linhas[0].texto), `abertura guardada: ${linhas[0].texto}`);
  igual(linhas.map((m) => [m.papel, m.especialista, m.texto]), FALAS, "falas guardadas");
  verifica(linhas.every((m) => m.origem === "voz" && m.chamada_id === chamada), "as falas não dizem que foram por voz");
  igual((await fio()).map((x) => limpo(x.replace(/ ?Ouvir$/, ""))), antes, `o debrief não ficou como a conversa (era ${JSON.stringify(antes)})`);
  await p.setViewportSize({ width: 390, height: 844 });
  await cartao.screenshot({ path: path.join(RES, "conversa-verdadeira-acabada-390.png") });
  await p.setViewportSize({ width: 1280, height: 900 });
  await cartao.screenshot({ path: path.join(RES, "conversa-verdadeira-acabada-1280.png") });

  // 5. Continua por escrito, no mesmo fio: a IA recebe o que se disse por voz.
  nuvem.guiaoEscrito.push({ resposta: "Por escrito: os médios gastaram 3,25% por volta.", decisoes: [] });
  await p.fill("#debrief-texto", "Repete-me o desgaste, por favor.");
  await cartao.getByRole("button", { name: "Enviar", exact: true }).click();
  await cartao.getByText("Por escrito: os médios gastaram 3,25% por volta.").waitFor({ timeout: 15_000 });
  igual((await guardadas()).slice(-2).map((m) => [m.papel, m.texto, m.origem]), [["piloto", "Repete-me o desgaste, por favor.", "texto"], ["engenheiro", "Por escrito: os médios gastaram 3,25% por volta.", "texto"]], "escrito");
  const escrito = JSON.stringify(nuvem.escritos.at(-1).messages);
  for (const t of ["Senti, a traseira fugia.", "trocaste os médios pelos macios"]) verifica(escrito.includes(t), `o debrief escrito não sabe do que se falou: ${t}`);

  // 6. O aviso final da ElevenLabs, das duas ligações: os minutos ficam pelos que se falaram, e a última
  // frase entra no debrief antes do que já se escreveu depois dela.
  const relida = p.waitForRequest((r) => r.headers().rsc === "1" && new URL(r.url()).pathname === pagina, { timeout: 70_000 });
  c1.acabar(95, 0.127);
  c2.acabar(40, 0.0533);
  igual([await c1.avisar(), await c2.avisar()], [200, 200], "aviso final");
  igual((await guardadas()).slice(-4).map((m) => m.texto), [FALAS.at(-1)[2], ULTIMA, "Repete-me o desgaste, por favor.", "Por escrito: os médios gastaram 3,25% por volta."], "a última frase no seu lugar");
  await relida;
  await p.waitForTimeout(500);
  const fim = (await fio()).slice(-3).map((x) => limpo(x.replace(/ ?Ouvir$/, "")));
  igual(fim, [`Tu ${ULTIMA}`, "Tu Repete-me o desgaste, por favor.", "Engenheiro Por escrito: os médios gastaram 3,25% por volta."], "o fio depois da transcrição");
  verifica(!/já não ficou guardada/.test(await cartao.innerText()), "diz que se perdeu uma frase que ficou guardada");
  igual((await rest(token, "GET", `debrief_chamadas?id=eq.${chamada}&select=estado,segundos,motivo_fim`))[0], { estado: "liquidada", segundos: 135, motivo_fim: "piloto" }, "acerto");
  igual((await rota(p, sessao)).corpo, { disponivel: true, minutos_restantes: 12, max_s: 600 }, "minutos depois do acerto");

  // Com Termos novos por aceitar, a página aberta há dias não abre outra conversa; fechar passa sempre.
  const comTermos = (versao) => rest(SR, "PATCH", `profiles?id=eq.${user.id}`, { termos_versao: versao }, { Prefer: "return=minimal" });
  const [{ termos_versao: aceite }] = await rest(token, "GET", `profiles?id=eq.${user.id}&select=termos_versao`);
  await comTermos("2020-01-01");
  const semSessao = { status: 401, corpo: { ok: false, erro: "sessao" } };
  for (const corpo of [{ acao: "ligar", lingua: "pt-PT", aviso: AVISO_CONVERSA }, { acao: "religar", chamada }]) igual(await rota(p, sessao, { corpo }), semSessao, `${corpo.acao} sem os Termos novos`);
  igual(await rota(p, sessao, { corpo: { acao: "fechar", chamada } }), { status: 200, corpo: { ok: true } }, "fechar sem os Termos novos");
  await comTermos(aceite);

  // 7. Outra conversa: vai direita ao que há a ganhar, e acaba quando o piloto se despede.
  await abrir(p, `${pagina}?falar=1`);
  await painel.getByRole("button", { name: "Começar a falar" }).click();
  await fase("aberta");
  const c3 = await doBilhete();
  await dizer(c3, null);
  await temNoFio("Engenheiro Olá outra vez. Onde costumas perder mais é na curva 1, 0,2 s por volta. Pegamos por aí?");
  nuvem.guiao.push({ texto: "Bom trabalho, até à próxima.", ferramentas: [["terminar_conversa", {}]] });
  const adeus = await dizer(c3, "Obrigado, até amanhã.");
  igual(adeus.fim?.reason, "despedida", "despedida");
  await sdk({ tipo: "fim", motivo: "saiu" });
  await fase("acabada");
  await temNoFio("Engenheiro Bom trabalho, até à próxima. Ouvir").catch(() => temNoFio("Engenheiro Bom trabalho, até à próxima."));
  c3.acabar(20, 0.03);
  igual(await c3.avisar(), 200, "aviso da segunda");
  verifica(nuvem.guiao.length === 0 && nuvem.guiaoEscrito.length === 0, "respostas da IA por usar");

  // 8. Um piloto normal (com plano, pela equipa) não vê nada: nem botão, nem rota, nem dados, nem painel.
  const doB = await criarSessao((await tokenDaSessao(ctxB)).token, [83_300, 83_100, 83_250]);
  const tokenB = (await tokenDaSessao(ctxB)).token;
  const semNada = async () => {
    await abrir(pb, `/pt/conta/sessoes/${doB}`);
    verifica(!/Falar com o engenheiro/.test(await pb.locator("main").innerText()), "o piloto B vê o botão");
    igual(await rota(pb, doB), { status: 200, corpo: DESLIGADA }, "o piloto B");
    igual(await rota(pb, doB, { corpo: { acao: "ligar", lingua: "pt-PT", aviso: AVISO_CONVERSA } }), { status: 503, corpo: { ok: false, erro: "desligada" } }, "o piloto B a ligar");
  };
  await semNada();
  igual(await rota(pb, doB, { q: `?chamada=${chamada}` }), alheia, "a conversa de A vista por B");
  igual(await rest(tokenB, "GET", `debrief_chamadas?select=id`), [], "conversas que B lê");
  igual(await rest(tokenB, "GET", `debrief_mensagens?session_id=eq.${sessao}&select=id`), [], "falas de A que B lê");
  await abrir(pb, "/pt/admin/conversa", { estado: 404 });
  // É mesmo o interruptor que decide: aberta aos pilotos, B já tem o botão; fechada, deixa de o ter.
  await abrir(p, "/pt/admin/conversa?passo=ligar");
  await p.check("#passo-ligar input[name=confirmo]");
  await guardar("Abrir aos pilotos", "pilotos");
  await abrir(pb, `/pt/conta/sessoes/${doB}`);
  await pb.getByRole("link", { name: "Falar com o engenheiro" }).waitFor();
  await abrir(p, "/pt/admin/conversa?passo=ligar");
  await guardar("Voltar a ser só para mim", "so_admin");
  await semNada();

  // 9. Os gastos no painel, e desligar já.
  await abrir(p, "/pt/admin/conversa");
  verifica(limpo(await p.locator("main").innerText()).includes("2 conversas"), "o painel não conta as duas conversas");
  await captura(p, "conversa-admin-depois");
  await abrir(p, "/pt/admin/custos");
  await captura(p, "conversa-admin-custos");
  await abrir(p, "/pt/admin/conversa");
  await guardar("Desligar já", "desligada");
  await abrir(p, pagina);
  igual(await rota(p, sessao), { status: 200, corpo: DESLIGADA }, "depois de desligar");
  verifica(!/Falar com o engenheiro/.test(await cartao.innerText()) && (await fio()).length > FALAS.length, "desligada: o botão fica, ou as falas desaparecem");

  // 10. Nem nomes nem ids à IA; nem falas nem segredos nos registos; e nada pedido a mais ninguém.
  const pedidosIA = JSON.stringify([nuvem.pedidosIA, nuvem.escritos]);
  for (const x of [PILOTO_A.nome_publico, PILOTO_A.email, user.id, sessao, chamada, c1.id]) verifica(!pedidosIA.includes(x), "a IA recebeu um nome ou um id");
  const { access_token } = await sessaoDosCookies(ctxA);
  const proibido = {
    "uma fala": /traseira fugia|Vou jantar|Como foram os médios|Repete-me o desgaste|Pegamos por aí|Estou de volta/,
    "um segredo": new RegExp([CHAVE_ELEVENLABS, CHAVE_IA_PAINEL, SR, process.env.E2E_SITE_SERVIDOR_TOKEN, access_token, ...nuvem.segredos.values(), ...[...nuvem.webhooks.values()].map((w) => w.segredo)].join("|")),
    "um bilhete": /bilhete-sintetico/,
  };
  for (const f of readdirSync(process.env.E2E_LOGS).filter((f) => /^(funcao-|site\.log|proxy-)/.test(f))) {
    const registo = readFileSync(path.join(process.env.E2E_LOGS, f), "utf8");
    for (const [o_que, x] of Object.entries(proibido)) verifica(!x.test(registo), `${f} tem ${o_que}`);
  }
  igual(nuvem.estranhos, [], "pedidos que a nuvem a fingir não conhece");
  nota(`${nuvem.pedidosIA.length} pedidos à IA a fingir por voz, ${nuvem.escritos.length} por escrito; ${nuvem.pedidosElevenLabs.length} à ElevenLabs a fingir`);
  await p.close();
}

// ---------------------------------------------------------------------------------------
// Dois passos: o ataque. Alguém com o e-mail (ou a palavra-passe) do piloto A, que tem 2FA, faz só
// o primeiro passo, apaga os fatores do cookie, que está no browser dele, e tenta abrir a conta.
// ---------------------------------------------------------------------------------------

/** Um browser novo com o primeiro passo feito, por um link pedido ao Auth com a chave de serviço (o
 *  site só envia 5 por hora a cada e-mail, e os outros passos já os gastam). */
async function soPrimeiroPasso(email) {
  const r = await fetch(`${SB}/auth/v1/admin/generate_link`, {
    method: "POST", headers: { apikey: SR, Authorization: `Bearer ${SR}`, "Content-Type": "application/json" }, body: JSON.stringify({ type: "magiclink", email }),
  });
  const { hashed_token: hash } = await r.json();
  verifica(r.ok && hash, `generate_link: ${r.status}`);
  const ctx = await novoContexto();
  const p = await ctx.newPage();
  await p.goto(`${SITE}/pt/auth/confirmar?token_hash=${hash}`, { waitUntil: "networkidle" });
  await Promise.all([p.waitForURL((u) => !u.pathname.includes("/auth/confirmar")), p.click("button[type=submit]")]);
  await p.close();
  return ctx;
}

/** Outro browser com a sessão deste, com os fatores que se quiser escritos no cookie. */
async function comFatores(ctx, factors) {
  const sessao = await sessaoDosCookies(ctx);
  const partes = (await ctx.cookies()).filter((c) => /^sb-.*-auth-token(\.\d+)?$/.test(c.name))
    .sort((a, b) => a.name.localeCompare(b.name, "en", { numeric: true }));
  const valor = `base64-${Buffer.from(JSON.stringify({ ...sessao, user: { ...sessao.user, factors } })).toString("base64url")}`;
  const tamanho = Math.ceil(valor.length / partes.length);
  const outro = await novoContexto();
  await outro.addCookies(partes.map((c, i) => ({ ...c, value: valor.slice(i * tamanho, (i + 1) * tamanho) })));
  verifica(JSON.stringify((await sessaoDosCookies(outro)).user.factors) === JSON.stringify(factors), "o cookie mexido não ficou como se queria");
  return outro;
}

/** O primeiro pedido que a página faz ao servidor (uma ação do Next) ao fazer isto, sem o deixar sair, para
 *  outro browser o repetir. Abrir uma página já faz um (dá o módulo por visto): abre-se antes. */
async function gravarAcao(page, fazer) {
  let gravado = null;
  const apanhar = async (rota) => {
    const q = rota.request();
    if (!q.headers()["next-action"]) return rota.continue();
    const { accept, "content-type": tipo, "next-action": acao, "next-router-state-tree": arvore } = q.headers();
    gravado ??= { url: q.url(), headers: { accept, "content-type": tipo, "next-action": acao, ...(arvore ? { "next-router-state-tree": arvore } : {}), origin: SITE }, data: q.postDataBuffer() };
    return rota.abort();
  };
  await page.route("**/*", apanhar);
  await fazer();
  for (let i = 0; i < 50 && !gravado; i++) await page.waitForTimeout(100);
  await page.unroute("**/*", apanhar);
  verifica(gravado, "a página não pediu nada ao servidor");
  return gravado;
}
const repetir = (ctx, { url, headers, data }) => ctx.request.post(url, { headers, data, maxRedirects: 0 });
/** Para onde uma ação mandou o browser ("/pt/…?x=1;push" → "/pt/…"). */
const para = (r) => (r.headers()["x-action-redirect"] ?? r.headers().location ?? "").split(/[?;]/)[0];

/** Junta tudo o que falhar num passo com muitas coisas para conferir, em vez de parar na primeira. */
function conferencia() {
  const maus = [];
  return {
    igual(onde, visto, certo) {
      if (JSON.stringify(visto) !== JSON.stringify(certo)) maus.push(`${onde}: ${JSON.stringify(visto)} (devia ser ${JSON.stringify(certo)})`);
    },
    fim(titulo) {
      maus.forEach((m) => nota(m));
      verifica(maus.length === 0, `${titulo} (${maus.length}): ${maus.join(" | ")}`);
    },
  };
}

const api = async (token, metodo, caminho, corpo) => {
  const r = await fetch(`${SB}/${caminho}`, {
    method: metodo, headers: { apikey: ANON, Authorization: `Bearer ${token}`, "Content-Type": "application/json" }, body: corpo === undefined ? undefined : JSON.stringify(corpo),
  });
  return { status: r.status, corpo: await r.json().catch(() => null) };
};

const nivel = (token) => JSON.parse(Buffer.from(token.split(".")[1], "base64url").toString("utf8")).aal;

// Um PC como a app do Windows o liga e usa: o código escrito no site, e daí em diante só a sessão dele.
/** Liga um PC à conta que está nesta página do site e devolve a sessão que a app recebeu. */
async function ligarPc(page) {
  const ligarApp = (corpo) => api(ANON, "POST", "functions/v1/ligar-app", corpo);
  const pedido = await ligarApp({ acao: "pedir", versao: "0.2.2" });
  verifica(pedido.status === 201, `ligar-app: ${pedido.status}`);
  await abrir(page, "/pt/ligar");
  await page.fill("input[name=codigo]", pedido.corpo.user_code);
  await page.getByRole("button", { name: "Continuar" }).click();
  await page.getByRole("button", { name: "Sim, é o meu PC" }).click();
  await page.getByText("PC ligado. Já podes voltar à app.").waitFor({ timeout: 10_000 });
  const sessao = (await ligarApp({ acao: "verificar", device_code: pedido.corpo.device_code })).corpo;
  // A sessão da app nasce só com o primeiro passo, mas foi preciso fazer os dois no site.
  verifica(sessao?.access_token && nivel(sessao.access_token) === "aal1", "a app não recebeu a sessão");
  return sessao;
}
const renovarPc = (pc) => api(ANON, "POST", "auth/v1/token?grant_type=refresh_token", { refresh_token: pc.refresh_token });
/** O PC lê as sessões do piloto e envia uma, com as voltas e o ficheiro da telemetria. */
async function enviarDoPc({ access_token: token }, userId) {
  const lidas = await api(token, "GET", "rest/v1/sessions?select=id&limit=1");
  verifica(lidas.status === 200 && lidas.corpo.length === 1, `o PC não lê as sessões: ${lidas.status}`);
  const id = await criarSessao(token, [83_000, 82_500]);
  const r = await fetch(`${SB}/storage/v1/object/laps/${userId}/${id}/1.zst`, {
    method: "POST", headers: { apikey: ANON, Authorization: `Bearer ${token}`, "Content-Type": "application/octet-stream" }, body: ficheiro(simular({}), { numero: 1 }),
  });
  verifica(r.status === 200, `o PC não envia a telemetria: ${r.status}`);
}

let mensagemVoz = null;
let clipA = null;
await passo("dois-passos-preparar", "Dois passos: o que o piloto A tem na conta (dados SINTÉTICOS)", async () => {
  const { token, user: { id: eu } } = await tokenDaSessao(ctxA);
  [{ id: mensagemVoz }] = await rest(SR, "POST", "debrief_mensagens", { session_id: sessaoA, user_id: eu, papel: "engenheiro", texto: "Trava mais cedo na curva 4." });
  [{ id: clipA }] = await rest(SR, "POST", "clips", { user_id: eu, momento: "volta-recorde", tamanho_bytes: 16, duracao_ms: 1000, gravado_em: new Date().toISOString(), estado: "enviado", enviado_em: new Date().toISOString() });
  const r = await fetch(`${SB}/storage/v1/object/clips/${eu}/${clipA}.mp4`, {
    method: "POST", headers: { apikey: SR, Authorization: `Bearer ${SR}`, "Content-Type": "video/mp4" }, body: Buffer.alloc(16),
  });
  verifica(r.ok, `Storage: ${r.status} ${await r.text()}`);
  // O que a função resumo-sessao e a app escreveriam: a licença e o resumo por especialista.
  await rest(SR, "POST", "licenses?on_conflict=user_id", { user_id: eu }, { Prefer: "resolution=merge-duplicates" });
  const { equipa } = JSON.parse(readFileSync(new URL("../src/lib/equipa-exemplo.json", import.meta.url), "utf8"));
  await rest(token, "POST", "sessao_equipa", { session_id: sessaoA, resumo: equipa }, { Prefer: "return=minimal" });
}, { depende: ["sessao", "admin"] });

await passo("dois-passos-paginas", "Dois passos: sem os fatores no cookie, nenhuma página nem rota da conta abre", async () => {
  const primeiro = await soPrimeiroPasso(PILOTO_A.email);
  const falso = await comFatores(primeiro, []);
  const c = conferencia();
  // Todas as páginas da conta (as que houver na pasta) e as outras que são de quem tem conta.
  const paginas = readdirSync(new URL("../src/app/[lang]/conta/", import.meta.url), { recursive: true, encoding: "utf8" })
    .filter((f) => /(^|\/)page\.tsx$/.test(f)).map((f) => `/pt/conta/${f.replace(/\/?page\.tsx$/, "")}`.replace(/\/$/, "").replace("[id]", sessaoA));
  verifica(paginas.length >= 24, `só ${paginas.length} páginas da conta`);
  for (const pg of [...paginas, "/pt/ligar", "/pt/aceitar-termos", "/pt/registo", "/pt/biblioteca/voltas"]) {
    const r = await falso.request.get(SITE + pg, { maxRedirects: 0 });
    c.igual(pg, [r.status(), (r.headers().location ?? "").split("?")[0]], [307, "/pt/entrar/2fa"]);
    c.igual(`${pg} mostra o nome do piloto`, (await r.text()).includes(PILOTO_A.nome_publico), false);
  }
  // Públicas: abrem, mas como a quem não entrou (nada do piloto, e o caminho para fazer o código).
  for (const pg of [`/pt/biblioteca/${setupId}`, "/pt/biblioteca/ficheiro", "/pt/biblioteca?nivel=meu"]) {
    const html = await (await falso.request.get(SITE + pg)).text();
    c.igual(pg, [html.includes("/pt/entrar/2fa?seguinte="), html.includes("Retirar da biblioteca")], [true, false]);
  }
  // O Super Admin não existe; e a moldura das páginas não diz de quem é a conta.
  const admin = await falso.request.get(`${SITE}/pt/admin/relatorios`);
  c.igual("/pt/admin/relatorios", [admin.status(), /"nome":"Teste"|>Teste</.test((await admin.text()).replaceAll("\\", ""))], [404, false]);
  // As rotas: imagens e números que as páginas pedem.
  const rota = async (caminho) => {
    const r = await falso.request.get(SITE + caminho, { headers: { "sec-fetch-site": "same-origin" }, maxRedirects: 0 });
    return [r.status(), (r.headers()["content-type"] ?? "").includes("json") ? (await r.json()).erro : null];
  };
  c.igual("cartão do convite", await rota("/pt/conta/convites/cartao/4x5"), [401, null]);
  c.igual("cartão de um feito", await rota("/pt/conta/convites/feito/4x5?tipo=licenca&id=nivel"), [401, null]);
  c.igual("cartão do desafio", await rota("/pt/conta/desafio-semanal/cartao/1"), [401, null]);
  c.igual("modo avançado", await rota(`/pt/conta/sessoes/${sessaoA}/avancado`), [403, "2fa"]);
  c.igual("extras da volta", await rota(`/pt/conta/sessoes/${sessaoA}/avancado/extras`), [403, "2fa"]);
  c.igual("voz do debrief", await rota(`/pt/conta/sessoes/${sessaoA}/debrief/voz?m=${mensagemVoz}`), [403, "2fa"]);
  c.igual("conversa por voz: pode falar?", await rota(`/pt/conta/sessoes/${sessaoA}/debrief/conversa`), [401, "sessao"]);
  c.igual("conversa por voz: até onde ia", await rota(`/pt/conta/sessoes/${sessaoA}/debrief/conversa?chamada=${CHAMADA}`), [401, "sessao"]);
  for (const corpo of [{ acao: "ligar", lingua: "pt-PT", aviso: AVISO_CONVERSA }, { acao: "religar", chamada: CHAMADA }, { acao: "fechar", chamada: CHAMADA }]) {
    const r = await falso.request.post(`${SITE}/pt/conta/sessoes/${sessaoA}/debrief/conversa`, { data: corpo, headers: { Origin: SITE, "sec-fetch-site": "same-origin" } });
    c.igual(`conversa por voz: ${corpo.acao}`, [r.status(), (await r.json()).erro], [401, "sessao"]);
  }
  c.igual("amostra da voz (Super Admin)", await rota("/pt/admin/voz/amostra?lingua=pt-PT&voz=AAAAAAAAAAAA"), [404, null]);
  const exportar = await falso.request.post(`${SITE}/pt/conta/exportar/ficheiro`, { form: { formato: "json", parte: "conta", pagina: "0" }, headers: { Origin: SITE }, maxRedirects: 0 });
  c.igual("exportar os dados", [exportar.status(), (exportar.headers().location ?? "").split("?")[0]], [303, "/pt/entrar/2fa"]);
  // Nenhuma destas passa por a rota estar partida: com os dois passos, abrem.
  for (const [caminho, certo] of [["/pt/conta/convites/cartao/4x5", 200], [`/pt/conta/sessoes/${sessaoA}/avancado`, 200], [`/pt/conta/sessoes/${sessaoA}/avancado/extras`, 200], [`/pt/conta/sessoes/${sessaoA}/debrief/conversa`, 200], [`/pt/conta/sessoes/${sessaoA}`, 200]]) {
    c.igual(`${caminho} com os dois passos`, (await ctxA.request.get(SITE + caminho, { maxRedirects: 0 })).status(), certo);
  }
  c.fim("o segundo passo não foi pedido");

  // A página do código aparece (sem andar às voltas), e fazê-lo abre a conta, mesmo com o cookie estragado.
  const p = await falso.newPage();
  vigiar(p);
  await abrir(p, "/pt/entrar/2fa?seguinte=/pt/conta/perfil");
  verifica(p.url().includes("/entrar/2fa"), `a página do código mandou para ${p.url()}`);
  await captura(p, "dois-passos-pede-o-codigo");
  await p.fill("input[name=codigo]", totp(segredo));
  await Promise.all([p.waitForURL((u) => u.pathname === "/pt/conta/perfil", { timeout: 15_000 }), p.click("form button[type=submit]")]);
  await p.waitForLoadState("networkidle");
  verifica(await p.locator("input[name=apelido]").inputValue() === "Sintético Dois", "depois do código, o perfil não abriu");
  verifica(await p.locator("header").getByText("Teste").count() > 0, "depois do código, a moldura ficou sem o nome");
  await captura(p, "dois-passos-depois-do-codigo");
  await falso.close();
  await primeiro.close();
}, { depende: ["admin", "sessao", "partilhar", "dois-passos-preparar"] });

await passo("dois-passos-acoes", "Dois passos: sem os fatores no cookie, nenhuma ação da conta se faz", async () => {
  const primeiro = await soPrimeiroPasso(PILOTO_A.email);
  const falso = await comFatores(primeiro, []);
  const { id: eu } = (await tokenDaSessao(ctxA)).user;
  const c = conferencia();
  // Cada uma grava-se na página, com os dois passos feitos, e repete-se com o cookie do ataque.
  await abrir(pa, "/pt/conta/clips");
  const favorito = await gravarAcao(pa, () => pa.locator("form:has(input[name=favorito]) button[type=submit]").first().click());
  c.igual("marcar um clip", para(await repetir(falso, favorito)), "/pt/entrar/2fa");
  c.igual("marcar um clip (na base de dados)", (await rest(SR, "GET", `clips?select=favorito&id=eq.${clipA}`))[0].favorito, false);

  // Um PC a ligar-se: ver o código do pedido (com um carácter que não existe: antes de perguntar à base de dados).
  await abrir(pa, "/pt/ligar");
  const ligar = await gravarAcao(pa, async () => {
    await pa.fill("input[name=codigo]", "ZZZZZZZZ");
    await pa.getByRole("button", { name: "Continuar" }).click();
  });
  ligar.data = Buffer.from(ligar.data.toString("latin1").replace("ZZZZZZZZ", "ZZZZZZZ0"), "latin1");
  c.igual("ligar um PC", /"erro":"(\w+)"/.exec(await (await repetir(falso, ligar)).text())?.[1], "precisa2fa");

  // Os avisos por ler e o módulo aberto (o sino e o número no Hub) ficam como estavam.
  const [{ id: aviso }] = await rest(SR, "POST", "avisos", { user_id: eu, tipo: "equipa_entrou", modulo: "equipa", dados: {} });
  const visto = async () => (await rest(SR, "GET", `modulos_vistos?select=visto_em&modulo=eq.licenca&user_id=eq.${eu}`))[0]?.visto_em ?? null;
  const modulo = await gravarAcao(pa, () => abrir(pa, "/pt/conta/licenca"));
  const antes = await visto();
  await repetir(falso, modulo);
  c.igual("dar um módulo por visto", await visto(), antes);
  await abrir(pa, "/pt/conta");
  const sino = await gravarAcao(pa, () => pa.getByRole("button", { name: /^Avisos/ }).click());
  await repetir(falso, sino);
  c.igual("dar os avisos por lidos", (await rest(SR, "GET", `avisos?select=lido_em&id=eq.${aviso}`))[0].lido_em, null);

  // Com os dois passos a mesma repetição faz-se: não era o pedido que estava estragado.
  await repetir(ctxA, sino);
  c.igual("os avisos, com os dois passos", (await rest(SR, "GET", `avisos?select=lido_em&id=eq.${aviso}`))[0].lido_em !== null, true);
  c.igual("o clip, com os dois passos", para(await repetir(ctxA, favorito)), "/pt/conta/clips");
  c.igual("o clip na base de dados", (await rest(SR, "GET", `clips?select=favorito&id=eq.${clipA}`))[0].favorito, true);
  c.fim("ações feitas sem o segundo passo");
  await falso.close();
  await primeiro.close();
}, { depende: ["admin", "sessao", "dois-passos-preparar"] });

await passo("dois-passos-sessao-trocada", "Dois passos: a sessão que muda a meio do pedido não abre a conta de quem os tem", async () => {
  // Quem ataca tem uma conta sua (o piloto B) e só o primeiro passo do piloto A. Põe no mesmo cookie o
  // token da sua e o que renova a do A, a acabar mesmo a meio do pedido: a guarda confirma o B, e quem
  // voltasse a ler o cookie depois dela renovava a sessão e seguia como A.
  const primeiro = await soPrimeiroPasso(PILOTO_A.email);
  const [doA, doB] = [await sessaoDosCookies(primeiro), await sessaoDosCookies(ctxB)];
  const nomes = (await primeiro.cookies()).filter((x) => /^sb-.*-auth-token(\.\d+)?$/.test(x.name)).map((x) => x.name.replace(/\.\d+$/, ""));
  /** Os cookies com esta sessão, em pedaços como os da biblioteca. */
  const cookie = (sessao) => {
    const v = `base64-${Buffer.from(JSON.stringify(sessao)).toString("base64url")}`;
    return v.match(/.{1,3000}/g).map((p, i) => `${nomes[0]}.${i}=${p}`).join("; ");
  };
  const MARGEM_MS = 90_000; // a biblioteca do Supabase renova quando faltam menos de 90 s
  const pedir = async (alvo, daquiA) => {
    const c = cookie({ ...doB, refresh_token: doA.refresh_token, user: doA.user, expires_at: (Date.now() + MARGEM_MS + daquiA) / 1000 });
    const r = await fetch(alvo.url, {
      method: alvo.data ? "POST" : "GET", headers: { ...alvo.headers, cookie: c }, body: alvo.data, redirect: "manual",
    });
    return { texto: await r.text(), onde: (r.headers.get("x-action-redirect") ?? r.headers.get("location") ?? "").split(";")[0], status: r.status };
  };

  // O que só o piloto A vê (ou faz): o código de convite dele e o da equipa.
  const { token: completo } = await tokenDaSessao(ctxA);
  const codigoDoA = (await api(completo, "POST", "rest/v1/rpc/meu_convite", {})).corpo;
  verifica(typeof codigoDoA === "string" && codigoDoA.length >= 6, `meu_convite: ${JSON.stringify(codigoDoA)}`);
  const [{ id: equipaA }] = await rest(SR, "GET", `teams?select=id&owner_id=eq.${doA.user.id}`);
  const convites = async () => (await rest(SR, "GET", `convites_equipa?select=codigo&team_id=eq.${equipaA}`)).map((x) => x.codigo);
  await abrir(pa, "/pt/conta/minha-equipa");
  const criar = await gravarAcao(pa, () => pa.getByRole("button", { name: "Criar convite" }).first().click());
  const antes = await convites();

  const c = conferencia();
  const alvos = [
    ["página com o código de convite", { url: `${SITE}/pt/conta/convites` }],
    ["página da equipa", { url: `${SITE}/pt/conta/minha-equipa` }],
    ["ação de criar um convite", criar],
  ];
  for (const [nome, alvo] of alvos) {
    // Primeiro à larga (um pedido normal do B diz quanto demora), para saber em que altura do pedido se
    // confirma a sessão; depois, de milissegundo em milissegundo a partir daí.
    const t0 = Date.now();
    await pedir(alvo, 3_600_000);
    const ms = Date.now() - t0;
    const vistos = { b: 0, codigo: 0, a: 0 };
    let guarda = 0;
    const ver = async (daquiA) => {
      const r = await pedir(alvo, daquiA);
      if (r.onde.includes("/entrar/2fa")) { // renovou antes da guarda: é o A, e falta-lhe o código
        vistos.codigo++;
        guarda = Math.max(guarda, daquiA);
      } else if (r.texto.includes(codigoDoA) || antes.some((x) => r.texto.includes(x)) || r.onde.includes("ok=")) vistos.a++;
      else vistos.b++;
    };
    for (let i = 0; i < 30; i++) await ver((i / 30) * (ms * 1.5 + 60));
    for (let i = -5; i < 45; i++) await ver(guarda + i);
    nota(`${nome} (${ms} ms): ${JSON.stringify(vistos)}`);
    c.igual(`${nome}: respostas com a conta do A`, vistos.a, 0);
    // Sem nenhum de cada lado, os pedidos não passaram pela altura que interessa.
    c.igual(`${nome}: a sessão mudou antes e depois da guarda`, vistos.codigo > 0 && vistos.b > 0, true);
  }
  c.igual("convites da equipa do A", await convites(), antes);
  c.fim("a sessão trocada a meio abriu a conta do piloto A");
  await primeiro.close();
}, { depende: ["admin", "equipa", "dois-passos-acoes"] });

await passo("dois-passos-termos", "Voz do debrief: pede os Termos de agora, como as páginas", async () => {
  const { id: eu } = (await tokenDaSessao(ctxA)).user;
  const voz = async () => {
    const r = await ctxA.request.get(`${SITE}/pt/conta/sessoes/${sessaoA}/debrief/voz?m=${mensagemVoz}`, { headers: { "sec-fetch-site": "same-origin" } });
    return [r.status(), (await r.json()).erro];
  };
  const versao = async () => (await rest(SR, "GET", `profiles?select=termos_versao&id=eq.${eu}`))[0].termos_versao;
  const atual = await versao();
  await abrir(pa, `/pt/conta/sessoes/${sessaoA}`);
  try {
    // Sai uma versão nova dos Termos com a página aberta: aqui, a que ele aceitou passa a ser antiga.
    await rest(SR, "PATCH", `profiles?id=eq.${eu}`, { termos_versao: "2020-01-01" });
    const vista = await voz();
    verifica(JSON.stringify(vista) === '[403,"termos"]', `a voz sem os Termos de agora: ${JSON.stringify(vista)}`);
    await pa.getByRole("button", { name: "Ouvir a resposta 1 do engenheiro" }).click();
    await pa.getByText("Primeiro aceita os novos Termos. Atualiza a página para os veres.").waitFor({ timeout: 10_000 });
    await captura(pa, "voz-termos");
    // Ao atualizar, a página dos Termos. Aceitá-los também é só com os dois passos.
    await pa.reload({ waitUntil: "networkidle" });
    verifica(pa.url().includes("/pt/aceitar-termos"), `atualizar mandou para ${pa.url()}`);
    const aceitar = await gravarAcao(pa, async () => {
      await pa.check("input[name=aceito]");
      await pa.click("main form button[type=submit]");
    });
    const primeiro = await soPrimeiroPasso(PILOTO_A.email);
    const falso = await comFatores(primeiro, []);
    await repetir(falso, aceitar);
    verifica(await versao() === "2020-01-01", "os Termos foram aceites sem o segundo passo");
    await falso.close();
    await primeiro.close();
    await abrir(pa, `/pt/aceitar-termos?seguinte=/pt/conta/sessoes/${sessaoA}`);
    await pa.check("input[name=aceito]");
    await Promise.all([pa.waitForURL((u) => u.pathname.startsWith("/pt/conta/sessoes/"), { timeout: 15_000 }), pa.click("main form button[type=submit]")]);
    verifica(await versao() === atual, `versão aceite: ${await versao()}`);
    // Aceites, a voz volta a ser pedida (aqui sem ElevenLabs: a função diz que não está disponível).
    const depois = await voz();
    verifica(!["termos", "2fa", "sessao"].includes(depois[1]), `a voz com tudo feito: ${JSON.stringify(depois)}`);
    nota(`voz com tudo feito: ${JSON.stringify(depois)}`);
  } finally {
    // Os passos seguintes usam o piloto A com os Termos aceites, mesmo que este falhe.
    await rest(SR, "PATCH", `profiles?id=eq.${eu}`, { termos_versao: atual });
  }
}, { depende: ["admin", "equipa", "sessao", "dois-passos-preparar"] });

await passo("dois-passos-sem-2fa", "Dois passos: quem não tem 2FA não fica preso", async () => {
  // O piloto B, tal como está; e com fatores inventados no cookie, que o Auth não conhece.
  for (const ctx of [ctxB, await comFatores(ctxB, [{ id: "inventado", factor_type: "totp", status: "verified" }])]) {
    const p = await ctx.newPage();
    for (const c of ["/pt/conta/perfil", "/pt/entrar/2fa?seguinte=/pt/conta/perfil"]) {
      await abrir(p, c);
      verifica(p.url() === `${SITE}/pt/conta/perfil`, `${c}: foi para ${p.url()}`);
    }
    await p.close();
    if (ctx !== ctxB) await ctx.close();
  }
}, { depende: ["registo-b"] });

await passo("dois-passos-sem-perfil", "Dois passos: com 2FA e o registo por acabar, o código deixa continuar o registo", async () => {
  const email = `sem-perfil-${corrida}@e2e.lapsmate.test`;
  const r = await fetch(`${SB}/auth/v1/admin/users`, {
    method: "POST", headers: { apikey: SR, Authorization: `Bearer ${SR}`, "Content-Type": "application/json" }, body: JSON.stringify({ email, email_confirm: true }),
  });
  verifica(r.ok, `criar a conta: ${r.status}`);
  // O 2FA ligado pela API do Auth (o site só o liga no Super Admin).
  const antes = await soPrimeiroPasso(email);
  const { token } = await tokenDaSessao(antes);
  const fator = (await api(token, "POST", "auth/v1/factors", { factor_type: "totp", friendly_name: "e2e" })).corpo;
  const desafio = (await api(token, "POST", `auth/v1/factors/${fator.id}/challenge`, {})).corpo;
  const feito = await api(token, "POST", `auth/v1/factors/${fator.id}/verify`, { challenge_id: desafio.id, code: totp(fator.totp.secret) });
  verifica(feito.status === 200, `ligar o 2FA: ${feito.status}`);
  await antes.close();

  const ctx = await soPrimeiroPasso(email);
  const p = await ctx.newPage();
  vigiar(p);
  await abrir(p, "/pt/registo");
  verifica(p.url().includes("/pt/entrar/2fa"), `o registo mandou para ${p.url()}`);
  await p.fill("input[name=codigo]", totp(fator.totp.secret));
  await Promise.all([p.waitForURL((u) => u.pathname === "/pt/registo", { timeout: 15_000 }), p.click("form button[type=submit]")]);
  await p.locator("input[name=apelido]").waitFor({ timeout: 10_000 });
  await captura(p, "dois-passos-sem-perfil");
  await ctx.close();
}, { depende: ["admin"] });

// Com E2E_MIGRACOES_ATE, o site publicado antes da migração dos dois passos: a base de dados ainda não os pede.
// (A chave de serviço não a pode chamar: 403. Se não existir, 404.)
const TEM_DOIS_PASSOS_NA_BASE = (await fetch(`${SB}/rest/v1/rpc/falta_segundo_passo`, {
  method: "POST", headers: { apikey: SR, Authorization: `Bearer ${SR}`, "Content-Type": "application/json" }, body: "{}",
})).status !== 404;
if (!TEM_DOIS_PASSOS_NA_BASE) console.log("- dois-passos-base: não corre (sem a migração dos dois passos na base de dados)");
if (TEM_DOIS_PASSOS_NA_BASE) await passo("dois-passos-base", "Dois passos: a API da base de dados e o Storage também os pedem; a app do PC não", async () => {
  const { token: completo, user } = await tokenDaSessao(ctxA);
  const primeiro = await soPrimeiroPasso(PILOTO_A.email);
  const { token: meio } = await tokenDaSessao(primeiro);
  await primeiro.close();
  verifica(nivel(completo) === "aal2" && nivel(meio) === "aal1", `níveis: ${nivel(completo)} e ${nivel(meio)}`);
  const c = conferencia();
  const novaSessao = { jogo: "f1-25", ano_regras: 2025, pista: "pista:11", carro: "E2E sintético", tipo_sessao: "treino", condicoes: { sintetico: true } };
  const ficheiroClip = `storage/v1/object/authenticated/clips/${user.id}/${clipA}.mp4`;
  const quantas = async (token, tabela, colunas = "*") => {
    const r = await api(token, "GET", `rest/v1/${tabela}?select=${colunas}&limit=5`);
    return r.status === 200 && Array.isArray(r.corpo) ? r.corpo.length > 0 : r.status;
  };
  // Só com o primeiro passo não se lê nada do piloto nem da equipa, e não se escreve.
  for (const t of ["profiles", "addresses", "sessions", "laps", "corner_metrics", "subscriptions", "teams", "team_members", "avisos", "debrief_mensagens", "clips", "sessao_equipa", "session_summaries"]) {
    c.igual(`${t}: com os dois passos`, await quantas(completo, t), true);
    c.igual(`${t}: só com o primeiro`, await quantas(meio, t), false);
  }
  c.igual("licenses: com os dois passos", await quantas(completo, "licenses", "nivel"), true);
  c.igual("licenses: só com o primeiro", await quantas(meio, "licenses", "nivel"), false);
  // A conversa por voz: a que o Super Admin teve com o engenheiro (conversa-verdadeira).
  c.igual("debrief_chamadas: com os dois passos", await quantas(completo, "debrief_chamadas", "id"), true);
  c.igual("debrief_chamadas: só com o primeiro", await quantas(meio, "debrief_chamadas", "id"), false);
  c.igual("estado_chamada", [(await api(completo, "POST", "rest/v1/rpc/estado_chamada", {})).status, (await api(meio, "POST", "rest/v1/rpc/estado_chamada", {})).status], [200, 403]);
  c.igual("public_setups: é de todos", await quantas(meio, "public_setups", "id"), true);
  c.igual("criar uma sessão", (await api(meio, "POST", "rest/v1/sessions", novaSessao)).status, 403);
  c.igual("mudar o perfil", (await api(meio, "PATCH", `rest/v1/profiles?id=eq.${user.id}`, { nome: "Outro" })).status, 204);
  c.igual("o perfil ficou como estava", (await rest(SR, "GET", `profiles?select=nome&id=eq.${user.id}`))[0].nome, "Teste");
  const estado = async (token, caminho) => (await fetch(`${SB}/${caminho}`, { headers: { apikey: ANON, Authorization: `Bearer ${token}` } })).status;
  c.igual("um clip com os dois passos", await estado(completo, ficheiroClip), 200);
  c.igual("um clip só com o primeiro", (await estado(meio, ficheiroClip)) >= 400, true);
  c.igual("lista de ficheiros só com o primeiro", (await api(meio, "POST", "storage/v1/object/list/clips", { prefix: user.id })).corpo, []);

  // A app do Windows trabalha só com o primeiro passo, também depois de renovar a sessão.
  const pc = await ligarPc(pa);
  await enviarDoPc(pc, user.id);
  const renovada = await renovarPc(pc);
  verifica(renovada.status === 200, `renovar a sessão do PC: ${renovada.status}`);
  Object.assign(pc, renovada.corpo);
  await enviarDoPc(pc, user.id);

  // "Desligar" pede os dois passos, e fica logo desligado: 401 (a app renova, vê que acabou e guarda as
  // voltas por enviar), nunca uma recusa.
  await abrir(pa, "/pt/conta/pcs");
  const botao = pa.locator("main form:has(input[name=id]) button[type=submit]").first();
  const desligar = await gravarAcao(pa, () => botao.click());
  const outra = await soPrimeiroPasso(PILOTO_A.email);
  const falso = await comFatores(outra, []);
  c.igual("desligar um PC só com o primeiro passo", para(await repetir(falso, desligar)), "/pt/entrar/2fa");
  await falso.close();
  await outra.close();
  await abrir(pa, "/pt/conta/pcs");
  await Promise.all([pa.waitForURL(/desligado=1/), botao.click()]);
  await captura(pa, "dois-passos-pc-desligado");
  c.igual("PC desligado: ler", (await api(pc.access_token, "GET", "rest/v1/laps?select=id&limit=1")).status, 401);
  c.igual("PC desligado: enviar", (await api(pc.access_token, "POST", "rest/v1/sessions", novaSessao)).status, 401);
  c.igual("PC desligado: renovar", (await renovarPc(pc)).status, 400);
  c.fim("a base de dados não respondeu como devia");
}, { depende: ["admin", "equipa", "sessao", "especialistas", "conversa-verdadeira", "dois-passos-preparar"] });

// No fim: fecha o segundo passo do piloto A.
await passo("admin-2fa-por-fora", "Super Admin: o 2FA feito fora do site não dá acesso", async () => {
  // Com o e-mail do Super Admin (sessão só com o 1.º passo), o 2FA feito diretamente na API do Auth,
  // mesmo com um código certo, não dá acesso; e fecha o segundo passo no site.
  await ctxA.clearCookies();
  await entrarComLink(pa, "pt", PILOTO_A.email, "entrar");
  const sessao = await sessaoDosCookies(ctxA);
  const auth = async (caminho, corpo, token = sessao.access_token) => {
    const r = await fetch(`${SB}/${caminho}`, {
      method: "POST",
      headers: { apikey: ANON, Authorization: `Bearer ${token}`, "Content-Type": "application/json" },
      body: JSON.stringify(corpo),
    });
    return { status: r.status, corpo: await r.json().catch(() => null) };
  };
  const fator = sessao.user.factors.find((f) => f.status === "verified").id;
  const desafio = await auth(`auth/v1/factors/${fator}/challenge`, {});
  verifica(desafio.status === 200, `desafio direto: ${desafio.status}`);
  const feito = await auth(`auth/v1/factors/${fator}/verify`, { challenge_id: desafio.corpo.id, code: totp(segredo) });
  verifica(feito.status === 200, `o Auth devia aceitar o código certo: ${feito.status}`);
  const nivel = JSON.parse(Buffer.from(feito.corpo.access_token.split(".")[1], "base64url").toString("utf8")).aal;
  verifica(nivel === "aal2", `esperava aal2 por fora: ${nivel}`);
  const admin = await auth("rest/v1/rpc/is_super_admin", {}, feito.corpo.access_token);
  verifica(admin.status === 200 && admin.corpo === false, `2FA por fora deu Super Admin: ${JSON.stringify(admin)}`);
  // Outra sessão, agora pelo site, com um código certo: recusado enquanto o de fora puder servir.
  await ctxA.clearCookies();
  await entrarComLink(pa, "pt", PILOTO_A.email, "entrar");
  await abrir(pa, "/pt/conta");
  await pa.fill("input[name=codigo]", totp(segredo));
  await pa.click("form button[type=submit]");
  await pa.locator("#erro-2fa").waitFor({ timeout: 10_000 });
  verifica(pa.url().includes("/entrar/2fa"), "o código descoberto por fora serviu no site");
  await captura(pa, "admin-2fa-fechado");
}, { depende: ["admin"] });

await passo("telemovel", "Algumas páginas em telemóvel (390 px)", async () => {
  const ctx = await browser.newContext({ ignoreHTTPSErrors: true, deviceScaleFactor: 2, viewport: { width: 390, height: 844 }, locale: "pt-PT" });
  await ctx.addCookies(await ctxB.cookies());
  const p = await ctx.newPage();
  vigiar(p);
  for (const c of [
    "/pt", "/pt/conta", "/pt/biblioteca", "/pt/biblioteca/voltas", "/pt/conta/plano", "/pt/conta/sessoes",
    "/pt/conta/progresso", "/pt/conta/estilo", "/pt/conta/licenca",
  ]) {
    await abrir(p, c);
    const largura = await p.evaluate(() => document.documentElement.scrollWidth);
    verifica(largura <= 391, `${c}: a página é mais larga que o ecrã (${largura} px)`);
    await captura(p, `telemovel${c.replaceAll("/", "-")}`);
  }
  // Sessão com 24 microssetores: a tabela é muito mais larga do que o ecrã. Desliza dentro da
  // sua caixa, até à última coluna, e a página não (os textos sr-only das células contam).
  const { token } = await tokenDaSessao(ctxB);
  await abrir(p, `/pt/conta/sessoes/${await criarSessao(token, [84_512, 83_207, 82_455], { micro: 24 })}`);
  const [conteudo, ecra] = await p.evaluate(() => [document.documentElement.scrollWidth, innerWidth]);
  await captura(p, "telemovel-sessao-microssetores");
  verifica(conteudo <= ecra, `sessão com microssetores: a página anda para o lado a 390 px (${conteudo} > ${ecra})`);
  for (const id of ["micro-titulo", "curvas-titulo"]) {
    const caixa = p.locator(`[role=region][aria-labelledby=${id}]`);
    const ultima = caixa.locator("thead th").last();
    // "auto": com "hidden" o scrollTo também andava, mas o piloto não conseguia deslizar.
    verifica(await caixa.evaluate((e) => e.scrollWidth > e.clientWidth && getComputedStyle(e).overflowX === "auto"),
      `${id}: a tabela devia ser mais larga do que a caixa e deslizar dentro dela`);
    await caixa.evaluate((e) => e.scrollTo(e.scrollWidth, 0));
    const [daCaixa, daColuna] = [await caixa.boundingBox(), await ultima.boundingBox()];
    verifica(daColuna.x + daColuna.width <= daCaixa.x + daCaixa.width + 1, `${id}: a tabela não desliza até à última coluna`);
  }
  await ctx.close();
}, { depende: ["registo-b"] });

// No fim: liga o 2FA do piloto B e acaba com as sessões dele.
await passo("pc-ligado-2fa", "Os meus PCs: entrar no site com o código não desliga o PC, e a lista diz a verdade", async () => {
  const { token, user } = await tokenDaSessao(ctxB);
  const c = conferencia();
  const ler = async (pc) => (await api(pc.access_token, "GET", "rest/v1/profiles?select=id")).status;
  const desligado = async (quando, pc) => {
    c.igual(`${quando}: ler`, await ler(pc), 401);
    c.igual(`${quando}: enviar`, (await api(pc.access_token, "POST", "rest/v1/sessions", { jogo: "f1-25" })).status, 401);
    c.igual(`${quando}: renovar`, (await renovarPc(pc)).status, 400);
  };

  // Ligado antes de haver 2FA: ativá-lo tira-o. (O 2FA liga-se na API do Auth: o site só o liga no Super Admin.)
  const antigo = await ligarPc(pb);
  await enviarDoPc(antigo, user.id);
  // Sem 2FA, o token de um PC lê na tabela o que a página mostra, e não o id da sessão nem os fatores.
  const daTabela = async (colunas) => (await api(antigo.access_token, "GET", `rest/v1/app_dispositivos?select=${colunas}`)).status;
  c.igual("a tabela dos PCs pela API", [await daTabela("id,pais,versao_app,ligado_em"), await daTabela("session_id"), await daTabela("fatores"), await daTabela("*")], [200, 403, 403, 403]);
  const fator = (await api(token, "POST", "auth/v1/factors", { factor_type: "totp", friendly_name: "e2e" })).corpo;
  const desafio = (await api(token, "POST", `auth/v1/factors/${fator.id}/challenge`, {})).corpo;
  const feito = await api(token, "POST", `auth/v1/factors/${fator.id}/verify`, { challenge_id: desafio.id, code: totp(fator.totp.secret) });
  verifica(feito.status === 200, `ligar o 2FA: ${feito.status}`);
  await desligado("PC de antes do 2FA", antigo);

  /** Entra no site noutro browser, com o link e o código, e fica em "Os meus PCs". */
  const entrarComCodigo = async () => {
    const ctx = await soPrimeiroPasso(PILOTO_B.email);
    const p = await ctx.newPage();
    vigiar(p);
    await abrir(p, "/pt/entrar/2fa?seguinte=/pt/conta/pcs");
    await p.fill("input[name=codigo]", totp(fator.totp.secret));
    await Promise.all([p.waitForURL((u) => u.pathname === "/pt/conta/pcs", { timeout: 15_000 }), p.click("form button[type=submit]")]);
    await p.waitForLoadState("networkidle");
    return p;
  };
  const lista = async (onde, p, ligados, desligados) => {
    const botoes = (nome) => p.locator("main li").getByRole("button", { name: nome }).count();
    c.igual(`${onde}: PCs na lista, ligados e desligados`, [await botoes(/^Desligar/), await botoes(/^Tirar da lista/)], [ligados, desligados]);
    c.igual(`${onde}: explica o que fazer`, await p.locator("main li").getByText("abre a app nesse PC e liga outra vez").count(), desligados);
    c.igual(`${onde}: diz quando viu os ligados`, await p.locator("main li").getByText("Visto pela última vez a").count(), ligados);
    c.igual(`${onde}: e se a app não concordar com a lista`, await p.locator("main").getByText("A app pede para ligar outra vez, mas").count(), ligados ? 1 : 0);
  };
  let site = await entrarComCodigo();
  await lista("depois de ativar o 2FA", site, 0, 1);
  await captura(site, "pcs-de-antes-do-2fa");

  // Ligado com os dois passos: outras entradas no site com o código não o tiram, e ele continua a enviar
  // voltas com o que tinha e depois de renovar. Uma sessão do site só com o primeiro passo, essa, acaba.
  const pc = await ligarPc(site);
  await abrir(site, "/pt/conta/pcs");
  await lista("ligar outra vez tira da lista o que não tinha sessão", site, 1, 0);
  for (const vez of ["1.ª entrada", "2.ª entrada"]) {
    const meia = await soPrimeiroPasso(PILOTO_B.email);
    const daMeia = await sessaoDosCookies(meia);
    await meia.close();
    await site.context().close();
    site = await entrarComCodigo();
    await lista(vez, site, 1, 0);
    c.igual(`${vez}: outra sessão do site, só com o primeiro passo`, (await renovarPc(daMeia)).status, 400);
    await enviarDoPc(pc, user.id);
    const renovada = await renovarPc(pc);
    verifica(renovada.status === 200, `${vez}: o PC não renovou a sessão: ${renovada.status}`);
    Object.assign(pc, renovada.corpo);
    await enviarDoPc(pc, user.id);
  }
  await captura(site, "pcs-ligado-depois-do-codigo");

  // "Desligar" tira-o mesmo, e outra entrada com o código não o traz de volta.
  await Promise.all([site.waitForURL(/desligado=1/), site.getByRole("button", { name: /^Desligar/ }).click()]);
  await desligado("PC desligado no site", pc);
  await site.context().close();
  site = await entrarComCodigo();
  await desligado("PC desligado no site, depois de outra entrada", pc);
  await lista("depois de desligar", site, 0, 0);

  // Alguém copiou o token de renovação e o Auth deu por isso (um token antigo usado fora do intervalo de 10 s):
  // o PC já não renova e a lista di-lo. O token de acesso que sobra morre na entrada seguinte com o código, e
  // ligar outra vez (a seguir) tira-o da lista.
  const copiado = await ligarPc(site);
  let usado = copiado;
  for (let n = 0; n < 2; n++) usado = (await renovarPc(usado)).corpo;
  await site.waitForTimeout(11_000);
  c.igual("token de renovação antigo, usado outra vez", (await renovarPc(copiado)).status, 400);
  c.igual("PC com a sessão invalidada: ler antes do código", await ler(usado), 200);
  await abrir(site, "/pt/conta/pcs");
  await lista("sessão invalidada pelo Auth", site, 0, 1);
  await site.context().close();
  site = await entrarComCodigo();
  await desligado("PC com a sessão invalidada, depois do código", usado);
  await lista("sessão invalidada, depois do código", site, 0, 1);

  // A app a esquecer a conta acaba com a sessão dela: fica na lista como desligado, nas 4 línguas.
  const [esquecido, outro] = [await ligarPc(site), await ligarPc(site)];
  c.igual("esquecer a conta no PC", (await api(esquecido.access_token, "POST", "auth/v1/logout?scope=local", {})).status, 204);
  await desligado("conta esquecida no PC", esquecido);
  for (const l of ["en", "es", "br", "pt"]) {
    await abrir(site, `/${l}/conta/pcs`);
    await captura(site, `pcs-um-desligado-${l}`);
  }
  await lista("um ligado e um desligado", site, 1, 1);

  // Mudar a palavra-passe (só pela API do Auth: o site não as usa) desliga os PCs.
  const mudar = await api((await tokenDaSessao(site.context())).token, "PUT", "auth/v1/user", { password: randomBytes(24).toString("hex") });
  verifica(mudar.status === 200, `mudar a palavra-passe: ${mudar.status}`);
  await desligado("palavra-passe mudada", outro);
  await abrir(site, "/pt/conta/pcs");
  await lista("depois de mudar a palavra-passe", site, 0, 2);
  for (let n = 0; n < 2; n++) {
    await abrir(site, "/pt/conta/pcs");
    await Promise.all([site.waitForURL(/tirado=1/), site.getByRole("button", { name: /^Tirar da lista/ }).first().click()]);
  }
  await site.waitForLoadState("networkidle");
  await lista("tirados da lista", site, 0, 0);
  verifica(await site.getByText("PC tirado da lista.").isVisible(), "a página não diz que tirou o PC da lista");
  await site.context().close();
  c.fim("os PCs ligados não ficaram como deviam");
}, { depende: ["registo-b", "equipa"] });

const resultado = { quando: new Date().toISOString(), passos };
writeFileSync(path.join(RES, "resultado.json"), JSON.stringify(resultado, null, 2));
writeFileSync(path.join(RES, "relatorio.html"), relatorio(resultado));
await browser.close();
const maus = passos.filter((p) => p.estado !== "ok");
console.log(`\n${passos.length - maus.length}/${passos.length} passos ok`);
process.exit(maus.length ? 1 : 0);

function relatorio({ quando, passos }) {
  const esc = (t) => String(t).replace(/[&<>"]/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" })[c]);
  // O token do link do e-mail não fica no relatório.
  const url = semToken;
  const ok = passos.filter((p) => p.estado === "ok").length;
  const cor = { ok: "#1f7a3a", falhou: "#b3261e", saltado: "#8a6d00" };
  const linhas = passos.map((p) => `
  <section id="${esc(p.id)}">
    <h2><span class="estado" style="background:${cor[p.estado]}">${esc(p.estado)}</span> ${esc(p.titulo)}</h2>
    <p class="meta">${esc(p.id)} · ${(p.ms / 1000).toFixed(1)} s</p>
    ${p.erro ? `<pre>${esc(p.erro)}</pre>` : ""}
    ${p.notas.length ? `<ul>${p.notas.map((n) => `<li>${esc(n)}</li>`).join("")}</ul>` : ""}
    <div class="grelha">${p.capturas.map((c) => `
      <figure><a href="${esc(c.f)}"><img loading="lazy" src="${esc(c.f)}" alt="${esc(c.nome)}"></a>
      <figcaption>${esc(c.nome)}<br><code>${esc(url(c.url))}</code></figcaption></figure>`).join("")}
    </div>
  </section>`).join("");
  return `<!doctype html><html lang="pt-PT"><head><meta charset="utf-8">
<meta name="viewport" content="width=device-width,initial-scale=1"><title>Testes ponta a ponta</title>
<style>
body{font-family:system-ui,sans-serif;margin:0 auto;max-width:1200px;padding:16px;background:#faf7f2;color:#1d1b18}
h1{margin:.2em 0}.estado{color:#fff;padding:2px 8px;border-radius:4px;font-size:.8em;text-transform:uppercase}
section{border-top:1px solid #ccc;padding:8px 0}.meta{color:#666;margin:0}pre{background:#fff1f0;padding:8px;overflow:auto}
.grelha{display:grid;grid-template-columns:repeat(auto-fill,minmax(220px,1fr));gap:12px}
figure{margin:0}img{width:100%;border:1px solid #ddd;background:#fff}figcaption{font-size:.8em;color:#444}
code{word-break:break-all}
</style></head><body>
<h1>Testes ponta a ponta do site</h1>
<p>${ok}/${passos.length} passos ok · ${esc(quando)} · ambiente local (Supabase em Docker), contas de teste e dados <strong>sintéticos</strong>.</p>
<ul>${passos.map((p) => `<li><a href="#${esc(p.id)}">${esc(p.titulo)}</a> — ${esc(p.estado)}</li>`).join("")}</ul>
${linhas}
</body></html>`;
}
