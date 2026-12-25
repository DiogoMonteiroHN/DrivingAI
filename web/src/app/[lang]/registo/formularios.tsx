"use client";

import { useActionState, useState } from "react";
import { CAMPO_VERSAO, VERSAO_LEGAL } from "@/legal/tipos";
import type { EstadoLink } from "@/lib/link-entrada";
import { CampoTurnstile } from "../turnstile";
import { type EstadoRegisto, pedirRegisto, registar } from "./acoes";

const campoCss = "min-h-11 border border-linha-forte bg-superficie px-3";
const botaoCss = "min-h-11 w-fit bg-botao px-6 font-titulo font-bold uppercase tracking-wider text-white disabled:opacity-60";

type TextosEmail = {
  email: string; enviar: string; enviado: string; erroEmail: string; erroCaptcha: string; muitas: string;
  erro: string; indisponivel: string; verificacao: string;
};

// O número de envios faz o CAPTCHA pedir um token novo depois de cada resposta.
// Com "erroEmail" o token não chegou a ser usado: não é preciso outro.
const comContagem = async (antes: EstadoLink & { n?: number }, dados: FormData) => {
  const r = await pedirRegisto(antes, dados);
  return { ...r, n: (antes.n ?? 0) + (r.estado === "erroEmail" ? 0 : 1) };
};

/** Passo 1: o e-mail (recebe um link para continuar o registo). */
export function FormularioEmail(
  { lang, chaveSite, t, convite = null, seguinte = null }:
  { lang: string; chaveSite: string | null; t: TextosEmail; convite?: string | null; seguinte?: string | null },
) {
  const [estado, acao, aEnviar] = useActionState(comContagem, { estado: "novo" as EstadoLink["estado"], n: 0 });
  const enviado = estado.estado === "enviado";
  const erro = estado.estado === "novo" || enviado ? null : t[estado.estado];
  return (
    <>
      <p role="status" className="text-lg">{enviado ? t.enviado : ""}</p>
      {!enviado && (
        <form action={acao} className="flex max-w-md flex-col gap-3">
          <input type="hidden" name="lang" value={lang} />
          {convite && <input type="hidden" name="convite" value={convite} />}
          {seguinte && <input type="hidden" name="seguinte" value={seguinte} />}
          <label htmlFor="email" className="text-sm text-texto-2">{t.email}</label>
          <input id="email" name="email" type="email" required autoComplete="email" maxLength={254}
            aria-invalid={estado.estado === "erroEmail"} aria-describedby={erro ? "erro-email" : undefined}
            className={campoCss} />
          {chaveSite && <CampoTurnstile chaveSite={chaveSite} versao={estado.n ?? 0} rotulo={t.verificacao} />}
          <p id="erro-email" role="alert" className="text-sm text-vermelho-dado">{erro ?? ""}</p>
          <button type="submit" disabled={aEnviar} className={botaoCss}>{t.enviar}</button>
        </form>
      )}
    </>
  );
}

export type TextosRegisto = {
  perfil: string;
  morada: string;
  campos: Record<
    | "nome" | "apelido" | "data_nascimento" | "nome_publico" | "rua" | "numero" | "complemento"
    | "codigo_postal" | "localidade" | "regiao" | "pais",
    string
  >;
  ajudaNomePublico: string;
  opcional: string;
  escolher: string;
  enviar: string;
  entrar: string;
  /** "Li e aceito os {termos} e a {privacidade}." */
  aceito: string;
  termos: string;
  privacidade: string;
  novoSeparador: string;
  erros: Record<NonNullable<EstadoRegisto["erro"]>, string>;
};

/** Data de nascimento mais recente aceite: quem faz 16 anos hoje. Os 16 são os de
 *  `IDADE_MINIMA` na função `registo` e da restrição `profiles_idade_minima`: mudar juntos. */
function maxNascimento(hoje: string): string {
  return `${String(Number(hoje.slice(0, 4)) - 16).padStart(4, "0")}${hoje.slice(4)}`;
}

/** Passo 2: perfil e morada (obrigatórios para todos). */
export function FormularioRegisto(
  { lang, paises, hoje, t, convite = null, seguinte = null }: {
    lang: string; paises: { code: string; nome: string }[]; hoje: string; t: TextosRegisto; convite?: string | null;
    seguinte?: string | null;
  },
) {
  const [estado, acao, aEnviar] = useActionState<EstadoRegisto, FormData>(registar, {});
  const v = estado.valores ?? {};
  // Muda a cada resposta: os campos voltam a nascer com o que o piloto escreveu.
  const versao = JSON.stringify(estado);
  const c = t.campos;
  const nomeCampo = estado.campo && estado.campo in c ? c[estado.campo as keyof typeof c] : null;
  const erro = estado.erro
    ? estado.erro === "campo" && nomeCampo
      ? `${t.erros.campo} ${nomeCampo}`
      : estado.erro === "morada" && estado.motivo && (lang === "pt" || lang === "br")
      ? `${t.erros.morada} (${estado.motivo})`
      : t.erros[estado.erro]
    : "";
  // No Brasil o servidor exige o estado (região); nos outros países é opcional (#117).
  const [escolhido, setEscolhido] = useState<{ versao: typeof versao; pais: string } | null>(null);
  const pais = escolhido?.versao === versao ? escolhido.pais : (v.pais ?? "");
  const linha = (nome: keyof typeof c, props: React.InputHTMLAttributes<HTMLInputElement> = {}, extra?: string) => {
    const mau = estado.erro === "campo" && estado.campo === nome;
    const desc = [extra ? `ajuda-${nome}` : "", mau ? "erro-registo" : ""].filter(Boolean).join(" ");
    return (
      <label className="flex flex-col gap-1">
        <span className="text-sm text-texto-2">{c[nome]}{props.required === false ? ` (${t.opcional})` : ""}</span>
        <input key={`${nome}-${versao}`} name={nome} className={campoCss} required defaultValue={v[nome] ?? ""} {...props}
          aria-invalid={mau || undefined} autoFocus={mau || undefined} aria-describedby={desc || undefined} />
        {extra && <span id={`ajuda-${nome}`} className="text-sm text-texto-3">{extra}</span>}
      </label>
    );
  };
  return (
    <form action={acao} className="flex max-w-xl flex-col gap-6">
      <input type="hidden" name="lang" value={lang} />
      {convite && <input type="hidden" name="convite" value={convite} />}
      {seguinte && <input type="hidden" name="seguinte" value={seguinte} />}
      {/* Daqui e não do servidor: é a versão que estava em vigor quando esta página se abriu. */}
      <input type="hidden" name={CAMPO_VERSAO} value={VERSAO_LEGAL} />
      <fieldset className="flex flex-col gap-3">
        <legend className="mb-2 font-titulo text-2xl font-bold">{t.perfil}</legend>
        {linha("nome", { maxLength: 80, autoComplete: "given-name" })}
        {linha("apelido", { maxLength: 80, autoComplete: "family-name" })}
        {linha("data_nascimento", { type: "date", min: "1900-01-02", max: maxNascimento(hoje), autoComplete: "bday" })}
        {linha("nome_publico", { minLength: 3, maxLength: 24, pattern: "[A-Za-z0-9_.\\-]{3,24}", autoComplete: "nickname" }, t.ajudaNomePublico)}
      </fieldset>
      <fieldset className="flex flex-col gap-3">
        <legend className="mb-2 font-titulo text-2xl font-bold">{t.morada}</legend>
        <label className="flex flex-col gap-1">
          <span className="text-sm text-texto-2">{c.pais}</span>
          <select key={`pais-${versao}`} name="pais" required defaultValue={v.pais ?? ""} className={campoCss} autoComplete="country"
            onChange={(e) => setEscolhido({ versao, pais: e.target.value })}>
            <option value="" disabled>{t.escolher}</option>
            {paises.map((p) => <option key={p.code} value={p.code}>{p.nome}</option>)}
          </select>
        </label>
        {linha("rua", { maxLength: 160, autoComplete: "address-line1" })}
        {linha("numero", { maxLength: 20, required: false })}
        {linha("complemento", { maxLength: 80, required: false, autoComplete: "address-line2" })}
        {linha("codigo_postal", { maxLength: 12, autoComplete: "postal-code" })}
        {linha("localidade", { maxLength: 80, autoComplete: "address-level2" })}
        {linha("regiao", { maxLength: 80, required: pais === "BR", autoComplete: "address-level1" })}
      </fieldset>
      <label className="flex items-start gap-3">
        <input type="checkbox" name="aceito" value="1" required className="mt-1 size-5 shrink-0"
          aria-invalid={estado.erro === "termos" || undefined} autoFocus={estado.erro === "termos" || undefined}
          aria-describedby={estado.erro === "termos" ? "erro-registo" : undefined} />
        <span>
          {(() => {
            const [antes, resto = ""] = t.aceito.split("{termos}");
            const [meio, depois = ""] = resto.split("{privacidade}");
            const ligacao = (caminho: string, texto: string) => (
              <a className="underline" href={`/${lang}/${caminho}`} target="_blank" rel="noopener noreferrer">
                {texto}<span className="sr-only"> {t.novoSeparador}</span>
              </a>
            );
            return <>{antes}{ligacao("termos", t.termos)}{meio}{ligacao("privacidade", t.privacidade)}{depois}</>;
          })()}
        </span>
      </label>
      <p id="erro-registo" role="alert" className="text-sm text-vermelho-dado">
        {erro}
        {estado.erro === "sessao" && <> <a className="underline" href={`/${lang}/entrar`}>{t.entrar}</a></>}
      </p>
      <button type="submit" disabled={aEnviar} className={botaoCss}>{t.enviar}</button>
    </form>
  );
}
