use super::{AsyncByteSerial, ScpiTransport};
use core::future::Future;

pub struct UartTransport<S: AsyncByteSerial> {
    pub serial: S,
}

impl<S: AsyncByteSerial> UartTransport<S> {
    pub const fn new(serial: S) -> Self {
        Self { serial }
    }
}

impl<S: AsyncByteSerial> ScpiTransport for UartTransport<S> {
    type Error = S::Error;

    fn read_chunk(&mut self, buf: &mut [u8]) -> impl Future<Output = Result<usize, Self::Error>> {
        self.serial.read_bytes(buf)
    }

    fn write_all_bytes(&mut self, data: &[u8]) -> impl Future<Output = Result<(), Self::Error>> {
        self.serial.write_bytes(data)
    }

    async fn on_transport_error(&mut self) {}
}

#[cfg(feature = "board-stm32")]
mod stm32_impl {
    use super::AsyncByteSerial;
    use embassy_stm32::{mode::Async, usart};

    pub struct Stm32Uart(pub usart::Uart<'static, Async>);

    impl AsyncByteSerial for Stm32Uart {
        type Error = usart::Error;

        async fn read_bytes(&mut self, buf: &mut [u8]) -> Result<usize, Self::Error> {
            // Returns as soon as data arrives and the line goes idle,
            // instead of waiting for the whole buffer to fill.
            self.0.read_until_idle(buf).await
        }

        async fn write_bytes(&mut self, data: &[u8]) -> Result<(), Self::Error> {
            self.0.write(data).await
        }
    }
}

#[cfg(feature = "board-stm32")]
pub use stm32_impl::Stm32Uart;
