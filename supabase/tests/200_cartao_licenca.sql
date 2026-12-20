-- Cartão da licença: só aparece se o piloto a tornar pública.
\set ON_ERROR_STOP on

begin;
insert into auth.users (id) values ('00000000-0000-0000-0000-0000000000e1'), ('00000000-0000-0000-0000-0000000000e2');
insert into public.profiles (id, nome, apelido, data_nascimento, nome_publico) values
  ('00000000-0000-0000-0000-0000000000e1', 'Rui', 'R', '1990-01-01', 'Rui_Rapido'),
  ('00000000-0000-0000-0000-0000000000e2', 'Ana', 'A', '1990-01-01', 'ana_a');
insert into public.licenses (user_id, nivel, pontos, seguranca, corridas_limpas) values
  ('00000000-0000-0000-0000-0000000000e1', 'nacional', 120, 82, 4),
  ('00000000-0000-0000-0000-0000000000e2', 'kart', 5, null, 0);

set local role anon;
do $$ begin
  -- Ninguém a pôs pública: nada.
  assert not exists (select 1 from public.cartao_licenca('rui_rapido'));
end $$;
reset role;

-- O próprio torna-a pública (pela política "perfil publico: o próprio").
do $$ begin
  perform set_config('request.jwt.claim.sub', '00000000-0000-0000-0000-0000000000e1', true);
  perform set_config('request.jwt.claims', '{"sub":"00000000-0000-0000-0000-0000000000e1"}', true);
end $$;
set local role authenticated;
insert into public.public_profile_settings (user_id, mostrar_licenca)
values ('00000000-0000-0000-0000-0000000000e1', true)
on conflict (user_id) do update set mostrar_licenca = excluded.mostrar_licenca;
reset role;

set local role anon;
do $$
declare r record;
begin
  select * into strict r from public.cartao_licenca('RUI_RAPIDO');
  assert r.nome_publico = 'Rui_Rapido' and r.nivel = 'nacional' and r.pontos = 120 and r.seguranca = 82;
  assert not exists (select 1 from public.cartao_licenca('ana_a')), 'a da Ana continua privada';
  assert not exists (select 1 from public.cartao_licenca(''));
  assert not exists (select 1 from public.cartao_licenca(null));
  assert not exists (select 1 from public.cartao_licenca(repeat('a', 41)));
  assert not exists (select 1 from public.cartao_licenca('%'));
end $$;
reset role;

-- Outra conta não consegue mudar a definição do Rui (RLS).
insert into auth.users (id) values ('00000000-0000-0000-0000-0000000000e3');
do $$ begin
  perform set_config('request.jwt.claim.sub', '00000000-0000-0000-0000-0000000000e3', true);
  perform set_config('request.jwt.claims', '{"sub":"00000000-0000-0000-0000-0000000000e3"}', true);
end $$;
set local role authenticated;
update public.public_profile_settings set mostrar_licenca = false
where user_id = '00000000-0000-0000-0000-0000000000e1';
reset role;
do $$ begin
  assert (select mostrar_licenca from public.public_profile_settings
    where user_id = '00000000-0000-0000-0000-0000000000e1'), 'outra conta não muda';
end $$;

-- O próprio volta a privada: deixa de aparecer.
do $$ begin
  perform set_config('request.jwt.claim.sub', '00000000-0000-0000-0000-0000000000e1', true);
  perform set_config('request.jwt.claims', '{"sub":"00000000-0000-0000-0000-0000000000e1"}', true);
end $$;
set local role authenticated;
update public.public_profile_settings set mostrar_licenca = false
where user_id = '00000000-0000-0000-0000-0000000000e1';
reset role;
set local role anon;
do $$ begin
  assert not exists (select 1 from public.cartao_licenca('rui_rapido'));
end $$;
reset role;
rollback;

select 'Cartão da licença: todos os testes passaram' as resultado;
