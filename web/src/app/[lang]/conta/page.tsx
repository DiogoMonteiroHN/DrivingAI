import { notFound } from "next/navigation";
import { hasLocale } from "@/i18n/config";
import { getDictionary } from "@/i18n/dictionaries";
import { eSuperAdmin } from "@/lib/admin";
import { exigirConta } from "@/lib/conta";
import { lerNovidades } from "@/lib/novidades";
import { GrelhaHub } from "./grelha";

// Hub: a primeira página depois de entrar. Um quadrado por módulo; dentro de cada módulo,
// a barra lateral mostra as páginas dele. O módulo do Super Admin só aparece a quem o é
// (com 2FA); as páginas dele verificam-no outra vez.
export default async function Hub({ params }: PageProps<"/[lang]/conta">) {
  const { lang } = await params;
  if (!hasLocale(lang)) notFound();
  const d = await getDictionary(lang);
  const conta = await exigirConta(lang, `/${lang}/conta`);
  const [superAdmin, nov] = conta
    ? await Promise.all([eSuperAdmin(conta.supabase), conta.supabase.rpc("minhas_novidades")])
    : [false, null];
  const novidades = nov && !nov.error ? lerNovidades(nov.data).modulos : {};
  return (
    <div className="mx-auto flex w-full max-w-5xl flex-col gap-8 px-4 py-10 sm:px-6 sm:py-14">
      <h1 className="text-center font-titulo text-4xl font-bold">{d.painel.titulo}</h1>
      {/* Sem Supabase configurado (só em desenvolvimento) a grelha aparece na mesma; cada
          página diz que a conta não está disponível. */}
      <GrelhaHub lang={lang} superAdmin={superAdmin} novidades={novidades} t={d.painel} />
    </div>
  );
}
