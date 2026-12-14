//! Interface web local e API JSON, servidor HTTP mínimo em `std::net`.
//!
//! Escuta somente em `127.0.0.1:4590`. A decisão de rotas fica em
//! [`tratar`], função pura (método, caminho, corpo) → resposta,
//! testável sem abrir socket.
//!
//! Rotas:
//! - `GET /` — o poço artesiano (bomba manual, balde, nível da água);
//! - `GET /api/saude` — `{"ok":true,...}`;
//! - `GET /api/exemplo` — auditoria do exemplo fictício embutido;
//! - `POST /api/auditar` — corpo `{"texto":"<config e/ou código>"}`.
//!
//! Status: 200 sucesso, 400 entrada inválida, 404 rota desconhecida,
//! 405 método não permitido na rota. A API nunca lê arquivos do
//! disco, nunca conecta em banco e nunca executa comandos: recebe
//! texto e devolve a auditoria.

use crate::exemplo::{exemplo, TEXTO_EXEMPLO};
use crate::json::{analisar, Valor};
use crate::nucleo::{auditar, Auditoria};
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};

#[derive(Debug, Clone, PartialEq)]
pub struct Resposta {
    pub status: u16,
    pub tipo: &'static str,
    pub corpo: String,
}

fn json_resposta(status: u16, valor: Valor) -> Resposta {
    Resposta {
        status,
        tipo: "application/json; charset=utf-8",
        corpo: valor.para_texto(),
    }
}

fn erro(status: u16, mensagem: &str) -> Resposta {
    json_resposta(
        status,
        Valor::objeto(vec![
            ("ok", Valor::Bool(false)),
            ("erro", Valor::texto(mensagem)),
        ]),
    )
}

fn opcional_inteiro(valor: Option<i64>) -> Valor {
    match valor {
        Some(n) => Valor::inteiro(n),
        None => Valor::Nulo,
    }
}

fn opcional_decimal(valor: Option<f64>) -> Valor {
    match valor {
        Some(n) => Valor::Numero(n),
        None => Valor::Nulo,
    }
}

/// Auditoria → JSON da API.
pub fn auditoria_para_json(auditoria: &Auditoria) -> Valor {
    let pools: Vec<Valor> = auditoria
        .pools
        .iter()
        .map(|p| {
            Valor::objeto(vec![
                ("nome", Valor::texto(&p.nome)),
                ("maximo", opcional_inteiro(p.maximo)),
                ("minimo_ocioso", opcional_inteiro(p.minimo_ocioso)),
                ("timeout_conexao_ms", opcional_inteiro(p.timeout_conexao_ms)),
                ("timeout_socket_ms", opcional_inteiro(p.timeout_socket_ms)),
                ("timeout_ocioso_ms", opcional_inteiro(p.timeout_ocioso_ms)),
                ("vida_maxima_ms", opcional_inteiro(p.vida_maxima_ms)),
                (
                    "limiar_vazamento_ms",
                    opcional_inteiro(p.limiar_vazamento_ms),
                ),
                ("validacao", Valor::Bool(p.validacao)),
                ("threads", opcional_inteiro(p.threads)),
                (
                    "requisicoes_por_segundo",
                    opcional_decimal(p.requisicoes_por_segundo),
                ),
                ("duracao_media_ms", opcional_decimal(p.duracao_media_ms)),
                ("necessaria", opcional_inteiro(p.necessaria)),
                ("utilizacao_pct", opcional_decimal(p.utilizacao_pct)),
            ])
        })
        .collect();
    let achados: Vec<Valor> = auditoria
        .achados
        .iter()
        .map(|a| {
            Valor::objeto(vec![
                ("severidade", Valor::texto(a.severidade)),
                ("tipo", Valor::texto(a.tipo)),
                (
                    "pool",
                    match &a.pool {
                        Some(p) => Valor::texto(p),
                        None => Valor::Nulo,
                    },
                ),
                (
                    "linha",
                    match a.linha {
                        Some(l) => Valor::inteiro(l as i64),
                        None => Valor::Nulo,
                    },
                ),
                ("mensagem", Valor::texto(&a.mensagem)),
            ])
        })
        .collect();
    Valor::objeto(vec![
        ("ok", Valor::Bool(true)),
        ("nome", Valor::texto(crate::NOME)),
        ("slogan", Valor::texto(crate::SLOGAN)),
        (
            "resumo",
            Valor::objeto(vec![
                ("nota", Valor::inteiro(auditoria.nota)),
                ("pools", Valor::inteiro(auditoria.pools.len() as i64)),
                ("total_maximo", Valor::inteiro(auditoria.total_maximo)),
                ("instancias", opcional_inteiro(auditoria.instancias)),
                ("banco_maximo", opcional_inteiro(auditoria.banco_maximo)),
                ("projecao", opcional_inteiro(auditoria.projecao)),
                (
                    "aquisicoes",
                    Valor::inteiro(auditoria.aquisicoes as i64),
                ),
                (
                    "liberacoes",
                    Valor::inteiro(auditoria.liberacoes as i64),
                ),
                ("guardas", Valor::inteiro(auditoria.guardas as i64)),
                (
                    "pools_criados",
                    Valor::inteiro(auditoria.pools_criados as i64),
                ),
                (
                    "pools_fechados",
                    Valor::inteiro(auditoria.pools_fechados as i64),
                ),
                ("erros", Valor::inteiro(auditoria.contar("erro") as i64)),
                (
                    "avisos",
                    Valor::inteiro(auditoria.contar("aviso") as i64),
                ),
                ("infos", Valor::inteiro(auditoria.contar("info") as i64)),
            ]),
        ),
        ("pools", Valor::Lista(pools)),
        ("achados", Valor::Lista(achados)),
    ])
}

/// Decisão de rotas, pura e testável.
pub fn tratar(metodo: &str, caminho: &str, corpo: &str) -> Resposta {
    let rota = caminho.split('?').next().unwrap_or(caminho);
    match (metodo, rota) {
        ("GET", "/") => Resposta {
            status: 200,
            tipo: "text/html; charset=utf-8",
            corpo: pagina(),
        },
        ("GET", "/api/saude") => json_resposta(
            200,
            Valor::objeto(vec![
                ("ok", Valor::Bool(true)),
                ("nome", Valor::texto(crate::NOME)),
                ("slogan", Valor::texto(crate::SLOGAN)),
                ("porta", Valor::inteiro(crate::PORTA as i64)),
                ("endereco", Valor::texto(crate::ENDERECO)),
            ]),
        ),
        ("GET", "/api/exemplo") => {
            let mut valor = auditoria_para_json(&exemplo());
            if let Valor::Objeto(campos) = &mut valor {
                campos.push(("texto".to_string(), Valor::texto(TEXTO_EXEMPLO)));
            }
            json_resposta(200, valor)
        }
        ("POST", "/api/auditar") => {
            if corpo.len() > 262_144 {
                return erro(400, "texto grande demais (limite de 256 KiB)");
            }
            let documento = match analisar(corpo) {
                Ok(v) => v,
                Err(e) => return erro(400, &format!("JSON inválido: {}", e)),
            };
            let texto = match documento.campo("texto").and_then(|v| v.como_texto()) {
                Some(t) => t.to_string(),
                None => {
                    return erro(
                        400,
                        "corpo esperado: {\"texto\":\"<config de pool/timeout>\"}",
                    )
                }
            };
            if texto.trim().is_empty() {
                return erro(400, "texto vazio: cole a config do pool para auditar");
            }
            json_resposta(200, auditoria_para_json(&auditar(&texto)))
        }
        (_, "/") | (_, "/api/saude") | (_, "/api/exemplo") | (_, "/api/auditar") => {
            erro(405, "método não permitido nesta rota")
        }
        _ => erro(404, "rota desconhecida"),
    }
}

/// Sobe o servidor em `127.0.0.1:4590` (somente loopback).
pub fn servir() -> Result<(), String> {
    let ouvinte = TcpListener::bind(("127.0.0.1", crate::PORTA)).map_err(|e| {
        format!(
            "não consegui escutar em {}: {} (a porta já está em uso?)",
            crate::ENDERECO,
            e
        )
    })?;
    println!(
        "{} · {} — poço aberto em http://{} (Ctrl+C para fechar)",
        crate::NOME,
        crate::SLOGAN,
        crate::ENDERECO
    );
    for conexao in ouvinte.incoming() {
        match conexao {
            Ok(fluxo) => {
                std::thread::spawn(move || atender(fluxo));
            }
            Err(e) => eprintln!("conexão recusada: {}", e),
        }
    }
    Ok(())
}

fn atender(mut fluxo: TcpStream) {
    let _ = fluxo.set_read_timeout(Some(std::time::Duration::from_secs(10)));
    let mut dados: Vec<u8> = Vec::new();
    let mut pedaco = [0u8; 8192];
    let fim_cabecalho;
    loop {
        match fluxo.read(&mut pedaco) {
            Ok(0) => return,
            Ok(n) => {
                dados.extend_from_slice(&pedaco[..n]);
                if let Some(pos) = encontrar(&dados, b"\r\n\r\n") {
                    fim_cabecalho = pos + 4;
                    break;
                }
                if dados.len() > 65_536 {
                    responder(&mut fluxo, &erro(400, "cabeçalho grande demais"));
                    return;
                }
            }
            Err(_) => return,
        }
    }
    let cabecalho = String::from_utf8_lossy(&dados[..fim_cabecalho]).to_string();
    let mut linhas = cabecalho.lines();
    let primeira = linhas.next().unwrap_or("");
    let mut partes = primeira.split_whitespace();
    let metodo = partes.next().unwrap_or("").to_string();
    let caminho = partes.next().unwrap_or("/").to_string();
    let mut tamanho_corpo = 0usize;
    for linha in linhas {
        if let Some((nome, valor)) = linha.split_once(':') {
            if nome.trim().eq_ignore_ascii_case("content-length") {
                tamanho_corpo = valor.trim().parse().unwrap_or(0);
            }
        }
    }
    if tamanho_corpo > 262_144 {
        responder(&mut fluxo, &erro(400, "corpo grande demais (limite de 256 KiB)"));
        return;
    }
    let mut corpo_bytes = dados[fim_cabecalho..].to_vec();
    while corpo_bytes.len() < tamanho_corpo {
        match fluxo.read(&mut pedaco) {
            Ok(0) => break,
            Ok(n) => corpo_bytes.extend_from_slice(&pedaco[..n]),
            Err(_) => break,
        }
    }
    corpo_bytes.truncate(tamanho_corpo);
    let corpo = String::from_utf8_lossy(&corpo_bytes).to_string();
    let resposta = tratar(&metodo, &caminho, &corpo);
    responder(&mut fluxo, &resposta);
}

fn encontrar(dados: &[u8], padrao: &[u8]) -> Option<usize> {
    dados
        .windows(padrao.len())
        .position(|janela| janela == padrao)
}

fn responder(fluxo: &mut TcpStream, resposta: &Resposta) {
    let razao = match resposta.status {
        200 => "OK",
        400 => "Bad Request",
        404 => "Not Found",
        405 => "Method Not Allowed",
        _ => "Error",
    };
    let cabecalho = format!(
        "HTTP/1.1 {} {}\r\nContent-Type: {}\r\nContent-Length: {}\r\nConnection: close\r\nCache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\n\r\n",
        resposta.status,
        razao,
        resposta.tipo,
        resposta.corpo.len()
    );
    let _ = fluxo.write_all(cabecalho.as_bytes());
    let _ = fluxo.write_all(resposta.corpo.as_bytes());
    let _ = fluxo.flush();
}

/// A página do poço artesiano: tábua de config à esquerda, o poço
/// (bomba manual, balde, nível da água) no meio, placa de pedra com
/// os achados à direita. Sem CDN, fontes do sistema.
pub fn pagina() -> String {
    PAGINA.to_string()
}

const PAGINA: &str = r##"<!DOCTYPE html>
<html lang="pt-BR">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>ARA 459 — Poço · auditor de pools e timeouts</title>
<style>
  * { box-sizing: border-box; }
  body {
    margin: 0; padding: 18px 14px 30px;
    font-family: Georgia, "Times New Roman", serif;
    color: #2e4038;
    background:
      repeating-linear-gradient(0deg, rgba(90,107,96,.05) 0 2px, transparent 2px 26px),
      #e9dfc9;
  }
  header { text-align: center; margin-bottom: 16px; }
  .placa-madeira {
    display: inline-block; padding: 12px 34px 14px;
    background:
      repeating-linear-gradient(90deg, rgba(0,0,0,.08) 0 2px, transparent 2px 92px),
      linear-gradient(#8a5f36, #75502c);
    border: 3px solid #54391d; border-radius: 8px;
    box-shadow: 0 4px 0 rgba(84,57,29,.45);
    color: #fdf6e3;
  }
  .placa-madeira h1 { margin: 0; font-size: 30px; letter-spacing: .5px; }
  .placa-madeira p { margin: 2px 0 0; font-style: italic; font-size: 16px; color: #f3e2ba; }
  .prego { display:inline-block; width:9px; height:9px; border-radius:50%;
    background:#3d2c18; vertical-align: middle; margin: 0 10px; }
  main {
    display: grid; grid-template-columns: 340px minmax(320px, 460px) 1fr;
    gap: 16px; max-width: 1360px; margin: 0 auto; align-items: start;
  }
  @media (max-width: 1080px) { main { grid-template-columns: 1fr; } }
  .cartao {
    background: #f7efdb; border: 2px solid #b8a67e; border-radius: 10px;
    box-shadow: 0 3px 0 rgba(120,100,60,.35); padding: 16px;
  }
  .cartao h2 { margin: 0 0 6px; font-size: 19px; }
  .cartao .dica { margin: 0 0 10px; font-size: 13.5px; color: #5a6b60; line-height: 1.45; }
  textarea {
    width: 100%; height: 430px; resize: vertical;
    font-family: ui-monospace, "DejaVu Sans Mono", Menlo, Consolas, monospace;
    font-size: 12.5px; line-height: 1.5; color: #24332c;
    background:
      repeating-linear-gradient(0deg, transparent 0 18px, rgba(90,107,96,.14) 18px 19px),
      #fffdf4;
    border: 1px solid #b8a67e; border-radius: 6px; padding: 10px;
  }
  .botoes { display: flex; gap: 10px; margin-top: 12px; flex-wrap: wrap; }
  button {
    font-family: inherit; font-size: 15px; font-weight: bold; cursor: pointer;
    padding: 9px 16px; border-radius: 7px; border: 2px solid #54391d;
    background: linear-gradient(#a8743c, #8a5f36); color: #fdf6e3;
    box-shadow: 0 3px 0 #54391d;
  }
  button:active { transform: translateY(2px); box-shadow: 0 1px 0 #54391d; }
  button.secundario { background: #f7efdb; color: #54391d; }
  .cena { padding: 8px 8px 4px; background: linear-gradient(#dcead9 0 58%, #e6d7b4 58% 100%); }
  .cena svg { width: 100%; height: auto; display: block; }
  #nivel-rotulo { text-align: center; font-size: 17px; margin: 6px 0 10px; }
  #nivel-rotulo strong { font-size: 24px; }
  .placa-pedra {
    background:
      repeating-linear-gradient(0deg, rgba(0,0,0,.06) 0 2px, transparent 2px 54px),
      repeating-linear-gradient(90deg, rgba(0,0,0,.05) 0 2px, transparent 2px 118px),
      #d8d2c2;
    border-color: #8f8874;
  }
  .resumo { display: flex; gap: 8px; flex-wrap: wrap; margin: 8px 0 12px; }
  .selo {
    font-size: 13.5px; font-weight: bold; padding: 4px 11px; border-radius: 999px;
    border: 1.5px solid #8f8874; background: #f7efdb;
  }
  .selo.erro { background: #f6d9d2; border-color: #b3543f; color: #7c2d1d; }
  .selo.aviso { background: #f7e8c3; border-color: #b8862e; color: #6e4f10; }
  .selo.info { background: #d9e6e2; border-color: #2f7d8c; color: #1d4c55; }
  .pools { display: grid; gap: 8px; margin-bottom: 14px; }
  .pool-linha {
    display: flex; justify-content: space-between; gap: 10px; flex-wrap: wrap;
    background: rgba(255,253,244,.75); border: 1px solid #b8a67e;
    border-radius: 7px; padding: 8px 11px; font-size: 14px;
  }
  .pool-linha b { font-size: 15.5px; }
  .pool-linha span { color: #4c5c52; }
  ul.achados { list-style: none; margin: 0; padding: 0; display: grid; gap: 8px; }
  ul.achados li {
    background: rgba(255,253,244,.85); border-left: 5px solid #8f8874;
    border-radius: 0 7px 7px 0; padding: 8px 11px; font-size: 14px; line-height: 1.45;
  }
  ul.achados li.erro { border-left-color: #b3543f; }
  ul.achados li.aviso { border-left-color: #d19a2e; }
  ul.achados li.info { border-left-color: #2f7d8c; }
  ul.achados .marca { font-weight: bold; margin-right: 6px; }
  li.erro .marca { color: #b3543f; } li.aviso .marca { color: #a97a1d; }
  li.info .marca { color: #2f7d8c; }
  footer { text-align: center; color: #5a6b60; font-size: 13.5px; margin-top: 18px; }
  /* Bomba manual: o braço balança ao auditar. */
  #braco-bomba { transform-origin: 334px 132px; }
  .bombeando #braco-bomba { animation: bombear .45s ease-in-out 4; }
  @keyframes bombear {
    0%, 100% { transform: rotate(0deg); }
    50% { transform: rotate(-17deg); }
  }
  .bombeando #jato { opacity: 1; }
  #jato { opacity: 0; transition: opacity .25s; }
  #agua, #balde-grupo { transition: all .8s ease; }
  .ondinha { animation: ondular 3.2s ease-in-out infinite; }
  @keyframes ondular { 0%,100% { transform: translateX(0); } 50% { transform: translateX(5px); } }
</style>
</head>
<body>
<header>
  <div class="placa-madeira">
    <h1><span class="prego"></span>ARA 459 — Poço<span class="prego"></span></h1>
    <p>Nem seco, nem transbordando.</p>
  </div>
</header>
<main>
  <section class="cartao" aria-label="Configuração para auditar">
    <h2>Tábua da config</h2>
    <p class="dica">Cole a config do pool (HikariCP, JDBC, pg, mysql2,
    SQLAlchemy, Go…) — <code>chave=valor</code>, seções
    <code>[pool]</code> ou prefixo <code>pool.chave</code>. Se colar
    código junto, o Poço estima vazamento por aquisições × liberações.
    Nada sai da sua máquina.</p>
    <textarea id="texto" spellcheck="false" aria-label="Texto da configuração"></textarea>
    <div class="botoes">
      <button id="bombear" type="button">Bombear e auditar</button>
      <button id="exemplo" type="button" class="secundario">Voltar ao exemplo</button>
    </div>
  </section>

  <section class="cartao cena" aria-label="O poço artesiano">
    <svg id="poco" viewBox="0 0 440 520" role="img"
         aria-label="Poço artesiano de pedra com bomba manual, balde na corda e o nível da água no fundo">
      <!-- céu e cerca -->
      <circle cx="382" cy="52" r="26" fill="#f2c94c" stroke="#d19a2e" stroke-width="3"/>
      <g stroke="#8a5f36" stroke-width="5" stroke-linecap="round">
        <line x1="8" y1="238" x2="432" y2="238"/>
        <line x1="8" y1="262" x2="432" y2="262"/>
      </g>
      <g fill="#a8743c" stroke="#75502c" stroke-width="2">
        <rect x="26" y="214" width="12" height="66" rx="3"/>
        <rect x="96" y="214" width="12" height="66" rx="3"/>
        <rect x="330" y="214" width="12" height="66" rx="3"/>
        <rect x="400" y="214" width="12" height="66" rx="3"/>
      </g>
      <!-- grama -->
      <g stroke="#5d7d4a" stroke-width="3" stroke-linecap="round">
        <path d="M40 292 q3 -14 8 -18 M52 292 q0 -12 -5 -18 M392 292 q3 -14 8 -18 M404 292 q0 -12 -5 -18"/>
      </g>
      <!-- corte do solo e do poço -->
      <rect x="60" y="292" width="320" height="208" fill="#c9a876"/>
      <g fill="#b8935c">
        <ellipse cx="100" cy="340" rx="16" ry="7"/><ellipse cx="352" cy="392" rx="20" ry="8"/>
        <ellipse cx="92" cy="452" rx="18" ry="7"/><ellipse cx="360" cy="472" rx="15" ry="6"/>
      </g>
      <rect x="150" y="292" width="140" height="208" fill="#6e5a44"/>
      <rect x="162" y="292" width="116" height="208" fill="#4a3d2e"/>
      <!-- água: altura = nota -->
      <rect id="agua" x="162" y="430" width="116" height="70" fill="#2f7d8c"/>
      <g class="ondinha" stroke="#9fd3dc" stroke-width="3" fill="none" stroke-linecap="round">
        <path id="onda" d="M170 438 q10 -7 20 0 q10 7 20 0 q10 -7 20 0 q10 7 20 0"/>
      </g>
      <!-- anel de pedra do poço -->
      <g stroke="#6f6a5c" stroke-width="2.5">
        <rect x="128" y="256" width="184" height="26" rx="9" fill="#b9b2a0"/>
        <rect x="120" y="280" width="200" height="24" rx="9" fill="#a49c88"/>
      </g>
      <g stroke="#6f6a5c" stroke-width="2">
        <line x1="176" y1="258" x2="176" y2="280"/><line x1="220" y1="258" x2="220" y2="280"/>
        <line x1="264" y1="258" x2="264" y2="280"/><line x1="158" y1="282" x2="158" y2="302"/>
        <line x1="220" y1="282" x2="220" y2="302"/><line x1="282" y1="282" x2="282" y2="302"/>
      </g>
      <ellipse cx="220" cy="258" rx="78" ry="13" fill="#3c3428"/>
      <!-- estrutura de madeira, roldana e balde -->
      <g stroke="#75502c" stroke-width="10" stroke-linecap="round">
        <line x1="150" y1="262" x2="176" y2="96"/>
        <line x1="290" y1="262" x2="264" y2="96"/>
        <line x1="150" y1="100" x2="290" y2="100"/>
      </g>
      <circle cx="220" cy="100" r="15" fill="#8a5f36" stroke="#54391d" stroke-width="4"/>
      <circle cx="220" cy="100" r="4.5" fill="#54391d"/>
      <g id="balde-grupo">
        <line id="corda" x1="220" y1="100" x2="220" y2="196" stroke="#8f8874" stroke-width="3.5"/>
        <path d="M196 196 q24 -20 48 0" fill="none" stroke="#5c5546" stroke-width="3.5"/>
        <path d="M194 196 L246 196 L238 240 L202 240 Z" fill="#7d8a90" stroke="#4c5c52" stroke-width="3"/>
        <line x1="197" y1="212" x2="243" y2="212" stroke="#4c5c52" stroke-width="3"/>
        <ellipse cx="220" cy="197" rx="24" ry="4.5" fill="#2f7d8c"/>
      </g>
      <!-- bomba manual -->
      <g>
        <rect x="316" y="196" width="34" height="18" rx="4" fill="#5c5546"/>
        <rect x="326" y="150" width="16" height="52" fill="#8c3f2e"/>
        <rect x="318" y="140" width="32" height="16" rx="5" fill="#a34a36"/>
        <path d="M326 158 q-34 2 -40 30" fill="none" stroke="#8c3f2e" stroke-width="11" stroke-linecap="round"/>
        <path id="jato" d="M286 192 q-3 34 -12 52" fill="none" stroke="#2f7d8c" stroke-width="6" stroke-linecap="round"/>
        <g id="braco-bomba">
          <line x1="196" y1="150" x2="334" y2="132" stroke="#5c5546" stroke-width="8" stroke-linecap="round" transform="translate(0,0)"/>
          <circle cx="196" cy="150" r="9" fill="#75502c" stroke="#54391d" stroke-width="3"/>
        </g>
        <line x1="334" y1="132" x2="334" y2="142" stroke="#5c5546" stroke-width="5"/>
      </g>
      <!-- plaquinha de nível -->
      <g>
        <rect x="60" y="392" width="76" height="44" rx="5" fill="#8a5f36" stroke="#54391d" stroke-width="3"/>
        <text x="98" y="412" text-anchor="middle" font-family="Georgia, serif" font-size="12" fill="#fdf6e3">nível</text>
        <text id="nota-placa" x="98" y="431" text-anchor="middle" font-family="Georgia, serif" font-size="17" font-weight="bold" fill="#fdf6e3">–/100</text>
      </g>
    </svg>
    <p id="nivel-rotulo">Nível da água: <strong id="nota">–</strong>/100</p>
  </section>

  <section class="cartao placa-pedra" aria-label="Achados da auditoria">
    <h2>Placa de achados</h2>
    <div class="resumo" id="resumo"></div>
    <div class="pools" id="pools"></div>
    <ul class="achados" id="achados"></ul>
  </section>
</main>
<footer>ARA 459 — Poço · 100% local em 127.0.0.1:4590 · sem rede, sem nuvem, sem conectar em banco nenhum ·
a heurística de vazamento é contagem textual, não prova — confira no código.</footer>
<script>
"use strict";
const $ = (id) => document.getElementById(id);
function escapar(t) {
  return String(t).replace(/[&<>"']/g, (c) =>
    ({"&":"&amp;","<":"&lt;",">":"&gt;",'"':"&quot;","'":"&#39;"}[c]));
}
function numero(n) {
  return n === null || n === undefined ? "—" : Number(n).toLocaleString("pt-BR");
}
function duracao(ms) {
  if (ms === null || ms === undefined) return "não declarado";
  if (ms <= 0) return "infinito/desligado";
  if (ms < 1000) return ms + " ms";
  if (ms < 60000) return (ms / 1000).toLocaleString("pt-BR") + " s";
  if (ms < 3600000) return (ms / 60000).toLocaleString("pt-BR") + " min";
  return (ms / 3600000).toLocaleString("pt-BR") + " h";
}
function renderizar(dados) {
  const r = dados.resumo;
  $("nota").textContent = r.nota;
  $("nota-placa").textContent = r.nota + "/100";
  // Água no fundo do poço: fundo em y=500, boca do corte em y=300.
  const alturaAgua = Math.max(4, r.nota / 100 * 200);
  const agua = $("agua");
  agua.setAttribute("y", 500 - alturaAgua);
  agua.setAttribute("height", alturaAgua);
  $("onda").setAttribute("transform", "translate(0," + (500 - alturaAgua - 430) + ")");
  // Balde desce mais quando o nível está baixo.
  const descida = (100 - r.nota) / 100 * 46;
  $("balde-grupo").setAttribute("transform", "translate(0," + descida.toFixed(1) + ")");
  let selos =
    '<span class="selo">' + r.pools + ' pool(s) · soma ' + numero(r.total_maximo) + '/instância</span>';
  if (r.projecao !== null) {
    selos += '<span class="selo">projeção ' + numero(r.projecao) +
      (r.banco_maximo !== null ? ' / teto ' + numero(r.banco_maximo) : '') + '</span>';
  }
  selos += '<span class="selo erro">✗ ' + r.erros + ' erro(s)</span>' +
           '<span class="selo aviso">! ' + r.avisos + ' aviso(s)</span>' +
           '<span class="selo info">· ' + r.infos + ' info(s)</span>';
  if (r.aquisicoes > 0) {
    selos += '<span class="selo">código: ' + r.aquisicoes + ' aquisição(ões) × ' +
             r.liberacoes + ' liberação(ões)</span>';
  }
  $("resumo").innerHTML = selos;
  $("pools").innerHTML = dados.pools.map((p) => {
    let carga = "";
    if (p.necessaria !== null) {
      carga = " · carga ~" + numero(p.necessaria) +
        (p.utilizacao_pct !== null
          ? " (" + p.utilizacao_pct.toLocaleString("pt-BR", {maximumFractionDigits: 1}) + "%)"
          : "");
    }
    return '<div class="pool-linha"><b>' + escapar(p.nome) + '</b><span>máx ' +
      numero(p.maximo) + ' · mín ocioso ' + numero(p.minimo_ocioso) +
      ' · espera ' + duracao(p.timeout_conexao_ms) +
      ' · socket ' + duracao(p.timeout_socket_ms) + carga + '</span></div>';
  }).join("");
  const marcas = { erro: "✗", aviso: "!", info: "·" };
  $("achados").innerHTML = dados.achados.length === 0
    ? '<li class="info"><span class="marca">💧</span>Nenhum achado: nível bom, bomba em ordem.</li>'
    : dados.achados.map((a) =>
        '<li class="' + a.severidade + '"><span class="marca">' + marcas[a.severidade] +
        '</span>' + escapar(a.mensagem) + '</li>').join("");
}
async function auditar() {
  const poco = $("poco");
  poco.classList.add("bombeando");
  setTimeout(() => poco.classList.remove("bombeando"), 1900);
  const resposta = await fetch("/api/auditar", {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify({ texto: $("texto").value })
  });
  const dados = await resposta.json();
  if (!resposta.ok) {
    $("achados").innerHTML = '<li class="erro"><span class="marca">✗</span>' +
      escapar(dados.erro || "entrada inválida") + '</li>';
    return;
  }
  renderizar(dados);
}
async function carregarExemplo() {
  const resposta = await fetch("/api/exemplo");
  const dados = await resposta.json();
  $("texto").value = dados.texto || "";
  renderizar(dados);
}
$("bombear").addEventListener("click", auditar);
$("exemplo").addEventListener("click", carregarExemplo);
carregarExemplo();
</script>
</body>
</html>
"##;
