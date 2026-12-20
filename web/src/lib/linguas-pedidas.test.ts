import assert from "node:assert/strict";
import { test } from "node:test";
import { lerPedido, lerPedidoOuExiste, nomes } from "./linguas-pedidas.ts";

test("pedido de língua", () => {
  assert.deepEqual(lerPedido("fr", "FR", "  merci "), { lingua: "fr", pais: "FR", comentario: "merci" });
  assert.deepEqual(lerPedido("en", "US", ""), { lingua: "en", pais: "US", comentario: null });
  assert.equal(lerPedido("pt", "PT", ""), null, "já existe");
  assert.equal(lerPedido("xx", "FR", ""), null);
  assert.equal(lerPedido("fr", "ZZ", ""), null);
  assert.equal(lerPedido("fr", "FR", "a".repeat(501)), null);
  assert.equal(lerPedido(1, "FR", ""), null);
});

test("nomes na língua do site", () => {
  const n = nomes("pt-PT");
  assert.equal(n.lingua("fr"), "Francês");
  assert.equal(lerPedidoOuExiste("es", "ES", ""), "existe");
  assert.deepEqual(lerPedidoOuExiste("es", "MX", ""), { lingua: "es", pais: "MX", comentario: null });
  assert.equal(n.pais("FR"), "França");
});
