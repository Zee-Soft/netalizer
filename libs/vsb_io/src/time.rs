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
    fn from_u8(value: u8) -> Option<HardwareTimeStampID> {
        match value {
            0 => Some(HardwareTimeStampID::None),
            1 => Some(HardwareTimeStampID::VSI),
            2 => Some(HardwareTimeStampID::AVT716),
            3 => Some(HardwareTimeStampID::NICAN),
            4 => Some(HardwareTimeStampID::NEOVI),
            5 => Some(HardwareTimeStampID::AVT717),
            6 => Some(HardwareTimeStampID::NEOv6VCAN),
            7 => Some(HardwareTimeStampID::DOUBLESEC),
            8 => Some(HardwareTimeStampID::NEORED10US),
            9 => Some(HardwareTimeStampID::NEORED25NS),
            10 => Some(HardwareTimeStampID::NEORED10NS),
            _ => Option::None,
        }
    }
}

/// # Safety
/// `message` must be a valid pointer to a C-allocated `IcsSpyMessageVSB` struct
/// obtained from the VSBIO C library. The pointer must not be null and must
/// remain valid for the duration of this call.
fn get_time_type(message: *const IcsSpyMessageVSB) -> HardwareTimeStampID {
    // SAFETY: caller guarantees `message` is a valid, non-null pointer to IcsSpyMessageVSB
    unsafe {
        if ((*message).time_stamp_hardware_id & 0x80) == 0 {
            HardwareTimeStampID::from_u8((*message).time_stamp_hardware_id)
                .unwrap_or(HardwareTimeStampID::None)
        } else {
            HardwareTimeStampID::None
        }
    }
}

/// Returns the timestamp in nanoseconds, or `None` if the timestamp type is unsupported.
///
/// # Safety
/// `message` must be a valid pointer to a C-allocated `IcsSpyMessageVSB` struct.
pub fn get_time_in_nanoseconds(message: *const IcsSpyMessageVSB) -> Option<u64> {
    // SAFETY: caller guarantees `message` is a valid, non-null pointer to IcsSpyMessageVSB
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
            _ => return Option::None,
        };
        Some(time + (1167609600 * 1000000000)) // add unix time stamp of Jan 1 2007
    }
}

/// Returns the timestamp in seconds, or `None` if the timestamp type is unsupported.
///
/// # Safety
/// `message` must be a valid pointer to a C-allocated `IcsSpyMessageVSB` struct.
pub fn get_time_in_seconds(message: *const IcsSpyMessageVSB) -> Option<u64> {
    get_time_in_nanoseconds(message).map(|ns| ns / 1000000000)
}
