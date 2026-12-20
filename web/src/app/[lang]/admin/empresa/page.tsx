import type { Metadata } from "next";
import Link from "next/link";
import { notFound } from "next/navigation";
import { hasLocale } from "@/i18n/config";
import { camposEmFalta } from "@/legal/tipos";
import { exigirSuperAdmin } from "@/lib/admin";
import { dadosEmpresaFrescos } from "@/lib/empresa";
import { type CampoEmpresaForm, FormularioEmpresa } from "./formulario";

// Super Admin → Dados da empresa (PLANO §8). Ferramenta interna: só em português.
export const metadata: Metadata = { robots: { index: false, follow: false } };

const CAMPOS: readonly CampoEmpresaForm[] = [
  { nome: "nome", rotulo: "Nome legal da empresa", ajuda: "Como está no registo comercial (ex.: \"Nome, Lda.\").", max: 160, auto: "organization" },
  { nome: "nif", rotulo: "NIF / número fiscal", ajuda: "", max: 40 },
  { nome: "morada", rotulo: "Morada da sede", ajuda: "Rua, número, código postal, localidade e país.", max: 300, auto: "street-address" },
  { nome: "email", rotulo: "E-mail de contacto", ajuda: "", max: 254, tipo: "email", auto: "email" },
  { nome: "email_privacidade", rotulo: "E-mail de privacidade", ajuda: "Para pedidos de acesso, correção, exportação e apagamento de dados.", max: 254, tipo: "email" },
  { nome: "ral", rotulo: "Entidade de resolução alternativa de litígios", ajuda: "A que a empresa indica para litígios de consumo (ex.: o centro de arbitragem competente). Confirmar com um jurista.", max: 300 },
];

export default async function EmpresaAdmin({ params }: PageProps<"/[lang]/admin/empresa">) {
  const { lang } = await params;
  if (!hasLocale(lang)) notFound();
  await exigirSuperAdmin();
  const dados = await dadosEmpresaFrescos();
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
      <p className="text-sm text-texto-3">
        {faltam.length === 0 ? "Todos os campos estão preenchidos." : `Por preencher: ${faltam.length} de ${CAMPOS.length}.`}{" "}
        Os textos continuam a ser um rascunho por rever por um jurista.
      </p>
      <FormularioEmpresa campos={CAMPOS} inicial={{
        nome: dados.EMPRESA ?? "", nif: dados.NIF ?? "", morada: dados.MORADA ?? "",
        email: dados.EMAIL ?? "", email_privacidade: dados.EMAIL_PRIVACIDADE ?? "", ral: dados.RAL ?? "",
      }} />
    </div>
  );
}
