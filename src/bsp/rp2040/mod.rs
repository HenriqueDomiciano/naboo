use embassy_executor::Spawner;
use embassy_rp::{
    bind_interrupts,
    config::Config,
    gpio::{Level, Output},
    peripherals::USB,
    usb::{Driver, InterruptHandler},
};
use portable_atomic::AtomicU32;

use crate::{
    bsp::BoardSupport,
    drivers::{
        gpio::Rp2040Output,
        usb::{UsbCdcTransport, UsbStack},
    },
    scpi::instrument::{AbortSignal, GpioState, Instrument, QueueCell, CHANNEL_COUNT},
    tasks::{blink::blink_task, gpio::worker_gpio, scpi::run_scpi},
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

    fn spawn_tasks(
        self,
        spawner: Spawner,
        instrument: &'static mut Instrument<'static>,
        signal: &'static [GpioState; CHANNEL_COUNT],
        abort_signal: &'static [AbortSignal; CHANNEL_COUNT],
        queue: &'static [QueueCell; CHANNEL_COUNT],
        gpio_bitmap: &'static AtomicU32,
        execution_bitmap: &'static AtomicU32,
    ) {
        spawner.spawn(rp_usb_device_task(self.usb_stack.usb).unwrap());
        spawner.spawn(rp_scpi_task(self.usb_stack.transport, instrument).unwrap());
        for (channel, gpio) in self.gpios.into_iter().enumerate() {
            spawner.spawn(
                rp_gpio_task(
                    channel,
                    gpio,
                    &signal[channel],
                    &abort_signal[channel],
                    &queue[channel],
                    gpio_bitmap,
                    execution_bitmap,
                )
                .unwrap(),
            );
        }
        spawner.spawn(rp_led_task(self.led_input).unwrap());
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

#[embassy_executor::task(pool_size = CHANNEL_COUNT)]
async fn rp_gpio_task(
    channel: usize,
    mut pin: Rp2040Output,
    signal: &'static GpioState,
    abort_signal: &'static AbortSignal,
    queue: &'static QueueCell,
    gpio_bitmap: &'static AtomicU32,
    execution_bitmap: &'static AtomicU32,
) -> ! {
    worker_gpio(
        channel,
        &mut pin,
        signal,
        abort_signal,
        queue,
        gpio_bitmap,
        execution_bitmap,
    )
    .await
}

#[embassy_executor::task]
async fn rp_led_task(led_pin: Rp2040Output) {
    blink_task(led_pin).await
}
