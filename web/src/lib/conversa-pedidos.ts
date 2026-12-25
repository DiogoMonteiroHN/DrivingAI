// Conversa por voz no debrief: os pedidos do browser à rota do site (S debrief/conversa). O que
// chega confere-se antes de ser usado; uma resposta que não se percebe vale o mesmo que nenhuma.
import {
  type ConversaAberta, type ConversaRecusada, type DisponibilidadeConversa, erroConversa, type EstadoConversa,
  type FalaConversa, type MotivoIndisponivel, type ParticipanteConversa, type PedidoConversa,
} from "./conversa-tipos.ts";
import type { Decisao } from "./debrief.ts";
import { ESPECIALISTAS, type IdEspecialista } from "./equipa-sessao.ts";

const UUID = /^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/;
const MOTIVOS: readonly MotivoIndisponivel[] = ["desligada", "plano", "idade", "em_curso", "tentativas", "limite_piloto", "teto"];
const ESTADOS: readonly EstadoConversa["estado"][] = ["a_tocar", "aberta", "terminada", "liquidada", "sem_efeito"];
const TIPOS: readonly Decisao["tipo"][] = ["setup", "treino", "alvo", "nota"];

type Objeto = Record<string, unknown>;
const objeto = (x: unknown): Objeto | null => (typeof x === "object" && x !== null && !Array.isArray(x) ? (x as Objeto) : null);
const lista = (x: unknown): Objeto[] => (Array.isArray(x) ? x.map(objeto).filter((o) => o !== null) : []);
const numero = (x: unknown): number => (typeof x === "number" && Number.isFinite(x) && x > 0 ? x : 0);
const uuid = (x: unknown): string | undefined => (typeof x === "string" && UUID.test(x) ? x : undefined);
const umDe = <T extends string>(valores: readonly T[], x: unknown): T | undefined => valores.find((v) => v === x);
const especialista = (x: unknown): IdEspecialista | null => umDe(ESPECIALISTAS, x) ?? null;

export function lerDisponibilidade(x: unknown): DisponibilidadeConversa | null {
  const o = objeto(x);
  if (!o || typeof o.disponivel !== "boolean") return null;
  const motivo = umDe(MOTIVOS, o.motivo);
  // Sem um motivo conhecido não se sabe o que dizer: como se não existisse.
  if (!o.disponivel && !motivo) return null;
  return {
    disponivel: o.disponivel,
    ...(o.disponivel ? {} : { motivo }),
    minutos_restantes: numero(o.minutos_restantes),
    max_s: numero(o.max_s),
    ...(uuid(o.chamada_por_terminar) ? { chamada_por_terminar: uuid(o.chamada_por_terminar) } : {}),
  };
}

export function lerEstado(x: unknown): EstadoConversa | null {
  const o = objeto(x);
  const estado = umDe(ESTADOS, o?.estado);
  if (!o || !estado || !Array.isArray(o.falas)) return null;
  const falas = lista(o.falas).flatMap((f): FalaConversa[] => {
    const papel = umDe(["piloto", "engenheiro"] as const, f.papel);
    return papel && typeof f.texto === "string" && f.texto ? [{ papel, especialista: especialista(f.especialista), texto: f.texto }] : [];
  });
  const decisoes = lista(o.decisoes).flatMap((d): Decisao[] => {
    const tipo = umDe(TIPOS, d.tipo);
    return tipo && typeof d.texto === "string" && d.texto ? [{ tipo, texto: d.texto }] : [];
  });
  return { estado, resta_s: numero(o.resta_s), falas, decisoes };
}

export function lerAberta(x: unknown): ConversaAberta | null {
  const o = objeto(x);
  const chamada = uuid(o?.chamada);
  if (!o || o.ok !== true || !chamada || typeof o.token !== "string" || !o.token || !numero(o.max_s)) return null;
  const participantes = lista(o.participantes).flatMap((p): ParticipanteConversa[] => {
    const id = especialista(p.especialista);
    return id && typeof p.voz_id === "string" ? [{ especialista: id, voz_id: p.voz_id }] : [];
  });
  return { ok: true, chamada, token: o.token, conversa: String(o.conversa ?? ""), max_s: numero(o.max_s), participantes };
}

/** Os pedidos a uma rota (`/<lingua>/conta/sessoes/<id>/debrief/conversa`). Nenhum falha. */
export function pedidos(rota: string, buscar: typeof fetch = (...a) => fetch(...a)) {
  const json = (r: Response) => r.json().catch(() => null) as Promise<unknown>;
  const ler = async (query: string, sinal?: AbortSignal) => {
    try {
      const r = await buscar(`${rota}${query}`, { cache: "no-store", signal: sinal ?? AbortSignal.timeout(8000) });
      if (r.ok) return await json(r);
      // Uma página de erro que ninguém lê deixava o pedido a meio.
      await r.body?.cancel();
      return null;
    } catch {
      return null;
    }
  };
  return {
    disponibilidade: async (sinal?: AbortSignal) => lerDisponibilidade(await ler("", sinal)),
    estado: async (chamada: string) => lerEstado(await ler(`?chamada=${chamada}`)),
    async pedir(p: PedidoConversa): Promise<ConversaAberta | ConversaRecusada | { ok: true } | { ok: false; erro: "rede" }> {
      try {
        const r = await buscar(rota, {
          method: "POST",
          headers: { "content-type": "application/json" },
          body: JSON.stringify(p),
          cache: "no-store",
          // Fechar tem de chegar ao servidor mesmo que o piloto esteja a sair da página. E sem
          // resposta não se espera para sempre: diz-se ao piloto e tenta-se outra vez.
          ...(p.acao === "fechar" ? { keepalive: true, signal: AbortSignal.timeout(8000) } : {}),
        });
        const o = objeto(await json(r));
        if (r.ok && o?.ok === true) return p.acao === "fechar" ? { ok: true } : lerAberta(o) ?? { ok: false, erro: "falhou" };
        const chamada = uuid(o?.chamada);
        return { ok: false, erro: erroConversa(o?.erro) ? o.erro : "falhou", ...(chamada ? { chamada } : {}) };
      } catch {
        return { ok: false, erro: "rede" };
      }
    },
  };
}
