use arrayvec::ArrayVec;
use scpi::Context;

use crate::{drivers::ScpiTransport, scpi::instrument::Instrument, SCPI_THREE};

const RX_CHUNK_SIZE: usize = 64;
const SCPI_BUFFER_SIZE: usize = 256;
const SCPI_RESPONSE_SIZE: usize = 3096;

pub async fn run_scpi<T: ScpiTransport>(
    mut transport: T,
    instrument: &'static mut Instrument<'static>,
) -> ! {
    let mut rx_chunk = [0u8; RX_CHUNK_SIZE];
    let mut command = [0u8; SCPI_BUFFER_SIZE];

    let mut command_len = 0usize;
    let mut overflow = false;
    let mut context = Context::new();

    loop {
        let count = match transport.read_chunk(&mut rx_chunk).await {
            Ok(0) => continue,
            Ok(count) => count,
            Err(err) => {
                defmt::warn!("SCPI transport read error: {}", err);
                command_len = 0;
                overflow = false;
                transport.on_transport_error().await;
                continue;
            }
        };

        for &byte in &rx_chunk[..count] {
            match byte {
                b'\n' => {
                    if overflow {
                        let _ = transport
                            .write_all_bytes(b"-350,\"Input buffer overflow\"\r\n")
                            .await;
                        overflow = false;
                        command_len = 0;
                        continue;
                    }

                    if command_len == 0 {
                        continue;
                    }

                    let cmd_slice = &command[..command_len];
                    defmt::info!("SCPI cmd: {:?}", cmd_slice);

                    let mut response = ArrayVec::<u8, SCPI_RESPONSE_SIZE>::new();
                    let result = SCPI_THREE.run(cmd_slice, instrument, &mut context, &mut response);

                    match &result {
                        Ok(()) => defmt::info!(
                            "Response {:?} | result: Ok(()) | len {:?}",
                            &response[..],
                            &response.len()
                        ),
                        Err(e) => defmt::error!(
                            "Response {:?} | SCPI error: {}",
                            &response[..],
                            defmt::Debug2Format(e)
                        ),
                    }

                    if let Ok(()) = result {
                        if !response.is_empty() {
                            if let Err(err) = transport.write_all_bytes(&response).await {
                                defmt::warn!("SCPI transport write error: {}", err);
                                command_len = 0;
                                overflow = false;
                                transport.on_transport_error().await;
                                break;
                            }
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
