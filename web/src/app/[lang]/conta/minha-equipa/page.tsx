import { notFound } from "next/navigation";
import { FUSO, hasLocale, HTML_LANG } from "@/i18n/config";
import { getDictionary } from "@/i18n/dictionaries";
import { exigirConta } from "@/lib/conta";
import { erroValido, linkConviteEquipa } from "@/lib/equipa-gestao";
import { Cartao } from "../../_painel/blocos";
import { apagarEquipa, cancelarConvite, criarConvite, criarEquipa, removerMembro, sairEquipa } from "./acoes";

// Gerir a equipa (passo 4.4): criar (com o plano Equipa), convidar com links de uso único,
// remover membros, apagar; e sair das equipas de outros. Só o nome público dos colegas.
type Membro = { nome: string; papel: string; desde: string; pago: boolean; eu: boolean };
type Minha = { id: string; nome: string; lugares: number; plano_ativo: boolean; membros: Membro[];
  convites: { codigo: string; expira_em: string }[] };
type Outra = { id: string; nome: string };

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
  if (conta) {
    const [a, b, s] = await Promise.all([
      conta.supabase.rpc("minha_equipa"),
      conta.supabase.from("team_members").select("team_id, papel, teams(id, nome)").eq("user_id", conta.user.id)
        .is("left_at", null).eq("papel", "membro"),
      conta.supabase.from("subscriptions").select("plano, estado").eq("user_id", conta.user.id).maybeSingle(),
    ]);
    temPlanoEquipa = s.data?.plano === "equipa" && (s.data?.estado === "ativa" || s.data?.estado === "teste");
    falhou = !!a.error || !!b.error;
    minha = (a.data as Minha | null) ?? null;
    outras = ((b.data ?? []) as unknown as { teams: Outra | null }[]).map((x) => x.teams).filter((x): x is Outra => !!x);
  }
  const erro = erroValido(q.erro);
  const oks = t.oks as Record<string, string>;
  const ok = typeof q.ok === "string" && q.ok in oks ? oks[q.ok] : null;
  const data = (v: string) => new Intl.DateTimeFormat(HTML_LANG[lang], { dateStyle: "medium", timeZone: FUSO[lang] }).format(new Date(v));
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
