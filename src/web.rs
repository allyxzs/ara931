//! Servidor web local (só 127.0.0.1) e o mapa de trilha interativo.
//! Sem CDN, sem fontes externas: 100% offline, CSS/SVG desenhados à mão.
//! A página busca o plano em `/api/plano`, planta as bandeirinhas nos
//! acampamentos da montanha e pergunta atrasos e cenários à API local —
//! método do caminho crítico clássico, nada de fingir IA.

use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};

use crate::exemplo::plano_exemplo;
use crate::json::{analisar, demo_json, escapar, plano_json, replanejamento_json, Json};
use crate::plano::Plano;

pub const PORTA_PADRAO: u16 = 9310;
const JSON: &str = "application/json; charset=utf-8";

pub fn servir(porta: u16) -> std::io::Result<()> {
    let listener = TcpListener::bind(("127.0.0.1", porta))?;
    println!(
        "ARA 931 · Planejamento de Longo Prazo — mapa de trilha em http://127.0.0.1:{}/ (Ctrl+C para fechar)",
        porta
    );
    for fluxo in listener.incoming() {
        match fluxo {
            Ok(mut s) => {
                let _ = atender(&mut s);
            }
            Err(_) => continue,
        }
    }
    Ok(())
}

fn atender(s: &mut TcpStream) -> std::io::Result<()> {
    // Lê cabeçalhos + corpo inteiro (Content-Length), com teto de 256 KiB.
    let mut dados: Vec<u8> = Vec::new();
    let mut buf = [0u8; 8192];
    let mut fim_cabecalho: Option<usize> = None;
    let mut tamanho_corpo = 0usize;
    loop {
        let lidos = s.read(&mut buf)?;
        if lidos == 0 {
            break;
        }
        dados.extend_from_slice(&buf[..lidos]);
        if dados.len() > 262_144 {
            break;
        }
        if fim_cabecalho.is_none() {
            if let Some(pos) = dados.windows(4).position(|w| w == b"\r\n\r\n") {
                fim_cabecalho = Some(pos + 4);
                let cab = String::from_utf8_lossy(&dados[..pos]).to_lowercase();
                for linha in cab.lines() {
                    if let Some(v) = linha.strip_prefix("content-length:") {
                        tamanho_corpo = v.trim().parse().unwrap_or(0);
                    }
                }
            }
        }
        if let Some(fim) = fim_cabecalho {
            if dados.len() >= fim + tamanho_corpo {
                break;
            }
        }
    }
    let pedido = String::from_utf8_lossy(&dados).to_string();
    let mut partes = pedido.split_whitespace();
    let metodo = partes.next().unwrap_or("").to_string();
    let caminho = partes.next().unwrap_or("/").to_string();
    let corpo = pedido
        .split("\r\n\r\n")
        .nth(1)
        .unwrap_or("")
        .to_string();
    let (status, tipo, texto) = rotear(&metodo, &caminho, &corpo);
    let resposta = format!(
        "HTTP/1.1 {}\r\nContent-Type: {}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
        status,
        tipo,
        texto.len(),
        texto
    );
    s.write_all(resposta.as_bytes())
}

fn erro(status: &'static str, msg: &str) -> (&'static str, &'static str, String) {
    (
        status,
        JSON,
        format!("{{\"erro\":\"{}\"}}", escapar(msg)),
    )
}

/// Plano do corpo do POST (se ele trouxer "marcos") ou o de exemplo.
fn plano_do_corpo(valor: &Json) -> Result<Plano, String> {
    if valor.get("marcos").is_some() {
        Plano::de_valor(valor)
    } else {
        Ok(plano_exemplo())
    }
}

/// Roteamento puro, testável sem socket: (status, content-type, corpo).
pub fn rotear(metodo: &str, caminho: &str, corpo: &str) -> (&'static str, &'static str, String) {
    let rota = caminho.split('?').next().unwrap_or(caminho);
    let plano = plano_exemplo();
    match (metodo, rota) {
        ("GET", "/") => ("200 OK", "text/html; charset=utf-8", pagina()),
        ("GET", "/api/health") => (
            "200 OK",
            JSON,
            "{\"ok\":true,\"agente\":\"ara931\",\"nome\":\"Planejamento de Longo Prazo\",\"porta\":9310}"
                .to_string(),
        ),
        ("GET", "/api/demo") => ("200 OK", JSON, demo_json(&plano)),
        ("GET", "/api/plano") => ("200 OK", JSON, plano_json(&plano, &plano.agendar())),
        ("POST", "/api/planejar") => {
            // Corpo vazio ou {} agenda o exemplo; {"cenario":"pessimista"}
            // troca as durações; um plano completo agenda o plano enviado.
            let valor = if corpo.trim().is_empty() {
                Json::Objeto(Vec::new())
            } else {
                match analisar(corpo) {
                    Ok(v) => v,
                    Err(e) => return erro("400 Bad Request", &e),
                }
            };
            let plano = match plano_do_corpo(&valor) {
                Ok(p) => p,
                Err(e) => return erro("400 Bad Request", &e),
            };
            let cenario = valor
                .get("cenario")
                .and_then(|v| v.texto())
                .unwrap_or("base");
            match plano.duracoes_cenario(cenario) {
                Ok(duracoes) => {
                    let resultado = plano.agendar_com(&duracoes);
                    ("200 OK", JSON, plano_json(&plano, &resultado))
                }
                Err(e) => erro("400 Bad Request", &e),
            }
        }
        ("POST", "/api/replanejar") => {
            let valor = match analisar(corpo) {
                Ok(v) => v,
                Err(e) => return erro("400 Bad Request", &e),
            };
            let marco = valor.get("marco").and_then(|v| v.texto());
            let atraso = valor.get("atraso_meses").and_then(|v| v.inteiro());
            let (marco, atraso) = match (marco, atraso) {
                (Some(m), Some(a)) => (m.to_string(), a),
                _ => {
                    return erro(
                        "400 Bad Request",
                        "envie JSON com \"marco\" e \"atraso_meses\"",
                    )
                }
            };
            let plano = match plano_do_corpo(&valor) {
                Ok(p) => p,
                Err(e) => return erro("400 Bad Request", &e),
            };
            if plano.marco(&marco).is_none() {
                return erro("404 Not Found", "marco não existe neste plano");
            }
            match replanejamento_json(&plano, &marco, atraso) {
                Ok(texto) => ("200 OK", JSON, texto),
                Err(e) => erro("400 Bad Request", &e),
            }
        }
        _ => {
            let conhecidas = [
                "/",
                "/api/health",
                "/api/demo",
                "/api/plano",
                "/api/planejar",
                "/api/replanejar",
            ];
            if conhecidas.contains(&rota) {
                erro("405 Method Not Allowed", "método não aceito nesta rota")
            } else {
                erro("404 Not Found", "rota não existe neste mapa")
            }
        }
    }
}

/// O mapa de trilha: pergaminho com curvas de nível, montanha nevada,
/// trilha em zigue-zague, barracas nos acampamentos-base e uma
/// bandeirinha por marco (vermelha no caminho crítico). Ao lado, o
/// caderno de campo para atrasar um marco e trocar de cenário.
pub fn pagina() -> String {
    PAGINA.to_string()
}

const PAGINA: &str = r##"<!DOCTYPE html>
<html lang="pt-BR">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>ARA 931 · Planejamento de Longo Prazo — mapa de trilha</title>
<style>
  * { box-sizing: border-box; }
  body { margin:0; background:#e7dcc0; color:#3a2a18;
         font-family: Georgia, "Times New Roman", serif; }
  .mapa { max-width:1180px; margin:18px auto; padding:14px;
    border:2px solid #8a6a3b; outline:1px solid #8a6a3b; outline-offset:5px;
    background:#f3e9d2;
    background-image: repeating-linear-gradient(0deg, transparent, transparent 39px, rgba(180,155,109,.16) 40px),
                      repeating-linear-gradient(90deg, transparent, transparent 39px, rgba(180,155,109,.16) 40px); }
  header { text-align:center; padding:4px 0 2px; }
  h1 { margin:0; font-size:29px; letter-spacing:1px; color:#4a3520; font-variant:small-caps; }
  .slogan { font-style:italic; color:#7a5c33; margin:4px 0 0; }
  .placa { display:inline-block; margin-top:8px; padding:3px 14px;
    border:1px solid #8a6a3b; border-radius:20px; color:#5e431f; font-size:13px;
    background:rgba(255,252,240,.65); }
  main { display:flex; gap:16px; margin-top:14px; flex-wrap:wrap; }
  .trilha { flex:2 1 620px; }
  svg#montanha { width:100%; height:auto; display:block; }
  .caderno { flex:1 1 280px; background:#fffaf0; border:1px solid #c9b183;
    padding:14px 16px; box-shadow:3px 3px 0 rgba(138,106,59,.25);
    background-image: repeating-linear-gradient(0deg, transparent, transparent 25px, rgba(180,155,109,.28) 26px); }
  .caderno h2 { margin:0 0 8px; font-size:16px; color:#5e431f;
    font-variant:small-caps; letter-spacing:1px; border-bottom:1px solid #c9b183;
    padding-bottom:5px; }
  label { display:block; font-size:13px; color:#7a5c33; margin:10px 0 3px; }
  select, input[type=range] { width:100%; }
  select { padding:6px; background:#fffdf4; color:#3a2a18;
    border:1px solid #8a6a3b; font-family:inherit; font-size:15px; }
  .atraso-valor { font-weight:bold; color:#b3312a; }
  button { margin-top:12px; width:100%; padding:9px; cursor:pointer;
    background:#b3312a; color:#fff7e8; border:none; font-family:inherit;
    font-size:15px; font-variant:small-caps; letter-spacing:1px; }
  button:hover { background:#93261f; }
  .cenarios { display:flex; gap:6px; margin-top:8px; }
  .cenarios button { margin-top:0; background:#1f6f6b; font-size:13px; padding:7px 2px; }
  .cenarios button:hover { background:#185653; }
  .cenarios button.ativo { background:#4a3520; }
  #resposta { margin-top:12px; font-size:14px; line-height:1.55;
    background:rgba(255,253,244,.85); border:1px dashed #8a6a3b; padding:10px 12px;
    min-height:76px; white-space:pre-wrap; }
  ol#critico { margin:6px 0 0; padding-left:22px; font-size:14px; line-height:1.7; }
  .folga { color:#7a5c33; font-size:12px; }
  footer { text-align:center; color:#7a5c33; font-size:12.5px; margin-top:14px;
    font-style:italic; }
  .bandeira { cursor:pointer; }
  .bandeira:hover .flamula { stroke:#3a2a18; stroke-width:1.6; }
  text.rotulo { fill:#3a2a18; font-size:13px; font-weight:bold; text-anchor:middle;
    font-family:Georgia, serif; pointer-events:none; }
  text.data { fill:#7a5c33; font-size:11px; text-anchor:middle;
    font-family:Georgia, serif; pointer-events:none; }
</style>
</head>
<body>
<div class="mapa">
  <header>
    <h1>⛺ ARA 931 · Planejamento de Longo Prazo 🏔</h1>
    <p class="slogan">A meta é o cume; os marcos são as bandeirinhas da trilha — e a trilha se adapta ao caminho.</p>
    <span class="placa" id="placa">desenrolando o mapa…</span>
  </header>
  <main>
    <section class="trilha">
      <svg id="montanha" viewBox="0 0 1000 600" role="img"
           aria-label="Mapa de trilha de montanha com acampamentos-base e bandeirinhas de marco"></svg>
    </section>
    <aside class="caderno">
      <h2>Caderno de campo</h2>
      <label for="marco">E se este marco atrasar?</label>
      <select id="marco"></select>
      <label for="atraso">Atraso: <span class="atraso-valor" id="atraso-valor">2 meses</span></label>
      <input type="range" id="atraso" min="0" max="12" step="1" value="2">
      <button id="replanejar" type="button">Replanejar a trilha</button>
      <label>Cenário de durações</label>
      <div class="cenarios">
        <button type="button" data-cenario="otimista">Otimista</button>
        <button type="button" data-cenario="base" class="ativo">Base</button>
        <button type="button" data-cenario="pessimista">Pessimista</button>
      </div>
      <div id="resposta">Clique numa bandeirinha para ver o marco,
ou atrase um marco e veja a trilha se reorganizar.</div>
      <h2 style="margin-top:18px">Caminho crítico</h2>
      <ol id="critico"></ol>
    </aside>
  </main>
  <footer>Mapa desenhado localmente a partir de exemplo/plano.json · caminho crítico (CPM)
  sobre as durações informadas — modelo de brinquedo, não promessa · nada sai desta máquina (127.0.0.1:9310)</footer>
</div>
<script>
"use strict";
var NS = "http://www.w3.org/2000/svg";
var plano = null;
function el(nome, attrs) {
  var e = document.createElementNS(NS, nome);
  for (var k in attrs) e.setAttribute(k, attrs[k]);
  return e;
}
function pontoTrilha(t) {
  return [70 + t * 855, 512 - t * 368 + 26 * Math.sin(t * Math.PI * 2 * 2.5)];
}
function barraca(svg, x, y) {
  var g = el("g", {});
  g.appendChild(el("polygon", {points:(x-17)+","+y+" "+x+","+(y-20)+" "+(x+17)+","+y,
    fill:"#c96f2e", stroke:"#7a3f14", "stroke-width":1.2}));
  g.appendChild(el("polygon", {points:(x-6)+","+y+" "+x+","+(y-11)+" "+(x+6)+","+y,
    fill:"#5e2f0e"}));
  svg.appendChild(g);
}
function desenhar() {
  var svg = document.getElementById("montanha");
  svg.innerHTML = "";
  // Montanha, sombra, neve e morro da frente.
  svg.appendChild(el("polygon", {points:"430,560 925,118 985,560", fill:"#a8b39a"}));
  svg.appendChild(el("polygon", {points:"925,118 985,560 800,560", fill:"#8b9a7d"}));
  svg.appendChild(el("polygon", {points:"925,118 885,175 905,168 920,185 938,165 958,178", fill:"#fbf7ec"}));
  svg.appendChild(el("polygon", {points:"60,560 330,330 560,560", fill:"#bcc7a8", opacity:0.8}));
  // Curvas de nível ao redor do cume.
  [[150,78],[235,122],[330,172],[435,228]].forEach(function (r) {
    svg.appendChild(el("ellipse", {cx:925, cy:150, rx:r[0], ry:r[1], fill:"none",
      stroke:"#b49b6d", "stroke-width":1, "stroke-dasharray":"5 4", opacity:0.65}));
  });
  // Pinheiros da encosta.
  [[120,470],[205,520],[300,455],[385,505],[470,430],[555,480],[640,405],
   [720,450],[805,380],[180,405],[500,360],[680,330]].forEach(function (p) {
    var g = el("g", {fill:"#3d5a3a"});
    g.appendChild(el("polygon", {points:p[0]+","+(p[1]-26)+" "+(p[0]-10)+","+p[1]+" "+(p[0]+10)+","+p[1]}));
    g.appendChild(el("rect", {x:p[0]-2, y:p[1], width:4, height:8, fill:"#6b4a2b"}));
    svg.appendChild(g);
  });
  // A trilha em zigue-zague.
  var pontos = [];
  for (var i = 0; i <= 60; i++) {
    var p = pontoTrilha(i / 60);
    pontos.push(p[0].toFixed(1) + "," + p[1].toFixed(1));
  }
  svg.appendChild(el("polyline", {points:pontos.join(" "), fill:"none",
    stroke:"#7a4a21", "stroke-width":2.6, "stroke-dasharray":"7 5",
    "stroke-linecap":"round"}));
  var pos = {};
  plano.marcos.forEach(function (m) { pos[m.id] = m; });
  // Dependências entre bandeirinhas (vermelho no caminho crítico).
  plano.marcos.forEach(function (m) {
    m.depende_de.forEach(function (dep) {
      var critico = m.critico && pos[dep].critico &&
        plano.caminho_critico.some(function (id, j) {
          return id === dep && plano.caminho_critico[j + 1] === m.id;
        });
      svg.appendChild(el("line", {x1:pos[dep].x, y1:pos[dep].y, x2:m.x, y2:m.y,
        stroke: critico ? "#b3312a" : "#8a6a3b",
        "stroke-width": critico ? 2.2 : 1, opacity:0.55}));
    });
  });
  // Barracas nos acampamentos e bandeirinhas dos marcos.
  plano.marcos.forEach(function (m) {
    if (m.acampamento && m.acampamento !== "Cume") barraca(svg, m.x - 34, m.y + 6);
  });
  plano.marcos.forEach(function (m) {
    var g = el("g", {"class":"bandeira"});
    g.appendChild(el("line", {x1:m.x, y1:m.y, x2:m.x, y2:m.y - 30,
      stroke:"#4a3520", "stroke-width":2}));
    g.appendChild(el("polygon", {"class":"flamula",
      points:m.x+","+(m.y-30)+" "+(m.x+20)+","+(m.y-24)+" "+m.x+","+(m.y-18),
      fill: m.critico ? "#b3312a" : "#1f6f6b"}));
    g.appendChild(el("circle", {cx:m.x, cy:m.y, r:3, fill:"#4a3520"}));
    var rotulo = el("text", {x:m.x, y: m.rotulo_acima ? m.y - 38 : m.y + 17, "class":"rotulo"});
    rotulo.textContent = m.curto;
    g.appendChild(rotulo);
    var data = el("text", {x:m.x, y: m.rotulo_acima ? m.y - 52 : m.y + 31, "class":"data"});
    data.textContent = m.inicio_data + " → " + m.fim_data;
    g.appendChild(data);
    g.addEventListener("click", function () { mostrarMarco(m); });
    svg.appendChild(g);
  });
  var partida = pontoTrilha(0);
  barraca(svg, partida[0] - 6, partida[1] + 14);
  var texto = el("text", {x:partida[0], y:partida[1] + 34, "class":"rotulo"});
  texto.textContent = "Partida " + plano.inicio;
  svg.appendChild(texto);
}
function mostrarMarco(m) {
  document.getElementById("resposta").textContent =
    (m.critico ? "🚩 " : "🏳 ") + m.nome + "\n" +
    m.inicio_data + " → " + m.fim_data + " · " + m.duracao_meses + " mês(es)" +
    " · folga de " + m.folga_meses + " mês(es)" +
    (m.critico ? " (caminho crítico!)" : "") + "\n" +
    "Depende de: " + (m.depende_de.join(", ") || "nada — pode começar na partida") +
    (m.acampamento ? "\n" + m.acampamento : "");
}
function atualizarPainel() {
  document.getElementById("placa").textContent =
    plano.nome + " · " + plano.marcos.length + " marcos · cume em " +
    plano.chegada + " (" + plano.duracao_total_meses + " meses)";
  var sel = document.getElementById("marco");
  var escolhido = sel.value || "equipamentos";
  sel.innerHTML = "";
  plano.marcos.forEach(function (m) {
    var op = document.createElement("option");
    op.value = m.id;
    op.textContent = m.nome + (m.critico ? " ★" : "");
    if (m.id === escolhido) op.selected = true;
    sel.appendChild(op);
  });
  var ol = document.getElementById("critico");
  ol.innerHTML = "";
  plano.caminho_critico.forEach(function (id) {
    var m = plano.marcos.filter(function (x) { return x.id === id; })[0];
    var li = document.createElement("li");
    li.textContent = m.nome + " ";
    var span = document.createElement("span");
    span.className = "folga";
    span.textContent = m.inicio_data + " → " + m.fim_data;
    li.appendChild(span);
    ol.appendChild(li);
  });
  desenhar();
}
fetch("/api/plano").then(function (r) { return r.json(); }).then(function (p) {
  plano = p;
  atualizarPainel();
});
var atraso = document.getElementById("atraso");
atraso.addEventListener("input", function () {
  document.getElementById("atraso-valor").textContent =
    atraso.value + (atraso.value === "1" ? " mês" : " meses");
});
document.getElementById("replanejar").addEventListener("click", function () {
  var marco = document.getElementById("marco").value;
  fetch("/api/replanejar", {method:"POST", headers:{"Content-Type":"application/json"},
    body: JSON.stringify({marco: marco, atraso_meses: Number(atraso.value)})})
  .then(function (r) { return r.json(); }).then(function (resp) {
    var caixa = document.getElementById("resposta");
    if (resp.erro) { caixa.textContent = resp.erro; return; }
    plano = resp.plano;
    atualizarPainel();
    var linhas = resp.deslocados.map(function (d) {
      return "• " + d.id + ": fim +" + d.deslocamento_meses + " mês(es)";
    });
    caixa.textContent =
      "Atraso de " + resp.atraso_meses + " mês(es) em " + resp.marco + ":\n" +
      (linhas.length ? linhas.join("\n") + "\n" : "nenhum marco se move.\n") +
      (resp.absorvido_pela_folga
        ? "Cume continua em " + resp.chegada_depois + " — a folga absorveu o atraso. ⛺"
        : "Cume: " + resp.chegada_antes + " → " + resp.chegada_depois +
          " (" + (resp.impacto_final_meses >= 0 ? "+" : "") +
          resp.impacto_final_meses + " mês(es)). A trilha se adaptou. 🏔");
  });
});
document.querySelectorAll("[data-cenario]").forEach(function (botao) {
  botao.addEventListener("click", function () {
    document.querySelectorAll("[data-cenario]").forEach(function (b) {
      b.classList.remove("ativo");
    });
    botao.classList.add("ativo");
    fetch("/api/planejar", {method:"POST", headers:{"Content-Type":"application/json"},
      body: JSON.stringify({cenario: botao.getAttribute("data-cenario")})})
    .then(function (r) { return r.json(); }).then(function (p) {
      plano = p;
      atualizarPainel();
      document.getElementById("resposta").textContent =
        "Cenário " + botao.getAttribute("data-cenario") + ": cume em " + p.chegada +
        " (" + p.duracao_total_meses + " meses).\nCaminho crítico: " +
        p.caminho_critico.join(" → ");
    });
  });
});
</script>
</body>
</html>
"##;
