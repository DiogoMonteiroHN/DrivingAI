import type { Metadata } from "next";
import Link from "next/link";
import { notFound } from "next/navigation";
import { hasLocale } from "@/i18n/config";
import { exigirSuperAdmin } from "@/lib/admin";
import { Cartao } from "../../_painel/blocos";

// Super Admin → Relatórios de erro (PLANO §4.30). Ferramenta interna: só em português.
export const metadata: Metadata = { robots: { index: false, follow: false } };

type Linha = { id: number; created_at: string; versao: string; tipo: string | null; area: string | null; mensagem: string | null; com_conta: boolean };

const TIPOS = ["erro", "encravou", "fechou sozinha", "reportado pelo piloto"];

export default async function Relatorios({ params, searchParams }: PageProps<"/[lang]/admin/relatorios">) {
  const { lang } = await params;
  if (!hasLocale(lang)) notFound();
  const supabase = await exigirSuperAdmin();
  const q = await searchParams;
  const tipo = typeof q.tipo === "string" && TIPOS.includes(q.tipo) ? q.tipo : null;
  let pedido = supabase
    .from("crash_reports")
    .select("id, created_at, versao, tipo:relatorio->>kind, area:relatorio->>area, mensagem:relatorio->>message, user_id")
    .order("created_at", { ascending: false })
    .limit(200);
  if (tipo) pedido = pedido.eq("relatorio->>kind", tipo);
  const { data, error } = await pedido;
  const linhas: Linha[] = (data ?? []).map((r) => ({
    id: r.id as number,
    created_at: r.created_at as string,
    versao: r.versao as string,
    tipo: (r.tipo as string | null) ?? null,
    area: (r.area as string | null) ?? null,
    mensagem: (r.mensagem as string | null) ?? null,
    com_conta: r.user_id !== null,
  }));
  const quando = new Intl.DateTimeFormat("pt-PT", { dateStyle: "short", timeStyle: "medium", timeZone: "Europe/Lisbon" });
  return (
    <div className="mx-auto flex w-full max-w-6xl flex-col gap-5">
      <h1 id="titulo" className="font-titulo text-4xl font-bold">Relatórios de erro</h1>
      <p className="text-texto-2">
        Os últimos 200 (guardados 90 dias; horas de Lisboa). Sem dados pessoais: e-mails, nomes nas pastas, PCs de rede e IPs públicos são apagados na app e no servidor.
      </p>
      <nav aria-label="Filtrar por tipo" className="flex flex-wrap gap-2 text-sm">
        <Link href={`/${lang}/admin/relatorios`} aria-current={!tipo ? "page" : undefined} className="border border-linha-forte px-3 py-2">Todos</Link>
        {TIPOS.map((t) => (
          <Link key={t} href={`/${lang}/admin/relatorios?tipo=${encodeURIComponent(t)}`} aria-current={tipo === t ? "page" : undefined}
            className="border border-linha-forte px-3 py-2">{t}</Link>
        ))}
      </nav>
      {error && <p role="alert" className="text-vermelho-dado">Não foi possível ler os relatórios.</p>}
      {linhas.length === 0 && !error ? (
        <p>Nenhum relatório.</p>
      ) : (
        <Cartao>
        <div className="overflow-x-auto" tabIndex={0} role="region" aria-labelledby="titulo">
          <table className="w-full text-left text-sm" aria-labelledby="titulo">
            <thead>
              <tr className="border-b border-linha-forte">
                <th scope="col" className="p-2">Quando</th>
                <th scope="col" className="p-2">Tipo</th>
                <th scope="col" className="p-2">Área</th>
                <th scope="col" className="p-2">Mensagem</th>
                <th scope="col" className="p-2">Versão</th>
                <th scope="col" className="p-2">Conta</th>
              </tr>
            </thead>
            <tbody>
              {linhas.map((r) => (
                <tr key={r.id} className="border-b border-linha align-top">
                  <td className="p-2 whitespace-nowrap">
                    <Link href={`/${lang}/admin/relatorios/${r.id}`} className="underline"
                      aria-label={`Abrir o relatório de ${quando.format(new Date(r.created_at))}`}>{quando.format(new Date(r.created_at))}</Link>
                  </td>
                  <td className="p-2">{r.tipo}</td>
                  <td className="p-2">{r.area}</td>
                  <td className="p-2 break-words">{(r.mensagem ?? "").slice(0, 160)}</td>
                  <td className="p-2">{r.versao}</td>
                  <td className="p-2">{r.com_conta ? "sim" : "anónimo"}</td>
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
