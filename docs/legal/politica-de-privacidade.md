# Política de Privacidade — DrivingAI

> **SUBSTITUÍDO (20/12/2026).** Este rascunho antigo já não vale. O texto em vigor, nas 4 línguas, está em `web/src/legal/` (pt.ts, br.ts, es.ts, en.ts) e é o que aparece no site.

> Versão 0.1 (rascunho) · [DATA]. Campos entre [ ] são preenchidos automaticamente a partir do Super Admin (Dados da empresa e legal).

## 1. Responsável pelo tratamento
[EMPRESA], NIF [NIF], [MORADA], Portugal. Contacto para privacidade: [EMAIL].

## 2. Que dados tratamos
- **Conta:** nome e apelido, data de nascimento (para confirmar a idade), email, morada completa e país (para os campeonatos e classificações por país e região, para a faturação e para o envio de prémios), língua, palavra-passe (cifrada), plano, e o nome de piloto público que escolheres.
- **Relatórios de erros da app:** quando a app falha, enviamos dados técnicos (versão, Windows, placa gráfica, registo técnico) com um identificador anónimo do PC, para corrigir o problema. Sem nome, email nem conversas. Podes desligar nas definições. Guardados 90 dias.
- **Página pública (só se a ligares):** o que escolheres mostrar — voltas, licença, datas, país. Nunca a idade, a morada, o email ou o NIF.
- **Telemetria dos jogos:** voltas, tempos, posição na pista, velocidade, pedais, volante, mudanças, pneus, combustível, setups, condições, incidentes e penalizações.
- **Perfil do piloto:** nível, licença, indicadores (segurança, ritmo, consistência, estilo), programas de treino, notas e decisões do debrief, preferências de voz.
- **Voz e transcrição:** quando falas com o engenheiro, o áudio é convertido em texto para responder. Não guardamos o áudio. Guardamos a transcrição de cada sessão (o que o engenheiro disse, as tuas perguntas e respostas, e a conversa do debrief), para a poderes rever e para o engenheiro se lembrar do que foi dito.
- **Pagamentos:** tratados pelo Stripe; recebemos só o estado da subscrição, o país e os dados de faturação (nome, morada e NIF; o NIF é pedido na primeira compra, para emitir a fatura). Não vemos o número do cartão.
- **Convites:** código usado, quem convidou, estado do pagamento do convidado.
- **Site:** dados técnicos (IP, browser, dispositivo) e, se aceitares cookies de marketing, dados de campanhas (ver Política de Cookies).

## 3. Para que usamos e com que fundamento
| Finalidade | Fundamento (RGPD, art. 6.º) |
|---|---|
| Prestar o serviço: voz ao vivo, análise, ecrã ao vivo, debrief, licença, equipa | Execução do contrato |
| Classificações e perfil público, biblioteca de setups | Execução do contrato e interesse legítimo (pode ser desligado nas definições) |
| Melhorar o engenheiro aprendendo com os dados de todos os pilotos, **agregados e anonimizados** (nunca identificamos outro piloto nas sugestões) | Interesse legítimo |
| Faturação e obrigações fiscais | Obrigação legal |
| Segurança e prevenção de abuso (incl. programa de convites) | Interesse legítimo |
| Emails sobre o serviço e novidades a clientes (podes sair em cada email) | Interesse legítimo / contrato |
| Publicidade e medição de campanhas com cookies | Consentimento no banner de cookies |

## 4. Aprender com todos os pilotos
Usamos os dados das sessões de todos os utilizadores, agrupados por pista, carro, condições e nível, para melhorar as sugestões. Só usamos grupos com pilotos suficientes para que ninguém possa ser identificado. Podes opor-te nas definições da conta ("Não usar os meus dados para melhorar o sistema").

## 5. Quem tem acesso
- Colegas de equipa: só o que escolheres partilhar.
- Outros pilotos: o teu perfil público (se estiver ativo): licença, indicadores, melhores voltas, setups partilhados.
- Subcontratantes que nos prestam serviços: alojamento (Vercel), base de dados (Supabase), pagamentos (Stripe), faturação ([SOFTWARE DE FATURAÇÃO]), fornecedores de IA e voz ([FORNECEDORES]). Todos com contrato de tratamento de dados.
- GitHub: é de lá que se descarrega a app para Windows e que ela recebe as atualizações e, uma vez, o ficheiro que percebe os pedidos por voz; recebe o IP do piloto. Até à versão 0.2.4, esse ficheiro vem do Hugging Face, que também recebe o IP do piloto. O que ele diz à app não sai do PC.
- Preferimos servidores na UE. Quando algum fornecedor trata dados fora do EEE, usamos as garantias legais aplicáveis (decisão de adequação ou cláusulas contratuais-tipo).

## 6. Durante quanto tempo
- Conta e dados das sessões: enquanto a conta existir. Ao apagar a conta, apagamos em até 30 dias (exceto o que a lei obriga a guardar).
- Dados de faturação: o prazo legal (10 anos).
- Dados agregados e anónimos: podem ser mantidos, porque não identificam ninguém.

## 7. Os teus direitos
Acesso, retificação, apagamento, portabilidade (exportar os teus dados), limitação e oposição. Quase tudo está disponível diretamente nas definições da conta; para o resto, escreve para [EMAIL]. Podes também apresentar queixa à CNPD (www.cnpd.pt).

## 8. Segurança
Ligações cifradas, palavras-passe cifradas, acesso interno limitado e com registo de auditoria, segundo fator de autenticação na administração.

## 9. Menores
O serviço é para maiores de 16 anos.

## 10. Alterações
Avisamos de alterações importantes por email ou no site.
