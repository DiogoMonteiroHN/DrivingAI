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
  // Só as do engenheiro servem de prova: um "sim" do piloto pode ser de outra altura.
  if (mensagens.some((m) => m.papel === "engenheiro" && nova(m) && igual(m))) {
    return { guardadas: true, fio: mensagens.map((m) => (nova(m) ? { ...m, especialista: m.especialista ?? igual(m)?.especialista } : m)) };
  }
  return { guardadas: false, fio: [...mensagens.filter((m) => !nova(m)), ...falas, ...mensagens.filter(nova)] };
}
