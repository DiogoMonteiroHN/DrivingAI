import Link from "next/link";
import { notFound } from "next/navigation";
import { FUSO, hasLocale, HTML_LANG } from "@/i18n/config";
import { getDictionary } from "@/i18n/dictionaries";
import { exigirConta } from "@/lib/conta";
import { dadosEmpresa } from "@/lib/empresa";
import { Cartao } from "../../../_painel/blocos";
import { resolverContrato } from "../acoes";
import type { Pagamento } from "../referencia";

// Livre resolução de uma compra por Multibanco ou MB WAY: o piloto confirma quem é, que compra e
// o e-mail, e carrega em confirmar. O pedido fica com data e hora (20261220052050).
export default async function LivreResolucao({ params, searchParams }: PageProps<"/[lang]/conta/plano/livre-resolucao">) {
  const { lang } = await params;
  if (!hasLocale(lang)) notFound();
  const d = await getDictionary(lang);
  const rf = d.conta.plano.referencia;
  const t = rf.resolver;
  const q = await searchParams;
  const conta = await exigirConta(lang, `/${lang}/conta/plano`);
  let compra: Pagamento | undefined;
  let nome = "";
  let falhou = !conta;
  if (conta) {
    const [p, eu] = await Promise.all([
      conta.supabase.rpc("meus_pagamentos_referencia"),
      conta.supabase.from("profiles").select("nome, apelido").eq("id", conta.user.id).maybeSingle(),
    ]);
    falhou = !!p.error || !!eu.error;
    compra = ((p.data ?? []) as Pagamento[]).find((x) => x.id === q.id);
    const perfil = eu.data as { nome: string; apelido: string } | null;
    nome = perfil ? `${perfil.nome} ${perfil.apelido}` : "";
  }
  const contacto = (await dadosEmpresa()).EMAIL ?? "";
  const euros = (c: number) => new Intl.NumberFormat(HTML_LANG[lang], { style: "currency", currency: "EUR" }).format(c / 100);
  const quando = (v: string) => new Intl.DateTimeFormat(HTML_LANG[lang], { dateStyle: "long", timeStyle: "short", timeZone: FUSO[lang] }).format(new Date(v));
  return (
    <div className="mx-auto flex w-full max-w-3xl flex-col gap-5">
      <h1 className="font-titulo text-4xl font-bold">{t.titulo}</h1>
      {q.erro === "email" && <p role="alert" className="text-vermelho-dado">{t.erroEmail}</p>}
      {q.erro === "falhou" && <p role="alert" className="text-vermelho-dado">{t.falhou.replace("{email}", contacto)}</p>}
      {falhou ? <p role="alert">{d.conta.indisponivel}</p> : compra?.resolucao_em ? (
        <p>{t.pedida.replace("{data}", quando(compra.resolucao_em))}</p>
      ) : !compra?.resolucao_ate ? <p>{t.naoPode.replace("{email}", contacto)}</p> : (
        <Cartao>
          <p>{t.texto}</p>
          <dl className="grid w-fit grid-cols-[auto_auto] gap-x-6 gap-y-1">
            <dt className="text-texto-2">{t.nome}</dt><dd>{nome}</dd>
            <dt className="text-texto-2">{t.pedido}</dt>
            <dd>
              {(d.conta.plano.nomes as Record<string, string>)[compra.plano]} · {(compra.periodo === "mensal" ? rf.mensal : rf.anual).replace("{valor}", euros(compra.valor_cents))}
              {compra.pago_em && <> · {quando(compra.pago_em)}</>} · {compra.id}
            </dd>
          </dl>
          <form action={resolverContrato} className="flex flex-col gap-3">
            <input type="hidden" name="lang" value={lang} />
            <input type="hidden" name="id" value={compra.id} />
            <div className="flex flex-col gap-1">
              <label htmlFor="email">{t.email}</label>
              <input id="email" name="email" type="email" required maxLength={254} autoComplete="email" defaultValue={conta?.user.email ?? ""}
                aria-describedby="email-ajuda" className="min-h-11 rounded-lg border border-linha-forte bg-fundo px-3" />
              <span id="email-ajuda" className="text-sm text-texto-3">{t.emailAjuda}</span>
            </div>
            <button type="submit" className="min-h-11 w-fit cursor-pointer rounded-lg bg-botao px-4 text-white">{t.confirmar}</button>
          </form>
        </Cartao>
      )}
      <p><Link className="inline-flex min-h-11 items-center underline" href={`/${lang}/conta/plano`}>{t.voltar}</Link></p>
    </div>
  );
}
