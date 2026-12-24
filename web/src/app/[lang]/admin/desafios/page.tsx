import type { Metadata } from "next";
import { notFound } from "next/navigation";
import { hasLocale } from "@/i18n/config";
import { exigirSuperAdmin } from "@/lib/admin";
import { CONDICOES_DESAFIO, type DesafioSemanal, janela, segundaDe } from "@/lib/desafio-semanal";
import { carrosF1, rotuloCarro } from "@/lib/carros";
import { pistasF1, rotuloPista } from "@/lib/pistas";
import { tempoVolta } from "@/lib/tempos";
import { rotuloMotivos } from "@/lib/voltas-suspeitas";
import { Cartao } from "../../_painel/blocos";
import { apagarDesafio, definirDesafio } from "./acoes";

// Super Admin → Desafios semanais (passo 4.9, PLANO §4.23): escolher a pista, o carro e as
// condições de cada semana, antes de começar, e rever as voltas suspeitas (abaixo do tempo
// mínimo). Ferramenta interna: só em português.
export const metadata: Metadata = { robots: { index: false, follow: false } };

const CONDICOES: Record<string, string> = {
  seco: "Seco", "seco-quente": "Seco e quente", "chuva-fraca": "Chuva fraca", "chuva-forte": "Chuva forte",
};
const ERROS: Record<string, string> = {
  semana: "A semana tem de ser uma segunda-feira que ainda não começou.",
  jogo: "Jogo inválido.",
  pista: "Escolhe a pista.",
  carro: "Escolhe o carro.",
  condicao: "Condição inválida.",
  tempo_minimo: "Tempo mínimo em segundos, entre 10 e 3600.",
  guardar: "Não foi possível guardar (sem permissão, semana já começada ou serviço indisponível).",
  apagar: "Não foi possível apagar (sem permissão ou semana já começada).",
};
const campo = "min-h-11 rounded-lg border border-linha-forte bg-fundo px-3";

type Contagem = { participantes: number; voltas: number; suspeitas: number };
type Suspeita = { nome_publico: string; tempo_ms: number; quando: string; participante: boolean; motivos: unknown };

export default async function DesafiosAdmin({ params, searchParams }: PageProps<"/[lang]/admin/desafios">) {
  const { lang } = await params;
  if (!hasLocale(lang)) notFound();
  const sp = await searchParams;
  const supabase = await exigirSuperAdmin();
  const agora = new Date();
  const esta = segundaDe(agora);
  const { data, error } = await supabase.from("desafios_semanais")
    .select("id, semana, jogo, pista, carro, condicao, tempo_minimo_ms")
    .order("semana", { ascending: false }).limit(20);
  const lista = (data ?? []) as DesafioSemanal[];
  const comecados = lista.filter((x) => x.semana <= esta).slice(0, 4);
  const contagens = new Map<number, Contagem>();
  let falhouContagem = false;
  await Promise.all(comecados.map(async (x) => {
    const { data: c, error: e } = await supabase.rpc("desafio_semanal_contagens", { p_desafio: x.id });
    falhouContagem ||= !!e;
    const linha = (c as Contagem[] | null)?.[0];
    if (linha) contagens.set(x.id, linha);
  }));
  const rev = Number(sp.rev);
  const revisto = comecados.find((x) => x.id === rev) ?? null;
  const leitura = revisto ? await supabase.rpc("desafio_semanal_revisao", { p_desafio: revisto.id }) : null;
  const suspeitas = (leitura?.data ?? []) as Suspeita[];
  const quando = new Intl.DateTimeFormat("pt-PT", { dateStyle: "short", timeStyle: "short", timeZone: "UTC" });
  const proxima = segundaDe(new Date(agora.getTime() + 7 * 86_400_000));
  const erro = typeof sp.erro === "string" ? ERROS[sp.erro] : undefined;
  const pista = (p: string) => rotuloPista(p, "Pista {id}", "pt");
  return (
    <div className="mx-auto flex w-full max-w-6xl flex-col gap-5">
      <h1 id="titulo" className="font-titulo text-4xl font-bold">Desafios semanais</h1>
      <p className="text-texto-2">
        Cada semana (segunda a segunda, hora UTC) tem uma pista, um carro e umas condições para todos. Só se escolhem
        semanas que ainda não começaram; depois de começar, o desafio não muda. Voltas abaixo do tempo mínimo ou que falham a verificação de
        plausibilidade (setores, velocidade média, ficheiro da telemetria) não contam e aparecem aqui para rever. Sem prémios por agora.
      </p>
      <div aria-live="polite">
        {erro && <p role="alert" className="rounded-cartao border border-vermelho-dado p-3">{erro}</p>}
        {sp.ok === "guardado" && <p role="status" className="rounded-cartao border border-linha p-3">Desafio guardado.</p>}
        {sp.ok === "apagado" && <p role="status" className="rounded-cartao border border-linha p-3">Desafio apagado.</p>}
      </div>
      {error && <p role="alert" className="text-vermelho-dado">Não foi possível ler os desafios.</p>}
      {falhouContagem && <p role="alert" className="text-vermelho-dado">Não foi possível ler algumas contagens (aparecem com —).</p>}

      <Cartao titulo="Escolher o desafio de uma semana" idTitulo="novo">
        <form action={definirDesafio} className="flex flex-col gap-3">
          <input type="hidden" name="lang" value={lang} />
          <input type="hidden" name="jogo" value="f1-25" />
          <div className="flex flex-wrap gap-4">
            <label className="flex flex-col gap-1">
              Semana (segunda-feira)
              <input type="date" name="semana" defaultValue={proxima} required className={campo} />
            </label>
            <label className="flex flex-col gap-1">
              Pista (F1 25)
              <select name="pista" required className={campo}>
                {pistasF1("pt").map((p) => <option key={p.id} value={`pista:${p.id}`}>{p.nome}</option>)}
              </select>
            </label>
            <label className="flex flex-col gap-1">
              Carro
              <select name="carro" defaultValue="f1" required className={campo}>
                {carrosF1("pt").map((c) => <option key={c.id} value={c.id}>{c.nome}</option>)}
              </select>
            </label>
            <label className="flex flex-col gap-1">
              Condições
              <select name="condicao" required className={campo}>
                {CONDICOES_DESAFIO.map((c) => <option key={c} value={c}>{CONDICOES[c]}</option>)}
              </select>
            </label>
            <label className="flex flex-col gap-1">
              Tempo mínimo (s)
              <input name="tempo_minimo" inputMode="decimal" required placeholder="ex.: 100,5" className={campo} />
            </label>
          </div>
          <p className="text-sm text-texto-3">Se a semana já tiver desafio (e ainda não tiver começado), é substituído.</p>
          <button type="submit" className="min-h-11 w-fit cursor-pointer rounded-lg bg-botao px-4 text-white">Guardar</button>
        </form>
      </Cartao>

      <Cartao titulo="Desafios" idTitulo="lista">
        {lista.length === 0 ? (
          <p>Ainda não há desafios.</p>
        ) : (
          <div className="relative overflow-x-auto" tabIndex={0} role="region" aria-labelledby="lista">
            <table className="w-full text-left text-sm">
              <thead>
                <tr className="border-b border-linha-forte">
                  <th scope="col" className="p-2">Semana</th>
                  <th scope="col" className="p-2">Pista</th>
                  <th scope="col" className="p-2">Carro</th>
                  <th scope="col" className="p-2">Condições</th>
                  <th scope="col" className="p-2 text-right">Mínimo</th>
                  <th scope="col" className="p-2 text-right">Participantes</th>
                  <th scope="col" className="p-2 text-right">Voltas</th>
                  <th scope="col" className="p-2 text-right">Suspeitas</th>
                  <th scope="col" className="p-2"><span className="sr-only">Ações</span></th>
                </tr>
              </thead>
              <tbody>
                {lista.map((x) => {
                  const futuro = janela(x.semana).inicio.getTime() > agora.getTime();
                  const c = contagens.get(x.id);
                  return (
                    <tr key={x.id} className="border-b border-linha align-top">
                      <th scope="row" className="p-2 font-normal whitespace-nowrap">{x.semana}{x.semana === esta && " (esta)"}</th>
                      <td className="p-2">{pista(x.pista)}</td>
                      <td className="p-2">{rotuloCarro(x.carro, "pt", x.jogo)}</td>
                      <td className="p-2">{CONDICOES[x.condicao] ?? x.condicao}</td>
                      <td className="p-2 text-right tabular-nums">{tempoVolta(x.tempo_minimo_ms, ",")}</td>
                      <td className="p-2 text-right tabular-nums">{c?.participantes ?? "—"}</td>
                      <td className="p-2 text-right tabular-nums">{c?.voltas ?? "—"}</td>
                      <td className="p-2 text-right tabular-nums">
                        {c && c.suspeitas > 0 ? <a className="underline" href={`/${lang}/admin/desafios?rev=${x.id}#revisao`}>{c.suspeitas}</a> : c?.suspeitas ?? "—"}
                      </td>
                      <td className="p-2">
                        {futuro && (
                          <form action={apagarDesafio}>
                            <input type="hidden" name="lang" value={lang} />
                            <input type="hidden" name="semana" value={x.semana} />
                            <button type="submit" className="min-h-11 cursor-pointer rounded-lg border border-linha-forte px-3">Apagar</button>
                          </form>
                        )}
                      </td>
                    </tr>
                  );
                })}
              </tbody>
            </table>
          </div>
        )}
        <p className="text-sm text-texto-3">Contagens só das 4 semanas mais recentes já começadas. &quot;Voltas&quot; = voltas que contam, de quem entrou. Conta a hora a que cada volta chegou: uma volta enviada depois do fim da semana (ex.: a app estava sem internet) não conta.</p>
      </Cartao>

      {revisto && (
        <Cartao titulo={`Voltas suspeitas — semana de ${revisto.semana}`} idTitulo="revisao">
          {leitura?.error ? (
            <p role="alert" className="text-vermelho-dado">Não foi possível ler as voltas suspeitas.</p>
          ) : suspeitas.length === 0 ? (
            <p>Nenhuma.</p>
          ) : (
            <ul className="flex flex-col gap-1 text-sm">
              {suspeitas.map((s, i) => (
                <li key={i}>
                  {s.nome_publico} · <span className="tabular-nums">{tempoVolta(s.tempo_ms, ",")}</span> · {quando.format(new Date(s.quando))} UTC
                  {s.participante ? " · entrou no desafio" : ""}
                  {rotuloMotivos(s.motivos) && ` · ${rotuloMotivos(s.motivos)}`}
                </li>
              ))}
            </ul>
          )}
          <p className="text-sm text-texto-3">Estas voltas não contam. Por agora não há forma de as aprovar à mão: se o mínimo estiver mal escolhido, ajusta-o no próximo desafio. Os limites da verificação são uma proposta, a afinar com voltas reais. Uma volta suspeita não mexe na licença do piloto.</p>
        </Cartao>
      )}
    </div>
  );
}
