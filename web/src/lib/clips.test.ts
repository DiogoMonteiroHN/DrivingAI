import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { MOMENTOS as MOMENTOS_DO_SERVIDOR } from "../../../supabase/functions/clips/handler.ts";
import { inicioJanelaReservas, caminhoClip, eMomento, eUuid, espacoQueManda, MOMENTOS, origemMedia, percentagem, tamanho } from "./clips.ts";

test("origem do Supabase para a CSP: só https e só a origem", () => {
  assert.equal(origemMedia("https://abc.supabase.co"), "https://abc.supabase.co");
  assert.equal(origemMedia("https://abc.supabase.co/rest/v1/"), "https://abc.supabase.co");
  assert.equal(origemMedia("http://abc.supabase.co"), null);
  assert.equal(origemMedia("http://127.0.0.1:54321"), "http://127.0.0.1:54321");
  assert.equal(origemMedia("https://u:p@abc.supabase.co"), null);
  assert.equal(origemMedia("javascript:alert(1)"), null);
  assert.equal(origemMedia(""), null);
  assert.equal(origemMedia(undefined), null);
});

test("ids e caminhos só com UUIDs", () => {
  const u = "0b7c6a1e-1d2f-4c3b-9a8e-112233445566";
  const c = "a1b2c3d4-0000-4000-8000-abcdefabcdef";
  assert.equal(caminhoClip(u, c), `${u}/${c}.mp4`);
  assert.equal(caminhoClip(u, "../x"), null);
  assert.equal(eUuid(c.toUpperCase()), false);
  assert.equal(eMomento("volta-recorde"), true);
  assert.equal(eMomento("outra"), false);
});

test("momentos: os mesmos do servidor, com nome nas 4 línguas", () => {
  assert.deepEqual(MOMENTOS, MOMENTOS_DO_SERVIDOR);
  for (const l of ["pt", "br", "es", "en"]) {
    const d = JSON.parse(readFileSync(new URL(`../i18n/dictionaries/${l}.json`, import.meta.url), "utf8"));
    const nomes = d.conta.clips.momentos as Record<string, string>;
    assert.deepEqual(Object.keys(nomes).sort(), [...MOMENTOS].sort(), l);
    for (const [m, nome] of Object.entries(nomes)) assert.ok(nome.trim(), `${m} sem nome em ${l}`);
  }
});

test("tamanhos e barra de espaço", () => {
  assert.equal(tamanho(6.5 * 1024 ** 2, "pt-PT"), "6,5 MB");
  assert.equal(tamanho(1.25 * 1024 ** 3, "en-GB"), "1.3 GB");
  assert.equal(percentagem(512, 1024), 50);
  assert.equal(percentagem(2048, 1024), 100);
  assert.equal(percentagem(1, 0), 100);
});

test("na equipa manda o espaço mais apertado", () => {
  const GB = 1024 ** 3;
  assert.deepEqual(
    espacoQueManda({ limite_bytes: 40 * GB, usado_bytes: 1 * GB, equipa_limite_bytes: 100 * GB, equipa_usado_bytes: 99 * GB }),
    { usado: 99 * GB, limite: 100 * GB, daEquipa: true },
  );
  assert.deepEqual(
    espacoQueManda({ limite_bytes: 1 * GB, usado_bytes: 0, equipa_limite_bytes: null, equipa_usado_bytes: null }),
    { usado: 0, limite: 1 * GB, daEquipa: false },
  );
});

test("janela das reservas: 3 h", () => {
  assert.equal(inicioJanelaReservas(Date.parse("2026-12-21T14:00:00Z")), "2026-12-21T11:00:00.000Z");
});
