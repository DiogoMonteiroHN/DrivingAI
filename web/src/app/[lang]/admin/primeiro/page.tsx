import type { Metadata } from "next";
import Link from "next/link";
import { notFound } from "next/navigation";
import { hasLocale } from "@/i18n/config";
import { supabaseServidor } from "@/lib/supabase";
import { Ativar2fa, CriarAdmin } from "./formularios";

// Criar o primeiro Super Admin (só enquanto não há nenhum). Ferramenta interna: português.
// A decisão é sempre do servidor (função primeiro-admin + base de dados); esta página só guia.
export const metadata: Metadata = { robots: { index: false, follow: false } };

export default async function PrimeiroAdmin({ params }: PageProps<"/[lang]/admin/primeiro">) {
  const { lang } = await params;
  if (!hasLocale(lang)) notFound();
  const supabase = await supabaseServidor();
  if (!supabase) notFound();
  const { data: u } = await supabase.auth.getUser();
  const { data: ha } = u.user ? await supabase.rpc("ha_super_admin") : { data: null };
  // Já há um Super Admin: a página deixa de existir.
  if (ha === true) notFound();
  const { data: nivel } = u.user ? await supabase.auth.mfa.getAuthenticatorAssuranceLevel() : { data: null };
  const { data: fatores } = u.user ? await supabase.auth.mfa.listFactors() : { data: null };
  const tem2fa = (fatores?.totp ?? []).some((f) => f.status === "verified");
  // Sem perfil (registo por acabar) o servidor recusa: dizer já.
  const { data: perfil } = u.user
    ? await supabase.from("profiles").select("id").eq("id", u.user.id).maybeSingle()
    : { data: null };
  const aqui = `/${lang}/admin/primeiro`;
  const passo = !u.user ? 1 : !tem2fa ? 2 : nivel?.currentLevel !== "aal2" ? 25 : 3;
  return (
    <main className="mx-auto flex w-full max-w-2xl flex-1 flex-col gap-6 px-5 py-10">
      <h1 className="font-titulo text-4xl font-bold">Criar o primeiro Super Admin</h1>
      <p className="text-texto-2">
        Só funciona uma vez, enquanto não há nenhum Super Admin. Precisas de: entrar na tua conta,
        ter o 2FA ativo e o código de arranque que puseste nos segredos do servidor
        (PRIMEIRO_ADMIN_CODIGO).
      </p>
      <ol className="flex flex-col gap-4">
        <li className={`rounded-lg border p-4 ${passo === 1 ? "border-texto" : "border-linha"}`}>
          <h2 className="font-bold">1. Entrar na conta</h2>
          {u.user && !perfil ? (
            <p role="alert">Esta conta ainda não acabou o registo (perfil). Acaba o registo na app e volta aqui.</p>
          ) : passo === 1 ? (
            <Link className="underline" href={`/${lang}/entrar?seguinte=${encodeURIComponent(aqui)}`}>Entrar</Link>
          ) : (
            <p className="text-texto-3">Feito.</p>
          )}
        </li>
        <li className={`rounded-lg border p-4 ${passo === 2 || passo === 25 ? "border-texto" : "border-linha"}`}>
          <h2 className="font-bold">2. Ativar o 2FA</h2>
          {passo === 2 ? (
            <Ativar2fa />
          ) : passo === 25 ? (
            <Link className="underline" href={`/${lang}/entrar/2fa?seguinte=${encodeURIComponent(aqui)}`}>Confirmar o 2FA nesta sessão</Link>
          ) : passo === 3 ? (
            <p className="text-texto-3">Feito.</p>
          ) : (
            <p className="text-texto-3">Depois de entrar.</p>
          )}
        </li>
        <li className={`rounded-lg border p-4 ${passo === 3 ? "border-texto" : "border-linha"}`}>
          <h2 className="font-bold">3. Código de arranque</h2>
          {passo === 3 ? <CriarAdmin /> : <p className="text-texto-3">Depois do 2FA.</p>}
        </li>
      </ol>
    </main>
  );
}
