//! Mapa de trilha em SVG, gerado pelo próprio código (`grafico`).
//! Determinístico byte a byte: cada bandeirinha de marco é plantada na
//! trilha conforme o mês do meio do marco no cronograma; a altitude
//! sobe da partida ao cume e um desvio lateral separa marcos paralelos.
//! A mesma disposição alimenta a página web (via `/api/plano`), então
//! print, gráfico e UI mostram a mesma montanha.

use std::collections::BTreeMap;

use crate::plano::{data_curta, Plano, Resultado};

/// Ponto da trilha no mapa 1000×600 para um progresso 0–1 do caminho.
/// A trilha sobe em zigue-zague (switchbacks) da esquerda para o cume.
pub fn ponto_trilha(t: f64) -> (f64, f64) {
    let x = 70.0 + t * 855.0;
    let y = 512.0 - t * 368.0 + 26.0 * (t * std::f64::consts::TAU * 2.5).sin();
    (x, y)
}

/// Posição de cada bandeirinha: progresso = meio do marco ÷ total,
/// com desvio perpendicular para marcos que correm em paralelo não
/// se sobreporem (lane pela ordem entre os que se cruzam no tempo).
pub fn disposicao(plano: &Plano, resultado: &Resultado) -> BTreeMap<String, (f64, f64)> {
    let total = resultado.duracao_total.max(1) as f64;
    let mut posicoes = BTreeMap::new();
    // Faixa lateral de cada bandeirinha já plantada (id, progresso, faixa).
    let mut plantadas: Vec<(f64, i64)> = Vec::new();
    for m in &plano.marcos {
        let a = resultado.de(&m.id).expect("marco agendado");
        let t = ((a.inicio + a.fim) as f64 / 2.0 / total).clamp(0.0, 1.0);
        let (x, y) = ponto_trilha(t);
        // Primeira faixa livre entre as bandeirinhas vizinhas no tempo,
        // para marcos paralelos não plantarem um rótulo sobre o outro.
        let lane = [0i64, -1, 1, -2, 2]
            .into_iter()
            .find(|candidata| {
                !plantadas
                    .iter()
                    .any(|(t_outro, lane_outro)| (t - t_outro).abs() < 0.16 && lane_outro == candidata)
            })
            .unwrap_or(0);
        plantadas.push((t, lane));
        posicoes.insert(m.id.clone(), (x, y + lane as f64 * 62.0));
    }
    posicoes
}

fn escapar_xml(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// Contornos de altitude (curvas de nível) ao redor do cume.
fn contornos() -> String {
    let mut s = String::new();
    for (rx, ry) in [(150.0, 78.0), (235.0, 122.0), (330.0, 172.0), (435.0, 228.0)] {
        s.push_str(&format!(
            "<ellipse cx=\"925\" cy=\"150\" rx=\"{:.0}\" ry=\"{:.0}\" fill=\"none\" stroke=\"#b49b6d\" stroke-width=\"1\" stroke-dasharray=\"5 4\" opacity=\"0.65\"/>\n",
            rx, ry
        ));
    }
    s
}

/// Pinheiros espalhados deterministicamente pela encosta.
fn pinheiros() -> String {
    let mut s = String::new();
    let pontos = [
        (120.0, 470.0), (205.0, 520.0), (300.0, 455.0), (385.0, 505.0),
        (470.0, 430.0), (555.0, 480.0), (640.0, 405.0), (720.0, 450.0),
        (805.0, 380.0), (180.0, 405.0), (500.0, 360.0), (680.0, 330.0),
    ];
    for (x, y) in pontos {
        s.push_str(&format!(
            "<g fill=\"#3d5a3a\"><polygon points=\"{:.0},{:.0} {:.0},{:.0} {:.0},{:.0}\"/><rect x=\"{:.0}\" y=\"{:.0}\" width=\"4\" height=\"8\" fill=\"#6b4a2b\"/></g>\n",
            x, y - 26.0, x - 10.0, y, x + 10.0, y, x - 2.0, y
        ));
    }
    s
}

/// Barraca de acampamento num ponto do mapa.
fn barraca(x: f64, y: f64) -> String {
    format!(
        "<g><polygon points=\"{:.1},{:.1} {:.1},{:.1} {:.1},{:.1}\" fill=\"#c96f2e\" stroke=\"#7a3f14\" stroke-width=\"1.2\"/><polygon points=\"{:.1},{:.1} {:.1},{:.1} {:.1},{:.1}\" fill=\"#5e2f0e\"/></g>\n",
        x - 17.0, y, x, y - 20.0, x + 17.0, y,
        x - 6.0, y, x, y - 11.0, x + 6.0, y
    )
}

/// Bandeirinha de marco: mastro + flâmula (vermelha se crítica).
fn bandeirinha(x: f64, y: f64, critico: bool, rotulo: &str, data: &str, acima: bool) -> String {
    let cor = if critico { "#b3312a" } else { "#1f6f6b" };
    // Na faixa superior o rótulo vai acima da bandeirinha, para não
    // cair sobre o rótulo do marco da faixa de baixo.
    let (y_rotulo, y_data) = if acima { (y - 38.0, y - 52.0) } else { (y + 17.0, y + 31.0) };
    format!(
        "<g><line x1=\"{:.1}\" y1=\"{:.1}\" x2=\"{:.1}\" y2=\"{:.1}\" stroke=\"#4a3520\" stroke-width=\"2\"/><polygon points=\"{:.1},{:.1} {:.1},{:.1} {:.1},{:.1}\" fill=\"{}\"/><circle cx=\"{:.1}\" cy=\"{:.1}\" r=\"3\" fill=\"#4a3520\"/><text x=\"{:.1}\" y=\"{:.1}\" fill=\"#3a2a18\" font-family=\"Georgia, serif\" font-size=\"13\" font-weight=\"bold\" text-anchor=\"middle\">{}</text><text x=\"{:.1}\" y=\"{:.1}\" fill=\"#7a5c33\" font-family=\"Georgia, serif\" font-size=\"11\" text-anchor=\"middle\">{}</text></g>\n",
        x, y, x, y - 30.0,
        x, y - 30.0, x + 20.0, y - 24.0, x, y - 18.0, cor,
        x, y,
        x, y_rotulo, escapar_xml(rotulo),
        x, y_data, escapar_xml(data)
    )
}

/// SVG completo do mapa de trilha do plano agendado.
pub fn grafico_svg(plano: &Plano, resultado: &Resultado) -> String {
    let posicoes = disposicao(plano, resultado);
    let mut s = String::new();
    s.push_str("<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"1000\" height=\"600\" viewBox=\"0 0 1000 600\">\n");
    s.push_str("<title>ARA 931 · Planejamento de Longo Prazo — mapa de trilha do plano de exemplo</title>\n");
    s.push_str("<rect width=\"1000\" height=\"600\" fill=\"#f3e9d2\"/>\n");
    s.push_str("<rect x=\"14\" y=\"14\" width=\"972\" height=\"572\" fill=\"none\" stroke=\"#8a6a3b\" stroke-width=\"2\"/>\n");
    s.push_str("<rect x=\"24\" y=\"24\" width=\"952\" height=\"552\" fill=\"none\" stroke=\"#8a6a3b\" stroke-width=\"0.7\"/>\n");
    // A montanha: encosta, sombra e neve no cume.
    s.push_str("<polygon points=\"430,560 925,118 985,560\" fill=\"#a8b39a\"/>\n");
    s.push_str("<polygon points=\"925,118 985,560 800,560\" fill=\"#8b9a7d\"/>\n");
    s.push_str("<polygon points=\"925,118 885,175 905,168 920,185 938,165 958,178\" fill=\"#fbf7ec\"/>\n");
    s.push_str("<polygon points=\"60,560 330,330 560,560\" fill=\"#bcc7a8\" opacity=\"0.8\"/>\n");
    s.push_str(&contornos());
    s.push_str(&pinheiros());
    // A trilha em zigue-zague, amostrada do mesmo ponto_trilha.
    let mut trilha = String::new();
    for i in 0..=60 {
        let (x, y) = ponto_trilha(i as f64 / 60.0);
        trilha.push_str(&format!("{:.1},{:.1} ", x, y));
    }
    s.push_str(&format!(
        "<polyline points=\"{}\" fill=\"none\" stroke=\"#7a4a21\" stroke-width=\"2.6\" stroke-dasharray=\"7 5\" stroke-linecap=\"round\"/>\n",
        trilha.trim()
    ));
    // Ligações de dependência entre bandeirinhas.
    for m in &plano.marcos {
        let (x2, y2) = posicoes[&m.id];
        for dep in &m.depende_de {
            let (x1, y1) = posicoes[dep];
            let critico = resultado.de(&m.id).unwrap().critico
                && resultado.de(dep).unwrap().critico
                && resultado.caminho_critico.windows(2).any(|p| &p[0] == dep && &p[1] == &m.id);
            s.push_str(&format!(
                "<line x1=\"{:.1}\" y1=\"{:.1}\" x2=\"{:.1}\" y2=\"{:.1}\" stroke=\"{}\" stroke-width=\"{}\" opacity=\"0.55\"/>\n",
                x1, y1, x2, y2,
                if critico { "#b3312a" } else { "#8a6a3b" },
                if critico { "2.2" } else { "1" }
            ));
        }
    }
    // Acampamentos (barracas) e bandeirinhas de cada marco.
    for m in &plano.marcos {
        let (x, y) = posicoes[&m.id];
        if !m.acampamento.is_empty() && m.acampamento != "Cume" {
            s.push_str(&barraca(x - 34.0, y + 6.0));
        }
    }
    for m in &plano.marcos {
        let a = resultado.de(&m.id).unwrap();
        let (x, y) = posicoes[&m.id];
        let data = format!(
            "{} → {}",
            data_curta(plano.inicio, a.inicio),
            data_curta(plano.inicio, a.fim)
        );
        let t = ((a.inicio + a.fim) as f64 / 2.0 / resultado.duracao_total.max(1) as f64).clamp(0.0, 1.0);
        let acima = y < ponto_trilha(t).1 - 1.0;
        s.push_str(&bandeirinha(x, y, a.critico, &m.curto, &data, acima));
    }
    // Partida e cume.
    let (x0, y0) = ponto_trilha(0.0);
    s.push_str(&barraca(x0 - 6.0, y0 + 14.0));
    s.push_str(&format!(
        "<text x=\"{:.1}\" y=\"{:.1}\" fill=\"#3a2a18\" font-family=\"Georgia, serif\" font-size=\"13\" font-weight=\"bold\" text-anchor=\"middle\">Partida {}</text>\n",
        x0, y0 + 34.0, data_curta(plano.inicio, 0)
    ));
    // Título e legenda com valores reais.
    s.push_str("<text x=\"500\" y=\"58\" fill=\"#4a3520\" font-family=\"Georgia, serif\" font-size=\"27\" font-weight=\"bold\" text-anchor=\"middle\">ARA 931 · Planejamento de Longo Prazo</text>\n");
    s.push_str(&format!(
        "<text x=\"500\" y=\"84\" fill=\"#7a5c33\" font-family=\"Georgia, serif\" font-size=\"14\" text-anchor=\"middle\">{} · {} marcos · {} meses até o cume ({}) · bandeirinha vermelha = caminho crítico</text>\n",
        escapar_xml(&plano.nome),
        plano.marcos.len(),
        resultado.duracao_total,
        data_curta(plano.inicio, resultado.duracao_total)
    ));
    s.push_str(&format!(
        "<text x=\"500\" y=\"566\" fill=\"#7a5c33\" font-family=\"Georgia, serif\" font-size=\"13\" text-anchor=\"middle\">caminho crítico: {} · modelo de brinquedo sobre as durações informadas</text>\n",
        escapar_xml(&resultado.caminho_critico.join(" → "))
    ));
    s.push_str("</svg>\n");
    s
}
