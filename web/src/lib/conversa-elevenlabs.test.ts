import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import { WebRTCConnection } from "@elevenlabs/client";
import { haRede } from "./conversa-elevenlabs.ts";

// conversa-elevenlabs.ts apoia-se no interior do SDK para poder desistir a meio da abertura e ver que
// a rede falhou. Se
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

test("sem rede: vale o que o livekit diz e, antes dele, o que o browser vê", () => {
  const canal = (estado: string) => ({ getConnectionState: () => estado });
  const sala = (state: string, pub?: string, sub?: string) =>
    haRede({ state, engine: { pcManager: pub ? { publisher: canal(pub), ...(sub ? { subscriber: canal(sub) } : {}) } : undefined } });
  assert.equal(sala("connected", "connected", "connected"), true);
  assert.equal(sala("connected", "connected"), true);
  // Só um dos dois canais em uso, e a sala ainda sem canais.
  assert.equal(sala("connected", "new", "connected"), true);
  assert.equal(sala("connected"), true);
  for (const mau of ["disconnected", "failed"]) {
    assert.equal(sala("connected", mau, "connected"), false);
    assert.equal(sala("connected", "connected", mau), false);
  }
  for (const state of ["reconnecting", "signalReconnecting", "disconnected"]) assert.equal(sala(state, "connected", "connected"), false);
});

test("o interior do livekit de que dependemos continua igual", () => {
  const livekit = new URL("../../node_modules/livekit-client/dist/src/room/", import.meta.url);
  const tipos = (f: string) => readFileSync(new URL(f, livekit), "utf8");
  assert.match(tipos("CoreRoom.d.ts"), /^\s+engine: RTCEngine;$/m);
  assert.match(tipos("RTCEngine.d.ts"), /^\s+pcManager\?: PCTransportManager;$/m);
  assert.match(tipos("PCTransportManager.d.ts"), /^\s+publisher: PCTransport;\n\s+subscriber\?: PCTransport;$/m);
  assert.match(tipos("PCTransport.d.ts"), /^\s+getConnectionState\(\): RTCPeerConnectionState;$/m);
});
