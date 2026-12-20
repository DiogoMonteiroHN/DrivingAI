// node --experimental-strip-types --test supabase/functions/_shared/ip.test.ts
import { test } from "node:test";
import assert from "node:assert/strict";
import { hashIp, ipDoCliente, paisDoCliente } from "./ip.ts";

const h = (o: Record<string, string>) => new Headers(o);

test("IP: cabeçalho do Cloudflare primeiro; senão o último do x-forwarded-for", () => {
  assert.equal(ipDoCliente(h({ "cf-connecting-ip": "85.240.1.2", "x-forwarded-for": "1.1.1.1" })), "85.240.1.2");
  assert.equal(ipDoCliente(h({ "x-forwarded-for": "6.6.6.6, 85.240.1.2" })), "85.240.1.2", "o primeiro vem do cliente");
  assert.equal(ipDoCliente(h({})), "sem-ip");
  assert.equal(ipDoCliente(h({ "cf-connecting-ip": "isto não é ip" })), "sem-ip");
});

test("IPv6 conta pelo /64", () => {
  assert.equal(ipDoCliente(h({ "cf-connecting-ip": "2001:db8:1:2:aaaa::1" })), "2001:db8:1:2::/64");
  assert.equal(ipDoCliente(h({ "cf-connecting-ip": "2001:DB8:1:2:bbbb:cccc:dddd:eeee" })), "2001:db8:1:2::/64");
  assert.equal(ipDoCliente(h({ "cf-connecting-ip": "2001:db8::5" })), "2001:db8:0:0::/64");
  assert.equal(ipDoCliente(h({ "cf-connecting-ip": "2001:0db8:0001:0002::1" })), "2001:db8:1:2::/64", "zeros à esquerda");
  assert.equal(ipDoCliente(h({ "cf-connecting-ip": "::ffff:1.2.3.4" })), "1.2.3.4", "IPv4 em IPv6");
  assert.notEqual(ipDoCliente(h({ "cf-connecting-ip": "::ffff:9.9.9.9" })), ipDoCliente(h({ "cf-connecting-ip": "::ffff:1.2.3.4" })));
});

test("país só com duas letras reais", () => {
  assert.equal(paisDoCliente(h({ "cf-ipcountry": "pt" })), "PT");
  assert.equal(paisDoCliente(h({ "cf-ipcountry": "XX" })), null);
  assert.equal(paisDoCliente(h({ "cf-ipcountry": "<b>" })), null);
  assert.equal(paisDoCliente(h({})), null);
});

test("hash do IP: 64 hex, muda com o dia e com o segredo", async () => {
  const a = await hashIp("85.240.1.2", "s", "2026-12-20");
  assert.match(a, /^[0-9a-f]{64}$/);
  assert.notEqual(a, await hashIp("85.240.1.2", "s", "2026-12-21"));
  assert.notEqual(a, await hashIp("85.240.1.2", "t", "2026-12-20"));
  assert.equal(a, await hashIp("85.240.1.2", "s", "2026-12-20"));
});
