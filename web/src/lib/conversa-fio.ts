// O fio do debrief com uma conversa por voz: as falas que se estão a dizer juntam-se às mensagens
// já guardadas, sem repetir nenhuma quando a página volta a ler o debrief. Conta-se pelos ids e não
// pelo número de mensagens: de um debrief longo só se leem as mais recentes.
import type { FalaConversa } from "./conversa-tipos.ts";
import type { Mensagem } from "./debrief.ts";

/** Uma mensagem do fio; as da conversa por voz podem ser de um especialista. */
export type NoFio = Mensagem & { especialista?: string | null };

/** O id da mensagem mais recente (0 sem nenhuma). */
export const ultimoId = (mensagens: readonly Mensagem[]): number => mensagens.at(-1)?.id ?? 0;

/** `antes`: a última mensagem que havia ao abrir a página. `guardadas`: as falas já vêm no debrief. */
export function juntarFio(mensagens: readonly NoFio[], falas: readonly FalaConversa[], antes: number): { fio: NoFio[]; guardadas: boolean } {
  const nova = (m: NoFio) => (m.id ?? Infinity) > antes;
  const igual = (m: NoFio) => falas.find((f) => f.papel === m.papel && f.texto === m.texto);
  // Só as do engenheiro servem de prova: um "sim" do piloto pode ser de outra altura. A não ser que só
  // haja falas dele.
  const resposta = falas.findLastIndex((f) => f.papel === "engenheiro");
  const i = mensagens.findLastIndex((m) => nova(m) && (resposta < 0 || m.papel === "engenheiro") && igual(m));
  if (i < 0) return { guardadas: false, fio: [...mensagens.filter((m) => !nova(m)), ...falas, ...mensagens.filter(nova)] };
  // O que o piloto disse no fim pode ainda estar a ser guardado: até lá, vê-se no seu lugar, a seguir ao
  // que dele já lá está e antes do que se escreveu depois.
  const cauda = falas.slice(resposta + 1);
  const dita = (m: NoFio) => cauda.some((f) => f.papel === m.papel && f.texto === m.texto);
  let lugar = resposta < 0 ? mensagens.findIndex(nova) : i + 1;
  const depois = mensagens.slice(lugar);
  const falta = cauda.filter((f) => !depois.some((m) => m.papel === f.papel && m.texto === f.texto));
  while (lugar < mensagens.length && dita(mensagens[lugar])) lugar++;
  const fio = mensagens.map((m) => (nova(m) ? { ...m, especialista: m.especialista ?? igual(m)?.especialista } : m));
  return { guardadas: true, fio: [...fio.slice(0, lugar), ...falta, ...fio.slice(lugar)] };
}
