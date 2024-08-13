mod socket;

mod can_socket;
mod ethernet_socket;
mod process_message;

use std::env;

use futures::stream::StreamExt;
use socketcan::tokio::CanFdSocket;
use socketcan::EmbeddedFrame;

use tokio;
use tokio::net::TcpListener;
use tokio::sync::broadcast;

use crate::socket::get_socket_handle;

use crate::can_socket::subscribe_to_can_socket;
use crate::ethernet_socket::subscribe_to_ethernet_socket;
use anyhow::{Context, Result};

#[tokio::main]
async fn main() -> Result<()> {
  let addr = env::args()
    .nth(1)
    .unwrap_or_else(|| "0.0.0.0:9090".to_string());

  // let (tx_from_parser, mut rx_from_parser) = broadcast::channel(100);
  let (tx_from_socket, mut rx_from_socket) = broadcast::channel(100);

  println!("Connecting on: {}", addr);
  let try_socket = TcpListener::bind(&addr).await;
  let listener = try_socket.context("Failed to bind")?;
  println!("Listening on: {}", addr);
  // let websocket_subscription = get_socket_handle(listener, rx_from_parser);

  // let devices = pcap::Device::list().context("device lookup failed")?;
  // println!("Using device {:#?}", devices);

  let ethernet0_socket = pcap::Device::lookup()
    .context("device lookup failed")?
    .context("no device available")?;
  let ethernet0_subscription = subscribe_to_ethernet_socket(ethernet0_socket, 0, tx_from_socket);

  // #[cfg(feature = "can")]
  // {
  //   println!("Connecting to CAN");
  //   let can0_socket = CanFdSocket::open("can0")?;
  //   let can0_subscription = subscribe_to_can_socket(can0_socket, 0, tx_from_socket.clone());

  //   let can1_socket = CanFdSocket::open("can1")?;
  //   let can1_subscription = subscribe_to_can_socket(can1_socket, 1, tx_from_socket.clone());
  //   tokio::join!(
  //     websocket_subscription,
  //     ethernet0_subscription,
  //     can0_subscription,
  //     can1_subscription
  //   );
  // }

  let parser = process_message::process_message(rx_from_socket);

  let (a, b) = tokio::join!(ethernet0_subscription, parser);

  // let (a, b, c) = tokio::join!(websocket_subscription, ethernet0_subscription, parser);
  a.await?;
  b.await?;
  Ok(())
}
