use std::sync::Arc;

use anyhow::{Error, Result};
use can_dbc::DBC;
use protocol_to_hook::{
  DecodingSchema, Endianess, ExpressionValue, Field, Group, HookLister, Protocol, State, Variable,
};

use log::info;

pub fn gen_hook_from_dbc_string(dbc_string: &str) -> Result<Protocol> {
  // `can_dbc`'s nom-based parser is strict about two things real-world
  // DBC files often get wrong:
  //   1. Line endings: only `\n` is accepted; many opendbc files
  //      (Tesla / Hyundai / Ford) ship with Windows CRLF.
  //   2. Final line termination: the last record (often a `VAL_`) must
  //      end with a newline; some files omit it.
  // Normalise both up front so the parser sees an LF-terminated stream.
  let mut s = if dbc_string.contains('\r') {
    dbc_string.replace("\r\n", "\n").replace('\r', "\n")
  } else {
    dbc_string.to_string()
  };
  if !s.ends_with('\n') {
    s.push('\n');
  }
  // Some real-world DBCs (notably Tesla's opendbc files) declare nodes
  // across multiple indented lines:
  //   BU_:
  //       NEO
  //       MCU
  //       GTW
  // The DBC grammar requires the node list on a single line after `BU_:`.
  // can_dbc's nom parser bails immediately when it sees the newline,
  // leaving an empty `DBC` (no messages, no hooks). Flatten the block
  // into one space-separated line before parsing.
  s = flatten_bu_block(&s);
  let input: &str = &s;

  // `can_dbc::Error::Incomplete` carries a fully-built `DBC` alongside the
  // unparsed tail — that means the parser made it through enough of the
  // file to extract messages & signals, and only choked on something
  // optional (typically attribute definitions, value tables for unknown
  // signals, etc.). Treat that case as a successful load so messy DBCs in
  // the wild (Tesla, comma_body, certain VW/PSA files) still yield usable
  // hooks instead of being dropped entirely.
  let dbc = match DBC::try_from(input) {
    Ok(dbc) => dbc,
    Err(can_dbc::Error::Incomplete(dbc, remaining)) => {
      let preview: String = remaining.chars().take(80).collect();
      log::warn!(
        "dbc_parser: parsed partially; unrecognised trailing content (first 80 chars): {preview:?}"
      );
      dbc
    }
    Err(err) => {
      // Compact the error so logs remain readable. The full nom diagnostic
      // is dumped at debug level for anyone who needs to dig in.
      log::debug!("dbc_parser: full DBC decode error: {err:#?}");
      return Err(Error::msg("Decode Error"));
    }
  };

  let messages = dbc.messages().iter().map(|message| {
    let id = message.message_id();
    let name = message.message_name();
    let length = message.message_size();
    let node = message.transmitter();

    info!(
      "Message: {} (ID: {:?}, Length: {}, Sender: {:?})",
      name, id, length, node
    );

    let signals = message.signals().iter().map(|signal| {
      let name = signal.name();
      let length = signal.signal_size();
      let start_bit = signal.start_bit();
      let byte_order = signal.byte_order();
      let unit = signal.unit();
      let max = signal.max();
      let min = signal.min();
      let value_type = signal.value_type();
      let states = dbc.value_descriptions_for_signal(*id, name);

      let factor = signal.factor();
      let offset = signal.offset();

      // DBC's `start_bit` is always given in "sawtooth" / Intel bit
      // numbering (bit 0 = LSB of byte 0, bit 7 = MSB of byte 0,
      // bit 8 = LSB of byte 1, ...). `binary_parser::Buffer` interprets
      // its `bit_start` differently depending on endianness:
      //   * little-endian path: expects DBC sawtooth numbering (it
      //     toggles to physical MSB-0 internally). Pass start_bit as-is.
      //   * big-endian path: expects MSB-0 / network bit numbering and
      //     reads bits contiguously upward. For a Motorola signal the
      //     DBC start_bit points to the MSB, so we just need to translate
      //     that single position from sawtooth to MSB-0:
      //         msb0 = sawtooth + 7 - 2 * (sawtooth % 8)
      //     and the signal extends from there for `length` bits.
      let parser_start = match byte_order {
        can_dbc::ByteOrder::LittleEndian => *start_bit,
        can_dbc::ByteOrder::BigEndian => {
          let sb = *start_bit;
          sb + 7 - 2 * (sb % 8)
        }
      };

      info!("Signal: {} (Length: {}, Start Bit: {} (parser_start={}), Byte Order: {:?}, Unit: {:?}, Max: {}, Min: {}, Value Type: {:?}, Factor: {}, Offset: {})", name, length, start_bit, parser_start, byte_order, unit, max, min, value_type, factor, offset);

      Arc::new(DecodingSchema::Variable(Variable {
        name: Some(name.to_string()),
        short_name: None,
        long_name: None,
        tag: Some(name.to_lowercase()),
        aliases: None,
        extend: None,
        format: None,
        length: Some(ExpressionValue::Integer(*length)),
        value: None,
        states: states.map(|s| {
          s.iter()
            .map(|val| State {
              name: val.b().clone(),
              description: None,
              tag: None,
              start: None,
              end: None,
              value: Some(*val.a() as u64),
            })
            .collect()
        }),
        start: Some(ExpressionValue::Integer(parser_start)),
        enable: None,
        summary: None,
        endian: Some(match byte_order {
          can_dbc::ByteOrder::LittleEndian => Endianess::Little,
          can_dbc::ByteOrder::BigEndian => Endianess::Big,
        }),
        hidden: None,
      }))
    }).collect::<Vec<Arc<DecodingSchema>>>();

    HookLister {
        expression: ExpressionValue::String(format!("can_frame.arb_id == {}", id.raw())),
        location: "can_frame.data".to_string(),
        decoding: Arc::new(DecodingSchema::Field(Field::Group(Group {
          aliases: None,
          enable: None,
          extend: None,
          fields: signals,
          format: None,
          long_name: None,
          name: Some(name.to_string()),
          recursion: None,
          short_name: None,
          start: Some(ExpressionValue::Integer(*length)),
          tag: Some(name.to_lowercase()),      
          hidden: None,
        }))),
    }
  }).collect::<Vec<HookLister>>();

  Ok(Protocol {
    hooks: messages,
    derived_messages: Vec::new(),
  })
}

/// Flatten a multi-line `BU_:` (node list) block into a single
/// space-separated line. opendbc's Tesla files write nodes as:
///
/// ```text
/// BU_:
///     NEO
///     MCU
///     GTW
/// ```
///
/// but the DBC grammar (and `can_dbc`) require all nodes on the same
/// line: `BU_: NEO MCU GTW`. Returns the input unchanged when no
/// multi-line BU_ block is detected.
fn flatten_bu_block(input: &str) -> String {
  let Some(bu_pos) = find_line_start(input, "BU_:") else {
    return input.to_string();
  };

  // Locate end of the `BU_:` line.
  let line_end = input[bu_pos..]
    .find('\n')
    .map(|n| bu_pos + n)
    .unwrap_or(input.len());
  let bu_line = &input[bu_pos..line_end];

  // Walk forward collecting indented / blank continuation lines until
  // we hit a non-indented, non-blank line (start of next section).
  let mut cursor = line_end + 1; // skip the '\n'
  let mut extras: Vec<&str> = Vec::new();
  let bytes = input.as_bytes();
  while cursor < bytes.len() {
    let next_nl = input[cursor..]
      .find('\n')
      .map(|n| cursor + n)
      .unwrap_or(input.len());
    let line = &input[cursor..next_nl];
    let trimmed = line.trim();
    if trimmed.is_empty() {
      // Blank line — end of BU_ section per DBC convention.
      cursor = next_nl + 1;
      break;
    }
    let first = line.as_bytes()[0];
    if first == b' ' || first == b'\t' {
      extras.push(trimmed);
      cursor = next_nl + 1;
    } else {
      // Non-indented line — already on the next section, stop here
      // without consuming it.
      break;
    }
  }

  if extras.is_empty() {
    return input.to_string();
  }

  let mut rebuilt = String::with_capacity(input.len());
  rebuilt.push_str(&input[..bu_pos]);
  rebuilt.push_str(bu_line.trim_end());
  for node in &extras {
    for tok in node.split_whitespace() {
      rebuilt.push(' ');
      rebuilt.push_str(tok);
    }
  }
  rebuilt.push('\n');
  rebuilt.push_str(&input[cursor..]);
  rebuilt
}

fn find_line_start(input: &str, needle: &str) -> Option<usize> {
  if input.starts_with(needle) {
    return Some(0);
  }
  let mut search_from = 0;
  while let Some(rel) = input[search_from..].find(needle) {
    let abs = search_from + rel;
    if abs == 0 || input.as_bytes()[abs - 1] == b'\n' {
      return Some(abs);
    }
    search_from = abs + 1;
  }
  None
}

#[cfg(test)]
mod tests {
  use binary_parser::Parser;
  use log::LevelFilter;
  use protocol_to_hook::gen_hook_from_protocol;

  use super::*;

  use anyhow::Result;

  #[test]
  fn test_read_db() -> Result<()> {
    env_logger::builder().filter_level(LevelFilter::Info).init();
    let protocol = gen_hook_from_dbc_string(
      r#"
VERSION ""

NS_ : 
    NS_DESC_
    CM_
    BA_DEF_
    BA_
    VAL_
    CAT_DEF_
    CAT_
    FILTER
    BA_DEF_DEF_
    EV_DATA_
    ENVVAR_DATA_
    SGTYPE_
    SGTYPE_VAL_
    BA_DEF_SGTYPE_
    BA_SGTYPE_
    SIG_TYPE_REF_
    VAL_TABLE_
    SIG_GROUP_
    SIG_VALTYPE_
    SIGTYPE_VALTYPE_
    BO_TX_BU_
    BA_DEF_REL_
    BA_REL_
    BA_DEF_DEF_REL_
    BU_SG_REL_
    BU_EV_REL_
    BU_BO_REL_
    SG_MUL_VAL_

BS_:

BU_: XXX

BO_ 130 EPAS_INFO: 8 XXX
 SG_ SteMdule_U_Meas : 39|8@0+ (0.05,6.0) [0|0] "Volts" XXX
 SG_ SteMdule_I_Est : 21|12@0+ (0.05,-64.0) [0|0] "Amps" XXX
 SG_ EPAS_FAILURE : 9|2@0+ (1,0) [0|0] "" XXX
 SG_ SteeringColumnTorque : 7|8@0+ (0.0625,-8.0) [0|0] "Nm" XXX
 SG_ SAPPAngleControlStat6 : 15|1@0+ (1,0) [0|0] "" XXX
 SG_ SAPPAngleControlStat5 : 14|1@0+ (1,0) [0|0] "" XXX
 SG_ SAPPAngleControlStat4 : 13|1@0+ (1,0) [0|0] "" XXX
 SG_ SAPPAngleControlStat3 : 12|1@0+ (1,0) [0|0] "" XXX
 SG_ SAPPAngleControlStat2 : 11|1@0+ (1,0) [0|0] "" XXX
 SG_ SAPPAngleControlStat1 : 23|2@0+ (1,0) [0|0] "" XXX

BO_ 118 Steering_Wheel_Data_CG1: 8 XXX
 SG_ SteWhlRelInit_An_Sns : 6|15@0+ (0.1,-1600.0) [0|0] "deg" XXX
 SG_ SteWhlRelCalib_An_Sns : 23|15@0+ (0.1,-1600.0) [0|0] "deg" XXX
 SG_ SteWhlRelInit2_An_Sns : 55|16@0+ (0.1,-3200.0) [0|0] "deg" XXX
 SG_ SteWhlAn_No_Cs : 39|8@0+ (1,0) [0|0] "" XXX
 SG_ SteWhlAn_No_Cnt : 47|4@0+ (1,0) [0|0] "Counts" XXX

BO_ 131 Steering_Buttons: 8 XXX
 SG_ Right_Turn_Light : 5|1@0+ (1,0) [0|0] "" XXX
 SG_ Left_Turn_Light : 4|1@0+ (1,0) [0|0] "" XXX
 SG_ Dist_Decr : 12|1@0+ (1,0) [0|0] "" XXX
 SG_ Dist_Incr : 11|1@0+ (1,0) [0|0] "" XXX
 SG_ Cancel : 8|1@0+ (1,0) [0|0] "" XXX
 SG_ Resume : 29|1@0+ (1,0) [0|0] "" XXX
 SG_ Set : 28|1@0+ (1,0) [0|0] "" XXX
 SG_ Main : 38|1@0+ (1,0) [0|0] "" XXX

BO_ 145 Yaw_Data: 8 XXX
 SG_ VehYaw_W_Actl : 39|16@0+ (0.0002,-6.5) [0|0] "rad/s" XXX
 SG_ VehRol_W_Actl : 23|16@0+ (0.0002,-6.5) [0|0] "rad/s" XXX
 SG_ VehPtch_W_Actl : 7|16@0+ (0.0002,-6.5) [0|0] "rad/s" XXX

BO_ 146 Accel_Data: 8 XXX
 SG_ VehVertAActl_D_Qf : 38|2@0+ (1,0) [0|0] "" XXX
 SG_ VehLongAActl_D_Qf : 22|2@0+ (1,0) [0|0] "" XXX
 SG_ VehLatAActl_D_Qf : 6|2@0+ (1,0) [0|0] "" XXX
 SG_ VehVert_A_Actl : 36|13@0+ (0.01,-40.0) [0|0] "m/s^2" XXX
 SG_ VehLong_A_Actl : 20|13@0+ (0.01,-40.0) [0|0] "m/s^2" XXX
 SG_ VehLat_A_Actl : 4|13@0+ (0.01,-40.0) [0|0] "m/s^2" XXX

BO_ 357 Cruise_Status: 8 XXX
 SG_ Brake_Drv_Appl : 5|1@0+ (1,0) [0|0] "" XXX
 SG_ Cruise_State : 11|4@0+ (1,0) [0|0] "" XXX
 SG_ Set_Speed : 23|8@0+ (1,0) [0|0] "" XXX

BO_ 516 EngineData_14: 8 XXX
 SG_ ApedPosScal_Pc_Actl : 1|10@0+ (0.1,0) [0|0] "%" XXX

BO_ 535 WheelSpeed_CG1: 8 XXX
 SG_ WhlRr_W_Meas : 55|14@0+ (0.04,0) [0|0] "rad/s" XXX
 SG_ WhlRl_W_Meas : 39|14@0+ (0.04,0) [0|0] "rad/s" XXX
 SG_ WhlFr_W_Meas : 23|14@0+ (0.04,0) [0|0] "rad/s" XXX
 SG_ WhlFl_W_Meas : 7|14@0+ (0.04,0) [0|0] "rad/s" XXX

BO_ 534 WheelData: 8 XXX
 SG_ WhlRotatRr_No_Cnt : 23|8@0+ (1,0) [0|0] "" XXX
 SG_ WhlDirRr_D_Actl : 33|2@0+ (1,0) [0|0] "" XXX
 SG_ WhlDirRl_D_Actl : 39|2@0+ (1,0) [0|0] "" XXX
 SG_ WhlDirFr_D_Actl : 37|2@0+ (1,0) [0|0] "" XXX
 SG_ WhlDirFl_D_Actl : 35|2@0+ (1,0) [0|0] "" XXX
 SG_ WhlRotatRl_No_Cnt : 31|8@0+ (1,0) [0|0] "" XXX
 SG_ WhlRotatFr_No_Cnt : 7|8@0+ (1,0) [0|0] "" XXX
 SG_ WhlRotatFl_No_Cnt : 15|8@0+ (1,0) [0|0] "" XXX
 SG_ WHEEL_ROLLING_TIMESTAMP : 47|8@0+ (1,0) [0|0] "" XXX

BO_ 947 Doors: 8 XXX
 SG_ Door_FL_Open : 61|1@0+ (1,0) [0|0] "" XXX
 SG_ Door_FR_Open : 60|1@0+ (1,0) [0|0] "" XXX
 SG_ Door_RL_Open : 48|1@0+ (1,0) [0|0] "" XXX
 SG_ Door_RR_Open : 49|1@0+ (1,0) [0|0] "" XXX

BO_ 963 BCM_to_HS_Body: 8 XXX
 SG_ Brake_Lights : 8|1@0+ (1,0) [0|0] "" XXX

BO_ 970 Lane_Keep_Assist_Control: 8 XXX
 SG_ Lkas_Action : 7|4@0+ (1,0) [0|15] "" XXX
 SG_ Lkas_Alert : 3|4@0+ (1,0) [0|15] "" XXX
 SG_ Lane_Curvature : 15|12@0+ (5e-06,-0.01) [0|0] "1/m" XXX
 SG_ Steer_Angle_Req : 19|12@0+ (0.04297,-88.00445) [0|0] "deg" XXX

BO_ 972 Lane_Keep_Assist_Status: 8 XXX
 SG_ LaHandsOff_B_Actl : 7|1@0+ (1,0) [0|0] "" XXX
 SG_ LaActDeny_B_Actl : 6|1@0+ (1,0) [0|0] "" XXX
 SG_ LaActAvail_D_Actl : 5|2@0+ (1,0) [0|0] "" XXX

BO_ 984 Lane_Keep_Assist_Ui: 8 XXX
 SG_ Set_Me_X80 : 39|8@0+ (1,0) [0|255] "" XXX
 SG_ Set_Me_X45 : 47|8@0+ (1,0) [0|255] "" XXX
 SG_ Lines_Hud : 55|4@0+ (1,0) [0|15] "" XXX
 SG_ Hands_Warning_W_Chime : 50|1@0+ (1,0) [0|1] "" XXX
 SG_ Hands_Warning : 49|1@0+ (1,0) [0|1] "" XXX
 SG_ Set_Me_X30 : 63|8@0+ (1,0) [0|255] "" XXX

VAL_ 357 Cruise_State 4 "active" 3 "standby" 0 "off" ;
VAL_ 970 Lkas_Action 15 "off" 9 "abrupt" 8 "abrupt2" 5 "smooth" 4 "smooth2" ;
VAL_ 970 Lkas_Alert 15 "no_alert" 3 "high_intensity" 2 "mid_intensity" 1 "low_intensity" ;
VAL_ 972 LaActAvail_D_Actl 3 "available" 2 "tbd" 1 "not_available" 0 "fault" ;
VAL_ 984 Lines_Hud 15 "none" 11 "grey_yellow" 8 "green_red" 7 "yellow_grey" 6 "grey_grey" 4 "red_green" 3 "green_green" ;
"#,
    )?;

    let hooks = gen_hook_from_protocol(protocol)?;
    let parser = hooks
      .into_iter()
      .map(Arc::new)
      .fold(Parser::new(), |mut parser, hook| {
        parser.add_hook(hook);
        parser
      });

    println!("{:#?}", parser);

    Ok(())
  }
}
