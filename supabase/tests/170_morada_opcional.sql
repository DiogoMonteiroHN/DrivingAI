-- Morada sem número de porta nem região (Irlanda rural, Luxemburgo, Malta): regista e valida.
\set ON_ERROR_STOP on

begin;
insert into auth.users (id) values ('00000000-0000-0000-0000-0000000000a9');
do $$ begin
  perform set_config('request.jwt.claim.sub', '00000000-0000-0000-0000-0000000000a9', true);
  perform set_config('request.jwt.claims', '{"sub":"00000000-0000-0000-0000-0000000000a9"}', true);
end $$;
set local role authenticated;
select public.registar(
  '{"nome": "Mia", "apelido": "M", "data_nascimento": "1990-01-01", "nome_publico": "mia_m"}',
  '{"rua": "Rue A", "numero": "  ", "codigo_postal": "L-1009", "localidade": "Luxembourg", "regiao": "", "pais": "lu"}'
);
reset role;
do $$
declare a public.addresses%rowtype;
begin
  select * into a from public.addresses where user_id = '00000000-0000-0000-0000-0000000000a9';
  assert a.numero is null and a.regiao is null and a.complemento is null, format('%s', a);
  -- A validação compara também os campos que faltam.
  assert public.marcar_morada_validada('00000000-0000-0000-0000-0000000000a9',
    '{"rua": "Rue A", "codigo_postal": "L-1009", "localidade": "Luxembourg", "pais": "LU"}', 'photon');
end $$;
rollback;

select 'Morada opcional: todos os testes passaram' as resultado;
