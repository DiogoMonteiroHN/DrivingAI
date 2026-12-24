/** O lugar do modo avançado enquanto carrega, com as alturas de depois (a página não salta).
 *  À parte do painel para a primeira página o poder desenhar sem trazer os gráficos. */
export function Esqueleto({ children }: { children?: React.ReactNode }) {
  const bloco = "rounded-cartao border border-linha bg-superficie shadow-cartao";
  return (
    <div className="flex flex-col gap-5" aria-busy="true">
      <div className="grid grid-cols-1 gap-5 lg:grid-cols-[minmax(0,24rem)_minmax(0,1fr)]">
        <div className={`${bloco} grid h-72 place-items-center p-5 text-center text-texto-2`}>{children}</div>
        <div className={`${bloco} h-72`} />
      </div>
      <div className={`${bloco} h-[44rem]`} />
    </div>
  );
}
