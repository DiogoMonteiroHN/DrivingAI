# Vozes do engenheiro: opções e custos (19/12/2026)

> MuAPI: amostras geradas com a conta MuAPI do projeto (19/12/2026).
> Preços aproximados de comparações publicadas e das páginas dos fornecedores; **⚠️ confirmar nas páginas oficiais antes de decidir**. Amostras geradas nesta sessão: Piper (PT-PT) e ElevenLabs v4 (PT-PT, PT-BR, ES, EN).

## Ideia principal: quase tudo pode ficar gravado antes (custo quase zero por piloto)
As mensagens ao vivo seguem modelos fixos ("Curva {n}: estás a travar na placa dos {x}. Trava nos {y}…"). Em vez de gerar voz a cada mensagem, **geramos uma vez** os pedaços (números, curvas, placas, mudanças, frases) com a melhor voz, em cada língua, e a app junta-os. Custo único (algumas dezenas a centenas de euros por língua), **zero por piloto**, sem internet e sem atraso. Só o que é livre (respostas a perguntas, debrief) precisa de voz gerada na hora.

## Opções (todas com as 4 línguas: PT-PT, PT-BR, ES, EN)
| Opção | Qualidade | Preço aprox. / 1 M caracteres | PT-PT masculino | Notas |
|---|---|---|---|---|
| **ElevenLabs** (v4 / Multilingual) | Muito alta, muito natural | ~80–100 $ (Flash ~40–50 $; menos nos planos mensais) | Sim (ex.: "Tiago") | A melhor; cara para gerar tudo ao vivo. Boa para gravar a biblioteca de frases. Amostra desta sessão: ~0,04 $ por ~430 caracteres. |
| **Microsoft Azure Neural** | Alta | ~15 $ (0,5 M grátis/mês) | Sim: **pt-PT-Duarte** (+ es-ES, pt-BR, en-GB masculinos) | Boa relação qualidade/preço; tem pt-PT de verdade. Também corre em contentor. |
| **Google Cloud** (Neural2 / WaveNet / Chirp 3 HD) | Média–alta | WaveNet ~4 $, Neural2 ~16 $, Chirp 3 HD ~30 $ | ⚠️ confirmar (Chirp 3 HD parece só ter pt-BR) | 1 M grátis/mês em alguns tipos. |
| **Amazon Polly** | Standard fraca; Neural média | Standard 4 $, Neural 16 $ | ⚠️ confirmar voz masculina neural pt-PT | Barata, menos natural. |
| **OpenAI TTS** | Alta | 15 $ (tts-1) / 30 $ (HD) | Sotaque tende para PT-BR ⚠️ | Vozes não específicas por país. |
| **Murf / Inworld** | Média–alta | ~5–10 $ | ⚠️ confirmar PT-PT | Mais baratas, confirmar qualidade em PT-PT. |
| **Piper (local, grátis)** | Média ("um bocadinho esquisita") | 0 $ | Sim ("tugão") | Sem internet nem custos; fica como **reserva offline**. Licença do modelo base a confirmar. |
| Kokoro (local) | Boa | 0 $ | ❌ só PT-BR | Não serve para PT-PT. |
| **MiniMax Speech 2.6 HD** (via MuAPI) | Alta (testes dizem perto do ElevenLabs) | ~127 $ no MuAPI (amostra: 0,034 $ por 268 car.); direto ~60 (Turbo)–100 $ (HD) | ⚠️ sotaque a confirmar ao ouvir | 40+ línguas. Amostra gerada. |
| **Fish Audio S2.1 Pro** (via MuAPI) | Alta | **~28 $ / 1 M bytes** (amostra: 0,0075 $) | ⚠️ sotaque a confirmar | Muito barata para a qualidade. Amostra gerada (voz "narrator"). |
| **Google Gemini 3.1 Flash TTS** (via MuAPI) | Alta, expressiva | ~35 $ (amostra: 0,009 $) | ⚠️ sotaque a confirmar (pode puxar para PT-BR) | Amostra gerada (voz "Charon"). |
| Qwen3-TTS (Alibaba, local) | Alta | 0 $ (Apache 2.0) | PT sim; ⚠️ PT-PT vs PT-BR a confirmar | Corre no PC (GPU ajuda); clona voz com 3 s de áudio (com licença da voz). Não testado. |
| Chatterbox Multilingual (local) | Média–alta | 0 $ (MIT) | PT sim; ⚠️ sotaque | Projeto descontinuado. Não testado. |
| Z.ai GLM-TTS | — | — | ❌ | Feito para chinês (e inglês); não serve. |

## Contas por piloto (se fosse tudo gerado ao vivo)
~40 mensagens × ~60 caracteres × 12 sessões/mês ≈ **30 000 caracteres/mês por piloto**:
- ElevenLabs ≈ 2,4–3 $/mês por piloto (caro para um plano Pro)
- Azure ≈ 0,45 $/mês por piloto
- Com a biblioteca de frases gravada: ≈ 0 $ ao vivo; só o debrief/perguntas gastam.

## Proposta
1. **Biblioteca de frases gravada** com a voz escolhida (ElevenLabs se o Diogo preferir a qualidade; é um custo único).
2. **Azure Neural** para frases livres ao vivo e no debrief (barato, PT-PT a sério).
3. **Piper** como reserva quando não há internet.
⚠️ Para testar o Azure com a voz Duarte é preciso uma conta Azure (tem nível grátis).
