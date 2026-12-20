import Link from "next/link";
import { notFound } from "next/navigation";
import { hasLocale, SEP_DECIMAL } from "@/i18n/config";
import { getDictionary } from "@/i18n/dictionaries";
import { linhasDoSetup } from "@/lib/biblioteca";
import { rotuloPista } from "@/lib/pistas";
import { supabaseServidor } from "@/lib/supabase";
import { tempoVolta } from "@/lib/tempos";

// Um setup da biblioteca (página pública): valores, tempo e avaliação. O autor só pelo nome
// público; nunca a data nem outros dados da conta.
const UUID = /^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/;

type Setup = {
  id: string; user_id: string; pista: string; condicao: string; temperatura_pista: number | null; tipo: string;
  valores: unknown; tempo_ms: number | null; avaliacao_media: number | string; avaliacoes: number; copias: number;
};

export default async function SetupBiblioteca({ params }: PageProps<"/[lang]/biblioteca/[id]">) {
  const { lang, id } = await params;
  if (!hasLocale(lang)) notFound();
  const d = await getDictionary(lang);
  const t = d.biblioteca;
  const sep = SEP_DECIMAL[lang];
  const supabase = UUID.test(id) ? await supabaseServidor() : null;
  let s: Setup | null = null;
  let autor = "";
  if (supabase) {
    const { data } = await supabase
      .from("public_setups")
      .select("id, user_id, pista, condicao, temperatura_pista, tipo, valores, tempo_ms, avaliacao_media, avaliacoes, copias")
      .eq("id", id)
      .maybeSingle();
    s = (data as Setup | null) ?? null;
    if (s) {
      const { data: n } = await supabase.rpc("nome_publico", { uid: s.user_id });
      autor = typeof n === "string" ? n : "";
    }
  }
  const voltar = <Link href={`/${lang}/biblioteca`} className="w-fit underline">{t.voltar}</Link>;
  if (!s) {
    return (
      <main className="mx-auto flex w-full max-w-3xl flex-col gap-4 p-6">
        <h1 className="font-titulo text-3xl font-bold">{t.naoExiste}</h1>
        {voltar}
      </main>
    );
  }
  const condicoes = d.conta.progresso.condicoes as Record<string, string>;
  const nomes = t.nomesValores as Record<string, string>;
  const num = (v: number | boolean) => (typeof v === "boolean" ? (v ? "✓" : "—") : String(v).replace(".", sep));
  return (
    <main className="mx-auto flex w-full max-w-3xl flex-col gap-5 p-6">
      {voltar}
      <h1 className="font-titulo text-4xl font-bold">{t.setup.replace("{autor}", autor || "—")}</h1>
      <p className="text-lg text-texto-2">
        {[
          rotuloPista(s.pista, d.conta.sessoes.pistaId, lang),
          condicoes[s.condicao] ?? s.condicao,
          t.tipos[s.tipo as keyof typeof t.tipos] ?? s.tipo,
          s.temperatura_pista !== null ? t.temperatura.replace("{t}", String(s.temperatura_pista)) : null,
        ].filter(Boolean).join(" · ")}
      </p>
      <dl className="grid grid-cols-3 gap-4">
        <div><dt className="text-sm text-texto-3">{t.tempo}</dt><dd className="font-titulo text-2xl tabular-nums">{s.tempo_ms ? tempoVolta(s.tempo_ms, sep) : t.semTempo}</dd></div>
        <div><dt className="text-sm text-texto-3">{t.avaliacao}</dt><dd className="font-titulo text-2xl tabular-nums">
          {s.avaliacoes > 0 ? t.avaliacoes.replace("{media}", Number(s.avaliacao_media).toFixed(1).replace(".", sep)).replace("{n}", String(s.avaliacoes)) : t.semAvaliacoes}
        </dd></div>
        <div><dt className="text-sm text-texto-3">{t.copias}</dt><dd className="font-titulo text-2xl tabular-nums">{s.copias}</dd></div>
      </dl>
      <section aria-labelledby="valores" className="flex flex-col gap-2 rounded-cartao border border-linha bg-superficie p-5 shadow-cartao">
        <h2 id="valores" className="font-titulo text-2xl font-bold">{t.valores}</h2>
        <table className="w-full text-left">
          <tbody>
            {linhasDoSetup(s.valores).map(([k, v]) => (
              <tr key={k} className="border-b border-linha align-top">
                <th scope="row" className="p-2 font-normal">{Object.hasOwn(nomes, k) ? nomes[k] : k}</th>
                <td className="p-2 text-right tabular-nums">
                  {Array.isArray(v)
                    ? v.map(([k2, x]) => <span key={k2} className="block">{Object.hasOwn(nomes, k2) ? nomes[k2] : k2}: {num(x)}</span>)
                    : num(v)}
                </td>
              </tr>
            ))}
          </tbody>
        </table>
      </section>
    </main>
  );
}
