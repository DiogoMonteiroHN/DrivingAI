import "server-only";
import type { ReactNode } from "react";
import { cookies } from "next/headers";
import { notFound } from "next/navigation";
import { COOKIE_TEMA, FUSO, HTML_LANG, hasLocale, temaValido } from "@/i18n/config";
import { getDictionary } from "@/i18n/dictionaries";
import { entradaDoModulo, MODULOS } from "@/lib/modulos";
import { lerNovidades, SEM_NOVIDADES, textoAviso, type TipoAviso } from "@/lib/novidades";
import { supabaseServidor } from "@/lib/supabase";
import { MenuAvisos, MenuPerfil } from "./menus";
import { Moldura } from "./moldura";

/** Nome e plano de quem tem sessão (para "Olá, <nome>!"); null sem sessão ou sem perfil. */
async function quemEsta() {
  const supabase = await supabaseServidor();
  if (!supabase) return null;
  const { data: u } = await supabase.auth.getUser();
  if (!u.user) return null;
  const [{ data }, nov] = await Promise.all([
    supabase.from("profiles").select("nome, plano").eq("id", u.user.id).maybeSingle(),
    supabase.rpc("minhas_novidades"),
  ]);
  return {
    nome: (data?.nome as string | undefined) ?? null,
    plano: (data?.plano as string | undefined) ?? null,
    // Sem a função (ou com erro), o painel funciona na mesma, só sem números.
    novidades: nov.error ? SEM_NOVIDADES : lerNovidades(nov.data),
  };
}

/** Moldura comum das páginas com conta (Hub, módulos do piloto, Super Admin). Cada página
 *  continua a verificar a conta / o Super Admin por si: isto é só o desenho. */
export async function LayoutPainel({ lang: l, children }: { lang: string; children: ReactNode }) {
  if (!hasLocale(l)) notFound();
  const lang = l;
  const [d, pessoa, jar] = await Promise.all([getDictionary(lang), quemEsta(), cookies()]);
  const t = d.painel;
  const planos = t.planos as Record<string, string>;
  const quando = new Intl.DateTimeFormat(HTML_LANG[lang], { dateStyle: "medium", timeStyle: "short", timeZone: FUSO[lang] });
  const niveis = d.conta.licenca.niveis as Record<string, string>;
  const avisos = (pessoa?.novidades.avisos ?? []).map((a) => {
    const modulo = MODULOS.find((m) => m.id === a.modulo);
    const entrada = modulo ? entradaDoModulo(modulo) : null;
    const data = new Date(a.criadoEm);
    return {
      id: a.id,
      texto: textoAviso(a, t.avisosTipos as Record<TipoAviso, string>, niveis),
      href: entrada ? `/${lang}${entrada}` : null,
      quando: Number.isNaN(data.getTime()) ? "" : quando.format(data),
      lido: a.lido,
    };
  });
  const direita = pessoa ? (
    <>
      <MenuAvisos t={t} itens={avisos} porLer={pessoa.novidades.porLer} />
      <MenuPerfil lang={lang} nome={pessoa.nome} plano={pessoa.plano ? planos[pessoa.plano] ?? null : null}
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
