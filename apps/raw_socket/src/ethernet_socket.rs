use anyhow::{Context, Result};
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};
use tokio::sync::mpsc::Sender;
use tokio::sync::Mutex;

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

  let cap = Arc::new(Mutex::new(cap));

  while let Ok(data) = tokio::task::spawn_blocking({
    let cap = Arc::clone(&cap);
    move || -> Result<Vec<u8>> {
      let rt = tokio::runtime::Runtime::new().context("could not create runtime")?;
      rt.block_on(async {
        let mut cap = cap.lock().await;
        let packet = cap.next_packet().context("could not get packet")?;
        Ok(packet.data.to_vec())
      })
    }
  })
  .await
  .context("something went wrong")?
  {
    // get a packet and print its bytes
    let time = SystemTime::now().duration_since(UNIX_EPOCH)?;

    let mut vector: Vec<u8> = vec![1];
    vector.extend_from_slice(&time.as_secs().to_le_bytes());
    vector.extend_from_slice(&time.subsec_nanos().to_le_bytes());
    vector.push(2); // Ethernet Frame in frame.yml
    vector.push(network_num);
    vector.extend_from_slice(&data);

    // println!("{:?}", vector);

    tx.send(Arc::new(vector)).await;
    // println!("send {:#?}",);
  }

  Ok(())
}
