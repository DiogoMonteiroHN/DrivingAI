# Tarefa agendada: vozes e línguas em falta

Cron: `CRON_TZ=Europe/Lisbon 51 10 * * 1` (segundas às 10:51), uma sessão nova em cada execução, notificação no telemóvel.

Pedido (texto completo):

Tarefa semanal do projeto LapsMate (repositório DiogoMonteiroHN/DrivingAI): garantir que as frases do engenheiro de corrida têm voz gravada em todas as línguas e acrescentar o que faltar.

Lê primeiro: `CLAUDE.md`, `docs/COMO-TRABALHAMOS.md`, `docs/pesquisa/vozes.md`, `docs/localizacao/glossario-corrida.md` e `agent/voice/locales.yaml`. Fala com o Diogo em português de Portugal, com frases curtas e sem jargão.

1. Atualiza a partir do `main`. Se ainda não existirem `scripts/voz/verificar_cobertura.py` e `scripts/voz/gerar_biblioteca.py`, pára aqui e diz isso numa linha.
2. Procura frases novas no código do engenheiro (`agent/crates/engineer/src/`) e no plano (`docs/PLANO.md`) que ainda não estejam nos catálogos (`agent/voice/catalog/<língua>.yaml`). Escreve-as de raiz para cada país com o glossário, sem traduzir frase a frase.
3. Corre `scripts/voz/verificar_cobertura.py`. Se faltar áudio: verifica o saldo do MuAPI (`GET https://api.muapi.ai/api/v1/account/balance`, cabeçalho `x-api-key` com `MUAPI_API_KEY`; nunca escrevas a chave); se o saldo chegar e o custo for inferior a 5 $, gera só o que falta com `scripts/voz/gerar_biblioteca.py --limite-usd 5`, depois corre `scripts/voz/verificar.py`. Os suspeitos novos podem ser regravados uma vez (`--ids … --regravar --lote 1`, com `--limite-usd` igual ao que sobra dos 5 $); um suspeito que já foi regravado não se regrava outra vez: fica para o Diogo ouvir; senão avisa quanto falta.
4. Se houver uma língua "em preparação" em `locales.yaml`, avança-a (glossário → catálogo → amostra). Não a passes a "ativa" sem o Diogo aprovar uma amostra.
5. Se mudaste alguma coisa: branch `voz/atualizacao-AAAA-MM-DD`, testes locais, revisão por um agente Claude independente, PR para `main`. Nunca faças merge.
6. No fim, mensagem curta ao Diogo: cobertura por língua (%), o que foi acrescentado, custo no MuAPI, link do PR — ou "Nada a fazer esta semana".
