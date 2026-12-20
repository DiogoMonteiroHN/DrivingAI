import "server-only";
import { cookies } from "next/headers";
import { criarCliente } from "./supabase-cliente";

export { supabaseConfigurado } from "./supabase-cliente";

/** Cliente com a sessão do piloto (cookies). Um por pedido. null sem configuração. */
export async function supabaseServidor() {
  const jar = await cookies();
  return criarCliente({
    getAll: () => jar.getAll(),
    setAll(lista) {
      // Num server component não se podem escrever cookies: o proxy renova a sessão.
      try {
        for (const { name, value, options } of lista) jar.set(name, value, options);
      } catch {
        /* só leitura */
      }
    },
  });
}
