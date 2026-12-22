import Link from "next/link";
import { HTML_LANG, type Locale } from "@/i18n/config";
import type { Dictionary } from "@/i18n/dictionaries";
import type { PrecoPublico } from "@/lib/precos";
import { Cartao } from "../../_painel/blocos";
import { criarReferencia, verificarReferencia } from "./acoes";
import { AtualizarSozinha } from "./atualizar";

// Multibanco e MB WAY na página do plano: escolher, dados para pagar e pagamentos anteriores.
// Um período de cada vez, sem renovação automática.
type T = Dictionary["conta"]["plano"]["referencia"];
export type Opcao = { metodo: "multibanco" | "mbway"; modo: "teste" | "real"; periodos: string[] };
export type Pagamento = {
  id: string; plano: "pro" | "equipa"; periodo: "mensal" | "anual"; valor_cents: number; metodo: "multibanco" | "mbway"; modo: string; estado: string;
  entidade: string | null; referencia: string | null; expira_em: string | null; criado_em: string; pago_em: string | null; fim: string | null;
  /** Livre resolução: até quando a pode pedir, e quando a pediu. */
  resolucao_ate?: string | null; resolucao_em?: string | null;
};
/** O mesmo para a subscrição com cartão (`minha_resolucao_cartao`). */
export type ResolucaoCartao = { id: string; plano: string; periodo: string | null; contrato_em: string; resolucao_ate: string | null; resolucao_em: string | null };
/** Compra de lugares extra do Equipa: cada uma com o seu prazo de livre resolução. */
export type CompraLugares = { id: string; periodo: string; lugares: number; comprado_em: string; resolucao_ate: string | null; resolucao_em: string | null };

/** As compras de lugares que ainda se podem resolver, ou já resolvidas. */
export function ComprasLugares({ lang, lista, dataHora, t }: { lang: Locale; lista: CompraLugares[]; dataHora: (v: string) => string; t: Dictionary["conta"]["plano"]["referencia"]["resolver"] }) {
  const vivas = lista.filter((c) => c.resolucao_ate || c.resolucao_em);
  if (vivas.length === 0) return null;
  return (
    <ul className="flex flex-col gap-2">
      {vivas.map((c) => (
        <li key={c.id} className="text-sm">
          {t.lugares.replace("{n}", String(c.lugares)).replace("{data}", dataHora(c.comprado_em))}
          {c.resolucao_em ? <span className="block">{t.pedida.replace("{data}", dataHora(c.resolucao_em))}</span> : (
            <Link className="flex min-h-11 w-fit items-center underline" href={`/${lang}/conta/plano/livre-resolucao?id=${c.id}`}>
              {t.botao.replace("{data}", diaLisboa(lang, c.resolucao_ate!))}
            </Link>
          )}
        </li>
      ))}
    </ul>
  );
}

/** Dia em Lisboa: os prazos (e o fim dos planos pagos assim) acabam às 23:59:59 de lá; noutro fuso
 *  aparecia o dia seguinte. */
export const diaLisboa = (lang: Locale, v: string) =>
  new Intl.DateTimeFormat(HTML_LANG[lang], { dateStyle: "long", timeZone: "Europe/Lisbon" }).format(new Date(v));

/** Preço final, 14 dias para desistir e Termos: junto de qualquer botão de pagar. */
export function Direitos({ lang, termos, t }: { lang: string; termos: string; t: T }) {
  const [antes, depois = ""] = t.direitos.split("{termos}");
  return <p className="text-sm text-texto-2">{antes}<Link className="underline" href={`/${lang}/termos`}>{termos}</Link>{depois}</p>;
}

const campo = "min-h-11 rounded-lg border border-linha-forte bg-fundo px-3";
const botao = "min-h-11 w-fit cursor-pointer rounded-lg border border-linha-forte px-4 font-semibold";

/** Formulários para pagar um plano sem cartão (um por método). Nada, se não houver métodos ou preço. */
export function PagarSemCartao({ lang, plano, opcoes, precos, euros, termos, t }: {
  lang: string; plano: "pro" | "equipa"; opcoes: Opcao[]; precos: PrecoPublico[]; euros: (c: number) => string; termos: string; t: T;
}) {
  const formas = opcoes.map((o) => ({ ...o, precos: precos.filter((p) => p.plano === plano && o.periodos.includes(p.periodo)) })).filter((o) => o.precos.length > 0);
  if (formas.length === 0) return null;
  return (
    <div className="flex flex-col gap-3 border-t border-linha pt-4">
      <h3 className="font-titulo text-xl font-bold">{t.titulo}</h3>
      <p className="text-sm text-texto-2">{t.texto}</p>
      {formas.some((f) => f.modo === "teste") && <p className="text-sm font-semibold text-cobre">{t.teste}</p>}
      <div className="grid gap-4 sm:grid-cols-2">
        {formas.map((f) => {
          const base = `${plano}-${f.metodo}`;
          return (
            <form key={f.metodo} action={criarReferencia} className="flex flex-col gap-3 rounded-lg border border-linha p-4">
              <input type="hidden" name="lang" value={lang} />
              <input type="hidden" name="plano" value={plano} />
              <input type="hidden" name="metodo" value={f.metodo} />
              <h4 className="font-semibold">{f.metodo === "mbway" ? t.mbway : t.multibanco}</h4>
              <fieldset className="flex flex-col">
                <legend className="sr-only">{t.periodo}</legend>
                {[...f.precos].sort((a) => (a.periodo === "mensal" ? -1 : 1)).map((p, i) => (
                  <label key={p.periodo} className="flex min-h-11 items-center gap-2">
                    <input type="radio" name="periodo" value={p.periodo} defaultChecked={i === 0} required className="size-4" />
                    <span className="tabular-nums">{(p.periodo === "mensal" ? t.mensal : t.anual).replace("{valor}", euros(p.valor_cents))}</span>
                  </label>
                ))}
              </fieldset>
              {f.metodo === "mbway" && (
                <div className="flex flex-col gap-1">
                  <label htmlFor={`${base}-tel`}>{t.telemovel}</label>
                  <input id={`${base}-tel`} name="telemovel" type="tel" inputMode="tel" autoComplete="tel-national" required maxLength={20}
                    aria-describedby={`${base}-ajuda`} className={campo} />
                  <span id={`${base}-ajuda`} className="text-sm text-texto-3">{t.telemovelAjuda}</span>
                </div>
              )}
              <button type="submit" className={`${botao} mt-auto`}>{f.metodo === "mbway" ? t.pagarMbway : t.pagarMultibanco}</button>
            </form>
          );
        })}
      </div>
      <Direitos lang={lang} termos={termos} t={t} />
    </div>
  );
}

/** O pagamento à espera (dados para pagar e "Já paguei") e os anteriores. */
export function PagamentosFeitos({ lang, lista, nomes, euros, data, dia, dataHora, agora, t }: {
  lang: string; lista: Pagamento[]; nomes: Record<string, string>; euros: (c: number) => string; data: (v: string) => string; dia: (v: string) => string; dataHora: (v: string) => string; agora: number; t: T;
}) {
  const aberto = lista.find((p) => p.estado === "pendente"
    // Um MB WAY já fora do tempo de aceitar não diz "aceita na app": passa para baixo.
    && (p.metodo === "multibanco" || !p.expira_em || Date.parse(p.expira_em) + 60_000 > agora));
  const outros = lista.filter((p) => p !== aberto && p.estado !== "criar");
  const estados = t.estados as Record<string, string>;
  const periodo = (p: Pagamento) => (p.periodo === "mensal" ? t.mensal : t.anual).replace("{valor}", euros(p.valor_cents));
  return (
    <>
      {aberto && (
        <Cartao titulo={t.pendente} idTitulo="pagamento-pendente">
          <AtualizarSozinha id={aberto.id} />
          <p>{nomes[aberto.plano]} · {periodo(aberto)}</p>
          {aberto.metodo === "multibanco" && aberto.referencia ? (
            <>
              <dl className="grid w-fit grid-cols-[auto_auto] gap-x-6 gap-y-1">
                <dt className="text-texto-2">{t.entidade}</dt><dd className="font-titulo text-2xl font-bold tabular-nums">{aberto.entidade}</dd>
                <dt className="text-texto-2">{t.referencia}</dt>
                <dd className="font-titulo text-2xl font-bold tabular-nums">{aberto.referencia.replace(/(\d{3})(?=\d)/g, "$1\u00a0")}</dd>
                <dt className="text-texto-2">{t.valor}</dt><dd className="font-titulo text-2xl font-bold tabular-nums">{euros(aberto.valor_cents)}</dd>
              </dl>
              {aberto.expira_em && <p>{t.paga.replace("{data}", dataHora(aberto.expira_em))}</p>}
            </>
          ) : <p>{t.aceita}</p>}
          <p className="text-sm text-texto-2">{t.depois}</p>
          <form action={verificarReferencia}>
            <input type="hidden" name="lang" value={lang} />
            <input type="hidden" name="id" value={aberto.id} />
            <button type="submit" className="min-h-11 cursor-pointer rounded-lg bg-botao px-4 text-white">{t.verificar}</button>
          </form>
        </Cartao>
      )}
      {outros.length > 0 && (
        <Cartao titulo={t.historico} idTitulo="pagamentos-anteriores">
          <ul className="flex flex-col gap-2">
            {outros.map((p) => (
              <li key={p.id} className="border-b border-linha pb-2">
                <p>{nomes[p.plano]} · {periodo(p)} · {p.metodo === "mbway" ? t.mbway : t.multibanco}</p>
                {/* Ainda pode aparecer pago (a referência antiga continua a poder ser paga). */}
                {["substituido", "expirado", "incerto", "pendente"].includes(p.estado) && agora - Date.parse(p.criado_em) < 10 * 86_400_000 && (
                  <form action={verificarReferencia} className="float-right">
                    <input type="hidden" name="lang" value={lang} />
                    <input type="hidden" name="id" value={p.id} />
                    <button type="submit" className={botao}>{t.verificar}</button>
                  </form>
                )}
                <p className="text-sm text-texto-2">{data(p.criado_em)} · {(estados[p.estado] ?? p.estado).replace("{data}", p.fim ? dia(p.fim) : "")}</p>
                {p.resolucao_em ? <p className="text-sm">{t.resolver.pedida.replace("{data}", dataHora(p.resolucao_em))}</p> : p.resolucao_ate && (
                  <Link className="inline-flex min-h-11 items-center underline" href={`/${lang}/conta/plano/livre-resolucao?id=${p.id}`}>
                    {t.resolver.botao.replace("{data}", dia(p.resolucao_ate))}
                  </Link>
                )}
              </li>
            ))}
          </ul>
        </Cartao>
      )}
    </>
  );
}
