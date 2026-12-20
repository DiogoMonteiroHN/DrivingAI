-- Novidades do Hub e avisos do sino: só o próprio vê os seus; os avisos nascem no servidor.
\set ON_ERROR_STOP on

create function pg_temp.as_user(u uuid) returns void language plpgsql as $$
begin
  perform set_config('request.jwt.claim.sub', coalesce(u::text, ''), true);
  perform set_config('request.jwt.claims', json_build_object('sub', u)::text, true);
  execute 'set local role ' || case when u is null then 'anon' else 'authenticated' end;
end $$;
create function pg_temp.fails(q text) returns boolean language plpgsql as $$
begin
  execute q;
  return false;
exception when others then
  return true;
end $$;
grant execute on function pg_temp.as_user(uuid), pg_temp.fails(text) to public;

begin;
insert into auth.users (id) values ('00000000-0000-0000-0000-0000000000f1'), ('00000000-0000-0000-0000-0000000000f2');
insert into public.profiles (id, nome, apelido, data_nascimento, nome_publico) values
  ('00000000-0000-0000-0000-0000000000f1', 'Ivo', 'I', '1990-01-01', 'ivo_i'),
  ('00000000-0000-0000-0000-0000000000f2', 'Lia', 'L', '1990-01-01', 'lia_l');
insert into public.teams (id, nome, owner_id) values ('00000000-0000-0000-0000-0000000f0001', 'Equipa', '00000000-0000-0000-0000-0000000000f1');
insert into public.team_members (team_id, user_id, papel, joined_at) values
  ('00000000-0000-0000-0000-0000000f0001', '00000000-0000-0000-0000-0000000000f1', 'dono', now() - interval '30 days');
-- A Lia entra: o Ivo recebe um aviso.
insert into public.team_members (team_id, user_id) values ('00000000-0000-0000-0000-0000000f0001', '00000000-0000-0000-0000-0000000000f2');
-- Um PC ligado e a licença a subir (escritos pelo servidor).
insert into public.app_dispositivos (user_id, session_id, pais, versao_app) values
  ('00000000-0000-0000-0000-0000000000f1', '00000000-0000-0000-0000-00000000f0aa', 'PT', '0.1.0');
insert into public.licenses (user_id, nivel) values ('00000000-0000-0000-0000-0000000000f1', 'kart');
update public.licenses set nivel = 'iniciacao' where user_id = '00000000-0000-0000-0000-0000000000f1';
update public.licenses set nivel = 'kart' where user_id = '00000000-0000-0000-0000-0000000000f1'; -- descer não avisa
insert into public.sessions (user_id, jogo, ano_regras, pista, carro, tipo_sessao) values
  ('00000000-0000-0000-0000-0000000000f1', 'f1-25', 2026, 'pista:5', 'f1', 'treino');

select pg_temp.as_user('00000000-0000-0000-0000-0000000000f1');
do $$
declare n jsonb;
begin
  n := public.minhas_novidades();
  assert (n -> 'modulos' ->> 'sessoes')::int = 1, n::text;
  assert (n -> 'modulos' ->> 'equipa')::int = 1, n::text;
  assert (n -> 'modulos' ->> 'pcs')::int = 1, n::text;
  assert (n -> 'modulos' ->> 'admin')::int = 0, 'não é Super Admin';
  assert (n ->> 'por_ler')::int = 3, n::text;
  assert jsonb_array_length(n -> 'avisos') = 3;
  assert (select count(*) from public.avisos where tipo = 'licenca_nivel') = 1, 'descer de nível não avisa';
  -- Abrir o módulo zera o número e lê os avisos desse módulo.
  perform public.marcar_modulo_visto('pcs');
  n := public.minhas_novidades();
  assert (n -> 'modulos' ->> 'pcs')::int = 0;
  assert (n ->> 'por_ler')::int = 2;
  -- Ler avisos pelo sino.
  perform public.marcar_avisos_lidos(array(select id from public.avisos));
  assert (public.minhas_novidades() ->> 'por_ler')::int = 0;
  assert pg_temp.fails($q$select public.marcar_modulo_visto('outra-coisa')$q$);
  -- Pilotos não escrevem avisos nem chamam a função interna.
  assert pg_temp.fails($q$insert into public.avisos (user_id, tipo, modulo) values ('00000000-0000-0000-0000-0000000000f1', 'pc_ligado', 'pcs')$q$);
  assert pg_temp.fails($q$select public.criar_aviso('00000000-0000-0000-0000-0000000000f2', 'pc_ligado', 'pcs', '{}')$q$);
  assert pg_temp.fails($q$update public.avisos set lido_em = null$q$);
end $$;
reset role;

-- A Lia não vê os avisos do Ivo, e os dela não vêm de ela própria entrar.
select pg_temp.as_user('00000000-0000-0000-0000-0000000000f2');
do $$ begin
  assert (select count(*) from public.avisos) = 0;
  assert (public.minhas_novidades() -> 'modulos' ->> 'equipa')::int = 0;
  -- Marcar lidos os avisos de outro não faz nada.
  perform public.marcar_avisos_lidos(array[1, 2, 3]::bigint[]);
end $$;
reset role;

-- Sem sessão: nada.
select pg_temp.as_user(null);
do $$ begin
  assert pg_temp.fails($q$select public.minhas_novidades()$q$);
end $$;
reset role;
rollback;

select 'Novidades: todos os testes passaram' as resultado;
