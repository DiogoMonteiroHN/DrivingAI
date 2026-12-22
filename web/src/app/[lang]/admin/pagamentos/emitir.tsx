import { emitirFatura } from "./acoes";
import { NOME_PROGRAMA } from "./programas";

/** Botão para emitir a fatura-recibo de um pagamento, com confirmação (um documento fiscal não se apaga). */
export function Emitir({ lang, id, programa, tentativa }: { lang: string; id: string; programa: string | null; tentativa: { estado: string; erro: string | null } | null }) {
  return (
    <>
      {tentativa && tentativa.estado !== "emitida" && (
        <p className="border-l-4 border-cobre p-3">
          {tentativa.estado === "erro" ? "Não foi emitida" : "Uma tentativa ficou sem resposta: confirma no programa se a fatura lá está"}{tentativa.erro ? ` (${tentativa.erro})` : ""}.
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
