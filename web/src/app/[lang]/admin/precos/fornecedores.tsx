import { Cartao } from "../../_painel/blocos";
import { ativarAviso, chaveFornecedor, ligarFornecedor, referenciaAdmin, terminarPlano } from "./acoes";

// ifthenpay e Eupago: chaves (vão para o Vault e nunca voltam a mostrar-se), modo, ligar/desligar
// e períodos. Em baixo, os pagamentos por referência mais recentes.
export type Fornecedor = { fornecedor: "ifthenpay" | "eupago"; modo: "teste" | "real"; ligado: boolean; periodos: string[]; aviso_em: string | null; chaves: string[]; ronda_em: string | null };
export type PagamentoRef = {
  id: string; nome_publico: string | null; plano: string; periodo: string; valor_cents: number; metodo: string; fornecedor: string;
  modo: string; estado: string; criado_em: string; pago_em: string | null; fim: string | null;
};

const CHAVES: Record<Fornecedor["fornecedor"], { campo: string; modo: "teste" | "real"; id: string; nome: string; onde: string }[]> = {
  ifthenpay: [
    { campo: "backoffice", modo: "real", id: "backoffice", nome: "Chave de backoffice", onde: "Veio com o contrato. Serve para ativar o aviso de pagamento." },
    { campo: "multibanco", modo: "real", id: "multibanco", nome: "MB KEY (Multibanco)", onde: "Do tipo AAA-000000, dada pelo ifthenpay." },
    { campo: "mbway", modo: "real", id: "mbway", nome: "MBWAY KEY (MB WAY)", onde: "Do tipo AAA-000000, dada pelo ifthenpay." },
  ],
  eupago: [
    { campo: "api", modo: "teste", id: "api_teste", nome: "API Key da sandbox", onde: "Backoffice da sandbox do Eupago → Canais → Listagem de canais." },
    { campo: "api", modo: "real", id: "api_real", nome: "API Key de produção", onde: "Backoffice do Eupago → Canais → Listagem de canais." },
  ],
};
const NOME = { ifthenpay: "ifthenpay", eupago: "Eupago" };
const ESTADO: Record<string, string> = {
  criar: "A criar", pendente: "À espera", pago: "Pago", pago_sem_efeito: "Pago sem efeito (ver Pagamentos)", expirado: "Expirou",
  recusado: "Recusado", erro: "Não ficou feito", substituido: "Trocado por outro", incerto: "Sem resposta (pode ter seguido para o telemóvel)",
};
const euros = (c: number) => new Intl.NumberFormat("pt-PT", { style: "currency", currency: "EUR" }).format(c / 100);
const quando = new Intl.DateTimeFormat("pt-PT", { dateStyle: "short", timeStyle: "short", timeZone: "Europe/Lisbon" });
const campo = "min-h-11 rounded-lg border border-linha-forte bg-fundo px-3";
const botao = "min-h-11 w-fit cursor-pointer rounded-lg border border-linha-forte px-4 font-semibold";

export function Fornecedores({ lang, lista, enderecoAviso, trocar }: { lang: string; lista: Fornecedor[]; enderecoAviso: string | null; trocar: string | null }) {
  return (
    <section id="fornecedores" aria-labelledby="fornecedores-titulo" className="flex scroll-mt-8 flex-col gap-3">
      <h2 id="fornecedores-titulo" className="font-titulo text-2xl font-bold">ifthenpay e Eupago</h2>
      <p className="text-texto-2">
        Multibanco e MB WAY. Cada pagamento dá um período (1 mês ou 1 ano) e não renova sozinho: o piloto é avisado 5 dias antes
        e o plano acaba na data. As chaves ficam cifradas e não voltam a aparecer. Depois de ligar, escolhe em baixo os países de cada um.
      </p>
      <p className="text-sm text-texto-3">
        Verificação automática dos pagamentos por fechar: {lista[0]?.ronda_em ? `última às ${quando.format(new Date(lista[0].ronda_em))}` : "começa uns minutos depois de ligares um fornecedor"}.
      </p>
      <ul className="grid gap-4 lg:grid-cols-2">
        {lista.map((f) => {
          const n = NOME[f.fornecedor];
          return (
            <li key={f.fornecedor} className="min-w-0">
              <Cartao>
                <div className="flex flex-col gap-4">
                  <div className="flex flex-wrap items-baseline justify-between gap-2">
                    <h3 className="font-titulo text-xl font-bold">{n}</h3>
                    <span className={`text-sm font-semibold ${f.ligado ? "text-verde" : "text-texto-3"}`}>
                      {f.ligado ? (f.modo === "real" ? "Ligado, a cobrar a sério" : "Ligado, em teste") : "Desligado"}
                    </span>
                  </div>
                  {CHAVES[f.fornecedor].map((c) => (
                    <form key={c.id} action={chaveFornecedor} className="flex flex-col gap-1">
                      <input type="hidden" name="lang" value={lang} />
                      <input type="hidden" name="fornecedor" value={f.fornecedor} />
                      <input type="hidden" name="campo" value={c.campo} />
                      <input type="hidden" name="modo" value={c.modo} />
                      <label htmlFor={`${f.fornecedor}-${c.id}`} className="font-semibold">
                        {c.nome} <span className="font-normal text-texto-3">({f.chaves.includes(c.id) ? "guardada" : "em falta"})</span>
                      </label>
                      <div className="flex flex-wrap gap-2">
                        <input id={`${f.fornecedor}-${c.id}`} name="chave" type="password" autoComplete="off" required minLength={6} maxLength={60}
                          pattern="[A-Za-z0-9\-]+" placeholder={f.chaves.includes(c.id) ? "Escrever outra para trocar" : ""} className={`${campo} min-w-0 flex-1`} />
                        <button type="submit" className={botao} aria-label={`Guardar ${c.nome} (${n})`}>Guardar</button>
                      </div>
                      <span className="text-sm text-texto-3">{c.onde}</span>
                      {trocar === `${f.fornecedor}-${c.id}` && (
                        <label className="flex items-start gap-2 text-sm">
                          <input type="checkbox" name="forcar" value="sim" className="mt-1 size-4" />
                          <span>Trocar mesmo com pedidos por fechar: esses deixam de se poder confirmar sozinhos.</span>
                        </label>
                      )}
                    </form>
                  ))}
                  {f.fornecedor === "ifthenpay" ? (
                    <form action={ativarAviso} className="flex flex-col gap-1 border-t border-linha pt-4">
                      <input type="hidden" name="lang" value={lang} />
                      <p className="font-semibold">Aviso de pagamento {f.aviso_em ? <span className="font-normal text-verde">(ativado {quando.format(new Date(f.aviso_em))})</span> : <span className="font-normal text-texto-3">(por ativar)</span>}</p>
                      <p className="text-sm text-texto-3">Diz ao ifthenpay para nos avisar quando alguém paga. Precisa da chave de backoffice. Repete-se se trocares uma chave.</p>
                      <button type="submit" className={botao} disabled={!f.chaves.includes("backoffice")}>Ativar o aviso</button>
                    </form>
                  ) : (
                    <div className="flex flex-col gap-1 border-t border-linha pt-4">
                      <p className="font-semibold">Aviso de pagamento</p>
                      <p className="text-sm text-texto-3">
                        No backoffice do Eupago, em Canais → Listagem de canais → editar o canal, cria um webhook 2.0 com este endereço, sem cifra
                        (encrypt desligado), para os estados pago e reembolsado. Faz o mesmo na sandbox para testar.
                      </p>
                      {enderecoAviso && <code className="rounded-lg border border-linha bg-fundo p-2 text-xs break-all select-all">{enderecoAviso}</code>}
                    </div>
                  )}
                  <form action={ligarFornecedor} className="flex flex-col gap-3 border-t border-linha pt-4">
                    <input type="hidden" name="lang" value={lang} />
                    <input type="hidden" name="fornecedor" value={f.fornecedor} />
                    <label className="flex flex-col gap-1">
                      <span className="font-semibold">Modo</span>
                      <select name="modo" defaultValue={f.modo} className={campo}>
                        <option value="teste">Teste (só os Super Admins veem; não cobra)</option>
                        <option value="real">Real (cobra a sério, a todos)</option>
                      </select>
                    </label>
                    <fieldset className="flex flex-wrap gap-x-6">
                      <legend className="font-semibold">Períodos que se podem pagar assim</legend>
                      {["mensal", "anual"].map((p) => (
                        <label key={p} className="flex min-h-11 items-center gap-2">
                          <input type="checkbox" name={`p_${p}`} value="sim" defaultChecked={f.periodos.includes(p)} className="size-4" />
                          {p === "mensal" ? "1 mês" : "1 ano"}
                        </label>
                      ))}
                    </fieldset>
                    <label className="flex min-h-11 items-center gap-2">
                      <input type="checkbox" name="ligado" value="sim" defaultChecked={f.ligado} className="size-4" /> Ligado
                    </label>
                    <label className="flex items-start gap-2 text-sm">
                      <input type="checkbox" name="confirmo" value="sim" className="mt-1 size-4" />
                      <span>Só para o modo real: confirmo que passa a cobrar dinheiro a sério e que estão tratados a faturação certificada (AT) e os dados para a fatura, e os Termos e a Privacidade (planos pagos, 14 dias de livre resolução, {n}). O {n} não emite as nossas faturas.</span>
                    </label>
                    <button type="submit" className={botao}>Guardar {n}</button>
                  </form>
                  {f.fornecedor === "ifthenpay" && (
                    <p className="text-sm text-texto-3">Em teste, o ifthenpay só tem Multibanco (o MB WAY deles não tem ambiente de testes) e o pagamento simula-se na lista em baixo.</p>
                  )}
                </div>
              </Cartao>
            </li>
          );
        })}
      </ul>
    </section>
  );
}

export function PagamentosReferencia({ lang, lista, agora }: { lang: string; lista: PagamentoRef[]; agora: number }) {
  if (lista.length === 0) return null;
  return (
    <section id="referencias" aria-labelledby="referencias-titulo" className="flex scroll-mt-8 flex-col gap-3">
      <h2 id="referencias-titulo" className="font-titulo text-2xl font-bold">Últimos pagamentos por Multibanco e MB WAY</h2>
      <Cartao>
        <div className="relative overflow-x-auto" tabIndex={0} role="region" aria-labelledby="referencias-titulo">
          <table className="w-full text-left text-sm">
            <thead>
              <tr className="border-b border-linha-forte">
                {["Pedido", "Piloto", "Plano", "Valor", "Por", "Estado", ""].map((c, i) => <th key={i} scope="col" className="p-2">{c || <span className="sr-only">Ações</span>}</th>)}
              </tr>
            </thead>
            <tbody>
              {lista.map((p) => {
                const aberto = !["pago", "pago_sem_efeito", "erro", "criar", "incerto"].includes(p.estado);
                return (
                  <tr key={p.id} className="border-b border-linha align-top">
                    <td className="p-2 whitespace-nowrap"><span className="font-mono text-xs">{p.id}</span><br />{quando.format(new Date(p.criado_em))}</td>
                    <td className="p-2">{p.nome_publico ?? "Conta apagada"}</td>
                    <td className="p-2">{p.plano === "pro" ? "Pro" : "Equipa"} · {p.periodo}</td>
                    <td className="p-2 tabular-nums">{euros(p.valor_cents)}</td>
                    <td className="p-2">{p.metodo === "mbway" ? "MB WAY" : "Multibanco"}<br />{NOME[p.fornecedor as "eupago"] ?? p.fornecedor}{p.modo === "teste" ? " (teste)" : ""}</td>
                    <td className="p-2">{ESTADO[p.estado] ?? p.estado}{p.fim ? <><br />até {quando.format(new Date(p.fim))}</> : null}</td>
                    <td className="p-2">
                      {aberto && (
                        <form action={referenciaAdmin} className="flex flex-wrap gap-2">
                          <input type="hidden" name="lang" value={lang} />
                          <input type="hidden" name="id" value={p.id} />
                          <button type="submit" name="acao" value="admin_verificar" className="min-h-11 cursor-pointer rounded-lg border border-linha-forte px-3">Verificar</button>
                          {p.modo === "teste" && <button type="submit" name="acao" value="admin_simular" className="min-h-11 cursor-pointer rounded-lg border border-linha-forte px-3">Simular pago</button>}
                        </form>
                      )}
                      {p.estado === "pago" && p.fim && new Date(p.fim).getTime() > agora && (
                        <form action={terminarPlano} className="flex flex-col gap-1">
                          <input type="hidden" name="lang" value={lang} />
                          <input type="hidden" name="id" value={p.id} />
                          <label className="flex items-center gap-2"><input type="checkbox" name="confirmo" value="sim" required className="size-4" /> Acabar já este plano</label>
                          <button type="submit" className="min-h-11 w-fit cursor-pointer rounded-lg border border-linha-forte px-3">Terminar</button>
                        </form>
                      )}
                    </td>
                  </tr>
                );
              })}
            </tbody>
          </table>
        </div>
      </Cartao>
    </section>
  );
}
