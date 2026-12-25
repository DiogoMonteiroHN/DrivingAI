import { notFound } from "next/navigation";
import { hasLocale } from "@/i18n/config";
import { getDictionary } from "@/i18n/dictionaries";
import { exigirSessao } from "@/lib/conta";
import { FormularioLigar } from "./formulario";

// Ligar a app do PC à conta (PLANO §4.35): o piloto, com sessão iniciada, escreve o código
// da app, vê de onde veio o pedido e confirma.
export default async function Ligar({ params }: PageProps<"/[lang]/ligar">) {
  const { lang } = await params;
  if (!hasLocale(lang)) notFound();
  const d = await getDictionary(lang);
  // Quem tem verificação em dois passos tem de a fazer antes de ligar um PC.
  const s = await exigirSessao(lang, `/${lang}/ligar`);
  const email = s?.user.email ?? null;
  const t = d.conta.ligar;
  return (
    <>
      <div className="mx-auto flex w-full max-w-5xl flex-col gap-5">
        <h1 className="font-titulo text-4xl font-bold">{t.titulo}</h1>
        {s ? (
          <>
            {/* Contra enganos: o piloto vê com que conta está a ligar o PC. */}
            {email && <p className="text-texto-2">{t.sessaoComo.replace("{email}", email)}</p>}
            <p className="text-lg text-texto-2">{t.texto}</p>
            <FormularioLigar lang={lang} t={{ ...t, verPcs: d.conta.pcs.verPcs }} />
          </>
        ) : (
          <p className="text-lg text-texto-2">{d.conta.indisponivel}</p>
        )}
      </div>
    </>
  );
}
