import type { Metadata } from "next";
import Link from "next/link";
import type { ReactNode } from "react";
import { notFound } from "next/navigation";
import { FUSO, hasLocale, HTML_LANG } from "@/i18n/config";
import { getDictionary } from "@/i18n/dictionaries";
import { exigirSuperAdmin } from "@/lib/admin";
import { erroAdmin, idConta, type Ficha } from "@/lib/admin-paises-utilizadores";
import { Cartao } from "../../_painel/blocos";
import { Pesquisa } from "./pesquisa";

// Super Admin → Utilizadores (PLANO §7E "Utilizadores e equipas"), primeira versão: pesquisa
// por e-mail ou nome público e uma ficha para suporte (plano, subscrição, equipas e lugares,
// licença, beta, datas). Mínimo de dados pessoais (RGPD): sem morada (só o país), sem data de
// nascimento, sem nome civil, sem dados de pagamento além do estado. Cada pesquisa e cada ficha
// aberta ficam no registo de auditoria (na base de dados).
// Exportar/apagar: só existem para o próprio piloto; aqui só se aponta para essas páginas.
export const metadata: Metadata = { robots: { index: false, follow: false } };

export default async function Utilizadores({ params, searchParams }: PageProps<"/[lang]/admin/utilizadores">) {
  const { lang } = await params;
  if (!hasLocale(lang)) notFound();
  const supabase = await exigirSuperAdmin();
  const t = (await getDictionary(lang)).admin.utilizadores;
  const f = t.ficha;
  const q = await searchParams;
  const id = idConta(q.id);
  const loc = HTML_LANG[lang];
  const dia = new Intl.DateTimeFormat(loc, { dateStyle: "short", timeZone: FUSO[lang] });
  const quando = new Intl.DateTimeFormat(loc, { dateStyle: "short", timeStyle: "short", timeZone: FUSO[lang] });
  const regiao = new Intl.DisplayNames([loc], { type: "region" });
  const lingua = new Intl.DisplayNames([loc], { type: "language" });
  const data = (v: string | null | undefined) => (v ? dia.format(new Date(v)) : "—");

  let ficha: Ficha | null = null;
  let erroFicha: "limite" | "invalido" | "geral" | "naoEncontrada" | null = null;
  if (id) {
    const r = await supabase.rpc("admin_ver_utilizador", { p_id: id, p_mostrar_email: q.email === "1" });
    if (r.error) erroFicha = erroAdmin(r.error.code);
    else if (!r.data) erroFicha = "naoEncontrada";
    else ficha = r.data as Ficha;
  } else if (typeof q.id === "string") {
    erroFicha = "naoEncontrada";
  }

  const linha = (rotulo: string, valor: ReactNode) => (
    <div className="flex flex-wrap gap-x-2">
      <dt className="text-texto-3">{rotulo}</dt>
      <dd>{valor}</dd>
    </div>
  );

  return (
    <div className="mx-auto flex w-full max-w-4xl flex-col gap-5">
      <h1 className="font-titulo text-4xl font-bold">{t.titulo}</h1>
      <p className="text-texto-2">{t.intro}</p>

      {(ficha || erroFicha) && (
        <Link href={`/${lang}/admin/utilizadores`} className="inline-flex min-h-11 items-center self-start underline">
          {f.voltar}
        </Link>
      )}
      {erroFicha && (
        <p role="alert" className="text-vermelho-dado">
          {erroFicha === "naoEncontrada" ? f.naoEncontrada : t.erros[erroFicha]}
        </p>
      )}

      {ficha ? (
        <div className="flex flex-col gap-4">
          <Cartao>
            <h2 className="font-titulo text-2xl font-bold">{ficha.nome_publico}</h2>
            <dl className="mt-2 grid grid-cols-1 gap-y-1 sm:grid-cols-2">
              {linha(f.email, <>
                <span className="break-all">{ficha.email ?? "—"}</span>
                {!ficha.email_completo && ficha.email && (
                  <> · <Link prefetch={false} className="underline" href={`/${lang}/admin/utilizadores?id=${ficha.id}&email=1`}>{f.mostrarEmail}</Link></>
                )}
              </>)}
              {linha(f.lingua, <span lang={ficha.lingua}>{lingua.of(ficha.lingua) ?? ficha.lingua}</span>)}
              {linha(f.pais, ficha.pais ? regiao.of(ficha.pais) ?? ficha.pais : "—")}
              {linha(f.plano, t.planos[ficha.plano as keyof typeof t.planos] ?? ficha.plano)}
              {linha(f.planoPago, ficha.plano_pago ? f.sim : f.nao)}
              {linha(f.doisFatores, ficha.dois_fatores ? f.sim : f.nao)}
              {linha(f.registo, data(ficha.criado_em))}
              {linha(f.ultimoAcesso, ficha.ultimo_acesso ? quando.format(new Date(ficha.ultimo_acesso)) : f.nunca)}
            </dl>
          </Cartao>

          <Cartao>
            <h3 className="font-titulo text-xl font-bold">{f.subscricao}</h3>
            {ficha.subscricao ? (
              <dl className="mt-2 grid grid-cols-1 gap-y-1 sm:grid-cols-2">
                {linha(f.estado, f.estadosSub[ficha.subscricao.estado as keyof typeof f.estadosSub] ?? ficha.subscricao.estado)}
                {linha(f.plano, t.planos[ficha.subscricao.plano as keyof typeof t.planos] ?? ficha.subscricao.plano)}
                {linha(f.periodo, ficha.subscricao.periodo ? f.periodos[ficha.subscricao.periodo as keyof typeof f.periodos] ?? ficha.subscricao.periodo : "—")}
                {linha(f.renova, data(ficha.subscricao.renova_em))}
                {ficha.subscricao.cancelar_no_fim && linha(f.cancelaNoFim, f.sim)}
                {ficha.subscricao.lugares !== null && linha(f.lugares, String(ficha.subscricao.lugares))}
              </dl>
            ) : (
              <p className="mt-2 text-texto-2">{f.semSubscricao}</p>
            )}
          </Cartao>

          <Cartao>
            <h3 className="font-titulo text-xl font-bold">{f.equipas}</h3>
            {ficha.equipas.length === 0 ? (
              <p className="mt-2 text-texto-2">{f.semEquipas}</p>
            ) : (
              <ul className="mt-2 flex flex-col divide-y divide-linha">
                {ficha.equipas.map((e, i) => (
                  <li key={i} className="py-2">
                    <span className="font-semibold">{e.nome}</span>
                    <span className="text-texto-3">
                      {" "}· {f.papeis[e.papel as keyof typeof f.papeis] ?? e.papel}
                      {" "}· {f.membros.replace("{n}", String(e.membros)).replace("{l}", String(e.lugares))}
                      {" "}· {f.desde.replace("{data}", data(e.desde))}
                    </span>
                  </li>
                ))}
              </ul>
            )}
          </Cartao>

          <Cartao>
            <dl className="grid grid-cols-1 gap-y-1 sm:grid-cols-2">
              {linha(f.licenca, ficha.licenca
                ? <>{ficha.licenca.nivel} · {f.pontos.replace("{n}", String(ficha.licenca.pontos))}</>
                : f.semLicenca)}
              {linha(f.beta, ficha.beta
                ? <>{f.estadosBeta[ficha.beta.estado as keyof typeof f.estadosBeta] ?? ficha.beta.estado}
                    {ficha.beta.acesso_ate && <> · {f.ate.replace("{data}", data(ficha.beta.acesso_ate))}</>}</>
                : f.semBeta)}
            </dl>
          </Cartao>

          <Cartao>
            <h3 className="font-titulo text-xl font-bold">{f.acoes}</h3>
            <ul className="mt-2 flex flex-col">
              <li><Link className="inline-flex min-h-11 items-center underline" href={`/${lang}/admin/beta`}>{f.acaoBeta}</Link></li>
              <li><Link className="inline-flex min-h-11 items-center underline" href={`/${lang}/admin/pagamentos`}>{f.acaoPagamentos}</Link></li>
            </ul>
            <p className="mt-2 text-sm text-texto-2">{f.rgpd}</p>
            <ul className="flex flex-col">
              <li><Link className="inline-flex min-h-11 items-center underline" href={`/${lang}/conta/exportar`}>{f.acaoExportar}</Link></li>
              <li><Link className="inline-flex min-h-11 items-center underline" href={`/${lang}/conta/apagar`}>{f.acaoApagar}</Link></li>
            </ul>
          </Cartao>
        </div>
      ) : (
        <Pesquisa lang={lang} loc={loc} t={t} />
      )}
    </div>
  );
}
