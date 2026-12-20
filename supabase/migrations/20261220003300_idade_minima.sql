-- Idade mínima para criar conta: 16 anos (RGPD art. 8.º: a idade do consentimento digital
-- vai de 13 a 16 na UE; 16 serve em todos os países sem pedir a autorização dos pais). O site
-- e a função `registo` já o dizem ao piloto; isto fecha também a escrita direta no perfil.
-- "not valid": as contas que já existem não são revistas (só os perfis novos e as mudanças).
alter table public.profiles add constraint profiles_idade_minima
  check (data_nascimento <= (current_date - interval '16 years')::date) not valid;
