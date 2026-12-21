import { notFound } from "next/navigation";
import { Download, Film, Star, Trash2 } from "lucide-react";
import { FUSO, hasLocale, HTML_LANG } from "@/i18n/config";
import { getDictionary } from "@/i18n/dictionaries";
import { exigirConta } from "@/lib/conta";
import { caminhoClip, eMomento, espacoQueManda, inicioJanelaReservas, percentagem, tamanho } from "@/lib/clips";
import { COR_MODULO, TRACO } from "../../_painel/icones";
import { apagarClip, favoritoClip } from "./acoes";

type Clip = {
  id: string;
  user_id: string;
  momento: string;
  tamanho_bytes: number;
  duracao_ms: number;
  gravado_em: string;
  favorito: boolean;
};
type PorResolver = { id: string; user_id: string; momento: string; created_at: string; tamanho_bytes: number };
type Espaco = {
  plano: string;
  limite_bytes: number;
  usado_bytes: number;
  equipa_limite_bytes: number | null;
  equipa_usado_bytes: number | null;
};

/** Os links para ver e descarregar valem pouco tempo (criados aqui, no servidor). */
const VALIDADE_S = 10 * 60;
/** Clips por página (todos se veem, página a página). */
const POR_PAGINA = 50;
const MB10 = 10 * 1024 * 1024;

// Os clips dos melhores momentos (PLANO §4.27, passo 1.14): só o próprio vê; ver,
// descarregar, marcar como favorito e apagar. Partilhar fica para depois.
export default async function MeusClips({ params, searchParams }: PageProps<"/[lang]/conta/clips">) {
  const { lang } = await params;
  if (!hasLocale(lang)) notFound();
  const d = await getDictionary(lang);
  const t = d.conta.clips;
  const q = await searchParams;
  const conta = await exigirConta(lang, `/${lang}/conta/clips`);
  let clips: Clip[] = [];
  let espaco: Espaco | null = null;
  let ver = new Map<string, string>();
  let descarregar = new Map<string, string>();
  let falhou = false;
  let total = 0;
  let aCaminho = 0;
  let porResolver: PorResolver[] = [];
  const pagina = Math.max(0, Math.min(10_000, Number.parseInt(String(q.pagina ?? "0"), 10) || 0));
  if (conta) {
    const [lista, esp, reservados, resolver] = await Promise.all([
      conta.supabase
        .from("clips")
        .select("id, user_id, momento, tamanho_bytes, duracao_ms, gravado_em, favorito", { count: "exact" })
        .eq("estado", "enviado")
        .order("gravado_em", { ascending: false })
        .order("id")
        .range(pagina * POR_PAGINA, pagina * POR_PAGINA + POR_PAGINA - 1),
      conta.supabase.rpc("meu_espaco_clips"),
      // Reservas que ainda contam (as com mais de 3 h sem ficheiro já não contam: ver a migração).
      conta.supabase
        .from("clips")
        .select("id", { count: "exact", head: true })
        .eq("estado", "reservado")
        .gt("created_at", inicioJanelaReservas()),
      conta.supabase.rpc("meus_ficheiros_por_resolver"),
    ]);
    porResolver = (resolver.data ?? []) as PorResolver[];
    falhou = !!lista.error;
    clips = (lista.data ?? []) as Clip[];
    total = lista.count ?? clips.length;
    aCaminho = reservados.count ?? 0;
    espaco = ((esp.data ?? []) as Espaco[])[0] ?? null;
    const caminhos = clips.map((c) => caminhoClip(c.user_id, c.id)).filter((c): c is string => !!c);
    if (caminhos.length) {
      const bucket = conta.supabase.storage.from("clips");
      const [v, dl] = await Promise.all([
        bucket.createSignedUrls(caminhos, VALIDADE_S),
        bucket.createSignedUrls(caminhos, VALIDADE_S, { download: true }),
      ]);
      const mapa = (r: typeof v) =>
        new Map((r.data ?? []).flatMap((x) => (x.path && x.signedUrl && !x.error ? [[x.path, x.signedUrl] as const] : [])));
      ver = mapa(v);
      descarregar = mapa(dl);
    }
  }
  const loc = HTML_LANG[lang];
  const fmtData = new Intl.DateTimeFormat(loc, { dateStyle: "long", timeStyle: "short", timeZone: FUSO[lang] });
  const manda = espaco ? espacoQueManda(espaco) : null;
  const pct = manda ? percentagem(manda.usado, manda.limite) : 0;
  // Cheio quando já não cabe um clip do tamanho máximo (a mesma regra do servidor).
  const cheio = manda ? manda.limite - manda.usado < MB10 : false;
  const paginas = Math.max(1, Math.ceil(total / POR_PAGINA));
  return (
    <div className="mx-auto flex w-full max-w-5xl flex-col gap-5">
      <h1 className="font-titulo text-4xl font-bold">{t.titulo}</h1>
      {!conta ? (
        <p className="text-lg text-texto-2">{d.conta.indisponivel}</p>
      ) : (
        <>
          <p className="text-lg text-texto-2">{t.texto}</p>
          <p role="status" className="text-texto-2">
            {q.apagado ? t.apagado : q.erro ? t.erro : ""}
          </p>
          {manda && (
            <section aria-labelledby="clips-espaco" className="flex flex-col gap-2 rounded-cartao border border-linha bg-superficie p-4 shadow-cartao">
              <h2 id="clips-espaco" className="font-titulo text-xl font-bold">{t.espaco}</h2>
              <p className="tabular-nums">
                {(manda.daEquipa ? t.usadoEquipa : t.usado)
                  .replace("{usado}", tamanho(manda.usado, loc))
                  .replace("{limite}", tamanho(manda.limite, loc))}
              </p>
              <div role="meter" aria-valuemin={0} aria-valuemax={100} aria-valuenow={pct} aria-label={t.espaco}
                className="h-2 w-full overflow-hidden bg-superficie-2">
                <div className={`h-full ${pct >= 90 ? "bg-vermelho-dado" : "bg-texto"}`} style={{ width: `${pct}%` }} />
              </div>
              {cheio ? (
                <p>{espaco?.plano === "gratis" ? t.cheioGratis : t.cheio}</p>
              ) : pct >= 90 ? (
                <p>{t.quaseCheio}</p>
              ) : null}
              {aCaminho > 0 && <p className="text-sm text-texto-2">{t.aCaminho.replace("{n}", String(aCaminho))}</p>}
            </section>
          )}
          {falhou ? (
            <p role="alert">{t.erroLista}</p>
          ) : clips.length === 0 ? (
            <p>{t.nenhum}</p>
          ) : (
            <ul className="grid gap-4 sm:grid-cols-2">
              {clips.map((c) => {
                const caminho = caminhoClip(c.user_id, c.id);
                const src = caminho ? ver.get(caminho) : undefined;
                const dl = caminho ? descarregar.get(caminho) : undefined;
                const nome = eMomento(c.momento) ? t.momentos[c.momento] : c.momento;
                const quando = fmtData.format(new Date(c.gravado_em));
                return (
                  <li key={c.id} className="flex flex-col gap-3 rounded-cartao border border-linha bg-superficie p-4 shadow-cartao">
                    {src ? (
                      <video controls preload="none" src={src} className="aspect-video w-full bg-black" aria-label={`${nome} · ${quando}`} />
                    ) : (
                      <p className="flex aspect-video items-center justify-center bg-superficie-2 text-texto-2">{t.semVideo}</p>
                    )}
                    <div className="flex items-center gap-3">
                      <span aria-hidden className={`grid size-10 shrink-0 place-items-center rounded-full ${COR_MODULO.roxo.fundo} ${COR_MODULO.roxo.texto}`}>
                        <Film size={20} strokeWidth={TRACO} />
                      </span>
                      <div>
                        <p className="font-titulo text-xl">{nome}</p>
                        <p className="text-sm text-texto-2 tabular-nums">
                          {quando} · {Math.round(c.duracao_ms / 1000)} s · {tamanho(c.tamanho_bytes, loc)}
                        </p>
                      </div>
                    </div>
                    <div className="flex flex-wrap gap-2">
                      {dl && (
                        <a href={dl} className="inline-flex min-h-11 items-center gap-2 rounded-lg border border-linha-forte px-4 font-titulo font-bold uppercase tracking-wider hover:bg-superficie-2">
                          <Download size={18} strokeWidth={TRACO} aria-hidden />
                          {t.descarregar}
                        </a>
                      )}
                      <form action={favoritoClip}>
                        <input type="hidden" name="lang" value={lang} />
                        <input type="hidden" name="id" value={c.id} />
                        <input type="hidden" name="favorito" value={c.favorito ? "0" : "1"} />
                        <button type="submit" aria-pressed={c.favorito}
                          className="inline-flex min-h-11 cursor-pointer items-center gap-2 rounded-lg border border-linha-forte px-4 font-titulo font-bold uppercase tracking-wider hover:bg-superficie-2">
                          <Star size={18} strokeWidth={TRACO} aria-hidden fill={c.favorito ? "currentColor" : "none"} />
                          {c.favorito ? t.favorito : t.marcarFavorito}
                        </button>
                      </form>
                      <form action={apagarClip}>
                        <input type="hidden" name="lang" value={lang} />
                        <input type="hidden" name="id" value={c.id} />
                        <button type="submit" aria-label={t.apagarEste.replace("{clip}", `${nome} · ${quando}`)}
                          className="inline-flex min-h-11 cursor-pointer items-center gap-2 rounded-lg border border-linha-forte px-4 font-titulo font-bold uppercase tracking-wider hover:bg-superficie-2">
                          <Trash2 size={18} strokeWidth={TRACO} aria-hidden />
                          {t.apagar}
                        </button>
                      </form>
                    </div>
                  </li>
                );
              })}
            </ul>
          )}
          {porResolver.length > 0 && (
            <section aria-labelledby="clips-resolver" className="flex flex-col gap-3 rounded-cartao border border-linha bg-superficie p-4 shadow-cartao">
              <h2 id="clips-resolver" className="font-titulo text-xl font-bold">{t.porResolver}</h2>
              <p className="text-texto-2">{t.porResolverTexto}</p>
              <ul className="flex flex-col divide-y divide-linha">
                {porResolver.map((f) => {
                  const quando = fmtData.format(new Date(f.created_at));
                  return (
                    <li key={f.id} className="flex flex-wrap items-center justify-between gap-3 py-3">
                      <span className="tabular-nums">{quando} · {tamanho(f.tamanho_bytes, loc)}</span>
                      <form action={apagarClip}>
                        <input type="hidden" name="lang" value={lang} />
                        <input type="hidden" name="id" value={f.id} />
                        <button type="submit" aria-label={t.apagarEste.replace("{clip}", quando)}
                          className="inline-flex min-h-11 cursor-pointer items-center gap-2 rounded-lg border border-linha-forte px-4 font-titulo font-bold uppercase tracking-wider hover:bg-superficie-2">
                          <Trash2 size={18} strokeWidth={TRACO} aria-hidden />
                          {t.apagar}
                        </button>
                      </form>
                    </li>
                  );
                })}
              </ul>
            </section>
          )}
          {paginas > 1 && (
            <nav aria-label={t.paginas} className="flex flex-wrap items-center gap-3">
              {pagina > 0 && (
                <a href={`/${lang}/conta/clips?pagina=${pagina - 1}`} className="inline-flex min-h-11 items-center rounded-lg border border-linha-forte px-4 font-titulo font-bold uppercase tracking-wider hover:bg-superficie-2">
                  {t.anteriores}
                </a>
              )}
              <span className="tabular-nums text-texto-2">
                {t.pagina.replace("{n}", String(pagina + 1)).replace("{total}", String(paginas))}
              </span>
              {pagina + 1 < paginas && (
                <a href={`/${lang}/conta/clips?pagina=${pagina + 1}`} className="inline-flex min-h-11 items-center rounded-lg border border-linha-forte px-4 font-titulo font-bold uppercase tracking-wider hover:bg-superficie-2">
                  {t.seguintes}
                </a>
              )}
            </nav>
          )}
          <p className="text-sm text-texto-3">{t.nota}</p>
        </>
      )}
    </div>
  );
}
