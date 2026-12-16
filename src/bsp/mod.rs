use crate::{
    drivers::gpio::DigitalOutput,
    scpi::instrument::{AbortSignal, GpioState, Instrument, QueueCell, CHANNEL_COUNT},
};
use embassy_executor::Spawner;

pub trait BoardSupport: Sized {
    type Config: Default;
    type Gpio: DigitalOutput + 'static;

    fn init(config: Self::Config) -> Self;

    fn init_default() -> Self {
        Self::init(Self::Config::default())
    }

    #[allow(clippy::too_many_arguments)]
    fn spawn_tasks(
        self,
        spawner: Spawner,
        instrument: &'static mut Instrument<'static>,
        signal: &'static [GpioState; CHANNEL_COUNT],
        abort_signal: &'static [AbortSignal; CHANNEL_COUNT],
        queue: &'static [QueueCell; CHANNEL_COUNT],
        gpio_bitmap: &'static AtomicU32,
        execution_bitmap: &'static AtomicU32,
    );
}

#[cfg(feature = "board-rp")]
mod rp2040;
use portable_atomic::AtomicU32;
#[cfg(feature = "board-rp")]
pub use rp2040::Board;

#[cfg(feature = "board-stm32")]
mod stm32lxx;
#[cfg(feature = "board-stm32")]
pub use stm32lxx::Board;

#[cfg(not(any(feature = "board-rp", feature = "board-stm32")))]
compile_error!("Enable a board feature (`board-rp` or `board-stm32`)");
