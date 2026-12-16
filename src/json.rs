//! JSON mínimo escrito à mão (sem crates): um analisador genérico
//! suficiente para ler o plano (`exemplo/plano.json` e o corpo dos
//! POSTs) e a serialização das respostas da API.

use crate::grafico::{disposicao, ponto_trilha};
use crate::plano::{data_iso, Plano, Resultado};

/// Valor JSON genérico, na ordem em que aparece no texto.
#[derive(Debug, Clone, PartialEq)]
pub enum Json {
    Nulo,
    Bool(bool),
    Num(f64),
    Texto(String),
    Lista(Vec<Json>),
    Objeto(Vec<(String, Json)>),
}

impl Json {
    pub fn get(&self, campo: &str) -> Option<&Json> {
        match self {
            Json::Objeto(pares) => pares.iter().find(|(k, _)| k == campo).map(|(_, v)| v),
            _ => None,
        }
    }
    pub fn texto(&self) -> Option<&str> {
        match self {
            Json::Texto(s) => Some(s),
            _ => None,
        }
    }
    pub fn lista(&self) -> Option<&[Json]> {
        match self {
            Json::Lista(l) => Some(l),
            _ => None,
        }
    }
    /// Inteiro exato (meses, atrasos): rejeita frações.
    pub fn inteiro(&self) -> Option<i64> {
        match self {
            Json::Num(n) if n.fract() == 0.0 && n.abs() < 9.0e15 => Some(*n as i64),
            _ => None,
        }
    }
}

struct Analisador<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> Analisador<'a> {
    fn erro(&self, msg: &str) -> String {
        format!("JSON inválido na posição {}: {}", self.pos, msg)
    }
    fn espacos(&mut self) {
        while self.pos < self.bytes.len() && self.bytes[self.pos].is_ascii_whitespace() {
            self.pos += 1;
        }
    }
    fn espiar(&mut self) -> Option<u8> {
        self.espacos();
        self.bytes.get(self.pos).copied()
    }
    fn esperar(&mut self, b: u8) -> Result<(), String> {
        if self.espiar() == Some(b) {
            self.pos += 1;
            Ok(())
        } else {
            Err(self.erro(&format!("esperava '{}'", b as char)))
        }
    }
    fn literal(&mut self, texto: &str, valor: Json) -> Result<Json, String> {
        if self.bytes[self.pos..].starts_with(texto.as_bytes()) {
            self.pos += texto.len();
            Ok(valor)
        } else {
            Err(self.erro("literal desconhecido"))
        }
    }
    fn numero(&mut self) -> Result<Json, String> {
        let inicio = self.pos;
        while self.pos < self.bytes.len()
            && matches!(self.bytes[self.pos], b'0'..=b'9' | b'-' | b'+' | b'.' | b'e' | b'E')
        {
            self.pos += 1;
        }
        let texto = std::str::from_utf8(&self.bytes[inicio..self.pos]).unwrap_or("");
        texto
            .parse::<f64>()
            .map(Json::Num)
            .map_err(|_| self.erro("número malformado"))
    }
    fn texto_json(&mut self) -> Result<String, String> {
        self.esperar(b'"')?;
        let mut out = String::new();
        loop {
            let b = *self.bytes.get(self.pos).ok_or_else(|| self.erro("texto sem fechar"))?;
            self.pos += 1;
            match b {
                b'"' => return Ok(out),
                b'\\' => {
                    let e = *self.bytes.get(self.pos).ok_or_else(|| self.erro("escape cortado"))?;
                    self.pos += 1;
                    match e {
                        b'"' => out.push('"'),
                        b'\\' => out.push('\\'),
                        b'/' => out.push('/'),
                        b'n' => out.push('\n'),
                        b'r' => out.push('\r'),
                        b't' => out.push('\t'),
                        b'b' => out.push('\u{0008}'),
                        b'f' => out.push('\u{000C}'),
                        b'u' => {
                            let hex = self
                                .bytes
                                .get(self.pos..self.pos + 4)
                                .ok_or_else(|| self.erro("\\u cortado"))?;
                            let codigo = u32::from_str_radix(
                                std::str::from_utf8(hex).unwrap_or(""),
                                16,
                            )
                            .map_err(|_| self.erro("\\u inválido"))?;
                            self.pos += 4;
                            // Par de substituição (surrogate) para fora do BMP.
                            if (0xD800..0xDC00).contains(&codigo)
                                && self.bytes.get(self.pos..self.pos + 2) == Some(b"\\u")
                            {
                                let hex2 = self.bytes.get(self.pos + 2..self.pos + 6);
                                if let Some(hex2) = hex2 {
                                    if let Ok(baixo) = u32::from_str_radix(
                                        std::str::from_utf8(hex2).unwrap_or(""),
                                        16,
                                    ) {
                                        if (0xDC00..0xE000).contains(&baixo) {
                                            self.pos += 6;
                                            let c = 0x10000
                                                + ((codigo - 0xD800) << 10)
                                                + (baixo - 0xDC00);
                                            out.push(char::from_u32(c).unwrap_or('\u{FFFD}'));
                                            continue;
                                        }
                                    }
                                }
                            }
                            out.push(char::from_u32(codigo).unwrap_or('\u{FFFD}'));
                        }
                        _ => return Err(self.erro("escape desconhecido")),
                    }
                }
                _ => {
                    // Copia o caractere UTF-8 inteiro a partir deste byte.
                    let resto = &self.bytes[self.pos - 1..];
                    let s = std::str::from_utf8(resto).map_err(|_| self.erro("UTF-8 inválido"))?;
                    let c = s.chars().next().unwrap();
                    out.push(c);
                    self.pos += c.len_utf8() - 1;
                }
            }
        }
    }
    fn valor(&mut self) -> Result<Json, String> {
        match self.espiar().ok_or_else(|| self.erro("fim inesperado"))? {
            b'{' => {
                self.pos += 1;
                let mut pares = Vec::new();
                if self.espiar() == Some(b'}') {
                    self.pos += 1;
                    return Ok(Json::Objeto(pares));
                }
                loop {
                    let chave = self.texto_json()?;
                    self.esperar(b':')?;
                    let v = self.valor()?;
                    pares.push((chave, v));
                    match self.espiar() {
                        Some(b',') => self.pos += 1,
                        Some(b'}') => {
                            self.pos += 1;
                            return Ok(Json::Objeto(pares));
                        }
                        _ => return Err(self.erro("esperava ',' ou '}'")),
                    }
                }
            }
            b'[' => {
                self.pos += 1;
                let mut itens = Vec::new();
                if self.espiar() == Some(b']') {
                    self.pos += 1;
                    return Ok(Json::Lista(itens));
                }
                loop {
                    itens.push(self.valor()?);
                    match self.espiar() {
                        Some(b',') => self.pos += 1,
                        Some(b']') => {
                            self.pos += 1;
                            return Ok(Json::Lista(itens));
                        }
                        _ => return Err(self.erro("esperava ',' ou ']'")),
                    }
                }
            }
            b'"' => Ok(Json::Texto(self.texto_json()?)),
            b't' => self.literal("true", Json::Bool(true)),
            b'f' => self.literal("false", Json::Bool(false)),
            b'n' => self.literal("null", Json::Nulo),
            _ => self.numero(),
        }
    }
}

/// Analisa um texto JSON completo (nada pode sobrar depois do valor).
pub fn analisar(texto: &str) -> Result<Json, String> {
    let mut a = Analisador { bytes: texto.as_bytes(), pos: 0 };
    let v = a.valor()?;
    a.espacos();
    if a.pos != a.bytes.len() {
        return Err(a.erro("sobrou texto depois do valor JSON"));
    }
    Ok(v)
}

/// Escapa uma string para JSON (aspas, barra, controles).
pub fn escapar(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out
}

fn aspas(s: &str) -> String {
    format!("\"{}\"", escapar(s))
}

fn lista_textos(itens: &[String]) -> String {
    let partes: Vec<String> = itens.iter().map(|s| aspas(s)).collect();
    format!("[{}]", partes.join(","))
}

/// Plano agendado inteiro, com posições no mapa de trilha (1000×600),
/// para a página plantar as bandeirinhas sem recalcular nada.
pub fn plano_json(plano: &Plano, resultado: &Resultado) -> String {
    let posicoes = disposicao(plano, resultado);
    let marcos: Vec<String> = plano
        .marcos
        .iter()
        .map(|m| {
            let a = resultado.de(&m.id).expect("marco agendado");
            let (x, y) = posicoes[&m.id];
            let t = ((a.inicio + a.fim) as f64 / 2.0
                / resultado.duracao_total.max(1) as f64)
                .clamp(0.0, 1.0);
            let rotulo_acima = y < ponto_trilha(t).1 - 1.0;
            format!(
                "{{\"id\":{},\"nome\":{},\"curto\":{},\"duracao_meses\":{},\"depende_de\":{},\"acampamento\":{},\"inicio_meses\":{},\"fim_meses\":{},\"inicio_data\":{},\"fim_data\":{},\"folga_meses\":{},\"critico\":{},\"x\":{:.1},\"y\":{:.1},\"rotulo_acima\":{}}}",
                aspas(&m.id),
                aspas(&m.nome),
                aspas(&m.curto),
                a.duracao,
                lista_textos(&m.depende_de),
                aspas(&m.acampamento),
                a.inicio,
                a.fim,
                aspas(&data_iso(plano.inicio, a.inicio)),
                aspas(&data_iso(plano.inicio, a.fim)),
                a.folga,
                a.critico,
                x,
                y,
                rotulo_acima
            )
        })
        .collect();
    format!(
        "{{\"nome\":{},\"meta\":{},\"inicio\":{},\"duracao_total_meses\":{},\"chegada\":{},\"caminho_critico\":{},\"marcos\":[{}],\"modelo\":\"simulação de brinquedo sobre as durações informadas\"}}",
        aspas(&plano.nome),
        aspas(&plano.meta),
        aspas(&data_iso(plano.inicio, 0)),
        resultado.duracao_total,
        aspas(&data_iso(plano.inicio, resultado.duracao_total)),
        lista_textos(&resultado.caminho_critico),
        marcos.join(",")
    )
}

/// Resumo da demonstração: total, caminho crítico, cenários e o efeito
/// de dois atrasos de exemplo (um absorvido pela folga, um que propaga).
pub fn demo_json(plano: &Plano) -> String {
    let base = plano.agendar();
    let cenarios: Vec<String> = plano
        .cenarios()
        .iter()
        .map(|c| {
            format!(
                "{{\"nome\":{},\"duracao_total_meses\":{},\"chegada\":{},\"caminho_critico\":{}}}",
                aspas(&c.nome),
                c.duracao_total,
                aspas(&data_iso(plano.inicio, c.duracao_total)),
                lista_textos(&c.caminho_critico)
            )
        })
        .collect();
    let absorvido = plano.replanejar("equipamentos", 2).expect("demo válida");
    let propagado = plano.replanejar("poupanca", 3).expect("demo válida");
    format!(
        "{{\"nome\":{},\"marcos\":{},\"inicio\":{},\"duracao_total_meses\":{},\"chegada\":{},\"caminho_critico\":{},\"cenarios\":[{}],\"atraso_absorvido\":{{\"marco\":\"equipamentos\",\"atraso_meses\":2,\"impacto_final_meses\":{}}},\"atraso_propagado\":{{\"marco\":\"poupanca\",\"atraso_meses\":3,\"impacto_final_meses\":{},\"nova_chegada\":{}}}}}",
        aspas(&plano.nome),
        plano.marcos.len(),
        aspas(&data_iso(plano.inicio, 0)),
        base.duracao_total,
        aspas(&data_iso(plano.inicio, base.duracao_total)),
        lista_textos(&base.caminho_critico),
        cenarios.join(","),
        absorvido.impacto_final,
        propagado.impacto_final,
        aspas(&data_iso(plano.inicio, propagado.depois.duracao_total))
    )
}

/// Resposta de um replanejamento: impacto, marcos deslocados e o plano
/// novo inteiro (a página replanta as bandeirinhas com ele).
pub fn replanejamento_json(plano: &Plano, marco: &str, atraso: i64) -> Result<String, String> {
    let r = plano.replanejar(marco, atraso)?;
    let deslocados: Vec<String> = r
        .deslocados
        .iter()
        .map(|d| {
            format!(
                "{{\"id\":{},\"fim_antes_meses\":{},\"fim_depois_meses\":{},\"deslocamento_meses\":{}}}",
                aspas(&d.id),
                d.fim_antes,
                d.fim_depois,
                d.fim_depois - d.fim_antes
            )
        })
        .collect();
    Ok(format!(
        "{{\"marco\":{},\"atraso_meses\":{},\"impacto_final_meses\":{},\"absorvido_pela_folga\":{},\"chegada_antes\":{},\"chegada_depois\":{},\"deslocados\":[{}],\"plano\":{}}}",
        aspas(marco),
        atraso,
        r.impacto_final,
        r.impacto_final == 0 && atraso > 0,
        aspas(&data_iso(plano.inicio, r.antes.duracao_total)),
        aspas(&data_iso(plano.inicio, r.depois.duracao_total)),
        deslocados.join(","),
        plano_json(plano, &r.depois)
    ))
}
