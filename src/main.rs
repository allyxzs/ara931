//! CLI do ARA 931 · Planejamento de Longo Prazo: demo, planejar,
//! replanejar, cenarios, marcos, grafico, serve, --version/--help.

use std::process::ExitCode;

use ara931::exemplo::plano_exemplo;
use ara931::grafico::grafico_svg;
use ara931::plano::{
    data_curta, duracao_legivel, relatorio_demo, relatorio_plano, relatorio_replanejamento, Plano,
};
use ara931::web::{servir, PORTA_PADRAO};

const VERSAO: &str = "ara931 1.0.0";

const AJUDA: &str = "\
ARA 931 · Planejamento de Longo Prazo — a meta é o cume
Planos de meses e anos decompostos em marcos com dependências:
caminho crítico (CPM), folga de cada marco, replanejamento quando
um marco atrasa e cenários otimista/base/pessimista. Modelo de
brinquedo sobre as durações informadas — não é promessa.

Uso:
  ara931 demo                          mapa de trilha de demonstração
  ara931 planejar [plano.json]         agenda o plano (padrão: exemplo)
  ara931 replanejar <marco> <meses>    atrasa um marco e mostra a
                                       propagação (meses negativos
                                       adiantam)
  ara931 cenarios [plano.json]         otimista, base e pessimista
  ara931 marcos [plano.json]           lista os marcos e dependências
  ara931 grafico [saida.svg]           gera o mapa de trilha em SVG
                                       (padrão: assets/grafico.svg)
  ara931 serve [porta]                 mapa interativo em http://127.0.0.1:9310/
  ara931 --version                     versão
  ara931 --help                        esta ajuda

Opções:
  --arquivo caminho   usa este plano JSON em vez do exemplo
                      (vale para planejar, replanejar, cenarios,
                      marcos e grafico)

Formato do plano (JSON, veja exemplo/plano.json):
  {\"nome\": \"...\", \"meta\": \"...\", \"inicio\": \"2027-01\",
   \"marcos\": [{\"id\": \"curso\", \"nome\": \"...\", \"duracao_meses\": 9,
               \"otimista_meses\": 8, \"pessimista_meses\": 11,
               \"depende_de\": [], \"acampamento\": \"\"}]}

Exemplos:
  ara931 planejar exemplo/plano.json
  ara931 replanejar equipamentos 2
  ara931 replanejar poupanca 3
  ara931 cenarios

Nada sai da sua máquina: o servidor escuta só em 127.0.0.1 e não há rede,
contas nem telemetria. Sem crates externas — só a stdlib do Rust.";

fn erro(msg: &str) -> ExitCode {
    eprintln!("erro: {}", msg);
    ExitCode::from(2)
}

/// Separa posicionais de `--arquivo X`.
fn analisar_args(args: &[String]) -> Result<(Vec<String>, Option<String>), String> {
    let mut pos: Vec<String> = Vec::new();
    let mut arquivo: Option<String> = None;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--arquivo" => {
                i += 1;
                arquivo = Some(
                    args.get(i)
                        .ok_or("--arquivo precisa de um caminho")?
                        .clone(),
                );
            }
            outro => pos.push(outro.to_string()),
        }
        i += 1;
    }
    Ok((pos, arquivo))
}

/// Carrega o plano do arquivo dado ou o exemplo embutido.
fn carregar(arquivo: &Option<String>) -> Result<Plano, String> {
    match arquivo {
        None => Ok(plano_exemplo()),
        Some(caminho) => {
            let texto = std::fs::read_to_string(caminho)
                .map_err(|e| format!("não consegui ler '{}': {}", caminho, e))?;
            Plano::de_json(&texto)
        }
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let comando = args.first().map(|s| s.as_str()).unwrap_or("--help");
    let resto = if args.is_empty() { &[][..] } else { &args[1..] };

    match comando {
        "--help" | "-h" | "help" => {
            println!("{}", AJUDA);
            ExitCode::SUCCESS
        }
        "--version" | "-V" | "version" => {
            println!("{}", VERSAO);
            ExitCode::SUCCESS
        }
        "demo" => {
            print!("{}", relatorio_demo(&plano_exemplo()));
            ExitCode::SUCCESS
        }
        "serve" => {
            let porta = match resto.first() {
                None => PORTA_PADRAO,
                Some(v) => match v.parse::<u16>() {
                    Ok(p) => p,
                    Err(_) => return erro(&format!("porta inválida: '{}'", v)),
                },
            };
            match servir(porta) {
                Ok(()) => ExitCode::SUCCESS,
                Err(e) => erro(&format!("não consegui subir o servidor: {}", e)),
            }
        }
        "planejar" | "replanejar" | "cenarios" | "marcos" | "grafico" => {
            let (pos, arquivo) = match analisar_args(resto) {
                Ok(v) => v,
                Err(e) => return erro(&e),
            };
            // Em planejar/cenarios/marcos, um posicional solto é o arquivo;
            // em grafico, é a saída; em replanejar, são marco e meses.
            let arquivo = if matches!(comando, "planejar" | "cenarios" | "marcos")
                && arquivo.is_none()
                && !pos.is_empty()
            {
                Some(pos[0].clone())
            } else {
                arquivo
            };
            let plano = match carregar(&arquivo) {
                Ok(p) => p,
                Err(e) => return erro(&e),
            };
            match comando {
                "planejar" => {
                    print!("{}", relatorio_plano(&plano, &plano.agendar()));
                    ExitCode::SUCCESS
                }
                "replanejar" => {
                    if pos.len() != 2 {
                        return erro("uso: ara931 replanejar <marco> <meses de atraso>");
                    }
                    let atraso: i64 = match pos[1].parse() {
                        Ok(v) => v,
                        Err(_) => {
                            return erro(&format!("atraso inválido (meses inteiros): '{}'", pos[1]))
                        }
                    };
                    match plano.replanejar(&pos[0], atraso) {
                        Ok(r) => {
                            print!("{}", relatorio_replanejamento(&plano, &r));
                            ExitCode::SUCCESS
                        }
                        Err(e) => erro(&e),
                    }
                }
                "cenarios" => {
                    println!(
                        "Cenários de '{}' (partida {}):",
                        plano.nome,
                        data_curta(plano.inicio, 0)
                    );
                    for c in plano.cenarios() {
                        println!(
                            "  {:<11} chegada {} · {} · caminho crítico: {}",
                            c.nome,
                            data_curta(plano.inicio, c.duracao_total),
                            duracao_legivel(c.duracao_total),
                            c.caminho_critico.join(" → ")
                        );
                    }
                    println!("Modelo de brinquedo sobre as durações informadas — não é promessa.");
                    ExitCode::SUCCESS
                }
                "marcos" => {
                    let resultado = plano.agendar();
                    println!(
                        "{} — {} marcos, partida {}",
                        plano.nome,
                        plano.marcos.len(),
                        data_curta(plano.inicio, 0)
                    );
                    for m in &plano.marcos {
                        let a = resultado.de(&m.id).unwrap();
                        println!(
                            "  {:<14} {:<38} {} · {} → {} · folga {} mês(es){}",
                            m.id,
                            m.nome,
                            duracao_legivel(m.duracao_meses),
                            data_curta(plano.inicio, a.inicio),
                            data_curta(plano.inicio, a.fim),
                            a.folga,
                            if a.critico { " · ★ crítico" } else { "" }
                        );
                    }
                    ExitCode::SUCCESS
                }
                "grafico" => {
                    let saida = pos
                        .first()
                        .cloned()
                        .unwrap_or_else(|| "assets/grafico.svg".to_string());
                    match std::fs::write(&saida, grafico_svg(&plano, &plano.agendar())) {
                        Ok(()) => {
                            println!("mapa de trilha gravado em {}", saida);
                            ExitCode::SUCCESS
                        }
                        Err(e) => erro(&format!("não consegui gravar '{}': {}", saida, e)),
                    }
                }
                _ => unreachable!(),
            }
        }
        outro => erro(&format!(
            "comando desconhecido: '{}' (tente ara931 --help)",
            outro
        )),
    }
}
