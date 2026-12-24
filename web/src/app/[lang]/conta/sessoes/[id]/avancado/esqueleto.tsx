import type { TextosModo } from "../modo";

/** O lugar do modo avançado enquanto carrega, com as alturas de depois (a página não salta).
 *  À parte do painel para a primeira página o poder desenhar sem trazer os gráficos. */
export function Esqueleto({ children, parado = false }: { children?: React.ReactNode; parado?: boolean }) {
  const bloco = "rounded-cartao border border-linha bg-superficie shadow-cartao";
  return (
    <div className="flex flex-col gap-5" aria-busy={!parado}>
      <div className={`grid grid-cols-1 gap-5 ${parado ? "" : "@4xl:grid-cols-[minmax(0,1fr)_24rem]"}`}>
        <div className={`${bloco} grid h-72 place-items-center p-5 text-center text-texto-2`}>{children}</div>
        {!parado && <div className={`${bloco} h-72`} />}
      </div>
      {!parado && <div className={`${bloco} h-[44rem]`} />}
    </div>
  );
}

/** Não abriu: o motivo e como voltar a tentar. A página da sessão continua por baixo. */
export function Falhou({ texto, t, aoTentar }: { texto: string; t: TextosModo; aoTentar: () => void }) {
  return (
    <Esqueleto parado>
      <div className="flex flex-col items-center gap-4" role="alert">
        <p>{texto}</p>
        <Tentar t={t} onClick={aoTentar} />
      </div>
    </Esqueleto>
  );
}

/** O botão desaparece ao tentar: o foco passa para o modo avançado, não para o princípio da página. */
export function Tentar({ t, onClick }: { t: TextosModo; onClick: () => void }) {
  return (
    <button type="button" className="min-h-11 cursor-pointer rounded-lg border border-linha-forte px-4 text-texto hover:bg-superficie-2"
      onClick={(e) => {
        e.currentTarget.closest<HTMLElement>("[data-avancado]")?.focus({ preventScroll: true });
        onClick();
      }}>
      {t.tentar}
    </button>
  );
}
