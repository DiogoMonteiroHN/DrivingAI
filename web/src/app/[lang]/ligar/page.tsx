import { notFound, redirect } from "next/navigation";
import { hasLocale } from "@/i18n/config";
import { getDictionary } from "@/i18n/dictionaries";
import { supabaseServidor } from "@/lib/supabase";
import { Cabecalho } from "../cabecalho";
import { FormularioLigar } from "./formulario";

// Ligar a app do PC à conta (PLANO §4.35): o piloto, com sessão iniciada, escreve o código
// da app, vê de onde veio o pedido e confirma.
export default async function Ligar({ params }: PageProps<"/[lang]/ligar">) {
  const { lang } = await params;
  if (!hasLocale(lang)) notFound();
  const d = await getDictionary(lang);
  const supabase = await supabaseServidor();
  let email: string | null = null;
  if (supabase) {
    const { data } = await supabase.auth.getUser();
    if (!data.user) redirect(`/${lang}/entrar?seguinte=/${lang}/ligar`);
    email = data.user.email ?? null;
    // Quem tem verificação em dois passos tem de a fazer antes de ligar um PC.
    const { data: nivel } = await supabase.auth.mfa.getAuthenticatorAssuranceLevel();
    if (nivel?.currentLevel === "aal1" && nivel.nextLevel === "aal2") {
      redirect(`/${lang}/entrar/2fa?seguinte=/${lang}/ligar`);
    }
  }
  const t = d.conta.ligar;
  return (
    <>
      <Cabecalho lang={lang} d={d} />
      <main className="mx-auto flex w-full max-w-5xl flex-1 flex-col gap-5 px-5 py-14">
        <h1 className="font-titulo text-4xl font-bold">{t.titulo}</h1>
        {supabase ? (
          <>
            {/* Contra enganos: o piloto vê com que conta está a ligar o PC. */}
            {email && <p className="text-texto-2">{t.sessaoComo.replace("{email}", email)}</p>}
            <p className="text-lg text-texto-2">{t.texto}</p>
            <FormularioLigar lang={lang} t={{ ...t, verPcs: d.conta.pcs.verPcs }} />
          </>
        ) : (
          <p className="text-lg text-texto-2">{d.conta.indisponivel}</p>
        )}
      </main>
    </>
  );
}
