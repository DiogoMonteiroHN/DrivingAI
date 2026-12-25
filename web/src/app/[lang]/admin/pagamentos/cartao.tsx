import { Cartao } from "../../_painel/blocos";
import { chamarFaturacao } from "@/lib/pagamentos";
import type { ClienteConfirmado } from "@/lib/supabase-cliente";
import { numeroFaturaCartao } from "./acoes";
import { Emitir, type EstadoFatura, pelaApp } from "./emitir";

// Pagamentos com cartão para faturar: lidos no Stripe a cada visita (aqui não se guardam os dados
// do cliente, só o número da fatura). Ferramenta interna: só em português.
type Linha = {
  id: string; valor_cents: number; pago_em: string; plano: string; periodo: string; iva_cents: number | null; numero_stripe: string; motivo: string | null;
  cliente: { pais: string | null; codigo_postal: string | null; localidade: string | null; rua: string; nome: string; nif: string | null; email: string };
  fatura: EstadoFatura;
};
const MOTIVO: Record<string, string> = {
  valor: "O valor pago não é o total, ou há uma nota de crédito no Stripe.", moeda: "O pagamento não foi em euros.", nif: "O número fiscal não é um NIF português.",
  misto: "Esta fatura do Stripe junta lugares extra, acertos ou mais do que um plano.",
};
const euros = (c: number) => new Intl.NumberFormat("pt-PT", { style: "currency", currency: "EUR" }).format(c / 100);
const dia = new Intl.DateTimeFormat("pt-PT", { dateStyle: "short", timeZone: "Europe/Lisbon" });

export async function FaturasCartao({ supabase, lang, programa }: { supabase: ClienteConfirmado; lang: string; programa: string | null }) {
  const r = await chamarFaturacao(supabase, { acao: "cartao" });
  const lista = r.status === 200 && Array.isArray(r.corpo?.lista) ? r.corpo.lista as Linha[] : null;
  if (!lista) return <p role="alert" className="text-vermelho-dado">Não foi possível ler os pagamentos com cartão no Stripe. Vê-os lá e tenta outra vez.</p>;
  const outras = Number(r.corpo?.outras) || 0;
  const aviso = outras > 0 && (
    <p className="border-l-4 border-cobre p-3">
      {outras === 1 ? "Há 1 fatura paga no Stripe com um preço que o LapsMate não conhece" : `Há ${outras} faturas pagas no Stripe com preços que o LapsMate não conhece`}: não {outras === 1 ? "está" : "estão"} nesta lista. Vê no Stripe se também são para faturar.
    </p>
  );
  if (lista.length === 0) return aviso || <p>Ainda não há pagamentos a sério com cartão.</p>;
  const falta = lista.filter((f) => f.fatura?.estado !== "emitida").length;
  return (
    <>
      <p className="font-semibold">{falta === 0 ? "Os pagamentos desta lista estão todos faturados." : `Por faturar: ${falta}.`}{r.corpo?.mais === true ? " Só se veem os últimos 100 pagamentos: os mais antigos estão no Stripe." : ""}</p>
      {aviso}
      <ul className="flex flex-col gap-3">
        {lista.map((f) => {
          const morada = [f.cliente.rua, [f.cliente.codigo_postal, f.cliente.localidade].filter(Boolean).join(" "), f.cliente.pais].filter(Boolean).join(", ");
          return (
            <li key={f.id}>
              <Cartao>
                <p className="font-semibold">{dia.format(new Date(f.pago_em))} · {euros(f.valor_cents)} · {f.plano === "equipa" ? "Equipa" : "Pro"}, {f.periodo === "anual" ? "1 ano" : "1 mês"} · Cartão</p>
                <dl className="grid w-fit grid-cols-[auto_1fr] gap-x-4 gap-y-1">
                  <dt className="text-texto-3">Nome</dt><dd>{f.cliente.nome || "—"}</dd>
                  <dt className="text-texto-3">NIF</dt><dd className="tabular-nums">{f.cliente.nif === "?" ? "número fiscal de outro país (ver no Stripe)" : f.cliente.nif ?? "não indicou (consumidor final)"}</dd>
                  <dt className="text-texto-3">Morada</dt><dd>{morada || "—"}</dd>
                  <dt className="text-texto-3">E-mail</dt><dd className="break-all">{f.cliente.email || "—"}</dd>
                  <dt className="text-texto-3">IVA no Stripe</dt><dd>{f.iva_cents === null ? "—" : euros(f.iva_cents)}</dd>
                </dl>
                <p className="text-sm break-all text-texto-3">Pagamento {f.numero_stripe || f.id}</p>
                {f.motivo && MOTIVO[f.motivo] && <p className="border-l-4 border-cobre p-3">{MOTIVO[f.motivo]} Emite-a à mão no programa.</p>}
                <Emitir lang={lang} id={f.id} programa={f.motivo ? null : programa} fatura={f.fatura} />
                <form action={numeroFaturaCartao} className="flex flex-wrap items-end gap-3">
                  <input type="hidden" name="lang" value={lang} />
                  <input type="hidden" name="id" value={f.id} />
                  <label className="flex flex-col gap-1">
                    <span>Número da fatura</span>
                    <input name="numero" defaultValue={f.fatura?.numero ?? ""} maxLength={60} pattern="[A-Za-z0-9 .\/_\-]*" placeholder="FT 2026/1" readOnly={pelaApp(f.fatura)}
                      className="min-h-11 rounded-lg border border-linha-forte bg-fundo px-3" />
                  </label>
                  {!pelaApp(f.fatura) && <button type="submit" className="min-h-11 cursor-pointer rounded-lg border border-linha-forte px-4 font-semibold">Guardar</button>}
                </form>
              </Cartao>
            </li>
          );
        })}
      </ul>
    </>
  );
}
