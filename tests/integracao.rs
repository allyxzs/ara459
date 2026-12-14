//! Testes de integração do ARA 459 — Poço: núcleo, exemplo-âncora,
//! API (200/400/404/405) e gráfico byte a byte.

use ara459::exemplo::{exemplo, TEXTO_EXEMPLO};
use ara459::grafico::grafico_svg;
use ara459::json::analisar;
use ara459::nucleo::{auditar, decimal_pt, duracao_legivel, duracao_ms, inteiro_pt};
use ara459::web::tratar;

fn tipos(texto: &str) -> Vec<&'static str> {
    auditar(texto).achados.iter().map(|a| a.tipo).collect()
}

#[test]
fn exemplo_valores_ancora() {
    let a = exemplo();
    assert_eq!(a.pools.len(), 3);
    assert_eq!(a.total_maximo, 272);
    assert_eq!(a.instancias, Some(3));
    assert_eq!(a.banco_maximo, Some(300));
    assert_eq!(a.projecao, Some(816));
    assert_eq!(a.contar("erro"), 6);
    assert_eq!(a.contar("aviso"), 8);
    assert_eq!(a.contar("info"), 5);
    assert_eq!(a.nota, 35);
    assert_eq!(a.aquisicoes, 2);
    assert_eq!(a.liberacoes, 1);
    assert_eq!(a.guardas, 1);
    assert_eq!(a.pools_criados, 1);
    assert_eq!(a.pools_fechados, 0);
}

#[test]
fn exemplo_principal_carga_e_pouca_folga() {
    let a = exemplo();
    let principal = &a.pools[0];
    assert_eq!(principal.nome, "principal");
    assert_eq!(principal.maximo, Some(20));
    assert_eq!(principal.necessaria, Some(18)); // 120/s × 150 ms
    assert_eq!(principal.utilizacao_pct, Some(90.0));
    assert!(a.achados.iter().any(|x| x.tipo == "pouca_folga"));
    assert!(a.achados.iter().any(|x| x.tipo == "pool_pequeno"));
    assert!(a.achados.iter().any(|x| x.tipo == "pool_grande"));
    assert!(a.achados.iter().any(|x| x.tipo == "projecao_acima_do_banco"));
    assert!(a.achados.iter().any(|x| x.tipo == "vazamento_provavel"));
}

#[test]
fn exemplo_arquivo_igual_ao_embutido() {
    let arquivo = std::fs::read_to_string("exemplo/config-e-codigo.txt")
        .expect("exemplo/config-e-codigo.txt deve existir");
    assert_eq!(arquivo, TEXTO_EXEMPLO);
}

#[test]
fn config_saudavel_nota_cem() {
    let texto = "\
maximumPoolSize=20
minimumIdle=5
connectionTimeout=30000ms
socketTimeout=30s
idleTimeout=10m
maxLifetime=30m
leakDetectionThreshold=60s
validationTimeout=5s
";
    let a = auditar(texto);
    assert_eq!(a.pools.len(), 1);
    assert_eq!(a.pools[0].nome, "principal");
    assert!(a.achados.is_empty(), "achados: {:?}", a.achados);
    assert_eq!(a.nota, 100);
}

#[test]
fn timeout_ausente_e_infinito() {
    let sem = tipos("maximumPoolSize=10\nminimumIdle=2\n");
    assert!(sem.contains(&"timeout_conexao_ausente"));
    assert!(sem.contains(&"timeout_socket_ausente"));
    assert!(sem.contains(&"deteccao_vazamento_ausente"));
    let infinito = tipos(
        "maximumPoolSize=10\nminimumIdle=2\nconnectionTimeout=0\nsocketTimeout=-1\n",
    );
    assert!(infinito.contains(&"timeout_conexao_infinito"));
    assert!(infinito.contains(&"timeout_socket_infinito"));
}

#[test]
fn pool_pequeno_grande_e_invalido() {
    assert!(tipos("maximumPoolSize=2\n").contains(&"pool_pequeno"));
    assert!(tipos("maximumPoolSize=5\n").contains(&"pool_pequeno"));
    assert!(tipos("maximumPoolSize=100\n").contains(&"pool_grande"));
    assert!(tipos("maximumPoolSize=250\n").contains(&"pool_grande"));
    assert!(tipos("maximumPoolSize=0\n").contains(&"pool_invalido"));
    assert!(tipos("connectionTimeout=30s\n").contains(&"pool_sem_tamanho"));
    assert!(tipos("nada aqui\n").contains(&"nenhum_pool"));
}

#[test]
fn minimo_maior_que_maximo_e_fixo() {
    assert!(
        tipos("maximumPoolSize=10\nminimumIdle=20\n")
            .contains(&"minimo_maior_que_maximo")
    );
    assert!(tipos("maximumPoolSize=10\nminimumIdle=10\n").contains(&"pool_fixo"));
    assert!(tipos("maximumPoolSize=10\n").contains(&"minimo_ausente"));
}

#[test]
fn prefixos_secoes_e_yaml() {
    let texto = "\
principal.maximumPoolSize=20
principal.connectionTimeout=30s
spring.datasource.hikari.maximum-pool-size=10
relatorios:
  maximumPoolSize: 4
  connectionTimeout: 5s
[legado]
maximumPoolSize=30
connectionTimeout=30s
";
    let a = auditar(texto);
    let nomes: Vec<&str> = a.pools.iter().map(|p| p.nome.as_str()).collect();
    assert_eq!(nomes, vec!["principal", "relatorios", "legado"]);
    // spring...hikari cai no pool principal e sobrescreve (duplicada).
    assert_eq!(a.pools[0].maximo, Some(10));
    assert!(a.achados.iter().any(|x| x.tipo == "chave_duplicada"));
    assert_eq!(a.pools[1].maximo, Some(4));
    assert_eq!(a.pools[1].timeout_conexao_ms, Some(5_000));
}

#[test]
fn duracoes_sufixos_e_heuristica() {
    assert_eq!(duracao_ms("connectionTimeout", "30000ms"), Some(30_000));
    assert_eq!(duracao_ms("connectionTimeout", "30s"), Some(30_000));
    assert_eq!(duracao_ms("idleTimeout", "10m"), Some(600_000));
    assert_eq!(duracao_ms("maxLifetime", "1h"), Some(3_600_000));
    assert_eq!(duracao_ms("connectionTimeout", "PT30S"), Some(30_000));
    assert_eq!(duracao_ms("connectionTimeout", "0"), Some(0));
    assert_eq!(duracao_ms("connectionTimeout", "-1"), Some(-1));
    // Número puro: ≤120 lê como segundos, acima como ms (Hikari).
    assert_eq!(duracao_ms("connectionTimeout", "30"), Some(30_000));
    assert_eq!(duracao_ms("connectionTimeout", "30000"), Some(30_000));
    assert_eq!(duracao_ms("timeoutSeconds", "45"), Some(45_000));
    assert_eq!(duracao_ms("connectionTimeout", "abc"), None);
}

#[test]
fn valor_invalido_vira_erro_com_linha() {
    let a = auditar("maximumPoolSize=muitos\nconnectionTimeout=30s\n");
    let erro = a
        .achados
        .iter()
        .find(|x| x.tipo == "valor_invalido")
        .expect("deve haver valor_invalido");
    assert_eq!(erro.linha, Some(1));
    assert_eq!(erro.severidade, "erro");
}

#[test]
fn projecao_contra_o_banco() {
    let texto = "\
global.instancias=4
banco.maxConexoes=100
maximumPoolSize=30
minimumIdle=5
connectionTimeout=30s
socketTimeout=30s
idleTimeout=10m
maxLifetime=30m
leakDetectionThreshold=60s
validationTimeout=5s
";
    let a = auditar(texto);
    assert_eq!(a.projecao, Some(120));
    assert!(a.achados.iter().any(|x| x.tipo == "projecao_acima_do_banco"));
    let sem_teto = auditar("global.instancias=4\nmaximumPoolSize=30\n");
    assert!(sem_teto.achados.iter().any(|x| x.tipo == "projecao_sem_teto"));
}

#[test]
fn carga_subdimensionada_e_folga_excessiva() {
    let apertado = "\
maximumPoolSize=10
requisicoesPorSegundo=200
duracaoMediaMs=100
";
    let a = auditar(apertado);
    assert_eq!(a.pools[0].necessaria, Some(20));
    assert!(a.achados.iter().any(|x| x.tipo == "pool_subdimensionado"));
    let folgado = "\
maximumPoolSize=50
requisicoesPorSegundo=10
duracaoMediaMs=100
";
    assert!(tipos(folgado).contains(&"folga_excessiva"));
}

#[test]
fn heuristica_de_vazamento() {
    let vaza = "val c = pool.getConnection()\nc.prepareStatement(sql)\n";
    assert!(tipos(vaza).contains(&"vazamento_provavel"));
    let sem_guarda = "val c = pool.getConnection()\nc.close()\n";
    let t = tipos(sem_guarda);
    assert!(!t.contains(&"vazamento_provavel"));
    assert!(t.contains(&"liberacao_sem_garantia"));
    let com_guarda =
        "val c = pool.getConnection()\ntry { c.close() } finally { }\n";
    let t = tipos(com_guarda);
    assert!(!t.contains(&"vazamento_provavel"));
    assert!(!t.contains(&"liberacao_sem_garantia"));
    let sem_fechar = "val p = HikariDataSource(cfg)\n";
    assert!(tipos(sem_fechar).contains(&"pool_sem_fechamento"));
    let fechando = "val p = HikariDataSource(cfg)\np.close()\n";
    // p.close() não é pool.close(): continua sem fechamento de pool.
    assert!(tipos(fechando).contains(&"pool_sem_fechamento"));
    let fechando2 = "val pool = createPool(cfg)\npool.close()\n";
    assert!(!tipos(fechando2).contains(&"pool_sem_fechamento"));
}

#[test]
fn ocioso_maior_que_vida_e_limiar_curto() {
    let texto = "\
maximumPoolSize=20
minimumIdle=5
connectionTimeout=30s
socketTimeout=30s
idleTimeout=40m
maxLifetime=30m
leakDetectionThreshold=500ms
validationTimeout=5s
";
    let t = tipos(texto);
    assert!(t.contains(&"ocioso_maior_que_vida"));
    assert!(t.contains(&"limiar_vazamento_curto"));
}

#[test]
fn formatacao_pt_br() {
    assert_eq!(inteiro_pt(816), "816");
    assert_eq!(inteiro_pt(1_234_567), "1.234.567");
    assert_eq!(inteiro_pt(-42), "-42");
    assert_eq!(decimal_pt(90.0), "90,0");
    assert_eq!(duracao_legivel(500), "500 ms");
    assert_eq!(duracao_legivel(30_000), "30 s");
    assert_eq!(duracao_legivel(600_000), "10 min");
    assert_eq!(duracao_legivel(0), "infinito/desligado");
}

#[test]
fn api_saude_exemplo_e_pagina() {
    let saude = tratar("GET", "/api/saude", "");
    assert_eq!(saude.status, 200);
    let valor = analisar(&saude.corpo).unwrap();
    assert_eq!(valor.campo("porta").unwrap(), &ara459::json::Valor::Numero(4590.0));
    assert_eq!(
        valor.campo("endereco").unwrap().como_texto(),
        Some("127.0.0.1:4590")
    );

    let ex = tratar("GET", "/api/exemplo", "");
    assert_eq!(ex.status, 200);
    let valor = analisar(&ex.corpo).unwrap();
    let resumo = valor.campo("resumo").unwrap();
    assert_eq!(resumo.campo("nota").unwrap(), &ara459::json::Valor::Numero(35.0));
    assert_eq!(
        resumo.campo("projecao").unwrap(),
        &ara459::json::Valor::Numero(816.0)
    );
    assert!(valor.campo("texto").unwrap().como_texto().unwrap().contains("[principal]"));

    let pagina = tratar("GET", "/", "");
    assert_eq!(pagina.status, 200);
    assert!(pagina.corpo.contains("ARA 459 — Poço"));
    assert!(pagina.corpo.contains("braco-bomba"));
    assert!(!pagina.corpo.contains("http://cdn"));
    assert!(!pagina.corpo.contains("https://cdn"));
}

#[test]
fn api_auditar_ok_e_erros() {
    let ok = tratar(
        "POST",
        "/api/auditar",
        "{\"texto\":\"maximumPoolSize=2\\nconnectionTimeout=0\\n\"}",
    );
    assert_eq!(ok.status, 200);
    let valor = analisar(&ok.corpo).unwrap();
    assert_eq!(valor.campo("ok").unwrap(), &ara459::json::Valor::Bool(true));

    assert_eq!(tratar("POST", "/api/auditar", "não é json").status, 400);
    assert_eq!(tratar("POST", "/api/auditar", "{}").status, 400);
    assert_eq!(
        tratar("POST", "/api/auditar", "{\"texto\":\"   \"}").status,
        400
    );
    assert_eq!(tratar("GET", "/api/auditar", "").status, 405);
    assert_eq!(tratar("POST", "/api/exemplo", "{}").status, 405);
    assert_eq!(tratar("DELETE", "/", "").status, 405);
    assert_eq!(tratar("GET", "/nao-existe", "").status, 404);
    assert_eq!(tratar("POST", "/api/outra", "{}").status, 404);
}

#[test]
fn grafico_byte_a_byte() {
    let gerado = grafico_svg(&exemplo());
    let gravado = std::fs::read_to_string("assets/grafico.svg")
        .expect("assets/grafico.svg deve existir");
    assert_eq!(gerado, gravado);
    assert!(gerado.contains("principal"));
    assert!(gerado.contains("816"));
    assert!(gerado.contains("35/100"));
}
