import { emitirFatura, substituirFatura } from "./acoes";
import { NOME_PROGRAMA } from "./programas";

/** O que se passou com a emissão de um pagamento (null: nunca se tentou nem se escreveu número). */
export type EstadoFatura = { estado: "a_emitir" | "incerta" | "erro" | "emitida"; numero: string | null; erro: string | null; programa: string | null; manual: boolean; valor_difere: boolean } | null;
/** Emitida pelo programa: o número já não se muda à mão. */
export const pelaApp = (f: EstadoFatura) => f?.estado === "emitida" && !f.manual;

/** Estado da emissão e, se `programa`, o botão para emitir, com confirmação (um documento fiscal não se apaga). */
export function Emitir({ lang, id, programa, fatura }: { lang: string; id: string; programa: string | null; fatura: EstadoFatura }) {
  const onde = fatura?.programa ? NOME_PROGRAMA[fatura.programa] : "programa";
  if (fatura?.estado === "emitida") {
    if (fatura.manual) return null;
    return (
      <>
        {fatura.valor_difere && <p role="note" className="border-l-4 border-cobre p-3">O total desta fatura no {onde} não é igual ao que foi pago: confirma-a lá.</p>}
        <details>
          <summary className="min-h-11 w-fit cursor-pointer content-center underline">Foi anulada no {onde}?</summary>
          <form action={substituirFatura} className="flex flex-wrap items-end gap-3 pt-2">
            <input type="hidden" name="lang" value={lang} />
            <input type="hidden" name="id" value={id} />
            <label className="flex flex-col gap-1">
              <span>Número da fatura nova, já emitida lá</span>
              <input name="numero" required maxLength={60} pattern="[A-Za-z0-9 .\/_\-]+" className="min-h-11 rounded-lg border border-linha-forte bg-fundo px-3" />
            </label>
            <label className="flex min-h-11 items-center gap-2"><input type="checkbox" name="confirmo" value="sim" required className="size-4" /> A {fatura.numero} está anulada</label>
            <button type="submit" className="min-h-11 cursor-pointer rounded-lg border border-linha-forte px-4 font-semibold">Trocar o número</button>
          </form>
        </details>
      </>
    );
  }
  return (
    <>
      {fatura && (
        <p className="border-l-4 border-cobre p-3">
          {fatura.estado === "erro" ? `Não foi emitida no ${onde}` : `Houve uma tentativa no ${onde} que ficou por esclarecer. Vê lá se a fatura existe antes de a emitires de outra forma`}
          {fatura.erro ? `. Motivo: ${fatura.erro}` : ""}.
        </p>
      )}
      {programa && (
        <form action={emitirFatura} className="flex flex-wrap items-center gap-3">
          <input type="hidden" name="lang" value={lang} />
          <input type="hidden" name="id" value={id} />
          <label className="flex min-h-11 items-center gap-2"><input type="checkbox" name="confirmo" value="sim" required className="size-4" /> Confirmo os dados</label>
          <button type="submit" className="min-h-11 cursor-pointer rounded-lg border border-linha-forte px-4 font-semibold">Emitir no {NOME_PROGRAMA[programa]}</button>
        </form>
      )}
    </>
  );
}
