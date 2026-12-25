import type { Metadata } from "next";
import { notFound } from "next/navigation";
import { Suspense } from "react";
import { hasLocale } from "@/i18n/config";
import { exigirSuperAdmin } from "@/lib/admin";
import { Cartao } from "../../_painel/blocos";
import type { DadosEmpresa } from "@/legal/tipos";
import { dadosEmpresaFrescos } from "@/lib/empresa";
import { resolverAnomalia, terminarPlanoCaso } from "./acoes";
import { FaturasCartao } from "./cartao";
import { assinatura, correio, type Fatura, Faturas } from "./faturas";
import { type Listas, NOME_PROGRAMA, type NomePrograma, type Programa, Programas } from "./programas";
import { chamarFaturacao } from "@/lib/pagamentos";

// Super Admin → Pagamentos (passo 4.1): casos que o sistema não resolve sozinho (duas
// subscrições, cliente de outra conta, país de fora, preço desconhecido, reembolsos e
// disputas). Ver no Stripe, tratar lá (reembolsar, cancelar) e marcar aqui como resolvido.
// Ferramenta interna: só em português.
export const metadata: Metadata = { robots: { index: false, follow: false } };
// Emitir são vários pedidos seguidos ao programa de faturação.
export const maxDuration = 60;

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
  livre_resolucao: "Livre resolução (14 dias): confirma a receção por e-mail em 24 horas, devolve tudo no fornecedor (ou no Stripe) até à data indicada (depois, a lei manda devolver a dobrar), termina o plano (no cartão, cancela a subscrição no Stripe, já) e emite a nota de crédito. Se for só de lugares extra, o plano continua: segue os passos do caso",
  disputa: "Disputa/chargeback aberta no Stripe (o plano não muda sozinho)",
};

const ERROS: Record<string, string> = {
  "1": "Não foi possível ler ou atualizar.",
  numero: "Esse número de fatura já está noutro pagamento. Nada mudou.",
  confirmar: "Marca a confirmação antes de terminar o plano.",
  confirmar_fatura: "Falta marcar a confirmação. Nada mudou.",
  numero_preso: "Esse número não se pode mudar: a fatura foi emitida pelo programa, ou há um pedido com menos de 2 minutos.",
  numero_igual: "Nada mudou: escreve um número diferente do da fatura anulada.",
  reserva: "A nossa base de dados não respondeu. Não foi pedida nenhuma fatura: tenta outra vez.",
  falhou: "Algo falhou do nosso lado. Vê o estado do pagamento em baixo antes de repetir.",
  desligado: "Nenhum programa de faturação está ligado.",
  credencial: "Essa chave não tem um formato válido. Nada mudou.",
  credenciais: "Faltam as chaves desse programa.",
  nif_empresa: "Falta o NIF nos Dados da empresa.",
  outro_nif: "Essa conta é de outro NIF, diferente do que está nos Dados da empresa. O programa ficou desligado.",
  ligar_moloni: "A ligação ao Moloni não ficou feita ou já acabou: entra outra vez.",
  site: "Falta o endereço do site (SITE_URL) nos segredos das funções.",
  escolhas: "Para ligar, escolhe o regime de IVA e todas as listas.",
  por_verificar: "Verifica primeiro a conta do programa (é preciso outra vez se mudaste o NIF nos Dados da empresa).",
  programa: "O programa de faturação não respondeu como devia.",
  ensaio: "O ensaio não correu bem.",
  compra: "Esse pagamento não existe ou não é para faturar.",
  stripe: "Não foi possível ler o pagamento no Stripe.",
  ja_emitida: "Esse pagamento já tem fatura emitida. Nada foi pedido.",
  espera: "Há um pedido a decorrer para esse pagamento: espera 2 minutos.",
  outro_programa: "Houve uma tentativa no outro programa, ou noutra conta, que ficou sem resposta. Confirma lá e escreve o número à mão.",
  recusada: "O programa recusou e a fatura não foi emitida.",
  incerta: "Não se sabe se a fatura foi emitida: confirma no programa. Daqui a 2 minutos podes tentar outra vez; se já lá estiver, fica com essa.",
  sem_resposta: "Sem resposta a tempo. Vê o estado do pagamento em baixo antes de repetir.",
  vigor: "Esse pagamento já não é o que está em vigor: nada mudou.",
};
/** Porque é que uma fatura tem de ser feita à mão no programa. */
const A_MAO: Record<string, string> = {
  pais: "o cliente não é de Portugal (o IVA pode ser outro)", ilhas: "a morada é da Madeira ou dos Açores (o IVA é outro)", nif: "o número fiscal não é um NIF português válido",
  dados: "falta nome, morada ou código postal", conta: "a conta foi apagada", moeda: "o pagamento não foi em euros", valor: "o valor pago não é o total, não se encontrou o pagamento no Stripe, ou o cliente tem uma devolução ou disputa do mesmo valor nesses dias",
  misto: "a fatura do Stripe junta lugares extra, acertos ou mais do que um plano", iva: "o IVA cobrado no Stripe não bate certo com o regime de IVA escolhido em baixo",
};
const OK: Record<string, string> = {
  terminado: "Plano terminado. Devolve o dinheiro no backoffice do fornecedor.", credencial: "Chave guardada. Agora verifica a conta.",
  trocada: "Número trocado. O antigo ficou na auditoria.", programa: "Guardado.", empresa: "Mudaste de empresa: escolhe outra vez as listas e liga.", ensaio: "Ensaio feito: o programa criou o documento de teste com o total certo.",
};
const HORAS_CONFIRMAR = 24;

/** O que falta fazer num pedido de livre resolução: confirmar em 24 horas e terminar o plano. */
function CasoLivreResolucao({ l, lang, quando, empresa, agora }: { l: Linha; lang: string; quando: Intl.DateTimeFormat; empresa: DadosEmpresa; agora: number }) {
  const x = l.detalhe;
  const id = String(x.pedido);
  const limite = Date.parse(l.em) + HORAS_CONFIRMAR * 3_600_000;
  const ate = String(x.devolver_ate).split("-").reverse().join("/");
  const lugares = typeof x.lugares === "number" ? x.lugares : null;
  const n = (v: unknown) => (typeof v === "number" ? v : null);
  const antes = lugares !== null && n(x.total) !== null ? n(x.total)! - lugares : null;
  const atuais = n(x.atuais);
  const outras = (Array.isArray(x.outras) ? x.outras : []) as { lugares: number; total: number; em: string; resolvida: boolean }[];
  const jaPedidos = n(x.lugares_ja_pedidos);
  const valor = lugares !== null ? `o que pagaste por ${lugares === 1 ? "esse lugar extra" : `esses ${lugares} lugares extra`}` : typeof x.valor_cents === "number" ? `${(x.valor_cents / 100).toFixed(2).replace(".", ",")} €` : "tudo o que pagaste";
  if (l.resolvida_em) return null;
  return (
    <div className="mt-2 flex flex-col gap-2 font-sans text-sm break-normal">
      <p className={agora > limite ? "font-semibold text-vermelho-dado" : "font-semibold"}>
        {agora > limite ? "Já passou o prazo para confirmar a receção: confirma agora." : `Confirma a receção até ${quando.format(new Date(limite))}.`} Devolve até {ate}.
      </p>
      {typeof x.email === "string" && (
        <a className="underline" href={correio(x.email, `LapsMate: recebemos o teu pedido de livre resolução (${id})`, [
          "Olá,", "", `Confirmamos que recebemos, a ${quando.format(new Date(l.em))} (hora de Lisboa), o teu pedido para resolver o contrato da compra ${id}${lugares === null ? "" : " (lugares extra do Equipa)"}.`,
          `Devolvemos ${valor} até ${ate}, pelo mesmo meio de pagamento sempre que for possível.${lugares === null ? "" : " Isto não muda o resto do teu plano Equipa."}`, "", ...assinatura(empresa),
        ])}>Preparar o e-mail de confirmação</a>
      )}
      {lugares !== null && (
        <ol className="list-decimal pl-5">
          {atuais === null || antes === null ? <li>À data do pedido, a subscrição já tinha acabado: não há lugares a tirar.</li> : (
            <li>
              A compra passou a equipa de {antes} para {antes + lugares} lugares; à data do pedido tinha {atuais}.{" "}
              {outras.length > 0 ? <>Há mais compras de lugares nesta subscrição ({outras.map((o) => `${quando.format(new Date(o.em))}: ${o.total - o.lugares} para ${o.total}${o.resolvida ? ", resolvida" : ""}`).join("; ")}): confere quantos lugares devem ficar antes de mudar.</>
                : atuais <= antes ? "Já não tem lugares desta compra: não tires nenhum."
                : <>No Stripe, deixa a subscrição com {antes} lugares: {antes === 3 ? "tira o item «lugar extra»" : `o item «lugar extra» fica com quantidade ${antes - 3}`}, sem acertos (sem crédito automático).</>}{" "}
              Se o Stripe já não mostrar {atuais} lugares no total, houve mudanças depois do pedido: confere as compras e as faturas antes de mudar. Não canceles a subscrição.
            </li>
          )}
          <li>Devolve o que foi pago por esses lugares: a fatura do dia da compra e, se entretanto houve renovação, a parte deles nessa fatura.</li>
          <li>Emite a nota de crédito, se já houver fatura.</li>
        </ol>
      )}
      {jaPedidos !== null && (
        <p className="border-l-4 border-cobre p-2">Este piloto já tinha pedido à parte a devolução de {jaPedidos} {jaPedidos === 1 ? "lugar extra" : "lugares extra"} desta subscrição. Vê esses casos e não devolvas esse valor outra vez.</p>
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
  const pedido: NomePrograma | null = q.programa === "vendus" || q.programa === "moloni" ? q.programa : null;
  const [{ data, error }, ft, empresa, conta] = await Promise.all([
    supabase.rpc("anomalias_pagamento", { p_todas: todas }), supabase.rpc("admin_faturas"), dadosEmpresaFrescos(),
    pedido ? chamarFaturacao(supabase, { acao: "verificar", programa: pedido }) : null,
  ]);
  // Depois de verificar a conta (que pode desligar o programa).
  const pf = await supabase.rpc("admin_programas_faturacao");
  const programas = (pf.data ?? []) as Programa[];
  const ligado = programas.find((p) => p.ligado)?.programa ?? null;
  const abertas = pedido && conta?.status === 200 ? { programa: pedido, listas: (conta.corpo?.listas ?? {}) as Listas } : null;
  const erro = typeof q.erro === "string" ? q.erro : conta && conta.status !== 200 ? String(conta.corpo?.erro ?? "programa") : null;
  const motivo = (typeof q.erro === "string" ? typeof q.motivo === "string" ? q.motivo : "" : String(conta?.corpo?.motivo ?? "")).slice(0, 200);
  const site = (process.env.SITE_URL ?? "https://lapsmate.vercel.app").replace(/\/+$/, "");
  // A hora do pedido (a página é sempre feita no servidor, a cada visita).
  const agora = new Date().getTime();
  const linhas = (data ?? []) as Linha[];
  const quando = new Intl.DateTimeFormat("pt-PT", { dateStyle: "short", timeStyle: "short", timeZone: "Europe/Lisbon" });
  return (
    <div className="mx-auto flex w-full max-w-6xl flex-col gap-5">
      <h1 id="titulo" className="font-titulo text-4xl font-bold">Pagamentos: casos por resolver</h1>
      <p className="text-texto-2">Estes casos não se resolvem sozinhos: trata-os no Stripe, no ifthenpay ou no Eupago e marca-os aqui.</p>
      <p><a className="inline-flex min-h-11 items-center underline" href={`/${lang}/admin/pagamentos${todas ? "" : "?todas=1"}`}>{todas ? "Ver só os abertos" : "Ver também os resolvidos"}</a></p>
      {(error || ft.error || pf.error || erro) && (
        <p role="alert" className="text-vermelho-dado">
          {error || ft.error || pf.error || !erro ? ERROS["1"] : erro === "a_mao" ? `Emite esta à mão no programa: ${A_MAO[motivo] ?? "os dados não chegam para a emitir daqui"}. Depois escreve o número.` : `${ERROS[erro] ?? ERROS["1"]}${motivo ? ` Resposta: ${motivo}` : ""}`}
        </p>
      )}
      {typeof q.ok === "string" && (q.ok === "emitida" ? (
        <p role="status" className="text-verde">
          Fatura {typeof q.numero === "string" ? q.numero.slice(0, 60) : ""} emitida.
          {q.aviso === "por_gravar" && <strong className="text-vermelho-dado"> Não ficou gravada aqui: escreve esse número à mão.</strong>}
          {q.aviso === "valor" && <strong className="text-vermelho-dado"> O total no programa não é igual ao que foi pago: confirma-a lá.</strong>}
        </p>
      ) : OK[q.ok] && <p role="status" className="text-verde">{OK[q.ok]}</p>)}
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
                      {Object.entries(l.detalhe ?? {}).filter(([k, v]) => v !== null && k !== "outras").map(([k, v]) => `${k}: ${String(v)}`).join(" · ") || "—"}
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
      <Faturas lang={lang} lista={(ft.data ?? []) as Fatura[]} empresa={empresa} site={site} programa={ligado} />
      <section id="faturas-cartao" aria-labelledby="faturas-cartao-titulo" className="flex scroll-mt-8 flex-col gap-3">
        <h2 id="faturas-cartao-titulo" className="font-titulo text-2xl font-bold">Faturas (cartão)</h2>
        <p className="text-texto-2">Pagamentos do Stripe dos planos do LapsMate, com os dados que o cliente lá deu. {ligado ? `Emitem-se no ${NOME_PROGRAMA[ligado]}.` : "Liga um programa em baixo para emitires daqui."}</p>
        <Suspense fallback={<p>A ler o Stripe…</p>}><FaturasCartao supabase={supabase} lang={lang} programa={ligado} /></Suspense>
      </section>
      <Programas lang={lang} lista={programas} abertas={abertas} volta={`${site}/pt/admin/pagamentos/moloni`} />
    </div>
  );
}
