#!/usr/bin/env python3
"""Gera assets/print.png e assets/demo.gif (820x460) do ARA 931.

A cena é o mapa de trilha da interface web, desenhado com PIL a partir
dos dados reais de exemplo/plano.json: o cronograma (CPM) é calculado
aqui do mesmo jeito que no Rust e as bandeirinhas ocupam as mesmas
posições do mapa. O GIF anima um alpinista subindo a trilha em
zigue-zague e plantando cada bandeirinha ao passar pelo marco, até o
cume — com o caminho crítico em vermelho.
"""

import json
import math
import os

from PIL import Image, ImageDraw, ImageFont

RAIZ = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
LARG, ALT = 820, 460

PERGAMINHO = (243, 233, 210)
FUNDO = (231, 220, 192)
TINTA = (58, 42, 24)
SUAVE = (122, 92, 51)
MOLDURA = (138, 106, 59)
MONTANHA = (168, 179, 154)
SOMBRA = (139, 154, 125)
MORRO = (188, 199, 168)
NEVE = (251, 247, 236)
TRILHA = (122, 74, 33)
VERMELHO = (179, 49, 42)
VERDE = (31, 111, 107)
BARRACA = (201, 111, 46)
PINHEIRO = (61, 90, 58)
PAINEL = (255, 250, 240)


def fonte(nome, tamanho):
    caminhos = [
        f"/usr/share/fonts/truetype/dejavu/{nome}",
        f"/usr/share/fonts/truetype/liberation/{nome}",
    ]
    for caminho in caminhos:
        if os.path.exists(caminho):
            return ImageFont.truetype(caminho, tamanho)
    return ImageFont.load_default()


# ---- dados reais: CPM igual ao do Rust ------------------------------------
with open(os.path.join(RAIZ, "exemplo", "plano.json"), encoding="utf-8") as f:
    PLANO = json.load(f)
MARCOS = PLANO["marcos"]
POR_ID = {m["id"]: m for m in MARCOS}


def agendar(duracoes):
    ordem, prontos = [], set()
    restantes = list(MARCOS)
    while restantes:
        for m in list(restantes):
            if all(d in prontos for d in m.get("depende_de", [])):
                ordem.append(m["id"])
                prontos.add(m["id"])
                restantes.remove(m)
                break
    cedo = {}
    for mid in ordem:
        inicio = max([cedo[d][1] for d in POR_ID[mid].get("depende_de", [])], default=0)
        cedo[mid] = (inicio, inicio + duracoes[mid])
    total = max(fim for _, fim in cedo.values())
    dependentes = {}
    for m in MARCOS:
        for d in m.get("depende_de", []):
            dependentes.setdefault(d, []).append(m["id"])
    tarde = {}
    for mid in reversed(ordem):
        fim = min([tarde[d][0] for d in dependentes.get(mid, [])], default=total)
        tarde[mid] = (fim - duracoes[mid], fim)
    folga = {mid: tarde[mid][0] - cedo[mid][0] for mid in ordem}
    return cedo, folga, total


BASE = {m["id"]: m["duracao_meses"] for m in MARCOS}
CEDO, FOLGA, TOTAL = agendar(BASE)
CRITICO = [m["id"] for m in MARCOS if FOLGA[m["id"]] == 0]
# Caminho crítico encadeado, como no Rust.
_atual = next(m["id"] for m in MARCOS if CEDO[m["id"]][1] == TOTAL and FOLGA[m["id"]] == 0)
_caminho = []
while _atual:
    _caminho.append(_atual)
    _atual = next(
        (d for d in POR_ID[_atual].get("depende_de", [])
         if FOLGA[d] == 0 and CEDO[d][1] == CEDO[_atual][0]),
        None,
    )
CAMINHO = list(reversed(_caminho))
CENARIOS = {}
for nome, campo in [("otimista", "otimista_meses"), ("base", "duracao_meses"),
                    ("pessimista", "pessimista_meses")]:
    CENARIOS[nome] = agendar({m["id"]: m[campo] for m in MARCOS})[2]

MESES = ["jan", "fev", "mar", "abr", "mai", "jun",
         "jul", "ago", "set", "out", "nov", "dez"]


def data_curta(deslocamento):
    ano, mes = (int(p) for p in PLANO["inicio"].split("-"))
    total = ano * 12 + (mes - 1) + deslocamento
    return f"{MESES[total % 12]}/{total // 12}"


# Mesma disposição do mapa (1000x600) projetada no print.
MAPA = (24, 80, 552, 402)  # x0, y0, x1, y1


def projetar(x, y):
    x0, y0, x1, y1 = MAPA
    return (x0 + x / 1000.0 * (x1 - x0), y0 + y / 600.0 * (y1 - y0))


def ponto_trilha(t):
    return (70 + t * 855,
            512 - t * 368 + 26 * math.sin(t * math.tau * 2.5))


POS, PROGRESSO, FAIXA = {}, {}, {}
_plantadas = []
for m in MARCOS:
    inicio, fim = CEDO[m["id"]]
    t = (inicio + fim) / 2.0 / TOTAL
    PROGRESSO[m["id"]] = t
    x, y = ponto_trilha(t)
    lane = next(
        (c for c in (0, -1, 1, -2, 2)
         if not any(abs(t - t2) < 0.16 and lane2 == c for t2, lane2 in _plantadas)),
        0,
    )
    _plantadas.append((t, lane))
    FAIXA[m["id"]] = lane
    POS[m["id"]] = projetar(x, y + lane * 62)


def desenhar(progresso):
    """progresso: 0..1 da subida do alpinista pela trilha."""
    img = Image.new("RGB", (LARG, ALT), FUNDO)
    d = ImageDraw.Draw(img, "RGBA")
    d.rectangle([10, 10, LARG - 11, ALT - 11], fill=PERGAMINHO, outline=MOLDURA, width=2)
    d.rectangle([17, 17, LARG - 18, ALT - 18], outline=MOLDURA, width=1)

    titulo = fonte("DejaVuSerif-Bold.ttf", 24)
    slogan = fonte("DejaVuSerif.ttf", 12.5)
    rotulo = fonte("DejaVuSerif-Bold.ttf", 10)
    data_f = fonte("DejaVuSerif.ttf", 9)
    painel_t = fonte("DejaVuSerif-Bold.ttf", 13.5)
    painel = fonte("DejaVuSerif.ttf", 12)
    pequeno = fonte("DejaVuSerif.ttf", 11)

    d.text((LARG / 2, 26), "ARA 931 · Planejamento de Longo Prazo",
           font=titulo, fill=TINTA, anchor="ma")
    d.text((LARG / 2, 56),
           "A meta é o cume; os marcos são as bandeirinhas da trilha.",
           font=slogan, fill=SUAVE, anchor="ma")

    # Montanha, sombra, neve, morro e curvas de nível (projetados).
    def poli(pontos, cor):
        d.polygon([projetar(x, y) for x, y in pontos], fill=cor)
    poli([(430, 560), (925, 118), (985, 560)], MONTANHA)
    poli([(925, 118), (985, 560), (800, 560)], SOMBRA)
    poli([(925, 118), (885, 175), (905, 168), (920, 185), (938, 165), (958, 178)], NEVE)
    poli([(60, 560), (330, 330), (560, 560)], MORRO + (210,))
    cx, cy = projetar(925, 150)
    for rx, ry in [(150, 78), (235, 122), (330, 172), (435, 228)]:
        prx = rx / 1000.0 * (MAPA[2] - MAPA[0])
        pry = ry / 600.0 * (MAPA[3] - MAPA[1])
        for k in range(90):
            if k % 2:
                continue
            a1, a2 = k * 4 * math.pi / 180, (k + 1) * 4 * math.pi / 180
            d.line([cx + prx * math.cos(a1), cy + pry * math.sin(a1),
                    cx + prx * math.cos(a2), cy + pry * math.sin(a2)],
                   fill=(180, 155, 109, 170))
    # Pinheiros.
    for x, y in [(120, 470), (205, 520), (300, 455), (385, 505), (470, 430),
                 (555, 480), (640, 405), (720, 450), (805, 380), (180, 405),
                 (500, 360), (680, 330)]:
        px, py = projetar(x, y)
        d.polygon([(px, py - 14), (px - 5.5, py), (px + 5.5, py)], fill=PINHEIRO)
        d.rectangle([px - 1, py, px + 1, py + 4], fill=(107, 74, 43))
    # Dependências entre bandeirinhas.
    for m in MARCOS:
        for dep in m.get("depende_de", []):
            critico = (dep, m["id"]) in zip(CAMINHO, CAMINHO[1:])
            d.line([POS[dep], POS[m["id"]]],
                   fill=(VERMELHO if critico else MOLDURA) + (150,),
                   width=2 if critico else 1)
    # Trilha tracejada inteira + trecho já subido em vermelho.
    pontos = [projetar(*ponto_trilha(i / 80.0)) for i in range(81)]
    for i in range(80):
        if i % 2 == 0:
            d.line([pontos[i], pontos[i + 1]], fill=TRILHA, width=2)
    feito = int(progresso * 80)
    if feito > 0:
        d.line(pontos[: feito + 1], fill=VERMELHO, width=3)

    def barraca(x, y):
        d.polygon([(x - 9, y), (x, y - 11), (x + 9, y)],
                  fill=BARRACA, outline=(122, 63, 20))
        d.polygon([(x - 3.5, y), (x, y - 6), (x + 3.5, y)], fill=(94, 47, 14))

    for m in MARCOS:
        if m.get("acampamento") and m["acampamento"] != "Cume":
            x, y = POS[m["id"]]
            barraca(x - 18, y + 3)
    # Bandeirinhas plantadas conforme o alpinista passa.
    for m in MARCOS:
        if PROGRESSO[m["id"]] > progresso + 0.001:
            continue
        x, y = POS[m["id"]]
        cor = VERMELHO if FOLGA[m["id"]] == 0 else VERDE
        d.line([x, y, x, y - 17], fill=TINTA, width=2)
        d.polygon([(x, y - 17), (x + 11, y - 13.5), (x, y - 10)], fill=cor)
        d.ellipse([x - 2, y - 2, x + 2, y + 2], fill=TINTA)
        inicio, fim = CEDO[m["id"]]
        if FAIXA[m["id"]] < 0:  # faixa superior: rótulo acima da bandeirinha
            d.text((x, y - 19), m["curto"], font=rotulo, fill=TINTA, anchor="mb")
            d.text((x, y - 30), f"{data_curta(inicio)} → {data_curta(fim)}",
                   font=data_f, fill=SUAVE, anchor="mb")
        else:
            d.text((x, y + 4), m["curto"], font=rotulo, fill=TINTA, anchor="ma")
            d.text((x, y + 16), f"{data_curta(inicio)} → {data_curta(fim)}",
                   font=data_f, fill=SUAVE, anchor="ma")
    # Partida e alpinista.
    px, py = projetar(*ponto_trilha(0))
    barraca(px - 3, py + 8)
    d.text((px, py + 12), f"Partida {data_curta(0)}", font=rotulo,
           fill=TINTA, anchor="ma")
    ax, ay = projetar(*ponto_trilha(min(progresso, 1.0)))
    d.ellipse([ax - 5, ay - 5, ax + 5, ay + 5], fill=VERMELHO, outline=NEVE, width=2)
    d.ellipse([ax - 9, ay - 9, ax + 9, ay + 9], outline=VERMELHO + (160,), width=2)

    # Caderno de campo.
    px0, py0, px1, py1 = 568, 80, 796, 402
    d.rectangle([px0, py0, px1, py1], fill=PAINEL, outline=(201, 177, 131))
    x, y = px0 + 13, py0 + 11
    d.text((x, y), "Caminho crítico", font=painel_t, fill=(94, 67, 31))
    y += 21
    for i, mid in enumerate(CAMINHO, 1):
        inicio, fim = CEDO[mid]
        d.text((x, y), f"{i}. {POR_ID[mid]['curto']}", font=painel, fill=TINTA)
        d.text((px1 - 13, y), f"{data_curta(inicio)}→{data_curta(fim)}",
               font=pequeno, fill=SUAVE, anchor="ra")
        y += 17
    y += 5
    d.line([x, y, px1 - 13, y], fill=(201, 177, 131))
    y += 9
    d.text((x, y), "Cenários (cume)", font=painel_t, fill=(94, 67, 31))
    y += 21
    for nome in ("otimista", "base", "pessimista"):
        d.text((x, y), nome, font=painel, fill=TINTA)
        d.text((px1 - 13, y),
               f"{data_curta(CENARIOS[nome])} · {CENARIOS[nome]}m",
               font=pequeno, fill=SUAVE, anchor="ra")
        y += 17
    y += 5
    d.line([x, y, px1 - 13, y], fill=(201, 177, 131))
    y += 9
    d.text((x, y), "E se atrasar?", font=painel_t, fill=(94, 67, 31))
    y += 21
    for linha in ("equipamentos +2m:", "  folga absorve o atraso",
                  "poupança +3m:", "  cume +2 meses"):
        d.text((x, y), linha, font=painel, fill=TINTA)
        y += 17

    d.text((LARG / 2, ALT - 32),
           f"{PLANO['nome']} · {len(MARCOS)} marcos · cume em {data_curta(TOTAL)} "
           f"({TOTAL} meses) · bandeirinha vermelha = caminho crítico · 127.0.0.1:9310",
           font=pequeno, fill=SUAVE, anchor="ma")
    return img


def main():
    os.makedirs(os.path.join(RAIZ, "assets"), exist_ok=True)
    quadros = [desenhar(i / 13.0) for i in range(14)]
    quadros[-1].save(os.path.join(RAIZ, "assets", "print.png"))
    quadros[0].save(
        os.path.join(RAIZ, "assets", "demo.gif"),
        save_all=True,
        append_images=quadros[1:],
        duration=200,
        loop=0,
    )
    print(f"print.png e demo.gif (14 quadros) gerados: {len(MARCOS)} marcos, "
          f"cume em {data_curta(TOTAL)} ({TOTAL} meses), "
          f"caminho crítico {' → '.join(CAMINHO)}")


if __name__ == "__main__":
    main()
