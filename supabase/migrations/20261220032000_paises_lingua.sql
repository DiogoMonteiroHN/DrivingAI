-- 6.7: a língua de cada país (countries.lingua, a língua por omissão no registo) passa a ser uma
-- língua do registo (public.linguas), em qualquer estado, como profiles.lingua e voz_config.lingua.
-- Antes era só um formato (xx-YY): um país podia apontar para uma língua que não existe.
-- Em produção, a 21/12, os 4 valores usados (pt-PT, pt-BR, es-ES, en-GB) existem todos no registo
-- (conferido só com leitura), por isso a chave não parte nada.
alter table public.countries
  add constraint countries_lingua_fkey foreign key (lingua) references public.linguas (codigo)
  on update restrict on delete restrict;
