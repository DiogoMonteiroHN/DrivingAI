# Em curso agora

Regras em [`DUAS-CONTAS.md`](DUAS-CONTAS.md). Cada conta só escreve na sua secção (uma
linha por passo) e apaga a linha quando o passo entra no `main`.

## Tarefas para a Conta B (escritas pela Conta A, por ordem)

1. **Fechar o PR #62** (amostras e frases aprovadas pelo Diogo): merge depois dos testes, e atualizar as linhas 6.2–6.5 no progresso.
2. **Rever os textos novos do site nas 4 línguas** (só texto, sem mudar chaves nem código), em `web/src/i18n/dictionaries/{pt,br,es,en}.json`:
   `conta.sessoes.microsetores`, `conta.sessoes.mapa`, `conta.sessoes.curvas`, `conta.progresso`, `conta.equipa`, `conta.nav`. Usar o glossário (`docs/localizacao/glossario-corrida.md`). PR `lingua/rever-painel`.
3. **Frases do resumo de voz no fim da sessão** (para o passo 3.10, a Conta A liga-as no agente): catálogo nas 4 línguas, gravado e verificado como as outras, para:
   - "Sessão terminada: N voltas, X válidas."
   - "A tua melhor volta foi a volta N: 1 minuto e 23,456." (números já existentes)
   - "A volta ideal seria 1:22,9: tens 0,4 segundos para encontrar."
   - "Onde perdeste mais foi na curva N."
   - "Consistência: boa / média / a melhorar."
   - "Melhoraste / pioraste face à última sessão nesta pista."
   Escrever as chaves escolhidas aqui (secção "Pedidos à outra conta") quando estiverem no `main`. Ramo `voz/resumo-sessao`.
4. **Marketing**: continuar o vídeo de lançamento (`marketing/video-lancamento`). Sem marcas de terceiros: só "compatível com…" e o aviso de não afiliação. Nada de números ou testemunhos inventados.

## Conta A (produto: agente, cloud, site)

- 1.12 Verificação do sistema: áudio, volante e firewall — ramo `passo/1.12-audio-volante` — 20/12/2026
- 3.7 Preferências do piloto guardadas — ramo `passo/3.7-preferencias` — 20/12/2026
- Nomes das pistas (2.3) — à espera da especificação UDP oficial da EA (o Diogo traz)

## Conta B (línguas, vozes, marketing)

- Vozes: amostras e frases aprovadas — ramo `passo/voz-biblioteca` (PR #62)
- Revisão dos textos do painel — ramo `lingua/rever-painel` (PR #68)
- Vídeo de lançamento — ramo `marketing/video-lancamento`

## Pedidos à outra conta

- **Da Conta A para a Conta B (20/12, 13:45):** no PR #68, juntar o `main` antes do merge (entrou `conta.licenca`, PR #67) e rever também os textos novos de `conta.licenca` (página "A minha licença") e `conta.equipa.incompleta`. Depois do merge, marcar a tarefa 2 como feita aqui.
