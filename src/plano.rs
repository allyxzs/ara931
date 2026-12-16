//! Núcleo do ARA 931: meta de longo prazo decomposta em marcos com
//! duração em meses e dependências, agendada pelo método do caminho
//! crítico (CPM). Determinístico, só inteiros (meses), sem relógio:
//! o início é uma data fixa do plano (`inicio`, formato `AAAA-MM`).
//!
//! As datas calculadas são um modelo de brinquedo sobre as durações
//! informadas: servem para enxergar dependências, folgas e o efeito de
//! um atraso — não são promessa de que a vida obedeça ao cronograma.

use std::collections::BTreeMap;

use crate::json::{analisar, Json};

/// Um marco da trilha: uma etapa com duração e pré-requisitos.
#[derive(Debug, Clone, PartialEq)]
pub struct Marco {
    pub id: String,
    pub nome: String,
    /// Rótulo curto para a bandeirinha no mapa.
    pub curto: String,
    pub duracao_meses: i64,
    pub otimista_meses: Option<i64>,
    pub pessimista_meses: Option<i64>,
    pub depende_de: Vec<String>,
    /// Nome do acampamento (barraca no mapa) ou vazio.
    pub acampamento: String,
}

/// O plano inteiro: meta, mês de partida e marcos.
#[derive(Debug, Clone, PartialEq)]
pub struct Plano {
    pub nome: String,
    pub meta: String,
    /// (ano, mês 1–12) da partida; o mês 0 do cronograma.
    pub inicio: (i64, i64),
    pub marcos: Vec<Marco>,
}

/// Onde um marco cai no cronograma calculado.
#[derive(Debug, Clone, PartialEq)]
pub struct Agendado {
    pub id: String,
    pub duracao: i64,
    /// Início/fim mais cedo, em meses desde a partida.
    pub inicio: i64,
    pub fim: i64,
    /// Início/fim mais tarde sem atrasar a chegada.
    pub inicio_tarde: i64,
    pub fim_tarde: i64,
    /// Folga total: quanto pode escorregar sem empurrar a chegada.
    pub folga: i64,
    pub critico: bool,
}

/// Cronograma calculado de um plano (ou de um cenário/atraso dele).
#[derive(Debug, Clone, PartialEq)]
pub struct Resultado {
    pub duracao_total: i64,
    /// Na mesma ordem dos marcos do plano.
    pub itens: Vec<Agendado>,
    /// Ids do caminho crítico, da partida ao cume.
    pub caminho_critico: Vec<String>,
}

impl Resultado {
    pub fn de(&self, id: &str) -> Option<&Agendado> {
        self.itens.iter().find(|a| a.id == id)
    }
}

/// Um cenário de durações (otimista, base ou pessimista).
#[derive(Debug, Clone, PartialEq)]
pub struct Cenario {
    pub nome: String,
    pub duracao_total: i64,
    pub caminho_critico: Vec<String>,
    pub resultado: Resultado,
}

/// Um marco cujo fim se moveu num replanejamento.
#[derive(Debug, Clone, PartialEq)]
pub struct Deslocado {
    pub id: String,
    pub fim_antes: i64,
    pub fim_depois: i64,
}

/// O efeito de atrasar (ou adiantar) um marco: propagação pelas
/// dependências, absorção pela folga e impacto na chegada.
#[derive(Debug, Clone, PartialEq)]
pub struct Replanejamento {
    pub marco: String,
    pub atraso: i64,
    pub antes: Resultado,
    pub depois: Resultado,
    /// Meses que a chegada anda (0 = atraso absorvido pela folga).
    pub impacto_final: i64,
    pub deslocados: Vec<Deslocado>,
}

const MESES: [&str; 12] = [
    "jan", "fev", "mar", "abr", "mai", "jun", "jul", "ago", "set", "out", "nov", "dez",
];

/// `AAAA-MM` do mês `deslocamento` meses depois da partida.
pub fn data_iso(inicio: (i64, i64), deslocamento: i64) -> String {
    let total = inicio.0 * 12 + (inicio.1 - 1) + deslocamento;
    format!("{:04}-{:02}", total.div_euclid(12), total.rem_euclid(12) + 1)
}

/// `jan/2027` do mês `deslocamento` meses depois da partida.
pub fn data_curta(inicio: (i64, i64), deslocamento: i64) -> String {
    let total = inicio.0 * 12 + (inicio.1 - 1) + deslocamento;
    format!(
        "{}/{}",
        MESES[total.rem_euclid(12) as usize],
        total.div_euclid(12)
    )
}

/// `26 meses (2 anos e 2 meses)` — duração legível em português.
pub fn duracao_legivel(meses: i64) -> String {
    let anos = meses / 12;
    let resto = meses % 12;
    let parte_meses = if meses == 1 {
        "1 mês".to_string()
    } else {
        format!("{} meses", meses)
    };
    if anos == 0 {
        return parte_meses;
    }
    let parte_anos = if anos == 1 {
        "1 ano".to_string()
    } else {
        format!("{} anos", anos)
    };
    if resto == 0 {
        format!("{} ({})", parte_meses, parte_anos)
    } else if resto == 1 {
        format!("{} ({} e 1 mês)", parte_meses, parte_anos)
    } else {
        format!("{} ({} e {} meses)", parte_meses, parte_anos, resto)
    }
}

fn campo_texto(obj: &Json, campo: &str) -> Option<String> {
    obj.get(campo).and_then(|v| v.texto()).map(|s| s.to_string())
}

fn campo_inteiro(obj: &Json, campo: &str) -> Option<i64> {
    obj.get(campo).and_then(|v| v.inteiro())
}

impl Plano {
    /// Lê um plano do texto JSON (formato de `exemplo/plano.json`).
    pub fn de_json(texto: &str) -> Result<Plano, String> {
        let valor = analisar(texto)?;
        Plano::de_valor(&valor)
    }

    /// Lê um plano de um valor JSON já analisado (corpo de POST).
    pub fn de_valor(valor: &Json) -> Result<Plano, String> {
        let nome = campo_texto(valor, "nome").unwrap_or_else(|| "Plano sem nome".to_string());
        let meta = campo_texto(valor, "meta").unwrap_or_default();
        let inicio_txt = campo_texto(valor, "inicio")
            .ok_or("plano sem campo \"inicio\" (formato AAAA-MM)")?;
        let inicio = analisar_inicio(&inicio_txt)?;
        let lista = valor
            .get("marcos")
            .and_then(|v| v.lista())
            .ok_or("plano sem campo \"marcos\" (lista)")?;
        let mut marcos = Vec::new();
        for (i, item) in lista.iter().enumerate() {
            let id = campo_texto(item, "id")
                .ok_or_else(|| format!("marco {} sem campo \"id\"", i + 1))?;
            let nome_m = campo_texto(item, "nome").unwrap_or_else(|| id.clone());
            let curto = campo_texto(item, "curto").unwrap_or_else(|| nome_m.clone());
            let duracao = campo_inteiro(item, "duracao_meses")
                .ok_or_else(|| format!("marco '{}' sem \"duracao_meses\" inteiro", id))?;
            let depende_de = match item.get("depende_de") {
                None => Vec::new(),
                Some(v) => v
                    .lista()
                    .ok_or_else(|| format!("\"depende_de\" de '{}' não é uma lista", id))?
                    .iter()
                    .map(|d| {
                        d.texto()
                            .map(|s| s.to_string())
                            .ok_or_else(|| format!("dependência de '{}' não é texto", id))
                    })
                    .collect::<Result<Vec<String>, String>>()?,
            };
            marcos.push(Marco {
                id,
                nome: nome_m,
                curto,
                duracao_meses: duracao,
                otimista_meses: campo_inteiro(item, "otimista_meses"),
                pessimista_meses: campo_inteiro(item, "pessimista_meses"),
                depende_de,
                acampamento: campo_texto(item, "acampamento").unwrap_or_default(),
            });
        }
        let plano = Plano { nome, meta, inicio, marcos };
        plano.validar()?;
        Ok(plano)
    }

    /// Ids únicos, durações positivas, dependências existentes e sem
    /// ciclo (uma trilha que volta para si mesma não chega ao cume).
    pub fn validar(&self) -> Result<(), String> {
        if self.marcos.is_empty() {
            return Err("plano sem nenhum marco".to_string());
        }
        let mut vistos: Vec<&str> = Vec::new();
        for m in &self.marcos {
            if m.id.trim().is_empty() {
                return Err("marco com id vazio".to_string());
            }
            if vistos.contains(&m.id.as_str()) {
                return Err(format!("id de marco repetido: '{}'", m.id));
            }
            vistos.push(&m.id);
            if m.duracao_meses < 1 {
                return Err(format!(
                    "marco '{}' com duracao_meses {} (mínimo 1)",
                    m.id, m.duracao_meses
                ));
            }
            for (campo, valor) in [
                ("otimista_meses", m.otimista_meses),
                ("pessimista_meses", m.pessimista_meses),
            ] {
                if let Some(v) = valor {
                    if v < 1 {
                        return Err(format!("marco '{}' com {} {} (mínimo 1)", m.id, campo, v));
                    }
                }
            }
            if m.depende_de.iter().any(|d| d == &m.id) {
                return Err(format!("marco '{}' depende de si mesmo", m.id));
            }
        }
        for m in &self.marcos {
            for d in &m.depende_de {
                if self.marco(d).is_none() {
                    return Err(format!(
                        "marco '{}' depende de '{}', que não existe no plano",
                        m.id, d
                    ));
                }
            }
        }
        self.ordem_topologica()?;
        Ok(())
    }

    pub fn marco(&self, id: &str) -> Option<&Marco> {
        self.marcos.iter().find(|m| m.id == id)
    }

    /// Ordem em que os marcos podem ser executados (dependências antes
    /// dos dependentes). Empates resolvidos pela ordem do arquivo, para
    /// o resultado ser determinístico. Erro nomeia o ciclo encontrado.
    pub fn ordem_topologica(&self) -> Result<Vec<String>, String> {
        let mut prontos: Vec<String> = Vec::new();
        let mut restantes: Vec<&Marco> = self.marcos.iter().collect();
        while !restantes.is_empty() {
            let pos = restantes.iter().position(|m| {
                m.depende_de.iter().all(|d| prontos.contains(d))
            });
            match pos {
                Some(i) => {
                    let m = restantes.remove(i);
                    prontos.push(m.id.clone());
                }
                None => {
                    let ciclo = self.achar_ciclo(&restantes);
                    return Err(format!(
                        "ciclo de dependências: {} (nenhum deles pode começar)",
                        ciclo.join(" → ")
                    ));
                }
            }
        }
        Ok(prontos)
    }

    fn achar_ciclo(&self, restantes: &[&Marco]) -> Vec<String> {
        // Segue dependências dentro do conjunto travado até repetir.
        let mut caminho: Vec<String> = vec![restantes[0].id.clone()];
        loop {
            let atual = caminho.last().unwrap().clone();
            let marco = self.marco(&atual).unwrap();
            let proximo = marco
                .depende_de
                .iter()
                .find(|d| restantes.iter().any(|m| &m.id == *d))
                .cloned();
            match proximo {
                Some(p) => {
                    if let Some(i) = caminho.iter().position(|c| c == &p) {
                        let mut ciclo = caminho[i..].to_vec();
                        ciclo.push(p);
                        return ciclo;
                    }
                    caminho.push(p);
                }
                None => return caminho,
            }
        }
    }

    /// Agenda com as durações base de cada marco.
    pub fn agendar(&self) -> Resultado {
        let duracoes: BTreeMap<String, i64> = self
            .marcos
            .iter()
            .map(|m| (m.id.clone(), m.duracao_meses))
            .collect();
        self.agendar_com(&duracoes)
    }

    /// CPM completo com durações dadas: passagem para frente (mais
    /// cedo), passagem para trás (mais tarde), folga e caminho crítico.
    pub fn agendar_com(&self, duracoes: &BTreeMap<String, i64>) -> Resultado {
        let ordem = self.ordem_topologica().expect("plano validado");
        let mut cedo: BTreeMap<String, (i64, i64)> = BTreeMap::new();
        for id in &ordem {
            let m = self.marco(id).unwrap();
            let inicio = m
                .depende_de
                .iter()
                .map(|d| cedo[d].1)
                .max()
                .unwrap_or(0);
            cedo.insert(id.clone(), (inicio, inicio + duracoes[id]));
        }
        let total = cedo.values().map(|(_, fim)| *fim).max().unwrap_or(0);
        // Quem depende de quem (arestas invertidas) para a volta.
        let mut dependentes: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for m in &self.marcos {
            for d in &m.depende_de {
                dependentes.entry(d.clone()).or_default().push(m.id.clone());
            }
        }
        let mut tarde: BTreeMap<String, (i64, i64)> = BTreeMap::new();
        for id in ordem.iter().rev() {
            let fim = dependentes
                .get(id)
                .map(|ds| ds.iter().map(|d| tarde[d].0).min().unwrap())
                .unwrap_or(total);
            tarde.insert(id.clone(), (fim - duracoes[id], fim));
        }
        let itens: Vec<Agendado> = self
            .marcos
            .iter()
            .map(|m| {
                let (inicio, fim) = cedo[&m.id];
                let (inicio_tarde, fim_tarde) = tarde[&m.id];
                let folga = inicio_tarde - inicio;
                Agendado {
                    id: m.id.clone(),
                    duracao: duracoes[&m.id],
                    inicio,
                    fim,
                    inicio_tarde,
                    fim_tarde,
                    folga,
                    critico: folga == 0,
                }
            })
            .collect();
        let caminho = self.reconstruir_critico(&itens, total);
        Resultado { duracao_total: total, itens, caminho_critico: caminho }
    }

    /// Do marco que termina na chegada, volta por dependências críticas
    /// coladas (fim da dependência = início do marco) até a partida.
    fn reconstruir_critico(&self, itens: &[Agendado], total: i64) -> Vec<String> {
        let de = |id: &str| itens.iter().find(|a| a.id == id).unwrap();
        let mut atual = itens
            .iter()
            .find(|a| a.fim == total && a.critico)
            .map(|a| a.id.clone());
        let mut caminho: Vec<String> = Vec::new();
        while let Some(id) = atual {
            caminho.push(id.clone());
            let a = de(&id);
            atual = self
                .marco(&id)
                .unwrap()
                .depende_de
                .iter()
                .find(|d| {
                    let dep = de(d);
                    dep.critico && dep.fim == a.inicio
                })
                .cloned();
        }
        caminho.reverse();
        caminho
    }

    /// Durações de um cenário: usa `otimista_meses`/`pessimista_meses`
    /// quando informados; senão, −25% / +25% arredondando para cima.
    pub fn duracoes_cenario(&self, cenario: &str) -> Result<BTreeMap<String, i64>, String> {
        let mut mapa = BTreeMap::new();
        for m in &self.marcos {
            let d = match cenario {
                "base" => m.duracao_meses,
                "otimista" => m
                    .otimista_meses
                    .unwrap_or_else(|| ((m.duracao_meses * 3 + 3) / 4).max(1)),
                "pessimista" => m
                    .pessimista_meses
                    .unwrap_or_else(|| (m.duracao_meses * 5 + 3) / 4),
                outro => {
                    return Err(format!(
                        "cenário desconhecido: '{}' (use otimista, base ou pessimista)",
                        outro
                    ))
                }
            };
            mapa.insert(m.id.clone(), d);
        }
        Ok(mapa)
    }

    /// Os três cenários, na ordem otimista, base, pessimista.
    pub fn cenarios(&self) -> Vec<Cenario> {
        ["otimista", "base", "pessimista"]
            .iter()
            .map(|nome| {
                let resultado = self.agendar_com(&self.duracoes_cenario(nome).unwrap());
                Cenario {
                    nome: nome.to_string(),
                    duracao_total: resultado.duracao_total,
                    caminho_critico: resultado.caminho_critico.clone(),
                    resultado,
                }
            })
            .collect()
    }

    /// Replaneja: soma `atraso` meses à duração de um marco (negativo
    /// adianta, sem baixar de 1 mês) e mede a propagação — quem se
    /// move, quanto a folga absorve e quanto a chegada anda.
    pub fn replanejar(&self, marco: &str, atraso: i64) -> Result<Replanejamento, String> {
        let alvo = self
            .marco(marco)
            .ok_or_else(|| format!("marco não existe no plano: '{}'", marco))?;
        if alvo.duracao_meses + atraso < 1 {
            return Err(format!(
                "atraso de {} meses deixaria '{}' com duração menor que 1 mês",
                atraso, marco
            ));
        }
        let antes = self.agendar();
        let mut duracoes: BTreeMap<String, i64> = self
            .marcos
            .iter()
            .map(|m| (m.id.clone(), m.duracao_meses))
            .collect();
        duracoes.insert(marco.to_string(), alvo.duracao_meses + atraso);
        let depois = self.agendar_com(&duracoes);
        let deslocados = self
            .marcos
            .iter()
            .filter_map(|m| {
                let a = antes.de(&m.id).unwrap();
                let d = depois.de(&m.id).unwrap();
                if a.fim != d.fim {
                    Some(Deslocado {
                        id: m.id.clone(),
                        fim_antes: a.fim,
                        fim_depois: d.fim,
                    })
                } else {
                    None
                }
            })
            .collect();
        Ok(Replanejamento {
            marco: marco.to_string(),
            atraso,
            impacto_final: depois.duracao_total - antes.duracao_total,
            antes,
            depois,
            deslocados,
        })
    }
}

fn analisar_inicio(texto: &str) -> Result<(i64, i64), String> {
    let (ano, mes) = texto
        .split_once('-')
        .ok_or_else(|| format!("\"inicio\" deve ser AAAA-MM, não '{}'", texto))?;
    let ano: i64 = ano
        .parse()
        .map_err(|_| format!("ano inválido em \"inicio\": '{}'", texto))?;
    let mes: i64 = mes
        .parse()
        .map_err(|_| format!("mês inválido em \"inicio\": '{}'", texto))?;
    if !(1..=12).contains(&mes) {
        return Err(format!("mês fora de 1–12 em \"inicio\": '{}'", texto));
    }
    Ok((ano, mes))
}

/// Relatório completo do plano agendado (demo e comando `planejar`).
pub fn relatorio_plano(plano: &Plano, resultado: &Resultado) -> String {
    let mut s = String::new();
    s.push_str(&format!("{} — {}\n", plano.nome, plano.meta));
    s.push_str(&format!(
        "Partida: {} · {} marcos · chegada ao cume: {} ({})\n",
        data_curta(plano.inicio, 0),
        plano.marcos.len(),
        data_curta(plano.inicio, resultado.duracao_total),
        duracao_legivel(resultado.duracao_total)
    ));
    s.push_str("\nMarcos (início → fim mais cedo, folga):\n");
    let mut ordenados: Vec<&Agendado> = resultado.itens.iter().collect();
    ordenados.sort_by(|a, b| (a.inicio, a.fim, &a.id).cmp(&(b.inicio, b.fim, &b.id)));
    for a in ordenados {
        let m = plano.marco(&a.id).unwrap();
        let marca = if a.critico { "★ crítico" } else { "         " };
        let deps = if m.depende_de.is_empty() {
            "—".to_string()
        } else {
            m.depende_de.join(", ")
        };
        s.push_str(&format!(
            "  {} {:<14} {} → {} · {} · folga {} · depende de: {}\n",
            marca,
            a.id,
            data_curta(plano.inicio, a.inicio),
            data_curta(plano.inicio, a.fim),
            duracao_legivel(a.duracao),
            if a.folga == 1 {
                "1 mês".to_string()
            } else {
                format!("{} meses", a.folga)
            },
            deps
        ));
    }
    s.push_str(&format!(
        "\nCaminho crítico (sem folga — qualquer atraso aqui empurra o cume):\n  {}\n",
        resultado.caminho_critico.join(" → ")
    ));
    s
}

/// Relatório de um replanejamento, com a propagação marco a marco.
pub fn relatorio_replanejamento(plano: &Plano, r: &Replanejamento) -> String {
    let mut s = String::new();
    let verbo = if r.atraso >= 0 { "atrasa" } else { "adianta" };
    s.push_str(&format!(
        "Replanejamento: '{}' {} {} mês(es) ({} → {})\n",
        r.marco,
        verbo,
        r.atraso.abs(),
        duracao_legivel(plano.marco(&r.marco).unwrap().duracao_meses),
        duracao_legivel(plano.marco(&r.marco).unwrap().duracao_meses + r.atraso)
    ));
    if r.deslocados.is_empty() {
        s.push_str("  Nenhum marco se move.\n");
    } else {
        s.push_str("  Fins que se movem:\n");
        for d in &r.deslocados {
            s.push_str(&format!(
                "    {:<14} {} → {} ({:+} mês(es))\n",
                d.id,
                data_curta(plano.inicio, d.fim_antes),
                data_curta(plano.inicio, d.fim_depois),
                d.fim_depois - d.fim_antes
            ));
        }
    }
    if r.impacto_final == 0 && r.atraso > 0 {
        s.push_str(&format!(
            "  Chegada ao cume: {} — o atraso foi absorvido pela folga.\n",
            data_curta(plano.inicio, r.depois.duracao_total)
        ));
    } else {
        s.push_str(&format!(
            "  Chegada ao cume: {} → {} ({:+} mês(es) no total: {})\n",
            data_curta(plano.inicio, r.antes.duracao_total),
            data_curta(plano.inicio, r.depois.duracao_total),
            r.impacto_final,
            duracao_legivel(r.depois.duracao_total)
        ));
    }
    s
}

/// Demonstração determinística sobre o plano de exemplo.
pub fn relatorio_demo(plano: &Plano) -> String {
    let base = plano.agendar();
    let mut s = String::new();
    s.push_str("ARA 931 · Planejamento de Longo Prazo — mapa de trilha de demonstração\n");
    s.push_str(&relatorio_plano(plano, &base));
    s.push_str("\nCenários (mesmas dependências, durações diferentes):\n");
    for c in plano.cenarios() {
        s.push_str(&format!(
            "  {:<11} chegada {} · {} · caminho crítico: {}\n",
            c.nome,
            data_curta(plano.inicio, c.duracao_total),
            duracao_legivel(c.duracao_total),
            c.caminho_critico.join(" → ")
        ));
    }
    s.push_str("\nE se atrasar? (replanejamento com propagação)\n");
    for (marco, atraso) in [("equipamentos", 2), ("poupanca", 3), ("reforma", 2)] {
        let r = plano.replanejar(marco, atraso).unwrap();
        s.push_str(&relatorio_replanejamento(plano, &r));
    }
    s.push_str(
        "\nModelo de brinquedo: as datas saem das durações informadas no plano;\n\
         servem para enxergar dependências e folgas, não são promessa.\n",
    );
    s
}
