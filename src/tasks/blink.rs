use embassy_executor::Spawner;
use embassy_rp::gpio::{Level, Output, Pin};
use embassy_time::{Duration, Timer};

#[embassy_executor::task]
async fn blink_task(mut led: Output<'static>) {
    loop {
        led.toggle();
        Timer::after(Duration::from_millis(500)).await;
    }
}

pub fn spawn(
    spawner: Spawner,
    pin: impl Pin,
) -> Result<(), embassy_executor::SpawnError> {
    let led = Output::new(pin, Level::Low);
    spawner.spawn(blink_task(led))
}