import Link from "next/link";
import { CONDICOES, TIPOS } from "@/lib/biblioteca";
import { type Sep, tempoVolta } from "@/lib/tempos";
import { partilharSetup } from "../../../biblioteca/acoes";
import { BotaoEnviar } from "./botao-enviar";

// "Partilhar este setup" (passo 2.8): o setup com que a volta foi feita (vem do jogo, com a
// volta) vai para a biblioteca, com o nome público do piloto e o tempo dessa volta.

type Textos = {
  titulo: string; intro: string; volta: string; condicao: string; tipo: string; escolher: string;
  botao: string; erro: string; erroRegras: string; jaPartilhado: string; ver: string; privacidade: string;
  temperatura: string; temperaturaAjuda: string; temperaturaSessao: string; erroLimite: string;
};

export type VoltaComSetup = {
  numero: number; tempo_ms: number; partilhado: string | null;
  /** Os valores do setup (só o dono os lê), para o ficheiro .json; não vai para este cartão. */
  setup?: unknown;
};

const botao = "min-h-11 w-fit bg-botao px-6 font-titulo font-bold uppercase tracking-wider text-white disabled:opacity-60";
const campo = "min-h-11 border border-linha-forte bg-superficie px-3";

export function PartilharSetup({
  lang, sessao, voltas, melhor, condicao, tipo, temperatura, erro, t, condicoes, tipos, sep,
}: {
  lang: string; sessao: string; voltas: VoltaComSetup[]; melhor: number | null;
  condicao: string | null; tipo: string | null;
  /** A temperatura da pista que a sessão tem (vale essa); null: o piloto pode indicá-la. */
  temperatura: number | null;
  erro: null | "partilhar" | "regras" | "limite"; t: Textos;
  condicoes: Record<string, string>; tipos: Record<string, string>; sep: Sep;
}) {
  if (voltas.length === 0) return null;
  const porPartilhar = voltas.filter((v) => !v.partilhado);
  const jaFeitos = voltas.filter((v) => v.partilhado);
  const escolhida = porPartilhar.find((v) => v.numero === melhor) ?? porPartilhar[0];
  return (
    <section id="partilhar" aria-labelledby="partilhar-titulo" className="flex flex-col gap-3 rounded-cartao border border-linha bg-superficie p-5 shadow-cartao">
      <h2 id="partilhar-titulo" className="font-titulo text-2xl font-bold">{t.titulo}</h2>
      <p className="text-texto-2">{t.intro}</p>
      {erro && <p role="alert" className="text-vermelho-dado">{erro === "regras" ? t.erroRegras : erro === "limite" ? t.erroLimite : t.erro}</p>}
      {escolhida && (
        <form action={partilharSetup} className="flex flex-col gap-3">
          <input type="hidden" name="lang" value={lang} />
          <input type="hidden" name="sessao" value={sessao} />
          <div className="flex flex-wrap gap-4">
            <label className="flex flex-col gap-1">
              {t.volta}
              <select name="volta" defaultValue={escolhida.numero} className={campo}>
                {porPartilhar.map((v) => (
                  <option key={v.numero} value={v.numero}>{v.numero} · {tempoVolta(v.tempo_ms, sep)}</option>
                ))}
              </select>
            </label>
            <label className="flex flex-col gap-1">
              {t.condicao}
              <select name="condicao" defaultValue={condicao ?? ""} required className={campo}>
                {!condicao && <option value="" disabled>{t.escolher}</option>}
                {CONDICOES.map((c) => <option key={c} value={c}>{condicoes[c] ?? c}</option>)}
              </select>
            </label>
            <label className="flex flex-col gap-1">
              {t.tipo}
              <select name="tipo" defaultValue={tipo ?? ""} required className={campo}>
                {!tipo && <option value="" disabled>{t.escolher}</option>}
                {TIPOS.map((x) => <option key={x} value={x}>{tipos[x] ?? x}</option>)}
              </select>
            </label>
          </div>
          {temperatura !== null ? (
            <p className="text-texto-2">{t.temperaturaSessao.replace("{t}", String(temperatura))}</p>
          ) : (
            <label className="flex w-fit flex-col gap-1">
              {t.temperatura}
              <input type="number" name="temperatura" min={-10} max={70} step={1} inputMode="numeric"
                aria-describedby="partilhar-temp-ajuda" className={`${campo} w-32`} />
              <span id="partilhar-temp-ajuda" className="text-sm text-texto-3">{t.temperaturaAjuda}</span>
            </label>
          )}
          <p className="text-sm text-texto-3">{t.privacidade}</p>
          <BotaoEnviar className={botao}>{t.botao}</BotaoEnviar>
        </form>
      )}
      {jaFeitos.length > 0 && (
        <ul className="flex flex-col gap-1">
          {jaFeitos.map((v) => (
            <li key={v.numero}>
              {t.jaPartilhado.replace("{n}", String(v.numero))}{" "}
              <Link href={`/${lang}/biblioteca/${v.partilhado}`} className="underline">{t.ver}</Link>
            </li>
          ))}
        </ul>
      )}
    </section>
  );
}
