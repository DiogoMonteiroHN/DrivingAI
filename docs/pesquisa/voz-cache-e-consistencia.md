# Voz do engenheiro: frases gravadas, cache e consistência (dezembro de 2026)

> **Estado: proposta de desenho (decidida em conversa a 20/12/2026), ainda sem código.** Números de custo são ESTIMATIVAS; confirmar preços na página da ElevenLabs.
> Objetivo duplo: **gastar pouco em voz** e o engenheiro soar **sempre igual** — a mesma voz, o mesmo tom, as mesmas expressões. Pouca variação é aceitável; muita variação nota-se que "é IA" e não é isso que queremos.

## 1. Ideia geral
A IA continua a **pensar** como sempre (análise, conselhos, setup). O que poupamos é na forma de **dizer**:

| Camada | O quê | Quando é gerado | Custo |
|---|---|---|---|
| **A. Catálogo gravado** | Frases-padrão do engenheiro com os valores possíveis já preenchidos (ex.: "Na T1, travas 10 metros mais cedo.") | Uma vez por língua/voz, em lote, aprovado no Super Admin | ~30 $ por língua, uma vez |
| **B. Cache partilhada** | Cada frase nova gerada fica guardada no nosso Storage e serve **todos** os pilotos da próxima vez | Na primeira vez que alguém precisa dela | Só a 1.ª vez |
| **C. Geração na hora** | Frases livres do debrief que ainda não existem | Quando não há na cache (e depois passa a B) | ~0,08 $ por 1 000 caracteres |

Com o tempo, a cache cresce e quase tudo passa a vir de A ou B.

## 2. Uma só voz em todo o lado
Hoje o plano usa voz **local** (Piper/Kokoro) ao vivo e voz da **cloud** no debrief: seriam **duas vozes diferentes** — exatamente a inconsistência que queremos evitar.
- **Ao vivo:** o agente descarrega o **pacote de voz** (camada A, em PT-PT/PT-BR/ES/EN) e toca os ficheiros localmente: sem atraso, sem custos, sem internet. O Piper/Kokoro fica só como **último recurso** para uma frase que não esteja no pacote — e essa frase entra na lista para ser gerada e incluída no pacote seguinte.
- **Debrief na web:** a mesma voz, as mesmas frases (A + B) e só as frases novas geradas na hora (C).
- **Velocidade da fala (0,8×–1,5×):** em vez de gerar um ficheiro por velocidade, acelerar/abrandar no próprio PC sem mudar o tom da voz. Menos ficheiros e a voz fica igual.

## 3. Regras de consistência (o mais importante)
**Voz e áudio**
1. Uma voz por língua (masculina), **criada por nós** (Voice Design) para não depender de vozes de terceiros; o mesmo `voice_id` sempre.
2. **Versão do modelo de voz fixa.** Nada de atualizações automáticas: mudar de versão = gerar de novo o catálogo inteiro em lote, ouvir e aprovar no Super Admin, e só depois trocar. Nunca misturar versões.
3. Definições fixas e guardadas com cada ficheiro: estabilidade alta, estilo/emoção baixos, velocidade 1,0, a mesma semente (se a API a aceitar — confirmar), o mesmo formato de áudio.
4. **Volume igual em todos os ficheiros** (normalização de loudness, ex.: −16 LUFS) e o mesmo silêncio no início e no fim.
5. **Dicionário de pronúncia** sempre aplicado: nomes de pistas e curvas (Parabólica, Rettifilo, Eau Rouge…), siglas (DRS, ERS, ABS) e unidades.

**Texto (o que o engenheiro diz)**
6. **Frases inteiras, nunca colar palavras.** Juntar pedaços ("Na T1" + "travas" + "12" + "metros") cria saltos de entoação que se notam. Por isso o catálogo tem a frase **completa** para cada valor.
7. **Números arredondados para valores "falados"** (a voz não precisa de milésimas; o ecrã e o texto mostram o valor exato):
   | Tipo | Passo na voz | Exemplo |
   |---|---|---|
   | Distância de travagem | 5 m | 12 m → "10 metros" |
   | Tempo | 0,1 s (até 2 s) | 0,332 s → "três décimas" |
   | Pressão dos pneus | 0,5 psi | 21,0 psi → "vinte e um" |
   | Desgaste/percentagens | 5 % | 23 % → "vinte e cinco por cento" |
   | Velocidade | 5 km/h | 82 km/h → "oitenta" |
   Isto multiplica as vezes que a mesma frase é reutilizada e soa mais natural.
8. **Guia de estilo fixo do engenheiro:** as mesmas aberturas e expressões ("Atenção.", "Boa volta.", "Na T1…", "Próxima volta: …"), frases curtas, sempre por "tu". A mesma situação gera **a mesma frase** — sem sinónimos a rodar.
9. **Pouca variação controlada:** só as frases muito repetidas ("Boa volta.", "Volta apagada.") têm **2 variantes**, escolhidas por ordem fixa. Nunca mais do que isso.
10. **No debrief por voz, a IA escolhe primeiro uma frase do catálogo** (com os valores) e só escreve texto livre quando nenhuma serve; o texto livre segue o mesmo guia, em frases curtas, com o modelo afinado para variar pouco. Cada frase livre fica na cache (B).

**Controlo de qualidade**
11. Antes de publicar um catálogo: verificação automática de cada ficheiro (duração estranha para o número de caracteres, volume, silêncios, cortes) e **audição por amostragem** no Super Admin; um ficheiro mau é marcado e gerado de novo, só esse.
12. Frases novas da cache B com muitas reproduções entram na revisão seguinte e, se aprovadas, passam para o catálogo A.

## 4. Cache: como funciona
- **Chave de cada ficheiro:** resumo (hash) de `texto normalizado + língua + voz + versão do modelo + definições`. A mesma frase com a mesma voz dá sempre o mesmo ficheiro.
- **Onde:** Supabase Storage (cloud) e cópia local no PC para o pacote ao vivo.
- **Privacidade:** a cache partilhada **nunca** guarda frases com dados pessoais (nome do piloto, nomes de colegas, texto ditado pelo piloto). Essas frases são geradas sem ir para a cache partilhada. Os modelos de frase não incluem nomes.
- **Limpeza:** frases livres sem uso há X meses são apagadas (X no Super Admin); o catálogo A nunca.

## 5. Custos (ESTIMATIVA)
- **Catálogo A:** ~300 modelos de frase × ~20 valores × ~60 caracteres ≈ 360 000 caracteres ≈ **~30 $ por língua**, **~115 $ para as 4 línguas**, uma vez (e outra vez só se mudarmos de voz ou de versão).
- **Debrief por voz (por minuto de conversa)**, com o nosso próprio encadeamento (reconhecimento de voz + LLM + voz ElevenLabs) em vez do agente gerido:
  | Acerto da cache | Custo por minuto |
  |---|---|
  | 0 % (início) | ~0,044 $ |
  | 40 % | ~0,030 $ |
  | 60 % | ~0,022 $ |
  | 80 % | ~0,015 $ |
  Compara com ~0,08 $/min do agente gerido. (O LLM do debrief é contado à parte, na calculadora.)
- **Efeito na margem do Pro (11,99 €)**, segundo a calculadora:
  | Cenário | Margem típica | Margem 4 h/dia |
  |---|---|---|
  | Atual (agente gerido 0,08 $/min) | 78 % | 50 % |
  | Voz própria + cache (60 % de acerto) | 86 % | 62 % |
  | Voz com cache + modelo médio no debrief | 93 % | 85 % |
- Nota: o agente gerido da ElevenLabs gera a voz por dentro e **não deixa usar a nossa cache**; para ter cache temos de montar o nosso próprio encadeamento (mais trabalho, mas é o que dá a consistência e a poupança).

## 6. Termos da ElevenLabs (lidos a 20/12/2026, versão UE de 09/10/2026)
- O áudio gerado é **nosso**: "you retain all rights in and to your Output" (s.4(c)(ii)).
- Com **plano pago** pode usar-se comercialmente (s.1(c)) e, quando o serviço deixa descarregar, usar fora da plataforma (s.4(a)).
- **Não há** regra contra guardar ou reutilizar o áudio, nem contra usá-lo depois de acabar a subscrição; temos de o exportar antes (s.14).
- **Por confirmar:** tocar o mesmo ficheiro a muitos utilizadores não é referido diretamente; ler a Prohibited Use Policy e os termos específicos do serviço (ou perguntar à ElevenLabs) antes de lançar.
- **Desligar o uso dos nossos textos/áudio para treino** da ElevenLabs (s.4(i) permite) — os textos podem conter dados de sessões.
- **Transparência:** o produto apresenta-se como "engenheiro com IA"; dizer no registo e nos Termos que a voz é gerada por IA (confirmar as regras do AI Act da UE sobre conteúdo sintético).

## 7. No Super Admin (tudo configurável, nada no código)
- Voz por língua (`voice_id`), versão do modelo, definições, dicionário de pronúncia.
- Passos de arredondamento dos números na voz.
- Catálogo: modelos de frase, valores, variantes (máx. 2), gerar em lote, ouvir, aprovar, publicar como "pacote de voz vN" para o agente.
- Cache: taxa de acerto, caracteres gerados, custo por dia, frases mais usadas (candidatas ao catálogo), limpeza.

## Fontes
- [Termos ElevenLabs (UE)](https://elevenlabs.io/terms-of-use-eu) · [Termos (fora da UE)](https://elevenlabs.io/terms-of-use)
- Preço da voz (~0,08 $ por 1 000 caracteres nos modelos v4/v3/Multilingual; ~0,04 $ nos rápidos — confirmar): [ElevenLabs API pricing](https://elevenlabs.io/pricing/api), [Wireflow](https://www.wireflow.ai/blog/elevenlabs-api-pricing)
- Reconhecimento de voz ~0,006–0,009 $/min: [Deepgram](https://deepgram.com/pricing)
