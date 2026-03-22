mod socket;

use std::env;

use anyhow::Result;
use futures::stream::StreamExt;
use socketcan::tokio::CanFdSocket;
use socketcan::{CanAnyFrame, EmbeddedFrame, Id};

use std::time::{SystemTime, UNIX_EPOCH};

use tokio::net::TcpListener;
use tokio::sync::broadcast;
use tokio::sync::broadcast::Sender;

use crate::socket::handle_connection;

#[tokio::main]
async fn main() -> Result<()> {
  let addr = env::args()
    .nth(1)
    .unwrap_or_else(|| "0.0.0.0:9000".to_string());

  let (tx, _rx) = broadcast::channel(16);

  let try_socket = TcpListener::bind(&addr).await;
  let listener = try_socket.expect("Failed to bind");
  println!("Listening on: {}", addr);

  let ws_tx = tx.clone();
  let websocket_subscription = tokio::spawn(async move {
    while let Ok((stream, addr)) = listener.accept().await {
      println!("accepted {}", addr);
      let rx = ws_tx.subscribe();
      tokio::spawn(handle_connection(rx, stream, addr));
    }
  });

  let can0_socket = CanFdSocket::open("can0")?;
  let can0_subscription = subscribe_to_can_socket(can0_socket, 0, tx.clone());

  let can1_socket = CanFdSocket::open("can1")?;
  let can1_subscription = subscribe_to_can_socket(can1_socket, 1, tx.clone());

  tokio::join!(websocket_subscription, can0_subscription, can1_subscription);

  Ok(())
}

async fn subscribe_to_can_socket(
  mut can_socket: CanFdSocket,
  network_num: u8,
  tx: Sender<Vec<u8>>,
) -> tokio::task::JoinHandle<Result<()>> {
  tokio::spawn(async move {
    while let Some(Ok(frame)) = can_socket.next().await {
      let time = SystemTime::now().duration_since(UNIX_EPOCH)?;
      match frame {
        CanAnyFrame::Fd(frame) => {
          let data = frame.data();

          let mut vector: Vec<u8> = vec![1];
          vector.extend_from_slice(&time.as_secs().to_le_bytes());
          vector.extend_from_slice(&time.subsec_nanos().to_le_bytes());
          vector.push(0); // CAN Frame in frame.yml
          vector.push(network_num);

          // add arb id
          {
            let id = match frame.id() {
              Id::Standard(id) => id.as_raw() as u32,
              Id::Extended(id) => id.as_raw() as u32,
            };
            vector.extend_from_slice(&id.to_le_bytes());
          }

          // add flags
          {
            let mut flags: u8 = 0;

            if matches!(frame.id(), Id::Extended(_)) {
              flags |= 1 << 7;
            }

            // is canfd frame
            flags |= 1 << 4;

            if frame.is_brs() {
              flags |= 1 << 2
            }

            if frame.is_esi() {
              flags |= 1 << 1
            }

            vector.push(flags);
          }
          vector.push(data.len() as u8);
          vector.extend_from_slice(data);

          println!("{} data {:?} payload {:?}", network_num, data, vector);
          tx.send(vector)?;
        }
        CanAnyFrame::Normal(frame) => {
          let data = frame.data();

          let mut vector: Vec<u8> = vec![1];
          vector.extend_from_slice(&time.as_secs().to_le_bytes());
          vector.extend_from_slice(&time.subsec_nanos().to_le_bytes());
          vector.push(0); // CAN Frame in frame.yml
          vector.push(network_num);

          // add arb id
          {
            let id = match frame.id() {
              Id::Standard(id) => id.as_raw() as u32,
              Id::Extended(id) => id.as_raw() as u32,
            };
            vector.extend_from_slice(&id.to_le_bytes());
          }

          // add flags
          {
            let mut flags: u8 = 0;

            if matches!(frame.id(), Id::Extended(_)) {
              flags |= 1 << 7;
            }

            vector.push(flags);
          }

          vector.push(data.len() as u8);
          vector.extend_from_slice(data);

          println!("{} data {:?} payload {:?}", network_num, data, vector);
          tx.send(vector)?;
        }
        CanAnyFrame::Remote(_data) => {}
        CanAnyFrame::Error(_error) => {}
      }
    }
    Ok(())
  })
}
