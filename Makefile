.PHONY: init forks forks-verify assets docs verify snapshot build-release run

init:
	./scripts/init.sh

forks:
	./scripts/sync-forks.sh

forks-verify:
	./scripts/sync-forks.sh --verify

assets:
	./scripts/extract-assets.sh

docs:
	./scripts/fetch-docs-and-pdfs.sh

verify:
	cargo xtask verify

snapshot:
	cargo xtask snapshot

build-release:
	cargo build --release -p kiban-app

run:
	cargo run --release -p kiban-app
