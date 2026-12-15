use crate::{
    bsp::BoardSupport,
    drivers::{
        gpio::Stm32Output, // your DigitalOutput wrapper
        uart::{Stm32Uart, UartTransport},
    },
    scpi::instrument::{AbortSignal, GpioState, Instrument, QueueCell, CHANNEL_COUNT},
    tasks::{blink::blink_task, gpio::worker_gpio, scpi::run_scpi},
};
use embassy_executor::Spawner;
use embassy_stm32::{
    bind_interrupts,
    dma::{self, RingBufferTableSlot},
    gpio::{Level, Output, Speed},
    peripherals, usart, Config,
};

use portable_atomic::AtomicU32;
use static_cell::StaticCell;

static UART_RX_BUF: StaticCell<[u8; 4096]> = StaticCell::new();
static UART_RX_SLOT: StaticCell<RingBufferTableSlot> = StaticCell::new();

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

        let dma_buf = UART_RX_BUF.init([0u8; 4096]);
        let slot = UART_RX_SLOT.init(RingBufferTableSlot::new());

        let serial = Stm32Uart::new(uart, dma_buf, slot);

        let gpios = [
            Stm32Output(Output::new(p.PB11, Level::Low, Speed::Low)),
            Stm32Output(Output::new(p.PB12, Level::Low, Speed::Low)),
            Stm32Output(Output::new(p.PA11, Level::Low, Speed::Low)),
            Stm32Output(Output::new(p.PA12, Level::Low, Speed::Low)),
            Stm32Output(Output::new(p.PB2, Level::Low, Speed::Low)),
            Stm32Output(Output::new(p.PB1, Level::Low, Speed::Low)),
            Stm32Output(Output::new(p.PB15, Level::Low, Speed::Low)),
            Stm32Output(Output::new(p.PB14, Level::Low, Speed::Low)),
            Stm32Output(Output::new(p.PB13, Level::Low, Speed::Low)),
        ];

        let led_input = Stm32Output(Output::new(p.PA5, Level::Low, Speed::Low));

        Self {
            transport: UartTransport::new(serial),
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
        spawner.spawn(stm32_scpi_task(self.transport, instrument).unwrap());
        for (channel, gpio) in self.gpios.into_iter().enumerate() {
            spawner.spawn(
                stm32_gpio_task(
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
        spawner.spawn(stm32_led_task(self.led_input).unwrap());
    }
}

#[embassy_executor::task]
async fn stm32_scpi_task(
    transport: UartTransport<Stm32Uart>,
    instrument: &'static mut Instrument<'static>,
) -> ! {
    run_scpi(transport, instrument).await
}

#[embassy_executor::task(pool_size = CHANNEL_COUNT)]
async fn stm32_gpio_task(
    channel: usize,
    mut pin: Stm32Output,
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
async fn stm32_led_task(led_pin: Stm32Output) {
    blink_task(led_pin).await
}
