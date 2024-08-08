use anyhow::Result;
use socketcan::tokio::{AsyncCanSocket, CanFdSocket};
use socketcan::EmbeddedFrame;
use socketcan::{CanAnyFrame, CanDataFrame, Id};

use futures::stream::StreamExt;

use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tokio::sync::broadcast::Sender;

pub async fn subscribe_to_can_socket(
  mut can_socket: CanFdSocket,
  network_num: u8,
  tx: Sender<Vec<u8>>,
) -> tokio::task::JoinHandle<Result<()>> {
  tokio::spawn(async move {
    while let Some(Ok(frame)) = can_socket.next().await {
      let time = SystemTime::now().duration_since(UNIX_EPOCH)?;
      let vector = build_vector(&time, network_num, &frame)?;
      tx.send(vector)?;
    }
    Ok(())
  })
}

fn build_vector(time: &Duration, network_num: u8, frame: &CanAnyFrame) -> Result<Vec<u8>> {
  let mut vector: Vec<u8> = vec![1];
  vector.extend_from_slice(&time.as_secs().to_le_bytes());
  vector.extend_from_slice(&time.subsec_nanos().to_le_bytes());
  vector.push(0); // CAN Frame in frame.yml
  vector.push(network_num);

  let id = match frame {
    CanAnyFrame::Fd(frame) => Some(frame.id()),
    CanAnyFrame::Normal(frame) => Some(frame.id()),
    _ => None,
  };

  if let Some(id) = id {
    let id_val = match id {
      Id::Standard(id) => id.as_raw() as u32,
      Id::Extended(id) => id.as_raw() as u32,
    };
    vector.extend_from_slice(&id_val.to_le_bytes());
  } else {
    vector.extend_from_slice(&0u32.to_le_bytes());
  }

  let mut flags: u8 = 0;
  if matches!(frame, CanAnyFrame::Fd(frame) if frame.is_extended())
    || matches!(frame, CanAnyFrame::Normal(frame) if frame.is_extended())
  {
    flags |= 1 << 7;
  }
  if let CanAnyFrame::Fd(frame) = frame {
    flags |= 1 << 4;
    if frame.is_brs() {
      flags |= 1 << 2;
    }
    if frame.is_esi() {
      flags |= 1 << 1;
    }
  }
  vector.push(flags);

  let data = match frame {
    CanAnyFrame::Fd(frame) => frame.data(),
    CanAnyFrame::Normal(frame) => frame.data(),
    _ => &[],
  };
  vector.push(data.len() as u8);
  vector.extend_from_slice(data);

  println!("{} data {:?} payload {:?}", network_num, data, vector);
  Ok(vector)
}
//
// async fn subscribe_to_can_socket(
//   mut can_socket: CanFdSocket,
//   network_num: u8,
//   tx: Sender<Vec<u8>>,
// ) -> tokio::task::JoinHandle<Result<()>> {
//   tokio::spawn(async move {
//     while let Some(Ok(frame)) = can_socket.next().await {
//       let time = SystemTime::now().duration_since(UNIX_EPOCH)?;
//       match frame {
//         CanAnyFrame::Fd(frame) => {
//           let data = frame.data();
//
//           let mut vector: Vec<u8> = vec![1];
//           unsafe { vector.extend_from_slice(any_as_u8_slice(&time)) };
//           vector.push(0); // CAN Frame in frame.yml
//           vector.push(network_num);
//
//           // add arb id
//           {
//             let id = match frame.id() {
//               Id::Standard(id) => id.as_raw() as u32,
//               Id::Extended(id) => id.as_raw() as u32,
//             };
//             unsafe { vector.extend_from_slice(any_as_u8_slice(&id)) };
//           }
//
//           // add flags
//           {
//             let mut flags: u8 = 0;
//
//             if matches!(frame.id(), Id::Extended(_)) {
//               flags |= 1 << 7;
//             }
//
//             // is canfd frame
//             flags |= 1 << 4;
//
//             if frame.is_brs() {
//               flags |= 1 << 2
//             }
//
//             if frame.is_esi() {
//               flags |= 1 << 1
//             }
//
//             vector.push(flags);
//           }
//           vector.push(data.len() as u8);
//           vector.extend_from_slice(data);
//
//           println!("{} data {:?} payload {:?}", network_num, data, vector);
//           tx.send(vector)?;
//         }
//         CanAnyFrame::Normal(frame) => {
//           let data = frame.data();
//
//           let mut vector: Vec<u8> = vec![1];
//           unsafe { vector.extend_from_slice(any_as_u8_slice(&time)) };
//           vector.push(0); // CAN Frame in frame.yml
//           vector.push(network_num);
//
//           // add arb id
//           {
//             let id = match frame.id() {
//               Id::Standard(id) => id.as_raw() as u32,
//               Id::Extended(id) => id.as_raw() as u32,
//             };
//             unsafe { vector.extend_from_slice(any_as_u8_slice(&id)) };
//           }
//
//           // add flags
//           {
//             let mut flags: u8 = 0;
//
//             if matches!(frame.id(), Id::Extended(_)) {
//               flags |= 1 << 7;
//             }
//
//             vector.push(flags);
//           }
//
//           vector.push(data.len() as u8);
//           vector.extend_from_slice(data);
//
//           println!("{} data {:?} payload {:?}", network_num, data, vector);
//           tx.send(vector)?;
//         }
//         CanAnyFrame::Remote(data) => {}
//         CanAnyFrame::Error(error) => {}
//       }
//     }
//     Ok(())
//   })
// }
