import type { Metadata } from "next";
import { cookies } from "next/headers";
import { notFound } from "next/navigation";
import { hasLocale } from "@/i18n/config";
import { getDictionary } from "@/i18n/dictionaries";
import { TEXTOS_LEGAIS } from "@/legal";
import { chavesAtivas, COOKIE_CONSENTIMENTO, idsDoAmbiente, lerConsentimento, temPixeis } from "@/lib/consentimento";
import { PaginaLegal } from "../_legal/pagina-legal";
import { escolherCookies } from "../cookies-acoes";

export async function generateMetadata({ params }: PageProps<"/[lang]/cookies">): Promise<Metadata> {
  const { lang } = await params;
  if (!hasLocale(lang)) return {};
  const t = TEXTOS_LEGAIS[lang].cookies;
  return { title: t.titulo, description: t.resumo };
}

export default async function Pagina({ params }: PageProps<"/[lang]/cookies">) {
  const { lang } = await params;
  if (!hasLocale(lang)) notFound();
  const d = await getDictionary(lang);
  // Mudar a escolha a qualquer momento (só quando há pixels configurados).
  const ids = idsDoAmbiente();
  const escolha = temPixeis(ids) ? lerConsentimento((await cookies()).get(COOKIE_CONSENTIMENTO)?.value, ids) : null;
  const t = d.cookies;
  const botao = "min-h-11 cursor-pointer rounded-lg border border-linha-forte bg-fundo px-4 font-semibold";
  const extra = temPixeis(ids) && (
    <section aria-labelledby="escolha-pixeis" className="flex flex-col gap-3 rounded-cartao border border-linha-forte p-4">
      <h2 id="escolha-pixeis" className="font-titulo text-2xl font-bold">{t.mudarTitulo}</h2>
      <p>{t.agora.replace("{estado}", t.estados[escolha ?? "nenhum"])}</p>
      <form action={escolherCookies} className="flex gap-2">
        <input type="hidden" name="lang" value={lang} />
        <input type="hidden" name="voltar" value={`/${lang}/cookies`} />
        <input type="hidden" name="mostrados" value={chavesAtivas(ids).join(",")} />
        <button type="submit" name="escolha" value="recusado" className={botao}>{t.recusar}</button>
        <button type="submit" name="escolha" value="aceito" className={botao}>{t.aceitar}</button>
      </form>
    </section>
  );
  return <PaginaLegal lang={lang} d={d} doc="cookies" extra={extra} />;
}
