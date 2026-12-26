# Juntar uma língua nova (passo 6.7)

Guia para preparar uma língua nova (ex.: francês de França, `fr-FR`), segundo o
[PLANO §4.32](../PLANO.md). Verificado contra o código a 20/12/2026.

O caminho previsto no plano é: glossário → catálogo de frases → gravar a voz → textos do site e da
app → revisão por um nativo → ativar. **As vozes quase seguem este caminho sem mudar código:** só
falta a regra dos números de cada língua (secção 2). O site, a app, a base de dados e o motor ainda
não: a lista do que falta está no fim.

## 1. Decidir

- Escolher a língua pelo **Super Admin → Línguas pedidas** (`/pt/admin/linguas`). Mostra quantos
  pilotos pediram cada língua e país, e o plano de cada um.
- Código BCP 47 com país: `fr-FR`, `it-IT`, `de-DE`. Uma língua por país: `es-ES` não serve
  para o México.

## 2. Vozes (área da Conta B)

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
     com o modelo já descarregado, junta `HF_HUB_OFFLINE=1`). Compara o que o Whisper ouve com o
     texto de cada pedaço.
   - Os suspeitos regravam-se um a um:
     `python3 scripts/voz/gerar_biblioteca.py --lingua <código> --ids … --regravar --lote 1 --limite-usd 0.05`.
   - `python3 scripts/voz/verificar_cobertura.py` confirma que cada pedaço do catálogo tem áudio
     gravado e atual. Quem confirma que todas as frases do motor têm pedaços são os testes do
     `agent/crates/engineer/src/speech.rs` (área da Conta A).
8. **Revisão por um nativo** e, depois, `estado: beta` ou `ativa`.

### Código necessário para a voz (pequeno)

- **Números por extenso:** `scripts/voz/numeros.py` tem regras escritas à mão para cada língua.
  - `por_extenso`: sem a função da língua nova, o `verificar.py` para sempre com "língua
    desconhecida". O `catalogo.py` só para se a fonte não trouxer os números escritos (secção
    `numeros:` da fonte).
  - `feminino` e `antes_de_nome` **não param**: devolvem o texto igual. Em francês ficava "un" onde
    devia ser "une", sem aviso. Escrever estas regras para cada língua nova.
- `scripts/voz/verificar.py` → `normalizar`: só se o Whisper escrever números de forma própria
  nessa língua (como o inglês, que escreve "3.05").

## 3. Textos

- **Site:** um dicionário novo `web/src/i18n/dictionaries/<código curto>.json` com as mesmas
  chaves das outras línguas (as 4 têm as mesmas). Hoje é preciso também registá-lo à mão no
  `web/src/i18n/dictionaries.ts`.
- **Páginas legais:** termos, privacidade e cookies em `web/src/legal/<código curto>.ts`,
  registados em `web/src/legal/index.ts`. Revistos por um advogado do país.
- **App do Windows:** uma coluna nova em `docs/localizacao/textos-app.md`, depois
  `python3 scripts/textos-app.py`. O script tem a lista das 4 línguas escrita à mão (ver em baixo).

## 3a. Abrir a língua (Super Admin → Línguas)

A página Super Admin → Línguas mostra, para cada língua, o que falta para a abrir, e só deixa passar
a **beta** ou **ativa** uma língua pronta (a ação do servidor volta a verificar). Pronta quer dizer:

- textos do site: o dicionário tem todas as chaves do `pt.json`, sem textos vazios;
- páginas legais em `web/src/legal/<caminho>.ts`;
- textos da app e do motor: a coluna da língua em `textos-app.md` e `textos-motor.md`, sem células vazias;
- biblioteca de voz: todos os pedaços do catálogo gravados e atuais (a mesma regra do
  `verificar_cobertura.py`) e já verificada com o Whisper (existe `verificacao.json`). Os suspeitos
  por regravar ou aprovar ao ouvido aparecem como **aviso**, mas não impedem abrir. Limite: o
  `verificacao.json` não diz que pedaços foram ouvidos, por isso não prova que todos o foram;
- voz da conversa configurada em Super Admin → Voz (lida da base de dados).

Os quatro primeiros vêm de `web/src/i18n/prontidao.json`, gerado por
`python3 scripts/prontidao-linguas.py` (o `scripts/test-supabase.sh` falha se estiver desatualizado:
correr o script depois de mudar textos ou vozes). Por isso a página mostra o estado do **último
deploy** do site. Não se verifica sozinha a revisão por um nativo nem as páginas legais revistas por
um advogado. A base de dados não vê o repositório: um Super Admin que chame `definir_estado_lingua`
diretamente pela API salta esta verificação. Só **subir** de estado (em preparação → beta → ativa) exige
a língua pronta: descer (ativa → beta, ou fechar) e guardar o estado que já tem passam sempre.
⚠️ A verificação não corre em GitHub Actions (só em `scripts/test-supabase.sh`, local): depois de
mudar textos ou vozes, correr `python3 scripts/prontidao-linguas.py` e juntar o ficheiro ao PR.

## 4. O que ainda obriga a mudar código (para a Conta A)

Procura feita com `grep` por `"pt-BR"`, `"es-ES"`, `"en-GB"` e `"br"` em `.ts`, `.tsx`, `.rs`,
`.py`, `.js` e `.sql` (fora de `node_modules` e `target`), completada pelo revisor. As 4 línguas
aparecem escritas à mão nestes sítios (fora os testes: `debrief.test.ts`,
`supabase/functions/voz/handler.test.ts`, `supabase/tests/130_voz_config.sql`, `speech.rs`):

| Onde | O quê | Área |
|---|---|---|
| `web/src/i18n/config.ts` | `LOCALES`, `HTML_LANG`, `NOME_LINGUA`, `FUSO`, `SEP_DECIMAL`: as línguas do site e os caminhos `/pt /br /es /en` | A |
| `web/src/i18n/dictionaries.ts` | carrega os 4 dicionários, um a um | A |
| `web/src/legal/index.ts` | as páginas legais de cada língua | A |
| `web/src/lib/debrief.ts` | tipo `Lingua`, `LINGUA_DO_SITE` e as instruções ao engenheiro por língua | A |
| `web/src/lib/voz-admin.ts`, `web/src/app/[lang]/admin/voz/page.tsx` | línguas da voz no Super Admin e a frase de exemplo de cada uma | A |
| `web/src/lib/linguas-pedidas.ts` | `JA_EXISTEM` (as línguas que já não se podem pedir) | A |
| `web/src/app/[lang]/ligar/formulario.tsx` | `"br"` → `"pt-BR"` nas datas e nos países | A |
| `supabase/migrations/…0100_base.sql` | `profiles.lingua` só aceita as 4 (`check`) | A |
| `supabase/migrations/…2400_voz_config.sql` | `voz_config.lingua` só aceita as 4 (`check`) | A |
| `supabase/migrations/…3400_linguas_pedidas.sql` | não deixa pedir as 4 que já existem | A |
| `supabase/functions/registo/handler.ts` | língua por país no registo (PT, BR, ES; o resto fica en-GB) | A |
| `supabase/functions/voz/handler.ts` | línguas aceites pela voz ElevenLabs | A |
| `supabase/functions/voz/index.ts` | um segredo por língua (`ELEVENLABS_VOZ_PT_PT`…) e a escolha da voz | A |
| `supabase/migrations/…0200_paises.sql` | a língua de cada país (a França, por exemplo, fica en-GB) | A |
| `agent/app/src/main.rs` | ~~`LINGUAS`~~ lê do registo (`drivingai_cloud::linguas`); `lingua_da_voz` continua a decidir se a voz da língua pode ser usada (ver em baixo) | A |
| `agent/app/ui/app.js` | ~~`LINGUAS`, `NOMES`, separador decimal~~ leem do registo (`linguas.js`); os textos da escolha de língua vêm do `textos-app.md`; ficam à mão `FALADAS` e o espaço antes de "%" | A |
| `agent/crates/cloud/src/voz.rs` | ~~`LINGUAS`~~ lê do registo (`cloud/src/linguas.rs`) | A |
| `agent/crates/engineer/src/voice_request.rs` e `prefs/temas.rs` | o que o piloto diz ao rádio em cada língua: pedidos curtos, palavras que pedem silêncio sobre um tema, temas e números das curvas (sem elas, nessa língua o engenheiro responde "Não percebi, podes repetir?") | A |
| `agent/crates/engineer/src/speech.rs` | teste de que as frases fixas estão nas 4 bibliotecas | A |
| `scripts/textos-app.py` | colunas lidas do `textos-app.md` | B |
| `scripts/voz/numeros.py` | números por extenso (ver acima) | B |

Na app (6.7, Conta A, 21/12/2026): as línguas ativas de `agent/voice/locales.yaml` são escritas por `python3 scripts/linguas-app.py` em `agent/crates/cloud/src/linguas.rs` (Rust) e `agent/app/ui/linguas.js` (janela). O teste `linguas_iguais_ao_registo` (`agent/crates/cloud/src/tests.rs`) falha se divergirem do registo. Para uma língua nova na app: pôr `estado: ativa` no registo, correr o script e acrescentar a coluna da língua no `textos-app.md` (os textos da janela e do ecrã ao vivo).

Proposta para "sem mexer no código": a lista das línguas ativas passa a vir de **um só sítio**.
No site e na base de dados, uma tabela `linguas` (código, caminho curto, nome, estado) que o
Super Admin ativa. Na app, o `locales.yaml` gera um ficheiro que o Rust e o `app.js` leem. Fica
como proposta: é a Conta A que decide, porque mexe em código dela.

## 5. O motor ainda escreve em português

O motor do engenheiro escreve as frases em português. O `speech.rs` traduz cada frase que conhece
para ids de pedaços gravados, que são iguais em todas as línguas. Assim, uma frase reconhecida sai
na língua da biblioteca escolhida.

Quando o `speech.rs` não reconhece uma frase (por exemplo, um número fora do catálogo ou uma frase
nova), a app manda o **texto em português** para a voz gerada na hora (`agent/app/src/agent.rs`,
`plan_speech`). É por isso que `agent/app/src/main.rs` (`lingua_da_voz`) só deixa usar a voz PT-PT e
PT-BR, e o ES e o EN caem para PT-PT: para nunca haver uma voz inglesa a ler português.

Consequência: hoje um piloto espanhol ou inglês ouve o engenheiro em português, embora as
bibliotecas `es-ES` e `en-GB` estejam gravadas. Antes de abrir uma língua que não seja portuguesa,
a Conta A tem de resolver o caso das frases não reconhecidas. A proposta da Conta B, de 20/12/2026,
é: em pista, nessas línguas, não dizer a frase e contar a falta, como manda a regra da voz (tempo
real = só gravado). Está na fila da Conta A em `docs/EM-CURSO.md`.

Fora da pista (briefing, resumo do fim da sessão, conversa), os textos vão para a ElevenLabs. Não
verifiquei se todos saem do motor só em português. Uma língua nova precisa desses textos na sua
língua.
