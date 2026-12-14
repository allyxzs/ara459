# Changelog

## 0.1.0 — 2026-12-14

- Primeira versão do ARA 459 — Poço, auditor local de connection
  pools e timeouts em Rust sem crates externas.
- CLI `demo`/`scan`/`serve`/`grafico`/`help` e API JSON em
  `127.0.0.1:4590` (200/400/404/405).
- Poço artesiano com bomba manual que bombeia ao auditar, balde na
  corda, anel de pedra e nível da água conforme a nota.
- Regras de pool pequeno/grande, timeout ausente/infinito/curto/
  longo, mínimo ocioso, vida máxima, detecção de vazamento,
  projeção contra o teto do banco, carga pela lei de Little e
  heurística de vazamento no código colado.
- Exemplo embutido determinístico (3 pools, soma 272, projeção 816
  contra teto 300, nota 35), gráfico SVG gerado pelo código e
  testes de núcleo, API e gráfico byte a byte.
