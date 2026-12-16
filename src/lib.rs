//! ARA 931 · Planejamento de Longo Prazo — planos de meses e anos que
//! se adaptam ao caminho, 100% local em português.
//!
//! Uma meta de longo prazo vira uma trilha de marcos com duração em
//! meses e dependências. O núcleo é o método do caminho crítico (CPM):
//! início/fim mais cedo e mais tarde, folga de cada marco, caminho
//! crítico, propagação de atraso (replanejamento) e cenários
//! otimista/base/pessimista. Só stdlib: nenhuma crate externa, nenhuma
//! rede (o servidor escuta apenas em 127.0.0.1). As datas são um modelo
//! de brinquedo sobre as durações informadas — não uma promessa.

pub mod exemplo;
pub mod grafico;
pub mod json;
pub mod plano;
pub mod web;
