use futures_util::SinkExt;
use futures_util::{future, pin_mut, stream::TryStreamExt, StreamExt};
use std::net::SocketAddr;

use tokio::task::JoinHandle;

use tokio::net::TcpStream;
use tokio::sync::broadcast::Receiver;

use anyhow::{Error, Result};

pub async fn handle_connection(mut rx: Receiver<Vec<u8>>, raw_stream: TcpStream, addr: SocketAddr) {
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
      msg.to_text().unwrap()
    );

    future::ok(())
  });

  let receive_from_others: JoinHandle<Result<()>> = tokio::spawn(async move {
    loop {
      match rx.recv().await {
        Ok(data) => outgoing
          .send(tokio_tungstenite::tungstenite::Message::Text(
            data.iter().fold(String::from("{ data: \""), |acc, x| {
              acc + x.to_string().as_str()
            }) + "\" }",
          ))
          .await
          .map_err(|e| Error::from(e))?,
        Err(e) => {
          println!("Error receiving data: {:?}", e);
          return Err(Error::from(tungstenite::Error::ConnectionClosed));
        }
      }
    }
  });

  pin_mut!(broadcast_incoming, receive_from_others);
  future::select(broadcast_incoming, receive_from_others).await;

  println!("{} disconnected", &addr);
}
