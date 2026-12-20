-- Partilhar o setup de uma volta (passo 2.8, parte 3):
-- 1. Uma volta só dá um setup público (um duplo clique em "Partilhar" não cria dois).
-- 2. Quem tem sessão lê os setups sem a data (como quem não tem): a data diria quando o
--    autor andou, e a página promete só o nome público.
create unique index public_setups_lap_unico on public.public_setups (lap_id) where lap_id is not null;

revoke select on public.public_setups from authenticated;
grant select (id, user_id, jogo, carro, pista, condicao, temperatura_pista, tipo, valores, tempo_ms,
              lap_id, avaliacao_media, avaliacoes, copias) on public.public_setups to authenticated;
