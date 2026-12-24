import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import { WebRTCConnection } from "@elevenlabs/client";

// conversa-elevenlabs.ts apoia-se no interior do SDK para poder desistir a meio da abertura. Se
// uma versão nova mudar isto, falha aqui, e não com o microfone de um piloto aberto.
const pacote = new URL("../../node_modules/@elevenlabs/client/", import.meta.url);

test("a versão do SDK é exata e é a que está instalada", () => {
  const nosso = JSON.parse(readFileSync(new URL("../../package.json", import.meta.url), "utf8"));
  const deles = JSON.parse(readFileSync(new URL("package.json", pacote), "utf8"));
  assert.equal(nosso.dependencies["@elevenlabs/client"], deles.version);
  assert.match(deles.version, /^\d+\.\d+\.\d+$/);
});

test("o interior do SDK de que dependemos continua igual", () => {
  const p = WebRTCConnection.prototype;
  assert.equal(typeof p["setupRoomEventListeners"], "function");
  assert.equal(typeof p["releaseAudioResources"], "function");
  assert.equal(typeof p.getRoom, "function");
  // A ligação chama setupRoomEventListeners ao nascer, já com os worklets, e antes de se ligar.
  const codigo = readFileSync(new URL("dist/utils/WebRTCConnection.js", pacote), "utf8");
  const construtor = codigo.slice(codigo.indexOf("constructor("), codigo.indexOf("static async create"));
  assert.ok(construtor.indexOf("this.workletPaths = config.workletPaths") > 0);
  assert.ok(construtor.indexOf("this.setupRoomEventListeners()") > construtor.indexOf("this.workletPaths ="));
  assert.ok(codigo.indexOf("new WebRTCConnection(") < codigo.indexOf("room.connect("));
});
