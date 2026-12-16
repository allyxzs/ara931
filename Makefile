# ARA 931 — Planejamento de Longo Prazo
.PHONY: build test demo grafico serve assets check clean

build:
	cargo build --release

test:
	cargo test

demo: build
	./bin/ara931 demo

grafico: build
	./bin/ara931 grafico assets/grafico.svg

serve: build
	./bin/ara931 serve

assets:
	python3 tools/make_assets.py

check: test grafico
	./bin/ara931 grafico /tmp/grafico-931.svg
	diff assets/grafico.svg /tmp/grafico-931.svg
	./bin/ara931 planejar exemplo/plano.json > /dev/null
	./bin/ara931 replanejar equipamentos 2 > /dev/null
	./bin/ara931 cenarios > /dev/null

clean:
	cargo clean
