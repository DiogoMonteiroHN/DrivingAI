#!/usr/bin/env python3
"""Cartões e legendas da marca LapsMate para o vídeo (PNG), em 3 formatos.

Cores, letras e regras: docs/marca/BRAND-BOOK.md (grafite quente, papel, vermelho corretor,
faixa de corretor, Barlow Semi Condensed itálico + Inter, sem azul, sem sombras nem gradientes).

Uso: cartoes.py <pasta_saida> [<pasta_imagens_app>]
Gera, para cada formato (9x16, 4x5, 1x1): legendas transparentes, rádio, cartão da app e cartão final.
"""
import os, sys
from PIL import Image, ImageDraw, ImageFont

AQUI = os.path.dirname(os.path.abspath(__file__))
RAIZ = os.path.abspath(os.path.join(AQUI, "..", "..", ".."))
FONTES = os.path.join(AQUI, "fontes")
LOGO = os.path.join(RAIZ, "docs/marca/logo/lapsmate-logo-escuro.png")

GRAFITE = (42, 39, 36)        # fundo escuro da interface #2A2724
GRAFITE_MARCA = (36, 35, 31)  # #24231F
SUPERFICIE = (50, 47, 43)     # #322F2B
LINHA = (71, 66, 59)          # #47423B
TEXTO = (244, 239, 230)       # #F4EFE6
TEXTO3 = (175, 166, 152)      # #AFA698
PAPEL = (243, 239, 232)       # #F3EFE8
VERMELHO = (205, 30, 38)      # #CD1E26 vermelho corretor
BRANCO = (255, 255, 255)
VERDE = (92, 201, 139)        # #5CC98B (dado: "ligado")

FORMATOS = {"9x16": (1080, 1920), "4x5": (1080, 1350), "1x1": (1080, 1080)}


def f_titulo(px):
    return ImageFont.truetype(os.path.join(FONTES, "BarlowSemiCondensed-ExtraBoldItalic.ttf"), px)


def f_titulo2(px):
    return ImageFont.truetype(os.path.join(FONTES, "BarlowSemiCondensed-BoldItalic.ttf"), px)


def f_inter(px, peso="SemiBold"):
    return ImageFont.truetype(f"/usr/share/fonts/opentype/inter/Inter-{peso}.otf", px)


def quebrar(draw, texto, fonte, largura):
    linhas, atual = [], ""
    for palavra in texto.split():
        t = (atual + " " + palavra).strip()
        if draw.textlength(t, font=fonte) <= largura or not atual:
            atual = t
        else:
            linhas.append(atual)
            atual = palavra
    if atual:
        linhas.append(atual)
    return linhas


def faixa_corretor(draw, x0, y0, x1, h):
    """Faixa de corretor vermelha e branca na diagonal (uma por peça)."""
    draw.rectangle([x0, y0, x1, y0 + h], fill=BRANCO)
    passo = int(h * 2.2)
    x = x0 - h
    while x < x1:
        draw.polygon([(x + h * 0.55, y0), (x + h * 0.55 + passo / 2, y0),
                      (x + passo / 2, y0 + h), (x, y0 + h)], fill=VERMELHO)
        x += passo


def legenda(fmt, texto, y_rel=0.60):
    """Legenda grande: bloco grafite sólido com marca vermelha à esquerda (sem sombras)."""
    W, H = FORMATOS[fmt]
    im = Image.new("RGBA", (W, H), (0, 0, 0, 0))
    d = ImageDraw.Draw(im)
    px = 96 if fmt == "9x16" else 84
    fonte = f_titulo(px)
    margem = 72
    linhas = quebrar(d, texto, fonte, W - 2 * margem - 80)
    alt_linha = int(px * 1.08)
    pad = 28
    bloco_h = alt_linha * len(linhas) + 2 * pad
    larg = max(d.textlength(l, font=fonte) for l in linhas) + 2 * pad + 18
    y0 = int(H * y_rel) - bloco_h // 2
    x0 = margem - 18
    d.rectangle([x0, y0, x0 + larg, y0 + bloco_h], fill=GRAFITE_MARCA + (236,))
    d.rectangle([x0, y0, x0 + 12, y0 + bloco_h], fill=VERMELHO + (255,))
    y = y0 + pad - int(px * 0.06)
    for l in linhas:
        d.text((x0 + 18 + pad, y), l, font=fonte, fill=TEXTO + (255,))
        y += alt_linha
    return im


def radio(fmt, texto, y_rel=0.60):
    """Barra de rádio como no ecrã da app: etiqueta RÁDIO + frase do engenheiro."""
    W, H = FORMATOS[fmt]
    im = Image.new("RGBA", (W, H), (0, 0, 0, 0))
    d = ImageDraw.Draw(im)
    margem = 54
    etiqueta = f_inter(30)
    px = 78 if fmt == "9x16" else 68
    fonte = f_titulo2(px)
    linhas = quebrar(d, f"“{texto}”", fonte, W - 2 * margem - 64)
    alt = int(px * 1.1)
    h = 40 + 44 + alt * len(linhas) + 36
    y0 = int(H * y_rel) - h // 2
    d.rectangle([margem, y0, W - margem, y0 + h], fill=GRAFITE + (240,), outline=LINHA + (255,), width=2)
    # ponto verde "ligado" + etiqueta
    d.rectangle([margem + 32, y0 + 40, margem + 52, y0 + 60], fill=VERDE + (255,))
    d.text((margem + 66, y0 + 32), "R Á D I O  ·  O  T E U  E N G E N H E I R O", font=etiqueta, fill=TEXTO3 + (255,))
    y = y0 + 40 + 44
    for l in linhas:
        d.text((margem + 32, y), l, font=fonte, fill=TEXTO + (255,))
        y += alt
    return im


def cartao_app(fmt, img_app, img_live):
    """Cartão com o ecrã real da app (maquete) e uma frase curta."""
    W, H = FORMATOS[fmt]
    im = Image.new("RGB", (W, H), GRAFITE)
    d = ImageDraw.Draw(im)
    etiqueta = f_inter(30)
    titulo = f_titulo(88 if fmt == "9x16" else 74)
    margem = 72
    if fmt == "9x16":
        frase = "Diz-te onde travar, pelas placas da pista."
        linhas = quebrar(d, frase, titulo, W - 2 * margem)
        y = 150
        d.text((margem, y), "N O  T E U  P C  ·  A O  V I V O", font=etiqueta, fill=TEXTO3)
        y += 60
        for l in linhas:
            d.text((margem, y), l, font=titulo, fill=TEXTO)
            y += 96
        app = Image.open(img_app).convert("RGB")
        alvo_h = H - y - 120
        esc = min((W - 2 * margem) / app.width, alvo_h / app.height)
        app = app.resize((int(app.width * esc), int(app.height * esc)), Image.LANCZOS)
        ax = (W - app.width) // 2
        im.paste(app, (ax, y + 40))
    else:
        frase = "Diz-te onde travar, pelas placas da pista."
        linhas = quebrar(d, frase, titulo, W - 2 * margem)
        y = 80 if fmt == "1x1" else 120
        d.text((margem, y), "E C R Ã  A O  V I V O  ·  2 . º  E C R Ã", font=etiqueta, fill=TEXTO3)
        y += 56
        for l in linhas:
            d.text((margem, y), l, font=titulo, fill=TEXTO)
            y += 82
        live = Image.open(img_live).convert("RGB")
        esc = (W - 2 * margem + 40) / live.width
        live = live.resize((int(live.width * esc), int(live.height * esc)), Image.LANCZOS)
        espaco = H - y - 60
        if live.height > espaco:  # corta em baixo (fica o topo com tempos e o rádio não)
            live = live.crop((0, 0, live.width, espaco))
        im.paste(live, ((W - live.width) // 2, y + 30))
        d.rectangle([(W - live.width) // 2, y + 30, (W + live.width) // 2 - 1, y + 30 + live.height - 1], outline=LINHA, width=2)
    return im


def cartao_final(fmt, cta="Junta-te à lista de espera", estado="EM BREVE"):
    """Fecho: logótipo, assinatura, botão vermelho, faixa de corretor e avisos legais."""
    W, H = FORMATOS[fmt]
    im = Image.new("RGB", (W, H), GRAFITE_MARCA)
    d = ImageDraw.Draw(im)
    logo = Image.open(LOGO).convert("RGBA")
    lw = {"9x16": 520, "4x5": 420, "1x1": 340}[fmt]
    logo = logo.resize((lw, int(logo.height * lw / logo.width)), Image.LANCZOS)
    y = {"9x16": 300, "4x5": 120, "1x1": 70}[fmt]
    im.paste(logo, ((W - lw) // 2, y), logo)
    y += logo.height + {"9x16": 110, "4x5": 60, "1x1": 40}[fmt]
    px = {"9x16": 112, "4x5": 92, "1x1": 84}[fmt]
    titulo = f_titulo(px)
    for l in ["O teu engenheiro", "de corrida. Por voz."]:
        tw = d.textlength(l, font=titulo)
        d.text(((W - tw) / 2, y), l, font=titulo, fill=TEXTO)
        y += int(px * 1.05)
    sub = f_inter(40 if fmt == "9x16" else 36, "Medium")
    s = "Em português de Portugal."
    d.text(((W - d.textlength(s, font=sub)) / 2, y + 40), s, font=sub, fill=TEXTO3)
    y += {"9x16": 200, "4x5": 150, "1x1": 125}[fmt]
    # botão vermelho corretor (texto branco; contorno #EE6A52 em fundo escuro, como no brand book)
    bf = f_inter(56 if fmt == "9x16" else 48, "Bold")
    # estado do produto (decidido: "Em breve" até a app estar disponível; "Em beta" só com pilotos reais a testar)
    ef = f_inter(30)
    et = "  ".join(estado)
    d.text(((W - d.textlength(et, font=ef)) / 2, y - (70 if fmt == "9x16" else 52)), et, font=ef, fill=(238, 106, 82))
    bt = cta
    bw, bh = d.textlength(bt, font=bf) + 120, (120 if fmt == "9x16" else 100)
    bx = (W - bw) / 2
    d.rounded_rectangle([bx, y, bx + bw, y + bh], radius=bh // 2, fill=VERMELHO, outline=(238, 106, 82), width=2)
    d.text((bx + 60, y + (bh - bf.size * 1.2) / 2), bt, font=bf, fill=BRANCO)
    # faixa de corretor
    fy = H - {"9x16": 470, "4x5": 250, "1x1": 210}[fmt]
    faixa_corretor(d, 0, fy, W, 56 if fmt == "9x16" else 44)
    # textos legais (pequenos mas legíveis)
    comp = f_inter(30, "Medium")
    leg = f_inter(24, "Regular")
    c = "Compatível com EA SPORTS F1® 25"
    l2 = "Não afiliado à Formula One Group, FIA ou EA."
    yb = fy + (110 if fmt == "9x16" else 80)
    d.text(((W - d.textlength(c, font=comp)) / 2, yb), c, font=comp, fill=TEXTO)
    d.text(((W - d.textlength(l2, font=leg)) / 2, yb + 48), l2, font=leg, fill=TEXTO3)
    return im


LEGENDAS = {
    "l0": "Corres sozinho?",
    "l2": "O teu engenheiro de corrida.",
    "l3": "Por voz. Em português de Portugal.",
    "l4": "Fala contigo nas retas. Tu só conduzes.",
}
RADIO = {"r1": "Curva 1: trava na placa dos 100."}


def main():
    out = sys.argv[1]
    imgs = sys.argv[2] if len(sys.argv) > 2 else os.path.join(RAIZ, "docs/artefactos/imagens")
    os.makedirs(out, exist_ok=True)
    for fmt in FORMATOS:
        for k, t in LEGENDAS.items():
            legenda(fmt, t, 0.62 if fmt == "9x16" else 0.70).save(f"{out}/{fmt}-{k}.png")
        for k, t in RADIO.items():
            radio(fmt, t, 0.62 if fmt == "9x16" else 0.70).save(f"{out}/{fmt}-{k}.png")
        cartao_app(fmt, f"{imgs}/app.jpg", f"{imgs}/live.jpg").save(f"{out}/{fmt}-app.png")
        cartao_final(fmt).save(f"{out}/{fmt}-final.png")
    print("ok", out)


if __name__ == "__main__":
    main()
