import { notFound } from "next/navigation";
import { hasLocale, HTML_LANG, FUSO } from "@/i18n/config";
import { getDictionary } from "@/i18n/dictionaries";
import { exigirConta } from "@/lib/conta";
import { AREAS_FEEDBACK, JOGOS_BETA, NOME_JOGO_BETA, type EstadoBeta, type JogoBeta } from "@/lib/beta";
import { Cartao } from "../../_painel/blocos";
import { enviarFeedback, inscreverBeta, sairBeta } from "./acoes";

// Beta fechada (passo 4.7): inscrição com consentimento, estado da inscrição, feedback para
// quem foi aceite. Quem decide é o Super Admin; o acesso às funções pagas vem da base de
// dados (tem_plano_pago), nunca desta página.
type Minha = { estado: EstadoBeta; jogos: JogoBeta[]; motivo: string; acesso_ate: string | null; criado_em: string };

const ERROS = new Set(["geral", "inscricao", "confirmar", "feedback", "fora", "muitos"]);
const OKS = new Set(["inscrito", "saiu", "feedback", "convite"]);

export default async function Beta({ params, searchParams }: PageProps<"/[lang]/conta/beta">) {
  const { lang } = await params;
  if (!hasLocale(lang)) notFound();
  const d = await getDictionary(lang);
  const t = d.conta.beta;
  const q = await searchParams;
  const conta = await exigirConta(lang, `/${lang}/conta/beta`);
  let minha: Minha | null = null;
  let falhou = false;
  if (conta) {
    const { data, error } = await conta.supabase.rpc("minha_beta");
    falhou = !!error;
    minha = Array.isArray(data) && data.length === 1 ? (data[0] as Minha) : null;
  }
  const erro = typeof q.erro === "string" && ERROS.has(q.erro) ? (t.erros as Record<string, string>)[q.erro] : null;
  const ok = typeof q.ok === "string" && OKS.has(q.ok) ? (t.oks as Record<string, string>)[q.ok] : null;
  const data = (v: string) => new Intl.DateTimeFormat(HTML_LANG[lang], { dateStyle: "long", timeZone: FUSO[lang] }).format(new Date(v));
  // O acesso acaba às 00:00 UTC do dia a seguir ao escolhido pelo Super Admin: mostra-se esse dia.
  const ultimoDia = (v: string) => new Intl.DateTimeFormat(HTML_LANG[lang], { dateStyle: "long", timeZone: "UTC" }).format(new Date(new Date(v).getTime() - 1));
  const ativo = minha?.estado === "ativo" && minha.acesso_ate !== null && new Date(minha.acesso_ate) > new Date();
  const botao = "min-h-11 w-fit cursor-pointer rounded-lg bg-botao px-4 text-white";
  const estados = t.estados as Record<string, string>;
  const areas = t.areas as Record<string, string>;
  return (
    <div className="mx-auto flex w-full max-w-3xl flex-col gap-5">
      <h1 className="font-titulo text-4xl font-bold">{t.titulo}</h1>
      {!conta ? (
        <p className="text-lg text-texto-2">{d.conta.indisponivel}</p>
      ) : falhou ? (
        <p role="alert">{t.erros.geral}</p>
      ) : (
        <>
          <p className="text-texto-2">{t.intro}</p>
          {ok && <p role="status" className="text-verde">{ok}</p>}
          {erro && <p role="alert" className="text-vermelho-dado">{erro}</p>}
          {!minha ? (
            <Cartao titulo={t.inscrever} idTitulo="inscrever">
              <form action={inscreverBeta} className="flex flex-col gap-4">
                <input type="hidden" name="lang" value={lang} />
                <fieldset className="flex flex-col gap-1">
                  <legend className="mb-1 font-semibold">{t.jogos}</legend>
                  {JOGOS_BETA.map((j) => (
                    <label key={j} className="flex min-h-11 items-center gap-3">
                      <input type="checkbox" name="jogo" value={j} className="size-5" />
                      <span>{NOME_JOGO_BETA[j]}</span>
                    </label>
                  ))}
                </fieldset>
                <label className="flex flex-col gap-1">
                  <span className="font-semibold">{t.motivo}</span>
                  <textarea name="motivo" maxLength={500} rows={3} className="rounded-lg border border-linha-forte bg-fundo p-2" />
                  <span className="text-sm text-texto-3">{t.motivoAjuda}</span>
                </label>
                <label className="flex min-h-11 items-start gap-3">
                  <input type="checkbox" name="consinto" value="1" required className="mt-1 size-5" />
                  <span>{t.consentimento}</span>
                </label>
                <button type="submit" className={botao}>{t.enviarInscricao}</button>
              </form>
            </Cartao>
          ) : (
            <Cartao titulo={t.aMinha} idTitulo="minha">
              <p>
                <strong>{estados[ativo || minha.estado !== "ativo" ? minha.estado : "terminado"]}</strong>
                {ativo && minha.acesso_ate ? ` · ${t.ate.replace("{data}", ultimoDia(minha.acesso_ate))}` : ""}
              </p>
              <p className="text-texto-2">{(t.explica as Record<string, string>)[ativo || minha.estado !== "ativo" ? minha.estado : "terminado"]}</p>
              <p className="text-sm text-texto-3">
                {t.inscritoEm.replace("{data}", data(minha.criado_em))} · {minha.jogos.map((j) => NOME_JOGO_BETA[j] ?? j).join(", ")}
              </p>
              <form action={sairBeta} className="flex flex-col gap-2 border-t border-linha pt-3">
                <input type="hidden" name="lang" value={lang} />
                <label className="flex min-h-11 items-center gap-3">
                  <input type="checkbox" name="confirmo" value="1" required className="size-5" />
                  <span>{t.sairConfirmo}</span>
                </label>
                <button type="submit" className="min-h-11 w-fit cursor-pointer rounded-lg border border-linha-forte px-4">{t.sair}</button>
              </form>
            </Cartao>
          )}
          {ativo && (
            <Cartao titulo={t.feedback} idTitulo="feedback">
              <p className="text-texto-2">{t.feedbackIntro}</p>
              <form action={enviarFeedback} className="flex flex-col gap-4">
                <input type="hidden" name="lang" value={lang} />
                <label className="flex flex-col gap-1">
                  <span className="font-semibold">{t.area}</span>
                  <select name="area" required defaultValue="" className="min-h-11 rounded-lg border border-linha-forte bg-fundo px-2">
                    <option value="" disabled>{t.escolher}</option>
                    {AREAS_FEEDBACK.map((a) => <option key={a} value={a}>{areas[a]}</option>)}
                  </select>
                </label>
                <label className="flex flex-col gap-1">
                  <span className="font-semibold">{t.texto}</span>
                  <textarea name="texto" required maxLength={2000} rows={5} className="rounded-lg border border-linha-forte bg-fundo p-2" />
                  <span className="text-sm text-texto-3">{t.textoAjuda}</span>
                </label>
                <button type="submit" className={botao}>{t.enviarFeedback}</button>
              </form>
            </Cartao>
          )}
        </>
      )}
    </div>
  );
}
