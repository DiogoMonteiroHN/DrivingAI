import Link from "next/link";
import { notFound } from "next/navigation";
import { hasLocale, SEP_DECIMAL } from "@/i18n/config";
import { getDictionary } from "@/i18n/dictionaries";
import { lerEstadoSite, lerMinhaAvaliacao, type EstadoSite, type MinhaAvaliacao } from "@/lib/avaliacao";
import { exigirConta } from "@/lib/conta";
import { nomeCarroCerto } from "@/lib/carros";
import { lerCategoriaCerta } from "@/lib/carros-dados";
import { rotuloPista } from "@/lib/pistas";
import { segundosSemSinal, tempoVolta } from "@/lib/tempos";
import { Cartao } from "../../_painel/blocos";
import { adiarAvaliacao, guardarAvaliacao } from "./acoes";

const botao = "min-h-11 w-fit bg-botao px-6 font-titulo font-bold uppercase tracking-wider text-white";
const botao2 = "min-h-11 w-fit border border-linha-forte px-6 font-titulo font-bold uppercase tracking-wider";

// Avaliação após 30 dias (passo 4.10, PLANO §4.26): pede-se a todos; a resposta pode ser
// negativa e conta sempre; "agora não" só adia. Os números são os reais (calculados pela base
// de dados). Mostrar no site é uma escolha à parte, desligada por defeito; antes de aparecer,
// o Super Admin revê (o piloto vê o estado). Sem vantagens.
export default async function Avaliacao({ params, searchParams }: PageProps<"/[lang]/conta/avaliacao">) {
  const { lang } = await params;
  if (!hasLocale(lang)) notFound();
  const sp = await searchParams;
  const d = await getDictionary(lang);
  const t = d.conta.avaliacao;
  const sep = SEP_DECIMAL[lang];
  const conta = await exigirConta(lang, `/${lang}/conta/avaliacao`);
  let estado: MinhaAvaliacao | null = null;
  let falhou = false;
  let noSite: EstadoSite | null = null;
  if (conta) {
    const [r, s] = await Promise.all([conta.supabase.rpc("minha_avaliacao"), conta.supabase.rpc("minha_avaliacao_site")]);
    estado = lerMinhaAvaliacao(r.data);
    falhou = !!r.error || !estado;
    noSite = lerEstadoSite(s.data);
  }
  const condicoes = d.conta.progresso.condicoes as Record<string, string>;
  const m = estado?.melhoria ?? null;
  const certa = conta && m ? await lerCategoriaCerta(conta.supabase, { userId: conta.user.id }) : () => false;
  const a = estado?.avaliacao ?? null;
  const erro = sp.erro === "estrelas" ? t.erroEstrelas : sp.erro === "guardar" ? t.erroGuardar : null;
  return (
    <div className="mx-auto flex w-full max-w-3xl flex-col gap-5">
      <h1 className="font-titulo text-4xl font-bold">{t.titulo}</h1>
      {!conta ? (
        <p className="text-lg text-texto-2">{d.conta.indisponivel}</p>
      ) : falhou || !estado ? (
        <p role="alert">{t.erro}</p>
      ) : !estado.pode ? (
        <p className="text-lg text-texto-2">{t.aindaNao}</p>
      ) : (
        <>
          <p className="text-texto-2">{t.texto}</p>
          <div aria-live="polite">
            {sp.ok === "1" && <p role="status" className="rounded-cartao border border-linha p-3">{t.obrigado}</p>}
            {erro && <p role="alert" className="rounded-cartao border border-vermelho-dado p-3">{erro}</p>}
          </div>
          {m && (
            <Cartao titulo={t.osTeusNumeros} idTitulo="numeros">
              <p className="text-lg">
                {t.melhoria
                  .replace("{pista}", `${rotuloPista(m.pista, d.conta.sessoes.pistaId, lang)} (${nomeCarroCerto(m.carro, certa(m), lang, m.jogo) ?? m.carro}, ${(condicoes[m.condicao] ?? m.condicao).toLowerCase()})`)
                  .replace("{antes}", tempoVolta(m.antes_ms, sep))
                  .replace("{agora}", tempoVolta(m.agora_ms, sep))
                  .replace("{s}", segundosSemSinal(m.antes_ms - m.agora_ms, sep))}
              </p>
              <p className="text-sm text-texto-3">{t.melhoriaNota}</p>
            </Cartao>
          )}
          {a && noSite && (
            <p className="flex flex-wrap gap-x-3">
              <span>{(t.site as Record<EstadoSite, string>)[noSite]}</span>
              <Link href={`/${lang}/avaliacoes`} className="underline underline-offset-4">{t.verPublicadas}</Link>
            </p>
          )}
          <Cartao titulo={a ? t.mudar : t.avaliar} idTitulo="avaliar">
            <form action={guardarAvaliacao} className="flex flex-col gap-4">
              <input type="hidden" name="lang" value={lang} />
              <fieldset className="flex flex-col gap-2">
                <legend className="font-semibold">{t.estrelas}</legend>
                <div className="flex flex-wrap gap-2">
                  {[1, 2, 3, 4, 5].map((n) => (
                    <label key={n} className="flex min-h-11 items-center gap-2 border border-linha-forte px-3">
                      <input type="radio" name="estrelas" value={n} required defaultChecked={a?.estrelas === n} className="size-5" />
                      {n === 1 ? t.estrelaUm : t.estrelasN.replace("{n}", String(n))}
                    </label>
                  ))}
                </div>
                <p className="text-sm text-texto-3">{t.estrelasAjuda}</p>
              </fieldset>
              <label className="flex flex-col gap-1">
                <span className="font-semibold">{t.frase}</span>
                <textarea name="frase" maxLength={500} rows={3} defaultValue={a?.frase ?? ""}
                  className="border border-linha-forte bg-superficie p-3" />
              </label>
              <label className="flex items-start gap-2">
                <input type="checkbox" name="mostrar" value="1" defaultChecked={a?.mostrar_no_site ?? false} className="mt-1 size-5" />
                <span>{t.mostrar}</span>
              </label>
              <p className="text-sm text-texto-3">{t.regras}</p>
              <button type="submit" className={botao}>{t.enviar}</button>
            </form>
            {!a && (
              <form action={adiarAvaliacao}>
                <input type="hidden" name="lang" value={lang} />
                <button type="submit" className={botao2}>{t.agoraNao}</button>
              </form>
            )}
          </Cartao>
        </>
      )}
    </div>
  );
}
