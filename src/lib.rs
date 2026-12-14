//! ARA 459 — Poço.
//!
//! Auditor local de connection pools e timeouts em textos de
//! configuração (e trechos de código colados junto), em Rust só com a
//! biblioteca padrão: zero crates, zero rede, zero nuvem. A interface
//! web escuta apenas em `127.0.0.1:4590`.
//!
//! O Poço lê o texto, reconhece as chaves usuais de pool/timeout
//! (HikariCP, JDBC, pg, mysql2, SQLAlchemy, Go `database/sql` e
//! afins), agrupa por pool e aponta: pool pequeno ou grande demais,
//! timeout ausente ou infinito, `minimumIdle` incoerente, detecção
//! de vazamento desligada, projeção de conexões contra o teto do
//! banco e — por heurística sobre o código colado — aquisição de
//! conexão sem liberação correspondente (vazamento provável).
//! Nunca conecta em banco nenhum: é leitura e conta, na sua máquina.

pub mod exemplo;
pub mod grafico;
pub mod json;
pub mod nucleo;
pub mod web;

pub const NOME: &str = "ARA 459 — Poço";
pub const SLOGAN: &str = "Nem seco, nem transbordando.";
pub const PORTA: u16 = 4590;
pub const ENDERECO: &str = "127.0.0.1:4590";
