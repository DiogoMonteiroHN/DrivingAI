// Corrigir o perfil (RGPD art. 16): as mesmas regras do registo (função `registo`) para o
// nome, o apelido e o nome público. A data de nascimento NÃO se muda no site (garante a
// idade mínima; corrige-se por e-mail, com prova) e o país da morada também não.
// Sem rede (testado em Node).

const MAX = { nome: 80, apelido: 80 } as const;
export const NOME_PUBLICO = /^[A-Za-z0-9_.-]{3,24}$/;

/** Texto obrigatório: sem caracteres de controlo, sem espaços à volta, até `max`. */
export function texto(v: unknown, max: number): string | null {
  if (typeof v !== "string") return null;
  const t = v.replace(/[\u0000-\u001f\u007f]/g, "").trim();
  return t && t.length <= max ? t : null;
}

export type CamposPerfil = { nome: string; apelido: string; nome_publico: string };

/** Valida o formulário do perfil. Erro → o nome do campo inválido. */
export function validarPerfil(f: { nome: unknown; apelido: unknown; nome_publico: unknown }):
  { ok: true; campos: CamposPerfil } | { ok: false; campo: keyof CamposPerfil } {
  const nome = texto(f.nome, MAX.nome);
  if (!nome) return { ok: false, campo: "nome" };
  const apelido = texto(f.apelido, MAX.apelido);
  if (!apelido) return { ok: false, campo: "apelido" };
  const np = typeof f.nome_publico === "string" ? f.nome_publico.trim() : "";
  if (!NOME_PUBLICO.test(np)) return { ok: false, campo: "nome_publico" };
  return { ok: true, campos: { nome, apelido, nome_publico: np } };
}

export const ERROS_PERFIL = ["campo", "nome", "muitas", "sessao", "erro", "morada", "pais", "sem_morada", "regiao_recente"] as const;

/** Resposta da função `corrigir-morada` → chave de erro da página. */
export function erroMorada(status: number, erro: unknown): (typeof ERROS_PERFIL)[number] {
  const e = typeof erro === "string" ? erro : "";
  if (e.startsWith("campo")) return "campo";
  if (e.startsWith("morada:")) return "morada";
  if (e === "pais" || e === "sem_morada" || e === "muitas" || e === "sessao" || e === "regiao_recente") return e;
  if (status === 401) return "sessao";
  return "erro";
}

/** A região da morada (código da lista oficial) só muda uma vez a cada 30 dias com a sessão
 *  do piloto (a base de dados recusa: migração 20261220046000). */
export const DIAS_ENTRE_MUDANCAS_REGIAO = 30;

/** Quando o piloto pode voltar a mudar a região, se ainda não pode; null se já pode (ou se
 *  nunca mudou desde o registo, ou a data não se lê). */
export function proximaMudancaRegiao(mudadaEm: unknown, agora: Date): Date | null {
  if (typeof mudadaEm !== "string") return null;
  const t = Date.parse(mudadaEm);
  if (!Number.isFinite(t)) return null;
  const proxima = new Date(t + DIAS_ENTRE_MUDANCAS_REGIAO * 86_400_000);
  return proxima.getTime() > agora.getTime() ? proxima : null;
}
