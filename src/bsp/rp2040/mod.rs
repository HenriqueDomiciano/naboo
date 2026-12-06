use embassy_executor::Spawner;
use embassy_rp::{
    bind_interrupts,
    config::Config,
    gpio::{Level, Output},
    peripherals::USB,
    usb::{Driver, InterruptHandler},
};

use crate::{
    bsp::BoardSupport,
    drivers::{
        gpio::Rp2040Output, // your DigitalOutput wrapper for RP2040
        usb::{UsbCdcTransport, UsbStack},
    },
    scpi::instrument::{Instrument, CHANNEL_COUNT},
    tasks::scpi::run_scpi,
};

bind_interrupts!(struct Irqs {
    USBCTRL_IRQ => InterruptHandler<USB>;
});

pub struct Board {
    usb_stack: UsbStack<Driver<'static, USB>>,
    gpios: [Rp2040Output; CHANNEL_COUNT],
    led_input: Rp2040Output,
}

impl BoardSupport for Board {
    type Config = Config;
    type Gpio = Rp2040Output;

    fn init(config: Self::Config) -> Self {
        let p = embassy_rp::init(config);

        let driver = Driver::new(p.USB, Irqs);
        let usb_stack = UsbStack::new(driver);

        let gpios = [
            Rp2040Output(Output::new(p.PIN_1, Level::Low)),
            Rp2040Output(Output::new(p.PIN_2, Level::Low)),
            Rp2040Output(Output::new(p.PIN_3, Level::Low)),
            Rp2040Output(Output::new(p.PIN_4, Level::Low)),
            Rp2040Output(Output::new(p.PIN_5, Level::Low)),
            Rp2040Output(Output::new(p.PIN_6, Level::Low)),
            Rp2040Output(Output::new(p.PIN_7, Level::Low)),
            Rp2040Output(Output::new(p.PIN_8, Level::Low)),
            Rp2040Output(Output::new(p.PIN_9, Level::Low)),
        ];

        let led_input = Rp2040Output(Output::new(p.PIN_25, Level::Low));

        Self {
            usb_stack,
            gpios,
            led_input,
        }
    }

    fn spawn_transport_tasks(
        self,
        spawner: Spawner,
        instrument: &'static mut Instrument<'static>,
    ) -> ([Self::Gpio; CHANNEL_COUNT], Self::Gpio) {
        spawner.spawn(rp_usb_device_task(self.usb_stack.usb).unwrap());
        spawner.spawn(rp_scpi_task(self.usb_stack.transport, instrument).unwrap());

        (self.gpios, self.led_input)
    }
}

#[embassy_executor::task]
async fn rp_usb_device_task(mut usb: embassy_usb::UsbDevice<'static, Driver<'static, USB>>) -> ! {
    defmt::info!("RP2040 USB stack started");
    usb.run().await
}

#[embassy_executor::task]
async fn rp_scpi_task(
    transport: UsbCdcTransport<Driver<'static, USB>>,
    instrument: &'static mut Instrument<'static>,
) -> ! {
    run_scpi(transport, instrument).await
}
