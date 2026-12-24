"use client";

import { useActionState } from "react";
import { nomeParametro, PARA, type ResultadoSetupIa, valorSetup } from "@/lib/setup-ia";
import { type EstadoSetupIa, pedirSetupIa } from "./setup-ia-acoes";

type Textos = {
  texto: string; pedir: string; pedirOutra: string; aPensar: string; resumo: string; alteracoes: string;
  semAlteracoes: string; semValores: string; semSetupNoJogo: string; rejeitadas: string; rejeitada1: string; pedidaEm: string; pronto: string; avisos: string; regras: string; doSetup: string;
  aviso: string; provisorio: string; para: string; escolher: string; pedidoPara: string;
  sessoes: Record<string, string>;
  codigos: Record<string, string>;
  erros: Record<string, string>;
};

const botao = "min-h-11 w-fit cursor-pointer rounded-lg bg-botao px-4 text-white disabled:cursor-wait disabled:opacity-60";

/** Sugestões de setup do engenheiro (IA) para esta sessão; a última fica guardada. */
export function SetupIa({ lang, sessao, inicial, criada, semPlano, aberto, semSetupNoJogo = false, t, nomes, sep }: {
  lang: string; sessao: string; inicial: ResultadoSetupIa | null; semPlano: boolean; t: Textos;
  /** `false` = "em breve" (`SETUP_IA_ABERTO`): diz que está em preparação, sem botão. */
  aberto: boolean;
  /** O jogo não publica o setup (LMU, 5.3): nunca há valores; diz-se isso em vez de "ainda". */
  semSetupNoJogo?: boolean;
  /** Quando foi pedida a sugestão guardada (já formatado), ou null. */
  criada: string | null;
  nomes: Record<string, string>; sep: string;
}) {
  const [estado, acao, aEnviar] = useActionState<EstadoSetupIa, FormData>(pedirSetupIa, { resultado: inicial });
  const r = estado.resultado;

  if (!r && (semPlano || !aberto)) {
    return (
      <div className="flex flex-col gap-3">
        <p className="text-texto-2">{t.texto}</p>
        <p className="border-l-4 border-cobre p-3">{t.erros.plano}</p>
      </div>
    );
  }

  return (
    <div className="flex flex-col gap-4">
      {!r && <p className="text-texto-2">{t.texto}</p>}
      {r && estado.resultado === inicial && criada && <p className="text-sm text-texto-3">{t.pedidaEm.replace("{d}", criada)}</p>}
      {r && <Resultado r={r} t={t} nomes={nomes} sep={sep} semSetupNoJogo={semSetupNoJogo} />}
      {aberto && <form action={acao} className="flex flex-col gap-3">
        <input type="hidden" name="lang" value={lang} />
        <input type="hidden" name="sessao" value={sessao} />
        <label htmlFor="setup-ia-para" className="font-semibold">{t.para}</label>
        <select
          id="setup-ia-para"
          name="para"
          required
          defaultValue=""
          aria-describedby={estado.erro ? "setup-ia-erro" : undefined}
          className="min-h-11 w-fit rounded-lg border border-linha-forte bg-fundo px-3"
        >
          <option value="" disabled>{t.escolher}</option>
          {PARA.map((p) => <option key={p} value={p}>{t.sessoes[p] ?? p}</option>)}
        </select>
        {estado.erro && (
          <p id="setup-ia-erro" role="alert" className="border-l-4 border-vermelho-dado p-3">{t.erros[estado.erro] ?? t.erros.falhou}</p>
        )}
        <button type="submit" disabled={aEnviar} className={botao}>{r ? t.pedirOutra : t.pedir}</button>
        <p role="status" className="text-texto-2">
          {aEnviar ? t.aPensar : estado.resultado && estado.resultado !== inicial && !estado.erro ? t.pronto : ""}
        </p>
      </form>}
      <p className="text-sm text-texto-3">{t.aviso}</p>
    </div>
  );
}

function Resultado({ r, t, nomes, sep, semSetupNoJogo }: {
  r: ResultadoSetupIa; t: Textos; nomes: Record<string, string>; sep: string; semSetupNoJogo: boolean;
}) {
  if (r.sugeriveis === 0) {
    return (
      <div className="flex flex-col gap-3">
        <p className="border-l-4 border-cobre p-3">{semSetupNoJogo ? t.semSetupNoJogo : t.semValores}</p>
        <Regras r={r} t={t} />
      </div>
    );
  }
  return (
    <div className="flex flex-col gap-3">
      {r.para && <p className="text-sm text-texto-3">{t.pedidoPara.replace("{s}", t.sessoes[r.para] ?? r.para)}</p>}
      {r.resumo && (
        <div>
          <h3 className="font-titulo text-xl font-bold">{t.resumo}</h3>
          <p className="max-w-prose">{r.resumo}</p>
        </div>
      )}
      <div>
        <h3 className="font-titulo text-xl font-bold">{t.alteracoes}</h3>
        {r.voltaDoSetup !== null && <p className="text-sm text-texto-3">{t.doSetup.replace("{n}", String(r.voltaDoSetup))}</p>}
        {r.aceites.length === 0 ? (
          <p>{t.semAlteracoes}</p>
        ) : (
          <ul className="flex flex-col gap-2">
            {r.aceites.map((a) => (
              <li key={a.parametro} className="rounded-lg border border-linha p-3">
                <p className="font-semibold">
                  {nomeParametro(a.parametro, nomes)}:{" "}
                  <span className="font-titulo tabular-nums">
                    {valorSetup(a.de, sep)} → {valorSetup(a.para, sep)}
                  </span>
                </p>
                {a.motivo && <p className="text-texto-2">{a.motivo}</p>}
              </li>
            ))}
          </ul>
        )}
        {r.rejeitadas > 0 && (
          <p className="text-sm text-texto-3">{r.rejeitadas === 1 ? t.rejeitada1 : t.rejeitadas.replace("{n}", String(r.rejeitadas))}</p>
        )}
        <p className="text-sm text-texto-3">{t.provisorio}</p>
      </div>
      {r.avisos.length > 0 && (
        <div>
          <h3 className="font-titulo text-xl font-bold">{t.avisos}</h3>
          <ul className="list-disc pl-5">
            {r.avisos.map((a, i) => <li key={i}>{a}</li>)}
          </ul>
        </div>
      )}
      <Regras r={r} t={t} />
    </div>
  );
}

/** Os avisos das regras (parc fermé, regras por confirmar…), pelo código. */
function Regras({ r, t }: { r: ResultadoSetupIa; t: Textos }) {
  const codigos = r.avisosRegras.filter((c) => Object.hasOwn(t.codigos, c));
  if (codigos.length === 0) return null;
  return (
    <div>
      <h3 className="font-titulo text-xl font-bold">{t.regras}</h3>
      <ul className="list-disc pl-5">
        {codigos.map((c) => <li key={c}>{t.codigos[c]}</li>)}
      </ul>
    </div>
  );
}
