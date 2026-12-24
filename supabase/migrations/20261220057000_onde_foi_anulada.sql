-- Onde o jogo anulou a volta (metros desde a meta), para o site dizer "anulada na curva N" em
-- vez de só "inválida". A app só o envia quando viu o momento em que a volta passou de válida
-- a anulada; ligada a meio da volta, com pacotes perdidos ou depois de um flashback para trás
-- do sítio, fica vazio (nunca um palpite). As voltas antigas ficam vazias.
--
-- Vê-a quem já via `valida`: o piloto e os colegas de equipa (a política "voltas: ler"). Não é
-- privada como o combustível e o desgaste (o jogo não a esconde aos outros jogadores), e não
-- aparece nas voltas abertas a todos: essas só saem pelas funções, com as colunas escolhidas,
-- e só voltas válidas se podem abrir.
--
-- Sem regra a ligar a coluna a `valida`: uma volta estranha perdia-se inteira por um extra.
alter table public.laps
  add column anulada_m real
    constraint laps_anulada_ok check (anulada_m is null or anulada_m between 0 and 30000);

comment on column public.laps.anulada_m is
  'Onde o jogo anulou a volta (m desde a meta). 0 = já começou anulada (a falta foi antes da meta ou logo a seguir). NULL = volta válida, ou não se sabe onde. Calculada na app (drivingai_session).';

grant insert (anulada_m) on public.laps to authenticated;

-- A primeira volta de referência da sessão também tem medidas: não há com que a comparar.
comment on column public.corner_metrics.delta_ms is
  'Tempo no troço da curva (janela da curva de referência: antes da travagem até depois da aceleração) menos o tempo no mesmo troço na volta de referência. Positivo = mais lento. NULL se não havia referência com que comparar: a volta que foi ela própria a primeira referência da sessão, ou uma sessão sem nenhuma volta válida na mesma condição.';
