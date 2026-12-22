import type { Metadata } from "next";
import { notFound } from "next/navigation";
import { hasLocale } from "@/i18n/config";
import { exigirSuperAdmin } from "@/lib/admin";
import { Cartao } from "../../_painel/blocos";
import type { DadosEmpresa } from "@/legal/tipos";
import { dadosEmpresaFrescos } from "@/lib/empresa";
import { resolverAnomalia, terminarPlanoCaso } from "./acoes";
import { assinatura, correio, type Fatura, Faturas } from "./faturas";

// Super Admin → Pagamentos (passo 4.1): casos que o sistema não resolve sozinho (duas
// subscrições, cliente de outra conta, país de fora, preço desconhecido, reembolsos e
// disputas). Ver no Stripe, tratar lá (reembolsar, cancelar) e marcar aqui como resolvido.
// Ferramenta interna: só em português.
export const metadata: Metadata = { robots: { index: false, follow: false } };

type Linha = { id: number; em: string; motivo: string; nome_publico: string | null; detalhe: Record<string, unknown>; resolvida_em: string | null };

const MOTIVOS: Record<string, string> = {
  duas_subscricoes: "Duas subscrições da mesma conta (cancelar e reembolsar a que está a mais)",
  cliente_de_outra_conta: "Cliente do Stripe ligado a outra conta",
  cliente_diferente: "Subscrição de outro cliente do Stripe nesta conta",
  sem_conta: "Subscrição sem conta associada",
  subscricao_sem_conta: "Subscrição sem conta associada",
  pais_nao_vendavel: "Morada de faturação de um país onde não vendemos (subscrição cancelada; ver reembolso)",
  pais_cartao: "Cartão de um país onde não vendemos (não bloqueado)",
  preco_desconhecido: "Preço que não está configurado",
  reembolso: "Reembolso feito no Stripe ou no Eupago (o plano não muda sozinho)",
  referencia_sem_efeito: "Multibanco/MB WAY pago mas sem efeito (já tinha plano por cartão, outro plano, ou conta apagada): devolver o dinheiro no fornecedor",
  referencia_por_verificar: "Multibanco/MB WAY fora do prazo sem o fornecedor responder: confirmar no backoffice dele se foi pago",
  livre_resolucao: "Livre resolução (14 dias): confirma a receção por e-mail em 24 horas, devolve tudo no fornecedor (ou no Stripe) até à data indicada (depois, a lei manda devolver a dobrar), termina o plano (no cartão, cancela a subscrição no Stripe, já) e emite a nota de crédito",
  disputa: "Disputa/chargeback aberta no Stripe (o plano não muda sozinho)",
};

const ERROS: Record<string, string> = {
  "1": "Não foi possível ler ou atualizar.",
  numero: "Esse número de fatura já está noutro pagamento. Nada mudou.",
  confirmar: "Marca a confirmação antes de terminar o plano.",
  vigor: "Esse pagamento já não é o que está em vigor: nada mudou.",
};
const HORAS_CONFIRMAR = 24;

/** O que falta fazer num pedido de livre resolução: confirmar em 24 horas e terminar o plano. */
function CasoLivreResolucao({ l, lang, quando, empresa, agora }: { l: Linha; lang: string; quando: Intl.DateTimeFormat; empresa: DadosEmpresa; agora: number }) {
  const x = l.detalhe;
  const id = String(x.pedido);
  const limite = Date.parse(l.em) + HORAS_CONFIRMAR * 3_600_000;
  const ate = String(x.devolver_ate).split("-").reverse().join("/");
  const valor = typeof x.valor_cents === "number" ? `${(x.valor_cents / 100).toFixed(2).replace(".", ",")} €` : "tudo o que pagaste";
  if (l.resolvida_em) return null;
  return (
    <div className="mt-2 flex flex-col gap-2 font-sans text-sm break-normal">
      <p className={agora > limite ? "font-semibold text-vermelho-dado" : "font-semibold"}>
        {agora > limite ? "Já passou o prazo para confirmar a receção: confirma agora." : `Confirma a receção até ${quando.format(new Date(limite))}.`} Devolve até {ate}.
      </p>
      {typeof x.email === "string" && (
        <a className="underline" href={correio(x.email, `LapsMate: recebemos o teu pedido de livre resolução (${id})`, [
          "Olá,", "", `Confirmamos que recebemos, a ${quando.format(new Date(l.em))} (hora de Lisboa), o teu pedido para resolver o contrato da compra ${id}.`,
          `Devolvemos ${valor} até ${ate}, pelo mesmo meio de pagamento sempre que for possível.`, "", ...assinatura(empresa),
        ])}>Preparar o e-mail de confirmação</a>
      )}
      {/^LM[0-9A-F]{12}$/.test(id) && (
        <form action={terminarPlanoCaso} className="flex flex-wrap items-center gap-2">
          <input type="hidden" name="lang" value={lang} />
          <input type="hidden" name="id" value={id} />
          <label className="flex min-h-11 items-center gap-2"><input type="checkbox" name="confirmo" value="sim" className="size-4" /> Acabar já o plano</label>
          <button type="submit" className="min-h-11 cursor-pointer rounded-lg border border-linha-forte px-3">Terminar</button>
        </form>
      )}
    </div>
  );
}

export default async function Pagamentos({ params, searchParams }: PageProps<"/[lang]/admin/pagamentos">) {
  const { lang } = await params;
  if (!hasLocale(lang)) notFound();
  const q = await searchParams;
  const todas = q.todas === "1";
  const supabase = await exigirSuperAdmin();
  const [{ data, error }, ft, empresa] = await Promise.all([supabase.rpc("anomalias_pagamento", { p_todas: todas }), supabase.rpc("admin_faturas"), dadosEmpresaFrescos()]);
  // A hora do pedido (a página é sempre feita no servidor, a cada visita).
  const agora = new Date().getTime();
  const linhas = (data ?? []) as Linha[];
  const quando = new Intl.DateTimeFormat("pt-PT", { dateStyle: "short", timeStyle: "short", timeZone: "Europe/Lisbon" });
  return (
    <div className="mx-auto flex w-full max-w-6xl flex-col gap-5">
      <h1 id="titulo" className="font-titulo text-4xl font-bold">Pagamentos: casos por resolver</h1>
      <p className="text-texto-2">Estes casos não se resolvem sozinhos: trata-os no Stripe, no ifthenpay ou no Eupago e marca-os aqui.</p>
      <p><a className="inline-flex min-h-11 items-center underline" href={`/${lang}/admin/pagamentos${todas ? "" : "?todas=1"}`}>{todas ? "Ver só os abertos" : "Ver também os resolvidos"}</a></p>
      {(error || ft.error || typeof q.erro === "string") && <p role="alert" className="text-vermelho-dado">{(!error && !ft.error && ERROS[String(q.erro)]) || ERROS["1"]}</p>}
      {q.ok === "terminado" && <p role="status" className="text-verde">Plano terminado. Devolve o dinheiro no backoffice do fornecedor.</p>}
      {linhas.length === 0 && !error ? (
        <p>Nada por resolver.</p>
      ) : (
        <Cartao>
          <div className="overflow-x-auto" tabIndex={0} role="region" aria-labelledby="titulo">
            <table className="w-full text-left text-sm">
              <thead>
                <tr className="border-b border-linha-forte">
                  <th scope="col" className="p-2">Quando</th>
                  <th scope="col" className="p-2">Caso</th>
                  <th scope="col" className="p-2">Piloto</th>
                  <th scope="col" className="p-2">Detalhe</th>
                  <th scope="col" className="p-2">Estado</th>
                </tr>
              </thead>
              <tbody>
                {linhas.map((l) => (
                  <tr key={l.id} className="border-b border-linha align-top">
                    <td className="p-2 whitespace-nowrap">{quando.format(new Date(l.em))}</td>
                    <td className="p-2">{MOTIVOS[l.motivo] ?? l.motivo}</td>
                    <td className="p-2">{l.nome_publico ?? "—"}</td>
                    <td className="p-2 font-mono text-xs break-all">
                      {Object.entries(l.detalhe ?? {}).map(([k, v]) => `${k}: ${String(v)}`).join(" · ") || "—"}
                      {l.motivo === "livre_resolucao" && <CasoLivreResolucao l={l} lang={lang} quando={quando} empresa={empresa} agora={agora} />}
                    </td>
                    <td className="p-2">
                      {l.resolvida_em ? `Resolvido ${quando.format(new Date(l.resolvida_em))}` : (
                        <form action={resolverAnomalia}>
                          <input type="hidden" name="lang" value={lang} />
                          <input type="hidden" name="id" value={l.id} />
                          <button type="submit" className="min-h-11 cursor-pointer rounded-lg border border-linha-forte px-3">Marcar resolvido</button>
                        </form>
                      )}
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        </Cartao>
      )}
      <Faturas lang={lang} lista={(ft.data ?? []) as Fatura[]} empresa={empresa} site={(process.env.SITE_URL ?? "https://lapsmate.vercel.app").replace(/\/+$/, "")} />
    </div>
  );
}
