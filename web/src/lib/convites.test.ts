import assert from "node:assert/strict";
import { test } from "node:test";
import { codigoConvite, linkConvite, linkConviteCurto } from "./convites.ts";

test("código de convite: só 10 hexadecimais minúsculos", () => {
  assert.equal(codigoConvite("0123456789"), "0123456789");
  assert.equal(codigoConvite("abcdefabcd"), "abcdefabcd");
  for (const v of ["ABCDEFABCD", "012345678", "01234567890", "../registo", "0123456789\n", null, 12, undefined]) {
    assert.equal(codigoConvite(v), null, String(v));
  }
});

test("link de convite com UTM e site configurado", () => {
  assert.equal(linkConvite("https://lapsmate.com/x", "pt", "0123456789"),
    "https://lapsmate.com/pt/registo/0123456789?utm_source=convite&utm_medium=partilha");
  assert.equal(linkConvite("não é url", "en", "0123456789").startsWith("https://lapsmate.vercel.app/en/registo/"), true);
  assert.equal(linkConviteCurto("https://lapsmate.com", "es", "0123456789"), "lapsmate.com/es/registo/0123456789");
});
