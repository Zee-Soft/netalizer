# Database Layout

Shared database layout for netalizer-server.

This service uses the simplest mixed-language setup:

- one shared migration source of truth
- separate query/code layers per language

Directory layout:

- migrations/
  Shared SQL migrations for the service schema.
- go/queries/
  Go-owned SQL files and sqlc config/output.
- rust/queries/
  Rust-owned SQL files or query modules.

Recommended workflow:

1. Change schema only through migrations in migrations/.
2. Keep Go query definitions under go/queries/.
3. Keep Rust query definitions under rust/queries/.
4. Do not try to share generated query code across languages.

Local commands:

- `make migration-add s=netalizer-server a=name`
- make migration-up s=netalizer-server
- make migration-down s=netalizer-server

Local DB defaults come from the shared db compose service:

- host: db from compose, localhost from host
- port: 5432
- user: admin
- password: password
- database: DB
