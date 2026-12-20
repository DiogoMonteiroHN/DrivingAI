-- Idade mínima para criar conta: 16 anos (RGPD art. 8.º: a idade do consentimento digital
-- vai de 13 a 16 na UE; 16 serve em todos os países sem pedir a autorização dos pais). O site
-- e a função `registo` já o dizem ao piloto; isto fecha também a escrita direta no perfil.
-- Em produção não há contas abaixo dos 16 (confirmado a 20/12/2026), por isso a regra vale
-- para todas as linhas.
alter table public.profiles add constraint profiles_idade_minima
  check (data_nascimento <= (current_date - interval '16 years')::date);
