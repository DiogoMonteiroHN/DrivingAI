import type { Metadata } from "next";
import Link from "next/link";
import { notFound } from "next/navigation";
import { hasLocale } from "@/i18n/config";
import { exigirSuperAdmin } from "@/lib/admin";

export const metadata: Metadata = { robots: { index: false, follow: false } };

type LinhaLog = { at_ms?: number; level?: string; area?: string; text?: string };
type Corpo = { os?: string; kind?: string; area?: string; message?: string; description?: string; log?: LinhaLog[] };

const texto = (v: unknown) => (typeof v === "string" ? v : "");

/** Um relatório: o que falhou, o que o piloto escreveu e o registo dos últimos minutos. */
export default async function Relatorio({ params }: PageProps<"/[lang]/admin/relatorios/[id]">) {
  const { lang, id } = await params;
  if (!hasLocale(lang) || !/^\d{1,18}$/.test(id)) notFound();
  const supabase = await exigirSuperAdmin();
  const { data } = await supabase
    .from("crash_reports")
    .select("id, created_at, versao, device_id, user_id, relatorio")
    .eq("id", id)
    .maybeSingle();
  if (!data) notFound();
  const c = (data.relatorio ?? {}) as Corpo;
  const log: LinhaLog[] = Array.isArray(c.log)
    ? c.log.slice(-3000).filter((l): l is LinhaLog => !!l && typeof l === "object")
    : [];
  const quando = new Intl.DateTimeFormat("pt-PT", { dateStyle: "long", timeStyle: "medium", timeZone: "Europe/Lisbon" });
  return (
    <main className="mx-auto flex w-full max-w-6xl flex-1 flex-col gap-5 px-5 py-10">
      <Link href={`/${lang}/admin/relatorios`} className="w-fit underline">← Todos os relatórios</Link>
      <h1 className="font-titulo text-3xl font-bold">{texto(c.kind)} — {texto(c.area)}</h1>
      <dl className="grid grid-cols-[max-content_1fr] gap-x-4 gap-y-1">
        <dt className="text-texto-3">Quando</dt><dd>{quando.format(new Date(data.created_at as string))}</dd>
        <dt className="text-texto-3">Versão</dt><dd>{texto(data.versao)}</dd>
        <dt className="text-texto-3">Sistema</dt><dd>{texto(c.os)}</dd>
        <dt className="text-texto-3">PC (id anónimo)</dt><dd className="font-mono text-sm">{texto(data.device_id)}</dd>
        <dt className="text-texto-3">Conta</dt><dd className="font-mono text-sm">{data.user_id ? texto(data.user_id) : "anónimo"}</dd>
      </dl>
      <section>
        <h2 className="font-titulo text-xl font-bold">Mensagem</h2>
        <p className="whitespace-pre-wrap break-words">{texto(c.message)}</p>
      </section>
      {texto(c.description) && (
        <section>
          <h2 className="font-titulo text-xl font-bold">O que o piloto escreveu</h2>
          <p className="whitespace-pre-wrap break-words">{texto(c.description)}</p>
        </section>
      )}
      <section>
        <h2 className="font-titulo text-xl font-bold">Registo ({log.length} linhas)</h2>
        <ol tabIndex={0} aria-label="Registo" className="max-h-[60vh] overflow-auto border border-linha bg-superficie p-2 font-mono text-xs">
          {log.map((l, i) => (
            <li key={i} className={l.level === "Error" ? "text-vermelho-dado" : l.level === "Warn" ? "text-amarelo" : undefined}>
              {(typeof l.at_ms === "number" ? (l.at_ms / 1000).toFixed(1) : "?") + " s"} {texto(l.level)} [{texto(l.area)}] {texto(l.text)}
            </li>
          ))}
        </ol>
      </section>
    </main>
  );
}
