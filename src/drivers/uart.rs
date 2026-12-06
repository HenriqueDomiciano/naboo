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
    use embassy_stm32::{
        dma::RingBufferTableSlot,
        mode::Async,
        usart::{self, RingBufferedUartRx, UartTx},
    };
    pub struct Stm32Uart {
        tx: UartTx<'static, Async>,
        rx: RingBufferedUartRx<'static>,
    }

    impl Stm32Uart {
        pub fn new(
            uart: usart::Uart<'static, Async>,
            dma_buf: &'static mut [u8],
            slot: &'static mut RingBufferTableSlot,
        ) -> Self {
            let (tx, rx) = uart.split();
            let mut rx = rx.into_ring_buffered(dma_buf, slot);
            // Start background DMA reception immediately so bytes arriving before
            // the first read_bytes call are still captured in dma_buf.
            let _ = rx.start();
            Self { tx, rx }
        }
    }

    impl AsyncByteSerial for Stm32Uart {
        type Error = usart::Error;

        async fn read_bytes(&mut self, buf: &mut [u8]) -> Result<usize, Self::Error> {
            self.rx.read(buf).await
        }

        async fn write_bytes(&mut self, data: &[u8]) -> Result<(), Self::Error> {
            self.tx.write(data).await
        }
    }
}

#[cfg(feature = "board-stm32")]
pub use stm32_impl::Stm32Uart;
