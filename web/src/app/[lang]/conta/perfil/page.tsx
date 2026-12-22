import { notFound } from "next/navigation";
import { HTML_LANG, hasLocale } from "@/i18n/config";
import { getDictionary } from "@/i18n/dictionaries";
import { exigirConta } from "@/lib/conta";
import { ERROS_PERFIL, proximaMudancaRegiao } from "@/lib/perfil";
import { Cartao } from "../../_painel/blocos";
import { guardarMorada, guardarPerfil } from "./acoes";

// O meu perfil (RGPD art. 16): corrigir o nome, o apelido, o nome público e a morada, com as
// regras do registo. A data de nascimento e o país só se veem (corrigem-se por e-mail); os
// dados das faturas ficam no Stripe. A região (campeonatos regionais) só muda uma vez a cada
// 30 dias; a base de dados é que recusa (20261220046000), aqui só se explica.
type Perfil = { nome: string; apelido: string; nome_publico: string; data_nascimento: string };
type Morada = { rua: string; numero: string | null; complemento: string | null; codigo_postal: string; localidade: string; regiao: string | null; pais: string; validada_em: string | null };

export default async function MeuPerfil({ params, searchParams }: PageProps<"/[lang]/conta/perfil">) {
  const { lang } = await params;
  if (!hasLocale(lang)) notFound();
  const d = await getDictionary(lang);
  const t = d.conta.perfil;
  const campos = d.conta.registo.form.campos as Record<string, string>;
  const q = await searchParams;
  const conta = await exigirConta(lang, `/${lang}/conta/perfil`);
  let perfil: Perfil | null = null;
  let morada: Morada | null = null;
  let regioes: string[] = [];
  let minhaRegiao: string | null = null;
  let regiaoMudadaEm: unknown = null;
  let regionais: { campeonato: string; regiao: string }[] = [];
  if (conta) {
    const [p, m, mr, ra] = await Promise.all([
      conta.supabase.from("profiles").select("nome, apelido, nome_publico, data_nascimento").eq("id", conta.user.id).maybeSingle(),
      conta.supabase.from("addresses").select("rua, numero, complemento, codigo_postal, localidade, regiao, pais, validada_em").eq("user_id", conta.user.id).maybeSingle(),
      conta.supabase.rpc("minha_regiao"),
      conta.supabase.rpc("meus_regionais_ativos"),
    ]);
    perfil = (p.data as Perfil | null) ?? null;
    morada = (m.data as Morada | null) ?? null;
    minhaRegiao = Array.isArray(mr.data) && mr.data.length === 1 ? String((mr.data[0] as { nome: unknown }).nome) : null;
    regionais = Array.isArray(ra.data) ? ra.data as { campeonato: string; regiao: string }[] : [];
    // Lista oficial de regiões do país da morada (PT, ES, BR); noutros países não há.
    if (morada) {
      const { data } = await conta.supabase.from("regioes").select("nome").eq("pais", morada.pais).order("nome");
      regioes = Array.isArray(data) ? data.map((x) => String((x as { nome: unknown }).nome)) : [];
      // À parte: sem a migração 20261220046000 a coluna não existe e só falha esta leitura.
      const rm = await conta.supabase.from("addresses").select("regiao_mudada_em").eq("user_id", conta.user.id).maybeSingle();
      regiaoMudadaEm = (rm.data as { regiao_mudada_em?: unknown } | null)?.regiao_mudada_em ?? null;
    }
  }
  const erros = t.erros as Record<string, string>;
  const erro = typeof q.erro === "string" && (ERROS_PERFIL as readonly string[]).includes(q.erro) ? erros[q.erro] : null;
  const campoErrado = typeof q.campo === "string" && campos[q.campo] ? campos[q.campo] : null;
  const ok = typeof q.ok === "string" ? (t.ok as Record<string, string>)[q.ok] ?? null : null;
  const nascimento = perfil
    ? new Intl.DateTimeFormat(HTML_LANG[lang], { dateStyle: "long", timeZone: "UTC" }).format(new Date(`${perfil.data_nascimento}T00:00:00Z`))
    : "";
  const proxima = morada ? proximaMudancaRegiao(regiaoMudadaEm, new Date()) : null;
  const proximaTexto = proxima ? new Intl.DateTimeFormat(HTML_LANG[lang], { dateStyle: "long", timeStyle: "short", timeZone: "UTC", timeZoneName: "short" } as Intl.DateTimeFormatOptions).format(proxima) : "";
  const pais = morada ? new Intl.DisplayNames([HTML_LANG[lang]], { type: "region" }).of(morada.pais) ?? morada.pais : "";
  const caixa = "min-h-11 rounded-lg border border-linha-forte bg-fundo px-3";
  const botao = "min-h-11 w-fit cursor-pointer rounded-lg bg-botao px-4 text-white";
  const linha = (nome: string, valor: string | null | undefined, extra: Record<string, unknown> = {}) => (
    <label key={nome} className="flex flex-col gap-1">
      <span>{campos[nome]}{extra.required === false && <span className="text-texto-3"> ({d.conta.registo.form.opcional})</span>}</span>
      <input name={nome} defaultValue={valor ?? ""} className={caixa} required={extra.required !== false} {...extra} />
    </label>
  );
  return (
    <div className="mx-auto flex w-full max-w-3xl flex-col gap-5">
      <h1 className="font-titulo text-4xl font-bold">{t.titulo}</h1>
      <p className="text-lg text-texto-2">{t.intro}</p>
      {ok && <p role="status" className="border-l-4 border-verde p-3">{ok}</p>}
      {erro && <p role="alert" className="border-l-4 border-vermelho-dado p-3">{erro}{campoErrado ? ` ${campoErrado}` : ""}</p>}
      {!conta || !perfil ? (
        <p role="alert">{d.conta.indisponivel}</p>
      ) : (
        <>
          <Cartao titulo={t.perfilTitulo} idTitulo="perfil">
            <form action={guardarPerfil} className="flex flex-col gap-3">
              <input type="hidden" name="lang" value={lang} />
              {linha("nome", perfil.nome, { maxLength: 80, autoComplete: "given-name" })}
              {linha("apelido", perfil.apelido, { maxLength: 80, autoComplete: "family-name" })}
              {linha("nome_publico", perfil.nome_publico, { minLength: 3, maxLength: 24, pattern: "[A-Za-z0-9_.\\-]{3,24}", autoComplete: "off", spellCheck: false })}
              <p className="text-sm text-texto-3">{d.conta.registo.form.ajudaNomePublico} {t.nomePublicoAviso}</p>
              <div className="flex flex-col gap-1">
                <span>{campos.data_nascimento}</span>
                <p className="font-semibold">{nascimento}</p>
                <p className="text-sm text-texto-3">{t.nascimento}</p>
              </div>
              <button type="submit" className={botao}>{t.guardar}</button>
            </form>
          </Cartao>
          <Cartao titulo={t.moradaTitulo} idTitulo="morada">
            {!morada ? (
              <p>{erros.sem_morada}</p>
            ) : (
              <form action={guardarMorada} className="flex flex-col gap-3">
                <input type="hidden" name="lang" value={lang} />
                <p className="text-sm text-texto-3">{morada.validada_em ? t.moradaConfirmada : t.moradaPorConfirmar}</p>
                {linha("rua", morada.rua, { maxLength: 160, autoComplete: "address-line1" })}
                {linha("numero", morada.numero, { maxLength: 20, required: false })}
                {linha("complemento", morada.complemento, { maxLength: 80, required: false, autoComplete: "address-line2" })}
                {linha("codigo_postal", morada.codigo_postal, { maxLength: 12, autoComplete: "postal-code" })}
                {linha("localidade", morada.localidade, { maxLength: 80, autoComplete: "address-level2" })}
                {linha("regiao", morada.regiao, { maxLength: 80, required: morada.pais === "BR", autoComplete: "address-level1", list: regioes.length ? "regioes" : undefined })}
                {regioes.length > 0 && (
                  <>
                    <datalist id="regioes">{regioes.map((r) => <option key={r} value={r} />)}</datalist>
                    <p className="text-sm text-texto-3">{minhaRegiao ? t.regiaoConta.replace("{regiao}", minhaRegiao) : t.regiaoNaoConta}</p>
                    <p className="text-sm text-texto-3">{t.regiaoLimite}</p>
                    {proxima && <p role="note" className="border-l-4 border-cobre p-3 text-sm">{t.regiaoProxima.replace("{data}", proximaTexto)}</p>}
                  </>
                )}
                {regionais.map((c) => (
                  <p key={c.campeonato} role="note" className="border-l-4 border-cobre p-3 text-sm">
                    {t.regionalAviso.replace("{campeonato}", c.campeonato).replace("{regiao}", c.regiao)}
                  </p>
                ))}
                <div className="flex flex-col gap-1">
                  <span>{campos.pais}</span>
                  <p className="font-semibold">{pais}</p>
                  <p className="text-sm text-texto-3">{t.pais}</p>
                </div>
                <button type="submit" className={botao}>{t.guardar}</button>
              </form>
            )}
          </Cartao>
          <p className="text-sm text-texto-3">{t.faturacao}</p>
        </>
      )}
    </div>
  );
}
