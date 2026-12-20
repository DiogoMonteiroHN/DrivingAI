"use client";

import { useActionState } from "react";
import { ativar2fa, confirmar2fa, criarAdmin, type Estado } from "./acoes";

const campo = "min-h-11 rounded border border-linha-forte bg-fundo px-3";
const botao = "min-h-11 rounded bg-botao px-4 text-white disabled:opacity-60";

/** Passo 2: ativar o 2FA. */
export function Ativar2fa() {
  const [estado, ativar, aAtivar] = useActionState(ativar2fa, {} as Estado);
  const [conf, confirmar, aConfirmar] = useActionState(confirmar2fa, {} as Estado);
  if (conf.feito) {
    return <p role="status">2FA ativo. Recarrega a página para o passo 3.</p>;
  }
  return (
    <div className="flex flex-col gap-3">
      {!estado.qr ? (
        <form action={ativar}>
          <button type="submit" className={botao} disabled={aAtivar}>Ativar o 2FA</button>
        </form>
      ) : (
        <form action={confirmar} className="flex flex-col gap-3">
          <p>Lê este código com a app de autenticação (Google Authenticator, Microsoft Authenticator, 1Password…).</p>
          {/* eslint-disable-next-line @next/next/no-img-element */}
          <img src={estado.qr} alt="Código QR para a app de autenticação" width={200} height={200} className="rounded bg-white p-2" />
          <p className="text-sm text-texto-3">Sem câmara? Escreve na app esta chave: <code className="break-all">{estado.segredo}</code></p>
          <input type="hidden" name="fator" value={estado.fator} />
          <label className="flex flex-col gap-1">
            <span>Código de 6 algarismos da app</span>
            <input name="codigo" inputMode="numeric" autoComplete="one-time-code" pattern="[0-9 ]{6,7}" required className={campo} />
          </label>
          <button type="submit" className={botao} disabled={aConfirmar}>Confirmar</button>
        </form>
      )}
      {(estado.erro || conf.erro) && <p role="alert">{conf.erro ?? estado.erro}</p>}
    </div>
  );
}

/** Passo 3: o código de arranque. */
export function CriarAdmin() {
  const [estado, criar, aCriar] = useActionState(criarAdmin, {} as Estado);
  if (estado.feito) {
    return (
      <p role="status">
        Já és Super Admin. Apaga agora o segredo PRIMEIRO_ADMIN_CODIGO nas funções do Supabase. O painel:
        {" "}<a className="underline" href="../admin/voz">Voz</a> · <a className="underline" href="../admin/relatorios">Relatórios</a>.
      </p>
    );
  }
  return (
    <form action={criar} className="flex flex-col gap-3">
      <label className="flex flex-col gap-1">
        <span>Código de arranque</span>
        <input name="codigo" type="password" autoComplete="off" required minLength={24} maxLength={200} className={campo} />
      </label>
      <button type="submit" className={botao} disabled={aCriar}>Tornar-me Super Admin</button>
      {estado.erro && <p role="alert">{estado.erro}</p>}
    </form>
  );
}
