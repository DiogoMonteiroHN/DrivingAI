import type { Metadata } from "next";
import { notFound } from "next/navigation";
import { hasLocale } from "@/i18n/config";
import { exigirSuperAdmin } from "@/lib/admin";
import { Cartao } from "../../_painel/blocos";
import { atribuirAgora, definirRecompensa } from "./acoes";

// Super Admin → Recompensas e prémios (20261220047000). Ferramenta interna: só em português.
// Tudo desligado por defeito e sem valores: o Super Admin escolhe quantos dias de Pro dá cada
// recompensa e liga-a quando houver pagamentos reais. Cada mudança fica na Auditoria.
export const metadata: Metadata = { robots: { index: false, follow: false } };

type Config = {
  tipo: "convite" | "campeonato" | "desafio";
  ligado: boolean;
  ligado_desde: string | null;
  regras_desde: string | null;
  dias: number | null;
  top_n: number | null;
  min_participantes: number | null;
  limite_30_dias: number | null;
  dias_pagos_min: number | null;
};
type Dada = { criado_em: string; nome_publico: string; tipo: string; dias: number; posicao: number | null; ronda: number | null; descricao: string | null; ate: string };
type Evento = { tipo: string; ref: string; decidido_em: string; participantes: number; premiados: number; motivo: string | null };

const NOMES: Record<Config["tipo"], { titulo: string; texto: string }> = {
  convite: {
    titulo: "Convites",
    texto: "Quem convidou recebe os dias uma vez por convidado, quando o convidado tem uma subscrição paga ativa (não conta o período de teste nem o lugar numa equipa paga por outro) há pelo menos os dias escolhidos seguidos (mínimo 14, o prazo de livre resolução). Só contam convites feitos depois de ligar. Não conta se o e-mail do convidado for o mesmo de quem convidou (maiúsculas, «+etiqueta» e pontos do Gmail ignorados). As que passam do limite de 30 dias ficam à espera enquanto o convidado continuar a pagar (perdem-se se ele deixar de pagar ou se desligar e voltar a ligar). Um reembolso sem cancelar a subscrição não é detetado.",
  },
  campeonato: {
    titulo: "Campeonatos (por ronda)",
    texto: "Os primeiros de cada ronda já fechada, só com voltas verificadas, de rondas que começam depois de ligar ou de mudar os dias, o top ou o mínimo (mudar estes valores tira o prémio às rondas que já começaram). Uma ronda com menos pilotos classificados do que o mínimo não dá prémios. Se um premiado saiu do campeonato ou a volta deixou de estar verificada, esse lugar fica sem prémio (ninguém sobe). Desempate: quem enviou o tempo primeiro.",
  },
  desafio: {
    titulo: "Desafio semanal",
    texto: "Os primeiros de cada semana já terminada (há mais de 1 hora), só com voltas verificadas de quem entrou no desafio, de semanas que começam depois de ligar ou de mudar os dias, o top ou o mínimo (mudar estes valores tira o prémio às semanas que já começaram). Uma semana com menos pilotos classificados do que o mínimo não dá prémios. Desempate: quem enviou a melhor volta primeiro.",
  },
};

const MENSAGENS: Record<string, string> = {
  "ok=guardado": "Guardado.",
  "erro=valores": "Valores inválidos (números inteiros dentro dos limites; os campos que não se aplicam ficam vazios).",
  "erro=incompleto": "Para ligar, preencha todos os valores desta recompensa.",
  "erro=participantes": "O mínimo de participantes tem de ser maior do que o número de premiados.",
  "erro=tipo": "Tipo de recompensa desconhecido.",
  "erro=geral": "Não foi possível (sem permissão ou erro na base de dados).",
};

const dataHora = new Intl.DateTimeFormat("pt-PT", { dateStyle: "medium", timeStyle: "short", timeZone: "Europe/Lisbon" });
const caixa = "min-h-11 w-28 rounded-lg border border-linha-forte bg-fundo px-3";

function Numero({ nome, rotulo, valor, min, max }: { nome: string; rotulo: string; valor: number | null; min: number; max: number }) {
  return (
    <label className="flex flex-col gap-1">
      <span className="text-sm text-texto-3">{rotulo}</span>
      <input name={nome} type="number" min={min} max={max} step={1} defaultValue={valor ?? ""} className={caixa} />
    </label>
  );
}

export default async function Recompensas({ params, searchParams }: PageProps<"/[lang]/admin/recompensas">) {
  const { lang } = await params;
  if (!hasLocale(lang)) notFound();
  const supabase = await exigirSuperAdmin();
  const q = await searchParams;
  const [cfg, dadas, eventos] = await Promise.all([
    supabase.rpc("recompensas_admin_config"),
    supabase.rpc("recompensas_lista_admin"),
    supabase.rpc("recompensas_eventos_admin"),
  ]);
  const configs = (cfg.data ?? []) as Config[];
  const lista = (dadas.data ?? []) as Dada[];
  const evs = (eventos.data ?? []) as Evento[];
  const chave = ["ok", "erro"].map((k) => (typeof q[k] === "string" ? `${k}=${q[k]}` : "")).find((m) => m in MENSAGENS);
  const n = typeof q.n === "string" && /^\d{1,6}$/.test(q.n) ? Number(q.n) : null;
  const msg = q.ok === "atribuidas" && n !== null ? `Atribuição feita: ${n} recompensa(s) dada(s).` : chave ? MENSAGENS[chave] : null;
  const botao = "min-h-11 cursor-pointer rounded-lg bg-botao px-4 text-white";
  return (
    <div className="mx-auto flex w-full max-w-5xl flex-col gap-5">
      <h1 className="font-titulo text-4xl font-bold">Recompensas e prémios</h1>
      <p className="text-texto-2">
        O que cada recompensa dá: só dias de acesso Pro grátis (como a beta), a começar quando acabar o que o piloto
        já tem (dias ganhos, beta ou o período já pago da subscrição). Se a subscrição renovar, os dias correm ao
        mesmo tempo que o novo período pago (crédito no Stripe fica para depois). Nada de dinheiro nem Stripe. Tudo vem desligado e sem valores: escolha os dias e os limites e ligue
        quando houver pagamentos reais. O servidor atribui de hora a hora (uma vez por pessoa e por evento), avisa o
        piloto no sino e mostra-lhe em «O meu plano». Cada mudança aqui fica na Auditoria.
      </p>
      <p className="rounded-lg border-l-4 border-cobre bg-superficie p-3">
        ⚠️ Enquanto os pagamentos estiverem em modo de teste, não ligue os convites: as subscrições de teste contavam
        como pagas. Riscos que ficam: contas falsas para chegar ao mínimo de participantes, o mesmo cartão ou PC em
        duas contas (ainda não temos esses dados) e voltas falsas plausíveis (a verificação só apanha o impossível).
      </p>
      {msg && <p role="status" className="rounded-cartao border border-linha bg-superficie p-3">{msg}</p>}
      {cfg.error ? (
        <p role="alert" className="text-vermelho-dado">Não foi possível ler a configuração.</p>
      ) : configs.map((c) => (
        <Cartao key={c.tipo} titulo={`${NOMES[c.tipo].titulo} — ${c.ligado ? "ligado" : "desligado"}`} idTitulo={`r-${c.tipo}`}>
          <p className="text-texto-2">{NOMES[c.tipo].texto}</p>
          {c.ligado && c.ligado_desde && (
            <p className="text-sm text-texto-3">
              Ligado desde {dataHora.format(new Date(c.ligado_desde))}
              {c.tipo !== "convite" && c.regras_desde ? `; regras atuais desde ${dataHora.format(new Date(c.regras_desde))}` : ""}.
            </p>
          )}
          <form action={definirRecompensa} className="flex flex-wrap items-end gap-3">
            <input type="hidden" name="lang" value={lang} />
            <input type="hidden" name="tipo" value={c.tipo} />
            <Numero nome="dias" rotulo="Dias de Pro (1–365)" valor={c.dias} min={1} max={365} />
            {c.tipo === "convite" ? (
              <>
                <Numero nome="pagos" rotulo="Dias pagos seguidos (14–90)" valor={c.dias_pagos_min} min={14} max={90} />
                <Numero nome="limite" rotulo="Máximo por pessoa em 30 dias (1–100)" valor={c.limite_30_dias} min={1} max={100} />
              </>
            ) : (
              <>
                <Numero nome="top" rotulo="Premiados: os N primeiros (1–10)" valor={c.top_n} min={1} max={10} />
                <Numero nome="min" rotulo="Mínimo de classificados (> N)" valor={c.min_participantes} min={2} max={10000} />
              </>
            )}
            <label className="flex min-h-11 items-center gap-2">
              <input type="checkbox" name="ligado" value="sim" defaultChecked={c.ligado} className="h-5 w-5" />
              <span>Ligado</span>
            </label>
            <button type="submit" className={botao}>Guardar</button>
          </form>
        </Cartao>
      ))}
      <Cartao titulo="Atribuir agora" idTitulo="atribuir">
        <p className="text-texto-2">Corre já o que o servidor faz de hora a hora. Com tudo desligado, não faz nada.</p>
        <form action={atribuirAgora}>
          <input type="hidden" name="lang" value={lang} />
          <button type="submit" className={botao}>Atribuir agora</button>
        </form>
      </Cartao>
      <Cartao titulo="Últimas recompensas dadas" idTitulo="dadas">
        {dadas.error ? <p role="alert">Não foi possível ler a lista.</p> : lista.length === 0 ? <p>Nenhuma ainda.</p> : (
          <div className="overflow-x-auto" tabIndex={0} role="region" aria-labelledby="dadas">
            <table className="w-full text-left text-sm tabular-nums">
              <thead>
                <tr className="border-b border-linha-forte">
                  <th scope="col" className="p-2">Quando</th>
                  <th scope="col" className="p-2">Piloto</th>
                  <th scope="col" className="p-2">Porquê</th>
                  <th scope="col" className="p-2 text-right">Dias</th>
                  <th scope="col" className="p-2">Pro até</th>
                </tr>
              </thead>
              <tbody>
                {lista.map((r, i) => (
                  <tr key={i} className="border-b border-linha">
                    <td className="p-2">{dataHora.format(new Date(r.criado_em))}</td>
                    <th scope="row" className="p-2 font-normal">{r.nome_publico}</th>
                    <td className="p-2">
                      {r.tipo === "convite" ? "Convite (convidado a pagar)"
                        : r.tipo === "campeonato" ? `${r.descricao ?? "Campeonato"}, ronda ${r.ronda}: ${r.posicao}.º`
                        : `Desafio de ${r.descricao ?? "?"}: ${r.posicao}.º`}
                    </td>
                    <td className="p-2 text-right">{r.dias}</td>
                    <td className="p-2">{dataHora.format(new Date(r.ate))}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        )}
      </Cartao>
      <Cartao titulo="Rondas e semanas decididas" idTitulo="eventos">
        {eventos.error ? <p role="alert">Não foi possível ler a lista.</p> : evs.length === 0 ? <p>Nenhuma ainda.</p> : (
          <ul className="flex flex-col gap-1 text-sm">
            {evs.map((e) => (
              <li key={`${e.tipo}-${e.ref}`}>
                {e.tipo === "campeonato" ? `Campeonato ${e.ref.replace(":", ", ronda ")}` : `Desafio n.º ${e.ref}`} —{" "}
                {e.participantes} classificados, {e.premiados} premiados
                {e.motivo === "poucos_participantes" ? " (sem prémios: poucos participantes)" : ""} ·{" "}
                {dataHora.format(new Date(e.decidido_em))}
              </li>
            ))}
          </ul>
        )}
      </Cartao>
    </div>
  );
}
