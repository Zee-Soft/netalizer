# =============================================================================
# Makefile  —  one entrypoint for the netalizer-device-agent provisioning
#              scripts. Loads .env once and forwards everything as environment
#              variables to the underlying scripts, so individual scripts no
#              longer need to source anything themselves.
#
# Usage:
#   make help                  list all targets
#   make flash                 run flash-pi-headless.sh
#   make flash-provisioned     run flash-pi-provisioned.sh
#   make ledger                tail the local flashed-devices ledger
#   make check                 lint shell scripts (shellcheck + bash -n)
#   make env                   show the resolved environment
#
# Override on the command line:
#   make flash BURN_DEVICE=/dev/disk4 PI_WIFI_SSID=HomeNet
#
# Use a different env file:
#   make flash ENV_FILE=./.env.lab
# =============================================================================

SHELL := bash
.SHELLFLAGS := -eu -o pipefail -c
.ONESHELL:
.DEFAULT_GOAL := help

ENV_FILE ?= .env

# ---- Load .env ---------------------------------------------------------------
# `include` makes .env's variables visible to make. The `export` directive
# below pushes EVERYTHING make knows into the environment of the recipe shells,
# so the scripts see the same values without sourcing anything themselves.
-include $(ENV_FILE)
export

# ---- Targets ----------------------------------------------------------------
.PHONY: help flash flash-provisioned ledger logs log env check init burn

help: ## show this help
	@awk 'BEGIN{FS=":.*##"; printf "Targets:\n"} \
	     /^[a-zA-Z0-9_-]+:.*##/ {printf "  \033[36m%-22s\033[0m %s\n", $$1, $$2}' $(MAKEFILE_LIST)

init: ## copy .env.example to .env if it does not exist
	@if [[ -f $(ENV_FILE) ]]; then \
	    echo "$(ENV_FILE) already exists; not overwriting"; \
	else \
	    cp .env.example $(ENV_FILE); \
	    echo "created $(ENV_FILE) from .env.example — edit it before flashing"; \
	fi

flash: ## burn + customise an SD card (uses local serial generation)
	./flash-pi-headless.sh

flash-provisioned: ## reserve a serial from the provisioning service then flash
	./flash-pi-provisioned.sh

burn: ## just write the OS image to BURN_DEVICE (no customisation)
	@: "$${BURN_DEVICE:?set BURN_DEVICE=/dev/diskN to use this target}"
	@: "$${BURN_IMAGE_URL:=https://downloads.raspberrypi.com/raspios_lite_arm64_latest}"
	rpi-imager --cli "$$BURN_IMAGE_URL" "$$BURN_DEVICE"

ledger: ## show the local flashed-devices ledger
	@./device-ledger.sh

logs: ## list per-run flash log files (newest last)
	@ls -ltr logs/*.log 2>/dev/null || echo "no logs yet (logs/ is created on first flash)"

log: ## tail the most recent flash log
	@latest=$$(ls -t logs/*.log 2>/dev/null | head -n1); \
	 if [[ -z $$latest ]]; then echo "no logs yet"; exit 0; fi; \
	 echo "==> $$latest"; tail -n 200 "$$latest"

env: ## print the resolved environment values used by the flash scripts
	@printf '%-24s %s\n' \
	    ENV_FILE                "$(ENV_FILE)" \
	    PROVISIONING_URL        "$${PROVISIONING_URL:-(unset)}" \
	    PROVISIONING_OPERATOR   "$${PROVISIONING_OPERATOR:-(unset)}" \
	    NETALIZER_SERIAL        "$${NETALIZER_SERIAL:-(auto)}" \
	    PI_HOSTNAME             "$${PI_HOSTNAME:-(=serial)}" \
	    PI_USERNAME             "$${PI_USERNAME:-netalizer}" \
	    PI_SSH_PUBKEY           "$${PI_SSH_PUBKEY:-$$HOME/.ssh/id_ed25519.pub}" \
	    PI_WIFI_SSID            "$${PI_WIFI_SSID:-(none)}" \
	    PI_WIFI_COUNTRY         "$${PI_WIFI_COUNTRY:-US}" \
	    PI_LOCALE               "$${PI_LOCALE:-en_US.UTF-8}" \
	    PI_TIMEZONE             "$${PI_TIMEZONE:-America/Chicago}" \
	    BURN_DEVICE             "$${BURN_DEVICE:-(none)}" \
	    AP_CHANNEL              "$${AP_CHANNEL:-7}" \
	    AP_GATEWAY              "$${AP_GATEWAY:-192.168.50.1}" \
	    NETALIZER_LEDGER        "$${NETALIZER_LEDGER:-./flashed-devices.jsonl}"

check: ## bash -n + shellcheck on all scripts
	@for f in *.sh; do \
	    bash -n "$$f" || exit 1; \
	    if command -v shellcheck >/dev/null; then \
	        shellcheck -S style "$$f" || exit 1; \
	    fi; \
	done
	@echo "all scripts ok"
