-- Passo 2.1 (parte 2): ficheiros no Storage (skill supabase-dados).
--
-- - laps/<user_id>/<session_id>/<n>.zst: telemetria comprimida de cada volta. O próprio
--   escreve e lê; os colegas de equipa leem só as voltas que já veem na tabela `laps`
--   (a mesma regra: feitas enquanto equipa).
-- - clips/<user_id>/<ficheiro>.mp4: clips privados; partilhar é um link assinado criado
--   pelo servidor, nunca um bucket público.
-- - Sem "update": um ficheiro novo é um ficheiro novo (nada se reescreve por cima).

insert into storage.buckets (id, name, public, file_size_limit, allowed_mime_types) values
  -- Uma volta comprimida tem poucos MB; 20 MB é folga para pistas longas.
  ('laps', 'laps', false, 20 * 1024 * 1024, array['application/zstd', 'application/octet-stream']),
  -- Clips 720p de 20 s têm 5–10 MB (PLANO §4.27); o plano grátis limita a 10 MB no servidor.
  ('clips', 'clips', false, 25 * 1024 * 1024, array['video/mp4'])
on conflict (id) do nothing;

-- Voltas: escrever só na própria pasta e numa sessão própria.
create policy "laps: o próprio envia" on storage.objects for insert to authenticated
  with check (
    bucket_id = 'laps'
    and (storage.foldername(name))[1] = (select auth.uid())::text
    and name ~ '^[0-9a-f-]{36}/[0-9a-f-]{36}/[0-9]{1,3}\.zst$'
    and exists (
      select 1 from public.sessions s
      where s.id::text = (storage.foldername(name))[2] and s.user_id = (select auth.uid())
    )
  );

-- Voltas: ler as próprias e as que a RLS de `laps` deixa ver (colegas de equipa).
create policy "laps: ler" on storage.objects for select to authenticated
  using (
    bucket_id = 'laps'
    and (
      (storage.foldername(name))[1] = (select auth.uid())::text
      or exists (select 1 from public.laps l where l.ficheiro_storage = 'laps/' || name)
    )
  );

create policy "laps: o próprio apaga" on storage.objects for delete to authenticated
  using (bucket_id = 'laps' and (storage.foldername(name))[1] = (select auth.uid())::text);

-- Clips: só o próprio (enviar, ver, apagar).
create policy "clips: o próprio envia" on storage.objects for insert to authenticated
  with check (
    bucket_id = 'clips'
    and (storage.foldername(name))[1] = (select auth.uid())::text
    and name ~ '^[0-9a-f-]{36}/[0-9A-Za-z_-]{1,64}\.mp4$'
  );
create policy "clips: o próprio vê" on storage.objects for select to authenticated
  using (bucket_id = 'clips' and (storage.foldername(name))[1] = (select auth.uid())::text);
create policy "clips: o próprio apaga" on storage.objects for delete to authenticated
  using (bucket_id = 'clips' and (storage.foldername(name))[1] = (select auth.uid())::text);
