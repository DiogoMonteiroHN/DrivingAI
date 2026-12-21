import type { Metadata } from "next";
import { notFound } from "next/navigation";
import { hasLocale } from "@/i18n/config";
import { exigirSuperAdmin } from "@/lib/admin";
import { REGISTO_LINGUAS } from "@/i18n/linguas";
import prontidao from "@/i18n/prontidao.json";
import { avisos, exigeProntidao, faltas, type Prontidao } from "@/lib/prontidao-linguas";
import { nomes } from "@/lib/linguas-pedidas";
import { Cartao } from "../../_painel/blocos";
import { criarLingua, definirEstado } from "./acoes";

// Super Admin → Línguas (PLANO §4.32, passo 6.7): o registo das línguas (estado de cada uma)
// e os pedidos dos pilotos, para decidir a próxima língua a preparar.
// Ferramenta interna: só em português.
export const metadata: Metadata = { robots: { index: false, follow: false } };

type Lingua = { codigo: string; caminho: string; nome: string; estado: string };

const ESTADOS: Record<string, string> = { "em-preparacao": "Em preparação", beta: "Beta", ativa: "Ativa" };

const MENSAGENS: Record<string, { texto: string; erro: boolean }> = {
  "ok=criada": { texto: "Língua criada, em preparação.", erro: false },
  "ok=estado": { texto: "Estado guardado. O site mostra-o no máximo 1 minuto depois.", erro: false },
  "erro=criar": { texto: "A língua não foi criada (código pt-PT, caminho de 2 letras, nome).", erro: true },
  "erro=repetida": { texto: "Já existe uma língua com esse código ou caminho.", erro: true },
  "erro=estado": { texto: "O estado não foi guardado.", erro: true },
  "erro=incompleta": { texto: "A língua ainda não está pronta para abrir: vê o que falta na lista.", erro: true },
};

type Linha = { lingua: string; pais: string; pedidos: number; pagos: number; ultimo: string; comentarios: string[] | null };

export default async function LinguasPedidas({ params, searchParams }: PageProps<"/[lang]/admin/linguas">) {
  const { lang } = await params;
  if (!hasLocale(lang)) notFound();
  const supabase = await exigirSuperAdmin();
  const q = await searchParams;
  const [{ data, error }, { data: dl, error: el }, { data: dv, error: ev }] = await Promise.all([
    supabase.rpc("linguas_pedidas"),
    supabase.from("linguas").select("codigo, caminho, nome, estado").order("codigo"),
    supabase.from("voz_config").select("lingua"),
  ]);
  const comVoz = new Set(((dv ?? []) as { lingua: string }[]).map((v) => v.lingua));
  const linhas = (data ?? []) as Linha[];
  const linguas = (dl ?? []) as Lingua[];
  const noSite = new Set<string>(REGISTO_LINGUAS.map((l) => l.codigo));
  const falta = Object.fromEntries(linguas.map((l) => [l.codigo, faltas(prontidao as Prontidao, l.codigo, comVoz.has(l.codigo))]));
  const msg = Object.entries(MENSAGENS).find(([k]) => {
    const [a, b] = k.split("=");
    return q[a] === b;
  })?.[1];
  const campo = "min-h-11 rounded-lg border border-linha-forte bg-fundo px-3";
  const botao = "min-h-11 cursor-pointer rounded-lg border border-linha-forte px-4 hover:bg-superficie-2";
  const n = nomes("pt-PT");
  const quando = new Intl.DateTimeFormat("pt-PT", { dateStyle: "short", timeZone: "Europe/Lisbon" });
  return (
    <div className="mx-auto flex w-full max-w-6xl flex-col gap-5">
      <h1 className="font-titulo text-4xl font-bold">Línguas</h1>
      {msg && <p role={msg.erro ? "alert" : "status"} className={msg.erro ? "text-vermelho-dado" : "rounded-cartao border border-linha bg-superficie p-3"}>{msg.texto}</p>}

      <section aria-labelledby="registo" className="flex flex-col gap-3">
        <h2 id="registo" className="font-titulo text-2xl font-bold">Registo</h2>
        <p className="text-texto-2">
          Em preparação: não aparece no site e não se escolhe no registo (já pode ter voz). Beta e ativa: aparece
          no seletor, escolhe-se no registo e deixa de se poder pedir. Só se sobe de estado com a língua pronta (descer passa sempre):
          a lista de cada uma vem do repositório (scripts/prontidao-linguas.py, no último deploy) e da voz da
          conversa. A revisão por um nativo não se verifica sozinha: confirma o guia docs/localizacao/NOVA-LINGUA.md.
        </p>
        {el ? (
          <p role="alert" className="text-vermelho-dado">Não foi possível ler as línguas.</p>
        ) : (
          <Cartao>
            <ul className="flex flex-col divide-y divide-linha">
              {linguas.map((l) => (
                <li key={l.codigo} className="flex flex-wrap items-center justify-between gap-3 py-3">
                  <div className="flex flex-col">
                    <span className="font-semibold" lang={l.codigo}>{l.nome}</span>
                    <span className="text-sm text-texto-3">
                      {l.codigo} · /{l.caminho} · {ESTADOS[l.estado] ?? l.estado}
                      {!noSite.has(l.codigo) && " · sem textos no site (não aparece, mesmo ativa)"}
                    </span>
                    {ev ? (
                      <span className="text-sm text-vermelho-dado">Não foi possível ler a voz da conversa: sem ela não se pode abrir.</span>
                    ) : falta[l.codigo].length === 0 ? (
                      <span className="text-sm text-texto-2">Pronta para abrir.</span>
                    ) : (
                      <ul className="list-disc pl-5 text-sm text-texto-2" aria-label={`O que falta em ${l.nome}`}>
                        {falta[l.codigo].map((f) => <li key={f}>{f}</li>)}
                      </ul>
                    )}
                    {avisos(prontidao as Prontidao, l.codigo).map((a) => (
                      <span key={a} className="text-sm text-texto-3">Aviso (não impede abrir): {a}</span>
                    ))}
                  </div>
                  <form action={definirEstado} className="flex items-end gap-2">
                    <input type="hidden" name="lang" value={lang} />
                    <input type="hidden" name="codigo" value={l.codigo} />
                    <label className="flex flex-col gap-1">
                      <span className="text-sm text-texto-3">Estado de {l.nome}</span>
                      <select name="estado" defaultValue={l.estado} className={campo}>
                        {Object.entries(ESTADOS).map(([v, t]) => (
                          <option key={v} value={v} disabled={exigeProntidao(v, l.estado) && (ev !== null || falta[l.codigo].length > 0)}>
                            {t}
                          </option>
                        ))}
                      </select>
                    </label>
                    <button type="submit" className={botao}>Guardar</button>
                  </form>
                </li>
              ))}
            </ul>
          </Cartao>
        )}
        <Cartao>
          <form action={criarLingua} className="flex flex-col gap-3">
            <h3 className="font-titulo text-xl font-bold">Juntar uma língua</h3>
            <input type="hidden" name="lang" value={lang} />
            <div className="flex flex-wrap gap-3">
              <label className="flex flex-col gap-1">
                <span className="text-sm text-texto-3">Código (ex.: fr-FR)</span>
                <input name="codigo" required pattern="[a-z]{2}-[A-Z]{2}" maxLength={5} className={campo} />
              </label>
              <label className="flex flex-col gap-1">
                <span className="text-sm text-texto-3">Caminho do site (ex.: fr)</span>
                <input name="caminho" required pattern="[a-z]{2}" maxLength={2} className={campo} />
              </label>
              <label className="flex flex-col gap-1">
                <span className="text-sm text-texto-3">Nome na própria língua (ex.: Français)</span>
                <input name="nome" required maxLength={60} className={campo} />
              </label>
            </div>
            <button type="submit" className={`${botao} w-fit`}>Juntar, em preparação</button>
          </form>
        </Cartao>
      </section>

      <h2 id="titulo" className="font-titulo text-2xl font-bold">Línguas pedidas</h2>
      <p className="text-texto-2">Pedidos dos pilotos (um por língua e país), os mais pedidos primeiro. &quot;Pagos&quot; = pedidos de quem tem o plano Pro ou Equipa.</p>
      {error && <p role="alert" className="text-vermelho-dado">Não foi possível ler os pedidos.</p>}
      {linhas.length === 0 && !error ? (
        <p>Ainda não há pedidos.</p>
      ) : (
        <Cartao>
          <div className="overflow-x-auto" tabIndex={0} role="region" aria-labelledby="titulo">
            <table className="w-full text-left text-sm" aria-labelledby="titulo">
              <thead>
                <tr className="border-b border-linha-forte">
                  <th scope="col" className="p-2">Língua</th>
                  <th scope="col" className="p-2">País</th>
                  <th scope="col" className="p-2 text-right">Pedidos</th>
                  <th scope="col" className="p-2 text-right">Pagos</th>
                  <th scope="col" className="p-2">Último</th>
                  <th scope="col" className="p-2">Comentários recentes</th>
                </tr>
              </thead>
              <tbody>
                {linhas.map((l) => (
                  <tr key={`${l.lingua}-${l.pais}`} className="border-b border-linha align-top">
                    <th scope="row" className="p-2 font-normal">{n.lingua(l.lingua)}</th>
                    <td className="p-2">{n.pais(l.pais)}</td>
                    <td className="p-2 text-right tabular-nums">{l.pedidos}</td>
                    <td className="p-2 text-right tabular-nums">{l.pagos}</td>
                    <td className="p-2 whitespace-nowrap">{quando.format(new Date(l.ultimo))}</td>
                    <td className="p-2 break-words">
                      {(l.comentarios ?? []).map((c, i) => <p key={i} className="text-texto-2">«{c}»</p>)}
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        </Cartao>
      )}
    </div>
  );
}
