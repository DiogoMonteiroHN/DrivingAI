-- O país da morada deixa de se poder mudar com a sessão do piloto (decisão do Diogo, 21/12):
-- muda onde se vende e o IVA; corrige-se por e-mail (Política de Privacidade §6). O resto da
-- morada continua a corrigir-se em O meu perfil (função corrigir-morada, que nunca muda o
-- país). Só tira esta permissão; o registo (public.registar, inserção) não muda.
revoke update (pais) on public.addresses from authenticated;
