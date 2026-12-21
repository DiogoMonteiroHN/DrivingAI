-- Consumo de cada volta (passo 3.4, programa "Gestão de pneus e combustível"): o combustível
-- gasto na volta (kg), quanto subiu o desgaste do pneu mais gasto (pontos percentuais) e o
-- composto visual dos pneus (para só comparar voltas com os mesmos pneus), que a app mede com
-- os pacotes de estado do carro (7) e de danos (10) do F1 25. Só em voltas feitas
-- todas em pista; sem medida, a app não envia (voltas antigas ficam sem consumo).
--
-- Privado, como o setup da volta: o jogo trata o combustível e o desgaste como dados que não
-- se mostram aos outros jogadores ("Your Telemetry: Restricted"), e uma volta partilhada para
-- estudo é lida por quem tem sessão (a linha toda). Por isso as colunas de laps existem só para
-- a app as enviar com a volta: um gatilho muda-as para lap_consumo (só o dono lê) e deixa-as
-- vazias.

alter table public.laps
  add column combustivel_kg real
    constraint laps_combustivel_ok check (combustivel_kg is null or combustivel_kg between 0 and 10),
  add column desgaste_pct real
    constraint laps_desgaste_ok check (desgaste_pct is null or desgaste_pct between 0 and 25),
  add column composto smallint
    constraint laps_composto_ok check (composto is null or composto between 0 and 255);

comment on column public.laps.combustivel_kg is
  'Só para enviar com a volta: o gatilho laps_consumo_privado guarda-o em lap_consumo e deixa isto vazio.';
comment on column public.laps.desgaste_pct is
  'Só para enviar com a volta: o gatilho laps_consumo_privado guarda-o em lap_consumo e deixa isto vazio.';
comment on column public.laps.composto is
  'Só para enviar com a volta: o gatilho laps_consumo_privado guarda-o em lap_consumo e deixa isto vazio.';

grant insert (combustivel_kg, desgaste_pct, composto) on public.laps to authenticated;

create table public.lap_consumo (
  -- Diferida: o gatilho escreve aqui antes de a volta existir (no mesmo pedido).
  lap_id uuid primary key references public.laps (id) on delete cascade deferrable initially deferred,
  user_id uuid not null references public.profiles (id) on delete cascade,
  combustivel_kg real check (combustivel_kg is null or combustivel_kg between 0 and 10),
  desgaste_pct real check (desgaste_pct is null or desgaste_pct between 0 and 25),
  -- Composto visual do jogo (16 macio, 17 médio, 18 duro, 7 intermédio, 8 chuva…).
  composto smallint check (composto is null or composto between 0 and 255),
  check (combustivel_kg is not null or desgaste_pct is not null)
);
alter table public.lap_consumo enable row level security;
grant select on public.lap_consumo to authenticated;
create policy "consumo da volta: só o dono" on public.lap_consumo for select to authenticated
  using (user_id = (select auth.uid()));

create function public.laps_consumo_privado() returns trigger
language plpgsql security definer set search_path = '' as $$
begin
  if new.combustivel_kg is not null or new.desgaste_pct is not null then
    insert into public.lap_consumo (lap_id, user_id, combustivel_kg, desgaste_pct, composto)
    values (new.id, new.user_id, new.combustivel_kg, new.desgaste_pct, new.composto)
    on conflict (lap_id) do update
      set combustivel_kg = excluded.combustivel_kg, desgaste_pct = excluded.desgaste_pct,
          composto = excluded.composto;
  end if;
  -- Sem consumo, o composto sozinho não se guarda; a coluna de laps fica sempre vazia.
  new.combustivel_kg := null;
  new.desgaste_pct := null;
  new.composto := null;
  return new;
end $$;
revoke execute on function public.laps_consumo_privado() from public, anon, authenticated;
create trigger laps_consumo_privado before insert on public.laps
  for each row execute function public.laps_consumo_privado();
