use anyhow::{Context, Result};
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};
use tokio::sync::mpsc::Sender;

pub async fn subscribe_to_ethernet_socket(
  device: pcap::Device,
  network_num: u8,
  tx: Sender<Arc<Vec<u8>>>,
) -> Result<()> {
  // Setup Capture
  let cap = pcap::Capture::from_device(device)
    .context("could not get capture device")?
    .immediate_mode(true)
    .open()
    .context("could not open open device for capture")?;

  let cap = Arc::new(std::sync::Mutex::new(cap));

  while let Ok(data) = tokio::task::spawn_blocking({
    let cap = Arc::clone(&cap);
    move || -> Result<Vec<u8>> {
      let mut cap = cap.lock().map_err(|_| anyhow::anyhow!("lock poisoned"))?;
      let packet = cap.next_packet().context("could not get packet")?;
      Ok(packet.data.to_vec())
    }
  })
  .await
  .context("something went wrong")?
  {
    let time = SystemTime::now().duration_since(UNIX_EPOCH)?;

    let mut vector: Vec<u8> = vec![1];
    vector.extend_from_slice(&time.as_secs().to_le_bytes());
    vector.extend_from_slice(&time.subsec_nanos().to_le_bytes());
    vector.push(2); // Ethernet Frame in frame.yml
    vector.push(network_num);
    vector.extend_from_slice(&data);

    tx.send(Arc::new(vector)).await.context("send failed")?;
  }

  Ok(())
}
