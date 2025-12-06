use std::char::decode_utf16;
use std::sync::atomic::AtomicBool;
use std::sync::atomic::Ordering::Relaxed;
use std::sync::mpsc::Sender;
use std::time::{Duration, Instant};
use rusb::{EndpointDescriptor, GlobalContext, Result};

const VENDOR_ID: u16 = 0x0155;
const PRODUCT_ID: u16 = 0xa40a;
pub fn stream_sdr(kill: &AtomicBool, tx: Sender<Vec<u8>>) -> Result<()>{
    let esp = find_device()?;

    let (interface_num, endpoint_addr) = find_descriptor(&esp, |endpoint| {
        endpoint.address() & !rusb::constants::LIBUSB_ENDPOINT_ADDRESS_MASK == rusb::constants::LIBUSB_ENDPOINT_IN
    })?;

    let handle = esp.open()?;
    handle.claim_interface(interface_num)?;
    let mut buf = [0u8;32768];
    while !kill.load(Relaxed) {
        let n = handle.read_bulk(endpoint_addr, &mut buf, Duration::from_secs(1))?;
        tx.send(Vec::from(&buf[0..n])).unwrap();
    }

    Ok(())
}

fn find_device() -> Result<rusb::Device<GlobalContext>> {
    let devices = rusb::devices()?;
    let device = devices.iter().find(|device|{
        let desc = device.device_descriptor().unwrap();
        desc.product_id() == PRODUCT_ID && desc.vendor_id() == VENDOR_ID
    });

    match device {
        None => Err(rusb::Error::NotFound),
        Some(device) => Ok(device),
    }
}

fn find_descriptor(device: &rusb::Device<GlobalContext>, find: impl Fn(&EndpointDescriptor) -> bool) -> Result<(u8,u8)>{
    let descriptor = device.device_descriptor()?;
    for config in 0..descriptor.num_configurations() {
        let config_desc = device.config_descriptor(config)?;
        // Skip the CDC communication interface
        for interface in config_desc.interfaces().skip(1) {
            for interface_desc in interface.descriptors() {
                for endpoint_desc in interface_desc.endpoint_descriptors() {
                    if find(&endpoint_desc) {
                        return Ok((interface.number(), endpoint_desc.address()));
                    }
                }
            }
        }
    }

    Err(rusb::Error::NotFound)
}