-- Países no arranque (PLANO §4.21): UE-27 + Brasil abertos; o resto fechado até o
-- Super Admin os abrir. A zona "União Europeia" abre e fecha inteira (regulamento contra
-- o bloqueio geográfico).

insert into public.zones (id, nome) values
  ('ue', 'União Europeia'),
  ('lusofonia', 'Lusofonia'),
  ('america-sul', 'América do Sul'),
  ('america-norte', 'América do Norte'),
  ('reino-unido-irlanda', 'Reino Unido e Irlanda'),
  ('resto-europa', 'Resto da Europa');

insert into public.countries (code, nome, zone_id, estado, lingua, moeda) values
  ('PT', 'Portugal', 'ue', 'aberto', 'pt-PT', 'EUR'),
  ('ES', 'Espanha', 'ue', 'aberto', 'es-ES', 'EUR'),
  ('AT', 'Áustria', 'ue', 'aberto', 'en-GB', 'EUR'),
  ('BE', 'Bélgica', 'ue', 'aberto', 'en-GB', 'EUR'),
  ('BG', 'Bulgária', 'ue', 'aberto', 'en-GB', 'EUR'),
  ('CY', 'Chipre', 'ue', 'aberto', 'en-GB', 'EUR'),
  ('CZ', 'Chéquia', 'ue', 'aberto', 'en-GB', 'EUR'),
  ('DE', 'Alemanha', 'ue', 'aberto', 'en-GB', 'EUR'),
  ('DK', 'Dinamarca', 'ue', 'aberto', 'en-GB', 'EUR'),
  ('EE', 'Estónia', 'ue', 'aberto', 'en-GB', 'EUR'),
  ('FI', 'Finlândia', 'ue', 'aberto', 'en-GB', 'EUR'),
  ('FR', 'França', 'ue', 'aberto', 'en-GB', 'EUR'),
  ('GR', 'Grécia', 'ue', 'aberto', 'en-GB', 'EUR'),
  ('HR', 'Croácia', 'ue', 'aberto', 'en-GB', 'EUR'),
  ('HU', 'Hungria', 'ue', 'aberto', 'en-GB', 'EUR'),
  ('IE', 'Irlanda', 'ue', 'aberto', 'en-GB', 'EUR'),
  ('IT', 'Itália', 'ue', 'aberto', 'en-GB', 'EUR'),
  ('LT', 'Lituânia', 'ue', 'aberto', 'en-GB', 'EUR'),
  ('LU', 'Luxemburgo', 'ue', 'aberto', 'en-GB', 'EUR'),
  ('LV', 'Letónia', 'ue', 'aberto', 'en-GB', 'EUR'),
  ('MT', 'Malta', 'ue', 'aberto', 'en-GB', 'EUR'),
  ('NL', 'Países Baixos', 'ue', 'aberto', 'en-GB', 'EUR'),
  ('PL', 'Polónia', 'ue', 'aberto', 'en-GB', 'EUR'),
  ('RO', 'Roménia', 'ue', 'aberto', 'en-GB', 'EUR'),
  ('SE', 'Suécia', 'ue', 'aberto', 'en-GB', 'EUR'),
  ('SI', 'Eslovénia', 'ue', 'aberto', 'en-GB', 'EUR'),
  ('SK', 'Eslováquia', 'ue', 'aberto', 'en-GB', 'EUR'),
  ('BR', 'Brasil', 'lusofonia', 'aberto', 'pt-BR', 'BRL'),
  ('AO', 'Angola', 'lusofonia', 'fechado', 'pt-PT', 'EUR'),
  ('MZ', 'Moçambique', 'lusofonia', 'fechado', 'pt-PT', 'EUR'),
  ('AR', 'Argentina', 'america-sul', 'fechado', 'es-ES', 'EUR'),
  ('US', 'Estados Unidos', 'america-norte', 'fechado', 'en-GB', 'USD'),
  ('GB', 'Reino Unido', 'reino-unido-irlanda', 'fechado', 'en-GB', 'GBP'),
  ('CH', 'Suíça', 'resto-europa', 'fechado', 'en-GB', 'EUR'),
  ('NO', 'Noruega', 'resto-europa', 'fechado', 'en-GB', 'EUR');
-- ⚠️ Moeda dos países fechados por confirmar ao abri-los (o pagamento é em EUR no arranque;
-- o Brasil em BRL a confirmar com o Stripe).
