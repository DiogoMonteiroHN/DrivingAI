"""Calculadora de preços e margens do DrivingAI.

Todos os valores marcados ESTIMATIVA são pressupostos nossos, ainda NÃO medidos
(o PLANO §8 manda medir o custo real por utilizador na Fase 2). Quando houver
dados reais, basta alterar as constantes no topo e voltar a correr:

    python3 docs/pesquisa/precos/calculadora.py
"""

# ---------------------------------------------------------------- câmbio
USD_EUR = 0.93423  # BCE via Frankfurter, 18/12/2026

# ---------------------------------------------------------------- impostos
IVA = 0.23  # PT continente; no OSS aplica-se a taxa do país do cliente (UE ~17–27 %)

# ---------------------------------------------------------------- Stripe (CONFIRMAR em stripe.com/pt/pricing)
STRIPE_PCT = 0.015 + 0.007 + 0.005  # cartão EEE 1,5 % + Billing 0,7 % + Tax 0,5 %
STRIPE_FIXO = 0.25                  # € por cobrança (algumas páginas dizem 0,10 €)

# ---------------------------------------------------------------- IA (USD por milhão de tokens)
HAIKU_IN, HAIKU_OUT = 0.10, 0.50                    # Claude Haiku 5.5 (ao vivo)
SONNET_IN, SONNET_OUT, SONNET_CACHE = 2.00, 10.00, 0.10  # Claude Sonnet 5.5 (debrief/setup)
VOZ_CLOUD_MIN = 0.08                                # USD/min, ElevenLabs Agents (CONFIRMAR)

# Encaminhamento (otimizado): fração dos turnos de debrief que precisam do Sonnet;
# o resto (perguntas simples: "qual foi a minha melhor volta?") vai para o Haiku.
FRACAO_SONNET_OTIMIZADO = 0.3
# Limites por piloto/mês no modo otimizado (uso justo): min de voz cloud e turnos de debrief.
LIMITE_VOZ_MIN = 20
LIMITE_TURNOS = 120

# ---------------------------------------------------------------- custos fixos mensais (USD) — ESTIMATIVA
FIXOS_USD = {
    "Supabase Pro (+computação)": 35,
    "Vercel Pro (1 lugar)": 20,
    "Assinatura de código Windows (~300 €/ano)": 300 / 12 / USD_EUR,
    "Domínio + email": 10,
    "Software de faturação certificado": 15 / USD_EUR,
}


def custo_ia_usd(perfil, otimizado=False):
    """Custo variável de IA por piloto por mês, em USD."""
    p = dict(perfil)
    fr = 1.0
    if otimizado:
        fr = FRACAO_SONNET_OTIMIZADO
        p["min_voz_cloud"] = min(p["min_voz_cloud"], LIMITE_VOZ_MIN)
        total_turnos = min(p["debriefs"] * p["turnos_por_debrief"], LIMITE_TURNOS)
        p["turnos_por_debrief"] = total_turnos / max(p["debriefs"], 1)
    # Perguntas por voz ao vivo (Haiku): contexto curto + resposta curta.
    ao_vivo = p["perguntas_ao_vivo"] * (3_000 * HAIKU_IN + 150 * HAIKU_OUT) / 1e6
    # Debrief em texto (Sonnet): por turno 4k novos + 16k em cache + 800 de saída.
    turno_s = (4_000 * SONNET_IN + 16_000 * SONNET_CACHE + 800 * SONNET_OUT) / 1e6
    turno_h = (20_000 * HAIKU_IN + 800 * HAIKU_OUT) / 1e6
    turno = fr * turno_s + (1 - fr) * turno_h
    debrief = p["debriefs"] * p["turnos_por_debrief"] * turno
    # Setup (Sonnet): 15k entrada + 2k saída (com raciocínio).
    setup = p["setups"] * (15_000 * SONNET_IN + 2_000 * SONNET_OUT) / 1e6
    # Debrief por voz na cloud (agente gerido, inclui STT+TTS+LLM base).
    voz = p["min_voz_cloud"] * VOZ_CLOUD_MIN
    # Armazenamento + egress de telemetria (comprimida): ~0,05 $ por piloto ativo.
    dados = 0.05
    return {"ao_vivo": ao_vivo, "debrief": debrief, "setup": setup, "voz": voz, "dados": dados}


PERFIS = {  # uso mensal por piloto — ESTIMATIVA
    "leve":   dict(perguntas_ao_vivo=40,  debriefs=4,  turnos_por_debrief=4,  setups=2,  min_voz_cloud=5),
    "típico": dict(perguntas_ao_vivo=150, debriefs=12, turnos_por_debrief=6,  setups=8,  min_voz_cloud=15),
    "intenso": dict(perguntas_ao_vivo=500, debriefs=30, turnos_por_debrief=10, setups=20, min_voz_cloud=30),
    "4h/dia":  dict(perguntas_ao_vivo=1200, debriefs=60, turnos_por_debrief=6, setups=40, min_voz_cloud=60),
}
GRATIS = dict(perguntas_ao_vivo=0, debriefs=4, turnos_por_debrief=1, setups=0, min_voz_cloud=0)

# Preços escolhidos (20/12/2026): Pro 11,99 € e o resto derivado dele —
# Equipa = 2,5 × Pro · lugar extra ≈ 2/3 do Pro · anual = 10 × mensal (2 meses grátis).
PLANOS = {  # preço com IVA incluído, em €
    "Pro mensal":        dict(preco=11.99,  meses=1,  pilotos=1),
    "Pro anual":         dict(preco=119.99, meses=12, pilotos=1),
    "Equipa mensal":     dict(preco=29.99,  meses=1,  pilotos=3),
    "Equipa anual":      dict(preco=299.99, meses=12, pilotos=3),
    "Lugar extra (mês)": dict(preco=7.99,   meses=1,  pilotos=1),
    "Lugar extra (ano)": dict(preco=79.99,  meses=12, pilotos=1),
    "Fundador (Pro mês)": dict(preco=9.99,  meses=1,  pilotos=1),   # primeiros 50 pilotos
    "Fundador (Pro ano)": dict(preco=99.99, meses=12, pilotos=1),
    "Fundador (Eq. mês)": dict(preco=24.99, meses=1,  pilotos=3),   # primeiras 20 equipas
    "Fundador (Eq. ano)": dict(preco=249.99, meses=12, pilotos=3),
}


def liquido_mensal(preco, meses):
    sem_iva = preco / (1 + IVA)
    stripe = preco * STRIPE_PCT + STRIPE_FIXO
    return (sem_iva - stripe) / meses, sem_iva / meses, stripe / meses


def tabela(precos, otimizado):
    custos = {k: sum(custo_ia_usd(p, otimizado).values()) * USD_EUR for k, p in PERFIS.items()}
    print(f"  {'plano':18} {'preço':>7} {'líquido':>8} {'m. leve':>9} {'m. típ.':>9} {'m. int.':>9} {'% típ.':>7}")
    for nome, pl in PLANOS.items():
        preco = precos.get(nome, pl["preco"])
        liq, _, _ = liquido_mensal(preco, pl["meses"])
        linha = [liq - custos[k] * pl["pilotos"] for k in ("leve", "típico", "intenso")]
        print(f"  {nome:18} {preco:7.2f} {liq:8.2f} {linha[0]:9.2f} {linha[1]:9.2f} {linha[2]:9.2f} {linha[1] / liq * 100:6.0f} %")
    return custos


def main():
    print(f"Câmbio: 1 USD = {USD_EUR} EUR | IVA {IVA:.0%} | Stripe {STRIPE_PCT:.1%} + {STRIPE_FIXO} €\n")
    for otimizado in (False, True):
        rot = "OTIMIZADO (Haiku nas perguntas simples + limites)" if otimizado else "BASE (tudo em Sonnet, sem limites)"
        print(f"Custo de IA por piloto/mês (€) — {rot}:")
        for nome, p in PERFIS.items():
            c = custo_ia_usd(p, otimizado)
            partes = ", ".join(f"{k} {v * USD_EUR:.2f}" for k, v in c.items())
            print(f"  {nome:8} {sum(c.values()) * USD_EUR:5.2f} €  ({partes})")
        print()
    gratis = sum(custo_ia_usd(GRATIS).values()) * USD_EUR
    print(f"Custo de um utilizador grátis: {gratis:.2f} €/mês\n")

    print("Margem bruta (€/mês, sem IVA e sem Stripe) — preços escolhidos, IA BASE:")
    tabela({}, False)
    print("\nMargem bruta — preços escolhidos, IA OTIMIZADA:")
    custos = tabela({}, True)
    print("\nComparação — preços +40 % (Pro 16,79 / Equipa 41,99), IA OTIMIZADA:")
    tabela({"Pro mensal": 16.79, "Pro anual": 167.99, "Equipa mensal": 41.99, "Equipa anual": 419.99,
            "Lugar extra (mês)": 11.19, "Lugar extra (ano)": 111.99, "Fundador (Pro mês)": 13.99, "Fundador (Pro ano)": 139.99, "Fundador (Eq. mês)": 34.99, "Fundador (Eq. ano)": 349.99}, True)

    fixos = sum(FIXOS_USD.values()) * USD_EUR
    print(f"\nCustos fixos: {fixos:.0f} €/mês")
    for preco in (9.99, 11.99):
        contrib = liquido_mensal(preco, 1)[0] - custos["típico"]
        for g in (5, 10, 20):
            print(f"  Equilíbrio Pro {preco} €, {g:2} grátis por pago: {fixos / (contrib - g * gratis):.0f} subscritores")

    print("\nConvites (1 € de desconto por convidado pagante, PLANO §7C):")
    liq_conv = liquido_mensal(11.99, 1)[0] - custos["típico"]
    print(f"  Cada convidado Pro deixa {liq_conv:.2f} € de margem; o desconto custa 1,00 € (sem IVA ≈ {1 / (1 + IVA):.2f} €) → compensa.")


# Cenários de fornecedores (ver docs/pesquisa/modelos-ia-alternativas.md). Preços em USD — CONFIRMAR.
CENARIOS = {
    "Atual (Haiku 5.5 + Sonnet 5.5 + voz 0,08 $)": {},
    "Haiku -> Nemotron 3 Super (0,10/0,50)": dict(HAIKU_IN=0.10, HAIKU_OUT=0.50),
    "Haiku -> Qwen3.8 Flash (0,15/0,47)": dict(HAIKU_IN=0.15, HAIKU_OUT=0.47),
    "Sonnet -> modelo médio aberto (0,30/1,20)": dict(SONNET_IN=0.30, SONNET_OUT=1.20, SONNET_CACHE=0.03),
    "Voz própria em cascata (0,035 $/min)": dict(VOZ_CLOUD_MIN=0.035),
    "Voz em cascata + TTS no browser (0,012 $/min)": dict(VOZ_CLOUD_MIN=0.012),
    "Voz própria + cache ElevenLabs (60 % acerto, 0,022 $/min)": dict(VOZ_CLOUD_MIN=0.022),
    "Médio + voz com cache ElevenLabs (0,022 $/min)": dict(SONNET_IN=0.30, SONNET_OUT=1.20, SONNET_CACHE=0.03, VOZ_CLOUD_MIN=0.022),
    "Médio + voz 0,035": dict(SONNET_IN=0.30, SONNET_OUT=1.20, SONNET_CACHE=0.03, VOZ_CLOUD_MIN=0.035),
    "Médio + voz 0,012": dict(SONNET_IN=0.30, SONNET_OUT=1.20, SONNET_CACHE=0.03, VOZ_CLOUD_MIN=0.012),
}


def cenarios():
    print("\nCenários de fornecedores (IA otimizada, Pro mensal 11,99 €):")
    liq = liquido_mensal(11.99, 1)[0]
    g = globals()
    for nome, over in CENARIOS.items():
        antigos = {k: g[k] for k in over}
        g.update(over)
        partes = []
        for perf in ("típico", "4h/dia"):
            t = sum(custo_ia_usd(PERFIS[perf], True).values()) * USD_EUR
            partes.append(f"{perf}: custo {t:.2f} € margem {liq - t:.2f} € ({(liq - t) / liq * 100:.0f} %)")
        g.update(antigos)
        print(f"  {nome:48} " + " | ".join(partes))


if __name__ == "__main__":
    main()
    cenarios()
