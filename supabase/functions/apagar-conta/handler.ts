// Apagar a conta (RGPD), pedido do Diogo a 21/12. O site (servidor, com o JWT do piloto)
// chama esta função; ela só atua sobre o utilizador autenticado do pedido (nunca sobre um id
// vindo do corpo). Ordem, pensada para poder repetir sem erro se falhar a meio:
//   1. confirmar (nome público escrito, sessão recente, 2FA se o tiver);
//   2. Stripe: cancelar já as subscrições em curso, sem reembolso nem fatura final, e fechar
//      páginas de pagamento abertas. O cliente e as faturas ficam no Stripe (obrigação
//      legal de guardar faturas). Se o Stripe falhar, pára aqui: nada foi apagado;
//   3. equipas (passam a outro membro ou apagam-se), avisos dos colegas com o nome dele e
//      lista de espera (preparar_apagar_conta);
//   4. ficheiros do Storage laps/<uid>/, clips/<uid>/ e telemetria/<uid>/, aos bocados, até não
//      haver nenhum;
//   5. apagar no Auth: as chaves estrangeiras (on delete cascade) apagam o resto.
// Sem o passo 5 a conta continua a existir e o piloto pode voltar a pedir: cada passo
// recomeça do que falta.

/** Os buckets com ficheiros do piloto (os mesmos de `ficheiros_da_conta`, na base de dados). */
export const BUCKETS = ["laps", "clips", "telemetria"] as const;
export type Bucket = (typeof BUCKETS)[number];

export interface Deps {
  allow(id: string): Promise<boolean>;
  /** Nome público, cliente do Stripe e subscrição guardada (apagar_conta_estado). */
  estado(id: string): Promise<{ nomePublico: string | null; cliente: string | null; subscricao: string | null; estadoSub: string | null }>;
  /** A sessão existe, é dele e nasceu de uma entrada no site (não de um PC ligado). */
  sessaoDeEntrada(id: string, sessao: string): Promise<boolean>;
  /** Há uma chave do Stripe configurada. */
  stripeConfigurado: boolean;
  stripe(metodo: "GET" | "POST" | "DELETE", caminho: string, corpo?: string): Promise<{ status: number; json: unknown }>;
  /** preparar_apagar_conta: equipas, avisos e lista de espera. */
  preparar(id: string): Promise<unknown>;
  /** Ficheiros que faltam (ficheiros_da_conta), no máximo `limite`. */
  ficheiros(id: string, limite: number): Promise<{ bucket: string; nome: string }[]>;
  /** Apaga pela API do Storage; false se a API recusou. */
  apagarFicheiros(bucket: Bucket, nomes: string[]): Promise<boolean>;
  /** Apaga no Auth. "nao_existe" também é sucesso (já tinha sido apagado). */
  apagarUtilizador(id: string): Promise<"ok" | "nao_existe">;
  agora(): number;
}

export type Utilizador = {
  id: string;
  /** Do JWT: quando entrou (cada método). */
  amr: unknown;
  /** Do JWT: o id da sessão. */
  sessao: unknown;
  /** Do JWT: aal1/aal2. */
  aal: unknown;
  /** Tem 2FA ativo (fator verificado). */
  tem2fa: boolean;
};

export type Resposta = { status: number; corpo: Record<string, unknown> };
const r = (status: number, corpo: Record<string, unknown>): Resposta => ({ status, corpo });

/** Quanto tempo depois de entrar ainda se pode apagar a conta sem voltar a entrar. */
export const SESSAO_RECENTE_MS = 15 * 60 * 1000;
/** Palavra a escrever quando a conta não tem perfil (registo por acabar). */
export const PALAVRAS = ["APAGAR", "BORRAR", "DELETE"];
/** Estados do Stripe que ainda podem cobrar ou voltar a cobrar. */
const EM_CURSO = new Set(["active", "trialing", "past_due", "unpaid", "incomplete", "paused"]);
const UUID = /^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/;
const SUB = /^sub_[A-Za-z0-9]{1,250}$/;
const CUS = /^cus_[A-Za-z0-9]{1,250}$/;
const CS = /^cs_[A-Za-z0-9_]{1,250}$/;
const PM = /^(pm|card|src)_[A-Za-z0-9_]{1,250}$/;
const LOTE = 500;
const MAX_VOLTAS = 200;

/** Métodos do `amr` que são uma ENTRADA (o primeiro passo). O `totp` não conta: quem roubou
 *  uma sessão antiga podia inscrever um 2FA seu e parecer que acabou de entrar. */
export const METODOS_ENTRADA = new Set(["otp", "magiclink", "oauth", "email/signup", "sso/saml", "invite", "recovery"]);

/** A última vez que entrou (o método de entrada mais recente do `amr`), em ms; null se não se sabe. */
export function entrouEm(amr: unknown): number | null {
  if (!Array.isArray(amr)) return null;
  let max: number | null = null;
  for (const x of amr) {
    if (!METODOS_ENTRADA.has(String((x as Record<string, unknown> | null)?.method))) continue;
    const t = (x as Record<string, unknown> | null)?.timestamp;
    if (typeof t === "number" && Number.isFinite(t) && t > 0) max = Math.max(max ?? 0, t * 1000);
  }
  return max;
}

/** Entrou há pouco (não aceita datas no futuro além de 1 min de diferença de relógios). */
export function sessaoRecente(amr: unknown, agora: number): boolean {
  const t = entrouEm(amr);
  return t !== null && t <= agora + 60_000 && agora - t <= SESSAO_RECENTE_MS;
}

/** O que o piloto escreveu confere (sem espaços à volta e sem olhar a maiúsculas). */
export function confirmacaoCerta(escrito: string, nomePublico: string | null): boolean {
  const e = escrito.trim().toLowerCase();
  if (!e) return false;
  if (nomePublico) return e === nomePublico.toLowerCase();
  return PALAVRAS.some((p) => p.toLowerCase() === e);
}

function form(o: Record<string, string | number>): string {
  return new URLSearchParams(Object.entries(o).map(([k, v]) => [k, String(v)])).toString();
}

/** Lista de objetos de uma resposta do Stripe (data + has_more), ou null se não serve. */
function lista(res: { status: number; json: unknown }): { data: Record<string, unknown>[]; mais: boolean } | null {
  const j = res.json as { data?: unknown; has_more?: unknown } | null;
  if (res.status !== 200 || !j || !Array.isArray(j.data)) return null;
  return { data: j.data.filter((x) => x && typeof x === "object") as Record<string, unknown>[], mais: j.has_more === true };
}

/** Cancela no Stripe tudo o que ainda pode cobrar. false se o Stripe falhou. */
async function cancelarStripe(cliente: string | null, guardada: string | null, deps: Deps): Promise<boolean> {
  const cancelar = new Set<string>();
  if (cliente) {
    // Subscrições do cliente (todas as páginas).
    let depois: string | null = null;
    for (let i = 0; i < 20; i++) {
      const q: Record<string, string | number> = { customer: cliente, status: "all", limit: 100 };
      if (depois) q.starting_after = depois;
      const l = lista(await deps.stripe("GET", `/v1/subscriptions?${form(q)}`));
      if (!l) return false;
      for (const s of l.data) {
        if (typeof s.id === "string" && SUB.test(s.id) && EM_CURSO.has(String(s.status))) cancelar.add(s.id);
      }
      const ult = l.data.at(-1)?.id;
      if (!l.mais || typeof ult !== "string") break;
      depois = ult;
      if (i === 19) return false;
    }
    // Páginas de pagamento abertas (ex.: noutro separador) fecham-se: depois de apagar a
    // conta já não podem criar uma subscrição.
    const abertas = lista(await deps.stripe("GET", `/v1/checkout/sessions?${form({ customer: cliente, status: "open", limit: 100 })}`));
    if (!abertas) return false;
    for (const x of abertas.data) {
      if (typeof x.id !== "string" || !CS.test(x.id)) continue;
      const e = await deps.stripe("POST", `/v1/checkout/sessions/${encodeURIComponent(x.id)}/expire`, "");
      // 400: já não está aberta (expirou ou foi paga entretanto).
      if (e.status !== 200 && e.status !== 400) return false;
    }
  }
  // A subscrição guardada na conta, se não veio na lista (ex.: de outro cliente).
  if (guardada && SUB.test(guardada) && !cancelar.has(guardada)) {
    const g = await deps.stripe("GET", `/v1/subscriptions/${encodeURIComponent(guardada)}`);
    if (g.status === 200) {
      if (EM_CURSO.has(String((g.json as Record<string, unknown> | null)?.status))) cancelar.add(guardada);
    } else if (g.status !== 404) {
      return false;
    }
  }
  for (const id of cancelar) {
    // Já, sem acerto proporcional (nada de crédito nem reembolso automático) e sem fatura
    // final. Ao cancelar, o Stripe deixa também de tentar cobrar faturas em aberto.
    const c = await deps.stripe("DELETE", `/v1/subscriptions/${encodeURIComponent(id)}?${form({ invoice_now: "false", prorate: "false" })}`);
    const st = String((c.json as Record<string, unknown> | null)?.status ?? "");
    if (c.status === 200 && (st === "canceled" || st === "incomplete_expired")) continue;
    if (c.status === 404) continue; // já não existe
    // Outro pedido ao mesmo tempo (duplo clique) pode tê-la cancelado: confirma-se.
    const v = await deps.stripe("GET", `/v1/subscriptions/${encodeURIComponent(id)}`);
    const vs = String((v.json as Record<string, unknown> | null)?.status ?? "");
    if (v.status === 200 && !EM_CURSO.has(vs)) continue;
    return false;
  }
  // Os cartões guardados desligam-se do cliente (as faturas não precisam deles).
  if (cliente) {
    const pm = lista(await deps.stripe("GET", `/v1/payment_methods?${form({ customer: cliente, limit: 100 })}`));
    if (!pm) return false;
    for (const x of pm.data) {
      if (typeof x.id !== "string" || !PM.test(x.id)) continue;
      const d = await deps.stripe("POST", `/v1/payment_methods/${encodeURIComponent(x.id)}/detach`, "");
      // 400: já não estava ligado ao cliente.
      if (d.status !== 200 && d.status !== 400) return false;
    }
  }
  return true;
}

/** Apaga a pasta do piloto em todos os `BUCKETS`, aos bocados. false se não conseguiu acabar. */
async function apagarFicheiros(id: string, deps: Deps): Promise<boolean> {
  const prefixo = `${id}/`;
  let anterior = "";
  for (let i = 0; i < MAX_VOLTAS; i++) {
    const f = await deps.ficheiros(id, LOTE);
    if (f.length === 0) return true;
    // Defesa: só o que está na pasta do próprio, nos buckets dele.
    if (f.some((x) => !(BUCKETS as readonly string[]).includes(x.bucket) || !x.nome.startsWith(prefixo) || x.nome.includes(".."))) {
      throw new Error("ficheiro fora da pasta");
    }
    // Sem progresso desde a volta anterior (a API não apagou): pára em vez de repetir sempre.
    const marca = `${f[0].bucket}/${f[0].nome}:${f.length}`;
    if (marca === anterior) return false;
    anterior = marca;
    for (const bucket of BUCKETS) {
      const nomes = f.filter((x) => x.bucket === bucket).map((x) => x.nome);
      if (nomes.length && !(await deps.apagarFicheiros(bucket, nomes))) return false;
    }
  }
  return false;
}

export async function handle(user: Utilizador | null, body: unknown, deps: Deps): Promise<Resposta> {
  if (!user || !UUID.test(user.id)) return r(401, { ok: false, erro: "sessao" });
  const b = body && typeof body === "object" ? body as Record<string, unknown> : {};
  const escrito = b.confirmacao;
  if (typeof escrito !== "string" || escrito.length > 80) return r(400, { ok: false, erro: "pedido" });
  if (!(await deps.allow(user.id))) return r(429, { ok: false, erro: "muitas" });
  if (user.tem2fa && user.aal !== "aal2") return r(403, { ok: false, erro: "dois_passos" });
  if (!sessaoRecente(user.amr, deps.agora())) return r(403, { ok: false, erro: "reentrar" });
  // A sessão de um PC ligado parece uma entrada de agora, mas o piloto não voltou a entrar.
  if (typeof user.sessao !== "string" || !UUID.test(user.sessao) || !(await deps.sessaoDeEntrada(user.id, user.sessao))) {
    return r(403, { ok: false, erro: "reentrar" });
  }

  const est = await deps.estado(user.id);
  if (!confirmacaoCerta(escrito, est.nomePublico)) return r(400, { ok: false, erro: "confirmacao" });

  // 2. Stripe. Sem chave configurada só se segue se não houver nada para cancelar.
  const cliente = est.cliente && CUS.test(est.cliente) ? est.cliente : null;
  const guardada = est.subscricao && SUB.test(est.subscricao) ? est.subscricao : null;
  if (cliente || guardada) {
    if (!deps.stripeConfigurado) return r(503, { ok: false, erro: "pagamentos" });
    if (!(await cancelarStripe(cliente, guardada, deps))) return r(502, { ok: false, erro: "stripe" });
  }

  // 3–5. Depois do Stripe, qualquer falha diz "ficou a meio" (a subscrição já foi cancelada).
  try {
    // 3. Equipas, avisos e lista de espera.
    await deps.preparar(user.id);
    // 4. Ficheiros.
    if (!(await apagarFicheiros(user.id, deps))) return r(502, { ok: false, erro: "ficheiros" });
    // 5. Auth (e tudo o que está ligado em cascata). Se falhar, mais uma vez, daí a meio segundo: uma
    // conversa por voz a acabar no mesmo instante cruza-se com isto na base de dados, que desfaz uma das duas.
    await deps.apagarUtilizador(user.id).catch(async () => {
      await new Promise((r) => setTimeout(r, 500));
      await deps.apagarUtilizador(user.id);
    });
  } catch (e) {
    if (e instanceof Error && e.message === "ficheiro fora da pasta") throw e;
    return r(500, { ok: false, erro: "ficheiros" });
  }
  // Um envio da app entre a última passagem e o Auth deixaria um ficheiro sem dono (o
  // utilizador já não pode repetir): mais uma passagem. Se falhar, a conta já foi apagada.
  if (!(await apagarFicheiros(user.id, deps).catch(() => false))) {
    console.error("apagar-conta: ficheiros por apagar depois do Auth");
  }
  return r(200, { ok: true });
}
