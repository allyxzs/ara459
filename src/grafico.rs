//! Gráfico SVG gerado pelo código a partir da auditoria do exemplo.
//!
//! Barras horizontais por pool: comprimento em escala de raiz
//! quadrada (250 e 2 cabem no mesmo desenho sem o 2 sumir), trecho
//! escuro até o `minimumIdle`, marca vermelha na concorrência
//! estimada pela lei de Little quando houver carga declarada.
//! Saída determinística, conferida byte a byte nos testes contra
//! `assets/grafico.svg`.

use crate::nucleo::{decimal_pt, inteiro_pt, Auditoria};

fn escapar(texto: &str) -> String {
    texto
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

pub fn grafico_svg(auditoria: &Auditoria) -> String {
    let largura = 820;
    let altura = 460;
    let margem_esq = 170.0f64;
    let margem_dir = 90.0f64;
    let topo = 118.0f64;
    let altura_barra = 44.0f64;
    let passo = 78.0f64;
    let largura_util = largura as f64 - margem_esq - margem_dir;
    let maior = auditoria
        .pools
        .iter()
        .filter_map(|p| p.maximo)
        .filter(|m| *m > 0)
        .max()
        .unwrap_or(1) as f64;
    let escala = |valor: f64| -> f64 {
        if valor <= 0.0 {
            0.0
        } else {
            (valor / maior).sqrt() * largura_util
        }
    };

    let mut s = String::new();
    s.push_str(&format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{}\" height=\"{}\" viewBox=\"0 0 {} {}\">\n",
        largura, altura, largura, altura
    ));
    s.push_str("<rect width=\"820\" height=\"460\" fill=\"#f3ead8\"/>\n");
    s.push_str(
        "<text x=\"36\" y=\"48\" font-family=\"Georgia, serif\" font-size=\"26\" font-weight=\"bold\" fill=\"#2e4038\">ARA 459 — Poço · tamanho dos pools do exemplo</text>\n",
    );
    s.push_str(&format!(
        "<text x=\"36\" y=\"76\" font-family=\"Georgia, serif\" font-size=\"15\" fill=\"#5a6b60\">Nem seco, nem transbordando. Soma {} por instância",
        inteiro_pt(auditoria.total_maximo)
    ));
    if let (Some(proj), Some(teto)) = (auditoria.projecao, auditoria.banco_maximo) {
        s.push_str(&format!(
            " · projeção {} contra o teto de {} do banco",
            inteiro_pt(proj),
            inteiro_pt(teto)
        ));
    }
    s.push_str(".</text>\n");
    s.push_str(
        "<text x=\"36\" y=\"98\" font-family=\"Georgia, serif\" font-size=\"13\" fill=\"#5a6b60\">Barra em escala de raiz quadrada · trecho escuro = minimumIdle · marca vermelha = carga estimada (lei de Little)</text>\n",
    );

    let cores = ["#2f7d8c", "#b3543f", "#7a5c2e", "#4a6b8a", "#6b8a4a"];
    for (i, pool) in auditoria.pools.iter().enumerate() {
        let y = topo + i as f64 * passo;
        let maximo = pool.maximo.unwrap_or(0);
        let cor = cores[i % cores.len()];
        s.push_str(&format!(
            "<text x=\"{:.0}\" y=\"{:.0}\" text-anchor=\"end\" font-family=\"Georgia, serif\" font-size=\"17\" font-weight=\"bold\" fill=\"#2e4038\">{}</text>\n",
            margem_esq - 14.0,
            y + altura_barra / 2.0 + 6.0,
            escapar(&pool.nome)
        ));
        // Trilho
        s.push_str(&format!(
            "<rect x=\"{:.1}\" y=\"{:.1}\" width=\"{:.1}\" height=\"{:.1}\" rx=\"6\" fill=\"#e2d5ba\"/>\n",
            margem_esq, y, largura_util, altura_barra
        ));
        // Barra do máximo
        let w = escala(maximo as f64);
        if w > 0.0 {
            s.push_str(&format!(
                "<rect x=\"{:.1}\" y=\"{:.1}\" width=\"{:.1}\" height=\"{:.1}\" rx=\"6\" fill=\"{}\"/>\n",
                margem_esq, y, w, altura_barra, cor
            ));
        }
        // Trecho do mínimo ocioso
        if let Some(minimo) = pool.minimo_ocioso {
            let wm = escala(minimo as f64);
            if wm > 0.0 {
                s.push_str(&format!(
                    "<rect x=\"{:.1}\" y=\"{:.1}\" width=\"{:.1}\" height=\"{:.1}\" rx=\"6\" fill=\"#24332c\" fill-opacity=\"0.55\"/>\n",
                    margem_esq, y, wm, altura_barra
                ));
            }
        }
        // Marca da carga estimada
        if let Some(necessaria) = pool.necessaria {
            let x = margem_esq + escala(necessaria as f64);
            s.push_str(&format!(
                "<line x1=\"{:.1}\" y1=\"{:.1}\" x2=\"{:.1}\" y2=\"{:.1}\" stroke=\"#c22f2f\" stroke-width=\"3\"/>\n",
                x,
                y - 6.0,
                x,
                y + altura_barra + 6.0
            ));
            let rotulo = match pool.utilizacao_pct {
                Some(u) => format!(
                    "~{} necessárias ({}%)",
                    inteiro_pt(necessaria),
                    decimal_pt(u)
                ),
                None => format!("~{} necessárias", inteiro_pt(necessaria)),
            };
            s.push_str(&format!(
                "<text x=\"{:.1}\" y=\"{:.1}\" font-family=\"Georgia, serif\" font-size=\"13\" fill=\"#c22f2f\">{}</text>\n",
                x + 6.0,
                y - 10.0,
                escapar(&rotulo)
            ));
        }
        // Valor do máximo
        s.push_str(&format!(
            "<text x=\"{:.1}\" y=\"{:.1}\" font-family=\"Georgia, serif\" font-size=\"16\" font-weight=\"bold\" fill=\"#2e4038\">{}</text>\n",
            margem_esq + w + 10.0,
            y + altura_barra / 2.0 + 6.0,
            inteiro_pt(maximo)
        ));
        if let Some(minimo) = pool.minimo_ocioso {
            s.push_str(&format!(
                "<text x=\"{:.1}\" y=\"{:.1}\" font-family=\"Georgia, serif\" font-size=\"13\" fill=\"#5a6b60\">mínimo ocioso {}</text>\n",
                margem_esq,
                y + altura_barra + 20.0,
                inteiro_pt(minimo)
            ));
        }
    }

    let y_rodape = topo + auditoria.pools.len() as f64 * passo + 26.0;
    s.push_str(&format!(
        "<text x=\"36\" y=\"{:.0}\" font-family=\"Georgia, serif\" font-size=\"14\" fill=\"#5a6b60\">Nota do nível da água: {}/100 · {} erro(s), {} aviso(s), {} info(s) · gráfico gerado pelo código (bin/ara459 grafico)</text>\n",
        y_rodape.min(432.0),
        inteiro_pt(auditoria.nota),
        inteiro_pt(auditoria.contar("erro") as i64),
        inteiro_pt(auditoria.contar("aviso") as i64),
        inteiro_pt(auditoria.contar("info") as i64)
    ));
    s.push_str("</svg>\n");
    s
}
