import { test } from "node:test";
import assert from "node:assert/strict";
import {
  codigoConviteBeta, erroCriarConvite, estadoConvite, lerNovoConvite, linkConviteBeta, mailtoConvite, preencher,
} from "./beta-convites.ts";

function fd(pares: [string, string][]): FormData {
  const f = new FormData();
  for (const [k, v] of pares) f.append(k, v);
  return f;
}
const base: [string, string][] = [["email", "  Ana@Exemplo.PT "], ["lingua", "pt"], ["ate", "2027-03-01"], ["dias", "14"]];
const com = (k: string, v: string) => fd(base.map(([a, b]) => [a, a === k ? v : b]));

test("código do convite: 43 caracteres base64url", () => {
  assert.equal(codigoConviteBeta("a".repeat(43)), "a".repeat(43));
  assert.equal(codigoConviteBeta("aZ09_-".repeat(7) + "x"), "aZ09_-".repeat(7) + "x");
  assert.equal(codigoConviteBeta("a".repeat(42)), null);
  assert.equal(codigoConviteBeta("a".repeat(44)), null);
  assert.equal(codigoConviteBeta("a".repeat(42) + "="), null);
  assert.equal(codigoConviteBeta("a".repeat(42) + "/"), null);
  assert.equal(codigoConviteBeta(null), null);
  assert.equal(codigoConviteBeta(42), null);
});

test("novo convite: e-mail normalizado, língua, validade e data", () => {
  assert.deepEqual(lerNovoConvite(fd(base)), { email: "ana@exemplo.pt", lingua: "pt", ate: "2027-03-01", dias: 14 });
  assert.equal(lerNovoConvite(com("email", "sem-arroba")), null);
  assert.equal(lerNovoConvite(com("email", "a b@exemplo.pt")), null);
  assert.equal(lerNovoConvite(com("email", "a\u202e@exemplo.pt")), null);
  assert.equal(lerNovoConvite(com("email", "a@b")), null);
  assert.equal(lerNovoConvite(com("lingua", "fr")), null);
  assert.equal(lerNovoConvite(com("dias", "0")), null);
  assert.equal(lerNovoConvite(com("dias", "31")), null);
  assert.equal(lerNovoConvite(com("dias", "7.5")), null);
  assert.equal(lerNovoConvite(com("dias", "")), null);
  assert.equal(lerNovoConvite(com("ate", "2027-02-31")), null);
  assert.equal(lerNovoConvite(com("ate", "amanhã")), null);
  assert.equal(lerNovoConvite(com("lingua", "en"))?.lingua, "en");
});

test("link do convite: só https (ou localhost); senão o de omissão", () => {
  const c = "a".repeat(43);
  assert.equal(linkConviteBeta("https://lapsmate.pt/x", "es", c), `https://lapsmate.pt/es/beta/convite/${c}`);
  assert.equal(linkConviteBeta("http://localhost:3000", "pt", c), `http://localhost:3000/pt/beta/convite/${c}`);
  assert.equal(linkConviteBeta("http://mau.pt", "pt", c), `https://lapsmate.vercel.app/pt/beta/convite/${c}`);
  assert.equal(linkConviteBeta(undefined, "en", c), `https://lapsmate.vercel.app/en/beta/convite/${c}`);
  assert.equal(linkConviteBeta("não é url", "br", c), `https://lapsmate.vercel.app/br/beta/convite/${c}`);
});

test("preencher: só as chaves dadas", () => {
  assert.equal(preencher("Olá {link} até {data} {outra}", { link: "L", data: "D" }), "Olá L até D {outra}");
  assert.equal(preencher("{toString}", {}), "{toString}");
});

test("mailto: assunto e corpo codificados", () => {
  const m = mailtoConvite("ana@exemplo.pt", "Convite & beta", "Linha 1\nLinha 2 ?x=1");
  assert.ok(m.startsWith("mailto:ana@exemplo.pt?subject=Convite%20%26%20beta&body="));
  assert.ok(m.includes("Linha%201%0ALinha%202%20%3Fx%3D1"));
});

test("erros e estados conhecidos", () => {
  assert.equal(erroCriarConvite("muitos_hoje"), "muitos_hoje");
  assert.equal(erroCriarConvite("outra coisa"), "geral");
  assert.equal(erroCriarConvite(undefined), "geral");
  assert.equal(estadoConvite("outro_email"), "outro_email");
  assert.equal(estadoConvite("x"), null);
});
