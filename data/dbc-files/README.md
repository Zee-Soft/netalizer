# DBC files

Flat directory of standalone `.dbc` (CAN signal database) files loaded by the
server when `NETALIZER_DBC_ROOT` points here (default in the repo).

## Source

These files are the assembled DBCs from
[commaai/opendbc](https://github.com/commaai/opendbc), originally located at
`opendbc/dbc/` in that repo. License: see upstream (MIT at time of import).

## Layout

Single flat directory. Every file is a standalone DBC ready to load — no
fragment includes, no generator templates, no Python source. To refresh:

```bash
git clone --depth 1 https://github.com/commaai/opendbc.git /tmp/opendbc
rm data/dbc-files/*.dbc
cp /tmp/opendbc/opendbc/dbc/*.dbc data/dbc-files/
```

## How it's loaded

[`load_protocol_dir`](../../services/rust/netalizer-server/src/main.rs)
recursively walks the directory and loads any file with extension
`.yml | .dbc | .vsdb` into the global `MessageParser` at startup.
