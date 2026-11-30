use arrayvec::ArrayVec;
use embassy_rp::{peripherals::USB, usb::Driver};
use embassy_usb::{class::cdc_acm::device::CdcAcmClass, UsbDevice};
use scpi::Context;

use defmt_rtt as _;
use panic_probe as _;

use crate::{scpi::instrument::Instrument, SCPI_THREE};

const USB_PACKET_SIZE: usize = 64;
const SCPI_BUFFER_SIZE: usize = 256;
const SCPI_RESPONSE_SIZE: usize = 4096;

#[embassy_executor::task]
pub async fn usb_scpi_task(
    mut cdc: CdcAcmClass<'static, Driver<'static, USB>>,
    instrument: &'static mut Instrument<'static>,
) {
    let mut packet = [0u8; USB_PACKET_SIZE];
    let mut command = [0u8; SCPI_BUFFER_SIZE];

    let mut command_len = 0usize;
    let mut overflow = false;

    let mut context = Context::new();

    cdc.wait_connection().await;

    loop {
        let count = match cdc.read_packet(&mut packet).await {
            Ok(count) => count,
            Err(_) => {
                command_len = 0;
                overflow = false;
                cdc.wait_connection().await;
                continue;
            }
        };

        for &byte in &packet[..count] {
            match byte {
                b'\n' => {
                    if overflow {
                        let _ = write_cdc(&mut cdc, b"-350,\"Input buffer overflow\"\r\n").await;

                        overflow = false;
                        command_len = 0;
                        continue;
                    }

                    // Ignore empty commands.
                    if command_len == 0 {
                        continue;
                    }
                    let cmd_slice = &command[..command_len];
                    defmt::info!("SCPI cmd: {:?}", cmd_slice);
                    let mut response = ArrayVec::<u8, SCPI_RESPONSE_SIZE>::new();
                    defmt::info!("Received Response"); 
                    let result = SCPI_THREE.run(
                        &command[..command_len],
                        instrument,
                        &mut context,
                        &mut response,
                    );
                    let response_slice = &response[..response.len()]; 
                    match &result {
                        Ok(()) => defmt::info!("Response {:?} | result: Ok(())", response_slice),
                        Err(e) => defmt::error!(
                            "Response {:?} | SCPI error: {}",
                            response_slice,
                            defmt::Debug2Format(e)
                        ),
                    }
                    if let Ok(()) = result {
                        if !response.is_empty() && write_cdc(&mut cdc, &response).await.is_err() {
                            command_len = 0;
                            cdc.wait_connection().await;
                            continue;
                        }
                    }
                    command_len = 0;
                }

                b'\r' => {}

                _ => {
                    if overflow {
                        continue;
                    }

                    if command_len < command.len() {
                        command[command_len] = byte;
                        command_len += 1;
                    } else {
                        overflow = true;
                    }
                }
            }
        }
    }
}

async fn write_cdc(
    cdc: &mut CdcAcmClass<'static, Driver<'static, USB>>,
    data: &[u8],
) -> Result<(), ()> {
    for chunk in data.chunks(USB_PACKET_SIZE) {
        cdc.write_packet(chunk).await.map_err(|_| ())?;
    }

    Ok(())
}

#[embassy_executor::task]
pub async fn usb_task(mut usb: UsbDevice<'static, Driver<'static, USB>>) -> ! {
    defmt::info!("USB Started");
    usb.run().await
}
