import Link from "next/link";
import { notFound } from "next/navigation";
import { FUSO, hasLocale, HTML_LANG } from "@/i18n/config";
import { getDictionary } from "@/i18n/dictionaries";
import { exigirConta } from "@/lib/conta";
import { chamarPagamentos } from "@/lib/pagamentos";
import { lerRecompensas, preencher, proAte, type Recompensa } from "@/lib/recompensas";
import { Cartao } from "../../_painel/blocos";
import { lerPrecosPublicos } from "@/lib/precos";
import { TEXTOS_LEGAIS } from "@/legal";
import { abrirPagamento, abrirPortal, guardarFatura } from "./acoes";
import { type CompraLugares, ComprasLugares, diaLisboa, Direitos, type Opcao, type Pagamento, PagamentosFeitos, PagarSemCartao, type ResolucaoCartao } from "./referencia";

// O meu plano (passo 4.1): o plano atual (escrito só pelo webhook do Stripe) e os botões
// para assinar o Pro ou gerir a subscrição. Sem configuração: "em preparação", nada se cobra.
// Também o Pro ganho com recompensas e prémios (20261220047000) e a lista do que se ganhou.
type Sub = { fornecedor: string; plano: string; estado: string; periodo: string | null; renova_em: string | null; cancelar_no_fim: boolean };
const ERROS = new Set(["em_preparacao", "ja_tem", "lugar_equipa", "pais", "sem_cliente", "muitas", "sessao", "falhou", "perfil", "falhouPortal"]);
// Multibanco e MB WAY (textos em `referencia.erros`).
const ERROS_REF = new Set(["telemovel", "fornecedor", "metodo", "preco"]);

export default async function Plano({ params, searchParams }: PageProps<"/[lang]/conta/plano">) {
  const { lang } = await params;
  if (!hasLocale(lang)) notFound();
  const d = await getDictionary(lang);
  const t = d.conta.plano;
  const q = await searchParams;
  const conta = await exigirConta(lang, `/${lang}/conta/plano`);
  let sub: Sub | null = null;
  let configurado = false;
  let modoTeste = false;
  let cartao = null as ResolucaoCartao | null;
  let lugares: CompraLugares[] = [];
  let semLugares = false;
  let planos: Record<string, boolean> = { pro_mensal: false, pro_anual: false, equipa_mensal: false, equipa_anual: false };
  let falhou = false;
  let pelaEquipa: { equipa: string; dono: string } | null = null;
  let betaAte: string | null = null;
  let recompensas: Recompensa[] = [];
  let opcoes: Opcao[] = [];
  let pagamentos: Pagamento[] = [];
  let clienteStripe = false;
  let fatura = null as { numero: string; nome: string | null } | null;
  let precos: ReturnType<typeof lerPrecosPublicos> = [];
  if (conta) {
    const [a, e, eq, bt, rc, op, pr, pp, cs, fa, rcc, cl] = await Promise.all([
      conta.supabase.from("subscriptions").select("fornecedor, plano, estado, periodo, renova_em, cancelar_no_fim")
        .eq("user_id", conta.user.id).maybeSingle(),
      chamarPagamentos(conta.supabase, { acao: "estado" }),
      conta.supabase.rpc("meu_lugar_pago_equipa"),
      conta.supabase.rpc("minha_beta"),
      // Recompensas e prémios (dias de Pro grátis), dados pelo servidor.
      conta.supabase.rpc("minhas_recompensas"),
      // Multibanco e MB WAY: o que este piloto pode usar, os pagamentos dele e os preços.
      conta.supabase.rpc("minhas_opcoes_referencia"),
      conta.supabase.rpc("meus_pagamentos_referencia"),
      conta.supabase.rpc("precos_publicos"),
      conta.supabase.rpc("tenho_cliente_stripe"),
      conta.supabase.from("billing_details").select("numero, nome").eq("user_id", conta.user.id).maybeSingle(),
      conta.supabase.rpc("minha_resolucao_cartao"),
      conta.supabase.rpc("minhas_compras_lugares"),
    ]);
    clienteStripe = cs.data === true;
    fatura = (fa.data as typeof fatura) ?? null;
    opcoes = (op.data ?? []) as Opcao[];
    pagamentos = (pr.data ?? []) as Pagamento[];
    precos = lerPrecosPublicos(pp.data);
    recompensas = rc.error ? [] : lerRecompensas(rc.data);
    // Beta fechada (4.7): funções pagas até à data decidida pelo Super Admin, sem Stripe.
    const b = Array.isArray(bt.data) && bt.data.length === 1 ? bt.data[0] as { estado: string; acesso_ate: string | null } : null;
    betaAte = b?.estado === "ativo" && b.acesso_ate && new Date(b.acesso_ate) > new Date() ? b.acesso_ate : null;
    pelaEquipa = Array.isArray(eq.data) && eq.data.length === 1 ? eq.data[0] as { equipa: string; dono: string } : null;
    falhou = !!a.error || !!eq.error || !!bt.error;
    sub = (a.data as Sub | null) ?? null;
    configurado = e.status === 200 && e.corpo?.configurado === true;
    modoTeste = configurado && e.corpo?.modo !== "real";
    cartao = ((rcc.data ?? []) as ResolucaoCartao[])[0] ?? null;
    lugares = (cl.data ?? []) as CompraLugares[];
    semLugares = !!cl.error;
    const p = e.corpo?.planos as Record<string, unknown> | undefined;
    planos = Object.fromEntries(["pro_mensal", "pro_anual", "equipa_mensal", "equipa_anual"].map((k) => [k, p?.[k] === true]));
  }
  // A hora do pedido (a página é sempre feita no servidor, a cada visita).
  const agora = new Date().getTime();
  const emCurso = sub && ["ativa", "teste", "pagamento_falhou"].includes(sub.estado);
  const data = (v: string | null) => (v ? new Intl.DateTimeFormat(HTML_LANG[lang], { dateStyle: "long", timeZone: FUSO[lang] }).format(new Date(v)) : null);
  const estados = t.estados as Record<string, string>;
  const nomes = t.nomes as Record<string, string>;
  const erro = typeof q.erro === "string" && ERROS.has(q.erro) ? (t.erros as Record<string, string>)[q.erro]
    : typeof q.erro === "string" && ERROS_REF.has(q.erro) ? (t.referencia.erros as Record<string, string>)[q.erro] : null;
  const rf = t.referencia;
  // O endereço ainda diz "à espera", mas entretanto esse pagamento (ou o acabado de criar) foi confirmado.
  const deste = typeof q.ref === "string" ? pagamentos.find((p) => p.id === q.ref) : pagamentos[0];
  const jaPago = ["criado", "pendente", "incerto"].includes(String(q.referencia)) && deste?.estado === "pago";
  const avisoRef = jaPago ? rf.avisos.pago : q.referencia === "criado" ? rf.avisos.criado : q.referencia === "pago" ? rf.avisos.pago : q.referencia === "pendente" ? rf.avisos.pendente
    : q.referencia === "sem_efeito" ? rf.avisos.sem_efeito : q.referencia === "incerto" ? rf.avisos.incerto : q.referencia === "expirado" ? rf.estados.expirado : q.referencia === "recusado" ? rf.estados.recusado : null;
  const ff = rf.fatura;
  const avisoFatura = q.fatura === "ok" ? ff.ok : q.fatura === "apagado" ? ff.apagado : null;
  const erroFatura = q.fatura === "nif" ? ff.erroNif : q.fatura === "nome" ? ff.erroNome : q.fatura === "falhou" ? d.conta.indisponivel : null;
  // Pago por referência: não há portal nem renovação automática; renova-se aqui nos últimos 15 dias.
  const porReferencia = !!sub && sub.fornecedor !== "stripe";
  const euros = (c: number) => new Intl.NumberFormat(HTML_LANG[lang], { style: "currency", currency: "EUR" }).format(c / 100);
  const dataHora = (v: string) => new Intl.DateTimeFormat(HTML_LANG[lang], { dateStyle: "long", timeStyle: "short", timeZone: FUSO[lang] }).format(new Date(v));
  // O acesso da beta acaba às 00:00 UTC do dia a seguir ao escolhido: mostra-se esse dia.
  const fimBeta = betaAte ? new Intl.DateTimeFormat(HTML_LANG[lang], { dateStyle: "long", timeZone: "UTC" })
    .format(new Date(new Date(betaAte).getTime() - 1)) : null;
  // Pro ganho com recompensas: até ao fim do último período (somam-se uns a seguir aos outros).
  const ofertaAte = proAte(recompensas);
  const dataLonga = (v: string) => new Intl.DateTimeFormat(HTML_LANG[lang], { dateStyle: "long", timeZone: FUSO[lang] }).format(new Date(v));
  const renovar = !!emCurso && porReferencia && opcoes.length > 0 && !!sub?.renova_em
    && new Date(sub.renova_em).getTime() <= agora + 15 * 86_400_000;
  const tr = t.recompensas;
  const textoRecompensa = (r: Recompensa) => preencher((tr.tipos as Record<string, string>)[r.tipo], {
    nome: r.descricao ?? "",
    ronda: r.ronda ?? "",
    posicao: r.posicao ?? "",
    semana: r.descricao && /^\d{4}-\d{2}-\d{2}$/.test(r.descricao)
      ? new Intl.DateTimeFormat(HTML_LANG[lang], { dateStyle: "long", timeZone: "UTC" }).format(new Date(`${r.descricao}T00:00:00Z`))
      : "",
  });
  const proAPagar = !!sub && sub.plano === "pro" && sub.estado === "ativa" && !sub.cancelar_no_fim;
  const botao = "min-h-11 cursor-pointer rounded-lg bg-botao px-4 text-white disabled:cursor-not-allowed disabled:opacity-50";
  return (
    <div className="mx-auto flex w-full max-w-5xl flex-col gap-5">
      <h1 className="font-titulo text-4xl font-bold">{t.titulo}</h1>
      {modoTeste && <p className="rounded-lg border-l-4 border-cobre bg-superficie p-3">{t.modoTeste}</p>}
      {q.pagamento === "ok" && <p role="status" className="text-verde">{t.pagamentoOk}</p>}
      {q.pagamento === "cancelado" && <p role="status">{t.pagamentoCancelado}</p>}
      {erro && <p role="alert" className="text-vermelho-dado">{erro}</p>}
      {avisoRef && <p role="status">{avisoRef}</p>}
      {q.resolver === "ok" && <p role="status" className="border-l-4 border-verde p-3">{rf.resolver.ok}</p>}
      {avisoFatura && <p role="status" className="text-verde">{avisoFatura}</p>}
      {erroFatura && <p role="alert" className="text-vermelho-dado">{erroFatura}</p>}
      {!conta || falhou ? (
        <p role="alert">{d.conta.indisponivel}</p>
      ) : (
        <>
          <Cartao titulo={t.atual} idTitulo="atual">
            {emCurso && sub ? (
              <>
                <p className="font-titulo text-3xl font-bold">{nomes[sub.plano] ?? sub.plano}</p>
                <p>{estados[sub.estado] ?? sub.estado}{sub.periodo ? ` · ${(t.periodos as Record<string, string>)[sub.periodo]}` : ""}</p>
                {sub.renova_em && (
                  <p className="text-texto-2">
                    {(sub.cancelar_no_fim ? t.acabaEm : t.renovaEm).replace("{data}", data(sub.renova_em) ?? "")}
                  </p>
                )}
                {/* Só quando o Pro está mesmo a ser pago e vai renovar (não em teste nem já cancelado). */}
                {proAPagar && pelaEquipa ? (
                  <p role="status" className="border-l-4 border-cobre p-3">{t.avisoDuplo}</p>
                ) : proAPagar && fimBeta ? (
                  // Na beta e a pagar o Pro: avisa, nunca cancela sozinho.
                  <p role="status" className="border-l-4 border-cobre p-3">{t.avisoBetaPro.replace("{data}", fimBeta)}</p>
                ) : sub.plano === "pro" && !porReferencia && <p className="text-sm text-texto-3">{t.mudarParaEquipa}</p>}
                {porReferencia && <p className="text-texto-2">{rf.semRenovacao}</p>}
                {/* Quem também tem (ou teve) um cartão nunca fica sem o portal para o cancelar. */}
                {(!porReferencia || clienteStripe) && (
                  <form action={abrirPortal}>
                    <input type="hidden" name="lang" value={lang} />
                    <button type="submit" className={botao} disabled={!configurado}>{t.gerir}</button>
                  </form>
                )}
              </>
            ) : pelaEquipa ? (
              <>
                <p className="font-titulo text-3xl font-bold">{nomes.equipa}</p>
                <p>{t.pelaEquipa.replace("{equipa}", pelaEquipa.equipa).replace("{dono}", pelaEquipa.dono)}</p>
              </>
            ) : fimBeta ? (
              <>
                <p className="font-titulo text-3xl font-bold">{t.beta}</p>
                <p>{t.pelaBeta.replace("{data}", fimBeta)}</p>
              </>
            ) : ofertaAte ? (
              <>
                <p className="font-titulo text-3xl font-bold">{nomes.oferta}</p>
                <p>{t.pelaOferta.replace("{data}", () => dataLonga(ofertaAte))}</p>
              </>
            ) : (
              <p className="font-titulo text-3xl font-bold">{nomes.gratis}</p>
            )}
            {cartao && (cartao.resolucao_em ? <p className="text-sm">{rf.resolver.pedida.replace("{data}", dataHora(cartao.resolucao_em))}</p> : cartao.resolucao_ate && (
              <Link className="inline-flex min-h-11 w-fit items-center underline" href={`/${lang}/conta/plano/livre-resolucao?id=${cartao.id}`}>
                {rf.resolver.botao.replace("{data}", diaLisboa(lang, cartao.resolucao_ate))}
              </Link>
            ))}
            {semLugares && sub?.plano === "equipa" && <p role="alert">{rf.resolver.lugaresErro}</p>}
            <ComprasLugares lang={lang} lista={lugares} dataHora={dataHora} t={rf.resolver} />
            {/* A data da beta vê-se sempre, também a quem tem subscrição ou lugar de equipa. */}
            {fimBeta && (emCurso || pelaEquipa) && !(proAPagar && !pelaEquipa) && <p className="text-texto-2">{t.betaTambem.replace("{data}", fimBeta)}</p>}
            {ofertaAte && (emCurso || pelaEquipa || fimBeta) && <p className="text-texto-2">{t.ofertaTambem.replace("{data}", () => dataLonga(ofertaAte))}</p>}
          </Cartao>
          <PagamentosFeitos lang={lang} lista={pagamentos} nomes={nomes} euros={euros} data={dataLonga} dia={(v) => diaLisboa(lang, v)} dataHora={dataHora} agora={agora} t={rf} />
          {renovar && sub && (
            <Cartao titulo={rf.renovarTitulo} idTitulo="renovar">
              <p className="text-texto-2">{rf.renovarTexto}</p>
              <PagarSemCartao lang={lang} plano={sub.plano as "pro" | "equipa"} opcoes={opcoes} precos={precos} euros={euros} termos={TEXTOS_LEGAIS[lang].nav.termos} t={rf} />
            </Cartao>
          )}
          {(opcoes.length > 0 || fatura) && (
            <Cartao titulo={ff.titulo} idTitulo="fatura">
              <p className="text-texto-2">{ff.texto}</p>
              <form action={guardarFatura} className="flex flex-col gap-3">
                <input type="hidden" name="lang" value={lang} />
                {([["nif", ff.nif, ff.nifAjuda, fatura?.numero, 20], ["nome", ff.nome, ff.nomeAjuda, fatura?.nome, 160]] as const).map(([k, rotulo, ajuda, valor, max]) => (
                  <div key={k} className="flex flex-col gap-1">
                    <label htmlFor={`fatura-${k}`}>{rotulo}</label>
                    <input id={`fatura-${k}`} name={k} defaultValue={valor ?? ""} maxLength={max} inputMode={k === "nif" ? "numeric" : undefined}
                      autoComplete={k === "nif" ? "off" : "organization"} aria-describedby={`fatura-${k}-ajuda`}
                      className="min-h-11 rounded-lg border border-linha-forte bg-fundo px-3" />
                    <span id={`fatura-${k}-ajuda`} className="text-sm text-texto-3">{ajuda}</span>
                  </div>
                ))}
                <button type="submit" className="min-h-11 w-fit cursor-pointer rounded-lg border border-linha-forte px-4 font-semibold">{ff.guardar}</button>
              </form>
            </Cartao>
          )}
          {recompensas.length > 0 && (
            <Cartao titulo={tr.titulo} idTitulo="recompensas">
              <p className="text-texto-2">{tr.texto}</p>
              <ul className="flex flex-col gap-2">
                {recompensas.map((r, i) => (
                  <li key={`${r.tipo}-${r.inicio}-${i}`} className="border-b border-linha pb-2">
                    <p>{textoRecompensa(r)}</p>
                    <p className="text-sm text-texto-2">
                      {tr.dias.replace("{dias}", String(r.dias))} · {preencher(tr.periodo, { inicio: dataLonga(r.inicio), fim: dataLonga(r.ate) })}
                    </p>
                  </li>
                ))}
              </ul>
            </Cartao>
          )}
          {!emCurso && !pelaEquipa && !betaAte && (["pro", "equipa"] as const).map((plano) => (
            <Cartao key={plano} titulo={nomes[plano]} idTitulo={plano}>
              <p className="text-texto-2">{plano === "pro" ? t.proTexto : t.equipaTexto}</p>
              <ul className="list-disc pl-6 text-texto-2">
                {plano === "pro" ? (
                  <>
                    <li>{t.proVoz}</li>
                    <li>{t.proDebrief}</li>
                  </>
                ) : (
                  <>
                    <li>{t.equipaLugares}</li>
                    <li>{t.equipaColegas}</li>
                  </>
                )}
              </ul>
              {!configurado ? (
                <p>{t.emPreparacao}</p>
              ) : (
                <>
                  <p className="text-sm text-texto-3">{t.precoNoPagamento}</p>
                  {!planos[`${plano}_mensal`] && !planos[`${plano}_anual`] && <p className="text-sm">{t.semPrecos}</p>}
                  <div className="flex flex-wrap gap-3">
                    {(["mensal", "anual"] as const).map((periodo) => {
                      const valor = precos.find((p) => p.plano === plano && p.periodo === periodo)?.valor_cents;
                      return (
                      <form key={periodo} action={abrirPagamento}>
                        <input type="hidden" name="lang" value={lang} />
                        <input type="hidden" name="plano" value={plano} />
                        <input type="hidden" name="periodo" value={periodo} />
                        <button type="submit" className={botao} disabled={!planos[`${plano}_${periodo}`]}>
                          {(plano === "pro" ? t.assinar : t.assinarEquipa as Record<string, string>)[periodo]}{valor ? `: ${euros(valor)}` : ""}
                        </button>
                      </form>
                      );
                    })}
                  </div>
                  <Direitos lang={lang} termos={TEXTOS_LEGAIS[lang].nav.termos} t={rf} />
                </>
              )}
              <PagarSemCartao lang={lang} plano={plano} opcoes={opcoes} precos={precos} euros={euros} termos={TEXTOS_LEGAIS[lang].nav.termos} t={rf} />
            </Cartao>
          ))}
        </>
      )}
    </div>
  );
}
