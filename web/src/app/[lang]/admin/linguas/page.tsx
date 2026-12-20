import type { Metadata } from "next";
import { notFound } from "next/navigation";
import { hasLocale } from "@/i18n/config";
import { exigirSuperAdmin } from "@/lib/admin";
import { nomes } from "@/lib/linguas-pedidas";
import { Cartao } from "../../_painel/blocos";

// Super Admin → Línguas pedidas (PLANO §4.32): para decidir a próxima língua a preparar.
// Ferramenta interna: só em português.
export const metadata: Metadata = { robots: { index: false, follow: false } };

type Linha = { lingua: string; pais: string; pedidos: number; pagos: number; ultimo: string; comentarios: string[] | null };

export default async function LinguasPedidas({ params }: PageProps<"/[lang]/admin/linguas">) {
  const { lang } = await params;
  if (!hasLocale(lang)) notFound();
  const supabase = await exigirSuperAdmin();
  const { data, error } = await supabase.rpc("linguas_pedidas");
  const linhas = (data ?? []) as Linha[];
  const n = nomes("pt-PT");
  const quando = new Intl.DateTimeFormat("pt-PT", { dateStyle: "short", timeZone: "Europe/Lisbon" });
  return (
    <div className="mx-auto flex w-full max-w-6xl flex-col gap-5">
      <h1 id="titulo" className="font-titulo text-4xl font-bold">Línguas pedidas</h1>
      <p className="text-texto-2">Pedidos dos pilotos (um por língua e país), os mais pedidos primeiro. &quot;Pagos&quot; = pedidos de quem tem o plano Pro ou Equipa.</p>
      {error && <p role="alert" className="text-vermelho-dado">Não foi possível ler os pedidos.</p>}
      {linhas.length === 0 && !error ? (
        <p>Ainda não há pedidos.</p>
      ) : (
        <Cartao>
          <div className="overflow-x-auto" tabIndex={0} role="region" aria-labelledby="titulo">
            <table className="w-full text-left text-sm" aria-labelledby="titulo">
              <thead>
                <tr className="border-b border-linha-forte">
                  <th scope="col" className="p-2">Língua</th>
                  <th scope="col" className="p-2">País</th>
                  <th scope="col" className="p-2 text-right">Pedidos</th>
                  <th scope="col" className="p-2 text-right">Pagos</th>
                  <th scope="col" className="p-2">Último</th>
                  <th scope="col" className="p-2">Comentários recentes</th>
                </tr>
              </thead>
              <tbody>
                {linhas.map((l) => (
                  <tr key={`${l.lingua}-${l.pais}`} className="border-b border-linha align-top">
                    <th scope="row" className="p-2 font-normal">{n.lingua(l.lingua)}</th>
                    <td className="p-2">{n.pais(l.pais)}</td>
                    <td className="p-2 text-right tabular-nums">{l.pedidos}</td>
                    <td className="p-2 text-right tabular-nums">{l.pagos}</td>
                    <td className="p-2 whitespace-nowrap">{quando.format(new Date(l.ultimo))}</td>
                    <td className="p-2 break-words">
                      {(l.comentarios ?? []).map((c, i) => <p key={i} className="text-texto-2">«{c}»</p>)}
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        </Cartao>
      )}
    </div>
  );
}
