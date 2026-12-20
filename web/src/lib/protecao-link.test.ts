// node --experimental-strip-types --test web/src/lib/protecao-link.test.ts
import { test } from "node:test";
import assert from "node:assert/strict";
import { chaveLimite, emailParaLimite, ipDoPedido, protecao, tokenCaptcha } from "./protecao-link.ts";

const h = (o: Record<string, string>) => ({ get: (k: string) => o[k] ?? null });
const SEGREDO = "x".repeat(32);

test("em produção, sem chave ou sem segredo, o envio recusa-se", () => {
  assert.equal(protecao({ VERCEL_ENV: "production" }).indisponivel, true);
  assert.equal(protecao({ VERCEL_ENV: "production", TURNSTILE_SITE_KEY: "0x4AAAAAAAabc" }).indisponivel, true);
  assert.equal(protecao({ VERCEL_ENV: "production", IP_HASH_SECRET: SEGREDO }).indisponivel, true);
  assert.equal(protecao({ VERCEL_ENV: "production", TURNSTILE_SITE_KEY: "0x4AAAAAAAabc", IP_HASH_SECRET: "curto" }).indisponivel, true);
  const ok = protecao({ VERCEL_ENV: "production", TURNSTILE_SITE_KEY: "0x4AAAAAAAabc", IP_HASH_SECRET: SEGREDO });
  assert.deepEqual(ok, { chaveSite: "0x4AAAAAAAabc", segredoLimites: SEGREDO, obrigatoria: true, indisponivel: false });
  // Fora da Vercel (sem VERCEL_ENV), NODE_ENV=production também é produção.
  assert.equal(protecao({ NODE_ENV: "production" }).indisponivel, true);
  assert.equal(protecao({ NODE_ENV: "production", PROTECAO_LINK: "desligada" }).indisponivel, false);
  // Na Vercel manda o VERCEL_ENV (o PROTECAO_LINK não desliga produção).
  assert.equal(protecao({ VERCEL_ENV: "production", NODE_ENV: "production", PROTECAO_LINK: "desligada" }).indisponivel, true);
});

test("fora de produção, o que falta é saltado", () => {
  assert.deepEqual(protecao({}), { chaveSite: null, segredoLimites: null, obrigatoria: false, indisponivel: false });
  assert.equal(protecao({ VERCEL_ENV: "preview", NODE_ENV: "production" }).indisponivel, false);
  assert.equal(protecao({ NODE_ENV: "development" }).indisponivel, false);
  // Chave com caracteres estranhos não vai para o HTML.
  assert.equal(protecao({ TURNSTILE_SITE_KEY: "\"><script>" }).chaveSite, null);
});

test("IP: na Vercel só o x-real-ip; o x-forwarded-for do cliente não conta", () => {
  const vercel = { VERCEL: "1" };
  assert.equal(ipDoPedido(h({ "x-real-ip": "85.240.1.2", "x-forwarded-for": "1.1.1.1" }), vercel), "85.240.1.2");
  assert.equal(ipDoPedido(h({ "x-forwarded-for": "1.1.1.1" }), vercel), "sem-ip");
  assert.equal(ipDoPedido(h({ "x-vercel-forwarded-for": "85.240.1.3" }), vercel), "85.240.1.3");
  // Fora da Vercel, o último (o do proxy), nunca o primeiro (escrito pelo cliente).
  assert.equal(ipDoPedido(h({ "x-forwarded-for": "1.1.1.1, 85.240.1.2" }), {}), "85.240.1.2");
  assert.equal(ipDoPedido(h({}), {}), "sem-ip");
  assert.equal(ipDoPedido(h({ "x-forwarded-for": "<script>" }), {}), "sem-ip");
});

test("IP: IPv4 dentro de IPv6 e IPv6 pelo /64", () => {
  const v = { VERCEL: "1" };
  assert.equal(ipDoPedido(h({ "x-real-ip": "::ffff:85.240.1.2" }), v), "85.240.1.2");
  assert.equal(ipDoPedido(h({ "x-real-ip": "2001:0db8:85a3:0000:1:2:3:4" }), v), "2001:db8:85a3:0::/64");
  assert.equal(ipDoPedido(h({ "x-real-ip": "2001:db8:85a3::9" }), v), "2001:db8:85a3:0::/64");
});

test("chaves dos limites: 64 hex, por tipo, por dia e por segredo", () => {
  const a = chaveLimite("email", "rui@exemplo.pt", SEGREDO, "2026-12-20");
  assert.match(a, /^[0-9a-f]{64}$/);
  assert.notEqual(a, chaveLimite("ip", "rui@exemplo.pt", SEGREDO, "2026-12-20"));
  assert.notEqual(a, chaveLimite("email", "rui@exemplo.pt", SEGREDO, "2026-12-21"));
  assert.notEqual(a, chaveLimite("email", "rui@exemplo.pt", "y".repeat(32), "2026-12-20"));
  assert.equal(a, chaveLimite("email", "rui@exemplo.pt", SEGREDO, "2026-12-20"));
});

test("token do CAPTCHA: só formato", () => {
  assert.equal(tokenCaptcha(null), null);
  assert.equal(tokenCaptcha(""), null);
  assert.equal(tokenCaptcha("curto"), null);
  assert.equal(tokenCaptcha("a b c d e f g h"), null);
  assert.equal(tokenCaptcha("x".repeat(5000)), null);
  assert.equal(tokenCaptcha("0.abcDEF_-123.xyz"), "0.abcDEF_-123.xyz");
});

test("e-mail para os limites: etiquetas e pontos do Gmail contam como o mesmo", () => {
  assert.equal(emailParaLimite("Rui+teste@Exemplo.PT"), "rui@exemplo.pt");
  assert.equal(emailParaLimite("r.u.i+1@googlemail.com"), "rui@gmail.com");
  assert.equal(emailParaLimite("r.ui@gmail.com"), "rui@gmail.com");
  assert.equal(emailParaLimite("r.ui@exemplo.pt"), "r.ui@exemplo.pt");
  assert.equal(emailParaLimite("+x@exemplo.pt"), "+x@exemplo.pt");
});
