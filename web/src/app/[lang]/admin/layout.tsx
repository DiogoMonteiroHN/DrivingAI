import Link from "next/link";
import { TriangleAlert } from "lucide-react";
import { HTML_LANG, hasLocale, type Locale } from "@/i18n/config";
import { getDictionary } from "@/i18n/dictionaries";
import { AVISO_PCT, megas, ocupado, type EspacoExtras } from "@/lib/admin-extras";
import { supabaseServidor } from "@/lib/supabase";
import { LayoutPainel } from "../_painel/layout-painel";

export default async function Layout({ children, params }: LayoutProps<"/[lang]/admin">) {
  const { lang } = await params;
  return (
    <LayoutPainel lang={lang}>
      {hasLocale(lang) && <AvisoEspaco lang={lang} />}
      {children}
    </LayoutPainel>
  );
}

/** Os extras da volta partilham o espaço grátis com tudo o resto: avisa-se antes de encher. Quem não é
 *  Super Admin com 2FA (ou um servidor sem os extras) recebe um erro da base de dados e não vê nada. */
async function AvisoEspaco({ lang }: { lang: Locale }) {
  const supabase = await supabaseServidor();
  const { data } = supabase ? await supabase.rpc("admin_extras") : { data: null };
  const e = data as EspacoExtras | null;
  if (!e || ocupado(e) < AVISO_PCT) return null;
  const t = (await getDictionary(lang)).adminExtras;
  return (
    <p role="status" data-aviso-extras className="mx-auto mb-5 flex w-full max-w-6xl items-start gap-3 rounded-cartao border border-linha-forte bg-superficie p-4">
      <TriangleAlert aria-hidden size={20} strokeWidth={1.75} className="mt-0.5 shrink-0 text-amarelo" />
      <span>
        {t.aviso.replace("{p}", String(ocupado(e))).replace("{x}", megas(e.bytes, HTML_LANG[lang])).replace("{y}", megas(e.teto, HTML_LANG[lang]))}{" "}
        <Link className="font-semibold underline" href={`/${lang}/admin/extras`}>{t.ver}</Link>
      </span>
    </p>
  );
}
