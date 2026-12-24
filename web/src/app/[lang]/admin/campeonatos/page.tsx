import type { Metadata } from "next";
import Link from "next/link";
import { notFound } from "next/navigation";
import { hasLocale } from "@/i18n/config";
import { exigirSuperAdmin } from "@/lib/admin";
import { type Campeonato, estadoCampeonato, MINIMO_REGIONAL, type Regiao, type Ronda } from "@/lib/campeonatos";
import { NIVEIS } from "@/lib/licenca";
import { carrosF1, rotuloCarro } from "@/lib/carros";
import { pistasF1, rotuloPista } from "@/lib/pistas";
import { tempoVolta } from "@/lib/tempos";
import { rotuloMotivos } from "@/lib/voltas-suspeitas";
import { Cartao } from "../../_painel/blocos";
import { apagarCampeonato, apagarRonda, criarCampeonato, definirRonda, fecharRondas } from "./acoes";

// Super Admin → Campeonatos (passo 4.8, PLANO §4.22): criar campeonatos por país, entre
// países ou por região (distrito, província, estado), o calendário de rondas (só antes de começar) e rever voltas suspeitas.
// Ferramenta interna: só em português.
export const metadata: Metadata = { robots: { index: false, follow: false } };

const CONDICOES: Record<string, string> = {
  seco: "Seco", "seco-quente": "Seco e quente", "chuva-fraca": "Chuva fraca", "chuva-forte": "Chuva forte",
};
const ESTADOS: Record<string, string> = {
  "sem-calendario": "Sem calendário", "por-comecar": "Por começar", "a-decorrer": "A decorrer", acabado: "Acabado",
};
const ERROS: Record<string, string> = {
  nome: "Nome com 3 a 80 caracteres.",
  jogo: "Jogo inválido.",
  carro: "Escolhe o carro.",
  paises: "Países: códigos de 2 letras separados por vírgulas (ex.: PT, ES).",
  regiao: "Num campeonato regional escreve só um país, o da região escolhida.",
  nivel: "Nível de licença inválido.",
  seguranca_minima: "Segurança mínima: inteiro de 0 a 100, ou vazio.",
  pontos: "Pontos: 1 a 50 números inteiros de 0 a 1000, pela ordem (ex.: 25, 18, 15).",
  pilotos_por_pais: "Pilotos que somam por país: 1 a 20.",
  numero: "Número da ronda: 1 a 50.",
  pista: "Escolhe a pista.",
  condicao: "Condição inválida.",
  inicio: "O início tem de ser no futuro (hora UTC).",
  fim: "O fim tem de ser depois do início, no máximo 31 dias depois.",
  tempo_minimo: "Tempo mínimo em segundos, entre 10 e 3600.",
  guardar: "Não foi possível guardar (sem permissão, país ou região desconhecidos, rondas sobrepostas, campeonato já começado ou serviço indisponível).",
  apagar: "Não foi possível apagar (sem permissão ou campeonato já começado).",
  fechar: "Não foi possível fechar as rondas.",
};
const OK: Record<string, string> = {
  criado: "Campeonato criado. Junta agora as rondas.", ronda: "Ronda guardada.", apagada: "Ronda apagada.", apagado: "Campeonato apagado.", fechadas: "Rondas acabadas fechadas.",
};
const campo = "min-h-11 rounded-lg border border-linha-forte bg-fundo px-3";
const botao = "min-h-11 w-fit cursor-pointer rounded-lg bg-botao px-4 text-white";
const botao2 = "min-h-11 w-fit cursor-pointer rounded-lg border border-linha-forte px-3";

// Países com a lista de regiões (os outros: em preparação).
const PAISES_REGIOES = ["PT", "ES", "BR"] as const;
type PilotosRegiao = { codigo: string; nome: string; pilotos: number | null };

type Contagem = { participantes: number; desqualificados: number; suspeitas: number };
type Suspeita = { numero: number; nome_publico: string; tempo_ms: number; quando: string; participante: boolean; motivos: unknown };

export default async function CampeonatosAdmin({ params, searchParams }: PageProps<"/[lang]/admin/campeonatos">) {
  const { lang } = await params;
  if (!hasLocale(lang)) notFound();
  const sp = await searchParams;
  const supabase = await exigirSuperAdmin();
  const agora = new Date();
  const [c, r, pf] = await Promise.all([
    supabase.from("campeonatos").select("id, nome, jogo, carro, paises, nivel, seguranca_minima, pontos, pilotos_por_pais, regiao")
      .order("id", { ascending: false }).limit(50),
    supabase.from("campeonato_rondas").select("campeonato_id, numero, pista, condicao, inicio, fim, tempo_minimo_ms").order("numero").limit(1000),
    supabase.rpc("campeonato_rondas_por_fechar"),
  ]);
  const [rg, ...porRegiao] = await Promise.all([
    supabase.from("regioes").select("pais, codigo, nome").order("pais").order("nome").limit(500),
    ...PAISES_REGIOES.map((p) => supabase.rpc("regioes_pilotos", { p_pais: p })),
  ]);
  const regioes = (rg.data ?? []) as Regiao[];
  const nomeRegiao = (pais: string, codigo: string | null) =>
    codigo ? regioes.find((x) => x.pais === pais && x.codigo === codigo)?.nome ?? codigo : null;
  const porFechar = (pf.data ?? []) as { campeonato_id: number; nome: string; numero: number; fim: string }[];
  const lista = (c.data ?? []) as Campeonato[];
  const rondas = (r.data ?? []) as Ronda[];
  const id = typeof sp.id === "string" && /^\d{1,18}$/.test(sp.id) ? Number(sp.id) : null;
  const atual = lista.find((x) => x.id === id) ?? null;
  const rondasAtual = atual ? rondas.filter((x) => x.campeonato_id === atual.id) : [];
  const comecou = rondasAtual.some((x) => Date.parse(x.inicio) <= agora.getTime());
  const [cont, rev] = atual
    ? await Promise.all([
      supabase.rpc("campeonato_contagens", { p_id: atual.id }),
      supabase.rpc("campeonato_revisao", { p_id: atual.id }),
    ])
    : [null, null];
  const contagem = (cont?.data as Contagem[] | null)?.[0] ?? null;
  const suspeitas = (rev?.data ?? []) as Suspeita[];
  const erro = typeof sp.erro === "string" ? ERROS[sp.erro] : undefined;
  const ok = typeof sp.ok === "string" ? OK[sp.ok] : undefined;
  const quando = new Intl.DateTimeFormat("pt-PT", { dateStyle: "short", timeStyle: "short", timeZone: "UTC" });
  const pista = (p: string) => rotuloPista(p, "Pista {id}", "pt");
  return (
    <div className="mx-auto flex w-full max-w-6xl flex-col gap-5">
      <h1 className="font-titulo text-4xl font-bold">Campeonatos</h1>
      <p className="text-texto-2">
        Campeonatos por país (um país), entre países (dois ou mais) ou por região (um país e uma região: distrito, província
        ou estado). Só entra quem tem a morada num dos países e, nos regionais, na região (a região escrita na morada tem de
        bater com a lista oficial). Num regional com menos de {MINIMO_REGIONAL} participantes cada piloto só vê a sua linha. Cada ronda
        conta a melhor volta de cada piloto, com as regras do desafio semanal. As rondas só se mudam antes de o campeonato
        começar e não se podem sobrepor. Cada ronda fecha até 15 minutos depois de acabar (pg_cron): a partir daí o
        resultado não muda. Horas em UTC. Sem prémios por agora.
      </p>
      <div aria-live="polite">
        {erro && <p role="alert" className="rounded-cartao border border-vermelho-dado p-3">{erro}</p>}
        {ok && <p role="status" className="rounded-cartao border border-linha p-3">{ok}</p>}
      </div>
      {(c.error || r.error || pf.error || rg.error) && <p role="alert" className="text-vermelho-dado">Não foi possível ler os campeonatos.</p>}
      {porFechar.length > 0 && (
        <section role="alert" className="flex flex-col gap-2 rounded-cartao border border-vermelho-dado p-3">
          <p>
            Rondas acabadas há mais de uma hora e ainda por fechar (o pg_cron pode não estar a correr):{" "}
            {porFechar.map((x) => `${x.nome}, ronda ${x.numero}`).join("; ")}.
          </p>
          <form action={fecharRondas}>
            <input type="hidden" name="lang" value={lang} />
            <button type="submit" className={botao2}>Fechar agora</button>
          </form>
        </section>
      )}

      {atual ? (
        <>
          <p><Link href={`/${lang}/admin/campeonatos`} className="underline">Todos os campeonatos</Link></p>
          <Cartao titulo={atual.nome} idTitulo="atual">
            <p>
              {ESTADOS[estadoCampeonato(rondasAtual, agora)]} · {atual.paises.join(", ")}
              {atual.regiao && <> · região {nomeRegiao(atual.paises[0], atual.regiao)}</>} · carro {rotuloCarro(atual.carro, "pt", atual.jogo)}
              {atual.nivel && <> · só {atual.nivel}</>}
              {atual.seguranca_minima !== null && <> · segurança mínima {atual.seguranca_minima}</>}
              {" "}· pontos {atual.pontos.join(", ")} · {atual.pilotos_por_pais} por país
            </p>
            {cont?.error ? (
              <p role="alert" className="text-vermelho-dado">Não foi possível ler as contagens.</p>
            ) : contagem && (
              <p>{contagem.participantes} participantes · {contagem.desqualificados} sem pontuar agora (segurança ou morada noutro país{atual.regiao ? " ou região" : ""}) · {contagem.suspeitas} voltas suspeitas</p>
            )}
            {!comecou && (
              <form action={apagarCampeonato}>
                <input type="hidden" name="lang" value={lang} />
                <input type="hidden" name="campeonato" value={atual.id} />
                <button type="submit" className={botao2}>Apagar o campeonato</button>
              </form>
            )}
          </Cartao>

          <Cartao titulo="Rondas" idTitulo="rondas">
            {rondasAtual.length === 0 ? <p>Ainda sem rondas.</p> : (
              <ul className="flex flex-col gap-2 text-sm">
                {rondasAtual.map((x) => (
                  <li key={x.numero} className="flex flex-wrap items-center gap-3">
                    <span>Ronda {x.numero}: {pista(x.pista)} · {CONDICOES[x.condicao] ?? x.condicao} · {quando.format(new Date(x.inicio))} – {quando.format(new Date(x.fim))} UTC · mínimo {tempoVolta(x.tempo_minimo_ms, ",")}</span>
                    {!comecou && (
                      <form action={apagarRonda}>
                        <input type="hidden" name="lang" value={lang} />
                        <input type="hidden" name="campeonato" value={atual.id} />
                        <input type="hidden" name="numero" value={x.numero} />
                        <button type="submit" className={botao2} aria-label={`Apagar a ronda ${x.numero}`}>Apagar</button>
                      </form>
                    )}
                  </li>
                ))}
              </ul>
            )}
            {comecou ? (
              <p className="text-sm text-texto-3">O campeonato já começou: o calendário já não muda.</p>
            ) : (
              <form action={definirRonda} className="flex flex-col gap-3 border-t border-linha pt-3">
                <input type="hidden" name="lang" value={lang} />
                <input type="hidden" name="campeonato" value={atual.id} />
                <div className="flex flex-wrap gap-4">
                  <label className="flex flex-col gap-1">N.º
                    <input name="numero" inputMode="numeric" required defaultValue={rondasAtual.length + 1} className={`${campo} w-20`} />
                  </label>
                  <label className="flex flex-col gap-1">Pista (F1 25)
                    <select name="pista" required className={campo}>
                      {pistasF1("pt").map((p) => <option key={p.id} value={`pista:${p.id}`}>{p.nome}</option>)}
                    </select>
                  </label>
                  <label className="flex flex-col gap-1">Condições
                    <select name="condicao" required className={campo}>
                      {Object.entries(CONDICOES).map(([k, v]) => <option key={k} value={k}>{v}</option>)}
                    </select>
                  </label>
                  <label className="flex flex-col gap-1">Início (UTC)
                    <input type="datetime-local" name="inicio" required className={campo} />
                  </label>
                  <label className="flex flex-col gap-1">Fim (UTC)
                    <input type="datetime-local" name="fim" required className={campo} />
                  </label>
                  <label className="flex flex-col gap-1">Tempo mínimo (s)
                    <input name="tempo_minimo" inputMode="decimal" required placeholder="ex.: 100,5" className={campo} />
                  </label>
                </div>
                <p className="text-sm text-texto-3">Com um número que já existe, a ronda é substituída.</p>
                <button type="submit" className={botao}>Guardar a ronda</button>
              </form>
            )}
          </Cartao>

          <Cartao titulo="Voltas suspeitas" idTitulo="revisao">
            {rev?.error ? <p role="alert" className="text-vermelho-dado">Não foi possível ler as voltas suspeitas.</p>
              : suspeitas.length === 0 ? <p>Nenhuma.</p> : (
                <ul className="flex flex-col gap-1 text-sm">
                  {suspeitas.map((s, i) => (
                    <li key={i}>Ronda {s.numero} · {s.nome_publico} · <span className="tabular-nums">{tempoVolta(s.tempo_ms, ",")}</span> · {quando.format(new Date(s.quando))} UTC{s.participante ? " · participante" : ""}{rotuloMotivos(s.motivos) && ` · ${rotuloMotivos(s.motivos)}`}</li>
                  ))}
                </ul>
              )}
            <p className="text-sm text-texto-3">Estas voltas não contam (abaixo do tempo mínimo ou a falhar a verificação de plausibilidade). Por agora não há forma de as aprovar à mão. Os limites da verificação são uma proposta, a afinar com voltas reais; uma volta suspeita não mexe na licença do piloto.</p>
          </Cartao>
        </>
      ) : (
        <>
          <Cartao titulo="Novo campeonato" idTitulo="novo">
            <form action={criarCampeonato} className="flex flex-col gap-3">
              <input type="hidden" name="lang" value={lang} />
              <input type="hidden" name="jogo" value="f1-25" />
              <div className="flex flex-wrap gap-4">
                <label className="flex flex-col gap-1">Nome
                  <input name="nome" required minLength={3} maxLength={80} className={campo} />
                </label>
                <label className="flex flex-col gap-1">Países
                  <input name="paises" required placeholder="PT, ES" className={campo} />
                </label>
                <label className="flex flex-col gap-1">Região (opcional, só com um país)
                  <select name="regiao" defaultValue="" className={campo}>
                    <option value="">Sem região</option>
                    {PAISES_REGIOES.map((p) => (
                      <optgroup key={p} label={p}>
                        {regioes.filter((x) => x.pais === p).map((x) => (
                          <option key={x.codigo} value={`${p}:${x.codigo}`}>{p} · {x.nome}</option>
                        ))}
                      </optgroup>
                    ))}
                  </select>
                </label>
                <label className="flex flex-col gap-1">Carro
                  <select name="carro" required defaultValue="f1" className={campo}>
                    {carrosF1("pt").map((c) => <option key={c.id} value={c.id}>{c.nome}</option>)}
                  </select>
                </label>
                <label className="flex flex-col gap-1">Nível de licença
                  <select name="nivel" defaultValue="" className={campo}>
                    <option value="">Todos</option>
                    {NIVEIS.map((n) => <option key={n} value={n}>{n}</option>)}
                  </select>
                </label>
                <label className="flex flex-col gap-1">Segurança mínima (0–100)
                  <input name="seguranca_minima" inputMode="numeric" placeholder="vazio = sem" className={campo} />
                </label>
                <label className="flex flex-col gap-1">Pontos por lugar
                  <input name="pontos" required defaultValue="25, 18, 15, 12, 10, 8, 6, 4, 2, 1" className={campo} />
                </label>
                <label className="flex flex-col gap-1">Pilotos que somam por país (não conta nos regionais)
                  <input name="pilotos_por_pais" inputMode="numeric" required defaultValue="3" className={`${campo} w-24`} />
                </label>
              </div>
              <button type="submit" className={botao}>Criar</button>
            </form>
          </Cartao>
          <Cartao titulo="Pilotos por região" idTitulo="regioes">
            <p className="text-sm text-texto-3">
              Quantos pilotos têm a morada em cada região (a região escrita tem de bater com a lista). Abaixo de {MINIMO_REGIONAL}
              {" "}não se mostra o número. Outros países: em preparação.
            </p>
            {PAISES_REGIOES.map((p, i) => {
              const res = porRegiao[i];
              const linhas = ((res?.data ?? []) as PilotosRegiao[]).filter((x) => x.pilotos !== null);
              return (
                <details key={p}>
                  <summary className="cursor-pointer">{p}: {res?.error ? "não foi possível ler" : `${linhas.length} regiões com ${MINIMO_REGIONAL} ou mais pilotos`}</summary>
                  {linhas.length > 0 && (
                    <ul className="flex flex-col gap-1 pt-2 text-sm">
                      {linhas.map((x) => <li key={x.codigo}>{x.nome}: <span className="tabular-nums">{x.pilotos}</span></li>)}
                    </ul>
                  )}
                </details>
              );
            })}
          </Cartao>
          <Cartao titulo="Campeonatos" idTitulo="lista">
            {lista.length === 0 ? <p>Ainda não há campeonatos.</p> : (
              <ul className="flex flex-col gap-2">
                {lista.map((x) => (
                  <li key={x.id}>
                    <Link href={`/${lang}/admin/campeonatos?id=${x.id}`} className="underline">{x.nome}</Link>
                    {" "}· {ESTADOS[estadoCampeonato(rondas.filter((y) => y.campeonato_id === x.id), agora)]} · {x.paises.join(", ")}
                    {x.regiao && <> · {nomeRegiao(x.paises[0], x.regiao)}</>}
                  </li>
                ))}
              </ul>
            )}
          </Cartao>
        </>
      )}
    </div>
  );
}
