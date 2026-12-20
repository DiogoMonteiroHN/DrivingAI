import "server-only";
import type { ReactNode } from "react";
import { cookies } from "next/headers";
import { notFound } from "next/navigation";
import { COOKIE_TEMA, hasLocale, temaValido } from "@/i18n/config";
import { getDictionary } from "@/i18n/dictionaries";
import { supabaseServidor } from "@/lib/supabase";
import { MenuAvisos, MenuPerfil } from "./menus";
import { Moldura } from "./moldura";

/** Nome e plano de quem tem sessão (para "Olá, <nome>!"); null sem sessão ou sem perfil. */
async function quemEsta() {
  const supabase = await supabaseServidor();
  if (!supabase) return null;
  const { data: u } = await supabase.auth.getUser();
  if (!u.user) return null;
  const { data } = await supabase.from("profiles").select("nome, plano").eq("id", u.user.id).maybeSingle();
  return { nome: (data?.nome as string | undefined) ?? null, plano: (data?.plano as string | undefined) ?? null };
}

/** Moldura comum das páginas com conta (Hub, módulos do piloto, Super Admin). Cada página
 *  continua a verificar a conta / o Super Admin por si: isto é só o desenho. */
export async function LayoutPainel({ lang: l, children }: { lang: string; children: ReactNode }) {
  if (!hasLocale(l)) notFound();
  const lang = l;
  const [d, pessoa, jar] = await Promise.all([getDictionary(lang), quemEsta(), cookies()]);
  const t = d.painel;
  const planos = t.planos as Record<string, string>;
  const direita = pessoa ? (
    <>
      <MenuAvisos t={t} />
      <MenuPerfil lang={lang} nome={pessoa.nome} plano={pessoa.plano ? planos[pessoa.plano] ?? null : null}
        tema={temaValido(jar.get(COOKIE_TEMA)?.value)}
        t={{ ...t, idioma: d.nav.language, toLight: d.nav.toLight, toDark: d.nav.toDark }} />
    </>
  ) : null;
  return (
    <Moldura lang={lang} t={t} direita={direita}>
      {children}
    </Moldura>
  );
}
