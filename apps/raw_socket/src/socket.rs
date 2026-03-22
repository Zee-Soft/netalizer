use anyhow::Result;
use futures_util::SinkExt;
use futures_util::{future, pin_mut, stream::TryStreamExt, StreamExt};
use std::net::SocketAddr;

use tokio::task::JoinHandle;

use tokio::net::{TcpListener, TcpStream};
use tokio::sync::broadcast::{Receiver, Sender};

pub async fn get_socket_handle(listener: TcpListener, ws_tx: Sender<Vec<u8>>) {
  while let Ok((stream, addr)) = listener.accept().await {
    println!("accepted {}", addr);
    let rx = ws_tx.subscribe();
    tokio::spawn(async move {
      let val = handle_connection(rx, stream, addr).await;
      if let Err(e) = val {
        println!("Error: {:?}", e);
      }
    });
  }
}

pub async fn handle_connection(
  mut rx: Receiver<Vec<u8>>,
  raw_stream: TcpStream,
  addr: SocketAddr,
) -> Result<()> {
  println!("Incoming TCP connection from: {}", addr);

  let ws_stream = tokio_tungstenite::accept_async(raw_stream)
    .await
    .expect("Error during the websocket handshake occurred");
  println!("WebSocket connection established: {}", addr);

  let (mut outgoing, incoming) = ws_stream.split();

  let broadcast_incoming = incoming.try_for_each(|msg| {
    println!(
      "Received a message from {}: {}",
      addr,
      msg.to_text().unwrap_or_default()
    );

    future::ok(())
  });

  let receive_from_others: JoinHandle<Result<(), tungstenite::Error>> = tokio::spawn(async move {
    loop {
      match rx.recv().await {
        Ok(data) => {
          outgoing
            .send(tungstenite::Message::Text({
              use std::fmt::Write;
              let mut msg = String::with_capacity(data.len() * 3 + 20);
              msg.push_str("{ data: \"");
              for x in data.iter() {
                write!(msg, "{}", x).unwrap();
              }
              msg.push_str("\" }");
              msg
            }))
            .await?
        }
        Err(e) => {
          println!("Error receiving data: {:?}", e);
          return Err(tungstenite::Error::ConnectionClosed);
        }
      }
    }
  });

  pin_mut!(broadcast_incoming, receive_from_others);
  future::select(broadcast_incoming, receive_from_others).await;

  println!("{} disconnected", &addr);
  Ok(())
}
