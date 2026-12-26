---
name: supabase-dados
description: Esquema da base de dados Supabase (Postgres), Storage e Auth do DrivingAI — utilizadores, sessões, voltas, resumos por curva, setups, subscrições. Usar ao criar migrações, políticas RLS ou consultas.
---

# Dados no Supabase

## Princípios
- Telemetria bruta NUNCA vai para tabelas: cada volta é um ficheiro comprimido no Storage (`laps/<user_id>/<session_id>/<lap>.zst`).
- Extras da volta (app 0.2.3, contrato em `docs/formatos/EXTRAS-DA-VOLTA.md`), SÓ do dono e fora de `laps`: ficheiro `telemetria/<user_id>/<session_id>/<lap>.zst` (motor, pneus, travões e traçado dos rivais), `lap_extras` (o carro no início e no fim da volta) e `sessao_concorrentes` (os carros da sessão, sem nomes). Os dados dos outros carros têm um interruptor no servidor, desligado por omissão: `extras_concorrentes()` (a app e o site perguntam; a RLS de `sessao_concorrentes` recusa escrever com ele desligado) e muda-se em Super Admin → Extras da volta. Quem percorre o bucket `laps` (apagar a conta, exportar, custos) percorre também o `telemetria`.
- Nas tabelas ficam só resumos (tempos, setores, perdas por curva, pneus), para não estourar o plano.
- RLS ligada em todas as tabelas; cada linha de dados do piloto tem `user_id`. Política base: `user_id = auth.uid()`. Exceção explícita: dados partilhados com a equipa (ver Histórico), com a pertença verificada **no momento da leitura**.
- Migrações em `supabase/migrations/`, nunca alterações manuais no painel. Testar com `./scripts/test-supabase.sh` (Postgres local que imita o Supabase; testes da RLS e do Storage em `supabase/tests/`).
- **Nada nasce aberto:** a migração base revoga os privilégios por defeito. Cada tabela nova precisa de `grant` explícito (por coluna, quando o piloto não deve escrever tudo) e cada função nova criada pelo `postgres` (em qualquer esquema) precisa de `grant execute` explícito.
- **RLS rápida:** nas políticas, chamar `auth.uid()` e as funções de equipa dentro de `(select …)` para serem calculadas uma vez por pedido (InitPlan), nunca por linha.

## Histórico (decidido)
- Guardado enquanto a conta estiver ativa (finalidade: evolução do piloto e da equipa). Contas inativas: aviso aos 2 anos sem login, apagadas 60 dias depois (configurável no Super Admin). Opção do piloto: apagar transcrições do rádio ao fim de N meses.
- `progress_rollups` (user_id, pista, carro, condição, período `week|month|year`, início do período, melhor volta, consistência, competências) — **sempre por piloto**, atualizados no fim de cada sessão.
- Resumos da equipa: calculados a partir dos `progress_rollups` dos **membros atuais** (vista/função no servidor), nunca guardados com `team_id` nas linhas do piloto; quando alguém sai, deixa de entrar no cálculo.
- RLS para colegas de equipa (só resumos e voltas, **nunca** `radio_messages`):
  `user_id = auth.uid() OR EXISTS (select 1 from team_members m1 join team_members m2 using (team_id) where m1.user_id = auth.uid() and m2.user_id = <tabela>.user_id and m1.left_at is null and m2.left_at is null)`.
- Exportar e apagar (RGPD): cobre `sessions`, `laps`, ficheiros do Storage `laps/<user_id>/…` e `telemetria/<user_id>/…`, `lap_extras`, `sessao_concorrentes`, `radio_messages`, `progress_rollups`, setups, licença e preferências; ao apagar, os resumos de equipa deixam de o incluir automaticamente (cálculo pelos membros atuais).

## Tabelas iniciais
- `profiles` (id = auth.users.id, nome, apelido, data_nascimento, país, região, nome_público, plano) — obrigatórios no registo
- `clips` (id, user_id, session_id, momento [melhor_curva|recorde|ultrapassagem|desafio], volta, curva, duração_s, tamanho_mb, favorito, partilhado, criado_em) + ficheiros no Storage `clips/<user_id>/…` (privados; link público assinado só quando o piloto partilha; quota: Pro 40 GB; Equipa 100 GB no total + 10 GB por lugar extra (cada piloto até 40 GB); Grátis 1 GB (clips ≤ 10 MB), configurável no Super Admin; guardados ≥ 6 meses; ao encher, apagam-se primeiro os mais antigos não favoritos; avaliar Cloudflare R2 para os ficheiros por não ter custo de saída).
- `language_requests` (id, user_id, língua, país, comentário, criado_em; único por user_id+língua) — RLS: o piloto vê e apaga os seus; o Super Admin vê os totais.
- `crash_reports` (id, device_id anónimo, user_id opcional só se o piloto usar "Reportar problema", versão, windows, gpu, driver, cpu, ram, assinatura do erro, registo técnico, criado_em) — escrita só pelo servidor; leitura só no Super Admin; apagar ao fim de 90 dias.
- Países: `countries` (código ISO, nome, zona, estado [fechado|espera|aberto], língua por defeito, moeda, aberto_por, aberto_em) e `zones` (id, nome, países); `country_waitlist` (e-mail, país, criado_em). Abertos no arranque: UE-27 + BR; só o Super Admin muda o estado (nunca automático); `addresses.país` tem de ser um país com estado "aberto" e verificação no servidor no registo e no pagamento.
- `addresses` (user_id, rua, número, código_postal, localidade, região, país, validada_em, fonte [photon|manual]) — obrigatória no registo; RLS só do próprio e do servidor; nunca pública
- `billing_details` (user_id, tipo [NIF|NIF-ES|IVA-UE|CPF|CNPJ], número, validado_por [digito|vies|brasilapi], validado_em, morada de faturação se diferente) — na primeira compra ou na conta; validação do número no servidor antes de emitir fatura
- `public_profile_settings` (user_id, mostrar_melhor_volta, mostrar_ultima_volta, mostrar_licença, mostrar_datas, mostrar_país, pistas visíveis…) — tudo `false` por defeito
- `sessions` (id, user_id, jogo, ano_regras, pista, carro, tipo_sessao, condicoes jsonb, criado_em)
- `laps` (id, session_id, numero, tempo_ms, s1_ms, s2_ms, s3_ms, valida, ficheiro_storage, microsetores_ms, mapa)
- `corner_metrics` (lap_id, curva, travagem_m, vmin_kmh, aceleracao_m, delta_ms)
- `setups` (id, session_id, origem [jogo|ia], valores jsonb)
- `licenses` (user_id, nivel, pontos, seguranca, ritmo, consistencia, estilo jsonb, publico bool, atualizado_em) + `license_events` (user_id, sessao, tipo [incidente_causado, contacto, volta_apagada, corrida_limpa, treino], pontos)
- `public_setups` (id, user_id, jogo, carro, pista, condicoes, tipo, valores jsonb, ficheiro_storage, licenca_autor, tempo_ms, valido_regras jsonb, avaliacao_media, copias) + `setup_ratings`
- Classificações: vistas materializadas por jogo/carro/pista/condições/licença, só com perfis públicos
- `radio_messages` (id, session_id, user_id, origem [engenheiro|piloto|debrief], especialista, texto, volta, curva, microsetor, distancia_m, enviado_em) — transcrição; RLS só por user_id (privada, nem a equipa lê); sem áudio
- `subscriptions` (user_id, fornecedor, estado, plano, renova_em) — escrita só pelo webhook de pagamentos (service role).


## laps.microsetores_ms (contrato com a app)

- Tempo (ms inteiros) de cada microsetor: a pista partida em pedaços iguais desde a linha de meta (24 no F1 25, `DEFAULT_MICROSECTORS`).
- Só vai quando a volta tem tempo oficial (`time_estimated` falso), não passou pelas boxes e as amostras não têm buracos maiores que 20 m (`Lap::measured_microsectors_ms`). Caso contrário fica nulo: nunca se inventa.
- A soma é exatamente `tempo_ms` (arredonda-se o tempo acumulado). A tabela verifica: 1 a 100 valores, 0 a 3 600 000, sem nulos, soma = `tempo_ms` (`public.microsetores_ok`).
- O site só compara voltas válidas com a mesma contagem; volta ideal = soma dos melhores.
- Sem microsetores a app não manda a chave (uma base de dados sem a coluna aceita a volta). Mesmo assim: a migração `20261220001600` entra antes da app que a usa.

## laps.mapa (contrato com a app)

- `{"pts": [[x, z], ...], "curvas": [[n, x, z], ...]}`: x e z em metros, as posições que o jogo publica (pacote Motion), um ponto a cada 10 m, ao décimo de metro. 10 a 2000 pontos; até 60 curvas, números 1–60 sem repetir, com a numeração de `corner_metrics`.
- **De quem são os números das curvas:** `sessions.condicoes.curvas = "oficiais"` (só no F1 25, em pistas com tabela em `scripts/curvas_oficiais.py`) diz que `corner_metrics.curva` e `mapa.curvas` têm os números oficiais do circuito; o mapa traz então todas as curvas, também as sem medidas. Sem esse campo (sessões até à app 0.2.1, outros jogos) são os da app, 1, 2, 3… pela ordem das travagens. Ler sempre com `numerosOficiais()` (`web/src/lib/mapa.ts`) e nunca juntar as duas numerações por número.
- Só a volta que desenhou o mapa o leva (passou a ser a referência e as posições cobrem a volta toda). Só se insere; não se muda.
- Sem mapa a app não manda a chave. Se a base de dados responder PGRST204 (coluna ainda não existe), a app reenvia a volta sem os extras (`microsetores_ms`, `mapa`) em vez de a perder. Mesmo assim: a migração `20261220001700` entra antes da app.
- O site mostra o da melhor volta válida com mapa (senão o mais recente), com x para a direita e z para baixo, como no ecrã ao vivo.

## corner_metrics (contrato com a app)
- `curva`: número da curva na volta de referência do engenheiro (a melhor volta válida na mesma condição; à chuva, a primeira volta com pneus de chuva passa a ser a referência), pela ordem na volta.
- `travagem_m`, `aceleracao_m`: onde começa a travagem e onde volta ao acelerador a fundo (m desde a meta); `vmin_kmh`: velocidade mínima.
- `delta_ms`: tempo no troço da curva (janela da curva de referência) menos o mesmo troço na volta de referência; positivo = mais lento; `NULL` se não houver cobertura. Calculado na app (`drivingai_engineer::lap_metrics`), nunca estimado.
