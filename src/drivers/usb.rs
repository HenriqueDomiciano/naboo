#[cfg(feature = "board-rp")]
use core::future::Future;
use embassy_usb::{
    class::cdc_acm::device::{CdcAcmClass, Config, State},
    driver::Driver,
    UsbDevice,
};
use static_cell::StaticCell;

use super::ScpiTransport;

pub const USB_CHUNK_SIZE: usize = 64;

pub struct UsbCdcTransport<D: Driver<'static> + 'static> {
    pub cdc: CdcAcmClass<'static, D>,
}

impl<D: Driver<'static> + 'static> ScpiTransport for UsbCdcTransport<D> {
    type Error = embassy_usb::driver::EndpointError;

    fn read_chunk(&mut self, buf: &mut [u8]) -> impl Future<Output = Result<usize, Self::Error>> {
        self.cdc.read_packet(buf)
    }

    async fn write_all_bytes(&mut self, data: &[u8]) -> Result<(), Self::Error> {
        for chunk in data.chunks(USB_CHUNK_SIZE) {
            self.cdc.write_packet(chunk).await?;
        }
        if data.len().is_multiple_of(USB_CHUNK_SIZE) {
          self.cdc.write_packet(&[]).await?;   
        }
        Ok(())
    }

    fn on_transport_error(&mut self) -> impl Future<Output = ()> {
        self.cdc.wait_connection()
    }
}

pub struct UsbStack<D: Driver<'static> + 'static> {
    pub usb: UsbDevice<'static, D>,
    pub transport: UsbCdcTransport<D>,
}

impl<D: Driver<'static> + 'static> UsbStack<D> {
    pub fn new(driver: D) -> Self {
        let mut config = embassy_usb::Config::new(0xBEBE, 0x0000);
        config.manufacturer = Some("Henrique Domiciano");
        config.product = Some("Naboo");
        config.serial_number = Some("12345678");
        config.max_power = 100;
        config.max_packet_size_0 = 64;

        static CONFIG_DESCRIPTOR: StaticCell<[u8; 1024]> = StaticCell::new();
        static BOS_DESCRIPTOR: StaticCell<[u8; 512]> = StaticCell::new();
        static CONTROL_BUF: StaticCell<[u8; 64]> = StaticCell::new();

        let mut builder = embassy_usb::Builder::new(
            driver,
            config,
            CONFIG_DESCRIPTOR.init([0; 1024]),
            BOS_DESCRIPTOR.init([0; 512]),
            &mut [],
            CONTROL_BUF.init([0; 64]),
        );

        static STATE: StaticCell<State> = StaticCell::new();
        let state = STATE.init(State::new());
        let cdc = CdcAcmClass::new(&mut builder, state, Config::new());
        let usb = builder.build();

        Self {
            usb,
            transport: UsbCdcTransport { cdc },
        }
    }
}
