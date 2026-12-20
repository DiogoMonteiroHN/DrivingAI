import { LayoutPainel } from "../_painel/layout-painel";

export default async function Layout({ children, params }: LayoutProps<"/[lang]/admin">) {
  const { lang } = await params;
  return <LayoutPainel lang={lang}>{children}</LayoutPainel>;
}
