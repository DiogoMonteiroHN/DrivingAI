import type { Metadata } from "next";
import { notFound } from "next/navigation";
import { Euro, HardDrive, Mic } from "lucide-react";
import { hasLocale } from "@/i18n/config";
import { exigirSuperAdmin } from "@/lib/admin";
import { euros, intervalo, PERIODOS, periodo, tamanho } from "@/lib/custos";
import { Cartao, CartaoResumo, Resumo, Separadores } from "../../_painel/blocos";
import { definirPrecos } from "./acoes";

// Super Admin → Custos por piloto (passo 2.5, PLANO §7). Ferramenta interna: só em português.
export const metadata: Metadata = { robots: { index: false, follow: false } };

type Linha = {
  user_id: string;
  nome_publico: string | null;
  sessoes: number;
  voltas: number;
  bytes: number;
  caracteres_voz: number;
  eur_armazenamento: number | string | null;
  eur_voz: number | string | null;
};
type Precos = { eur_por_gb_mes: number | string | null; eur_por_mil_caracteres: number | string | null; atualizado_em: string };

const MENSAGENS: Record<string, string> = {
  "ok=precos": "Preços guardados.",
  "erro=precos": "Os preços não foram guardados (valor inválido ou sem permissão).",
};

export default async function Custos({ params, searchParams }: PageProps<"/[lang]/admin/custos">) {
  const { lang } = await params;
  if (!hasLocale(lang)) notFound();
  const supabase = await exigirSuperAdmin();
  const q = await searchParams;
  const dias = periodo(q.dias);
  const [desde, ate] = intervalo(dias);
  const [{ data, error }, { data: pr }] = await Promise.all([
    supabase.rpc("custos_por_piloto", { p_desde: desde, p_ate: ate }),
    supabase.from("custos_precos").select("eur_por_gb_mes, eur_por_mil_caracteres, atualizado_em").maybeSingle(),
  ]);
  const linhas = (data ?? []) as Linha[];
  const precos = pr as Precos | null;
  const msg = ["ok", "erro"].map((k) => (typeof q[k] === "string" ? `${k}=${q[k]}` : "")).find((m) => m in MENSAGENS);
  const soma = (f: (l: Linha) => number) => linhas.reduce((t, l) => t + f(l), 0);
  const total = (f: (l: Linha) => number | string | null) =>
    linhas.some((l) => f(l) !== null) ? soma((l) => Number(f(l) ?? 0)) : null;
  const nf = new Intl.NumberFormat("pt-PT");
  const valor = (v: number | string | null) => (v === null ? "" : String(v).replace(".", ","));
  return (
    <div className="mx-auto flex w-full max-w-6xl flex-col gap-5">
      <h1 id="titulo" className="font-titulo text-4xl font-bold">Custos por piloto</h1>
      <p className="text-texto-2">
        Uso de cada piloto no período: sessões e voltas enviadas, espaço que as voltas ocupam agora no armazenamento e
        caracteres de voz gerados pela ElevenLabs. O custo só aparece com os preços preenchidos em baixo (confirmar os
        preços atuais de cada fornecedor). Os 500 com mais uso.
      </p>
      {msg && <p role="status" className="rounded-cartao border border-linha bg-superficie p-3">{MENSAGENS[msg]}</p>}
      <Separadores rotulo="Período" itens={PERIODOS.map((p) => ({
        href: `/${lang}/admin/custos?dias=${p}`, texto: `Últimos ${p} dias`, atual: p === dias,
      }))} />
      <Resumo>
        <CartaoResumo icone={HardDrive} cor="cobre" rotulo="Espaço das voltas" valor={tamanho(soma((l) => Number(l.bytes)))} />
        <CartaoResumo icone={Mic} cor="roxo" rotulo="Caracteres de voz" valor={nf.format(soma((l) => l.caracteres_voz))} />
        <CartaoResumo icone={Euro} cor="verde" rotulo="Custo estimado"
          valor={euros(total((l) => l.eur_armazenamento) === null && total((l) => l.eur_voz) === null
            ? null : Number(total((l) => l.eur_armazenamento) ?? 0) + Number(total((l) => l.eur_voz) ?? 0))} />
      </Resumo>
      {error && <p role="alert" className="text-vermelho-dado">Não foi possível ler os custos.</p>}
      {linhas.length === 0 && !error ? (
        <p>Sem uso neste período.</p>
      ) : (
        <Cartao>
          <div className="overflow-x-auto" tabIndex={0} role="region" aria-labelledby="titulo">
            <table className="w-full text-left text-sm tabular-nums" aria-labelledby="titulo">
              <thead>
                <tr className="border-b border-linha-forte">
                  <th scope="col" className="p-2">Piloto</th>
                  <th scope="col" className="p-2 text-right">Sessões</th>
                  <th scope="col" className="p-2 text-right">Voltas</th>
                  <th scope="col" className="p-2 text-right">Espaço</th>
                  <th scope="col" className="p-2 text-right">Voz (caracteres)</th>
                  <th scope="col" className="p-2 text-right">Armazenamento / mês</th>
                  <th scope="col" className="p-2 text-right">Voz</th>
                </tr>
              </thead>
              <tbody>
                {linhas.map((l) => (
                  <tr key={l.user_id} className="border-b border-linha">
                    <th scope="row" className="p-2 font-normal">{l.nome_publico ?? l.user_id.slice(0, 8)}</th>
                    <td className="p-2 text-right">{nf.format(l.sessoes)}</td>
                    <td className="p-2 text-right">{nf.format(l.voltas)}</td>
                    <td className="p-2 text-right">{tamanho(Number(l.bytes))}</td>
                    <td className="p-2 text-right">{nf.format(l.caracteres_voz)}</td>
                    <td className="p-2 text-right">{euros(l.eur_armazenamento)}</td>
                    <td className="p-2 text-right">{euros(l.eur_voz)}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        </Cartao>
      )}
      <Cartao titulo="Preços" idTitulo="precos">
        <p className="text-texto-2">Vazio = por definir. Os valores mudam todos os custos mostrados (também os passados).</p>
        <form action={definirPrecos} className="flex flex-wrap items-end gap-3">
          <input type="hidden" name="lang" value={lang} />
          <label className="flex flex-col gap-1">
            <span className="text-sm text-texto-3">Armazenamento (€ por GB por mês)</span>
            <input name="gb" inputMode="decimal" defaultValue={valor(precos?.eur_por_gb_mes ?? null)}
              pattern="\d{1,4}([.,]\d{1,4})?" className="min-h-11 rounded-lg border border-linha-forte bg-fundo px-3" />
          </label>
          <label className="flex flex-col gap-1">
            <span className="text-sm text-texto-3">Voz (€ por 1000 caracteres)</span>
            <input name="mil" inputMode="decimal" defaultValue={valor(precos?.eur_por_mil_caracteres ?? null)}
              pattern="\d{1,4}([.,]\d{1,4})?" className="min-h-11 rounded-lg border border-linha-forte bg-fundo px-3" />
          </label>
          <button type="submit" className="min-h-11 cursor-pointer rounded-lg bg-botao px-4 text-white">Guardar os preços</button>
        </form>
      </Cartao>
    </div>
  );
}
