-- Categoria do carro: voltas de F1 e de F2 na mesma pista nunca entram na mesma tabela, melhor
-- volta, evolução ou comparação. (Sem a migração 20261220056000 a primeira linha já falha.)
\set ON_ERROR_STOP on

begin;
insert into auth.users (id) values
  ('00000000-0000-0000-0000-0000000620a1'), ('00000000-0000-0000-0000-0000000620a2');
insert into public.profiles (id, nome, apelido, data_nascimento, nome_publico) values
  ('00000000-0000-0000-0000-0000000620a1', 'Ana', 'A', '1990-01-01', 'cat_ana'),
  ('00000000-0000-0000-0000-0000000620a2', 'Bruno', 'B', '1990-01-01', 'cat_bruno');
insert into public.licenses (user_id, nivel) values
  ('00000000-0000-0000-0000-0000000620a1', 'nacional'), ('00000000-0000-0000-0000-0000000620a2', 'nacional');
insert into public.public_profile_settings (user_id, mostrar_melhor_volta, mostrar_ultima_volta,
  mostrar_licenca, mostrar_datas, mostrar_pais, pistas_visiveis, todas_pistas) values
  ('00000000-0000-0000-0000-0000000620a1', true, true, true, true, false, '{}', true),
  ('00000000-0000-0000-0000-0000000620a2', true, true, true, true, false, '{}', true);
-- A Ana andou de F2 e de F1 (2026 e 2025) em Sakhir; o Bruno só de F2 e com um carro em texto
-- livre (escrito pela API).
insert into public.sessions (id, user_id, jogo, ano_regras, pista, carro, tipo_sessao, condicoes, created_at) values
  ('00000000-0000-0000-0000-00000620b001', '00000000-0000-0000-0000-0000000620a1', 'f1-25', 2026, 'pista:3', 'f2', 'treino', '{"inicio":"seco"}', now() - interval '60 days'),
  ('00000000-0000-0000-0000-00000620b002', '00000000-0000-0000-0000-0000000620a1', 'f1-25', 2026, 'pista:3', 'f1', 'treino', '{"inicio":"seco"}', now() - interval '2 days'),
  ('00000000-0000-0000-0000-00000620b003', '00000000-0000-0000-0000-0000000620a1', 'f1-25', 2025, 'pista:3', 'f1-2025', 'treino', '{"inicio":"seco"}', now() - interval '1 day'),
  ('00000000-0000-0000-0000-00000620b004', '00000000-0000-0000-0000-0000000620a2', 'f1-25', 2026, 'pista:3', 'f2', 'treino', '{"inicio":"seco"}', now() - interval '2 days'),
  ('00000000-0000-0000-0000-00000620b005', '00000000-0000-0000-0000-0000000620a2', 'f1-25', 2026, 'pista:3', 'compra já', 'treino', '{"inicio":"seco"}', now() - interval '2 days');
insert into public.laps (session_id, user_id, numero, tempo_ms, valida) values
  ('00000000-0000-0000-0000-00000620b001', '00000000-0000-0000-0000-0000000620a1', 1, 104000, true),
  ('00000000-0000-0000-0000-00000620b002', '00000000-0000-0000-0000-0000000620a1', 1, 92000, true),
  ('00000000-0000-0000-0000-00000620b003', '00000000-0000-0000-0000-0000000620a1', 1, 91000, true),
  ('00000000-0000-0000-0000-00000620b004', '00000000-0000-0000-0000-0000000620a2', 1, 103000, true),
  ('00000000-0000-0000-0000-00000620b005', '00000000-0000-0000-0000-0000000620a2', 1, 90000, true);
update public.laps set ficheiro_storage = 'laps/' || user_id || '/' || session_id || '/' || numero || '.zst'
where ficheiro_storage is null;
insert into storage.objects (bucket_id, name, metadata, created_at)
select 'laps', substr(l.ficheiro_storage, 6), '{"size": 100000}', now() - interval '30 days' from public.laps l
where l.ficheiro_storage is not null
on conflict (bucket_id, name) do nothing;

set local role anon;
do $$ begin
  -- Sem dizer o carro (o site antigo): só o F1 de 2026.
  assert (select string_agg(nome_publico || ':' || tempo_ms, ',' order by posicao) from public.classificacao('f1-25', 'pista:3')) = 'cat_ana:92000', 'F1';
  assert (select string_agg(nome_publico || ':' || tempo_ms, ',' order by posicao)
          from public.classificacao(p_jogo => 'f1-25', p_pista => 'pista:3', p_carro => 'f2')) = 'cat_bruno:103000,cat_ana:104000', 'F2';
  assert (select string_agg(nome_publico || ':' || tempo_ms, ',' order by posicao)
          from public.classificacao(p_jogo => 'f1-25', p_pista => 'pista:3', p_carro => 'f1-2025')) = 'cat_ana:91000', 'F1 2025';
  -- Um carro em texto livre nunca aparece em público, nem a pedido.
  assert (select count(*) from public.classificacao(p_jogo => 'f1-25', p_pista => 'pista:3', p_carro => 'compra já')) = 0, 'texto livre';
  assert (select pilotos from public.pistas_classificacao('f1-25') where pista = 'pista:3') = 1, 'pistas do F1';
  assert (select pilotos from public.pistas_classificacao('f1-25', 'f2') where pista = 'pista:3') = 2, 'pistas da F2';
  assert (select string_agg(carro || ':' || pilotos, ',' order by carro collate "C") from public.carros_classificacao('f1-25')
          where carro in ('f1-2025', 'f2', 'compra já')) = 'f1-2025:1,f2:2', 'carros';
  -- Página do piloto: uma linha por carro; a evolução não compara a F2 de há dois meses com o F1 de agora.
  assert (select string_agg(carro || ':' || melhor_ms || ':' || ultima_ms, ',' order by carro collate "C") from public.voltas_piloto('cat_ana'))
         = 'f1:92000:92000,f1-2025:91000:91000,f2:104000:104000', 'página da Ana';
  assert (select string_agg(carro, ',') from public.voltas_piloto('cat_bruno')) = 'f2', 'página do Bruno';
  assert (select count(*) from public.evolucao_piloto('cat_ana')) = 0, 'evolução entre carros diferentes';
end $$;
reset role;

-- Internas: ninguém as chama pela API.
do $$ begin
  assert not has_function_privilege('anon', 'public.carros_pistas_classificacao(text)', 'execute');
  assert not has_function_privilege('authenticated', 'public.carros_pistas_classificacao(text)', 'execute');
  assert not has_function_privilege('anon', 'public.carro_publico(text, text)', 'execute');
  assert public.carro_publico('f1-25', 'formula-8') and not public.carro_publico('f1-25', 'formula-08')
     and not public.carro_publico('iracing', 'f1') and not public.carro_publico('f1-25', null), 'carros públicos';
end $$;

-- Comparação com pilotos do mesmo nível: 20 pilotos de F1 não servem para comparar a F2.
insert into auth.users (id) select ('00000000-0000-0000-0000-0000006201' || lpad(i::text, 2, '0'))::uuid from generate_series(1, 20) i;
insert into public.profiles (id, nome, apelido, data_nascimento, nome_publico)
  select ('00000000-0000-0000-0000-0000006201' || lpad(i::text, 2, '0'))::uuid, 'P', 'X', '1990-01-01', 'cat_' || i from generate_series(1, 20) i;
insert into public.licenses (user_id, nivel)
  select ('00000000-0000-0000-0000-0000006201' || lpad(i::text, 2, '0'))::uuid, 'nacional' from generate_series(1, 20) i;
insert into public.public_profile_settings (user_id, mostrar_melhor_volta, mostrar_licenca, todas_pistas, pistas_visiveis)
  select ('00000000-0000-0000-0000-0000006201' || lpad(i::text, 2, '0'))::uuid, true, true, true, '{}' from generate_series(1, 20) i;
insert into public.sessions (id, user_id, jogo, ano_regras, pista, carro, tipo_sessao, condicoes)
  select ('00000000-0000-0000-0000-0000006202' || lpad(i::text, 2, '0'))::uuid,
         ('00000000-0000-0000-0000-0000006201' || lpad(i::text, 2, '0'))::uuid,
         'f1-25', 2026, 'pista:3', 'f1', 'treino', '{"inicio": "seco"}' from generate_series(1, 20) i;
insert into public.laps (session_id, user_id, numero, tempo_ms, valida)
  select ('00000000-0000-0000-0000-0000006202' || lpad(i::text, 2, '0'))::uuid,
         ('00000000-0000-0000-0000-0000006201' || lpad(i::text, 2, '0'))::uuid, 1, 92000 + i, true from generate_series(1, 20) i;
update public.laps set ficheiro_storage = 'laps/' || user_id || '/' || session_id || '/' || numero || '.zst'
where ficheiro_storage is null;
insert into storage.objects (bucket_id, name, metadata, created_at)
select 'laps', substr(l.ficheiro_storage, 6), '{"size": 100000}', now() - interval '30 days' from public.laps l
where l.ficheiro_storage is not null
on conflict (bucket_id, name) do nothing;
select public.atualizar_melhores_voltas_pista();
do $$ begin
  perform set_config('request.jwt.claim.sub', '00000000-0000-0000-0000-0000000620a1', true);
  perform set_config('request.jwt.claims', '{"sub":"00000000-0000-0000-0000-0000000620a1"}', true);
end $$;
set local role authenticated;
do $$ begin
  assert (select minha_melhor_ms = 92000 and pilotos = 20 from public.comparar_pilotos_parecidos() where carro = 'f1'), 'grupo do F1';
  assert (select minha_melhor_ms = 104000 and pilotos is null from public.comparar_pilotos_parecidos() where carro = 'f2'), 'sem grupo na F2';
end $$;
reset role;
rollback;

select 'Categoria do carro: todos os testes passaram' as resultado;
