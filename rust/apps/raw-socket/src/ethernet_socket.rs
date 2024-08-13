use anyhow::{Context, Result};
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};
use tokio::sync::broadcast::Sender;

pub async fn subscribe_to_ethernet_socket(
  device: pcap::Device,
  network_num: u8,
  tx: Sender<Arc<Vec<u8>>>,
) -> tokio::task::JoinHandle<Result<()>> {
  // Setup Capture
  tokio::spawn(async move {
    let mut cap = pcap::Capture::from_device(device)
      .context("could not get capture device")?
      .immediate_mode(true)
      .open()
      .context("could not open open device for capture")?;

    while let Ok(packet) = cap.next_packet() {
      // get a packet and print its bytes
      let time = SystemTime::now().duration_since(UNIX_EPOCH)?;

      let mut vector: Vec<u8> = vec![1];
      vector.extend_from_slice(&time.as_secs().to_le_bytes());
      vector.extend_from_slice(&time.subsec_nanos().to_le_bytes());
      vector.push(2); // Ethernet Frame in frame.yml
      vector.push(network_num);
      vector.extend_from_slice(&packet.data);

      println!("{:?}", vector);
      let a = tx.send(Arc::new(vector));
      println!("{:?}", a);
      a?;
    }

    Ok(())
  })
}
