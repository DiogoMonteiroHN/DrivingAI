// Testes ponta a ponta do site (Playwright + Chromium), contra o ambiente local montado por
// scripts/e2e.sh. Contas de teste criadas na hora (e-mails @e2e.lapsmate.test, apanhados
// pelo Mailpit); sessões e voltas SINTÉTICAS (carro "E2E sintético", condicoes.sintetico).
// Nunca correr contra produção: recusa-se se o Supabase não for localhost.
//
// Resultado: capturas a 2x em $E2E_RESULTADOS e relatorio.html com cada passo.

import { createRequire } from "node:module";
import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { createHmac } from "node:crypto";
import path from "node:path";
import { gunzipSync } from "node:zlib";
import { ficheiroExtras, linhaDoCarro, quadro, seguraMudanca } from "./extras-sinteticos.mjs";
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
async function abrir(page, caminho, { estado = 200 } = {}) {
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
async function linkDoEmail(email, depoisDe = 0) {
  for (let i = 0; i < 60; i++) {
    const r = await fetch(`${MAIL}/api/v1/search?query=${encodeURIComponent(`to:"${email}"`)}`);
    const j = await r.json();
    const m = (j.messages ?? []).find((x) => Date.parse(x.Created) > depoisDe);
    if (m) {
      const msg = await (await fetch(`${MAIL}/api/v1/message/${m.ID}`)).json();
      const href = /href="([^"]+)"/.exec(msg.HTML ?? "")?.[1];
      verifica(href, "e-mail sem link");
      return href.replaceAll("&amp;", "&");
    }
    await new Promise((r) => setTimeout(r, 500));
  }
  throw new Error(`nenhum e-mail para ${email}`);
}

/** Pede o link (em /entrar ou /registo), abre-o e carrega em Continuar. */
async function entrarComLink(page, lang, email, onde = "entrar", nomeCaptura = null) {
  const antes = Date.now() - 1000;
  await abrir(page, `/${lang}/${onde}`);
  await page.fill("input[name=email]", email);
  await page.click("button[type=submit]");
  await page.waitForSelector("[role=status], .text-verde, p:has-text('@')", { timeout: 10_000 }).catch(() => {});
  if (nomeCaptura) await captura(page, `${nomeCaptura}-link-enviado`);
  const link = await linkDoEmail(email, antes);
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
const browser = await chromium.launch();
const novoContexto = () =>
  browser.newContext({ ignoreHTTPSErrors: true, deviceScaleFactor: 2, viewport: { width: 1280, height: 800 }, locale: "pt-PT" });

const ctxA = await novoContexto();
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
    "Melhor volta: a 13, em 1:24,000 (entre 11 voltas válidas com tempo).", "A curva 8 é onde costumas perder mais tempo", "4 contactos.", "2 penalizações; o motivo não ficou gravado. 1 saída de pista.",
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

await passo("admin", "Super Admin: 2FA (TOTP), código de arranque e páginas do Super Admin", async () => {
  verifica(CODIGO_ADMIN, "falta E2E_PRIMEIRO_ADMIN_CODIGO");
  await abrir(pa, "/pt/admin/primeiro");
  await captura(pa, "admin-primeiro");
  await pa.getByRole("button", { name: "Ativar o 2FA" }).click();
  const segredo = (await pa.locator("code").first().innerText({ timeout: 10_000 })).trim();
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
  for (const pg of ["relatorios", "pagamentos", "empresa", "custos", "extras", "linguas", "desafios", "campeonatos", "avaliacoes", "beta", "voz", "ia"]) {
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
}, { depende: ["registo"] });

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
