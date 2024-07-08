pub mod time;

extern crate libc;

#[repr(C)]
#[derive(Debug)]
pub struct IcsSpyMessageVSB {
    pub status_bit_field: u32,
    pub status_bit_field2: u32,
    pub time_hardware: u32,
    pub time_hardware2: u32,
    pub time_system: u32,
    pub time_system2: u32,
    pub time_stamp_hardware_id: u8,
    pub time_stamp_system_id: u8,
    pub network_id: u8,
    pub node_id: u8,
    pub protocol: u8,
    pub message_piece_id: u8,
    pub extra_data_ptr_enabled: u8,
    pub number_bytes_header: u8,
    pub number_bytes_data: u8,
    pub network_id2: u8,
    pub description_id: u16,
    pub arb_id_or_header: u32,
    pub data: [u8; 8],
    pub ack_bytes: [u8; 8],
    pub extra_data_ptr: u32,
    pub misc_data: u8,
    pub reserved: [u8; 3],
}

type ReadHandle = *const libc::c_void;
type WriteHandle = *const libc::c_void;

pub fn min_message_size() -> u32 {
    64
}

#[allow(dead_code)]
extern "C" {
    pub fn ReadVSB(filename: *const libc::c_char) -> *mut libc::c_void;
    pub fn ReadNextMessage(
        handle: ReadHandle,
        message: *const IcsSpyMessageVSB,
        size: u32,
        lengthOfMessageReturned: *mut u32,
    ) -> i32;
    pub fn ReadClose(handle: ReadHandle);

    pub fn GetProgress(handle: ReadHandle) -> i32;
    pub fn GetDisplayMessage(handle: ReadHandle) -> *const libc::c_char;
    pub fn GetErrorMessage(handle: ReadHandle) -> *const libc::c_char;

    pub fn WriteVSB(filename: *const libc::c_char) -> WriteHandle;
    pub fn WriteMessage(handle: WriteHandle, message: *const IcsSpyMessageVSB, size: u32) -> i32;
    pub fn WriteClose(handle: WriteHandle);

    pub fn VSBIOFree(message: *const IcsSpyMessageVSB);
    pub fn VSBIOMalloc(nBytes: u32) -> *const IcsSpyMessageVSB;
}
