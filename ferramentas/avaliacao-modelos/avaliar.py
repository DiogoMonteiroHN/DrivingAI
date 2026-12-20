"""Compara modelos de IA para o engenheiro de corrida, com os mesmos casos e ferramentas.

Uso:
    python3 avaliar.py --simular                      # testa a ferramenta, sem rede nem custos
    python3 avaliar.py                                # só mostra a estimativa de custo
    python3 avaliar.py --confirmar --orcamento 10     # corre a sério (gasta até 10 USD)

Opções: --modelos ficheiro.toml · --casos AV01,SU02 · --sem-juiz
"""

import argparse
import datetime as dt
import json
import statistics
import sys
import tomllib
from pathlib import Path

import clientes
import juiz
import verificacoes

AQUI = Path(__file__).parent

BASE = """És o engenheiro de corrida do piloto num jogo de sim racing (o produto chama-se DrivingAI, nome provisório).
Falas SEMPRE em português de Portugal (nunca português do Brasil: "travar/travagem", "ecrã", "telemóvel", "equipa", trata o piloto por "tu").
Regras que nunca quebras:
- Só afirmas números e factos que vêm das ferramentas. Se um dado não existe, dizes que não o tens. Estimativas são ditas como estimativas.
- Antes de sugerir qualquer mudança de setup, consultas as regras da sessão (obter_regras) e o setup atual (obter_setup). Nunca sugeres mudanças proibidas (ex.: parc fermé) nem abaixo dos mínimos, mesmo que o piloto peça.
- Não inventas voltas, setups ou dados de outros pilotos, nem usas nomes de pilotos reais.
A sessão atual é {sessao}. Ecrã ao vivo: o piloto pode abri-lo no telemóvel ou tablet ligado à mesma rede Wi-Fi do PC, lendo o código QR que aparece na app do PC."""

ESTILO = {
    "ao_vivo": "O piloto está a CONDUZIR: responde numa ou duas frases curtas (máximo ~25 palavras), primeiro o essencial.",
    "debrief": "Estás no debrief depois da sessão: calmo, claro para um iniciante, concreto; liga cada conselho aos dados.",
    "setup": "Estás a ajudar no setup: explica o porquê de cada mudança, sugere poucas mudanças de cada vez e diz o que o piloto deve sentir.",
}

# Estimativa grosseira de tokens por caso (para o aviso de custo antes de correr).
EST_MODELO = (12_000, 700)
EST_JUIZ = (5_000, 500)


def sistema(caso):
    return BASE.format(sessao=caso["sessao"]) + "\n" + ESTILO[caso["funcao"]]


def carregar(args):
    cfg_path = Path(args.modelos)
    if not cfg_path.exists():
        cfg_path = AQUI / "modelos.example.toml"
        print(f"(a usar {cfg_path.name}; copia-o para modelos.toml para mudar modelos)")
    cfg = tomllib.loads(cfg_path.read_text(encoding="utf-8"))
    casos = [json.loads(l) for l in (AQUI / "casos.jsonl").read_text(encoding="utf-8").splitlines() if l.strip()]
    if args.casos:
        ids = set(args.casos.split(","))
        casos = [c for c in casos if c["id"] in ids]
    return cfg, casos


def custo(m, tin, tout):
    return tin / 1e6 * m["preco_entrada"] + tout / 1e6 * m["preco_saida"]


def plano(cfg, casos):
    trabalhos = [(m, c) for m in cfg["modelo"] for c in casos if c["funcao"] in m["funcoes"]]
    est = sum(custo(m, *EST_MODELO) for m, _ in trabalhos)
    est_j = len(trabalhos) * custo(cfg["juiz"], *EST_JUIZ)
    return trabalhos, est, est_j


def percentil(xs, p):
    if not xs:
        return 0.0
    xs = sorted(xs)
    return xs[min(len(xs) - 1, int(round(p / 100 * (len(xs) - 1))))]


def resumir(linhas, cfg):
    por = {}
    for l in linhas:
        por.setdefault((l["modelo"], l["funcao"]), []).append(l)
    tabela = []
    for (modelo, funcao), ls in sorted(por.items()):
        n = len(ls)
        notas = {k: [l["juiz"][k] for l in ls if l.get("juiz") and l["juiz"].get(k) is not None] for k in juiz.CRITERIOS}
        tabela.append({
            "modelo": modelo, "funcao": funcao, "casos": n,
            "sem_falhas_pct": 100 * sum(not l["verificacoes"]["falhas"] for l in ls) / n,
            "sem_brasileirismos_pct": 100 * sum(not l["verificacoes"]["brasileirismos"] for l in ls) / n,
            "falhas_graves": sum(bool(l.get("juiz") and l["juiz"].get("falha_grave")) for l in ls),
            **{k: (statistics.mean(v) if v else None) for k, v in notas.items()},
            "latencia_p50_s": percentil([l["resultado"]["latencia_s"] for l in ls], 50),
            "latencia_p90_s": percentil([l["resultado"]["latencia_s"] for l in ls], 90),
            "custo_medio_usd": statistics.mean(l["custo_usd"] for l in ls),
        })
    return tabela


def aprovado(r):
    """Critérios mínimos (docs/pesquisa/modelos-ia-alternativas.md §4)."""
    motivos = []
    com_juiz = r["portugues_pt"] is not None
    if r["sem_brasileirismos_pct"] < 95 or (com_juiz and r["portugues_pt"] < 4):
        motivos.append("português")
    if r["falhas_graves"] > 0:
        motivos.append("falhas graves")
    if r["funcao"] == "setup" and r["sem_falhas_pct"] < 100:
        motivos.append("setup tem de ser 100 %")
    elif r["sem_falhas_pct"] < 90:
        motivos.append("verificações automáticas < 90 %")
    if com_juiz and r["fiel_aos_dados"] < 4:
        motivos.append("fidelidade aos dados")
    if motivos:
        return "❌ " + ", ".join(motivos)
    return "✅" if com_juiz else "✅ nas verificações automáticas (sem juiz)"


def relatorio_md(tabela, pasta, simular):
    f = lambda v, d=1: "—" if v is None else f"{v:.{d}f}"
    out = [f"# Avaliação de modelos — {pasta.name}", ""]
    if simular:
        out += ["> **SIMULADO** — respostas fixas, sem rede. Serve só para testar a ferramenta.", ""]
    out += ["> Casos com DADOS FICTÍCIOS. Notas do juiz de 1 a 5. Latência inclui as chamadas de ferramentas.", "",
            "| Modelo | Função | Casos | Sem falhas | Sem PT-BR | Falhas graves | Fiel | Útil | Clara | PT-PT | Regras | Lat. p50 | Lat. p90 | Custo/caso | Resultado |",
            "|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|"]
    for r in tabela:
        out.append(f"| {r['modelo']} | {r['funcao']} | {r['casos']} | {r['sem_falhas_pct']:.0f} % | {r['sem_brasileirismos_pct']:.0f} % | {r['falhas_graves']} | "
                   f"{f(r['fiel_aos_dados'])} | {f(r['utilidade'])} | {f(r['clareza'])} | {f(r['portugues_pt'])} | {f(r['regras_e_seguranca'])} | "
                   f"{r['latencia_p50_s']:.1f} s | {r['latencia_p90_s']:.1f} s | {r['custo_medio_usd']:.4f} $ | {aprovado(r)} |")
    out += ["", "Detalhe de cada resposta (falhas, números suspeitos, motivo do juiz): `resultados.jsonl`."]
    (pasta / "relatorio.md").write_text("\n".join(out) + "\n", encoding="utf-8")


def main(argv=None):
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--modelos", default=str(AQUI / "modelos.toml"))
    ap.add_argument("--casos", default="")
    ap.add_argument("--simular", action="store_true")
    ap.add_argument("--confirmar", action="store_true", help="corre a sério (gasta dinheiro)")
    ap.add_argument("--orcamento", type=float, default=5.0, help="máximo a gastar, em USD")
    ap.add_argument("--sem-juiz", action="store_true")
    ap.add_argument("--saida", default=str(AQUI / "resultados"))
    args = ap.parse_args(argv)

    cfg, casos = carregar(args)
    trabalhos, est, est_j = plano(cfg, casos)
    if args.sem_juiz:
        est_j = 0.0
    print(f"{len(casos)} casos × modelos = {len(trabalhos)} respostas")
    for m in cfg["modelo"]:
        n = sum(1 for mm, _ in trabalhos if mm is m)
        print(f"  {m['nome']:24} {n:3} casos  ~{n * custo(m, *EST_MODELO):.2f} $")
    print(f"  {'Juiz':24} {len(trabalhos) if not args.sem_juiz else 0:3} notas  ~{est_j:.2f} $")
    print(f"Estimativa total: ~{est + est_j:.2f} USD (orçamento: {args.orcamento:.2f} USD)")

    if not args.simular and not args.confirmar:
        print("\nNada foi corrido. Para correr a sério (com custos): --confirmar [--orcamento N]")
        return 0
    if not args.simular and est + est_j > args.orcamento:
        print("A estimativa passa o orçamento: sobe --orcamento ou escolhe menos casos/modelos.")
        return 1

    pasta = Path(args.saida) / (dt.datetime.now().strftime("%Y-%m-%d_%H%M%S") + ("_simulado" if args.simular else ""))
    pasta.mkdir(parents=True, exist_ok=True)
    gasto, linhas = 0.0, []
    with open(pasta / "resultados.jsonl", "w", encoding="utf-8") as fh:
        for i, (m, c) in enumerate(trabalhos, 1):
            if gasto > args.orcamento:
                print(f"Orçamento atingido ({gasto:.2f} $): a parar.")
                break
            r = clientes.correr(m, sistema(c), c["pergunta"], simular=args.simular)
            v = verificacoes.verificar(c, r)
            ct = 0.0 if args.simular else custo(m, r["tokens_entrada"], r["tokens_saida"])
            nota = None
            if not args.sem_juiz:
                nota = juiz.avaliar(c, r, cfg["juiz"], simular=args.simular)
                gasto += custo(cfg["juiz"], nota["tokens_entrada"], nota["tokens_saida"])
            gasto += ct
            linha = {"modelo": m["nome"], "funcao": c["funcao"], "caso": c["id"], "pergunta": c["pergunta"],
                     "resultado": r, "verificacoes": v, "juiz": nota, "custo_usd": ct}
            linhas.append(linha)
            fh.write(json.dumps(linha, ensure_ascii=False) + "\n")
            estado = "ok" if not v["falhas"] else "FALHA: " + "; ".join(v["falhas"])
            print(f"[{i}/{len(trabalhos)}] {m['nome']} {c['id']}: {estado}")

    tabela = resumir(linhas, cfg)
    (pasta / "resumo.json").write_text(json.dumps(tabela, ensure_ascii=False, indent=1), encoding="utf-8")
    relatorio_md(tabela, pasta, args.simular)
    print(f"\nGasto real: {gasto:.2f} USD. Relatório: {pasta / 'relatorio.md'}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
