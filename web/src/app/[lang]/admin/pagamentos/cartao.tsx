import { Cartao } from "../../_painel/blocos";
import { chamarFaturacao } from "@/lib/pagamentos";
import { numeroFaturaCartao } from "./acoes";
import { Emitir } from "./emitir";

// Pagamentos com cartão para faturar: lidos no Stripe a cada visita (aqui não se guardam os dados
// do cliente, só o número da fatura). Ferramenta interna: só em português.
type Linha = {
  id: string; valor_cents: number; pago_em: string; plano: string; periodo: string; iva_cents: number | null; numero_stripe: string; motivo: string | null;
  cliente: { pais: string | null; codigo_postal: string | null; localidade: string | null; rua: string; nome: string; nif: string | null; email: string };
  fatura: { estado: string; numero: string | null; erro: string | null; programa: string } | null;
};
const euros = (c: number) => new Intl.NumberFormat("pt-PT", { style: "currency", currency: "EUR" }).format(c / 100);
const dia = new Intl.DateTimeFormat("pt-PT", { dateStyle: "short", timeZone: "Europe/Lisbon" });

export async function FaturasCartao({ lang, programa }: { lang: string; programa: string | null }) {
  const r = await chamarFaturacao({ acao: "cartao" });
  const lista = r.status === 200 && Array.isArray(r.corpo?.lista) ? r.corpo.lista as Linha[] : null;
  if (!lista) return <p role="alert" className="text-vermelho-dado">Não foi possível ler os pagamentos com cartão no Stripe. Vê-os lá e tenta outra vez.</p>;
  if (lista.length === 0) return <p>Ainda não há pagamentos a sério com cartão.</p>;
  const falta = lista.filter((f) => f.fatura?.estado !== "emitida").length;
  return (
    <>
      <p className="font-semibold">{falta === 0 ? "Tudo faturado." : `Por faturar: ${falta}.`}{r.corpo?.mais === true ? " Só se veem os últimos 100 pagamentos: os mais antigos estão no Stripe." : ""}</p>
      <ul className="flex flex-col gap-3">
        {lista.map((f) => {
          const emitida = f.fatura?.estado === "emitida";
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
                {f.motivo === "valor" && <p className="border-l-4 border-cobre p-3">O valor pago não é o total, ou já houve uma devolução: trata-o à mão.</p>}
                {!emitida && <Emitir lang={lang} id={f.id} programa={programa} tentativa={f.fatura} />}
                <form action={numeroFaturaCartao} className="flex flex-wrap items-end gap-3">
                  <input type="hidden" name="lang" value={lang} />
                  <input type="hidden" name="id" value={f.id} />
                  <label className="flex flex-col gap-1">
                    <span>Número da fatura</span>
                    <input name="numero" defaultValue={f.fatura?.numero ?? ""} maxLength={60} pattern="[A-Za-z0-9 .\/_\-]*" placeholder="FT 2026/1" readOnly={emitida && f.fatura?.programa !== "manual"}
                      className="min-h-11 rounded-lg border border-linha-forte bg-fundo px-3" />
                  </label>
                  {!(emitida && f.fatura?.programa !== "manual") && <button type="submit" className="min-h-11 cursor-pointer rounded-lg border border-linha-forte px-4 font-semibold">Guardar</button>}
                </form>
              </Cartao>
            </li>
          );
        })}
      </ul>
    </>
  );
}
