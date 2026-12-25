import type { Metadata } from "next";
import Link from "next/link";
import { notFound } from "next/navigation";
import { hasLocale } from "@/i18n/config";
import { exigirSuperAdmin } from "@/lib/admin";
import { camposEmFalta } from "@/legal/tipos";
import { dadosEmpresaFrescos } from "@/lib/empresa";
import { chamarPagamentos } from "@/lib/pagamentos";
import { DECIDIDOS, FORNECEDORES, METODOS, mudancaGrande, valorDeReferencia } from "@/lib/precos";
import { Cartao } from "../../_painel/blocos";
import { metodosPais, novoPreco } from "./acoes";
import { type Fornecedor, Fornecedores, type PagamentoRef, PagamentosReferencia } from "./fornecedores";

// Super Admin → Preços e métodos: o valor de cada plano (a base de dados é a fonte; cada valor
// novo cria um preço igual no Stripe, e quem já paga fica no seu) e os métodos de pagamento de
// cada país. Ferramenta interna: só em português.
export const metadata: Metadata = { robots: { index: false, follow: false } };

type Linha = { id: number; plano: string; periodo: string; valor_cents: number; ativo: boolean; stripe_preco: string | null; criado_em: string; desativado_em: string | null };
type Pais = { pais: string; nome: string; metodos: string[]; fornecedor_multibanco: string | null; fornecedor_mbway: string | null; atualizado_em: string | null };

const CHAVES = [
  { plano: "pro", periodo: "mensal", nome: "Pro · mensal" },
  { plano: "pro", periodo: "anual", nome: "Pro · anual" },
  { plano: "equipa", periodo: "mensal", nome: "Equipa · mensal" },
  { plano: "equipa", periodo: "anual", nome: "Equipa · anual" },
  { plano: "lugar", periodo: "mensal", nome: "Lugar extra do Equipa · mensal" },
  { plano: "lugar", periodo: "anual", nome: "Lugar extra do Equipa · anual" },
] as const;
const NOME_PLANO: Record<string, string> = { pro: "Pro", equipa: "Equipa", lugar: "Lugar extra" };
const NOME_METODO: Record<string, string> = { cartao: "Cartão (Stripe)", multibanco: "Multibanco", mbway: "MB WAY" };
const NOME_FORNECEDOR: Record<string, string> = { ifthenpay: "ifthenpay", eupago: "Eupago" };
const ERROS: Record<string, string> = {
  valor: "Valor inválido: escreve em euros, entre 1 € e 100 000 € (ex.: 14,99).",
  confirmar: "Marca a confirmação antes de mudar o preço.",
  stripe: "O Stripe ainda não está configurado (chave e segredo do webhook nos segredos das funções): o preço não foi criado.",
  admin: "Sem permissão: entra outra vez com o 2FA.",
  muitas: "Muitos pedidos seguidos: espera um pouco.",
  fornecedor: "Escolhe o fornecedor de cada método (Multibanco e MB WAY).",
  falhou: "Não foi possível gravar. Nada mudou.",
  grande: "Esse valor é muito diferente do atual. Confirma-o no cartão do plano, em baixo.",
  recusou: "O Stripe recusou o pedido e nada mudou. Se a chave for restrita (rk_…), precisa de permissão para produtos e preços; o motivo está nos registos da função pagamentos.",
  segredo: "O preço atual (nos segredos) não está em euros ou tem um valor fora dos limites: não se substitui por aqui. Se ninguém o paga, tira o segredo STRIPE_PRECO_* e tenta outra vez; se alguém o paga, não o tires (deixava de ser reconhecido).",
  chave: "Essa chave não foi guardada: confirma que a copiaste inteira, sem espaços (só letras, números e hífenes).",
  abertos: "Há pagamentos por fechar feitos com essa chave. Desliga o fornecedor e espera que fechem (até 4 dias), ou marca a caixa para trocar já.",
  ronda: "Não foi possível falar com a função dos pagamentos, por isso nada foi ligado. Tenta outra vez.",
  semRonda: "Para cobrar a sério, a verificação automática tem de estar a correr. Espera 5 minutos e tenta outra vez; se continuar, avisa quem trata da base de dados.",
  naoVigor: "Esse pagamento já não é o que está em vigor. Nada mudou.",
  periodos: "Escolhe pelo menos um período.",
  real: "Para o modo real, marca a confirmação.",
  faltam: "Faltam chaves para isto. Guarda-as primeiro.",
  aviso: "Antes de cobrar a sério pelo ifthenpay, ativa o aviso de pagamento.",
  avisoFalhou: "O ifthenpay não ativou o aviso. Confirma as três chaves; se continuar, pede-lhes que ativem o callback por API.",
  espera: "Foi verificado há poucos segundos. Tenta outra vez daqui a pouco.",
  refFalhou: "Não foi possível verificar esse pagamento no fornecedor. Nada mudou.",
  semEfeito: "Pago, mas não se aplicou ao plano: vê o caso em Pagamentos.",
  incerto: "Sem resposta a tempo: não se sabe se gravou. Confirma o valor na lista antes de tentar outra vez.",
};
const OK: Record<string, string> = {
  preco: "Preço criado no Stripe e em uso nas compras novas.",
  igual: "Esse já é o preço em uso: nada mudou.",
  metodos: "Métodos do país guardados.",
  chave: "Chave guardada. O fornecedor ficou desligado até o voltares a ligar.",
  fornecedor: "Fornecedor guardado.",
  aviso: "Aviso de pagamento ativado no ifthenpay.",
  terminado: "Plano terminado. O dinheiro devolve-se no backoffice do fornecedor.",
  refPago: "Pagamento confirmado: o plano está ativo.",
  refPorPagar: "Verificado: ainda não está pago.",
};

const euros = (c: number) => new Intl.NumberFormat("pt-PT", { style: "currency", currency: "EUR" }).format(c / 100);

export default async function Precos({ params, searchParams }: PageProps<"/[lang]/admin/precos">) {
  const { lang } = await params;
  if (!hasLocale(lang)) notFound();
  const q = await searchParams;
  const supabase = await exigirSuperAdmin();
  const [h, m, e, fr, rf, empresa] = await Promise.all([
    supabase.rpc("admin_precos"),
    supabase.rpc("admin_metodos_pais"),
    chamarPagamentos(supabase, { acao: "estado" }),
    supabase.rpc("admin_fornecedores_pagamento"),
    supabase.rpc("admin_pagamentos_referencia"),
    dadosEmpresaFrescos(),
  ]);
  const faltam = camposEmFalta(empresa);
  const fornecedores = (fr.data ?? []) as Fornecedor[];
  const urlSupabase = process.env.SUPABASE_URL;
  const linhas = (h.data ?? []) as Linha[];
  const paises = (m.data ?? []) as Pais[];
  const stripeConfigurado = e.status === 200 && e.corpo?.configurado === true;
  const planosStripe = (e.corpo?.planos ?? {}) as Record<string, boolean>;
  const quando = new Intl.DateTimeFormat("pt-PT", { dateStyle: "short", timeStyle: "short", timeZone: "Europe/Lisbon" });
  const erro = typeof q.erro === "string" ? ERROS[q.erro] : undefined;
  const ok = typeof q.ok === "string" ? OK[q.ok] : undefined;
  const grande = q.erro === "grande" && typeof q.chave === "string" && typeof q.valor === "string" && /^\d{3,8}$/.test(q.valor)
    ? { chave: q.chave, valor: Number(q.valor) } : null;
  const campo = "min-h-11 rounded-lg border border-linha-forte bg-fundo px-3";
  const botao = "min-h-11 cursor-pointer rounded-lg border border-linha-forte px-4 font-semibold";

  return (
    <div className="mx-auto flex w-full max-w-5xl flex-col gap-6">
      <h1 className="font-titulo text-4xl font-bold">Preços e métodos de pagamento</h1>
      {erro && <p role="alert" className="text-vermelho-dado">{erro}</p>}
      {ok && <p role="status" className="text-verde">{ok}</p>}
      {faltam.length > 0 && (
        <p role="alert" className="border-l-4 border-cobre bg-superficie p-3">
          Faltam dados da empresa ({faltam.length}) que a lei manda mostrar antes de vender: aparecem por preencher nos Termos.{" "}
          <Link className="underline" href={`/${lang}/admin/empresa`}>Preencher</Link>
        </p>
      )}
      {(h.error || m.error || fr.error || rf.error) && <p role="alert" className="text-vermelho-dado">Não foi possível ler os preços ou os métodos.</p>}

      <section aria-labelledby="precos" className="flex flex-col gap-3">
        <h2 id="precos" className="font-titulo text-2xl font-bold">Preços dos planos</h2>
        <p className="text-texto-2">
          Valores com IVA incluído, em euros. Mudar um valor cria um preço novo no Stripe e passa a ser esse o das compras
          novas e o da página pública. Quem já paga fica no preço que tinha (é assim no Stripe). O histórico não se apaga.
          Se trocares a chave do Stripe para outra conta, recria aqui todos os preços: até lá o pagamento falha.
        </p>
        {stripeConfigurado && (e.corpo?.modo === "real" ? (
          <p className="rounded-lg border border-linha-forte bg-superficie p-3">
            Cartão em modo <strong>real</strong>: cobra a sério. Um preço criado com a chave de teste não serve: guarda outra vez cada um, mesmo com o mesmo valor.
          </p>
        ) : (
          <p className="rounded-lg border border-linha-forte bg-superficie p-3">Cartão em modo <strong>de teste</strong>: não cobra, e só os Super Admins o veem.</p>
        ))}
        {!stripeConfigurado && (
          <p className="rounded-lg border border-linha-forte bg-superficie p-3">
            O Stripe ainda não está configurado: só se podem criar preços depois de pôr a chave e o segredo do webhook
            nos segredos das funções do Supabase.
          </p>
        )}
        <ul className="grid gap-4 sm:grid-cols-2">
          {CHAVES.map((c) => {
            const ativo = linhas.find((l) => l.ativo && l.plano === c.plano && l.periodo === c.periodo);
            const chave = `${c.plano}_${c.periodo}`;
            const emUso = valorDeReferencia(chave, linhas);
            const decidido = DECIDIDOS[chave] as number | undefined;
            const confirmar = grande?.chave === chave && mudancaGrande(emUso, grande.valor) ? grande.valor : null;
            return (
              <li key={chave} id={chave} className="scroll-mt-8">
                <Cartao>
                  <div className="flex flex-col gap-3">
                    <h3 className="font-titulo text-xl font-bold">{c.nome}</h3>
                    <p className="font-titulo text-3xl font-bold tabular-nums">
                      {ativo ? euros(ativo.valor_cents) : "Sem valor definido aqui"}
                    </p>
                    <p className="text-sm text-texto-3">
                      {ativo
                        ? ativo.stripe_preco ? `No Stripe: ${ativo.stripe_preco}` : "Sem preço no Stripe: não se vende."
                        : planosStripe[chave]
                          ? "Não apagues o segredo antes de criares aqui o preço. Hoje vende-se o preço dos segredos (STRIPE_PRECO_*); a página pública não o mostra até o definires aqui."
                          : "Não se vende."}
                    </p>
                    <form action={novoPreco} className="flex flex-col gap-2">
                      <input type="hidden" name="lang" value={lang} />
                      <input type="hidden" name="plano" value={c.plano} />
                      <input type="hidden" name="periodo" value={c.periodo} />
                      <label className="flex flex-col gap-1">
                        <span>Novo valor (€)</span>
                        <input name="valor" inputMode="decimal" required pattern="\d{1,6}([,.]\d{1,2})?" 
                          defaultValue={confirmar === null ? undefined : (confirmar / 100).toFixed(2).replace(".", ",")}
                          placeholder={decidido === undefined ? undefined : (decidido / 100).toFixed(2).replace(".", ",")} className={campo} />
                      </label>
                      <span className="text-sm text-texto-3">
                        {decidido === undefined ? `Por cada lugar além dos 3. No Equipa, cada lugar incluído sai a ${euros(valorDeReferencia(chave, linhas.filter((l) => l.plano === "equipa")))}.`
                          : `Decidido a 20/12/2026: ${euros(decidido)}`}
                      </span>
                      <label className="flex items-start gap-2 text-sm">
                        <input type="checkbox" name="confirmo" value="sim" required className="mt-1 size-4" />
                        <span>Confirmo: as compras novas passam a este valor; quem já paga mantém o seu.</span>
                      </label>
                      {confirmar !== null && (
                        <label className="flex items-start gap-2 border border-linha-forte p-2 text-sm">
                          <input type="checkbox" name="grande" value={confirmar} required className="mt-1 size-4" />
                          <span>
                            {ativo ? <>Sim, é mesmo para passar de {euros(emUso)} para <strong>{euros(confirmar)}</strong>.</>
                              : <>Sim, é mesmo <strong>{euros(confirmar)}</strong> ({decidido === undefined ? "cada lugar incluído no Equipa sai a" : "o decidido era"} {euros(emUso)}).</>}
                          </span>
                        </label>
                      )}
                      <button type="submit" disabled={!stripeConfigurado} className={`${botao} w-fit disabled:cursor-not-allowed disabled:opacity-50`}>
                        Criar preço
                      </button>
                    </form>
                  </div>
                </Cartao>
              </li>
            );
          })}
        </ul>
        <p className="text-sm text-texto-3">
          Os lugares extra só se vendem a quem paga o Equipa com cartão, e no mesmo período do plano. Quem já tem lugares
          fica no preço que comprou, também nos que acrescentar. O Max e os preços de Fundador ainda não existem no pagamento.
        </p>
      </section>

      {linhas.length > 0 && (
        <section aria-labelledby="historico" className="flex flex-col gap-3">
          <h2 id="historico" className="font-titulo text-2xl font-bold">Histórico</h2>
          <Cartao>
            <div className="overflow-x-auto" tabIndex={0} role="region" aria-labelledby="historico">
              <table className="w-full text-left text-sm">
                <thead>
                  <tr className="border-b border-linha-forte">
                    <th scope="col" className="p-2">Plano</th>
                    <th scope="col" className="p-2">Valor</th>
                    <th scope="col" className="p-2">Stripe</th>
                    <th scope="col" className="p-2">Desde</th>
                    <th scope="col" className="p-2">Até</th>
                  </tr>
                </thead>
                <tbody>
                  {linhas.map((l) => (
                    <tr key={l.id} className="border-b border-linha align-top">
                      <td className="p-2">{NOME_PLANO[l.plano] ?? l.plano} · {l.periodo}</td>
                      <td className="p-2 tabular-nums">{euros(l.valor_cents)}</td>
                      <td className="p-2 font-mono text-xs break-all">{l.stripe_preco ?? "—"}</td>
                      <td className="p-2 whitespace-nowrap">{quando.format(new Date(l.criado_em))}</td>
                      <td className="p-2 whitespace-nowrap">{l.desativado_em ? quando.format(new Date(l.desativado_em)) : "Em uso"}</td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          </Cartao>
        </section>
      )}

      <Fornecedores lang={lang} lista={fornecedores}
        enderecoAviso={urlSupabase ? `${urlSupabase}/functions/v1/pagamentos-referencia/aviso/eupago` : null}
        trocar={q.erro === "abertos" && typeof q.trocar === "string" ? q.trocar : null} />

      <section id="metodos" aria-labelledby="metodos-titulo" className="flex scroll-mt-8 flex-col gap-3">
        <h2 id="metodos-titulo" className="font-titulo text-2xl font-bold">Métodos de pagamento por país</h2>
        <p className="text-texto-2">
          Só os países abertos. O cartão é sempre aceite. Multibanco e MB WAY só aparecem ao piloto quando o fornecedor escolhido
          estiver ligado em cima; o MB WAY pede um telemóvel português.
        </p>
        {paises.length === 0 && !m.error && <p>Não há países abertos.</p>}
        <ul className="flex flex-col gap-3">
          {paises.map((p) => (
            <li key={p.pais}>
              <Cartao>
                <form action={metodosPais} className="flex flex-col gap-3">
                  <input type="hidden" name="lang" value={lang} />
                  <input type="hidden" name="pais" value={p.pais} />
                  <div className="flex flex-wrap items-baseline justify-between gap-2">
                    <h3 className="font-titulo text-xl font-bold">{p.nome} <span className="text-texto-3">({p.pais})</span></h3>
                    {p.atualizado_em && <span className="text-sm text-texto-3">Mudado {quando.format(new Date(p.atualizado_em))}</span>}
                  </div>
                  <fieldset className="flex flex-wrap gap-x-6 gap-y-3">
                    <legend className="sr-only">Métodos aceites em {p.nome}</legend>
                    {METODOS.map((mt) => (
                      <div key={mt} className="flex flex-wrap items-center gap-2">
                        <label className="flex min-h-11 items-center gap-2">
                          <input type="checkbox" name={`m_${mt}`} value="sim" defaultChecked={mt === "cartao" || p.metodos.includes(mt)} disabled={mt === "cartao"} className="size-4" />
                          {NOME_METODO[mt]}
                        </label>
                        {mt !== "cartao" && (
                          <label className="flex items-center gap-2 text-sm">
                            <span className="sr-only">Fornecedor de {NOME_METODO[mt]}</span>
                            <select name={`f_${mt}`} defaultValue={(mt === "multibanco" ? p.fornecedor_multibanco : p.fornecedor_mbway) ?? ""} className={campo}>
                              <option value="">Fornecedor…</option>
                              {FORNECEDORES.map((f) => <option key={f} value={f}>{NOME_FORNECEDOR[f]}</option>)}
                            </select>
                          </label>
                        )}
                      </div>
                    ))}
                  </fieldset>
                  <button type="submit" className="min-h-11 w-fit cursor-pointer rounded-lg border border-linha-forte px-4">Guardar {p.nome}</button>
                </form>
              </Cartao>
            </li>
          ))}
        </ul>
      </section>

      <PagamentosReferencia lang={lang} lista={(rf.data ?? []) as PagamentoRef[]} agora={new Date().getTime()} />
    </div>
  );
}
