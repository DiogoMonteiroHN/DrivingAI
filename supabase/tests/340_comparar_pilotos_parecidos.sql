-- Comparação com pilotos parecidos (3.6): só agregados, só com 20 ou mais pilotos do mesmo
-- nível que já mostram essa melhor volta e o nível em público; nunca ids nem nomes.
\set ON_ERROR_STOP on

begin;
-- O piloto (nacional) e 24 outros: 20 nacionais que mostram tudo (90 001 … 90 020 ms em
-- seco), 1 nacional que não mostra a licença, 1 de outro nível, 1 que não mostra a pista e 1
-- que não mostra a melhor volta.
insert into auth.users (id) select ('00000000-0000-0000-0000-0000000001' || lpad(i::text, 2, '0'))::uuid from generate_series(0, 24) i;
insert into public.profiles (id, nome, apelido, data_nascimento, nome_publico)
  select ('00000000-0000-0000-0000-0000000001' || lpad(i::text, 2, '0'))::uuid, 'P', 'X', '1990-01-01', 'par_' || i
  from generate_series(0, 24) i;
insert into public.licenses (user_id, nivel)
  select ('00000000-0000-0000-0000-0000000001' || lpad(i::text, 2, '0'))::uuid, case when i = 22 then 'kart' else 'nacional' end
  from generate_series(0, 24) i;
insert into public.public_profile_settings (user_id, mostrar_melhor_volta, mostrar_licenca, todas_pistas, pistas_visiveis)
  select ('00000000-0000-0000-0000-0000000001' || lpad(i::text, 2, '0'))::uuid,
         i <> 24, i <> 21, i <> 23, '{}'
  from generate_series(1, 24) i;
insert into public.sessions (id, user_id, jogo, ano_regras, pista, carro, tipo_sessao, condicoes)
  select ('00000000-0000-0000-0000-0000000002' || lpad(i::text, 2, '0'))::uuid,
         ('00000000-0000-0000-0000-0000000001' || lpad(i::text, 2, '0'))::uuid,
         'f1-25', 2026, 'pista:10', 'f1', 'treino', '{"inicio": "seco"}'
  from generate_series(0, 24) i;
-- O piloto: 90 010,5 → 90 010 (entre 10 e 11 dos 20); os outros, 90 000 + i (só os 1–20 contam).
insert into public.laps (session_id, user_id, numero, tempo_ms, valida)
  select ('00000000-0000-0000-0000-0000000002' || lpad(i::text, 2, '0'))::uuid,
         ('00000000-0000-0000-0000-0000000001' || lpad(i::text, 2, '0'))::uuid,
         1, case when i = 0 then 90010 else 90000 + i end, true
  from generate_series(0, 24) i;
-- Uma volta inválida mais rápida de um do grupo não conta; uma pista do ACC (não pública) também não.
insert into public.laps (session_id, user_id, numero, tempo_ms, valida) values
  ('00000000-0000-0000-0000-000000000201', '00000000-0000-0000-0000-000000000101', 2, 80000, false);
insert into public.sessions (id, user_id, jogo, ano_regras, pista, carro, tipo_sessao, condicoes) values
  ('00000000-0000-0000-0000-000000000299', '00000000-0000-0000-0000-000000000100', 'acc', 2026, 'monza', 'gt3', 'treino', '{"inicio": "seco"}');
insert into public.laps (session_id, user_id, numero, tempo_ms, valida) values
  ('00000000-0000-0000-0000-000000000299', '00000000-0000-0000-0000-000000000100', 1, 100000, true);

-- 4.5: as voltas enviadas pela app levam o ficheiro da telemetria, já no Storage.
update public.laps set ficheiro_storage = 'laps/' || user_id || '/' || session_id || '/' || numero || '.zst'
where ficheiro_storage is null;
insert into storage.objects (bucket_id, name, metadata, created_at)
select 'laps', substr(l.ficheiro_storage, 6), '{"size": 100000}', now() - interval '30 days' from public.laps l
where l.ficheiro_storage is not null
on conflict (bucket_id, name) do nothing;

-- A vista das melhores voltas atualiza-se de hora a hora (aqui, à mão).
select public.atualizar_melhores_voltas_pista();
-- Ninguém a lê diretamente.
do $$ begin
  assert not has_table_privilege('authenticated', 'public.melhores_voltas_pista', 'select');
  assert not has_table_privilege('anon', 'public.melhores_voltas_pista', 'select');
  assert not has_function_privilege('authenticated', 'public.atualizar_melhores_voltas_pista()', 'execute');
end $$;
do $$ begin
  perform set_config('request.jwt.claim.sub', '00000000-0000-0000-0000-000000000100', true);
  perform set_config('request.jwt.claims', '{"sub":"00000000-0000-0000-0000-000000000100"}', true);
end $$;
set local role authenticated;
do $$
declare r record;
begin
  assert (select count(*) from public.comparar_pilotos_parecidos()) = 1, 'só a pista pública do F1 25';
  select * into strict r from public.comparar_pilotos_parecidos();
  assert r.jogo = 'f1-25' and r.pista = 'pista:10' and r.condicao = 'seco' and r.nivel = 'nacional';
  assert r.minha_melhor_ms = 90010;
  assert r.pilotos = 20, 'só os 20 que mostram tudo, do mesmo nível: ' || coalesce(r.pilotos::text, 'null');
  assert r.mediana_ms = 90011 and r.p25_ms = 90006 and r.p75_ms = 90015,
    format('%s %s %s', r.mediana_ms, r.p25_ms, r.p75_ms);
end $$;
reset role;

-- Com 19 no grupo (um desliga a partilha: conta logo, sem esperar pela vista): nada de
-- agregados (nem o número).
update public.public_profile_settings set mostrar_melhor_volta = false
  where user_id = '00000000-0000-0000-0000-000000000120';
set local role authenticated;
do $$
declare r record;
begin
  select * into strict r from public.comparar_pilotos_parecidos();
  assert r.minha_melhor_ms = 90010;
  assert r.pilotos is null and r.mediana_ms is null and r.p25_ms is null and r.p75_ms is null;
end $$;
reset role;

-- Sem licença: nenhuma linha. Anónimo: sem acesso.
delete from public.licenses where user_id = '00000000-0000-0000-0000-000000000100';
set local role authenticated;
do $$ begin
  assert (select count(*) from public.comparar_pilotos_parecidos()) = 0;
end $$;
reset role;
do $$ begin
  assert not has_function_privilege('anon', 'public.comparar_pilotos_parecidos()', 'execute');
  assert has_function_privilege('authenticated', 'public.comparar_pilotos_parecidos()', 'execute');
end $$;
rollback;

select 'Comparar pilotos parecidos: todos os testes passaram' as resultado;
