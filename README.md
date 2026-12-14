<p align="center">
  <img src="assets/demo.gif" alt="ARA 459 Poço em ação: a bomba manual bombeia, o balde desce na corda, o nível da água sobe até 35/100 e os achados aparecem na placa" width="820">
</p>

<p align="center">
  <img src="assets/logo.svg" alt="Logo do ARA 459 — Poço: poço de pedra com balde, bomba manual e jato de água" width="440">
</p>

<h1 align="center">ARA 459 · Poço</h1>

<p align="center"><em>Nem seco, nem transbordando.</em></p>

O **Poço** é um auditor **local** de **connection pools e timeouts**.
Ele lê o texto da sua config — HikariCP, JDBC, pg, mysql2,
SQLAlchemy, Go `database/sql` e afins — agrupa as chaves por pool e
aponta o que costuma secar (ou transbordar) o poço em produção:
pool pequeno ou grande demais, timeout ausente ou infinito,
detecção de vazamento desligada, projeção de conexões contra o
teto do banco e, se você colar código junto, aquisição de conexão
sem liberação correspondente.

Sem rede, sem conta, sem nuvem e **sem conectar em banco nenhum**:
é leitura e conta, 100% na sua máquina. A interface web escuta só
em `127.0.0.1:4590`.

![Interface do Poço: tábua da config, poço artesiano com bomba manual e balde, placa de achados](assets/print.png)

## O que ele audita

- **Pool pequeno**: máximo de até 2 conexões é erro (qualquer
  concorrência vira fila); até 5, aviso. **Pool grande**: a partir
  de 100, aviso; de 200, erro — o banco vira o gargalo e cada
  conexão ociosa custa memória lá. Tamanho não declarado e
  `minimumIdle` ausente/maior que o máximo/igual ao máximo (pool
  fixo) também entram.
- **Timeout de espera por conexão** (`connectionTimeout`,
  `acquireTimeout`, `maxWait`…): ausente é erro, `0`/negativo
  (infinito) é erro, abaixo de 1 s ou acima de 60 s é aviso.
- **Timeout de socket/leitura** (`socketTimeout`, `readTimeout`,
  `connectTimeout`…): ausente é aviso, infinito é erro, acima de
  120 s ou abaixo de 1 s é aviso. É o que impede uma consulta
  travada de segurar a conexão para sempre.
- **Ociosidade e vida máxima** (`idleTimeout`, `maxLifetime`):
  desligadas/infinitas, curtas demais (churn de abertura),
  `idleTimeout ≥ maxLifetime` (a aposentadoria nunca chega) e vida
  máxima acima de 4 h (failover demora a ser percebido).
- **Detecção de vazamento** (`leakDetectionThreshold`): ausente ou
  desligada é aviso; limiar abaixo de 2 s gera falso positivo;
  acima de 5 min avisa tarde. Sem validação/keepalive declarada
  (`validationTimeout`, `testOnBorrow`, `connectionTestQuery`…)
  vira info.
- **Projeção contra o banco**: declare `global.instancias` e
  `banco.maxConexoes` e o Poço multiplica a soma dos pools pelas
  instâncias — acima do teto é erro, acima de 80% é aviso.
- **Carga pela lei de Little**: com `requisicoesPorSegundo` e
  `duracaoMediaMs` por pool, estima as conexões simultâneas
  necessárias (`λ × duração`): acima do máximo é erro
  (subdimensionado), utilização ≥ 85% é pouca folga, ≤ 20% com
  pool grande é folga excessiva.
- **Vazamento provável (heurística)**: colando código junto da
  config, conta aquisições (`getConnection(`, `borrowObject(`,
  `.acquire(`…) × liberações (`close(`, `release(`,
  `returnObject(`…) × guardas (`finally`, `defer`, `using`,
  try-with-resources). Aquisição sem liberação correspondente é
  erro; liberação sem guarda é aviso; pool criado
  (`HikariDataSource(`, `createPool(`, `sql.Open(`…) sem
  fechamento também.
- Extras: chave duplicada (vale a última), valor inválido com
  número da linha, mais conexões que threads (e vice-versa),
  soma dos pools ≥ 300 por instância.

A **nota do nível da água** é `100 − 6·erros − 3·avisos − infos`,
com piso em 0.

### Formato lido

Texto livre, linha a linha: `chave=valor` ou `chave: valor`
(properties, `.env`, INI, YAML/TOML simples), seções `[principal]`
ou `principal:`, prefixo pontilhado (`principal.maximumPoolSize=20`,
`spring.datasource.hikari.maximum-pool-size=20` cai no pool
principal). Durações com sufixo (`30000ms`, `30s`, `10m`, `1h`,
`PT30S`); número puro segue a heurística documentada abaixo.
Chaves reconhecidas incluem `maximumPoolSize`, `maxPoolSize`,
`pool_size`, `maxConnections`, `connectionLimit`, `minimumIdle`,
`minIdle`, `connectionTimeout`, `acquireTimeout`, `socketTimeout`,
`readTimeout`, `idleTimeout`, `maxLifetime`,
`leakDetectionThreshold`, `validationTimeout`, `threads`,
`requisicoesPorSegundo` e `duracaoMediaMs`, entre outras.

## O poço

A interface é um objeto único: um **poço artesiano** de sítio.
À esquerda, a **tábua da config** recebe o texto colado. No meio, o
poço: **anel de pedra**, estrutura de madeira com roldana, **balde
na corda** (desce mais quando o nível está baixo), **bomba manual**
vermelha que bombeia e solta o jato ao auditar, cerca, sol e o
**corte do solo** mostrando a água no fundo — a altura é a nota, e
a plaquinha de madeira marca o nível. À direita, a **placa de
pedra** grava o resumo, os pools e os achados. Fontes do sistema,
sem CDN.

## Como rodar

Pré-requisito: Rust estável (`cargo`). Nenhuma crate é baixada.

```sh
bin/ara459 demo                  # demonstração determinística
bin/ara459 scan minha-config.txt # audita um arquivo
bin/ara459 serve                 # poço em http://127.0.0.1:4590
bin/ara459 grafico               # regenera assets/grafico.svg
bin/ara459 help
```

Ou via Makefile: `make test`, `make demo`, `make serve`,
`make check`. Há um arquivo de exemplo em
[`exemplo/config-e-codigo.txt`](exemplo/config-e-codigo.txt),
idêntico ao exemplo embutido.

## API JSON (127.0.0.1:4590)

| Rota | Método | O que faz |
| --- | --- | --- |
| `/` | GET | o poço artesiano |
| `/api/saude` | GET | `{"ok":true,...}` |
| `/api/exemplo` | GET | auditoria do exemplo fictício (+ o texto) |
| `/api/auditar` | POST | corpo `{"texto":"<config e/ou código>"}` |

Status: 200 sucesso, 400 entrada inválida (JSON quebrado, texto
vazio/ausente, corpo acima de 256 KiB), 404 rota desconhecida,
405 método não permitido. A API recebe texto e devolve a
auditoria — não lê arquivos do disco, não conecta em banco e não
executa comandos.

## Exemplo embutido e valores-âncora

A demonstração usa três pools fictícios com problemas plantados:
`principal` bem configurado mas apertado, `relatorios` pequeno e
com timeouts desligados, `legado` grande e sem detecção de
vazamento — mais um trecho de código que vaza uma conexão.
Valores conferidos nos testes:

- **3 pools**, soma dos máximos **272** por instância; com
  **3 instâncias**, projeção de **816** contra o teto de **300**
  do banco.
- `principal`: máximo 20, carga de 120 req/s × 150 ms pede
  **~18 conexões (90,0%)** — pouca folga.
- `relatorios`: máximo **2** (erro), espera e socket sem prazo
  útil, detecção desligada. `legado`: máximo **250** (erro),
  espera de 2 min, socket infinito.
- Código colado: **2 aquisições × 1 liberação** (vazamento
  provável), 1 guarda, 1 pool criado e nenhum fechado.
- Achados: **6 erros, 8 avisos, 5 infos** — nota **35/100**.

![Gráfico de tamanho dos pools do exemplo, gerado pelo código](assets/grafico.svg)

## Privacidade

- 100% local: sem rede, sem telemetria, sem crates externas — só a
  biblioteca padrão do Rust.
- O servidor escuta apenas em `127.0.0.1:4590`.
- O Poço nunca conecta em banco, nunca altera config e nunca
  executa código; `scan` lê somente o arquivo que você indicar e
  a API só recebe o texto que você colar. Cuidado ao colar config
  com senha em qualquer lugar — aqui ela nem é reconhecida, mas o
  hábito importa.
- Nada é gravado em disco, exceto o `grafico.svg` quando você pede.

## Limitações

- **Heurística de vazamento é contagem textual**, não análise de
  fluxo: não entende alias, RAII, `with` do Python, pools
  devolvidos por outra função nem fechamento em outro arquivo.
  Trate como pista para olhar o código, não como prova.
- **Unidade de duração ambígua**: sem sufixo, número puro de
  timeout entre 1 e 120 é lido como segundos e acima disso como
  milissegundos (estilo HikariCP); chave com `seconds`/`millis` no
  nome manda na leitura. Sufixo explícito (`30s`, `30000ms`) evita
  o chute.
- Os limiares (pool pequeno/grande, timeouts curtos/longos, nota)
  são regras de bolso documentadas, não verdades universais: um
  pool de 250 pode ser certo para o seu caso — o Poço só pede que
  seja uma escolha, com a projeção conferida.
- Formatos aninhados de verdade (YAML/TOML/JSON completos, HCL)
  são lidos linha a linha de forma tolerante; chaves fora do
  vocabulário conhecido são ignoradas, e um pool pode passar
  despercebido se usar nomes exóticos.
- A carga pela lei de Little usa médias declaradas por você;
  percentis (p99) e consultas lentas pedem folga além da conta.

## Testes

```sh
cargo test
```

18 testes: valores-âncora do exemplo, config saudável com nota
100, timeout ausente × infinito, pool pequeno/grande/inválido,
mínimo ocioso, prefixos/seções/YAML, durações e a heurística de
unidade, valor inválido com linha, projeção contra o banco,
carga subdimensionada/folgada, heurística de vazamento, API
(200/400/404/405) e o `assets/grafico.svg` conferido byte a byte
contra o gerado pelo código. O CI (ubuntu-24.04, Rust estável)
roda os testes, a demo e a conferência do gráfico.

## Licença

MIT © 2026 allyxzs. Veja [LICENSE](LICENSE).
