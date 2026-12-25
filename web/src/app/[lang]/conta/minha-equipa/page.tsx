import { notFound } from "next/navigation";
import { FUSO, hasLocale, HTML_LANG } from "@/i18n/config";
import { getDictionary } from "@/i18n/dictionaries";
import { exigirConta } from "@/lib/conta";
import { erroValido, linkConviteEquipa, LUGARES_INCLUIDOS, LUGARES_MAX } from "@/lib/equipa-gestao";
import { chamarPagamentos } from "@/lib/pagamentos";
import { Cartao } from "../../_painel/blocos";
import { type CompraLugares, ComprasLugares } from "../plano/referencia";
import { apagarEquipa, cancelarConvite, criarConvite, criarEquipa, mudarLugares, removerMembro, sairEquipa } from "./acoes";

// Gerir a equipa (passo 4.4): criar (com o plano Equipa), convidar com links de uso único,
// remover membros, apagar; e sair das equipas de outros. Só o nome público dos colegas.
type Membro = { nome: string; papel: string; desde: string; pago: boolean; eu: boolean };
type Minha = { id: string; nome: string; lugares: number; plano_ativo: boolean; membros: Membro[];
  convites: { codigo: string; expira_em: string }[] };
type Outra = { id: string; nome: string };
type PrecoLugar = { valor: number; moeda: string; impostos: string };

export default async function MinhaEquipa({ params, searchParams }: PageProps<"/[lang]/conta/minha-equipa">) {
  const { lang } = await params;
  if (!hasLocale(lang)) notFound();
  const d = await getDictionary(lang);
  const t = d.conta.minhaEquipa;
  const q = await searchParams;
  const conta = await exigirConta(lang, `/${lang}/conta/minha-equipa`);
  let minha: Minha | null = null;
  let outras: Outra[] = [];
  let falhou = false;
  let temPlanoEquipa = false;
  let periodo: "mensal" | "anual" | null = null;
  let precoLugar: PrecoLugar | null = null;
  let compras: CompraLugares[] = [];
  let semCompras = false;
  if (conta) {
    const [a, b, s] = await Promise.all([
      conta.supabase.rpc("minha_equipa"),
      conta.supabase.from("team_members").select("team_id, papel, teams(id, nome)").eq("user_id", conta.user.id)
        .is("left_at", null).eq("papel", "membro"),
      conta.supabase.from("subscriptions").select("plano, estado, periodo, fornecedor").eq("user_id", conta.user.id).maybeSingle(),
    ]);
    temPlanoEquipa = s.data?.plano === "equipa" && (s.data?.estado === "ativa" || s.data?.estado === "teste");
    // Lugares extra (4.4): o preço por lugar vem do Stripe (pela função), para o dono o ver antes.
    // Lugares extra só no Stripe: quem pagou por Multibanco ou MB WAY fica nos 3 incluídos.
    periodo = temPlanoEquipa && s.data?.fornecedor === "stripe" && (s.data?.periodo === "mensal" || s.data?.periodo === "anual") ? s.data.periodo : null;
    if (periodo && a.data) {
      const [pr, cl] = await Promise.all([chamarPagamentos(conta.supabase, { acao: "precoLugar" }), conta.supabase.rpc("minhas_compras_lugares")]);
      compras = (cl.data ?? []) as CompraLugares[];
      semCompras = !!cl.error;
      const v = (pr.corpo?.precos as Record<string, unknown> | undefined)?.[periodo] as Partial<PrecoLugar> | undefined;
      precoLugar = pr.status === 200 && v && Number.isInteger(v.valor) && typeof v.moeda === "string" && /^[A-Z]{3}$/.test(v.moeda)
        ? { valor: v.valor as number, moeda: v.moeda, impostos: String(v.impostos) } : null;
    }
    falhou = !!a.error || !!b.error;
    minha = (a.data as Minha | null) ?? null;
    outras = ((b.data ?? []) as unknown as { teams: Outra | null }[]).map((x) => x.teams).filter((x): x is Outra => !!x);
  }
  const erro = erroValido(q.erro);
  const oks = t.oks as Record<string, string>;
  const ok = typeof q.ok === "string" && q.ok in oks ? oks[q.ok] : null;
  const data = (v: string) => new Intl.DateTimeFormat(HTML_LANG[lang], { dateStyle: "medium", timeZone: FUSO[lang] }).format(new Date(v));
  const dataHora = (v: string) => new Intl.DateTimeFormat(HTML_LANG[lang], { dateStyle: "long", timeStyle: "short", timeZone: FUSO[lang] }).format(new Date(v));
  const botao = "min-h-11 cursor-pointer rounded-lg bg-botao px-4 text-white";
  const secundario = "min-h-11 cursor-pointer rounded-lg border border-linha-forte px-4";
  const campo = "min-h-11 w-full rounded-lg border border-linha-forte bg-fundo px-3";
  return (
    <div className="mx-auto flex w-full max-w-5xl flex-col gap-5">
      <h1 className="font-titulo text-4xl font-bold">{t.titulo}</h1>
      {ok && <p role="status" className="text-verde">{ok}</p>}
      {erro && <p role="alert" className="text-vermelho-dado">{(t.erros as Record<string, string>)[erro]}</p>}
      {!conta || falhou ? (
        <p role="alert">{d.conta.indisponivel}</p>
      ) : (
        <>
          {!minha ? (
            <Cartao titulo={t.criar} idTitulo="criar">
              <p className="text-texto-2">{t.criarTexto}</p>
              {!temPlanoEquipa ? <p className="border-l-4 border-cobre p-3">{t.semPlano}</p> : (
              <form action={criarEquipa} className="flex max-w-md flex-col gap-3">
                <input type="hidden" name="lang" value={lang} />
                <label className="flex flex-col gap-1">
                  <span className="text-sm text-texto-3">{t.nome}</span>
                  <input name="nome" required maxLength={60} className={campo} />
                </label>
                <button type="submit" className={`${botao} w-fit`}>{t.criarBotao}</button>
              </form>
              )}
            </Cartao>
          ) : (
            <>
              <Cartao titulo={minha.nome} idTitulo="membros">
                {!minha.plano_ativo && <p className="border-l-4 border-cobre p-3">{t.planoInativo}</p>}
                <p className="text-texto-2">
                  {t.lugares.replace("{n}", String(minha.membros.length)).replace("{total}", String(minha.lugares))}
                </p>
                <ul className="flex flex-col divide-y divide-linha">
                  {minha.membros.map((m) => (
                    <li key={m.nome} className="flex min-h-11 flex-wrap items-center justify-between gap-2 py-2">
                      <span>
                        {m.nome}{m.papel === "dono" ? ` · ${t.dono}` : ""}
                        <span className="block text-sm text-texto-3">
                          {t.desde.replace("{data}", data(m.desde))}{m.pago ? "" : ` · ${t.semLugar}`}
                        </span>
                      </span>
                      {m.papel !== "dono" && (
                        <form action={removerMembro}>
                          <input type="hidden" name="lang" value={lang} />
                          <input type="hidden" name="nome" value={m.nome} />
                          <button type="submit" className={secundario} aria-label={t.removerRotulo.replace("{nome}", m.nome)}>{t.remover}</button>
                        </form>
                      )}
                    </li>
                  ))}
                </ul>
              </Cartao>
              {periodo && (() => {
                const tl = t.lugaresExtra;
                const membros = minha.membros.length;
                const minimo = Math.max(LUGARES_INCLUIDOS, membros);
                const preco = precoLugar
                  ? new Intl.NumberFormat(HTML_LANG[lang], { style: "currency", currency: precoLugar.moeda }).format(precoLugar.valor / 100)
                  : null;
                return (
                  <Cartao titulo={tl.titulo} idTitulo="lugares">
                    <p className="text-texto-2">
                      {tl.total.replace("{total}", String(minha.lugares)).replace("{incluidos}", String(LUGARES_INCLUIDOS))
                        .replace("{extra}", String(Math.max(0, minha.lugares - LUGARES_INCLUIDOS)))}
                    </p>
                    {semCompras && <p role="alert">{d.conta.plano.referencia.resolver.lugaresErro}</p>}
                    <ComprasLugares lang={lang} lista={compras} dataHora={dataHora} t={d.conta.plano.referencia.resolver} />
                    {!preco ? <p className="border-l-4 border-cobre p-3">{tl.emPreparacao}</p> : (
                      <>
                        <p>
                          {tl.preco.replace("{preco}", preco).replace("{periodo}", (tl.periodos as Record<string, string>)[periodo])}
                          {(tl.impostos as Record<string, string>)[precoLugar!.impostos] ?? ""}
                        </p>
                        <ul className="list-disc pl-5 text-texto-2">
                          <li>{tl.aumentar}</li>
                          <li>{tl.reduzir}</li>
                          <li>{tl.minimo.replace("{max}", String(LUGARES_MAX))}</li>
                        </ul>
                        <form action={mudarLugares} className="flex max-w-md flex-col gap-3">
                          <input type="hidden" name="lang" value={lang} />
                          <input type="hidden" name="valor" value={precoLugar!.valor} />
                          <input type="hidden" name="moeda" value={precoLugar!.moeda} />
                          <input type="hidden" name="impostos" value={precoLugar!.impostos} />
                          <label className="flex flex-col gap-1">
                            <span className="text-sm text-texto-3">{tl.campo.replace("{min}", String(minimo)).replace("{max}", String(LUGARES_MAX))}</span>
                            <input name="lugares" type="number" inputMode="numeric" required min={minimo} max={LUGARES_MAX} step={1}
                              defaultValue={Math.max(minha.lugares, minimo)} className={campo} />
                          </label>
                          <label className="flex min-h-11 items-center gap-3">
                            <input type="checkbox" name="confirmo" value="1" required className="size-5" />
                            <span>{tl.confirmo.replaceAll("{preco}", preco)}</span>
                          </label>
                          <button type="submit" className={`${botao} w-fit`}>{tl.botao}</button>
                        </form>
                      </>
                    )}
                  </Cartao>
                );
              })()}
              <Cartao titulo={t.convites} idTitulo="convites">
                <p className="text-texto-2">{t.convitesTexto}</p>
                {minha.convites.length > 0 && (
                  <ul className="flex flex-col gap-3">
                    {minha.convites.map((c) => (
                      <li key={c.codigo} className="flex flex-col gap-1">
                        <label className="flex flex-col gap-1">
                          <span className="text-sm text-texto-3">{t.expira.replace("{data}", data(c.expira_em))}</span>
                          <input readOnly value={linkConviteEquipa(process.env.SITE_URL, lang, c.codigo)} className={campo} />
                        </label>
                        <form action={cancelarConvite}>
                          <input type="hidden" name="lang" value={lang} />
                          <input type="hidden" name="codigo" value={c.codigo} />
                          <button type="submit" className={secundario}>{t.cancelar}</button>
                        </form>
                      </li>
                    ))}
                  </ul>
                )}
                <form action={criarConvite}>
                  <input type="hidden" name="lang" value={lang} />
                  <button type="submit" className={botao} disabled={!minha.plano_ativo}>{t.novoConvite}</button>
                </form>
              </Cartao>
              <Cartao titulo={t.apagar} idTitulo="apagar">
                <p className="text-texto-2">{t.apagarTexto}</p>
                <form action={apagarEquipa} className="flex flex-col gap-3">
                  <input type="hidden" name="lang" value={lang} />
                  <label className="flex min-h-11 items-center gap-3">
                    <input type="checkbox" name="confirmo" value="1" required className="size-5" />
                    <span>{t.confirmo}</span>
                  </label>
                  <button type="submit" className={`${secundario} w-fit text-vermelho-dado`}>{t.apagarBotao}</button>
                </form>
              </Cartao>
            </>
          )}
          {outras.length > 0 && (
            <Cartao titulo={t.outras} idTitulo="outras">
              <ul className="flex flex-col divide-y divide-linha">
                {outras.map((e) => (
                  <li key={e.id} className="flex min-h-11 items-center justify-between gap-2 py-2">
                    <span>{e.nome}</span>
                    <form action={sairEquipa}>
                      <input type="hidden" name="lang" value={lang} />
                      <input type="hidden" name="equipa" value={e.id} />
                      <button type="submit" className={secundario}>{t.sair}</button>
                    </form>
                  </li>
                ))}
              </ul>
            </Cartao>
          )}
        </>
      )}
    </div>
  );
}
