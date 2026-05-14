mod source;

use std::path::{Path, PathBuf};
use std::sync::Arc;

use anyhow::{Context, Result};
use clap::Parser as ClapParser;
use log::info;

use binary_parser::Buffer;
use message_parser::MessageParser;

use source::{FileFormat, FrameSource};

#[derive(ClapParser, Debug)]
#[command(
  name = "file_reader",
  about = "Read and parse PCAP/ZST/MF4/VSB capture files"
)]
struct Args {
  /// Path to the capture file (.pcap, .pcapng, .cap, .zst, .mf4, .vsb)
  #[arg(short, long)]
  input: PathBuf,

  /// Additional protocol definition files (.yml, .dbc, .vsdb) to load
  #[arg(short, long)]
  protocol: Vec<PathBuf>,
}

fn main() -> Result<()> {
  env_logger::init();
  let args = Args::parse();

  info!("Loading protocol definitions...");
  let mut mp = MessageParser::new().context("Failed to initialize MessageParser")?;

  for proto_path in &args.protocol {
    info!("Loading protocol file: {}", proto_path.display());
    if proto_path.is_dir() {
      load_protocol_dir(proto_path, &mut mp);
    } else {
      if let Err(e) = mp.load_file(proto_path.clone()) {
        log::warn!("Failed to load {}: {:#}", proto_path.display(), e);
      }
    }
  }

  let format = FileFormat::detect(&args.input)
    .with_context(|| format!("Unsupported file: {}", args.input.display()))?;

  info!("Reading {:?} file: {}", format, args.input.display());

  let source = FrameSource::open(&args.input, format)?;
  let frames = source.into_frames()?;

  let total_frames = frames.len();

  info!("Processing {} frames...", total_frames);

  let mut parsed_count = 0u64;
  for frame in frames {
    let buffer = Arc::new(Buffer::new(Arc::new(frame)));
    if let Some(result) = mp.parse_buffer(buffer) {
      parsed_count += 1;
      let state = result.read().unwrap();
      for var in state.get_variable_instances() {
        println!("{:?}", var);
      }
    }
  }

  info!(
    "Done. Parsed {}/{} frames successfully.",
    parsed_count, total_frames
  );

  Ok(())
}

fn load_protocol_dir(dir: &Path, mp: &mut MessageParser) {
  let entries = match std::fs::read_dir(dir) {
    Ok(e) => e,
    Err(e) => {
      log::warn!("Failed to read directory {}: {}", dir.display(), e);
      return;
    }
  };
  for entry in entries {
    let entry = match entry {
      Ok(e) => e,
      Err(_) => continue,
    };
    let path = entry.path();
    if path.is_dir() {
      load_protocol_dir(&path, mp);
    } else if let Some(ext) = path.extension().and_then(|e| e.to_str())
      && matches!(ext, "yml" | "dbc" | "vsdb")
    {
      info!("  Loading: {}", path.display());
      if let Err(e) = mp.load_file(path.clone()) {
        log::warn!("  Failed to load {}: {:#}", path.display(), e);
      }
    }
  }
}
