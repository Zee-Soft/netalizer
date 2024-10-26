use crate::IcsSpyMessageVSB;

enum HardwareTimeStampID {
    None = 0,
    VSI = 1,
    AVT716 = 2,
    NICAN = 3,
    NEOVI = 4,
    AVT717 = 5,
    NEOv6VCAN = 6,
    DOUBLESEC = 7,
    NEORED10US = 8,
    NEORED25NS = 9,
    NEORED10NS = 10,
}

impl HardwareTimeStampID {
    fn from_u8(value: u8) -> HardwareTimeStampID {
        match value {
            0 => HardwareTimeStampID::None,
            1 => HardwareTimeStampID::VSI,
            2 => HardwareTimeStampID::AVT716,
            3 => HardwareTimeStampID::NICAN,
            4 => HardwareTimeStampID::NEOVI,
            5 => HardwareTimeStampID::AVT717,
            6 => HardwareTimeStampID::NEOv6VCAN,
            7 => HardwareTimeStampID::DOUBLESEC,
            8 => HardwareTimeStampID::NEORED10US,
            9 => HardwareTimeStampID::NEORED25NS,
            10 => HardwareTimeStampID::NEORED10NS,
            _ => panic!("Unknown value: {}", value),
        }
    }
}

fn get_time_type(message: *const IcsSpyMessageVSB) -> HardwareTimeStampID {
    unsafe {
        return if ((*message).time_stamp_hardware_id & 0x80) == 0 {
            HardwareTimeStampID::from_u8((*message).time_stamp_hardware_id)
        } else {
            HardwareTimeStampID::None
        };
    }
}

pub fn get_time_in_nanoseconds(message: *const IcsSpyMessageVSB) -> u64 {
    unsafe {
        let time: u64 = match get_time_type(message) {
            HardwareTimeStampID::NEORED10US => {
                ((((*message).time_hardware2 as u64) << 32) | (*message).time_hardware as u64) * 10
            }
            HardwareTimeStampID::NEORED25NS => {
                ((((*message).time_hardware2 as u64) << 32) | (*message).time_hardware as u64) * 25
            }
            HardwareTimeStampID::NEORED10NS => {
                ((((*message).time_hardware2 as u64) << 32) | (*message).time_hardware as u64)
                    * 10000
            }
            _ => panic!("unsupported timestamp"),
        };
        time + (1167609600 * 1000000000) // add unix time stamp of Jan 1 2007
    }
}

pub fn get_time_in_seconds(message: *const IcsSpyMessageVSB) -> u64 {
    get_time_in_nanoseconds(message) / 1000000000
}
