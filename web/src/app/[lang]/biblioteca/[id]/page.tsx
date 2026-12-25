import Link from "next/link";
import { notFound } from "next/navigation";
import { hasLocale, SEP_DECIMAL } from "@/i18n/config";
import { getDictionary } from "@/i18n/dictionaries";
import { linhasDoSetup, textoDoSetup } from "@/lib/biblioteca";
import { nomeParametro } from "@/lib/setup-ia";
import { nomeCarro } from "@/lib/carros";
import { rotuloPista } from "@/lib/pistas";
import { sessaoDoPedido } from "@/lib/conta";
import { ondeEntrar } from "@/lib/segundo-passo";
import { criarClienteAnonimo } from "@/lib/supabase-cliente";
import { tempoVolta } from "@/lib/tempos";
import { avaliarSetup, retirarAvaliacao, retirarSetup } from "../acoes";
import { descarregavel, ficheiroDoSetup } from "@/lib/setup-ficheiro";
import { BotaoDescarregar } from "../descarregar";
import { BotaoCopiar } from "./copiar";

// Um setup da biblioteca (página pública): valores, tempo e avaliação. O autor só pelo nome
// público; nunca a data nem outros dados da conta.
const UUID = /^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/;

// Vem de `setup_publico`: sem o id da conta do autor nem o da volta; `meu` diz se é de quem vê.
type Setup = {
  id: string; autor: string | null; meu: boolean; jogo?: string; carro?: string; pista: string; condicao: string; temperatura_pista: number | null; tipo: string;
  valores: unknown; tempo_ms: number | null; avaliacao_media: number | string; avaliacoes: number; copias: number;
  /** Só com a migração 20261220022000. */
  temperatura_origem?: string | null; autor_licenca?: string | null;
};

const botao = "min-h-11 w-fit bg-botao px-6 font-titulo font-bold uppercase tracking-wider text-white disabled:opacity-60";
const botaoLeve = "min-h-11 w-fit border border-linha-forte px-4 font-titulo font-bold uppercase tracking-wider";

export default async function SetupBiblioteca({ params, searchParams }: PageProps<"/[lang]/biblioteca/[id]">) {
  const { lang, id } = await params;
  const q = await searchParams;
  if (!hasLocale(lang)) notFound();
  const d = await getDictionary(lang);
  const t = d.biblioteca;
  const sep = SEP_DECIMAL[lang];
  let s: Setup | null = null;
  let autor = "";
  // Quem está a ver (se tem sessão): o autor não copia nem avalia; só avalia quem copiou.
  // Quem tem 2FA e ainda não o passou vê a página como quem não entrou.
  const valido = UUID.test(id);
  const sessao = valido ? await sessaoDoPedido() : null;
  const conta = sessao && !sessao.falta ? sessao : null;
  const supabase = conta?.supabase ?? (valido ? criarClienteAnonimo() : null);
  const quem = conta?.user.id ?? null;
  let copiou = false;
  let minhaNota: number | null = null;
  // Conferido com as regras do jogo de agora? (null: sem a migração 20261220017000, ou erro.)
  let verificacao: string | null = null;
  if (supabase) {
    const { data, error } = await supabase.rpc("setup_publico", { sid: id }).maybeSingle();
    s = (data as Setup | null) ?? null;
    if (error) {
      // Antes de a migração 20261220006000 estar aplicada: o setup sem os ids e sem o nome.
      const { data: d2 } = await supabase
        .from("public_setups")
        .select("id, pista, condicao, temperatura_pista, tipo, valores, tempo_ms, avaliacao_media, avaliacoes, copias")
        .eq("id", id)
        .maybeSingle();
      s = d2 ? ({ ...d2, autor: null, meu: false } as Setup) : null;
    }
    if (s) {
      const { data: v } = await supabase.rpc("estado_regras_setup", { sid: s.id });
      verificacao = typeof v === "string" ? v : null;
      autor = s.autor ?? "";
      if (quem && !s.meu) {
        const [{ data: c }, { data: r }] = await Promise.all([
          supabase.from("setup_copies").select("setup_id").eq("setup_id", s.id).eq("user_id", quem).maybeSingle(),
          supabase.from("setup_ratings").select("nota").eq("setup_id", s.id).eq("user_id", quem).maybeSingle(),
        ]);
        copiou = !!c;
        minhaNota = typeof r?.nota === "number" ? r.nota : null;
      }
    }
  }
  const voltar = <Link href={`/${lang}/biblioteca`} className="w-fit underline">{t.voltar}</Link>;
  if (!s) {
    return (
      <main className="mx-auto flex w-full max-w-3xl flex-col gap-4 p-6">
        <h1 className="font-titulo text-3xl font-bold">{t.naoExiste}</h1>
        {voltar}
      </main>
    );
  }
  const condicoes = d.conta.progresso.condicoes as Record<string, string>;
  const nomes = t.nomesValores as Record<string, string>;
  // O ficheiro .json (2.8): só com o jogo e o carro (vêm de `setup_publico`), e no F1 25 só o
  // F1 de 2026: o servidor recusa os ficheiros das outras categorias.
  const emFicheiro = !s.jogo || !s.carro || descarregavel({ jogo: s.jogo, carro: s.carro, pista: s.pista });
  const ficheiro = emFicheiro && s.jogo && s.carro
    ? ficheiroDoSetup({ jogo: s.jogo, carro: s.carro, pista: s.pista, condicao: s.condicao, tipo: s.tipo,
        temperatura_pista: s.temperatura_pista, valores: s.valores })
    : null;
  const tf = t.ficheiro;
  const num = (v: number | boolean) => (typeof v === "boolean" ? (v ? "✓" : "—") : String(v).replace(".", sep));
  return (
    <main className="mx-auto flex w-full max-w-3xl flex-col gap-5 p-6">
      {voltar}
      <h1 className="font-titulo text-4xl font-bold">{t.setup.replace("{autor}", autor || "—")}</h1>
      <p className="text-lg text-texto-2">
        {[
          rotuloPista(s.pista, d.conta.sessoes.pistaId, lang),
          s.carro ? nomeCarro(s.carro, lang, s.jogo) : null,
          condicoes[s.condicao] ?? s.condicao,
          t.tipos[s.tipo as keyof typeof t.tipos] ?? s.tipo,
          s.temperatura_pista !== null
            ? (s.temperatura_origem === "piloto" ? t.temperaturaPiloto : t.temperatura).replace("{t}", String(s.temperatura_pista))
            : null,
        ].filter(Boolean).join(" · ")}
      </p>
      {s.autor_licenca && Object.hasOwn(d.conta.licenca.niveis, s.autor_licenca) && (
        <p className="text-texto-2">
          {t.licencaAutor.replace("{nivel}", (d.conta.licenca.niveis as Record<string, string>)[s.autor_licenca])}
        </p>
      )}
      <dl className="grid grid-cols-3 gap-4">
        <div><dt className="text-sm text-texto-3">{t.tempo}</dt><dd className="font-titulo text-2xl tabular-nums">{s.tempo_ms ? tempoVolta(s.tempo_ms, sep) : t.semTempo}</dd></div>
        <div><dt className="text-sm text-texto-3">{t.avaliacao}</dt><dd className="font-titulo text-2xl tabular-nums">
          {s.avaliacoes > 0 ? (s.avaliacoes === 1 ? t.avaliacao1 : t.avaliacoes).replace("{media}", Number(s.avaliacao_media).toFixed(1).replace(".", sep)).replace("{n}", String(s.avaliacoes)) : t.semAvaliacoes}
        </dd></div>
        <div><dt className="text-sm text-texto-3">{t.copias}</dt><dd className="font-titulo text-2xl tabular-nums">{s.copias}</dd></div>
      </dl>
      {verificacao && Object.hasOwn(t.verificacao, verificacao) && (
        <p className={verificacao === "regras" ? "text-verde" : verificacao === "fora_das_regras" ? "text-vermelho-dado" : "text-texto-2"}>
          {t.verificacao[verificacao as keyof typeof t.verificacao]}
        </p>
      )}
      <section aria-labelledby="valores" className="flex flex-col gap-2 rounded-cartao border border-linha bg-superficie p-5 shadow-cartao">
        <h2 id="valores" className="font-titulo text-2xl font-bold">{t.valores}</h2>
        <table className="w-full text-left">
          <tbody>
            {linhasDoSetup(s.valores).map(([k, v]) => (
              <tr key={k} className="border-b border-linha align-top">
                <th scope="row" className="p-2 font-normal">{nomeParametro(k, nomes)}</th>
                <td className="p-2 text-right tabular-nums">
                  {Array.isArray(v)
                    ? v.map(([k2, x]) => <span key={k2} className="block">{nomeParametro(k2, nomes)}: {num(x)}</span>)
                    : num(v)}
                </td>
              </tr>
            ))}
          </tbody>
        </table>
      </section>
      {emFicheiro && <section aria-labelledby="em-ficheiro" className="flex flex-col gap-3 rounded-cartao border border-linha bg-superficie p-5 shadow-cartao">
        <h2 id="em-ficheiro" className="font-titulo text-2xl font-bold">{tf.setupTitulo}</h2>
        <p className="text-texto-2">{tf.avisoJogo}</p>
        {ficheiro && <BotaoDescarregar ficheiro={ficheiro} extra={autor} t={tf} />}
        <Link href={`/${lang}/biblioteca/ficheiro?com=${s.id}`} className="w-fit underline">{tf.compararComFicheiro}</Link>
      </section>}
      <section id="avaliar" aria-labelledby="usar" className="flex flex-col gap-3 rounded-cartao border border-linha bg-superficie p-5 shadow-cartao">
        <h2 id="usar" className="font-titulo text-2xl font-bold">{t.usar}</h2>
        {q.partilhado === "1" && <p role="status" className="text-verde">{t.partilhado}</p>}
        {q.avaliado === "1" && <p role="status" className="text-verde">{t.avaliado}</p>}
        {q.erro === "avaliar" && <p role="alert" className="text-vermelho-dado">{t.erroAvaliar}</p>}
        {q.erro === "retirar-avaliacao" && <p role="alert" className="text-vermelho-dado">{t.erroRetirarAvaliacao}</p>}
        {q.erro === "retirar" && <p role="alert" className="text-vermelho-dado">{t.erroRetirar}</p>}
        {!quem ? (
          <p>
            <Link href={ondeEntrar(lang, sessao, `/${lang}/biblioteca/${s.id}`)} className="underline">{t.entrarParaUsar}</Link>
          </p>
        ) : s.meu ? (
          <>
            <p className="text-texto-2">{t.teu}</p>
            <BotaoCopiar lang={lang} id={s.id} texto={textoDoSetup(s.valores, nomes, sep)} t={t} />
            <details>
              <summary className="inline-flex min-h-11 cursor-pointer items-center underline">{t.retirar}</summary>
              <form action={retirarSetup} className="mt-2 flex flex-col gap-2">
                <input type="hidden" name="lang" value={lang} />
                <input type="hidden" name="id" value={s.id} />
                <p>{t.retirarAviso}</p>
                <button type="submit" className={botaoLeve}>{t.retirarSim}</button>
              </form>
            </details>
          </>
        ) : (
          <>
            <p className="text-texto-2">{t.copiarNota}</p>
            <BotaoCopiar lang={lang} id={s.id} texto={textoDoSetup(s.valores, nomes, sep)} t={t} />
            {copiou ? (
              <form action={avaliarSetup} className="flex flex-col gap-3">
                <input type="hidden" name="lang" value={lang} />
                <input type="hidden" name="id" value={s.id} />
                <fieldset className="flex flex-col gap-2">
                  <legend className="mb-2 font-bold">{minhaNota ? t.aTuaNota.replace("{n}", String(minhaNota)) : t.avaliarPergunta}</legend>
                  <div className="flex flex-wrap gap-2">
                    {[1, 2, 3, 4, 5].map((n) => (
                      <label key={n} className="inline-flex min-h-11 min-w-11 cursor-pointer items-center justify-center gap-1 border border-linha-forte px-3 has-[:checked]:border-roxo has-[:checked]:font-bold">
                        <input type="radio" name="nota" value={n} defaultChecked={minhaNota === n} required className="accent-roxo" />
                        {n}
                      </label>
                    ))}
                  </div>
                  <p className="text-sm text-texto-3">{t.avaliarEscala}</p>
                </fieldset>
                <button type="submit" className={botao}>{t.avaliarBotao}</button>
              </form>
            ) : (
              <p className="text-sm text-texto-3">{t.avaliarDepois}</p>
            )}
            {minhaNota !== null && (
              <form action={retirarAvaliacao}>
                <input type="hidden" name="lang" value={lang} />
                <input type="hidden" name="id" value={s.id} />
                <button type="submit" className="min-h-11 underline">{t.retirarAvaliacao}</button>
              </form>
            )}
          </>
        )}
      </section>
    </main>
  );
}
