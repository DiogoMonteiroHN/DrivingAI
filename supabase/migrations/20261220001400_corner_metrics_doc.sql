-- O que guarda cada coluna de corner_metrics (contrato com a app; nunca valores inventados).
comment on table public.corner_metrics is
  'Medidas de cada curva numa volta, com a numeração das curvas da volta de referência que o engenheiro usava (a melhor volta válida na mesma condição). Calculadas na app (drivingai_engineer::lap_metrics).';
comment on column public.corner_metrics.curva is 'Número da curva na volta de referência (1, 2, 3…, pela ordem na volta).';
comment on column public.corner_metrics.travagem_m is 'Onde começa a travagem (m desde a meta). Se só levanta o pé, onde larga o acelerador.';
comment on column public.corner_metrics.vmin_kmh is 'Velocidade mínima na curva (km/h).';
comment on column public.corner_metrics.aceleracao_m is 'Onde volta ao acelerador a fundo (m desde a meta).';
comment on column public.corner_metrics.delta_ms is 'Tempo no troço da curva (janela da curva de referência: antes da travagem até depois da aceleração) menos o tempo no mesmo troço na volta de referência. Positivo = mais lento. NULL se alguma das voltas não cobrir o troço.';
