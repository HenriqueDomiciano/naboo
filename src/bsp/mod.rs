use crate::{
    drivers::gpio::DigitalOutput,
    scpi::instrument::{Instrument, CHANNEL_COUNT},
};
use embassy_executor::Spawner;

pub trait BoardSupport: Sized {
    type Config: Default;
    type Gpio: DigitalOutput + 'static;

    fn init(config: Self::Config) -> Self;

    fn init_default() -> Self {
        Self::init(Self::Config::default())
    }

    /// Splits out board-agnostic hardware (GPIOs/LED) for shared tasks,
    /// while spawning board-specific transport tasks (USB, UART, etc.).
    fn spawn_transport_tasks(
        self,
        spawner: Spawner,
        instrument: &'static mut Instrument<'static>,
    ) -> ([Self::Gpio; CHANNEL_COUNT], Self::Gpio);
}

#[cfg(feature = "board-rp")]
mod rp2040;
#[cfg(feature = "board-rp")]
pub use rp2040::Board;

#[cfg(feature = "board-stm32")]
mod stm32lxx;
#[cfg(feature = "board-stm32")]
pub use stm32lxx::Board;

#[cfg(not(any(feature = "board-rp", feature = "board-stm32")))]
compile_error!("Enable a board feature (`board-rp` or `board-stm32`)");
