import { notFound } from "next/navigation";
import { hasLocale } from "@/i18n/config";
import { getDictionary } from "@/i18n/dictionaries";
import { exigirConta } from "@/lib/conta";
import { Cartao } from "../../_painel/blocos";
import { linkCartao } from "@/lib/cartao";
import { faltaPara, type Licenca, NIVEIS, nivelValido, REQUISITOS } from "@/lib/licenca";
import { mudarLicencaPublica } from "./acoes";

// A licença do piloto: nível, indicadores e o que falta para o seguinte. Calcula-a o
// servidor; aqui só se lê (a do próprio).
export default async function LicencaPage({ params, searchParams }: PageProps<"/[lang]/conta/licenca">) {
  const { lang } = await params;
  const q = await searchParams;
  if (!hasLocale(lang)) notFound();
  const d = await getDictionary(lang);
  const t = d.conta.licenca;
  const conta = await exigirConta(lang, `/${lang}/conta/licenca`);
  let lic: Licenca | null = null;
  let falhou = false;
  let publica = false;
  let nome: string | null = null;
  if (conta) {
    const [{ data: cfg }, { data: perfil }] = await Promise.all([
      conta.supabase.from("public_profile_settings").select("mostrar_licenca").eq("user_id", conta.user.id).maybeSingle(),
      conta.supabase.from("profiles").select("nome_publico").eq("id", conta.user.id).maybeSingle(),
    ]);
    publica = cfg?.mostrar_licenca === true;
    nome = (perfil?.nome_publico as string | undefined) ?? null;
    const { data, error } = await conta.supabase
      .from("licenses")
      .select("nivel, pontos, seguranca, ritmo, consistencia, corridas_limpas")
      .eq("user_id", conta.user.id)
      .maybeSingle();
    falhou = !!error;
    lic = (data as Licenca | null) ?? null;
  }
  const nomes = t.niveis as Record<string, string>;
  const atual = lic ? nivelValido(lic.nivel) : "kart";
  const falta = lic ? faltaPara(lic) : null;
  const indicador = (v: number | null) => (v === null ? t.semDados : `${v}/100`);
  return (
    <>
      <div className="mx-auto flex w-full max-w-5xl flex-col gap-5">
        <h1 id="titulo" className="font-titulo text-4xl font-bold">{t.titulo}</h1>
        {!conta ? (
          <p className="text-lg text-texto-2">{d.conta.indisponivel}</p>
        ) : falhou ? (
          <p role="alert">{t.erro}</p>
        ) : (
          <>
            {lic ? (
              <section aria-labelledby="nivel" className="flex flex-col gap-4 rounded-cartao border border-linha bg-superficie p-5 shadow-cartao">
                <p className="text-texto-3">{t.nivelAtual}</p>
                <h2 id="nivel" className="font-titulo text-4xl font-bold">{nomes[atual]}</h2>
                <dl className="grid grid-cols-2 gap-4 sm:grid-cols-5">
                  {[
                    [t.pontos, String(lic.pontos)],
                    [t.seguranca, indicador(lic.seguranca)],
                    [t.ritmo, indicador(lic.ritmo)],
                    [t.consistencia, indicador(lic.consistencia)],
                    [t.corridasLimpas, String(lic.corridas_limpas)],
                  ].map(([k, v]) => (
                    <div key={k}>
                      <dt className="text-sm text-texto-3">{k}</dt>
                      <dd className="font-titulo text-2xl tabular-nums">{v}</dd>
                    </div>
                  ))}
                </dl>
                {falta ? (
                  <p className="text-texto-2">
                    {t.paraSubir.replace("{nivel}", nomes[falta.proximo])}{" "}
                    {[
                      falta.pontos > 0 ? (falta.pontos === 1 ? t.faltaPontosUm : t.faltaPontos.replace("{n}", String(falta.pontos))) : null,
                      falta.seguranca === null
                        ? t.faltaKm
                        : falta.seguranca > 0
                          ? t.faltaSeguranca
                              .replace("{min}", String(REQUISITOS[falta.proximo].seguranca_min))
                              .replace("{tens}", String(lic.seguranca))
                          : null,
                      falta.corridas_limpas > 0
                        ? falta.corridas_limpas === 1
                          ? t.faltaCorridasUm
                          : t.faltaCorridas.replace("{n}", String(falta.corridas_limpas))
                        : null,
                    ]
                      .filter(Boolean)
                      .join(" · ") || t.quaseLa}
                  </p>
                ) : (
                  <p className="text-texto-2">{t.topo}</p>
                )}
              </section>
            ) : (
              <p className="text-lg text-texto-2">{t.semLicenca}</p>
            )}
            {nome && (lic || publica) && (
              <Cartao titulo={t.partilhar.titulo} idTitulo="partilhar">
                {q.erro === "partilhar" && <p role="alert" className="text-vermelho-dado">{t.partilhar.erro}</p>}
                <p className="text-texto-2">{publica ? t.partilhar.publica : t.partilhar.privada}</p>
                {publica && (
                  <label className="flex flex-col gap-1">
                    <span className="text-sm text-texto-3">{t.partilhar.link}</span>
                    <input readOnly value={linkCartao(process.env.SITE_URL, lang, nome)}
                      className="min-h-11 w-full rounded-lg border border-linha-forte bg-fundo px-3" />
                  </label>
                )}
                <form action={mudarLicencaPublica}>
                  <input type="hidden" name="lang" value={lang} />
                  <input type="hidden" name="publica" value={publica ? "0" : "1"} />
                  <button type="submit" className="min-h-11 cursor-pointer rounded-lg bg-botao px-4 text-white">
                    {publica ? t.partilhar.tornarPrivada : t.partilhar.tornarPublica}
                  </button>
                </form>
              </Cartao>
            )}
            <Cartao titulo={t.escada} idTitulo="escada">
              <div className="overflow-x-auto" tabIndex={0} role="region" aria-labelledby="escada">
                <table className="w-full text-left">
                  <thead>
                    <tr className="border-b border-linha-forte text-sm text-texto-3">
                      <th scope="col" className="p-2">{t.nivel}</th>
                      <th scope="col" className="p-2 text-right">{t.pontos}</th>
                      <th scope="col" className="p-2 text-right">{t.segurancaMin}</th>
                      <th scope="col" className="p-2 text-right">{t.corridasLimpas}</th>
                    </tr>
                  </thead>
                  <tbody>
                    {NIVEIS.map((n) => {
                      const eu = lic !== null && n === atual;
                      return (
                        <tr key={n} className={`border-b border-linha ${eu ? "bg-superficie-2" : ""}`} aria-current={eu ? "true" : undefined}>
                          <th scope="row" className="p-2 font-normal">
                            {nomes[n]}
                            {eu && <span className="ml-2 text-sm text-texto-3">({t.tuEstas})</span>}
                          </th>
                          <td className="p-2 text-right tabular-nums">{REQUISITOS[n].pontos}</td>
                          <td className="p-2 text-right tabular-nums">{REQUISITOS[n].seguranca_min}</td>
                          <td className="p-2 text-right tabular-nums">{REQUISITOS[n].corridas_limpas}</td>
                        </tr>
                      );
                    })}
                  </tbody>
                </table>
              </div>
            </Cartao>
          </>
        )}
        {/* Sem licença não há secção Partilhar: a nota não fala dela. */}
        <p className="text-sm text-texto-3">{nome && (lic || publica) ? t.nota : t.notaSemLicenca}</p>
      </div>
    </>
  );
}
