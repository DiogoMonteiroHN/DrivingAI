import assert from "node:assert/strict";
import { test } from "node:test";
import { lerVersaoApp } from "./app-versao.ts";

const BASE = "https://github.com/DiogoMonteiroHN/DrivingAI/releases/download/app-v0.2.0/";
const json = (o: Record<string, unknown> = {}) => ({
  version: "0.2.0",
  platforms: { "windows-x86_64-nsis": { signature: "x", url: `${BASE}LapsMate_0.2.0_x64-setup.exe` } },
  ...o,
});

test("lê a versão e o instalador do latest.json do workflow", () => {
  assert.deepEqual(lerVersaoApp(json()), { versao: "0.2.0", url: `${BASE}LapsMate_0.2.0_x64-setup.exe` });
  // Só com a chave antiga do Tauri também serve.
  assert.equal(lerVersaoApp({ version: "v0.2.0", platforms: { "windows-x86_64": { url: `${BASE}LapsMate_0.2.0_x64-setup.exe` } } })?.versao, "0.2.0");
});

test("só um instalador deste repositório, da mesma versão", () => {
  const com = (url: string) => lerVersaoApp(json({ platforms: { "windows-x86_64-nsis": { url } } }));
  assert.equal(com("https://evil.example/LapsMate_0.2.0_x64-setup.exe"), null);
  assert.equal(com("https://github.com/outro/repo/releases/download/app-v0.2.0/LapsMate_0.2.0_x64-setup.exe"), null);
  assert.equal(com(`${BASE.replace("0.2.0", "0.1.0")}LapsMate_0.1.0_x64-setup.exe`), null);
  assert.equal(com(`${BASE}LapsMate.msi`), null);
  assert.equal(com(`${BASE}../x/LapsMate-setup.exe`), null);
  assert.equal(com(`http://github.com/DiogoMonteiroHN/DrivingAI/releases/download/app-v0.2.0/LapsMate-setup.exe`), null);
});

test("latest.json estranho ou vazio: sem versão", () => {
  for (const v of [null, undefined, "x", [], {}, { version: "abc" }, json({ version: "1.0" }), json({ platforms: null })]) {
    assert.equal(lerVersaoApp(v), null);
  }
});
