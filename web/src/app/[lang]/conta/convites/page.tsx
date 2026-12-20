import { notFound } from "next/navigation";
import { hasLocale } from "@/i18n/config";
import { getDictionary } from "@/i18n/dictionaries";
import { exigirConta } from "@/lib/conta";
import { codigoConvite, linkConvite } from "@/lib/convites";
import { Cartao } from "../../_painel/blocos";

// Convites (passo 4.3, PLANO §7D): o link próprio, quantos pilotos criaram conta com ele e
// os cartões da licença para partilhar. Sem recompensas por agora (chegam com os pagamentos).
export default async function Convites({ params }: PageProps<"/[lang]/conta/convites">) {
  const { lang } = await params;
  if (!hasLocale(lang)) notFound();
  const d = await getDictionary(lang);
  const t = d.conta.convites;
  const conta = await exigirConta(lang, `/${lang}/conta/convites`);
  let codigo: string | null = null;
  let n: number | null = null;
  let temLicenca = false;
  if (conta) {
    const [c, q, l] = await Promise.all([
      conta.supabase.rpc("meu_convite"),
      conta.supabase.rpc("meus_convidados"),
      conta.supabase.from("licenses").select("user_id").eq("user_id", conta.user.id).maybeSingle(),
    ]);
    codigo = codigoConvite(c.data);
    n = typeof q.data === "number" ? q.data : null;
    temLicenca = !!l.data;
  }
  const formatos = [
    { id: "4x5", rotulo: t.formato4x5 },
    { id: "9x16", rotulo: t.formato9x16 },
  ];
  return (
    <div className="mx-auto flex w-full max-w-5xl flex-col gap-5">
      <h1 className="font-titulo text-4xl font-bold">{t.titulo}</h1>
      {!conta ? (
        <p className="text-lg text-texto-2">{d.conta.indisponivel}</p>
      ) : !codigo ? (
        <p role="alert">{t.erro}</p>
      ) : (
        <>
          <Cartao titulo={t.link} idTitulo="link">
            <p className="text-texto-2">{t.linkTexto}</p>
            <label className="flex flex-col gap-1">
              <span className="text-sm text-texto-3">{t.link}</span>
              <input readOnly value={linkConvite(process.env.SITE_URL, lang, codigo)}
                className="min-h-11 w-full rounded-lg border border-linha-forte bg-fundo px-3" />
            </label>
            <p className="text-lg">
              {n === null ? t.contagemErro : n === 1 ? t.contagemUm : t.contagem.replace("{n}", String(n))}
            </p>
            <p className="text-texto-2">{t.semRecompensas}</p>
          </Cartao>
          <Cartao titulo={t.cartoes} idTitulo="cartoes">
            {temLicenca ? (
              <>
                <p className="text-texto-2">{t.cartoesTexto}</p>
                <div className="flex flex-wrap gap-6">
                  {formatos.map((f) => {
                    const src = `/${lang}/conta/convites/cartao/${f.id}`;
                    return (
                      <figure key={f.id} className="flex flex-col gap-2">
                        {/* eslint-disable-next-line @next/next/no-img-element -- imagem gerada pelo servidor, privada */}
                        <img src={src} alt={t.alt.replace("{formato}", f.rotulo)} width={216}
                          height={f.id === "4x5" ? 270 : 384} className="rounded-lg border border-linha" />
                        <figcaption>
                          <a href={src} download={`lapsmate-${f.id}.png`}
                            className="inline-flex min-h-11 items-center rounded-lg bg-botao px-4 text-white">
                            {t.descarregar.replace("{formato}", f.rotulo)}
                          </a>
                        </figcaption>
                      </figure>
                    );
                  })}
                </div>
              </>
            ) : (
              <p className="text-texto-2">{t.semLicenca}</p>
            )}
          </Cartao>
        </>
      )}
    </div>
  );
}
