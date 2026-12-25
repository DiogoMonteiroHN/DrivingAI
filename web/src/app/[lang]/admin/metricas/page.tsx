import type { Metadata } from "next";
import { notFound } from "next/navigation";
import { Activity, UserCheck, Users } from "lucide-react";
import { HTML_LANG, hasLocale } from "@/i18n/config";
import { getDictionary } from "@/i18n/dictionaries";
import { exigirSuperAdmin } from "@/lib/admin";
import { chamarPagamentos } from "@/lib/pagamentos";
import { alturas, custoTotal, diaCurto, porEstado, taxa, temDados, type Metricas } from "@/lib/admin-metricas";
import { duracao, euros, tamanho } from "@/lib/custos";
import { Cartao, CartaoResumo, Resumo } from "../../_painel/blocos";

// Super Admin → Métricas (PLANO §7E): só contagens que a base de dados tem (admin_metricas,
// só Super Admin com 2FA). Nada estimado nem projetado: sem dados diz "sem dados".
export const metadata: Metadata = { robots: { index: false, follow: false } };

/** Barras simples (sem biblioteca), com a mesma informação numa tabela para leitores de ecrã. */
function Barras({ titulo, pontos, rotuloX, rotuloY }: {
  titulo: string; pontos: { x: string; n: number }[]; rotuloX: string; rotuloY: string;
}) {
  const h = alturas(pontos.map((p) => p.n));
  return (
    <>
      <div aria-hidden className="flex h-32 items-end gap-px border-b border-linha-forte">
        {pontos.map((p, i) => (
          <div key={p.x} className="flex h-full min-w-0 flex-1 flex-col justify-end" title={`${p.x}: ${p.n}`}>
            <div className="bg-cobre" style={{ height: `${h[i]}%`, minHeight: p.n > 0 ? 2 : 0 }} />
          </div>
        ))}
      </div>
      <div aria-hidden className="flex justify-between text-xs text-texto-3 tabular-nums">
        <span>{pontos[0]?.x}</span>
        <span>{pontos[pontos.length - 1]?.x}</span>
      </div>
      <table className="sr-only">
        <caption>{titulo}</caption>
        <thead><tr><th scope="col">{rotuloX}</th><th scope="col">{rotuloY}</th></tr></thead>
        <tbody>{pontos.map((p) => <tr key={p.x}><th scope="row">{p.x}</th><td>{p.n}</td></tr>)}</tbody>
      </table>
    </>
  );
}

export default async function MetricasPagina({ params }: PageProps<"/[lang]/admin/metricas">) {
  const { lang } = await params;
  if (!hasLocale(lang)) notFound();
  const supabase = await exigirSuperAdmin();
  const d = await getDictionary(lang);
  const t = d.adminMetricas;
  const [{ data, error }, e] = await Promise.all([supabase.rpc("admin_metricas"), chamarPagamentos(supabase, { acao: "estado" })]);
  // O modo é o da chave do Stripe (a base de dados não o sabe).
  const modoTeste = e.corpo?.configurado === true && e.corpo.modo !== "real";
  const m = (error ? null : data) as Metricas | null;
  const nf = new Intl.NumberFormat(HTML_LANG[lang]);
  const hora = new Intl.DateTimeFormat(HTML_LANG[lang], { dateStyle: "short", timeStyle: "short", timeZone: "UTC" });
  const semDados = <p className="text-texto-3">{t.semDados}</p>;
  const nomeEstado = (e: string) => (t.estados as Record<string, string>)[e] ?? e;

  if (!m) {
    return (
      <div className="mx-auto flex w-full max-w-6xl flex-col gap-5">
        <h1 className="font-titulo text-4xl font-bold">{t.titulo}</h1>
        <p role="alert" className="text-vermelho-dado">{t.erro}</p>
      </div>
    );
  }

  const porDia = m.utilizadores.por_dia.map((p) => ({ x: diaCurto(p.dia), n: Number(p.n) }));
  const porSemana = m.utilizadores.por_semana.map((p) => ({ x: diaCurto(p.semana), n: Number(p.n) }));
  const atividade = m.atividade.por_semana;
  const subs = m.subscricoes.por_estado;
  const totaisSubs = porEstado(subs);
  const conversao = taxa(Number(m.beta.convertidos), Number(m.beta.passaram));
  const custo = custoTotal(m.custos_30_dias);
  const conversa = m.chamadas_mes;
  const eventos = Object.entries(m.saude.eventos_stripe_7_dias ?? {});
  const linhaNum = "flex justify-between gap-4 border-b border-linha py-2 last:border-b-0";

  return (
    <div className="mx-auto flex w-full max-w-6xl flex-col gap-5">
      <h1 id="titulo" className="font-titulo text-4xl font-bold">{t.titulo}</h1>
      <p className="max-w-[70ch] text-texto-2">{t.intro}</p>
      <p className="text-sm text-texto-3">{t.gerado.replace("{hora}", hora.format(new Date(m.gerado_em)))}</p>

      <Resumo>
        <CartaoResumo icone={Users} cor="cobre" rotulo={t.registados} valor={nf.format(Number(m.utilizadores.total))} />
        <CartaoResumo icone={UserCheck} cor="verde" rotulo={t.ativos7} valor={nf.format(Number(m.atividade.ativos_7_dias))} />
        <CartaoResumo icone={Activity} cor="roxo" rotulo={t.ativos30} valor={nf.format(Number(m.atividade.ativos_30_dias))} />
      </Resumo>
      <p className="text-sm text-texto-3">{t.ativosNota}</p>

      <div className="grid gap-5 lg:grid-cols-2">
        <Cartao titulo={t.porDia} idTitulo="por-dia">
          {temDados(porDia.map((p) => p.n)) ? <Barras titulo={t.porDia} pontos={porDia} rotuloX={t.dia} rotuloY={t.n} /> : semDados}
        </Cartao>
        <Cartao titulo={t.porSemana} idTitulo="por-semana">
          {temDados(porSemana.map((p) => p.n)) ? <Barras titulo={t.porSemana} pontos={porSemana} rotuloX={t.semana} rotuloY={t.n} /> : semDados}
        </Cartao>
      </div>

      <Cartao titulo={t.atividade} idTitulo="atividade">
        {temDados(atividade.flatMap((s) => [s.ativos, s.sessoes, s.voltas].map(Number))) ? (
          <div className="overflow-x-auto" tabIndex={0} role="region" aria-labelledby="atividade">
            <table className="w-full text-left text-sm tabular-nums">
              <thead>
                <tr className="border-b border-linha-forte">
                  <th scope="col" className="p-2">{t.semana}</th>
                  <th scope="col" className="p-2 text-right">{t.ativos}</th>
                  <th scope="col" className="p-2 text-right">{t.sessoes}</th>
                  <th scope="col" className="p-2 text-right">{t.voltas}</th>
                </tr>
              </thead>
              <tbody>
                {atividade.map((s) => (
                  <tr key={s.semana} className="border-b border-linha">
                    <th scope="row" className="p-2 font-normal">{diaCurto(s.semana)}</th>
                    <td className="p-2 text-right">{nf.format(Number(s.ativos))}</td>
                    <td className="p-2 text-right">{nf.format(Number(s.sessoes))}</td>
                    <td className="p-2 text-right">{nf.format(Number(s.voltas))}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        ) : semDados}
        <p className="text-sm text-texto-3">
          {t.totais.replace("{sessoes}", nf.format(Number(m.atividade.sessoes_total))).replace("{voltas}", nf.format(Number(m.atividade.voltas_total)))}
        </p>
      </Cartao>

      <Cartao titulo={t.subscricoes} idTitulo="subscricoes">
        {modoTeste && <p className="rounded-lg border-l-4 border-cobre bg-superficie-2 p-3">{t.modoTeste}</p>}
        {subs.length === 0 ? semDados : (
          <>
            <div className="overflow-x-auto" tabIndex={0} role="region" aria-labelledby="subscricoes">
              <table className="w-full text-left text-sm tabular-nums">
                <thead>
                  <tr className="border-b border-linha-forte">
                    <th scope="col" className="p-2">{t.estado}</th>
                    <th scope="col" className="p-2">{t.plano}</th>
                    <th scope="col" className="p-2">{t.periodo}</th>
                    <th scope="col" className="p-2 text-right">{t.n}</th>
                  </tr>
                </thead>
                <tbody>
                  {subs.map((s) => (
                    <tr key={`${s.estado}-${s.plano}-${s.periodo}`} className="border-b border-linha">
                      <th scope="row" className="p-2 font-normal">{nomeEstado(s.estado)}</th>
                      <td className="p-2">{s.plano}</td>
                      <td className="p-2">{s.periodo ?? "—"}</td>
                      <td className="p-2 text-right">{nf.format(Number(s.n))}</td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
            <dl>
              {Object.entries(totaisSubs).map(([e, n]) => (
                <div key={e} className={linhaNum}><dt>{nomeEstado(e)}</dt><dd className="tabular-nums">{nf.format(n)}</dd></div>
              ))}
              <div className={linhaNum}><dt>{t.canceladas}</dt><dd className="tabular-nums">{nf.format(Number(m.subscricoes.canceladas))}</dd></div>
              <div className={linhaNum}><dt>{t.aCancelar}</dt><dd className="tabular-nums">{nf.format(Number(m.subscricoes.a_cancelar_no_fim))}</dd></div>
            </dl>
          </>
        )}
      </Cartao>

      <div className="grid gap-5 lg:grid-cols-2">
        <Cartao titulo={t.beta} idTitulo="beta">
          {Number(m.beta.passaram) === 0 ? semDados : (
            <dl>
              <div className={linhaNum}><dt>{t.betaPassaram}</dt><dd className="tabular-nums">{nf.format(Number(m.beta.passaram))}</dd></div>
              <div className={linhaNum}><dt>{t.betaConvertidos}</dt><dd className="tabular-nums">{nf.format(Number(m.beta.convertidos))}</dd></div>
              <div className={linhaNum}><dt>{t.betaTaxa}</dt><dd className="tabular-nums">{conversao === null ? t.semDados : `${nf.format(conversao)} %`}</dd></div>
            </dl>
          )}
          <p className="text-sm text-texto-3">{t.betaNota}</p>
        </Cartao>
        <Cartao titulo={t.receita} idTitulo="receita">
          {semDados}
          <p className="text-sm text-texto-3">{t.receitaNota}</p>
        </Cartao>
        <Cartao titulo={t.custos} idTitulo="custos">
          <dl>
            <div className={linhaNum}><dt>{t.espaco}</dt><dd className="tabular-nums">{tamanho(Number(m.custos_30_dias.bytes_voltas))}</dd></div>
            <div className={linhaNum}><dt>{t.voz}</dt><dd className="tabular-nums">{nf.format(Number(m.custos_30_dias.caracteres_voz))}</dd></div>
            <div className={linhaNum}><dt>{t.custoEstimado}</dt><dd className="tabular-nums">{custo === null ? t.semDados : euros(custo)}</dd></div>
          </dl>
          <p className="text-sm text-texto-3">{t.custosNota}</p>
        </Cartao>
        {conversa && (
          <Cartao titulo={t.conversa} idTitulo="conversa">
            {Number(conversa.chamadas) === 0 && Number(conversa.segundos) === 0 ? semDados : (
              <dl>
                <div className={linhaNum}><dt>{t.conversas}</dt><dd className="tabular-nums">{nf.format(Number(conversa.chamadas))}</dd></div>
                <div className={linhaNum}><dt>{t.conversaTempo}</dt><dd className="tabular-nums">{t.deTeto.replace("{valor}", duracao(Number(conversa.segundos))).replace("{teto}", duracao(Number(conversa.teto_segundos)))}</dd></div>
                <div className={linhaNum}><dt>{t.conversaCusto}</dt><dd className="tabular-nums">{t.deTeto.replace("{valor}", euros(conversa.eur)).replace("{teto}", euros(conversa.teto_eur))}</dd></div>
              </dl>
            )}
            <p className="text-sm text-texto-3">{t.conversaNota}</p>
          </Cartao>
        )}
        <Cartao titulo={t.saude} idTitulo="saude">
          <dl>
            <div className={linhaNum}><dt>{t.relatorios}</dt><dd className="tabular-nums">{nf.format(Number(m.saude.relatorios_erro_7_dias))}</dd></div>
            <div className={linhaNum}><dt>{t.anomalias}</dt><dd className="tabular-nums">{nf.format(Number(m.saude.anomalias_pagamento_abertas))}</dd></div>
            <div className={linhaNum}>
              <dt>{t.eventos}</dt>
              <dd className="text-right tabular-nums">
                {eventos.length === 0 ? t.semDados : eventos.map(([k, n]) =>
                  `${nf.format(n)} ${(t.eventosTipos as Record<string, string>)[k] ?? k}`).join(" · ")}
              </dd>
            </div>
          </dl>
        </Cartao>
      </div>
    </div>
  );
}
