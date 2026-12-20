import Link from "next/link";
import type { Locale } from "@/i18n/config";

/** Navegação da área "conta" (sessões, progresso, desafios, equipa, licença, PCs, ligar um PC). */
export function NavConta({ lang, atual, t }: { lang: Locale; atual: "sessoes" | "progresso" | "desafios" | "equipa" | "licenca" | "pcs"; t: { sessoes: string; progresso: string; desafios: string; equipa: string; licenca: string; pcs: string; ligar: string; rotulo: string } }) {
  const item = (href: string, texto: string, ativo: boolean) => (
    <Link href={href} aria-current={ativo ? "page" : undefined}
      className={`min-h-11 px-3 py-3 ${ativo ? "border-b-2 border-botao text-texto" : "text-texto-3 hover:text-texto"}`}>
      {texto}
    </Link>
  );
  return (
    <nav aria-label={t.rotulo} className="flex flex-wrap gap-2 border-b border-linha text-sm">
      {item(`/${lang}/conta/sessoes`, t.sessoes, atual === "sessoes")}
      {item(`/${lang}/conta/progresso`, t.progresso, atual === "progresso")}
      {item(`/${lang}/conta/desafios`, t.desafios, atual === "desafios")}
      {item(`/${lang}/conta/equipa`, t.equipa, atual === "equipa")}
      {item(`/${lang}/conta/licenca`, t.licenca, atual === "licenca")}
      {item(`/${lang}/conta/pcs`, t.pcs, atual === "pcs")}
      {item(`/${lang}/ligar`, t.ligar, false)}
    </nav>
  );
}
