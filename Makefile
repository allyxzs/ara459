# ARA 459 — Poço

.PHONY: build test demo serve grafico assets check clean

build:
	cargo build --release

test:
	cargo test

demo: build
	./bin/ara459 demo

serve: build
	./bin/ara459 serve

grafico: build
	./bin/ara459 grafico assets/grafico.svg

assets:
	python3 tools/make_assets.py

check: test grafico
	./bin/ara459 grafico /tmp/grafico-459.svg
	diff assets/grafico.svg /tmp/grafico-459.svg

clean:
	cargo clean
