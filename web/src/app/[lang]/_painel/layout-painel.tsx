import "server-only";
import type { ReactNode } from "react";
import { cookies } from "next/headers";
import { notFound } from "next/navigation";
import { COOKIE_TEMA, FUSO, HTML_LANG, hasLocale, temaValido } from "@/i18n/config";
import { getDictionary } from "@/i18n/dictionaries";
import { linguasDisponiveis } from "@/lib/linguas";
import { entradaDoModulo, MODULOS } from "@/lib/modulos";
import { textoAviso, type TipoAviso } from "@/lib/novidades";
import { pessoaDoPedido } from "./dados";
import { MenuAvisos, MenuPerfil } from "./menus";
import { Moldura } from "./moldura";

/** Moldura comum das páginas com conta (Hub, módulos do piloto, Super Admin). Cada página
 *  continua a verificar a conta / o Super Admin por si: isto é só o desenho. */
export async function LayoutPainel({ lang: l, children }: { lang: string; children: ReactNode }) {
  if (!hasLocale(l)) notFound();
  const lang = l;
  const [d, pessoa, jar, { visiveis }] = await Promise.all([getDictionary(lang), pessoaDoPedido(), cookies(), linguasDisponiveis()]);
  const t = d.painel;
  const planos = t.planos as Record<string, string>;
  const quando = new Intl.DateTimeFormat(HTML_LANG[lang], { dateStyle: "medium", timeStyle: "short", timeZone: FUSO[lang] });
  const dia = new Intl.DateTimeFormat(HTML_LANG[lang], { dateStyle: "long", timeZone: FUSO[lang] });
  const niveis = d.conta.licenca.niveis as Record<string, string>;
  const avisos = (pessoa?.novidades.avisos ?? []).map((a) => {
    const modulo = MODULOS.find((m) => m.id === a.modulo);
    const entrada = modulo ? entradaDoModulo(modulo) : null;
    const data = new Date(a.criadoEm);
    return {
      id: a.id,
      texto: textoAviso(a, t.avisosTipos as Record<TipoAviso, string>, niveis, (iso) => dia.format(new Date(iso))),
      href: entrada ? `/${lang}${entrada}` : null,
      quando: Number.isNaN(data.getTime()) ? "" : quando.format(data),
      lido: a.lido,
    };
  });
  const direita = pessoa ? (
    <>
      <MenuAvisos t={t} itens={avisos} porLer={pessoa.novidades.porLer} />
      <MenuPerfil lang={lang} linguas={visiveis} nome={pessoa.nome} plano={pessoa.plano ? planos[pessoa.plano] ?? null : null}
        tema={temaValido(jar.get(COOKIE_TEMA)?.value)}
        t={{ ...t, idioma: d.nav.language, toLight: d.nav.toLight, toDark: d.nav.toDark }} />
    </>
  ) : null;
  return (
    <Moldura lang={lang} t={t} direita={direita} comConta={pessoa !== null}>
      {children}
    </Moldura>
  );
}
