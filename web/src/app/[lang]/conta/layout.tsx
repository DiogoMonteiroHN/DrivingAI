import { LayoutPainel } from "../_painel/layout-painel";

export default async function Layout({ children, params }: LayoutProps<"/[lang]/conta">) {
  const { lang } = await params;
  return <LayoutPainel lang={lang}>{children}</LayoutPainel>;
}
