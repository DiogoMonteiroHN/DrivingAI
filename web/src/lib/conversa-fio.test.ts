import assert from "node:assert/strict";
import { test } from "node:test";
import { juntarFio, type NoFio, ultimoId } from "./conversa-fio.ts";
import type { FalaConversa } from "./conversa-tipos.ts";

// Textos sintéticos.
const m = (id: number, papel: NoFio["papel"], texto: string): NoFio => ({ id, papel, texto });
const falas: FalaConversa[] = [
  { papel: "engenheiro", especialista: null, texto: "Boas." },
  { papel: "piloto", especialista: null, texto: "sim" },
  { papel: "engenheiro", especialista: "pneus", texto: "Médios: 2,1% por volta." },
];
const textos = (f: NoFio[]) => f.map((x) => x.texto);

test("durante a conversa: as falas vêm depois do que já lá estava", () => {
  const antes = [m(1, "engenheiro", "Resumo."), m(2, "piloto", "Certo.")];
  const r = juntarFio(antes, falas, ultimoId(antes));
  assert.equal(r.guardadas, false);
  assert.deepEqual(textos(r.fio), ["Resumo.", "Certo.", "Boas.", "sim", "Médios: 2,1% por volta."]);
});

test("depois de guardadas: uma vez cada, com o nome do especialista", () => {
  const lidas = [m(1, "engenheiro", "Resumo."), m(5, "engenheiro", "Boas."), m(6, "piloto", "sim"), m(7, "engenheiro", "Médios: 2,1% por volta.")];
  const r = juntarFio(lidas, falas, 1);
  assert.equal(r.guardadas, true);
  assert.deepEqual(textos(r.fio), textos(lidas));
  assert.equal(r.fio[3].especialista, "pneus");
});

test("a última fala do piloto ainda por guardar vê-se no seu lugar, e uma só vez", () => {
  const fim: FalaConversa = { papel: "piloto", especialista: null, texto: "sim" };
  const lidas = [m(5, "engenheiro", "Boas."), m(6, "piloto", "sim"), m(7, "engenheiro", "Médios: 2,1% por volta."), m(9, "piloto", "Agora por escrito.")];
  const esperado = ["Boas.", "sim", "Médios: 2,1% por volta.", "sim", "Agora por escrito."];
  assert.deepEqual(textos(juntarFio(lidas, [...falas, fim], 1).fio), esperado, "antes do que já se escreveu depois");
  const guardada = [...lidas.slice(0, 3), m(8, "piloto", "sim"), lidas[3]];
  assert.deepEqual(textos(juntarFio(guardada, [...falas, fim], 1).fio), esperado);
  // Da mesma vez falou duas vezes: a primeira já lá está, e a segunda vem a seguir a ela.
  const calma: FalaConversa = { papel: "piloto", especialista: null, texto: "Calma." };
  const uma = [m(5, "engenheiro", "Boas."), m(7, "engenheiro", "Médios: 2,1% por volta."), m(8, "piloto", "sim"), m(9, "piloto", "Agora por escrito.")];
  assert.deepEqual(textos(juntarFio(uma, [...falas, fim, calma], 1).fio), ["Boas.", "Médios: 2,1% por volta.", "sim", "Calma.", "Agora por escrito."]);
  assert.deepEqual(textos(juntarFio([m(8, "piloto", "sim")], [fim, calma], 1).fio), ["sim", "Calma."]);
  // Só falou o piloto.
  assert.deepEqual(juntarFio([m(8, "piloto", "sim")], [fim], 1), { guardadas: true, fio: [{ ...m(8, "piloto", "sim"), especialista: null }] });
  assert.deepEqual(textos(juntarFio([m(1, "piloto", "sim")], [fim], 1).fio), ["sim", "sim"]);
});

test("debrief longo: só vêm as mais recentes, e as primeiras falas podem já não vir", () => {
  const cheio = Array.from({ length: 100 }, (_, i) => m(i + 1, "piloto", `antiga ${i + 1}`));
  const depois = [...cheio.slice(2), m(201, "piloto", "sim"), m(202, "engenheiro", "Médios: 2,1% por volta.")];
  assert.equal(depois.length, cheio.length);
  assert.ok(ultimoId(depois) > ultimoId(cheio));
  const r = juntarFio(depois, falas, ultimoId(cheio));
  assert.equal(r.guardadas, true);
  assert.equal(r.fio.length, 100);
});

test("uma mensagem escrita igual a uma fala, ou uma fala antiga igual, não faz desaparecer a conversa", () => {
  const lidas = [m(1, "engenheiro", "Boas."), m(9, "piloto", "sim"), m(10, "engenheiro", "Resposta escrita.")];
  const r = juntarFio(lidas, falas, 1);
  assert.equal(r.guardadas, false);
  assert.deepEqual(textos(r.fio), ["Boas.", "Boas.", "sim", "Médios: 2,1% por volta.", "sim", "Resposta escrita."]);
});

test("sem conversa, o fio é o das mensagens", () => {
  assert.deepEqual(juntarFio([m(1, "engenheiro", "Resumo.")], [], 1), { guardadas: false, fio: [m(1, "engenheiro", "Resumo.")] });
  assert.equal(ultimoId([]), 0);
});
