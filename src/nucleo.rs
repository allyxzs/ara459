//! Núcleo do Poço: leitura de configs de pool/timeout e auditoria.
//!
//! Formatos aceitos (texto livre, linha a linha):
//! - `chave=valor` e `chave: valor` (properties, `.env`, INI, YAML
//!   simples, TOML simples);
//! - seções `[principal]` ou `principal:` agrupando um pool;
//! - prefixo pontilhado: `principal.maximumPoolSize=20`,
//!   `spring.datasource.hikari.maximum-pool-size=20`;
//! - durações com sufixo (`30000ms`, `30s`, `10m`, `1h`, `PT30S`) ou
//!   número puro (ver [`duracao_ms`] para a heurística de unidade);
//! - trechos de código colados junto, para a heurística de vazamento
//!   (aquisições × liberações × guardas `finally`/`defer`/`using`).
//!
//! Chaves globais reconhecidas: `global.instancias` (ou `replicas`)
//! e `banco.maxConexoes` (teto do banco), para projetar
//! `soma dos pools × instâncias` contra o teto. Carga por pool:
//! `requisicoesPorSegundo` + `duracaoMediaMs` estimam a concorrência
//! necessária pela lei de Little (`λ × duração`).

use std::collections::BTreeMap;

/// Um pool reconhecido no texto, com os campos já normalizados.
/// Timeouts/limiares estão em milissegundos; `0`/negativo preserva o
/// sentido de "desligado/infinito" das bibliotecas usuais.
#[derive(Debug, Clone, PartialEq)]
pub struct Pool {
    pub nome: String,
    pub maximo: Option<i64>,
    pub minimo_ocioso: Option<i64>,
    pub timeout_conexao_ms: Option<i64>,
    pub timeout_socket_ms: Option<i64>,
    pub timeout_ocioso_ms: Option<i64>,
    pub vida_maxima_ms: Option<i64>,
    pub limiar_vazamento_ms: Option<i64>,
    pub validacao: bool,
    pub threads: Option<i64>,
    pub requisicoes_por_segundo: Option<f64>,
    pub duracao_media_ms: Option<f64>,
    /// Concorrência estimada pela lei de Little, se houver carga.
    pub necessaria: Option<i64>,
    /// `necessaria / maximo × 100`, se ambos existirem.
    pub utilizacao_pct: Option<f64>,
}

impl Pool {
    fn novo(nome: &str) -> Pool {
        Pool {
            nome: nome.to_string(),
            maximo: None,
            minimo_ocioso: None,
            timeout_conexao_ms: None,
            timeout_socket_ms: None,
            timeout_ocioso_ms: None,
            vida_maxima_ms: None,
            limiar_vazamento_ms: None,
            validacao: false,
            threads: None,
            requisicoes_por_segundo: None,
            duracao_media_ms: None,
            necessaria: None,
            utilizacao_pct: None,
        }
    }
}

/// Um achado da auditoria. `severidade`: `"erro"`, `"aviso"` ou
/// `"info"`; `tipo` é um código estável para testes e API.
#[derive(Debug, Clone, PartialEq)]
pub struct Achado {
    pub severidade: &'static str,
    pub tipo: &'static str,
    pub pool: Option<String>,
    pub linha: Option<usize>,
    pub mensagem: String,
}

/// Resultado completo de uma auditoria.
#[derive(Debug, Clone, PartialEq)]
pub struct Auditoria {
    pub pools: Vec<Pool>,
    pub achados: Vec<Achado>,
    /// Soma dos `maximo` positivos de todos os pools.
    pub total_maximo: i64,
    pub instancias: Option<i64>,
    pub banco_maximo: Option<i64>,
    /// `total_maximo × instancias`, se as instâncias forem conhecidas.
    pub projecao: Option<i64>,
    pub aquisicoes: usize,
    pub liberacoes: usize,
    pub guardas: usize,
    pub pools_criados: usize,
    pub pools_fechados: usize,
    /// 100 − 6·erros − 3·avisos − infos, com piso em 0.
    pub nota: i64,
}

impl Auditoria {
    pub fn contar(&self, severidade: &str) -> usize {
        self.achados
            .iter()
            .filter(|a| a.severidade == severidade)
            .count()
    }
}

/// Inteiro com separador de milhar pt-BR: `1234567` → `"1.234.567"`.
pub fn inteiro_pt(n: i64) -> String {
    let sinal = if n < 0 { "-" } else { "" };
    let digitos = n.unsigned_abs().to_string();
    let mut saida = String::new();
    for (i, c) in digitos.chars().enumerate() {
        if i > 0 && (digitos.len() - i) % 3 == 0 {
            saida.push('.');
        }
        saida.push(c);
    }
    format!("{}{}", sinal, saida)
}

/// Decimal pt-BR com uma casa: `90.0` → `"90,0"`.
pub fn decimal_pt(x: f64) -> String {
    format!("{:.1}", x).replace('.', ",")
}

/// Duração legível a partir de milissegundos: `30000` → `"30 s"`,
/// `600000` → `"10 min"`, `0`/negativo → `"infinito/desligado"`.
pub fn duracao_legivel(ms: i64) -> String {
    if ms <= 0 {
        return "infinito/desligado".to_string();
    }
    if ms < 1000 {
        format!("{} ms", inteiro_pt(ms))
    } else if ms < 60_000 {
        let s = ms as f64 / 1000.0;
        if ms % 1000 == 0 {
            format!("{} s", inteiro_pt(ms / 1000))
        } else {
            format!("{} s", decimal_pt(s))
        }
    } else if ms < 3_600_000 {
        let m = ms as f64 / 60_000.0;
        if ms % 60_000 == 0 {
            format!("{} min", inteiro_pt(ms / 60_000))
        } else {
            format!("{} min", decimal_pt(m))
        }
    } else {
        let h = ms as f64 / 3_600_000.0;
        if ms % 3_600_000 == 0 {
            format!("{} h", inteiro_pt(ms / 3_600_000))
        } else {
            format!("{} h", decimal_pt(h))
        }
    }
}

fn normalizar(chave: &str) -> String {
    chave
        .chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(|c| c.to_lowercase())
        .collect()
}

/// Campo reconhecido de um pool (ou chave global).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Campo {
    Maximo,
    MinimoOcioso,
    TimeoutConexao,
    TimeoutSocket,
    TimeoutOcioso,
    VidaMaxima,
    LimiarVazamento,
    Validacao,
    Threads,
    RequisicoesPorSegundo,
    DuracaoMedia,
    Instancias,
    BancoMaximo,
}

fn campo_de(chave_normalizada: &str) -> Option<Campo> {
    Some(match chave_normalizada {
        "maximumpoolsize" | "maxpoolsize" | "poolsize" | "maxconnections"
        | "connectionlimit" | "poolsizemax" | "maxsize" | "poolmax"
        | "maximumpool" | "maxopenconns" | "maxopenconnections" | "poollimit"
        | "limit" => Campo::Maximo,
        "minimumidle" | "minidle" | "minpoolsize" | "poolmin" | "minimumpool"
        | "minsize" | "minopenconns" | "minconnections" => Campo::MinimoOcioso,
        "connectiontimeout" | "acquiretimeout" | "pooltimeout" | "maxwait"
        | "maxwaitmillis" | "connectionacquiretimeout" | "waittimeout"
        | "connectiontimeoutms" | "acquiretimeoutms" => {
            Campo::TimeoutConexao
        }
        "sockettimeout" | "readtimeout" | "networktimeout" | "connecttimeout"
        | "connectionestablishmenttimeout" | "writetimeout"
        | "sockettimeoutms" | "readtimeoutms" => Campo::TimeoutSocket,
        "idletimeout" | "maxidletime" | "idletime" | "poolidletimeout"
        | "maxidle" | "idletimeoutms" => Campo::TimeoutOcioso,
        "maxlifetime" | "maximumlifetime" | "connectionmaxlifetime"
        | "lifetime" | "maxconnlifetime" | "connmaxlifetime" => Campo::VidaMaxima,
        "leakdetectionthreshold" | "leakdetection" | "leakthreshold"
        | "leakdetectionthresholdms" => Campo::LimiarVazamento,
        "validationtimeout" | "connectiontestquery" | "testonborrow"
        | "testonreturn" | "validationquery" | "keepalivetime"
        | "testwhileidle" => Campo::Validacao,
        "threads" | "workers" | "maxthreads" | "threadpool" | "threadpoolsize" => {
            Campo::Threads
        }
        "requisicoesporsegundo" | "requestspersecond" | "rps" | "taxachegada"
        | "arrivalrate" | "reqporsegundo" => Campo::RequisicoesPorSegundo,
        "duracaomediams" | "duracaomediamms" | "duracaomediam" | "duracaomedia"
        | "averagedurationms" | "averageduration" | "servicetimems"
        | "tempomedioms" | "tempomedio" => Campo::DuracaoMedia,
        "instancias" | "instances" | "replicas" | "replicascount"
        | "numerodeinstancias" => Campo::Instancias,
        "bancomaxconexoes" | "dbmaxconnections" | "databasemaxconnections"
        | "maxconnectionsdatabase" | "tetodobanco" => Campo::BancoMaximo,
        _ => return None,
    })
}

const PREFIXOS_GENERICOS: &[&str] = &[
    "spring",
    "datasource",
    "hikari",
    "pool",
    "database",
    "db",
    "app",
    "aplicacao",
    "config",
    "connection",
    "connections",
    "jdbc",
];

/// Extrai o primeiro número de um valor (`"20"`, `"-1"`, `"0,15"`,
/// `"30s"`), devolvendo o número e o resto do texto.
fn numero_e_resto(valor: &str) -> Option<(f64, String)> {
    let texto = valor.trim().trim_matches(|c| c == '"' || c == '\'');
    let mut fim = 0usize;
    let bytes = texto.as_bytes();
    if fim < bytes.len() && (bytes[fim] == b'-' || bytes[fim] == b'+') {
        fim += 1;
    }
    let mut viu_digito = false;
    let mut viu_ponto = false;
    while fim < bytes.len() {
        let b = bytes[fim];
        if b.is_ascii_digit() {
            viu_digito = true;
            fim += 1;
        } else if (b == b'.' || b == b',') && !viu_ponto {
            // Vírgula/ponto só é decimal se houver dígito depois.
            if bytes.get(fim + 1).map(|c| c.is_ascii_digit()) == Some(true) {
                viu_ponto = true;
                fim += 1;
            } else {
                break;
            }
        } else {
            break;
        }
    }
    if !viu_digito {
        return None;
    }
    let numero: f64 = texto[..fim].replace(',', ".").parse().ok()?;
    Some((numero, texto[fim..].trim().to_lowercase()))
}

/// Converte um valor de timeout para milissegundos.
///
/// - Sufixo explícito manda: `ms`, `s`/`seg`/`seconds`, `m`/`min`,
///   `h`, e ISO 8601 simples (`PT30S`, `PT10M`, `PT1H`).
/// - Chave com `seconds`/`segundos` no nome: número puro é segundo;
///   chave com `millis`/`ms`: é milissegundo.
/// - Número puro sem pista: `1..=120` é lido como segundos (30 ms de
///   espera por conexão não faz sentido em biblioteca nenhuma) e
///   acima disso como milissegundos (estilo HikariCP). A ambiguidade
///   está documentada nas limitações — sufixo explícito evita o chute.
/// - `0` e negativos passam como estão: é o "infinito/desligado".
pub fn duracao_ms(chave_original: &str, valor: &str) -> Option<i64> {
    let texto = valor.trim().trim_matches(|c| c == '"' || c == '\'');
    if let Some(iso) = texto.strip_prefix("PT").or_else(|| texto.strip_prefix("pt")) {
        let (numero, resto) = numero_e_resto(iso)?;
        let fator = match resto.as_str() {
            "s" => 1_000.0,
            "m" => 60_000.0,
            "h" => 3_600_000.0,
            _ => return None,
        };
        return Some((numero * fator).round() as i64);
    }
    let (numero, resto) = numero_e_resto(texto)?;
    if numero <= 0.0 {
        return Some(numero.round() as i64);
    }
    let chave = chave_original.to_lowercase();
    let fator = if resto.starts_with("ms") || resto.starts_with("milli") {
        1.0
    } else if resto.starts_with("min") || resto == "m" {
        60_000.0
    } else if resto.starts_with('h') {
        3_600_000.0
    } else if resto.starts_with('s') {
        1_000.0
    } else if !resto.is_empty() {
        return None;
    } else if chave.contains("second") || chave.contains("segundo") {
        1_000.0
    } else if chave.contains("milli") || chave.ends_with("ms") {
        1.0
    } else if numero <= 120.0 {
        1_000.0
    } else {
        1.0
    };
    Some((numero * fator).round() as i64)
}

fn inteiro_de(valor: &str) -> Option<i64> {
    let (numero, resto) = numero_e_resto(valor)?;
    if resto.is_empty() {
        Some(numero.round() as i64)
    } else {
        None
    }
}

fn decimal_de(valor: &str) -> Option<f64> {
    let (numero, resto) = numero_e_resto(valor)?;
    if resto.is_empty() {
        Some(numero)
    } else {
        None
    }
}

fn achado(
    severidade: &'static str,
    tipo: &'static str,
    pool: Option<&str>,
    linha: Option<usize>,
    mensagem: String,
) -> Achado {
    Achado {
        severidade,
        tipo,
        pool: pool.map(|p| p.to_string()),
        linha,
        mensagem,
    }
}

fn contar_ocorrencias(texto_minusculo: &str, padroes: &[&str]) -> usize {
    padroes
        .iter()
        .map(|p| texto_minusculo.matches(p).count())
        .sum()
}

/// Audita o texto (config e, opcionalmente, código colado junto).
/// Função pura e determinística: mesmo texto, mesma auditoria.
pub fn auditar(texto: &str) -> Auditoria {
    let mut pools: Vec<Pool> = Vec::new();
    let mut achados: Vec<Achado> = Vec::new();
    let mut secao: Option<String> = None;
    let mut instancias: Option<i64> = None;
    let mut banco_maximo: Option<i64> = None;
    let mut vistos: BTreeMap<(String, Campo), usize> = BTreeMap::new();

    let indice_pool = |pools: &mut Vec<Pool>, nome: &str| -> usize {
        if let Some(i) = pools.iter().position(|p| p.nome == nome) {
            i
        } else {
            pools.push(Pool::novo(nome));
            pools.len() - 1
        }
    };

    for (numero_linha, linha_bruta) in texto.lines().enumerate() {
        let linha = numero_linha + 1;
        let conteudo = linha_bruta.trim();
        if conteudo.is_empty()
            || conteudo.starts_with('#')
            || conteudo.starts_with("//")
            || conteudo.starts_with(';')
        {
            continue;
        }
        // Seção INI: [principal]
        if conteudo.starts_with('[') && conteudo.ends_with(']') && conteudo.len() > 2 {
            secao = Some(conteudo[1..conteudo.len() - 1].trim().to_string());
            continue;
        }
        // Seção YAML simples: principal:
        if conteudo.ends_with(':')
            && !conteudo.contains('=')
            && !conteudo.contains(' ')
            && conteudo[..conteudo.len() - 1]
                .chars()
                .all(|c| c.is_alphanumeric() || c == '_' || c == '-' || c == '.')
        {
            secao = Some(conteudo[..conteudo.len() - 1].to_string());
            continue;
        }
        // chave=valor ou chave: valor (o primeiro separador manda).
        let separador = match (conteudo.find('='), conteudo.find(':')) {
            (Some(a), Some(b)) => Some(a.min(b)),
            (Some(a), None) => Some(a),
            (None, Some(b)) => Some(b),
            (None, None) => None,
        };
        let Some(sep) = separador else { continue };
        let chave_bruta = conteudo[..sep].trim().trim_matches(|c| c == '"' || c == '\'');
        let mut valor = conteudo[sep + 1..].trim().to_string();
        // Comentário de fim de linha em valor numérico simples.
        if let Some(pos) = valor.find(" #") {
            valor.truncate(pos);
            valor = valor.trim().to_string();
        }
        valor = valor
            .trim_end_matches(|c| c == ',' || c == ';')
            .trim()
            .to_string();
        if chave_bruta.is_empty() || valor.is_empty() || chave_bruta.contains(' ') {
            continue;
        }

        let partes: Vec<&str> = chave_bruta.split('.').collect();
        let ultimo = partes[partes.len() - 1];
        let prefixo = if partes.len() > 1 {
            Some(partes[..partes.len() - 1].join("."))
        } else {
            None
        };
        let prefixo_norm = prefixo.as_deref().map(normalizar);
        let campo = campo_de(&normalizar(ultimo)).or_else(|| {
            // Chave inteira pode ser a pista: banco.maxConexoes,
            // global.instancias, leakDetectionThreshold solto.
            campo_de(&normalizar(chave_bruta))
        });
        let Some(campo) = campo else { continue };

        // Chaves globais não criam pool.
        match campo {
            Campo::Instancias => {
                match inteiro_de(&valor) {
                    Some(n) if n > 0 => instancias = Some(n),
                    _ => achados.push(achado(
                        "erro",
                        "valor_invalido",
                        None,
                        Some(linha),
                        format!(
                            "Linha {}: instâncias com valor inválido ({:?}); esperado inteiro positivo.",
                            linha, valor
                        ),
                    )),
                }
                continue;
            }
            Campo::BancoMaximo => {
                match inteiro_de(&valor) {
                    Some(n) if n > 0 => banco_maximo = Some(n),
                    _ => achados.push(achado(
                        "erro",
                        "valor_invalido",
                        None,
                        Some(linha),
                        format!(
                            "Linha {}: teto do banco com valor inválido ({:?}); esperado inteiro positivo.",
                            linha, valor
                        ),
                    )),
                }
                continue;
            }
            _ => {}
        }
        // maxConexoes sob prefixo banco/db é o teto do banco, não pool.
        if campo == Campo::Maximo
            && matches!(prefixo_norm.as_deref(), Some("banco") | Some("db") | Some("database"))
        {
            match inteiro_de(&valor) {
                Some(n) if n > 0 => banco_maximo = Some(n),
                _ => achados.push(achado(
                    "erro",
                    "valor_invalido",
                    None,
                    Some(linha),
                    format!(
                        "Linha {}: teto do banco com valor inválido ({:?}).",
                        linha, valor
                    ),
                )),
            }
            continue;
        }

        // Nome do pool: seção própria, senão prefixo próprio, senão
        // o pool padrão ("principal").
        let nome_pool = if let Some(s) = &secao {
            if PREFIXOS_GENERICOS.contains(&normalizar(s).as_str()) {
                "principal".to_string()
            } else {
                s.clone()
            }
        } else if let Some(p) = &prefixo {
            let primeiro = normalizar(p.split('.').next().unwrap_or(""));
            if PREFIXOS_GENERICOS.contains(&primeiro.as_str())
                || primeiro == "global"
                || primeiro == "carga"
            {
                "principal".to_string()
            } else {
                p.clone()
            }
        } else {
            "principal".to_string()
        };

        let idx = indice_pool(&mut pools, &nome_pool);
        if let Some(anterior) = vistos.insert((nome_pool.clone(), campo), linha) {
            achados.push(achado(
                "aviso",
                "chave_duplicada",
                Some(&nome_pool),
                Some(linha),
                format!(
                    "Pool {}: chave repetida na linha {} (antes na linha {}); vale a última.",
                    nome_pool, linha, anterior
                ),
            ));
        }

        let invalido = |achados: &mut Vec<Achado>, o_que: &str| {
            achados.push(achado(
                "erro",
                "valor_invalido",
                Some(&nome_pool),
                Some(linha),
                format!(
                    "Pool {}, linha {}: {} com valor inválido ({:?}).",
                    nome_pool, linha, o_que, valor
                ),
            ));
        };

        match campo {
            Campo::Maximo => match inteiro_de(&valor) {
                Some(n) => pools[idx].maximo = Some(n),
                None => invalido(&mut achados, "tamanho máximo do pool"),
            },
            Campo::MinimoOcioso => match inteiro_de(&valor) {
                Some(n) => pools[idx].minimo_ocioso = Some(n),
                None => invalido(&mut achados, "mínimo ocioso"),
            },
            Campo::TimeoutConexao => match duracao_ms(ultimo, &valor) {
                Some(n) => pools[idx].timeout_conexao_ms = Some(n),
                None => invalido(&mut achados, "timeout de espera por conexão"),
            },
            Campo::TimeoutSocket => match duracao_ms(ultimo, &valor) {
                Some(n) => pools[idx].timeout_socket_ms = Some(n),
                None => invalido(&mut achados, "timeout de socket/leitura"),
            },
            Campo::TimeoutOcioso => match duracao_ms(ultimo, &valor) {
                Some(n) => pools[idx].timeout_ocioso_ms = Some(n),
                None => invalido(&mut achados, "timeout de ociosidade"),
            },
            Campo::VidaMaxima => match duracao_ms(ultimo, &valor) {
                Some(n) => pools[idx].vida_maxima_ms = Some(n),
                None => invalido(&mut achados, "vida máxima da conexão"),
            },
            Campo::LimiarVazamento => match duracao_ms(ultimo, &valor) {
                Some(n) => pools[idx].limiar_vazamento_ms = Some(n),
                None => invalido(&mut achados, "limiar de detecção de vazamento"),
            },
            Campo::Validacao => {
                let v = valor.to_lowercase();
                if v != "false" && v != "0" && v != "off" && v != "no" {
                    pools[idx].validacao = true;
                }
            }
            Campo::Threads => match inteiro_de(&valor) {
                Some(n) => pools[idx].threads = Some(n),
                None => invalido(&mut achados, "número de threads"),
            },
            Campo::RequisicoesPorSegundo => match decimal_de(&valor) {
                Some(n) if n >= 0.0 => pools[idx].requisicoes_por_segundo = Some(n),
                _ => invalido(&mut achados, "requisições por segundo"),
            },
            Campo::DuracaoMedia => match decimal_de(&valor) {
                Some(n) if n >= 0.0 => {
                    // Chave sem "ms" e valor pequeno: segundos.
                    let ms = if normalizar(ultimo).ends_with("ms") || n >= 5.0 {
                        n
                    } else {
                        n * 1000.0
                    };
                    pools[idx].duracao_media_ms = Some(ms);
                }
                _ => invalido(&mut achados, "duração média"),
            },
            Campo::Instancias | Campo::BancoMaximo => unreachable!(),
        }
    }

    // Carga estimada (lei de Little) por pool.
    for pool in pools.iter_mut() {
        if let (Some(rps), Some(duracao)) =
            (pool.requisicoes_por_segundo, pool.duracao_media_ms)
        {
            let necessaria = (rps * duracao / 1000.0).ceil() as i64;
            pool.necessaria = Some(necessaria);
            if let Some(maximo) = pool.maximo {
                if maximo > 0 {
                    pool.utilizacao_pct =
                        Some(necessaria as f64 / maximo as f64 * 100.0);
                }
            }
        }
    }

    // ---- Regras por pool ----
    for pool in &pools {
        let nome = pool.nome.as_str();
        match pool.maximo {
            None => achados.push(achado(
                "aviso",
                "pool_sem_tamanho",
                Some(nome),
                None,
                format!(
                    "Pool {}: tamanho máximo não declarado — vale o padrão da biblioteca, que ninguém escolheu.",
                    nome
                ),
            )),
            Some(maximo) if maximo <= 0 => achados.push(achado(
                "erro",
                "pool_invalido",
                Some(nome),
                None,
                format!(
                    "Pool {}: tamanho máximo {} não é um pool; esperado inteiro positivo.",
                    nome,
                    inteiro_pt(maximo)
                ),
            )),
            Some(maximo) if maximo <= 2 => achados.push(achado(
                "erro",
                "pool_pequeno",
                Some(nome),
                None,
                format!(
                    "Pool {}: máximo de {} conexão(ões) — qualquer concorrência vira fila; o poço seca na primeira sede.",
                    nome,
                    inteiro_pt(maximo)
                ),
            )),
            Some(maximo) if maximo <= 5 => achados.push(achado(
                "aviso",
                "pool_pequeno",
                Some(nome),
                None,
                format!(
                    "Pool {}: máximo de {} conexões é pequeno; confira se a carga cabe (lei de Little) antes do pico.",
                    nome,
                    inteiro_pt(maximo)
                ),
            )),
            Some(maximo) if maximo >= 200 => achados.push(achado(
                "erro",
                "pool_grande",
                Some(nome),
                None,
                format!(
                    "Pool {}: máximo de {} conexões por instância — o banco vira o gargalo e cada conexão ociosa custa memória lá.",
                    nome,
                    inteiro_pt(maximo)
                ),
            )),
            Some(maximo) if maximo >= 100 => achados.push(achado(
                "aviso",
                "pool_grande",
                Some(nome),
                None,
                format!(
                    "Pool {}: máximo de {} conexões é grande; multiplique pelas instâncias e compare com o teto do banco.",
                    nome,
                    inteiro_pt(maximo)
                ),
            )),
            _ => {}
        }

        match (pool.minimo_ocioso, pool.maximo) {
            (None, _) => achados.push(achado(
                "info",
                "minimo_ausente",
                Some(nome),
                None,
                format!(
                    "Pool {}: minimumIdle não declarado; o piso de conexões prontas fica por conta do padrão.",
                    nome
                ),
            )),
            (Some(minimo), _) if minimo < 0 => achados.push(achado(
                "erro",
                "minimo_invalido",
                Some(nome),
                None,
                format!(
                    "Pool {}: minimumIdle negativo ({}) não faz sentido.",
                    nome,
                    inteiro_pt(minimo)
                ),
            )),
            (Some(minimo), Some(maximo)) if minimo > maximo => achados.push(achado(
                "erro",
                "minimo_maior_que_maximo",
                Some(nome),
                None,
                format!(
                    "Pool {}: minimumIdle ({}) maior que o máximo ({}); a biblioteca vai corrigir por você, do jeito dela.",
                    nome,
                    inteiro_pt(minimo),
                    inteiro_pt(maximo)
                ),
            )),
            (Some(minimo), Some(maximo)) if minimo == maximo && maximo > 0 => {
                achados.push(achado(
                    "info",
                    "pool_fixo",
                    Some(nome),
                    None,
                    format!(
                        "Pool {}: minimumIdle igual ao máximo ({}): pool fixo, sem encolher em hora morta.",
                        nome,
                        inteiro_pt(maximo)
                    ),
                ))
            }
            _ => {}
        }

        match pool.timeout_conexao_ms {
            None => achados.push(achado(
                "erro",
                "timeout_conexao_ausente",
                Some(nome),
                None,
                format!(
                    "Pool {}: sem timeout de espera por conexão — com o pool esgotado, a thread espera o padrão da biblioteca (ou para sempre).",
                    nome
                ),
            )),
            Some(ms) if ms <= 0 => achados.push(achado(
                "erro",
                "timeout_conexao_infinito",
                Some(nome),
                None,
                format!(
                    "Pool {}: timeout de espera por conexão em {} ({}) — fila sem prazo é thread presa sem prazo.",
                    nome,
                    inteiro_pt(ms),
                    duracao_legivel(ms)
                ),
            )),
            Some(ms) if ms < 1_000 => achados.push(achado(
                "aviso",
                "timeout_conexao_curto",
                Some(nome),
                None,
                format!(
                    "Pool {}: espera por conexão de só {} — sob pico, estoura antes de a conexão voltar.",
                    nome,
                    duracao_legivel(ms)
                ),
            )),
            Some(ms) if ms > 60_000 => achados.push(achado(
                "aviso",
                "timeout_conexao_longo",
                Some(nome),
                None,
                format!(
                    "Pool {}: espera por conexão de {} prende a thread tempo demais; falhar rápido costuma ser melhor.",
                    nome,
                    duracao_legivel(ms)
                ),
            )),
            _ => {}
        }

        match pool.timeout_socket_ms {
            None => achados.push(achado(
                "aviso",
                "timeout_socket_ausente",
                Some(nome),
                None,
                format!(
                    "Pool {}: sem timeout de socket/leitura — uma consulta travada no banco segura a conexão (e a thread) indefinidamente.",
                    nome
                ),
            )),
            Some(ms) if ms <= 0 => achados.push(achado(
                "erro",
                "timeout_socket_infinito",
                Some(nome),
                None,
                format!(
                    "Pool {}: timeout de socket/leitura em {} ({}) — leitura sem prazo, conexão refém.",
                    nome,
                    inteiro_pt(ms),
                    duracao_legivel(ms)
                ),
            )),
            Some(ms) if ms > 120_000 => achados.push(achado(
                "aviso",
                "timeout_socket_longo",
                Some(nome),
                None,
                format!(
                    "Pool {}: timeout de socket/leitura de {} é longo; a conexão fica ocupada muito além do útil.",
                    nome,
                    duracao_legivel(ms)
                ),
            )),
            Some(ms) if ms < 1_000 => achados.push(achado(
                "aviso",
                "timeout_socket_curto",
                Some(nome),
                None,
                format!(
                    "Pool {}: timeout de socket/leitura de só {} pode cortar consultas legítimas.",
                    nome,
                    duracao_legivel(ms)
                ),
            )),
            _ => {}
        }

        match pool.timeout_ocioso_ms {
            None => achados.push(achado(
                "info",
                "timeout_ocioso_ausente",
                Some(nome),
                None,
                format!(
                    "Pool {}: idleTimeout não declarado; conexões ociosas acima do mínimo podem ficar morando no pool.",
                    nome
                ),
            )),
            Some(ms) if ms <= 0 => achados.push(achado(
                "aviso",
                "timeout_ocioso_desligado",
                Some(nome),
                None,
                format!(
                    "Pool {}: idleTimeout em {} ({}) — conexão ociosa nunca aposenta por ociosidade.",
                    nome,
                    inteiro_pt(ms),
                    duracao_legivel(ms)
                ),
            )),
            Some(ms) if ms < 10_000 => achados.push(achado(
                "aviso",
                "timeout_ocioso_curto",
                Some(nome),
                None,
                format!(
                    "Pool {}: idleTimeout de {} aposenta conexão rápido demais; abrir conexão é caro (TCP+TLS+auth).",
                    nome,
                    duracao_legivel(ms)
                ),
            )),
            _ => {}
        }
        if let (Some(ocioso), Some(vida)) = (pool.timeout_ocioso_ms, pool.vida_maxima_ms) {
            if ocioso > 0 && vida > 0 && ocioso >= vida {
                achados.push(achado(
                    "aviso",
                    "ocioso_maior_que_vida",
                    Some(nome),
                    None,
                    format!(
                        "Pool {}: idleTimeout ({}) maior ou igual à vida máxima ({}); a aposentadoria por ociosidade nunca chega.",
                        nome,
                        duracao_legivel(ocioso),
                        duracao_legivel(vida)
                    ),
                ));
            }
        }

        match pool.vida_maxima_ms {
            None => achados.push(achado(
                "info",
                "vida_maxima_ausente",
                Some(nome),
                None,
                format!(
                    "Pool {}: maxLifetime não declarado; conexões velhas podem sobreviver a failover e balanceador.",
                    nome
                ),
            )),
            Some(ms) if ms <= 0 => achados.push(achado(
                "aviso",
                "vida_maxima_infinita",
                Some(nome),
                None,
                format!(
                    "Pool {}: maxLifetime em {} ({}) — conexão imortal não percebe failover nem troca de nó.",
                    nome,
                    inteiro_pt(ms),
                    duracao_legivel(ms)
                ),
            )),
            Some(ms) if ms < 60_000 => achados.push(achado(
                "aviso",
                "vida_maxima_curta",
                Some(nome),
                None,
                format!(
                    "Pool {}: maxLifetime de {} recicla conexão sem parar (churn de abertura).",
                    nome,
                    duracao_legivel(ms)
                ),
            )),
            Some(ms) if ms > 14_400_000 => achados.push(achado(
                "aviso",
                "vida_maxima_longa",
                Some(nome),
                None,
                format!(
                    "Pool {}: maxLifetime de {} é longo; depois de um failover, conexões velhas demoram a sair.",
                    nome,
                    duracao_legivel(ms)
                ),
            )),
            _ => {}
        }

        match pool.limiar_vazamento_ms {
            None => achados.push(achado(
                "aviso",
                "deteccao_vazamento_ausente",
                Some(nome),
                None,
                format!(
                    "Pool {}: sem detecção de vazamento (leakDetectionThreshold) — conexão esquecida some em silêncio até o pool secar.",
                    nome
                ),
            )),
            Some(ms) if ms <= 0 => achados.push(achado(
                "aviso",
                "deteccao_vazamento_desligada",
                Some(nome),
                None,
                format!(
                    "Pool {}: detecção de vazamento desligada ({}); vazamento aqui só aparece como timeout dos outros.",
                    nome,
                    inteiro_pt(ms)
                ),
            )),
            Some(ms) if ms < 2_000 => achados.push(achado(
                "aviso",
                "limiar_vazamento_curto",
                Some(nome),
                None,
                format!(
                    "Pool {}: limiar de vazamento de {} é curto demais; uso legítimo vira falso positivo (o HikariCP pede ≥ 2 s).",
                    nome,
                    duracao_legivel(ms)
                ),
            )),
            Some(ms) if ms > 300_000 => achados.push(achado(
                "info",
                "limiar_vazamento_longo",
                Some(nome),
                None,
                format!(
                    "Pool {}: limiar de vazamento de {} avisa tarde; a conexão esquecida já fez fila.",
                    nome,
                    duracao_legivel(ms)
                ),
            )),
            _ => {}
        }

        if !pool.validacao {
            achados.push(achado(
                "info",
                "sem_validacao",
                Some(nome),
                None,
                format!(
                    "Pool {}: nenhuma validação/keepalive declarada (validationTimeout, testOnBorrow, connectionTestQuery…); conexão morta pode ser entregue ao código.",
                    nome
                ),
            ));
        }

        if let (Some(threads), Some(maximo)) = (pool.threads, pool.maximo) {
            if maximo > 0 && threads > 0 && threads < maximo {
                achados.push(achado(
                    "info",
                    "mais_conexoes_que_threads",
                    Some(nome),
                    None,
                    format!(
                        "Pool {}: {} conexões para {} threads — sobra conexão que ninguém consegue usar ao mesmo tempo.",
                        nome,
                        inteiro_pt(maximo),
                        inteiro_pt(threads)
                    ),
                ));
            } else if maximo > 0 && threads > maximo * 10 {
                achados.push(achado(
                    "aviso",
                    "threads_demais_para_o_pool",
                    Some(nome),
                    None,
                    format!(
                        "Pool {}: {} threads disputando {} conexões; a fila de espera vira o gargalo.",
                        nome,
                        inteiro_pt(threads),
                        inteiro_pt(maximo)
                    ),
                ));
            }
        }

        if let (Some(necessaria), Some(maximo)) = (pool.necessaria, pool.maximo) {
            if maximo > 0 {
                let utilizacao = pool.utilizacao_pct.unwrap_or(0.0);
                if necessaria > maximo {
                    achados.push(achado(
                        "erro",
                        "pool_subdimensionado",
                        Some(nome),
                        None,
                        format!(
                            "Pool {}: a carga pede ~{} conexões simultâneas (lei de Little) e o máximo é {} — fila garantida no pico.",
                            nome,
                            inteiro_pt(necessaria),
                            inteiro_pt(maximo)
                        ),
                    ));
                } else if utilizacao >= 85.0 {
                    achados.push(achado(
                        "aviso",
                        "pouca_folga",
                        Some(nome),
                        None,
                        format!(
                            "Pool {}: a carga usa ~{} de {} conexões ({}%) — pouca folga para pico ou consulta lenta.",
                            nome,
                            inteiro_pt(necessaria),
                            inteiro_pt(maximo),
                            decimal_pt(utilizacao)
                        ),
                    ));
                } else if utilizacao <= 20.0 && maximo >= 20 {
                    achados.push(achado(
                        "info",
                        "folga_excessiva",
                        Some(nome),
                        None,
                        format!(
                            "Pool {}: a carga usa ~{} de {} conexões ({}%) — folga de sobra; talvez o pool possa encolher.",
                            nome,
                            inteiro_pt(necessaria),
                            inteiro_pt(maximo),
                            decimal_pt(utilizacao)
                        ),
                    ));
                }
            }
        }
    }

    if pools.is_empty() {
        achados.push(achado(
            "erro",
            "nenhum_pool",
            None,
            None,
            "Nenhuma chave de pool/timeout reconhecida no texto — confira se colou a config certa (maximumPoolSize, connectionTimeout, pool_size…).".to_string(),
        ));
    }

    // ---- Regras globais ----
    let total_maximo: i64 = pools
        .iter()
        .filter_map(|p| p.maximo)
        .filter(|m| *m > 0)
        .sum();
    if total_maximo >= 300 {
        achados.push(achado(
            "aviso",
            "soma_de_pools_grande",
            None,
            None,
            format!(
                "Soma dos pools: {} conexões por instância — antes de multiplicar pelas réplicas, já é muita água.",
                inteiro_pt(total_maximo)
            ),
        ));
    }
    let projecao = instancias.map(|n| total_maximo * n);
    if let (Some(proj), Some(teto)) = (projecao, banco_maximo) {
        if proj > teto {
            achados.push(achado(
                "erro",
                "projecao_acima_do_banco",
                None,
                None,
                format!(
                    "Projeção: {} conexões ({} por instância × {}) contra o teto de {} do banco — no pico, o banco recusa e o erro aparece longe da causa.",
                    inteiro_pt(proj),
                    inteiro_pt(total_maximo),
                    inteiro_pt(instancias.unwrap_or(1)),
                    inteiro_pt(teto)
                ),
            ));
        } else if teto > 0 && proj as f64 > teto as f64 * 0.8 {
            achados.push(achado(
                "aviso",
                "projecao_perto_do_teto",
                None,
                None,
                format!(
                    "Projeção: {} conexões contra o teto de {} do banco (acima de 80%) — pouca margem para outra aplicação no mesmo banco.",
                    inteiro_pt(proj),
                    inteiro_pt(teto)
                ),
            ));
        }
    } else if let (Some(n), None) = (instancias, banco_maximo) {
        if n > 1 && total_maximo > 0 {
            achados.push(achado(
                "info",
                "projecao_sem_teto",
                None,
                None,
                format!(
                    "Projeção: {} conexões ({} × {} instâncias), mas o teto do banco não foi declarado (banco.maxConexoes) para comparar.",
                    inteiro_pt(projecao.unwrap_or(0)),
                    inteiro_pt(total_maximo),
                    inteiro_pt(n)
                ),
            ));
        }
    }

    // ---- Heurística de vazamento no código colado ----
    // Contagem textual simples, documentada como heurística: não é
    // análise de fluxo, não entende alias nem RAII de verdade.
    let minusculo = texto.to_lowercase();
    let aquisicoes = contar_ocorrencias(
        &minusculo,
        &[
            "getconnection(",
            "borrowobject(",
            ".acquire(",
            "openconnection(",
            "createconnection(",
            "pool.get(",
            "getconn(",
        ],
    );
    let pools_criados = contar_ocorrencias(
        &minusculo,
        &[
            "hikaridatasource(",
            "createpool(",
            "new pool(",
            "sql.open(",
            "create_engine(",
        ],
    );
    let pools_fechados = contar_ocorrencias(
        &minusculo,
        &[
            "pool.close(",
            "datasource.close(",
            "pool.end(",
            "engine.dispose(",
            ".shutdown(",
        ],
    );
    // Liberações de conexão: close/release/return, descontando os
    // fechamentos de pool que também contêm "close(".
    let fechamentos = contar_ocorrencias(
        &minusculo,
        &[".close(", ".release(", "returnobject(", ".dispose("],
    );
    let liberacoes = fechamentos.saturating_sub(pools_fechados);
    let guardas = contar_ocorrencias(
        &minusculo,
        &["finally", "defer ", "using (", "using var", "try (", "ensure"],
    );

    if aquisicoes > liberacoes {
        achados.push(achado(
            "erro",
            "vazamento_provavel",
            None,
            None,
            format!(
                "Vazamento provável (heurística): {} aquisição(ões) de conexão no código colado e só {} liberação(ões) correspondente(s) — {} conexão(ões) podem nunca voltar ao poço.",
                inteiro_pt(aquisicoes as i64),
                inteiro_pt(liberacoes as i64),
                inteiro_pt((aquisicoes - liberacoes) as i64)
            ),
        ));
    } else if aquisicoes > 0 && guardas == 0 {
        achados.push(achado(
            "aviso",
            "liberacao_sem_garantia",
            None,
            None,
            format!(
                "Código colado: {} aquisição(ões) com liberação, mas nenhuma guarda (finally/defer/using/try-with-resources) — uma exceção no meio vaza a conexão.",
                inteiro_pt(aquisicoes as i64)
            ),
        ));
    }
    if pools_criados > pools_fechados {
        achados.push(achado(
            "aviso",
            "pool_sem_fechamento",
            None,
            None,
            format!(
                "Código colado: {} pool(s) criado(s) e {} fechamento(s) de pool — no desligamento, as conexões podem ficar penduradas no banco.",
                inteiro_pt(pools_criados as i64),
                inteiro_pt(pools_fechados as i64)
            ),
        ));
    }

    let erros = achados.iter().filter(|a| a.severidade == "erro").count() as i64;
    let avisos = achados.iter().filter(|a| a.severidade == "aviso").count() as i64;
    let infos = achados.iter().filter(|a| a.severidade == "info").count() as i64;
    let nota = (100 - 6 * erros - 3 * avisos - infos).max(0);

    Auditoria {
        pools,
        achados,
        total_maximo,
        instancias,
        banco_maximo,
        projecao,
        aquisicoes,
        liberacoes,
        guardas,
        pools_criados,
        pools_fechados,
        nota,
    }
}

/// Relatório de texto (demo/scan), em pt-BR e determinístico.
pub fn relatorio(auditoria: &Auditoria, cabecalho: &str) -> String {
    let mut s = String::new();
    s.push_str(&format!("{} · {}\n{}\n\n", crate::NOME, crate::SLOGAN, cabecalho));
    s.push_str(&format!(
        "Nota do nível da água: {}/100 · {} erro(s), {} aviso(s), {} info(s)\n",
        inteiro_pt(auditoria.nota),
        inteiro_pt(auditoria.contar("erro") as i64),
        inteiro_pt(auditoria.contar("aviso") as i64),
        inteiro_pt(auditoria.contar("info") as i64)
    ));
    s.push_str(&format!(
        "Pools: {} · soma dos máximos: {} conexões por instância",
        inteiro_pt(auditoria.pools.len() as i64),
        inteiro_pt(auditoria.total_maximo)
    ));
    if let (Some(proj), Some(n)) = (auditoria.projecao, auditoria.instancias) {
        s.push_str(&format!(
            " · projeção com {} instância(s): {}",
            inteiro_pt(n),
            inteiro_pt(proj)
        ));
        if let Some(teto) = auditoria.banco_maximo {
            s.push_str(&format!(" (teto do banco: {})", inteiro_pt(teto)));
        }
    }
    s.push_str("\n\n");

    for pool in &auditoria.pools {
        s.push_str(&format!("Pool {}\n", pool.nome));
        let campo_i = |rotulo: &str, valor: Option<i64>| match valor {
            Some(n) => format!("  {}: {}\n", rotulo, inteiro_pt(n)),
            None => format!("  {}: (não declarado)\n", rotulo),
        };
        let campo_d = |rotulo: &str, valor: Option<i64>| match valor {
            Some(ms) => format!("  {}: {}\n", rotulo, duracao_legivel(ms)),
            None => format!("  {}: (não declarado)\n", rotulo),
        };
        s.push_str(&campo_i("máximo de conexões", pool.maximo));
        s.push_str(&campo_i("mínimo ocioso", pool.minimo_ocioso));
        s.push_str(&campo_d("espera por conexão", pool.timeout_conexao_ms));
        s.push_str(&campo_d("socket/leitura", pool.timeout_socket_ms));
        s.push_str(&campo_d("ociosidade", pool.timeout_ocioso_ms));
        s.push_str(&campo_d("vida máxima", pool.vida_maxima_ms));
        s.push_str(&campo_d("limiar de vazamento", pool.limiar_vazamento_ms));
        s.push_str(&format!(
            "  validação/keepalive: {}\n",
            if pool.validacao { "declarada" } else { "não declarada" }
        ));
        if let Some(necessaria) = pool.necessaria {
            s.push_str(&format!(
                "  carga estimada: ~{} conexões simultâneas",
                inteiro_pt(necessaria)
            ));
            if let Some(utilizacao) = pool.utilizacao_pct {
                s.push_str(&format!(" ({}% do máximo)", decimal_pt(utilizacao)));
            }
            s.push('\n');
        }
        s.push('\n');
    }

    if auditoria.aquisicoes > 0 || auditoria.pools_criados > 0 {
        s.push_str(&format!(
            "Código colado (heurística): {} aquisição(ões), {} liberação(ões), {} guarda(s), {} pool(s) criado(s), {} fechado(s).\n\n",
            inteiro_pt(auditoria.aquisicoes as i64),
            inteiro_pt(auditoria.liberacoes as i64),
            inteiro_pt(auditoria.guardas as i64),
            inteiro_pt(auditoria.pools_criados as i64),
            inteiro_pt(auditoria.pools_fechados as i64)
        ));
    }

    s.push_str("Achados\n");
    if auditoria.achados.is_empty() {
        s.push_str("  Nenhum achado: nível bom, bomba em ordem. 💧\n");
    }
    for achado in &auditoria.achados {
        let marca = match achado.severidade {
            "erro" => "✗",
            "aviso" => "!",
            _ => "·",
        };
        s.push_str(&format!(
            "  [{} {}] {}\n",
            marca, achado.severidade, achado.mensagem
        ));
    }
    s
}
