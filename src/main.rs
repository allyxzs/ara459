//! Linha de comando do ARA 459 — Poço.
//!
//! Comandos: `demo`, `scan <arquivo>`, `serve`, `grafico [arquivo]`
//! e `help`. Sem argumentos, mostra a demonstração.

use ara459::exemplo::{exemplo, texto_demo};
use ara459::grafico::grafico_svg;
use ara459::nucleo::{auditar, inteiro_pt, relatorio};
use std::process::ExitCode;

const AJUDA: &str = "\
ARA 459 — Poço · Nem seco, nem transbordando.

Auditor local de connection pools e timeouts, em Rust só com a
biblioteca padrão: nenhuma crate externa, nenhuma rede, nenhuma
conexão com banco. A interface web escuta apenas em 127.0.0.1:4590.

Uso: bin/ara459 <comando> [argumentos]

Comandos:
  demo                  demonstração com o exemplo fictício embutido
                        (3 pools, saída determinística)
  scan <arquivo>        audita um arquivo de config (e código colado
                        junto, para a heurística de vazamento)
  serve                 poço artesiano em http://127.0.0.1:4590
  grafico [arquivo]     gera o gráfico SVG dos pools do exemplo
                        (padrão: assets/grafico.svg)
  help                  esta ajuda

Formato lido: chave=valor ou chave: valor, seções [pool] ou pool:,
prefixo pool.chave, durações com sufixo (30000ms, 30s, 10m, PT30S).
Chaves globais: global.instancias e banco.maxConexoes. Carga por
pool: requisicoesPorSegundo + duracaoMediaMs (lei de Little).
";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let comando = args.first().map(|s| s.as_str()).unwrap_or("demo");
    let resultado = executar(comando, &args[1.min(args.len())..]);
    match resultado {
        Ok(()) => ExitCode::SUCCESS,
        Err(mensagem) => {
            eprintln!("erro: {}", mensagem);
            ExitCode::FAILURE
        }
    }
}

fn executar(comando: &str, args: &[String]) -> Result<(), String> {
    match comando {
        "demo" => {
            print!("{}", texto_demo());
            Ok(())
        }
        "help" | "--help" | "-h" | "ajuda" => {
            print!("{}", AJUDA);
            Ok(())
        }
        "scan" => {
            let arquivo = args
                .first()
                .ok_or_else(|| "uso: bin/ara459 scan <arquivo>".to_string())?;
            let texto = std::fs::read_to_string(arquivo)
                .map_err(|e| format!("não consegui ler {}: {}", arquivo, e))?;
            if texto.trim().is_empty() {
                return Err(format!("{} está vazio: nada para auditar", arquivo));
            }
            let auditoria = auditar(&texto);
            print!(
                "{}",
                relatorio(&auditoria, &format!("Auditoria de {}.", arquivo))
            );
            Ok(())
        }
        "serve" => ara459::web::servir(),
        "grafico" => {
            let destino = args.first().map(|s| s.as_str()).unwrap_or("assets/grafico.svg");
            let svg = grafico_svg(&exemplo());
            std::fs::write(destino, &svg)
                .map_err(|e| format!("não consegui gravar {}: {}", destino, e))?;
            println!(
                "Gráfico gravado em {} ({} bytes).",
                destino,
                inteiro_pt(svg.len() as i64)
            );
            Ok(())
        }
        outro => Err(format!("comando desconhecido: {}\n\n{}", outro, AJUDA)),
    }
}
