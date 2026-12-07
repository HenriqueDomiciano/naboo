use core::future::Future;
use defmt::Format;

pub trait ScpiTransport {
    type Error: Format;

    fn read_chunk(&mut self, buf: &mut [u8]) -> impl Future<Output = Result<usize, Self::Error>>;
    fn write_all_bytes(&mut self, data: &[u8]) -> impl Future<Output = Result<(), Self::Error>>;
    fn on_transport_error(&mut self) -> impl Future<Output = ()>;
}
#[allow(dead_code)]
pub trait AsyncByteSerial {
    type Error: Format;

    fn read_bytes(&mut self, buf: &mut [u8]) -> impl Future<Output = Result<usize, Self::Error>>;
    fn write_bytes(&mut self, data: &[u8]) -> impl Future<Output = Result<(), Self::Error>>;
}
#[cfg(feature = "board-stm32")]
pub mod uart;

#[cfg(feature = "board-rp")]
pub mod usb;

pub mod gpio;
