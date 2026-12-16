//! Plano de exemplo embutido (o mesmo arquivo de `exemplo/plano.json`),
//! para a demo, a página e os testes usarem exatamente os mesmos dados.
//! Dados fictícios, início fixo em 2027-01: nada depende do relógio.

use crate::plano::Plano;

/// Texto do plano de exemplo, embutido na compilação.
pub const PLANO_EXEMPLO: &str = include_str!("../exemplo/plano.json");

/// Plano de exemplo já analisado (o arquivo embutido é válido).
pub fn plano_exemplo() -> Plano {
    Plano::de_json(PLANO_EXEMPLO).expect("exemplo/plano.json deve ser válido")
}
