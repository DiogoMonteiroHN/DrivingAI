import assert from "node:assert/strict";
import { existsSync, readFileSync } from "node:fs";
import { test } from "node:test";
import { csp } from "./csp.ts";

// Sem pixels nem Supabase do ambiente de quem corre os testes.
for (const v of ["META_PIXEL_ID", "GOOGLE_TAG_ID", "TIKTOK_PIXEL_ID", "SUPABASE_URL"]) delete process.env[v];

const diretivas = (p: string) => new Map(p.split("; ").map((d) => [d.split(" ")[0], d.split(" ").slice(1)]));

test("CSP normal: nada de servidores de voz", () => {
  const p = csp("abc");
  assert.ok(!p.includes("elevenlabs"));
  assert.deepEqual(diretivas(p).get("connect-src"), ["'self'"]);
  assert.deepEqual(diretivas(p).get("script-src"), ["'self'", "'nonce-abc'", "'strict-dynamic'", "https://challenges.cloudflare.com"]);
});

test("CSP da conversa: muda só o connect-src, com um servidor", () => {
  const normal = diretivas(csp("abc"));
  const voz = diretivas(csp("abc", { voz: true }));
  assert.deepEqual(voz.get("connect-src"), ["'self'", "wss://livekit.rtc.elevenlabs.io", "https://livekit.rtc.elevenlabs.io"]);
  for (const [d, valores] of normal) if (d !== "connect-src") assert.deepEqual(voz.get(d), valores, d);
  assert.equal(voz.size, normal.size);
});

test("em produção nunca há 'unsafe-eval' nem curingas, também na conversa", () => {
  for (const voz of [false, true]) assert.doesNotMatch(csp("abc", { voz }), /unsafe-eval|\*|wasm/);
});

test("os endereços da CSP são os do pacote instalado", () => {
  const pasta = new URL("../../node_modules/@elevenlabs/client/", import.meta.url);
  const codigo = readFileSync(new URL("dist/utils/WebRTCConnection.js", pasta), "utf8");
  assert.match(codigo, /DEFAULT_LIVEKIT_WS_URL = "wss:\/\/livekit\.rtc\.elevenlabs\.io"/);
});

test("o worklet servido por nós é igual ao do pacote, com a licença", () => {
  const nosso = new URL("../../public/vendor/elevenlabs/", import.meta.url);
  const pacote = new URL("../../node_modules/@elevenlabs/client/", import.meta.url);
  assert.equal(
    readFileSync(new URL("rawAudioProcessor.js", nosso), "utf8"),
    readFileSync(new URL("worklets/rawAudioProcessor.js", pacote), "utf8"),
    "copiar outra vez de node_modules/@elevenlabs/client/worklets",
  );
  assert.ok(existsSync(new URL("LICENSE.txt", nosso)));
});
