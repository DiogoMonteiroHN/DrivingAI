import type { Metadata } from "next";
import { notFound } from "next/navigation";
import { hasLocale } from "@/i18n/config";
import { exigirSuperAdmin } from "@/lib/admin";
import { ESTADOS_BETA, NOME_JOGO_BETA, type JogoBeta } from "@/lib/beta";
import { Cartao } from "../../_painel/blocos";
import { decidirBeta, marcarFeedbackVisto, revogarConviteBeta } from "./acoes";
import { Convidar } from "./convidar";

// Super Admin → Beta (passo 4.7): inscrições, decisão (aceitar até uma data, recusar,
// terminar), convites por e-mail a quem ainda não se inscreveu, e o feedback dos pilotos da
// beta. Cada decisão (e cada convite usado) fica em beta_registo.
// Ferramenta interna: só em português.
export const metadata: Metadata = { robots: { index: false, follow: false } };

type Inscricao = { nome_publico: string; pais: string | null; jogos: JogoBeta[]; motivo: string; estado: string;
  acesso_ate: string | null; criado_em: string; feedbacks: number };
type Convite = { id: number; email: string; lingua: string; acesso_ate: string; expira_em: string; criado_em: string;
  convidou: string | null; usado_em: string | null; usou: string | null; revogado_em: string | null; estado: string;
  inscricao: string | null };
type Feedback = { id: number; em: string; nome_publico: string; area: string; texto: string; visto_em: string | null };

const ESTADO: Record<string, string> = { pendente: "Por decidir", ativo: "Na beta", recusado: "Recusado", terminado: "Terminado" };
const AREA: Record<string, string> = { app: "App", engenheiro: "Engenheiro", site: "Site", voz: "Voz", outro: "Outro" };
const ERROS: Record<string, string> = {
  dados: "Dados inválidos.",
  data: "A data tem de ser depois de hoje e no máximo daqui a um ano.",
  nome: "Não há nenhuma inscrição com esse nome público.",
  geral: "Não foi possível ler ou atualizar.",
};
const ESTADO_CONVITE: Record<string, string> = { aberto: "Por usar", usado: "Usado", expirado: "Expirou", revogado: "Revogado" };

export default async function BetaAdmin({ params, searchParams }: PageProps<"/[lang]/admin/beta">) {
  const { lang } = await params;
  if (!hasLocale(lang)) notFound();
  const q = await searchParams;
  const filtro = typeof q.estado === "string" && (ESTADOS_BETA as readonly string[]).includes(q.estado) ? q.estado : null;
  const todos = q.todos === "1";
  const supabase = await exigirSuperAdmin();
  const [a, b, c] = await Promise.all([
    supabase.rpc("beta_lista", { p_estado: filtro }),
    supabase.rpc("beta_feedbacks", { p_todos: todos }),
    supabase.rpc("beta_convites_lista"),
  ]);
  const inscricoes = (a.data ?? []) as Inscricao[];
  const convites = (c.data ?? []) as Convite[];
  const feedbacks = (b.data ?? []) as Feedback[];
  const quando = new Intl.DateTimeFormat("pt-PT", { dateStyle: "short", timeStyle: "short", timeZone: "Europe/Lisbon" });
  const dia = new Intl.DateTimeFormat("pt-PT", { dateStyle: "short", timeZone: "Europe/Lisbon" });
  // O acesso acaba às 00:00 UTC do dia a seguir ao escolhido: mostra-se o dia escolhido.
  const ultimoDia = new Intl.DateTimeFormat("pt-PT", { dateStyle: "short", timeZone: "UTC" });
  const erro = typeof q.erro === "string" ? ERROS[q.erro] ?? null : null;
  // Datas para o formulário de convite (dias em UTC, como na base de dados).
  const agora = new Date();
  const hojeIso = agora.toISOString().slice(0, 10);
  const daqui60 = new Date(agora.getTime() + 60 * 86_400_000).toISOString().slice(0, 10);
  const campo = "min-h-11 rounded-lg border border-linha-forte bg-fundo px-2";
  return (
    <div className="mx-auto flex w-full max-w-6xl flex-col gap-5">
      <h1 id="titulo" className="font-titulo text-4xl font-bold">Beta fechada</h1>
      <p className="text-texto-2">
        Quem está na beta tem as funções pagas até à data escolhida, sem subscrição no Stripe. Cada decisão fica registada com o teu nome.
      </p>
      {(a.error || b.error || c.error) && <p role="alert" className="text-vermelho-dado">{ERROS.geral}</p>}
      {erro && <p role="alert" className="text-vermelho-dado">{erro}</p>}
      {q.ok === "1" && <p role="status" className="text-verde">Decisão guardada.</p>}
      {q.ok === "revogado" && <p role="status" className="text-verde">Convite revogado.</p>}
      <nav aria-label="Filtrar inscrições" className="flex flex-wrap gap-3">
        <a className="inline-flex min-h-11 items-center underline" href={`/${lang}/admin/beta`}>Todas</a>
        {ESTADOS_BETA.map((e) => (
          <a key={e} className="inline-flex min-h-11 items-center underline" href={`/${lang}/admin/beta?estado=${e}`}
            aria-current={filtro === e ? "page" : undefined}>{ESTADO[e]}</a>
        ))}
      </nav>
      <Cartao titulo="Convidar por e-mail" idTitulo="convidar">
        <p className="text-texto-2">
          Para quem ainda não se inscreveu. O convite serve uma vez, só a quem criar conta ou entrar com esse e-mail, e põe-no
          na beta até à data escolhida (fica registado que foste tu a convidar).
        </p>
        <Convidar hoje={hojeIso} omissaoAte={daqui60} />
      </Cartao>
      <Cartao titulo={`Convites (${convites.length})`} idTitulo="convites">
        {convites.length === 0 ? <p>Nenhum convite.</p> : (
          <div className="overflow-x-auto" tabIndex={0} role="region" aria-labelledby="convites">
            <table className="w-full text-left text-sm">
              <thead>
                <tr className="border-b border-linha-forte">
                  <th scope="col" className="p-2">E-mail</th>
                  <th scope="col" className="p-2">Criado</th>
                  <th scope="col" className="p-2">Na beta até</th>
                  <th scope="col" className="p-2">Estado</th>
                  <th scope="col" className="p-2">Ação</th>
                </tr>
              </thead>
              <tbody>
                {convites.map((cv) => (
                  <tr key={cv.id} className="border-b border-linha align-top">
                    <td className="p-2 break-all">
                      {cv.email}<br /><span className="text-texto-3">{cv.lingua}</span>
                      {cv.inscricao && cv.estado !== "usado" && (
                        <><br /><span className={cv.inscricao === "recusado" || cv.inscricao === "terminado" ? "text-vermelho-dado" : "text-texto-3"}>
                          Já tem conta: {(ESTADO[cv.inscricao] ?? cv.inscricao).toLowerCase()}
                        </span></>
                      )}
                    </td>
                    <td className="p-2">{quando.format(new Date(cv.criado_em))}<br /><span className="text-texto-3">por {cv.convidou ?? "—"}</span></td>
                    <td className="p-2">{ultimoDia.format(new Date(`${cv.acesso_ate}T00:00:00Z`))}</td>
                    <td className="p-2">
                      {ESTADO_CONVITE[cv.estado] ?? cv.estado}
                      {cv.estado === "aberto" && <><br /><span className="text-texto-3">válido até {quando.format(new Date(cv.expira_em))}</span></>}
                      {cv.usado_em && <><br /><span className="text-texto-3">{cv.usou ?? "—"}, {quando.format(new Date(cv.usado_em))}</span></>}
                    </td>
                    <td className="p-2">
                      {cv.estado === "aberto" && (
                        <form action={revogarConviteBeta}>
                          <input type="hidden" name="lang" value={lang} />
                          <input type="hidden" name="id" value={cv.id} />
                          <button type="submit" aria-label={`Revogar o convite para ${cv.email}`} className="min-h-11 cursor-pointer rounded-lg border border-linha-forte px-3">Revogar</button>
                        </form>
                      )}
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        )}
      </Cartao>
      <Cartao titulo={`Inscrições (${inscricoes.length})`} idTitulo="inscricoes">
        {inscricoes.length === 0 ? <p>Nenhuma inscrição.</p> : (
          <div className="overflow-x-auto" tabIndex={0} role="region" aria-labelledby="inscricoes">
            <table className="w-full text-left text-sm">
              <thead>
                <tr className="border-b border-linha-forte">
                  <th scope="col" className="p-2">Piloto</th>
                  <th scope="col" className="p-2">País</th>
                  <th scope="col" className="p-2">Jogos</th>
                  <th scope="col" className="p-2">Porquê</th>
                  <th scope="col" className="p-2">Estado</th>
                  <th scope="col" className="p-2">Feedback</th>
                  <th scope="col" className="p-2">Decidir</th>
                </tr>
              </thead>
              <tbody>
                {inscricoes.map((i) => (
                  <tr key={i.nome_publico} className="border-b border-linha align-top">
                    <td className="p-2">{i.nome_publico}<br /><span className="text-texto-3">{dia.format(new Date(i.criado_em))}</span></td>
                    <td className="p-2">{i.pais ?? "—"}</td>
                    <td className="p-2">{i.jogos.map((j) => NOME_JOGO_BETA[j] ?? j).join(", ")}</td>
                    <td className="p-2 max-w-xs break-words">{i.motivo || "—"}</td>
                    <td className="p-2">{ESTADO[i.estado] ?? i.estado}{i.acesso_ate ? ` até ${ultimoDia.format(new Date(new Date(i.acesso_ate).getTime() - 1))}` : ""}</td>
                    <td className="p-2">{i.feedbacks}</td>
                    <td className="p-2">
                      <form action={decidirBeta} className="flex flex-wrap items-end gap-2">
                        <input type="hidden" name="lang" value={lang} />
                        <input type="hidden" name="nome" value={i.nome_publico} />
                        <label className="flex flex-col text-xs">Ação
                          <select name="estado" aria-label={`Ação para ${i.nome_publico}`} className={campo} defaultValue={i.estado === "ativo" ? "ativo" : i.estado === "pendente" ? "ativo" : "recusado"}>
                            <option value="ativo">{i.estado === "ativo" ? "Prolongar" : "Aceitar"}</option>
                            <option value="recusado">Recusar</option>
                            <option value="terminado">Terminar</option>
                          </select>
                        </label>
                        <label className="flex flex-col text-xs">Até (só aceitar)
                          <input type="date" name="ate" aria-label={`Até quando (${i.nome_publico})`} className={campo} />
                        </label>
                        <button type="submit" aria-label={`Guardar a decisão de ${i.nome_publico}`} className="min-h-11 cursor-pointer rounded-lg border border-linha-forte px-3">Guardar</button>
                      </form>
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        )}
      </Cartao>
      <Cartao titulo="Feedback" idTitulo="feedback">
        <p><a className="inline-flex min-h-11 items-center underline" href={`/${lang}/admin/beta${todos ? "" : "?todos=1"}#feedback`}>
          {todos ? "Ver só o que falta ler" : "Ver também o já lido"}</a></p>
        {feedbacks.length === 0 ? <p>Nada por ler.</p> : (
          <ul className="flex flex-col gap-3">
            {feedbacks.map((f) => (
              <li key={f.id} className="border-b border-linha pb-3">
                <p className="text-sm text-texto-3">{quando.format(new Date(f.em))} · {f.nome_publico} · {AREA[f.area] ?? f.area}</p>
                <p className="whitespace-pre-wrap break-words">{f.texto}</p>
                {f.visto_em ? <p className="text-sm text-texto-3">Lido {quando.format(new Date(f.visto_em))}</p> : (
                  <form action={marcarFeedbackVisto}>
                    <input type="hidden" name="lang" value={lang} />
                    <input type="hidden" name="id" value={f.id} />
                    <button type="submit" className="min-h-11 cursor-pointer rounded-lg border border-linha-forte px-3">Marcar como lido</button>
                  </form>
                )}
              </li>
            ))}
          </ul>
        )}
      </Cartao>
    </div>
  );
}
