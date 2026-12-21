-- config_debrief_servidor devolve a chave da Anthropic a quem tiver o código do servidor.
-- Só o servidor da Vercel a chama, sem sessão (papel anon: web/src/lib/debrief-ia.ts);
-- ninguém com sessão precisa dela (auditoria de 21/12, docs/auditoria/2026-12-21-producao.md).
-- Tira-se a authenticated; anon fica até o site a chamar pela função site-servidor
-- (migração 20261220024300, só depois do segredo SITE_SERVIDOR_TOKEN estar posto).
revoke execute on function public.config_debrief_servidor(text) from authenticated;
