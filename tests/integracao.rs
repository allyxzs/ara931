//! Testes de integração do ARA 931: núcleo CPM, demo, API e mapa.

use ara931::exemplo::plano_exemplo;
use ara931::grafico::grafico_svg;
use ara931::json::{analisar, demo_json, plano_json};
use ara931::plano::{data_curta, data_iso, duracao_legivel, relatorio_demo, Plano};
use ara931::web::{pagina, rotear};

#[test]
fn exemplo_ancoras_do_cronograma() {
    let plano = plano_exemplo();
    assert_eq!(plano.marcos.len(), 10);
    assert_eq!(plano.inicio, (2027, 1));
    let r = plano.agendar();
    assert_eq!(r.duracao_total, 26);
    assert_eq!(data_iso(plano.inicio, r.duracao_total), "2029-03");
    assert_eq!(
        r.caminho_critico,
        vec!["curso", "plano", "local", "reforma", "equipe", "abertura"]
    );
    // Início/fim mais cedo de marcos-chave.
    assert_eq!((r.de("curso").unwrap().inicio, r.de("curso").unwrap().fim), (0, 9));
    assert_eq!((r.de("local").unwrap().inicio, r.de("local").unwrap().fim), (13, 16));
    assert_eq!((r.de("abertura").unwrap().inicio, r.de("abertura").unwrap().fim), (25, 26));
}

#[test]
fn folgas_e_criticos() {
    let r = plano_exemplo().agendar();
    assert_eq!(r.de("poupanca").unwrap().folga, 1);
    assert_eq!(r.de("equipamentos").unwrap().folga, 2);
    assert_eq!(r.de("licencas").unwrap().folga, 4);
    assert_eq!(r.de("cardapio").unwrap().folga, 3);
    for id in ["curso", "plano", "local", "reforma", "equipe", "abertura"] {
        assert!(r.de(id).unwrap().critico, "{} devia ser crítico", id);
        assert_eq!(r.de(id).unwrap().folga, 0);
    }
    for id in ["poupanca", "equipamentos", "licencas", "cardapio"] {
        assert!(!r.de(id).unwrap().critico, "{} não devia ser crítico", id);
    }
    // Mais tarde = mais cedo + folga, para todos.
    for a in &r.itens {
        assert_eq!(a.inicio_tarde, a.inicio + a.folga);
        assert_eq!(a.fim_tarde, a.fim + a.folga);
    }
}

#[test]
fn dependencias_mandam_no_inicio() {
    // Marco só começa quando TODAS as dependências terminam.
    let plano = Plano::de_json(
        r#"{"nome":"T","inicio":"2030-06","marcos":[
          {"id":"a","duracao_meses":5,"depende_de":[]},
          {"id":"b","duracao_meses":2,"depende_de":[]},
          {"id":"c","duracao_meses":3,"depende_de":["a","b"]}]}"#,
    )
    .unwrap();
    let r = plano.agendar();
    assert_eq!(r.de("c").unwrap().inicio, 5);
    assert_eq!(r.duracao_total, 8);
    assert_eq!(r.caminho_critico, vec!["a", "c"]);
    assert_eq!(r.de("b").unwrap().folga, 3);
    assert_eq!(data_curta(plano.inicio, 8), "fev/2031");
}

#[test]
fn atraso_absorvido_pela_folga() {
    let plano = plano_exemplo();
    // Equipamentos tem 2 meses de folga: atrasar 2 não move o cume.
    let r = plano.replanejar("equipamentos", 2).unwrap();
    assert_eq!(r.impacto_final, 0);
    assert_eq!(r.depois.duracao_total, 26);
    let ids: Vec<&str> = r.deslocados.iter().map(|d| d.id.as_str()).collect();
    assert_eq!(ids, vec!["equipamentos", "cardapio"]);
    // Atrasar 3 estoura a folga e empurra o cume em 1.
    let r = plano.replanejar("equipamentos", 3).unwrap();
    assert_eq!(r.impacto_final, 1);
    assert_eq!(r.depois.duracao_total, 27);
}

#[test]
fn atraso_propaga_pelas_dependencias() {
    let plano = plano_exemplo();
    // Poupança tem 1 mês de folga: atrasar 3 propaga 2 para o cume.
    let r = plano.replanejar("poupanca", 3).unwrap();
    assert_eq!(r.impacto_final, 2);
    assert_eq!(r.depois.duracao_total, 28);
    assert_eq!(data_iso(plano.inicio, r.depois.duracao_total), "2029-05");
    assert_eq!(r.deslocados.len(), 8);
    let local = r.deslocados.iter().find(|d| d.id == "local").unwrap();
    assert_eq!((local.fim_antes, local.fim_depois), (16, 18));
    // Atraso em marco crítico propaga inteiro.
    let r = plano.replanejar("reforma", 2).unwrap();
    assert_eq!(r.impacto_final, 2);
    let ids: Vec<&str> = r.deslocados.iter().map(|d| d.id.as_str()).collect();
    assert_eq!(ids, vec!["reforma", "equipe", "abertura"]);
}

#[test]
fn adiantar_e_erros_de_replanejamento() {
    let plano = plano_exemplo();
    // Adiantar marco crítico em 2 meses antecipa o cume em 2.
    let r = plano.replanejar("reforma", -2).unwrap();
    assert_eq!(r.impacto_final, -2);
    assert_eq!(r.depois.duracao_total, 24);
    assert!(plano.replanejar("inexistente", 1).is_err());
    // Duração não pode baixar de 1 mês.
    assert!(plano.replanejar("abertura", -1).is_err());
}

#[test]
fn cenarios_otimista_base_pessimista() {
    let plano = plano_exemplo();
    let cenarios = plano.cenarios();
    let totais: Vec<i64> = cenarios.iter().map(|c| c.duracao_total).collect();
    assert_eq!(totais, vec![21, 26, 37]);
    assert_eq!(data_iso(plano.inicio, cenarios[0].duracao_total), "2028-10");
    assert_eq!(data_iso(plano.inicio, cenarios[2].duracao_total), "2030-02");
    assert!(plano.duracoes_cenario("maluco").is_err());
    // Sem otimista/pessimista informados: -25% / +25% para cima.
    let simples = Plano::de_json(
        r#"{"nome":"T","inicio":"2030-01","marcos":[{"id":"a","duracao_meses":8}]}"#,
    )
    .unwrap();
    assert_eq!(simples.cenarios()[0].duracao_total, 6);
    assert_eq!(simples.cenarios()[2].duracao_total, 10);
}

#[test]
fn ciclo_e_validacoes() {
    let ciclo = Plano::de_json(
        r#"{"nome":"T","inicio":"2030-01","marcos":[
          {"id":"a","duracao_meses":1,"depende_de":["c"]},
          {"id":"b","duracao_meses":1,"depende_de":["a"]},
          {"id":"c","duracao_meses":1,"depende_de":["b"]}]}"#,
    )
    .unwrap_err();
    assert!(ciclo.contains("ciclo"), "{}", ciclo);
    // Dependência inexistente, id repetido, duração zero, auto-dependência.
    assert!(Plano::de_json(
        r#"{"inicio":"2030-01","marcos":[{"id":"a","duracao_meses":1,"depende_de":["x"]}]}"#
    )
    .is_err());
    assert!(Plano::de_json(
        r#"{"inicio":"2030-01","marcos":[{"id":"a","duracao_meses":1},{"id":"a","duracao_meses":2}]}"#
    )
    .is_err());
    assert!(Plano::de_json(
        r#"{"inicio":"2030-01","marcos":[{"id":"a","duracao_meses":0}]}"#
    )
    .is_err());
    assert!(Plano::de_json(
        r#"{"inicio":"2030-01","marcos":[{"id":"a","duracao_meses":1,"depende_de":["a"]}]}"#
    )
    .is_err());
    assert!(Plano::de_json(r#"{"inicio":"2030-13","marcos":[{"id":"a","duracao_meses":1}]}"#).is_err());
    assert!(Plano::de_json(r#"{"inicio":"2030-01","marcos":[]}"#).is_err());
    assert!(Plano::de_json("não é json").is_err());
}

#[test]
fn json_analisador_escapes_e_numeros() {
    let v = analisar(r#"{"a":"São \u00e9 \"x\"","b":[1,-2,3.5],"c":true,"d":null}"#).unwrap();
    assert_eq!(v.get("a").unwrap().texto().unwrap(), "São é \"x\"");
    assert_eq!(v.get("b").unwrap().lista().unwrap()[1].inteiro(), Some(-2));
    assert_eq!(v.get("b").unwrap().lista().unwrap()[2].inteiro(), None);
    assert!(analisar("{} sobra").is_err());
    assert!(analisar("{\"a\":}").is_err());
}

#[test]
fn datas_e_duracoes_legiveis() {
    assert_eq!(data_iso((2027, 1), 0), "2027-01");
    assert_eq!(data_iso((2027, 1), 26), "2029-03");
    assert_eq!(data_curta((2027, 12), 1), "jan/2028");
    assert_eq!(duracao_legivel(1), "1 mês");
    assert_eq!(duracao_legivel(12), "12 meses (1 ano)");
    assert_eq!(duracao_legivel(26), "26 meses (2 anos e 2 meses)");
    assert_eq!(duracao_legivel(37), "37 meses (3 anos e 1 mês)");
}

#[test]
fn relatorio_demo_contem_valores() {
    let texto = relatorio_demo(&plano_exemplo());
    for trecho in [
        "10 marcos · chegada ao cume: mar/2029 (26 meses (2 anos e 2 meses))",
        "curso → plano → local → reforma → equipe → abertura",
        "otimista    chegada out/2028",
        "pessimista  chegada fev/2030",
        "o atraso foi absorvido pela folga",
        "Chegada ao cume: mar/2029 → mai/2029",
        "Modelo de brinquedo",
    ] {
        assert!(texto.contains(trecho), "faltou '{}' em:\n{}", trecho, texto);
    }
    // Demo determinística.
    assert_eq!(texto, relatorio_demo(&plano_exemplo()));
}

#[test]
fn json_da_demo_e_do_plano() {
    let plano = plano_exemplo();
    let demo = demo_json(&plano);
    assert!(demo.contains("\"duracao_total_meses\":26"), "{}", demo);
    assert!(demo.contains("\"chegada\":\"2029-03\""));
    assert!(demo.contains("\"impacto_final_meses\":0"));
    assert!(demo.contains("\"nova_chegada\":\"2029-05\""));
    let inteiro = plano_json(&plano, &plano.agendar());
    assert!(inteiro.contains("\"id\":\"abertura\""));
    assert!(inteiro.contains("\"critico\":true"));
    assert!(inteiro.contains("\"folga_meses\":4"));
    assert!(inteiro.contains("\"acampamento\":\"Acampamento-base\""));
}

#[test]
fn api_health_demo_e_plano() {
    let (status, _, corpo) = rotear("GET", "/api/health", "");
    assert_eq!(status, "200 OK");
    assert!(corpo.contains("\"ok\":true"));
    assert!(corpo.contains("\"agente\":\"ara931\""));
    assert!(corpo.contains("\"porta\":9310"));

    let (status, _, corpo) = rotear("GET", "/api/demo", "");
    assert_eq!(status, "200 OK");
    assert!(corpo.contains("\"duracao_total_meses\":26"));

    let (status, _, corpo) = rotear("GET", "/api/plano", "");
    assert_eq!(status, "200 OK");
    assert!(corpo.contains("\"caminho_critico\":[\"curso\",\"plano\""));
}

#[test]
fn api_planejar_cenario_e_plano_proprio() {
    let (status, _, corpo) = rotear("POST", "/api/planejar", "{\"cenario\":\"pessimista\"}");
    assert_eq!(status, "200 OK");
    assert!(corpo.contains("\"duracao_total_meses\":37"), "{}", corpo);
    assert!(corpo.contains("\"chegada\":\"2030-02\""));

    let (status, _, corpo) = rotear("POST", "/api/planejar", "");
    assert_eq!(status, "200 OK");
    assert!(corpo.contains("\"duracao_total_meses\":26"));

    // Plano próprio no corpo é agendado de verdade.
    let proprio = r#"{"nome":"Meu plano","inicio":"2031-01","marcos":[
        {"id":"a","duracao_meses":3},{"id":"b","duracao_meses":4,"depende_de":["a"]}]}"#;
    let (status, _, corpo) = rotear("POST", "/api/planejar", proprio);
    assert_eq!(status, "200 OK");
    assert!(corpo.contains("\"duracao_total_meses\":7"), "{}", corpo);
    assert!(corpo.contains("\"chegada\":\"2031-08\""));
}

#[test]
fn api_replanejar_absorvido_e_propagado() {
    let (status, _, corpo) = rotear(
        "POST",
        "/api/replanejar",
        "{\"marco\":\"equipamentos\",\"atraso_meses\":2}",
    );
    assert_eq!(status, "200 OK");
    assert!(corpo.contains("\"impacto_final_meses\":0"), "{}", corpo);
    assert!(corpo.contains("\"absorvido_pela_folga\":true"));

    let (status, _, corpo) = rotear(
        "POST",
        "/api/replanejar",
        "{\"marco\":\"poupanca\",\"atraso_meses\":3}",
    );
    assert_eq!(status, "200 OK");
    assert!(corpo.contains("\"impacto_final_meses\":2"));
    assert!(corpo.contains("\"chegada_depois\":\"2029-05\""));
    assert!(corpo.contains("\"id\":\"local\",\"fim_antes_meses\":16,\"fim_depois_meses\":18"));
}

#[test]
fn api_erros_400_404_405() {
    assert_eq!(rotear("POST", "/api/replanejar", "{}").0, "400 Bad Request");
    assert_eq!(rotear("POST", "/api/replanejar", "não json").0, "400 Bad Request");
    assert_eq!(
        rotear("POST", "/api/replanejar", "{\"marco\":\"x\",\"atraso_meses\":1}").0,
        "404 Not Found"
    );
    assert_eq!(
        rotear("POST", "/api/planejar", "{\"cenario\":\"maluco\"}").0,
        "400 Bad Request"
    );
    assert_eq!(rotear("GET", "/api/nada", "").0, "404 Not Found");
    assert_eq!(rotear("DELETE", "/api/health", "").0, "405 Method Not Allowed");
    assert_eq!(rotear("GET", "/api/replanejar", "").0, "405 Method Not Allowed");
}

#[test]
fn grafico_deterministico_e_com_ancoras() {
    let plano = plano_exemplo();
    let a = grafico_svg(&plano, &plano.agendar());
    let b = grafico_svg(&plano, &plano.agendar());
    assert_eq!(a, b);
    assert!(a.starts_with("<svg"));
    assert!(a.contains("10 marcos · 26 meses até o cume (mar/2029)"));
    assert!(a.contains("caminho crítico: curso → plano → local → reforma → equipe → abertura"));
    assert!(a.contains(">Abertura</text>"));
    assert!(a.contains("Partida jan/2027"));
}

#[test]
fn pagina_e_mapa_offline() {
    let html = pagina();
    assert!(html.contains("Planejamento de Longo Prazo"));
    assert!(html.contains("/api/plano"));
    assert!(html.contains("/api/replanejar"));
    assert!(html.contains("/api/planejar"));
    assert!(html.contains("Caderno de campo"));
    // Nada de rede externa: sem CDN, sem fonte de fora. (O namespace
    // do SVG, www.w3.org, é só um identificador — nada é baixado.)
    assert!(!html.contains("https://"), "página não pode ter URL externa");
    assert!(!html.contains("src=\"http"), "página não pode carregar recurso externo");
    assert!(!html.contains("href=\"http"), "página não pode carregar recurso externo");
    let (status, tipo, _) = rotear("GET", "/", "");
    assert_eq!(status, "200 OK");
    assert!(tipo.starts_with("text/html"));
}
