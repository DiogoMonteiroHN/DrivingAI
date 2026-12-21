-- config_debrief_servidor (chave da Anthropic) e limite_link (contadores do link de entrada)
-- deixam de ser executáveis pela chave anon: o servidor do site chama-as pela função
-- site-servidor, com a service role (auditoria de 21/12, docs/auditoria/2026-12-21-producao.md).
--
-- ⚠️ SÓ APLICAR DEPOIS de, por esta ordem (docs/ESTADO.md → "Pendente do Diogo"):
--   1. SITE_SERVIDOR_TOKEN posto na Vercel e nos segredos das funções;
--   2. função site-servidor publicada;
--   3. deploy do site e conferido que o link de entrada e o debrief funcionam.
-- Aplicada antes disso, o link de entrada responde "indisponível" e o debrief fica sem a chave
-- do painel. Reverter: grant execute ... to anon (nas duas).
revoke execute on function public.config_debrief_servidor(text) from public, anon, authenticated;
revoke execute on function public.limite_link(text, text, text) from public, anon, authenticated;
grant execute on function public.config_debrief_servidor(text) to service_role;
grant execute on function public.limite_link(text, text, text) to service_role;
