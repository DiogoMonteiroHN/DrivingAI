import Link from "next/link";
import { headers } from "next/headers";
import { DEFAULT_LOCALE, hasLocale } from "@/i18n/config";
import { getDictionary } from "@/i18n/dictionaries";
import { Cabecalho } from "./cabecalho";

export default async function NaoEncontrado() {
  // A língua vem do proxy (x-lingua), já validada contra a lista de línguas.
  const pedida = (await headers()).get("x-lingua") ?? undefined;
  const lang = hasLocale(pedida) ? pedida : DEFAULT_LOCALE;
  const d = await getDictionary(lang);
  return (
    <>
      <Cabecalho lang={lang} d={d} />
      <main className="mx-auto flex w-full max-w-5xl flex-1 flex-col gap-5 px-5 py-14">
        <h1 className="font-titulo text-4xl font-bold">{d.notFound.title}</h1>
        <p className="text-lg text-texto-2">{d.notFound.text}</p>
        <Link href={`/${lang}`} className="w-fit underline underline-offset-4 hover:text-texto">
          {d.notFound.back}
        </Link>
      </main>
    </>
  );
}
