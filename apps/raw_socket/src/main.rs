mod socket;

#[cfg(feature = "can")]
mod can_socket;
mod ethernet_socket;
mod process_message;

use std::env;

use tokio::net::TcpListener;
use tokio::sync::{broadcast, mpsc};
use tokio::{self, task::JoinSet};

use crate::socket::get_socket_handle;

use crate::ethernet_socket::subscribe_to_ethernet_socket;
use anyhow::{Context, Result};

#[tokio::main]
async fn main() -> Result<()> {
  let addr = env::args()
    .nth(1)
    .unwrap_or_else(|| "0.0.0.0:9090".to_string());

  let mut set: JoinSet<Result<()>> = JoinSet::new();

  let (tx_from_parser, _rx_from_parser) = broadcast::channel(100);
  let (tx_from_socket, rx_from_socket) = mpsc::channel(100);

  println!("Connecting on: {}", addr);
  let try_socket = TcpListener::bind(&addr).await;
  let listener = try_socket.context("Failed to bind")?;
  println!("Listening on: {}", addr);
  set.spawn(async move { Ok(get_socket_handle(listener, tx_from_parser.clone()).await) });

  set.spawn(async move { process_message::process_message(rx_from_socket).await });

  let devices = pcap::Device::list().context("device lookup failed")?;
  // dbg!(devices);

  let ethernet0_socket = devices
    .into_iter()
    .find(|d| d.name == "en0")
    .context("no device available")?;

  //  pcap::Device::lookup()
  //   .context("device lookup failed")?
  //   .context("no device available")?;

  set.spawn(async move {
    subscribe_to_ethernet_socket(ethernet0_socket, 0, tx_from_socket.clone()).await
  });

  #[cfg(feature = "can")]
  {
    use crate::can_socket::subscribe_to_can_socket;
    println!("Connecting to CAN");
    let can0_socket = CanFdSocket::open("can0")?;
    set.spawn(async move { subscribe_to_can_socket(can0_socket, 0, tx_from_socket.clone()) });

    let can1_socket = CanFdSocket::open("can1")?;
    set.spawn(async move { subscribe_to_can_socket(can1_socket, 1, tx_from_socket.clone()) });
  }

  while let Some(res) = set.join_next().await {
    println!("result {:#?}", res);
  }

  Ok(())
}
