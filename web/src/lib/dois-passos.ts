import "server-only";
import { type Sessao, semPerfilPorRegistar } from "./segundo-passo";
import type { supabaseServidor } from "./supabase";
import { marcar2faServidor, registar2faServidor, sessaoDoToken } from "./site-servidor";

export type Resultado2fa = "ok" | "codigo" | "limite" | "sessao" | "erro";

/** Verifica o código da app de autenticação e marca a sessão como feita PELO SITE. Sem essa marca
 *  (que só o servidor do site põe) a base de dados não dá acesso de Super Admin, mesmo com aal2:
 *  assim as tentativas feitas diretamente na API do Auth, fora do limite de 10 por hora, não
 *  servem (migração 20261220049000). O desafio regista-se ANTES de verificar: um desafio por
 *  registar conta como feito por fora e fecha o segundo passo do Super Admin durante 15 minutos.
 *  `cookies` serve só para o Auth (a sessão nova fica nos cookies). As tentativas contam-se na conta
 *  de `sessao`, a confirmada, e um desafio que não seja dela não chega a ser registado. */
export async function verificarCodigo2fa(
  cookies: NonNullable<Awaited<ReturnType<typeof supabaseServidor>>>,
  sessao: Sessao,
  fator: string,
  codigo: string,
): Promise<Resultado2fa> {
  const { data: pode, error: e1 } = await sessao.supabase.rpc("tentar_2fa");
  if (e1) return "erro";
  if (pode !== true) return "limite";
  const { data: desafio, error: e2 } = await cookies.auth.mfa.challenge({ factorId: fator });
  let semPerfil = false;
  if (desafio) {
    const d = { user: sessao.user.id, desafio: desafio.id };
    if (!(await registar2faServidor(d)) && !(await registar2faServidor(d))) {
      semPerfil = await semPerfilPorRegistar(sessao, fator);
      if (!semPerfil) return "erro";
    }
  }
  const { data: feito, error: e3 } = desafio
    ? await cookies.auth.mfa.verify({ factorId: fator, challengeId: desafio.id, code: codigo })
    : { data: null, error: e2 };
  if (e3 || !feito || !desafio) {
    const c = e3?.code ?? "";
    if (c === "mfa_verification_failed" || c === "mfa_challenge_expired" || c === "mfa_verification_rejected") return "codigo";
    if (c.startsWith("over_") || e3?.status === 429) return "limite";
    if (c === "session_not_found" || c === "bad_jwt" || e3?.status === 401 || e3?.status === 403) return "sessao";
    return e3?.status === 422 || e3?.status === 400 ? "codigo" : "erro";
  }
  // Sem desafio registado não há marca. Só faz falta ao Super Admin, que tem sempre perfil.
  if (semPerfil) return "ok";
  const nova = sessaoDoToken(feito.access_token);
  if (nova && await marcar2faServidor({ user: sessao.user.id, session: nova, desafio: desafio.id })) return "ok";
  // Sem a marca, a sessão ficava a meio (segundo passo feito, mas sem servir): sai, para o piloto
  // poder entrar outra vez.
  console.error("2fa: a sessão não ficou marcada");
  await cookies.auth.signOut({ scope: "local" });
  return "sessao";
}
