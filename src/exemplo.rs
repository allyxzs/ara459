//! Exemplo embutido determinístico do Poço.
//!
//! Três pools fictícios com problemas plantados de propósito:
//! `principal` bem configurado mas com pouca folga de carga,
//! `relatorios` pequeno demais e com timeouts desligados, e
//! `legado` grande demais, sem detecção de vazamento. Por cima, a
//! projeção de 3 instâncias estoura o teto do banco e o trecho de
//! código colado vaza uma conexão. Valores-âncora nos testes e no
//! README: 3 pools, soma 272, projeção 816 contra teto 300,
//! principal precisando de ~18 de 20 conexões (90,0%),
//! 6 erros, 8 avisos, 5 infos, nota 35.

use crate::nucleo::{auditar, relatorio, Auditoria};

pub const TEXTO_EXEMPLO: &str = "\
# Poço — exemplo fictício: três pools, um banco, três instâncias.
global.instancias=3
banco.maxConexoes=300

[principal]
maximumPoolSize=20
minimumIdle=5
connectionTimeout=30000ms
socketTimeout=30s
idleTimeout=10m
maxLifetime=30m
leakDetectionThreshold=60s
validationTimeout=5s
requisicoesPorSegundo=120
duracaoMediaMs=150

[relatorios]
maximumPoolSize=2
minimumIdle=2
connectionTimeout=0
idleTimeout=0
maxLifetime=0
leakDetectionThreshold=0

[legado]
maximumPoolSize=250
minimumIdle=200
connectionTimeout=120s
socketTimeout=0

# Trecho de código colado junto (heurística de vazamento):
val legadoPool = HikariDataSource(configLegado)
val relatorio = legadoPool.getConnection()
val consulta = principalPool.getConnection()
try { consulta.close() } finally { }
";

pub fn exemplo() -> Auditoria {
    auditar(TEXTO_EXEMPLO)
}

pub fn texto_demo() -> String {
    let auditoria = exemplo();
    let mut s = relatorio(
        &auditoria,
        "Demonstração com o exemplo fictício embutido (saída determinística).",
    );
    s.push_str(
        "\nPara auditar a sua config: bin/ara459 scan <arquivo>\n\
         Para abrir o poço no navegador: bin/ara459 serve (http://127.0.0.1:4590)\n",
    );
    s
}
