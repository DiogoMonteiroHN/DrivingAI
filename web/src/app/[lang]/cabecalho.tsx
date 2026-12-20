import Image from "next/image";
import Link from "next/link";
import { cookies } from "next/headers";
import { COOKIE_TEMA, HTML_LANG, LOCALES, NOME_LINGUA, type Locale, temaValido } from "@/i18n/config";
import type { Dictionary } from "@/i18n/dictionaries";
import { supabaseServidor } from "@/lib/supabase";
import { BotaoTema } from "./tema";

/** Há sessão? Só com o cookie do Supabase, e verificada localmente (getClaims: chaves
 *  públicas em cache), sem ir ao Auth em cada página. Sem Supabase: nenhum link de conta. */
async function estadoConta(): Promise<"sem-contas" | "fora" | "dentro"> {
  const jar = await cookies();
  if (!jar.getAll().some((c) => c.name.startsWith("sb-"))) {
    return (await supabaseServidor()) ? "fora" : "sem-contas";
  }
  const supabase = await supabaseServidor();
  if (!supabase) return "sem-contas";
  const { data } = await supabase.auth.getClaims().catch(() => ({ data: null }));
  return data?.claims?.sub ? "dentro" : "fora";
}

/** Cabeçalho de todas as páginas: logótipo, línguas e tema. */
export async function Cabecalho({ lang, d }: { lang: Locale; d: Dictionary }) {
  const tema = temaValido((await cookies()).get(COOKIE_TEMA)?.value);
  const conta = await estadoConta();
  return (
    <header className="flex items-center justify-between border-b border-linha px-5 py-3">
      <Link href={`/${lang}`} className="flex items-center gap-2">
        {/* Os dois ícones (o CSS mostra o do tema); só o do tema atual carrega já. */}
        <Image src="/lapsmate-icone-claro.png" alt="" width={32} height={32}
          loading={tema === "claro" ? "eager" : "lazy"} className="logo-claro" />
        <Image src="/lapsmate-icone-escuro.png" alt="" width={32} height={32}
          loading={tema === "escuro" ? "eager" : "lazy"} className="logo-escuro" />
        <span className="font-marca text-xl font-bold italic">LapsMate</span>
      </Link>
      <nav aria-label={d.nav.language} className="flex items-center gap-1 text-sm">
        {LOCALES.map((l) => (
          <Link
            key={l}
            href={`/${l}`}
            hrefLang={HTML_LANG[l]}
            lang={HTML_LANG[l]}
            aria-label={NOME_LINGUA[l]}
            aria-current={l === lang ? "page" : undefined}
            className={`min-h-11 px-2 py-3 uppercase tracking-wider ${
              l === lang ? "text-texto" : "text-texto-3 hover:text-texto"
            }`}
          >
            {l}
          </Link>
        ))}
        {conta !== "sem-contas" && (
          <Link
            href={conta === "dentro" ? `/${lang}/conta/sessoes` : `/${lang}/entrar`}
            className="min-h-11 px-3 py-3 text-texto-2 hover:text-texto"
          >
            {conta === "dentro" ? d.nav.conta : d.nav.entrar}
          </Link>
        )}
        <BotaoTema inicial={tema} rotulos={{ claro: d.nav.toLight, escuro: d.nav.toDark }} />
      </nav>
    </header>
  );
}
