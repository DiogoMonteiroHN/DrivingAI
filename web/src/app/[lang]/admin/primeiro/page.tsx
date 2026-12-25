import type { Metadata } from "next";
import Link from "next/link";
import { notFound } from "next/navigation";
import { hasLocale } from "@/i18n/config";
import { sessaoVerificada } from "@/lib/segundo-passo";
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
  const s = await sessaoVerificada(supabase);
  const { data: ha } = s ? await supabase.rpc("ha_super_admin") : { data: null };
  // Já há um Super Admin: a página deixa de existir.
  if (ha === true) notFound();
  // Sem perfil (registo por acabar) o servidor recusa: dizer já. Só se vê depois do segundo passo.
  const { data: perfil } = s && !s.falta
    ? await supabase.from("profiles").select("id").eq("id", s.user.id).maybeSingle()
    : { data: null };
  const aqui = `/${lang}/admin/primeiro`;
  const passo = !s ? 1 : s.falta ? 25 : s.nivel !== "aal2" ? 2 : 3;
  return (
    <div className="mx-auto flex w-full max-w-2xl flex-col gap-6 px-4 py-10 sm:px-6">
      <h1 className="font-titulo text-4xl font-bold">Criar o primeiro Super Admin</h1>
      <p className="text-texto-2">
        Só funciona uma vez, enquanto não há nenhum Super Admin. Precisas de: entrar na tua conta,
        ter o 2FA ativo e o código de arranque que puseste nos segredos do servidor
        (PRIMEIRO_ADMIN_CODIGO).
      </p>
      <ol className="flex flex-col gap-4">
        <li className={`rounded-lg border p-4 ${passo === 1 ? "border-texto" : "border-linha"}`}>
          <h2 className="font-bold">1. Entrar na conta</h2>
          {s && !s.falta && !perfil ? (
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
    </div>
  );
}
