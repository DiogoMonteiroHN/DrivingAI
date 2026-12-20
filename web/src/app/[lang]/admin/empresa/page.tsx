import type { Metadata } from "next";
import Link from "next/link";
import { notFound } from "next/navigation";
import { hasLocale } from "@/i18n/config";
import { camposEmFalta } from "@/legal/tipos";
import { exigirSuperAdmin } from "@/lib/admin";
import { dadosEmpresa } from "@/lib/empresa";
import { definirEmpresa } from "./acoes";

// Super Admin → Dados da empresa (PLANO §8). Ferramenta interna: só em português.
export const metadata: Metadata = { robots: { index: false, follow: false } };

const CAMPOS = [
  { nome: "nome", chave: "EMPRESA", rotulo: "Nome legal da empresa", ajuda: "Como está no registo comercial (ex.: \"Nome, Lda.\").", max: 160 },
  { nome: "nif", chave: "NIF", rotulo: "NIF / número fiscal", ajuda: "", max: 40 },
  { nome: "morada", chave: "MORADA", rotulo: "Morada da sede", ajuda: "Rua, número, código postal, localidade e país.", max: 300 },
  { nome: "email", chave: "EMAIL", rotulo: "E-mail de contacto", ajuda: "", max: 254, tipo: "email" },
  { nome: "email_privacidade", chave: "EMAIL_PRIVACIDADE", rotulo: "E-mail de privacidade", ajuda: "Para pedidos de acesso, correção, exportação e apagamento de dados.", max: 254, tipo: "email" },
  { nome: "ral", chave: "RAL", rotulo: "Entidade de resolução alternativa de litígios", ajuda: "A que a empresa indica para litígios de consumo (ex.: o centro de arbitragem competente). Confirmar com um jurista.", max: 300 },
] as const;

export default async function EmpresaAdmin({ params, searchParams }: PageProps<"/[lang]/admin/empresa">) {
  const { lang } = await params;
  if (!hasLocale(lang)) notFound();
  await exigirSuperAdmin();
  const q = await searchParams;
  const dados = await dadosEmpresa();
  const faltam = camposEmFalta(dados);
  return (
    <div className="mx-auto flex w-full max-w-3xl flex-col gap-6">
      <h1 className="font-titulo text-4xl font-bold">Dados da empresa</h1>
      <p className="text-texto-2">
        Estes campos entram sozinhos nos <Link className="underline" href={`/${lang}/termos`}>Termos</Link>, na{" "}
        <Link className="underline" href={`/${lang}/privacidade`}>Política de Privacidade</Link> e na{" "}
        <Link className="underline" href={`/${lang}/cookies`}>Política de Cookies</Link>, nas 4 línguas. São públicos.
        Enquanto um campo estiver vazio, as páginas mostram um marcador (ex.: [NOME DA EMPRESA]).
      </p>
      {q.ok && <p role="status" className="rounded-cartao border border-linha bg-superficie p-3">Dados guardados.</p>}
      {q.erro && <p role="alert" className="rounded-cartao border border-vermelho-dado bg-superficie p-3">Não foram guardados (e-mail inválido, texto longo demais ou sem permissão).</p>}
      <p className="text-sm text-texto-3">
        {faltam.length === 0 ? "Todos os campos estão preenchidos." : `Por preencher: ${faltam.length} de ${CAMPOS.length}.`}{" "}
        Os textos continuam a ser um rascunho por rever por um jurista.
      </p>
      <form action={definirEmpresa} className="flex flex-col gap-4 rounded-cartao border border-linha bg-superficie p-4 shadow-cartao sm:p-5">
        <input type="hidden" name="lang" value={lang} />
        {CAMPOS.map((c) => (
          <label key={c.nome} className="flex flex-col gap-1">
            <span className="font-semibold">{c.rotulo}</span>
            {c.ajuda && <span className="text-sm text-texto-3">{c.ajuda}</span>}
            <input name={c.nome} type={"tipo" in c ? c.tipo : "text"} maxLength={c.max} defaultValue={dados[c.chave] ?? ""}
              className="min-h-11 rounded-lg border border-linha-forte bg-fundo px-3" />
          </label>
        ))}
        <button type="submit" className="min-h-11 w-fit cursor-pointer rounded-lg bg-botao px-4 text-white">Guardar</button>
      </form>
    </div>
  );
}
