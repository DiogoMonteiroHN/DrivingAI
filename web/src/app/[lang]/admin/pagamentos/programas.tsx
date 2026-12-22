import { Cartao } from "../../_painel/blocos";
import { credencialPrograma, ensaiarPrograma, guardarPrograma, ligarMoloni } from "./acoes";

// Vendus e Moloni: credenciais (vão para o Vault e nunca voltam a mostrar-se), escolhas da conta
// e ligar. Só um de cada vez. Ferramenta interna: só em português.
export const COOKIE_MOLONI = "lapsmate-moloni";
export type NomePrograma = "vendus" | "moloni";
export type Programa = { programa: NomePrograma; ligado: boolean; iva: "normal" | "isento" | null; opcoes: Record<string, string>; verificado_em: string | null; credenciais: string[] };
export type Listas = Record<string, { id: string; nome: string }[]>;

export const NOME_PROGRAMA: Record<string, string> = { vendus: "Vendus", moloni: "Moloni" };
const CREDENCIAIS: Record<NomePrograma, { campo: string; nome: string; onde: string }[]> = {
  vendus: [{ campo: "api", nome: "Chave da API", onde: "Na tua conta do Vendus; se não a encontrares, pede-a ao apoio deles." }],
  moloni: [
    { campo: "id", nome: "Developer ID", onde: "Na Área de Cliente do Moloni, nos dados de programador." },
    { campo: "segredo", nome: "Client Secret (chave secreta)", onde: "No mesmo sítio." },
  ],
};
const ESCOLHAS: Record<NomePrograma, { campo: string; nome: string; so?: "normal" }[]> = {
  vendus: [{ campo: "caixa", nome: "Caixa (POS) onde se emite" }],
  moloni: [
    { campo: "empresa", nome: "Empresa" }, { campo: "serie", nome: "Série (só aparecem as que não têm acentos nem símbolos)" }, { campo: "imposto", nome: "IVA a 23 % (só no regime normal)", so: "normal" },
    { campo: "unidade", nome: "Unidade do artigo" }, { campo: "prazo", nome: "Prazo de vencimento dos clientes novos" },
  ],
};
const PAGAMENTOS = [{ campo: "pag_multibanco", nome: "Multibanco regista-se como" }, { campo: "pag_mbway", nome: "MB WAY regista-se como" }, { campo: "pag_cartao", nome: "Cartão (Stripe) regista-se como" }];
const quando = new Intl.DateTimeFormat("pt-PT", { dateStyle: "short", timeStyle: "short", timeZone: "Europe/Lisbon" });
const campo = "min-h-11 min-w-0 rounded-lg border border-linha-forte bg-fundo px-3";
const botao = "min-h-11 w-fit cursor-pointer rounded-lg border border-linha-forte px-4 font-semibold";

/** `abertas`: as listas lidas agora do programa que se está a configurar. */
export function Programas({ lang, lista, abertas, volta }: { lang: string; lista: Programa[]; abertas: { programa: NomePrograma; listas: Listas } | null; volta: string }) {
  return (
    <section id="programas" aria-labelledby="programas-titulo" className="flex scroll-mt-8 flex-col gap-3">
      <h2 id="programas-titulo" className="font-titulo text-2xl font-bold">Programa de faturação</h2>
      <p className="text-texto-2">
        Liga o Vendus ou o Moloni para emitires as faturas-recibo a partir daqui, uma a uma. Só um fica ligado de cada vez, e só se a conta
        tiver o NIF dos Dados da empresa. As chaves ficam cifradas e não voltam a aparecer.
      </p>
      <ul className="grid gap-4 lg:grid-cols-2">
        {lista.map((p) => {
          const n = NOME_PROGRAMA[p.programa];
          const listas = abertas?.programa === p.programa ? abertas.listas : null;
          const temChaves = CREDENCIAIS[p.programa].every((c) => p.credenciais.includes(c.campo));
          const temSessao = p.programa === "vendus" || p.credenciais.includes("tokens");
          return (
            <li key={p.programa} className="min-w-0">
              <Cartao>
                <div className="flex flex-col gap-4">
                  <div className="flex flex-wrap items-baseline justify-between gap-2">
                    <h3 className="font-titulo text-xl font-bold">{n}</h3>
                    <span className={`text-sm font-semibold ${p.ligado ? "text-verde" : "text-texto-3"}`}>{p.ligado ? "Ligado" : "Desligado"}</span>
                  </div>
                  {CREDENCIAIS[p.programa].map((c) => (
                    <form key={c.campo} action={credencialPrograma} className="flex flex-col gap-1">
                      <input type="hidden" name="lang" value={lang} />
                      <input type="hidden" name="programa" value={p.programa} />
                      <input type="hidden" name="campo" value={c.campo} />
                      <label htmlFor={`${p.programa}-${c.campo}`} className="font-semibold">
                        {c.nome} <span className="font-normal text-texto-3">({p.credenciais.includes(c.campo) ? "guardada" : "em falta"})</span>
                      </label>
                      <div className="flex flex-wrap gap-2">
                        <input id={`${p.programa}-${c.campo}`} name="valor" type="password" autoComplete="off" required minLength={3} maxLength={200} pattern="[A-Za-z0-9_.\-]+"
                          placeholder={p.credenciais.includes(c.campo) ? "Escrever outra para trocar (desliga)" : ""} className={`${campo} flex-1`} />
                        <button type="submit" className={botao} aria-label={`Guardar ${c.nome} (${n})`}>Guardar</button>
                      </div>
                      <span className="text-sm text-texto-3">{c.onde}{p.credenciais.includes(c.campo) ? " Antes de trocar, resolve as faturas por esclarecer: depois só se tratam à mão." : ""}</span>
                    </form>
                  ))}
                  {p.programa === "moloni" && (
                    <form action={ligarMoloni} className="flex flex-col gap-1 border-t border-linha pt-4">
                      <input type="hidden" name="lang" value={lang} />
                      <p className="font-semibold">Entrar no Moloni <span className="font-normal text-texto-3">({temSessao ? "feito" : "por fazer"})</span></p>
                      <p className="text-sm text-texto-3">Na Área de Cliente do Moloni, o Redirect URI tem de ser este. A ligação acaba se passarem 14 dias sem se usar.</p>
                      <code className="rounded-lg border border-linha bg-fundo p-2 text-xs break-all select-all">{volta}</code>
                      <button type="submit" className={botao} disabled={!temChaves}>{temSessao ? "Entrar outra vez" : "Entrar no Moloni"}</button>
                    </form>
                  )}
                  <div className="flex flex-col gap-2 border-t border-linha pt-4">
                    <p className="font-semibold">Conta {p.verificado_em ? <span className="font-normal text-verde">(verificada {quando.format(new Date(p.verificado_em))})</span> : <span className="font-normal text-texto-3">(por verificar)</span>}</p>
                    {!listas && temChaves && temSessao && (
                      <form method="get" action="#programas">
                        <input type="hidden" name="programa" value={p.programa} />
                        <button type="submit" className={botao}>Verificar a conta e escolher</button>
                      </form>
                    )}
                    {!(temChaves && temSessao) && <p className="text-sm text-texto-3">Guarda primeiro as chaves{p.programa === "moloni" ? " e entra no Moloni" : ""}.</p>}
                    {listas && (
                      <form action={guardarPrograma} className="flex flex-col gap-3">
                        <input type="hidden" name="lang" value={lang} />
                        <input type="hidden" name="programa" value={p.programa} />
                        <fieldset className="flex flex-col">
                          <legend className="font-semibold">Regime de IVA da empresa</legend>
                          {([["normal", "Normal: 23 % incluído no preço"], ["isento", "Isenção do artigo 53.º (M10)"]] as const).map(([v, t]) => (
                            <label key={v} className="flex min-h-11 items-center gap-2"><input type="radio" name="iva" value={v} defaultChecked={p.iva === v} className="size-4" /> {t}</label>
                          ))}
                          <span className="text-sm text-texto-3">Se tiveres dúvidas, pergunta ao contabilista antes de emitir.</span>
                        </fieldset>
                        {[...ESCOLHAS[p.programa], ...PAGAMENTOS].filter((e) => listas[e.campo]).map((e) => (
                          <label key={e.campo} className="flex flex-col gap-1">
                            <span>{e.nome}</span>
                            <select name={e.campo} defaultValue={listas[e.campo].some((x) => x.id === p.opcoes[e.campo]) ? p.opcoes[e.campo] : ""} className={campo}>
                              <option value="">Escolher…</option>
                              {listas[e.campo].map((x) => <option key={x.id} value={x.id}>{x.nome}</option>)}
                            </select>
                          </label>
                        ))}
                        {p.programa === "moloni" && !listas.serie && <p>Escolhe a empresa e guarda: as outras listas aparecem a seguir.</p>}
                        <label className="flex min-h-11 items-center gap-2"><input type="checkbox" name="ligado" value="sim" defaultChecked={p.ligado} className="size-4" /> Ligado (desliga o outro)</label>
                        <button type="submit" className={botao}>Guardar {n}</button>
                      </form>
                    )}
                    {p.verificado_em && p.iva && Object.keys(p.opcoes).length > 3 && (
                      <form action={ensaiarPrograma} className="flex flex-col gap-1">
                        <input type="hidden" name="lang" value={lang} />
                        <input type="hidden" name="programa" value={p.programa} />
                        <button type="submit" className={botao}>Fazer um ensaio</button>
                        <span className="text-sm text-texto-3">
                          {p.programa === "vendus" ? "Cria uma fatura-recibo de 14,90 € no modo de testes do Vendus." : "Cria um rascunho de 14,90 € no Moloni, confere o total e apaga-o. O artigo e a ficha de consumidor final ficam criados."}
                        </span>
                      </form>
                    )}
                  </div>
                </div>
              </Cartao>
            </li>
          );
        })}
      </ul>
    </section>
  );
}
