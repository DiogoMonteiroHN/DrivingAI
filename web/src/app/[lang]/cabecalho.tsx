import Image from "next/image";
import Link from "next/link";
import { cookies, headers } from "next/headers";
import { COOKIE_TEMA, HTML_LANG, NOME_LINGUA, type Locale, temaValido } from "@/i18n/config";
import type { Dictionary } from "@/i18n/dictionaries";
import { linguasDisponiveis } from "@/lib/linguas";
import { supabaseConfigurado } from "@/lib/supabase";
import { BotaoTema } from "./tema";

/** Cabeçalho de todas as páginas: logótipo, línguas e tema. */
export async function Cabecalho({ lang, d, atual }: { lang: Locale; d: Dictionary; atual?: "conta" | "entrar" }) {
  const tema = temaValido((await cookies()).get(COOKIE_TEMA)?.value);
  // Só as línguas em beta ou ativas (estado da base de dados, que o Super Admin muda).
  const { visiveis } = await linguasDisponiveis();
  // Sessão já validada pelo proxy (x-lapsmate-sessao; o cliente não o consegue pôr).
  const conta = !supabaseConfigurado()
    ? "sem-contas"
    : (await headers()).get("x-lapsmate-sessao") === "1"
      ? "dentro"
      : "fora";
  return (
    <header className="flex flex-wrap items-center justify-between gap-x-4 gap-y-1 border-b border-linha px-5 py-3">
      <Link href={`/${lang}`} className="flex items-center gap-2">
        {/* Os dois ícones (o CSS mostra o do tema); só o do tema atual carrega já. */}
        <Image src="/lapsmate-icone-claro.png" alt="" width={32} height={32}
          loading={tema === "claro" ? "eager" : "lazy"} className="logo-claro" />
        <Image src="/lapsmate-icone-escuro.png" alt="" width={32} height={32}
          loading={tema === "escuro" ? "eager" : "lazy"} className="logo-escuro" />
        <span className="font-marca text-xl font-bold italic">LapsMate</span>
      </Link>
      {/* Em ecrãs estreitos, línguas, conta e tema passam para a linha de baixo. */}
      <div className="flex flex-wrap items-center gap-1 text-sm">
      <nav aria-label={d.nav.language} className="flex items-center gap-1">
        {visiveis.map((l) => (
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
      </nav>
        {conta !== "sem-contas" && (
          <Link
            href={conta === "dentro" ? `/${lang}/conta` : `/${lang}/entrar`}
            aria-current={(conta === "dentro" && atual === "conta") || (conta === "fora" && atual === "entrar") ? "page" : undefined}
            className="min-h-11 whitespace-nowrap px-3 py-3 text-texto-2 hover:text-texto"
          >
            {conta === "dentro" ? d.nav.conta : d.nav.entrar}
          </Link>
        )}
        <BotaoTema inicial={tema} rotulos={{ claro: d.nav.toLight, escuro: d.nav.toDark }} />
      </div>
    </header>
  );
}
