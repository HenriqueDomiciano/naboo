use crate::{
    bsp::BoardSupport,
    drivers::{
        gpio::Stm32Output, // your DigitalOutput wrapper
        uart::{Stm32Uart, UartTransport},
    },
    scpi::instrument::{Instrument, CHANNEL_COUNT},
    tasks::scpi::run_scpi,
};
use embassy_executor::Spawner;
use embassy_stm32::{
    bind_interrupts, dma,
    gpio::{Level, Output, Speed},
    peripherals, usart, Config,
};

bind_interrupts!(struct Irqs {
    USART2 => usart::InterruptHandler<peripherals::USART2>;
    DMA1_CHANNEL6 => dma::InterruptHandler<peripherals::DMA1_CH6>;
    DMA1_CHANNEL7 => dma::InterruptHandler<peripherals::DMA1_CH7>;
});

pub struct Board {
    transport: UartTransport<Stm32Uart>,
    gpios: [Stm32Output; CHANNEL_COUNT],
    led_input: Stm32Output,
}

impl BoardSupport for Board {
    type Config = Config;
    type Gpio = Stm32Output;

    fn init(config: Self::Config) -> Self {
        let p = embassy_stm32::init(config);

        let mut uart_cfg = usart::Config::default();
        uart_cfg.baudrate = 115_200;
        let uart = usart::Uart::new(
            p.USART2, p.PA2, p.PA3, p.DMA1_CH7, p.DMA1_CH6, Irqs, uart_cfg,
        )
        .unwrap();

        let gpios = [
            Stm32Output(Output::new(p.PB0, Level::Low, Speed::Low)),
            Stm32Output(Output::new(p.PB1, Level::Low, Speed::Low)),
            Stm32Output(Output::new(p.PB2, Level::Low, Speed::Low)),
            Stm32Output(Output::new(p.PB3, Level::Low, Speed::Low)),
            Stm32Output(Output::new(p.PB4, Level::Low, Speed::Low)),
            Stm32Output(Output::new(p.PB5, Level::Low, Speed::Low)),
            Stm32Output(Output::new(p.PB6, Level::Low, Speed::Low)),
            Stm32Output(Output::new(p.PB7, Level::Low, Speed::Low)),
            Stm32Output(Output::new(p.PB8, Level::Low, Speed::Low)),
        ];

        let led_input = Stm32Output(Output::new(p.PA5, Level::Low, Speed::Low));

        Self {
            transport: UartTransport::new(Stm32Uart(uart)),
            gpios,
            led_input,
        }
    }

    fn spawn_transport_tasks(
        self,
        spawner: Spawner,
        instrument: &'static mut Instrument<'static>,
    ) -> ([Self::Gpio; CHANNEL_COUNT], Self::Gpio) {
        spawner.spawn(stm32_scpi_task(self.transport, instrument).unwrap());
        (self.gpios, self.led_input)
    }
}

#[embassy_executor::task]
async fn stm32_scpi_task(
    transport: UartTransport<Stm32Uart>,
    instrument: &'static mut Instrument<'static>,
) -> ! {
    run_scpi(transport, instrument).await
}
