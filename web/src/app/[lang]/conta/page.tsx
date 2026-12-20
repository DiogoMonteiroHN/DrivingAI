import Link from "next/link";
import { notFound } from "next/navigation";
import { hasLocale } from "@/i18n/config";
import { getDictionary } from "@/i18n/dictionaries";
import { eSuperAdmin } from "@/lib/admin";
import { lerMinhaAvaliacao } from "@/lib/avaliacao";
import { exigirConta } from "@/lib/conta";
import { pessoaDoPedido } from "../_painel/dados";
import { GrelhaHub } from "./grelha";

// Hub: a primeira página depois de entrar. Um quadrado por módulo; dentro de cada módulo,
// a barra lateral mostra as páginas dele. O módulo do Super Admin só aparece a quem o é
// (com 2FA); as páginas dele verificam-no outra vez.
export default async function Hub({ params }: PageProps<"/[lang]/conta">) {
  const { lang } = await params;
  if (!hasLocale(lang)) notFound();
  const d = await getDictionary(lang);
  const conta = await exigirConta(lang, `/${lang}/conta`);
  const [superAdmin, pessoa, aval] = conta
    ? await Promise.all([eSuperAdmin(conta.supabase), pessoaDoPedido(), conta.supabase.rpc("minha_avaliacao")])
    : [false, null, null];
  // Avaliação após 30 dias (4.10): pede-se a todos, até responderem ou adiarem; nunca bloqueia.
  const pedirAvaliacao = lerMinhaAvaliacao(aval?.data)?.pedir === true;
  const novidades = pessoa?.novidades.modulos ?? {};
  return (
    <div className="mx-auto flex w-full max-w-5xl flex-col gap-8 px-4 py-10 sm:px-6 sm:py-14">
      <h1 className="text-center font-titulo text-4xl font-bold">{d.painel.titulo}</h1>
      {pedirAvaliacao && (
        <section aria-labelledby="pedido-avaliacao" className="flex flex-col gap-2 rounded-cartao border border-linha bg-superficie p-4 shadow-cartao sm:p-5">
          <h2 id="pedido-avaliacao" className="font-titulo text-2xl font-bold">{d.conta.avaliacao.pedidoTitulo}</h2>
          <p className="text-texto-2">{d.conta.avaliacao.pedidoTexto}</p>
          <Link href={`/${lang}/conta/avaliacao`} className="inline-flex min-h-11 w-fit items-center bg-botao px-6 font-titulo font-bold uppercase tracking-wider text-white">
            {d.conta.avaliacao.pedidoBotao}
          </Link>
        </section>
      )}
      {/* Sem Supabase configurado (só em desenvolvimento) a grelha aparece na mesma; cada
          página diz que a conta não está disponível. */}
      <GrelhaHub lang={lang} superAdmin={superAdmin} novidades={novidades} t={d.painel} />
    </div>
  );
}
