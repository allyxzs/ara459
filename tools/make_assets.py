#!/usr/bin/env python3
"""Gera assets/print.png e assets/demo.gif (820×460) com PIL.

Desenha a cena da interface: tábua da config à esquerda, o poço
artesiano no meio (anel de pedra, estrutura de madeira com balde na
corda, bomba manual vermelha, corte do solo com o nível da água) e a
placa de achados à direita, com os valores do exemplo embutido
(3 pools, soma 272, projeção 816 contra teto 300, nota 35).
No GIF a bomba bombeia, o jato sai, o balde desce e o nível sobe
até 35/100 enquanto os achados aparecem. Determinístico.
"""

import math
from pathlib import Path

from PIL import Image, ImageDraw, ImageFont

RAIZ = Path(__file__).resolve().parents[1]
LARGURA, ALTURA = 820, 460

CREME = (243, 234, 216)
PAPEL = (255, 253, 244)
TINTA = (46, 64, 56)
SUAVE = (90, 107, 96)
MADEIRA = (138, 95, 54)
MADEIRA_ESCURA = (84, 57, 29)
PEDRA = (185, 178, 160)
PEDRA_ESCURA = (111, 106, 92)
TERRA = (201, 168, 118)
TERRA_ESCURA = (110, 90, 68)
AGUA = (47, 125, 140)
AGUA_CLARA = (159, 211, 220)
BOMBA = (140, 63, 46)
ERRO = (179, 84, 63)
AVISO = (169, 122, 29)
CEU = (220, 234, 217)
GRAMA = (93, 125, 74)

SERIF_B = "/usr/share/fonts/truetype/dejavu/DejaVuSerif-Bold.ttf"
SERIF = "/usr/share/fonts/truetype/dejavu/DejaVuSerif.ttf"
SERIF_I = "/usr/share/fonts/truetype/dejavu/DejaVuSerif-Italic.ttf"
MONO = "/usr/share/fonts/truetype/dejavu/DejaVuSansMono.ttf"
MONO_B = "/usr/share/fonts/truetype/dejavu/DejaVuSansMono-Bold.ttf"


def fonte(caminho, tamanho):
    try:
        return ImageFont.truetype(caminho, tamanho)
    except OSError:
        return ImageFont.truetype(SERIF, tamanho)


CONFIG = [
    "global.instancias=3",
    "banco.maxConexoes=300",
    "",
    "[principal]",
    "maximumPoolSize=20",
    "connectionTimeout=30s",
    "leakDetection=60s",
    "",
    "[relatorios]",
    "maximumPoolSize=2",
    "connectionTimeout=0",
    "",
    "[legado]",
    "maximumPoolSize=250",
    "socketTimeout=0",
]

ACHADOS = [
    ("×", ERRO, "relatorios: máx. 2"),
    ("×", ERRO, "espera infinita (0)"),
    ("×", ERRO, "legado: máx. 250"),
    ("×", ERRO, "socket infinito (0)"),
    ("×", ERRO, "projeção 816 > 300"),
    ("×", ERRO, "vazamento provável"),
    ("!", AVISO, "pouca folga: 18/20"),
    ("!", AVISO, "sem detecção (legado)"),
]


def painel(d, caixa, titulo):
    x0, y0, x1, y1 = caixa
    d.rounded_rectangle(caixa, radius=10, fill=PAPEL, outline=(184, 166, 126), width=2)
    d.text((x0 + 14, y0 + 10), titulo, font=fonte(SERIF_B, 16), fill=TINTA)
    d.line([(x0 + 14, y0 + 36), (x1 - 14, y0 + 36)], fill=(184, 166, 126), width=2)


def desenhar_poco(d, progresso, angulo):
    """O poço no centro: progresso 0..1 (nível até 35), angulo da bomba."""
    # céu, cerca e chão da cena central
    d.rectangle([262, 66, 552, 300], fill=CEU)
    d.ellipse([502, 80, 538, 116], fill=(242, 201, 76), outline=(209, 154, 46), width=3)
    for y in (252, 272):
        d.line([(262, y), (552, y)], fill=MADEIRA, width=4)
    for x in (282, 522):
        d.rounded_rectangle([x, 232, x + 10, 288], radius=3, fill=(168, 116, 60),
                            outline=(117, 80, 44), width=2)
    d.rectangle([262, 300, 552, 442], fill=(230, 215, 180))
    for x in (292, 330, 486, 516):
        d.line([(x, 306), (x + 4, 290)], fill=GRAMA, width=3)
        d.line([(x + 8, 306), (x + 4, 292)], fill=GRAMA, width=3)
    # corte do solo e do poço
    d.rectangle([302, 318, 512, 442], fill=TERRA)
    for caixa in ([322, 352, 356, 364], [462, 392, 498, 404], [318, 416, 350, 426]):
        d.ellipse(caixa, fill=(184, 147, 92))
    d.rectangle([362, 318, 452, 442], fill=TERRA_ESCURA)
    d.rectangle([372, 318, 442, 442], fill=(74, 61, 46))
    # água: nota final 35 -> altura proporcional no corte
    altura_agua = 8 + progresso * 35
    topo_agua = 442 - altura_agua
    d.rectangle([372, topo_agua, 442, 442], fill=AGUA)
    for i in range(3):
        x = 378 + i * 22
        d.arc([x, topo_agua - 4, x + 20, topo_agua + 6], 180, 360, fill=AGUA_CLARA, width=3)
    # anel de pedra
    d.rounded_rectangle([340, 288, 474, 312], radius=9, fill=PEDRA, outline=PEDRA_ESCURA, width=3)
    d.rounded_rectangle([332, 308, 482, 330], radius=9, fill=(164, 156, 136),
                        outline=PEDRA_ESCURA, width=3)
    for x in (378, 407, 436):
        d.line([(x, 290), (x, 310)], fill=PEDRA_ESCURA, width=2)
    for x in (368, 407, 446):
        d.line([(x, 310), (x, 328)], fill=PEDRA_ESCURA, width=2)
    d.ellipse([352, 282, 462, 300], fill=(60, 52, 40))
    # estrutura de madeira, roldana, corda e balde (desce com o nível baixo)
    d.line([(356, 292), (376, 128)], fill=(117, 80, 44), width=9)
    d.line([(458, 292), (438, 128)], fill=(117, 80, 44), width=9)
    d.line([(356, 132), (458, 132)], fill=(117, 80, 44), width=9)
    d.ellipse([394, 118, 420, 144], fill=MADEIRA, outline=MADEIRA_ESCURA, width=3)
    d.ellipse([403, 127, 411, 135], fill=MADEIRA_ESCURA)
    descida = (1 - progresso) * 18 + 22
    topo_balde = 196 + descida
    d.line([(407, 132), (407, topo_balde)], fill=(143, 136, 116), width=3)
    d.arc([385, topo_balde - 18, 429, topo_balde + 8], 180, 360, fill=(92, 85, 70), width=3)
    d.polygon([(383, topo_balde), (431, topo_balde), (424, topo_balde + 38),
               (390, topo_balde + 38)], fill=(125, 138, 144), outline=(76, 92, 82), width=3)
    d.line([(386, topo_balde + 14), (428, topo_balde + 14)], fill=(76, 92, 82), width=3)
    d.ellipse([385, topo_balde - 3, 429, topo_balde + 5], fill=AGUA)
    # bomba manual à direita do poço
    d.rounded_rectangle([484, 276, 518, 292], radius=4, fill=(92, 85, 70))
    d.rectangle([494, 216, 510, 280], fill=BOMBA)
    d.rounded_rectangle([486, 206, 518, 222], radius=5, fill=(163, 74, 54))
    d.arc([452, 214, 502, 262], 90, 200, fill=BOMBA, width=10)
    # braço da bomba girando em torno do pivô (502, 210)
    pivo = (502, 210)
    comprimento = 104
    rad = math.radians(angulo)
    ponta = (pivo[0] - comprimento * math.cos(rad), pivo[1] - comprimento * math.sin(rad))
    d.line([ponta, pivo], fill=(92, 85, 70), width=8)
    d.ellipse([ponta[0] - 8, ponta[1] - 8, ponta[0] + 8, ponta[1] + 8],
              fill=MADEIRA, outline=MADEIRA_ESCURA, width=3)
    d.line([pivo, (502, 218)], fill=(92, 85, 70), width=5)
    # jato quando o braço desce
    if angulo > 4:
        d.line([(458, 252), (452, 292)], fill=AGUA, width=6)
        d.ellipse([444, 290, 462, 300], fill=AGUA_CLARA)
    # plaquinha do nível
    d.rounded_rectangle([272, 386, 344, 430], radius=6, fill=MADEIRA, outline=MADEIRA_ESCURA, width=3)
    nota = round(12 + progresso * 23)
    d.text((308, 392), "nível", font=fonte(SERIF, 12), fill=(253, 246, 227), anchor="ma")
    d.text((308, 406), f"{nota}/100", font=fonte(SERIF_B, 17),
           fill=(253, 246, 227), anchor="ma")


def quadro(progresso):
    """progresso 0..1 da animação; 1 = cena final (print)."""
    img = Image.new("RGB", (LARGURA, ALTURA), CREME)
    d = ImageDraw.Draw(img)
    # faixa do título em madeira
    d.rectangle([0, 0, LARGURA, 54], fill=MADEIRA)
    for x in range(0, LARGURA, 92):
        d.line([(x, 0), (x, 54)], fill=(117, 80, 44), width=2)
    d.text((410, 8), "ARA 459 — Poço", font=fonte(SERIF_B, 26),
           fill=(253, 246, 227), anchor="ma")
    d.text((410, 36), "Nem seco, nem transbordando.", font=fonte(SERIF_I, 14),
           fill=(243, 226, 186), anchor="ma")

    painel(d, (18, 66, 252, 442), "Tábua da config")
    y = 116
    for linha in CONFIG:
        if linha:
            cor = TINTA if linha.startswith("[") else SUAVE
            f = fonte(MONO_B, 12.5) if linha.startswith("[") else fonte(MONO, 12.5)
            d.text((32, y), linha, font=f, fill=cor)
        y += 21

    angulo = 14 * abs(math.sin(progresso * math.pi * 4)) if progresso < 1 else 6
    desenhar_poco(d, progresso, angulo)

    painel(d, (562, 66, 802, 442), "Placa de achados")
    d.text((576, 116), "3 pools · soma 272/instância", font=fonte(SERIF, 13.5), fill=TINTA)
    d.text((576, 136), "projeção 816 · teto 300", font=fonte(SERIF_B, 13.5), fill=ERRO)
    d.text((576, 156), "principal: carga 18 de 20 (90%)", font=fonte(SERIF, 13.5), fill=TINTA)
    visiveis = max(1, round(progresso * len(ACHADOS)))
    y = 190
    for marca, cor, texto in ACHADOS[:visiveis]:
        d.rounded_rectangle([576, y, 788, y + 26], radius=6, fill=(255, 253, 244),
                            outline=(184, 166, 126), width=1)
        d.rectangle([576, y, 581, y + 26], fill=cor)
        d.text((590, y + 4), marca, font=fonte(SERIF_B, 15), fill=cor)
        d.text((608, y + 5), texto, font=fonte(SERIF, 13.5), fill=TINTA)
        y += 31
    return img


def main():
    assets = RAIZ / "assets"
    assets.mkdir(exist_ok=True)
    final = quadro(1.0)
    final.save(assets / "print.png")
    quadros = [quadro(i / 17) for i in range(18)]
    quadros += [final] * 6  # segura a cena final
    quadros[0].save(
        assets / "demo.gif",
        save_all=True,
        append_images=quadros[1:],
        duration=130,
        loop=0,
    )
    print(f"print.png e demo.gif gravados em {assets} ({LARGURA}x{ALTURA})")


if __name__ == "__main__":
    main()
