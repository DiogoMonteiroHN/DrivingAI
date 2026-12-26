// node --experimental-strip-types --test supabase/functions/clips/handler.test.ts
// (A quota e as permissões são da base de dados: ver supabase/tests/330_clips.sql.)
import { test } from "node:test";
import assert from "node:assert/strict";
import { type Confirmacao, type Deps, type ErroReserva, MAX_CLIP, caminhoDe, handle } from "./handler.ts";

const U = "0b7c6a1e-1d2f-4c3b-9a8e-112233445566";
const ID = "a1b2c3d4-0000-4000-8000-abcdefabcdef";
const CAM = `${U}/${ID}.mp4`;
const RES = { acao: "reservar", momento: "volta-recorde", tamanho: 7_000_000, duracao_ms: 18_000, gravado_em: "2026-12-21T14:05:09Z" };

function deps(o: {
  piloto?: string | null;
  reserva?: { id: string; caminho: string } | { erro: ErroReserva };
  reservado?: string | null;
  link?: string | null;
  confirmacao?: Confirmacao;
  apagar?: boolean;
} = {}) {
  const chamadas: string[] = [];
  const d: Deps = {
    piloto: async () => (o.piloto === undefined ? U : o.piloto),
    reservar: async () => {
      chamadas.push("reservar");
      return o.reserva ?? { id: ID, caminho: CAM };
    },
    reservado: async () => (o.reservado === undefined ? CAM : o.reservado),
    linkEnvio: async (c) => {
      chamadas.push(`link:${c}`);
      return o.link === undefined ? `https://x.supabase.co/storage/v1/object/upload/sign/clips/${c}?token=t` : o.link;
    },
    confirmar: async () => o.confirmacao ?? "ok",
    apagarFicheiro: async (c) => {
      chamadas.push(`apagar:${c}`);
      return o.apagar ?? true;
    },
    esquecer: async () => {
      chamadas.push("esquecer");
      return true;
    },
  };
  return { d, chamadas };
}

test("reservar: link curto para o caminho reservado", async () => {
  const { d, chamadas } = deps();
  const r = await handle(RES, d);
  assert.equal(r.status, 200);
  assert.equal(r.body.caminho, CAM);
  assert.match(String(r.body.url), /upload\/sign\/clips\//);
  assert.deepEqual(chamadas, ["reservar", `link:${CAM}`]);
});

test("reservar: os momentos da app antiga e os da nova, com o nome tal como veio", async () => {
  for (const momento of ["volta-recorde", "melhor-curva", "desafio-semanal", "ultrapassagem", "chegada"]) {
    const { d } = deps();
    const vistos: string[] = [];
    const r = await handle({ ...RES, momento }, {
      ...d,
      reservar: async (_u, x) => {
        vistos.push(x.momento);
        return { id: ID, caminho: CAM };
      },
    });
    assert.equal(r.status, 200, momento);
    assert.deepEqual(vistos, [momento]);
  }
});

test("sem sessão ou pedido estranho: nada se reserva", async () => {
  assert.equal((await handle(RES, deps({ piloto: null }).d)).status, 401);
  for (const mau of [
    null, [], "x", { acao: "apagar" },
    { ...RES, momento: "outro" }, { ...RES, momento: "Chegada" }, { ...RES, momento: ["chegada"] },
    { ...RES, tamanho: 0 }, { ...RES, tamanho: 1.5 }, { ...RES, tamanho: "7" },
    { ...RES, duracao_ms: 31_000 }, { ...RES, gravado_em: "ontem" }, { ...RES, gravado_em: "2026-13-45T99:00:00Z" },
  ]) {
    const { d, chamadas } = deps();
    const r = await handle(mau, d);
    assert.ok(r.status === 400, JSON.stringify(mau));
    assert.deepEqual(chamadas, []);
  }
  const { d, chamadas } = deps();
  assert.equal((await handle({ ...RES, tamanho: MAX_CLIP + 1 }, d)).status, 413);
  assert.deepEqual(chamadas, []);
});

test("erros da reserva com o estado certo", async () => {
  const casos: [ErroReserva, number][] = [["cheio", 409], ["grande", 413], ["dados", 400], ["muitos", 429], ["limite", 429]];
  for (const [erro, status] of casos) {
    const { d, chamadas } = deps({ reserva: { erro } });
    const r = await handle(RES, d);
    assert.equal(r.status, status, erro);
    assert.equal(r.body.erro, erro);
    assert.deepEqual(chamadas, ["reservar"]);
  }
  // Caminho que não é o do piloto (não devia acontecer): nunca se dá link.
  const { d, chamadas } = deps({ reserva: { id: ID, caminho: `outro/${ID}.mp4` } });
  assert.equal((await handle(RES, d)).status, 500);
  assert.deepEqual(chamadas, ["reservar"]);
});

test("link outra vez só para reserva válida do próprio", async () => {
  assert.equal((await handle({ acao: "link", id: ID }, deps().d)).status, 200);
  assert.equal((await handle({ acao: "link", id: ID }, deps({ reservado: null }).d)).status, 410);
  assert.equal((await handle({ acao: "link", id: ID }, deps({ reservado: `${U}/outro.mp4` }).d)).status, 410);
  assert.equal((await handle({ acao: "link", id: "../x" }, deps().d)).status, 400);
  assert.equal((await handle({ acao: "link", id: ID }, deps({ link: null }).d)).status, 503);
});

test("confirmar: inválido sai do bucket e a linha esquece-se", async () => {
  assert.equal((await handle({ acao: "confirmar", id: ID }, deps().d)).status, 200);
  assert.equal((await handle({ acao: "confirmar", id: ID }, deps({ confirmacao: "clip" }).d)).status, 404);
  assert.equal((await handle({ acao: "confirmar", id: ID }, deps({ confirmacao: "sem_ficheiro" }).d)).status, 409);
  const ok = deps({ confirmacao: "invalido" });
  assert.equal((await handle({ acao: "confirmar", id: ID }, ok.d)).status, 422);
  assert.deepEqual(ok.chamadas, [`apagar:${CAM}`, "esquecer"]);
  // Se o ficheiro não sair, a linha fica (o ficheiro continua a contar no espaço).
  const falha = deps({ confirmacao: "invalido", apagar: false });
  await handle({ acao: "confirmar", id: ID }, falha.d);
  assert.deepEqual(falha.chamadas, [`apagar:${CAM}`]);
});

test("caminho só com UUIDs", () => {
  assert.equal(caminhoDe(U, ID), CAM);
  assert.equal(caminhoDe(U, "../x"), null);
  assert.equal(caminhoDe("x", ID), null);
});
