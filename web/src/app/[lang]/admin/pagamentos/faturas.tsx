import type { DadosEmpresa } from "@/legal/tipos";
import { Cartao } from "../../_painel/blocos";
import { guardarNumeroFatura } from "./acoes";
import { Emitir, type EstadoFatura, pelaApp } from "./emitir";

// Pagamentos por Multibanco e MB WAY (a sério) para faturar: emitir no programa ligado, ou os dados
// para o fazer à mão e o número da fatura. Ferramenta interna: só em português.
export type Fatura = {
  id: string; pago_em: string; valor_cents: number; plano: string; periodo: string; metodo: string; fornecedor: string; estado: string;
  nome: string | null; nif: string | null; morada: string | null; email: string | null; fatura_numero: string | null; fatura_em: string | null;
  resolucao_em: string | null; inicio: string | null; fim: string | null; conta_apagada: boolean;
  emissao: EstadoFatura;
};
const euros = (c: number) => new Intl.NumberFormat("pt-PT", { style: "currency", currency: "EUR" }).format(c / 100);
const dia = new Intl.DateTimeFormat("pt-PT", { dateStyle: "short", timeZone: "Europe/Lisbon" });

/** Rascunho de e-mail (abre no programa de e-mail de quem trata). */
export const correio = (para: string, assunto: string, linhas: string[]) =>
  `mailto:${encodeURIComponent(para)}?subject=${encodeURIComponent(assunto)}&body=${encodeURIComponent(linhas.join("\r\n"))}`;

/** Quem somos, no fim de cada e-mail (só o que está preenchido nos Dados da empresa). */
export const assinatura = (e: DadosEmpresa) =>
  ["LapsMate", e.EMPRESA, e.NIF && `NIF ${e.NIF}`, e.MORADA, e.TELEFONE, e.EMAIL].filter((x): x is string => !!x?.trim());

/** A confirmação da compra que segue com a fatura: o que se comprou, por quanto e os direitos. */
function correioFatura(f: Fatura, site: string, empresa: DadosEmpresa): string {
  return correio(f.email!, `LapsMate: a tua fatura (${f.id})`, [
    "Olá,", "", "Segue em anexo a fatura da tua compra no LapsMate:", "",
    `Compra: ${f.id}`,
    `Plano: ${f.plano === "equipa" ? "Equipa" : "Pro"}, ${f.periodo === "anual" ? "1 ano" : "1 mês"}${f.fim ? `, até ${dia.format(new Date(f.fim))}` : ""}. Não renova sozinho.`,
    `Valor pago: ${euros(f.valor_cents)}, a ${dia.format(new Date(f.pago_em))}`, "",
    `Tens 14 dias a contar do pagamento para resolver o contrato, sem dizer porquê: ${site}/pt/conta/plano (ou responde a este e-mail).`,
    `Modelo, se quiseres usá-lo: "Para ${[empresa.EMPRESA, empresa.MORADA, empresa.EMAIL].filter(Boolean).join(", ")}: comunico que resolvo o meu contrato relativo ao plano LapsMate ${f.plano === "equipa" ? "Equipa" : "Pro"}, compra n.º ${f.id}, paga em ${dia.format(new Date(f.pago_em))}. Nome: … Morada: … Data: …"`,
    `Termos: ${site}/pt/termos`, "", ...assinatura(empresa),
  ]);
}

export function Faturas({ lang, lista, site, empresa, programa }: { lang: string; lista: Fatura[]; site: string; empresa: DadosEmpresa; programa: string | null }) {
  const falta = lista.filter((f) => !f.fatura_numero).length;
  return (
    <section id="faturas" aria-labelledby="faturas-titulo" className="flex scroll-mt-8 flex-col gap-3">
      <h2 id="faturas-titulo" className="font-titulo text-2xl font-bold">Faturas (Multibanco e MB WAY)</h2>
      <p className="text-texto-2">
        Com o Vendus ou o Moloni ligado (em baixo), emites daqui. Sem isso, ou quando o cliente não é de Portugal continental, emite a fatura
        no teu programa com estes dados e escreve aqui o número. O e-mail com a fatura mandas tu. Se depois devolveres o dinheiro, emite a nota de crédito no programa.
      </p>
      {lista.length === 0 ? <p>Ainda não há pagamentos a sério.</p> : (
        <>
          <p className="font-semibold">{falta === 0 ? "Tudo faturado." : `Por faturar: ${falta}.`}</p>
          <ul className="flex flex-col gap-3">
            {lista.map((f) => (
              <li key={f.id}>
                <Cartao>
                  <p className="font-semibold">
                    {dia.format(new Date(f.pago_em))} · {euros(f.valor_cents)} · {f.plano === "equipa" ? "Equipa" : "Pro"}, {f.periodo === "anual" ? "1 ano" : "1 mês"} · {f.metodo === "mbway" ? "MB WAY" : "Multibanco"} ({f.fornecedor})
                  </p>
                  {f.nome ? (
                    <dl className="grid w-fit grid-cols-[auto_1fr] gap-x-4 gap-y-1">
                      <dt className="text-texto-3">Nome</dt><dd>{f.nome}</dd>
                      <dt className="text-texto-3">NIF</dt><dd className="tabular-nums">{f.nif ?? "não indicou (consumidor final)"}</dd>
                      <dt className="text-texto-3">Morada</dt><dd>{f.morada || "—"}</dd>
                      <dt className="text-texto-3">E-mail</dt><dd className="break-all">{f.email ?? "—"}</dd>
                    </dl>
                  ) : f.fatura_numero ? <p>A conta foi apagada; os dados estão na fatura.</p> : <p>A conta foi apagada e não ficaram dados: emite a consumidor final.</p>}
                  <p className="text-sm text-texto-3">Compra {f.id}</p>
                  {f.estado === "pago_sem_efeito" && <p className="border-l-4 border-cobre p-3">Pago mas sem efeito no plano: é para devolver.</p>}
                  {f.resolucao_em && <p className="border-l-4 border-cobre p-3">Resolveu o contrato a {dia.format(new Date(f.resolucao_em))}: é para devolver.</p>}
                  {f.conta_apagada && f.nome && <p className="border-l-4 border-cobre p-3">A conta foi apagada: ao guardares o número da fatura, estes dados apagam-se de vez.</p>}
                  <Emitir lang={lang} id={f.id} programa={f.estado === "pago" && !f.conta_apagada ? programa : null} fatura={f.emissao} />
                  <form action={guardarNumeroFatura} className="flex flex-wrap items-end gap-3">
                    <input type="hidden" name="lang" value={lang} />
                    <input type="hidden" name="id" value={f.id} />
                    <label className="flex flex-col gap-1">
                      <span>Número da fatura</span>
                      <input name="numero" defaultValue={f.fatura_numero ?? ""} maxLength={60} pattern="[A-Za-z0-9 .\/_\-]*" placeholder="FT 2026/1" readOnly={pelaApp(f.emissao)} className="min-h-11 rounded-lg border border-linha-forte bg-fundo px-3" />
                    </label>
                    {!pelaApp(f.emissao) && <button type="submit" className="min-h-11 cursor-pointer rounded-lg border border-linha-forte px-4 font-semibold">Guardar</button>}
                    {f.email && <a className="inline-flex min-h-11 items-center underline" href={correioFatura(f, site, empresa)}>Preparar o e-mail da fatura</a>}
                  </form>
                </Cartao>
              </li>
            ))}
          </ul>
        </>
      )}
    </section>
  );
}
