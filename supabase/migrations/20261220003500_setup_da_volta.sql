-- O setup com que cada volta foi feita (pacote Car Setups do jogo, passo 2.8): a app envia-o
-- com a volta (coluna laps.setup no pedido); o piloto pode depois partilhá-lo na biblioteca
-- (public_setups). Só números e sim/não com nomes curtos, até 2 níveis (a mesma regra dos
-- setups públicos, setup_valores_ok), e pequeno.
--
-- Privado: uma volta partilhada para estudo é lida por quem tem sessão (a linha toda); o
-- setup não pode ir com ela. Por isso fica numa tabela à parte (lap_setups) que só o dono
-- lê: a coluna laps.setup existe só para a app o enviar com a volta, e um gatilho muda-o para
-- lap_setups e deixa a coluna vazia.
alter table public.laps add column setup jsonb
  constraint laps_setup_ok check (setup is null or (public.setup_valores_ok(setup) and pg_column_size(setup) < 8192));

comment on column public.laps.setup is
  'Só para enviar com a volta: o gatilho laps_setup_privado guarda-o em lap_setups e deixa isto vazio.';

grant insert (setup) on public.laps to authenticated;

create table public.lap_setups (
  -- Diferida: o gatilho escreve aqui antes de a volta existir (no mesmo pedido).
  lap_id uuid primary key references public.laps (id) on delete cascade deferrable initially deferred,
  user_id uuid not null references public.profiles (id) on delete cascade,
  setup jsonb not null check (public.setup_valores_ok(setup) and pg_column_size(setup) < 8192)
);
alter table public.lap_setups enable row level security;
grant select on public.lap_setups to authenticated;
create policy "setup da volta: só o dono" on public.lap_setups for select to authenticated
  using (user_id = (select auth.uid()));

create function public.laps_setup_privado() returns trigger
language plpgsql security definer set search_path = '' as $$
begin
  if new.setup is not null then
    insert into public.lap_setups (lap_id, user_id, setup) values (new.id, new.user_id, new.setup)
    on conflict (lap_id) do update set setup = excluded.setup;
    new.setup := null;
  end if;
  return new;
end $$;
revoke execute on function public.laps_setup_privado() from public, anon, authenticated;
create trigger laps_setup_privado before insert on public.laps
  for each row execute function public.laps_setup_privado();
