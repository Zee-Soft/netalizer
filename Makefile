-include .env
ifneq (,$(wildcard .env))
export $(shell sed 's/=.*//' .env)
endif

s?=netalizer-server
S?=$(s)
SERVICE?=$(S)

e?=local
E?=$(e)
ENV?=$(E)

r?=$(SERVICE)
R?=$(r)
RUN?=$(R)

m?=false
M?=$(m)
MONITORING?=$(M)

a?=$(ARGS)
A?=$(a)
ARGS?=$(A)

CARGO?=cargo
NPM?=npm
GO?=go
POSTGRES_USER?=admin
POSTGRES_PASSWORD?=password
POSTGRES_DB?=DB
POSTGRES_HOST?=localhost
POSTGRES_PORT?=5432
MIGRATIONS_DIR?=./services/rust/$(SERVICE)/database/migrations
DATABASE_URL?=postgres://$(POSTGRES_USER):$(POSTGRES_PASSWORD)@$(POSTGRES_HOST):$(POSTGRES_PORT)/$(POSTGRES_DB)?sslmode=disable
SERVICE_MANAGER=MONITORING=$(MONITORING) $(GO) run ./tools/go/service-manager/main.go

.PHONY: help
help:
	@printf "Available targets:\n"
	@printf "  make check                              # cargo check --workspace\n"
	@printf "  make build                              # cargo build --workspace\n"
	@printf "  make test                               # cargo test --workspace\n"
	@printf "  make fmt                                # cargo fmt --all\n"
	@printf "  make clippy                             # cargo clippy --workspace\n"
	@printf "  make web-dev                            # run the web app locally\n"
	@printf "  make web-build                          # build the web app\n"
	@printf "  make service-list                       # list available service targets\n"
	@printf "  make service-up s=<target> e=<env>      # bring up a target and its dependencies\n"
	@printf "  make service-down s=<target> e=<env>    # stop a target stack without removing volumes\n"
	@printf "  make service-erase s=<target> e=<env>   # stop a target stack and remove volumes\n"
	@printf "  make service-build s=<target> e=<env>   # run a target build command or compose build\n"
	@printf "  make service-deploy s=<target> e=<env>  # run a target deploy command or compose up\n"
	@printf "  make service-logs s=<target> e=<env>    # follow logs for a target stack\n"
	@printf "  make service-log s=<target> e=<env> r=<service>\n"
	@printf "                                           # follow logs for one compose service\n"
	@printf "  make service-config s=<target> e=<env>  # render merged compose config\n"
	@printf "  make service-print s=<target> e=<env>   # print the docker compose command\n"
	@printf "  make migration-add s=<target> a=<name>  # create a new SQL migration pair\n"
	@printf "  make migration-up s=<target>            # apply shared service migrations\n"
	@printf "  make migration-down s=<target>          # rollback the latest shared migration\n"
	@printf "\n"
	@printf "Examples:\n"
	@printf "  make service-list\n"
	@printf "  make service-up s=netalizer-server\n"
	@printf "  make service-down s=netalizer-server\n"
	@printf "  make service-erase s=netalizer-server\n"
	@printf "  make service-deploy s=netalizer\n"
	@printf "  make service-up s=netalizer\n"
	@printf "  make service-print s=db\n"

.PHONY: check
check:
	$(CARGO) check --workspace

.PHONY: build
build:
	$(CARGO) build --workspace

.PHONY: test
test:
	$(CARGO) test --workspace

.PHONY: fmt
fmt:
	$(CARGO) fmt --all

.PHONY: clippy
clippy:
	$(CARGO) clippy --workspace --all-targets -- -D warnings

.PHONY: web-dev
web-dev:
	$(SERVICE_MANAGER) deploy netalizer $(ENV)

.PHONY: web-build
web-build:
	$(SERVICE_MANAGER) build netalizer $(ENV)

.PHONY: service-list
service-list:
	$(GO) run ./tools/go/service-manager/main.go list

.PHONY: service-up
service-up:
	$(SERVICE_MANAGER) up $(SERVICE) $(ENV)

.PHONY: service-up-no-watch
service-up-no-watch:
	$(SERVICE_MANAGER) up-no-watch $(SERVICE) $(ENV)

.PHONY: service-down
service-down:
	$(SERVICE_MANAGER) down $(SERVICE) $(ENV)

.PHONY: service-erase
service-erase:
	$(SERVICE_MANAGER) erase $(SERVICE) $(ENV)

.PHONY: service-build
service-build:
	$(SERVICE_MANAGER) build $(SERVICE) $(ENV)

.PHONY: service-deploy
service-deploy:
	$(SERVICE_MANAGER) deploy $(SERVICE) $(ENV)

.PHONY: service-logs
service-logs:
	$(SERVICE_MANAGER) logs $(SERVICE) $(ENV)

.PHONY: service-log
service-log:
	$(SERVICE_MANAGER) log $(SERVICE) $(ENV) $(RUN)

.PHONY: service-config
service-config:
	$(SERVICE_MANAGER) config $(SERVICE) $(ENV)

.PHONY: service-print
service-print:
	$(SERVICE_MANAGER) print $(SERVICE) $(ENV)

.PHONY: migration-add
migration-add:
	docker run --rm -v "$(PWD):/workspace" -w /workspace migrate/migrate create -ext sql -dir $(MIGRATIONS_DIR) -seq $(ARGS)

.PHONY: migration-up
migration-up:
	docker run --rm -v "$(PWD):/workspace" -w /workspace migrate/migrate -path $(MIGRATIONS_DIR) -database "$(DATABASE_URL)" up

.PHONY: migration-down
migration-down:
	docker run --rm -v "$(PWD):/workspace" -w /workspace migrate/migrate -path $(MIGRATIONS_DIR) -database "$(DATABASE_URL)" down 1

.PHONY: service-monitoring-up
service-monitoring-up:
	$(SERVICE_MANAGER) up monitoring $(ENV)

.PHONY: service-monitoring-down
service-monitoring-down:
	$(SERVICE_MANAGER) down monitoring $(ENV)
