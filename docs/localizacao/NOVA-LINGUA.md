# Juntar uma língua nova (passo 6.7)

Guia para preparar uma língua nova (ex.: francês de França, `fr-FR`), segundo o
[PLANO §4.32](../PLANO.md). Verificado contra o código a 20/12/2026.

O caminho previsto no plano é: glossário → catálogo de frases → gravar a voz → textos do site e da
app → revisão por um nativo → ativar. **As vozes já seguem este caminho sem mudar código.** O site,
a app, a base de dados e o motor ainda não: a lista do que falta está no fim.

## 1. Decidir

- Escolher a língua pelo **Super Admin → Línguas pedidas** (`/pt/admin/linguas`). Mostra quantos
  pilotos pediram cada língua e país, e o plano de cada um.
- Código BCP 47 com país: `fr-FR`, `it-IT`, `de-DE`. Uma língua por país: `es-ES` não serve
  para o México.

## 2. Vozes (área da Conta B, sem mudar código)

1. **Registo:** juntar a língua a `agent/voice/locales.yaml`, com `estado: em-preparacao`, `reserva`
   (a língua dos textos da app que faltarem), `whisper` (código de 2 letras do Whisper), `voz` e
   `scene`. O `scripts/voz/verificar.py` lê o `whisper` daqui.
2. **Glossário:** acrescentar a coluna da língua a `docs/localizacao/glossario-corrida.md`
   (termos de corrida e de rádio como se dizem nesse país, e termos do produto).
3. **Frases:** escrever `agent/voice/catalog/fontes/<código>.yaml` (modelos e frases fixas), com
   os mesmos ids das outras línguas. Ids só com `[a-z0-9._]`.
4. **Catálogo:** `python3 scripts/voz/catalogo.py` gera `agent/voice/catalog/<código>.yaml`.
   Tem de dar o mesmo número de pedaços das outras línguas (hoje 1200).
5. **Amostra:** gravar umas 10 frases e pedir ao Diogo que aprove o sotaque antes de gravar tudo:
   `python3 scripts/voz/gerar_biblioteca.py --lingua <código> --ids <ids> --limite-usd 0.05`.
   Ensaiar primeiro com `--simular`. A chave do MuAPI está nos segredos do ambiente "DrivingAI",
   nunca no código.
6. **Gravar tudo:** o mesmo comando sem `--ids`. O `--limite-usd` é obrigatório: corre antes com
   `--simular`, que mostra o custo estimado.
7. **Verificar:**
   - `HF_HUB_DISABLE_XET=1 python3 scripts/voz/verificar.py --lingua <código>` (Whisper large-v3;
     com o modelo já descarregado, junta `HF_HUB_OFFLINE=1`).
     Os suspeitos regravam-se com `--regravar --lote 1 --ids …`.
   - `python3 scripts/voz/verificar_cobertura.py` confirma que todas as frases do motor têm
     pedaços.
8. **Revisão por um nativo** e, depois, `estado: beta` ou `ativa`.

### Código necessário para a voz (pequeno)

- **Números por extenso:** `scripts/voz/numeros.py` (`por_extenso`, `antes_de_nome`, `feminino`)
  tem regras escritas à mão para cada língua. Uma língua nova precisa da sua função. Sem ela, o
  `catalogo.py` e o `verificar.py` param com "língua desconhecida".
- `scripts/voz/verificar.py` → `normalizar`: só se o Whisper escrever números de forma própria
  nessa língua (como o inglês, que escreve "3.05").

## 3. Textos

- **Site:** um dicionário novo `web/src/i18n/dictionaries/<código curto>.json` com as mesmas
  chaves (hoje são 524 entradas por língua).
- **App do Windows:** uma coluna nova em `docs/localizacao/textos-app.md`, depois
  `python3 scripts/textos-app.py`. O script tem a lista das 4 línguas escrita à mão (ver em baixo).

## 4. O que ainda obriga a mudar código (para a Conta A)

Procura feita com `grep` por `"pt-BR"`, `"es-ES"`, `"en-GB"` e `"br"` em `.ts`, `.tsx`, `.rs`,
`.py`, `.js` e `.sql` (fora de `node_modules` e `target`). As 4 línguas aparecem escritas à mão
nestes sítios:

| Onde | O quê | Área |
|---|---|---|
| `web/src/i18n/config.ts` | `LOCALES`, `HTML_LANG`, `NOME_LINGUA`: as línguas do site e os caminhos `/pt /br /es /en` | A |
| `web/src/lib/debrief.ts` | tipo `Lingua`, `LINGUA_DO_SITE` e as instruções ao engenheiro por língua | A |
| `web/src/lib/voz-admin.ts`, `web/src/app/[lang]/admin/voz/page.tsx` | línguas da voz no Super Admin e a frase de exemplo de cada uma | A |
| `web/src/lib/linguas-pedidas.ts` | `JA_EXISTEM` (as línguas que já não se podem pedir) | A |
| `web/src/app/[lang]/ligar/formulario.tsx` | `"br"` → `"pt-BR"` nas datas e nos países | A |
| `supabase/migrations/…0100_base.sql` | `profiles.lingua` só aceita as 4 (`check`) | A |
| `supabase/migrations/…2400_voz_config.sql` | `voz_config.lingua` só aceita as 4 (`check`) | A |
| `supabase/migrations/…3400_linguas_pedidas.sql` | não deixa pedir as 4 que já existem | A |
| `supabase/functions/registo/handler.ts` | língua por país no registo (PT, BR, ES; o resto fica en-GB) | A |
| `supabase/functions/voz/handler.ts` | línguas aceites pela voz ElevenLabs | A |
| `agent/app/src/main.rs` | `LINGUAS` e `lingua_da_voz` (ver em baixo) | A |
| `agent/app/ui/app.js` | `LINGUAS`, `NOMES` e os textos da escolha de língua | A |
| `agent/crates/cloud/src/voz.rs` | `LINGUAS` (bibliotecas descarregadas) | A |
| `agent/crates/engineer/src/speech.rs` | teste de que as frases fixas estão nas 4 bibliotecas | A |
| `scripts/textos-app.py` | colunas lidas do `textos-app.md` | B |
| `scripts/voz/numeros.py` | números por extenso (ver acima) | B |

Proposta para "sem mexer no código": a lista das línguas ativas passa a vir de **um só sítio**.
No site e na base de dados, uma tabela `linguas` (código, caminho curto, nome, estado) que o
Super Admin ativa. Na app, o `locales.yaml` gera um ficheiro que o Rust e o `app.js` leem. Fica
como proposta: é a Conta A que decide, porque mexe em código dela.

## 5. O motor ainda escreve em português

O motor do engenheiro escreve as frases em português. O `speech.rs` traduz cada frase para ids
de pedaços gravados, iguais em todas as línguas. Por isso, em tempo real, qualquer língua com a
biblioteca gravada pode dizer as frases na sua língua.

Hoje, porém, `agent/app/src/main.rs` (`lingua_da_voz`) só deixa usar a voz PT-PT e PT-BR: ES e EN
caem para PT-PT. Assim, um piloto espanhol ou inglês ouve o engenheiro em português, embora as
bibliotecas `es-ES` e `en-GB` estejam gravadas e verificadas. Pedido à Conta A a 20/12/2026.

Fora da pista (briefing, resumo do fim da sessão, conversa), os textos vão para a ElevenLabs e
saem do motor em português. Uma língua nova também precisa desses textos traduzidos.
